//! Starting a generation step for a chunk.

#[allow(clippy::wildcard_imports, reason = "moved out of the parent module")]
use super::*;

impl Chunks {
    pub(super) fn run_step(&mut self, pos: ChunkPos, next: ChunkStatus, radius: i32, write: i32) {
        match next {
            ChunkStatus::Spawn | ChunkStatus::Full => {
                if let Some(holder) = self.holders.map_mut().get_mut(&pos)
                    && let Some(chunk) = holder.chunk.as_mut()
                {
                    let chunk = Arc::make_mut(chunk);
                    chunk.status = next;
                    // A loaded chunk lit again had this step before.
                    let stored = holder.relit_from.is_some_and(|status| status >= next);
                    if next == ChunkStatus::Full {
                        if let Some(generation) = chunk.generation.take()
                            && Arc::strong_count(&generation.0) == 1
                        {
                            self.dead.other.push(Box::new(generation));
                        }
                        chunk.chunk.pack_blocks();
                        if !stored {
                            self.generated_full.push(pos);
                        }
                        holder.relit_from = None;
                    }
                    holder.sync_full();
                    holder.touch(pos, &mut self.changed);
                    if next == ChunkStatus::Spawn
                        && !stored
                        && self.slots.generator.spawns_original_mobs()
                    {
                        self.generated.push(pos);
                    }
                }
                self.promote(pos);
                self.wake(pos);
                return;
            }
            _ => {}
        }
        let Some(holder) = self.holders.map_mut().get_mut(&pos) else {
            return;
        };
        let level = holder.level;
        let rank = holder.rank;
        let urgent = holder.urgent;
        // The holder keeps the current version for readers; the job works on a copy
        // (sections are shared until written).
        let Some(target) = holder.chunk.as_deref().cloned() else {
            return;
        };
        holder.busy = true;
        let mut neighbours = Vec::new();
        let mut written = Vec::new();
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let other = ChunkPos::new(pos.x + dx, pos.z + dz);
                let Some(holder) = self.holders.map_mut().get_mut(&other) else {
                    continue;
                };
                let Some(chunk) = holder.chunk.as_ref() else {
                    continue;
                };
                if dx.abs() <= write && dz.abs() <= write {
                    holder.busy = true;
                    written.push(other);
                }
                neighbours.push(Arc::clone(chunk));
            }
        }
        self.in_flight += 1;
        let tx = self.done_tx.clone();
        let priority = job_priority(urgency(level, next.reach(), urgent), level, rank);
        // Set once nobody needs the step any more: it is skipped if it did not start.
        let unneeded = Arc::new(AtomicBool::new(false));
        if let Some(holder) = self.holders.map_mut().get_mut(&pos) {
            holder.unneeded = Some(Arc::clone(&unneeded));
        }
        let skip = move |tx: &DoneSender, written: &mut Vec<ChunkPos>| {
            let skip = unneeded.load(Ordering::Relaxed);
            if skip {
                let written = std::mem::take(written);
                tx.send(Done::Skipped {
                    target: pos,
                    written,
                });
            }
            skip
        };
        match next {
            ChunkStatus::InitializeLight => {
                let light = Arc::clone(&self.slots.light);
                self.slots.executor.spawn(
                    priority,
                    Box::new(move || {
                        if skip(&tx, &mut written) {
                            return;
                        }
                        let mut targets = vec![target];
                        guard::run(pos, next, || light.initialize_light(&mut targets));
                        tx.send(Done::Stepped {
                            status: next,
                            targets,
                            written: Vec::new(),
                            relight: Vec::new(),
                        });
                    }),
                );
            }
            ChunkStatus::Light => {
                let light = Arc::clone(&self.slots.light);
                self.slots.executor.spawn(
                    priority,
                    Box::new(move || {
                        if skip(&tx, &mut written) {
                            return;
                        }
                        guard::ensure_fp_default();
                        let mut targets = vec![target];
                        let mut neighbours = neighbours;
                        // Only the light the step computes goes back: the stored light starts
                        // dark (its layers keep whether they exist).
                        for chunk in targets
                            .iter_mut()
                            .chain(neighbours.iter_mut().map(Arc::make_mut))
                        {
                            chunk.chunk.light_mut().darken();
                        }
                        let mut area = Neighbours::new(&mut neighbours);
                        guard::run(pos, next, || light.light_chunks(&mut targets, &mut area));
                        // The blocks are packed here, off the world thread, which takes the
                        // packed sections when it applies the light (nothing writes the blocks
                        // of a busy chunk meanwhile), instead of packing them itself at full.
                        for target in &mut targets {
                            target.chunk.pack_blocks();
                        }
                        tx.send(Done::Lit {
                            targets,
                            neighbours,
                        });
                    }),
                );
            }
            _ => {
                let generator = Arc::clone(&self.slots.generator);
                let light = Arc::clone(&self.slots.light);
                self.slots.executor.spawn(
                    priority,
                    Box::new(move || {
                        if skip(&tx, &mut written) {
                            return;
                        }
                        guard::ensure_fp_default();
                        let mut targets = vec![target];
                        let mut neighbours = neighbours;
                        // Written chunks whose light is initialised: their blocks before.
                        let before: Vec<Arc<ProtoChunk>> = neighbours
                            .iter()
                            .filter(|n| {
                                n.status >= ChunkStatus::InitializeLight && written.contains(&n.pos)
                            })
                            .cloned()
                            .collect();
                        guard::generate(&*generator, pos, next, &mut targets, &mut neighbours);
                        if generator.failed() {
                            tx.send(Done::Skipped {
                                target: pos,
                                written,
                            });
                            return;
                        }
                        let relight = before
                            .iter()
                            .filter_map(|old| {
                                let new = neighbours.iter().find(|n| n.pos == old.pos)?;
                                let blocks = light_changes(&*light, old, new);
                                (!blocks.is_empty()).then_some((old.pos, blocks))
                            })
                            .collect();
                        drop(before);
                        let written = neighbours
                            .into_iter()
                            .filter(|n| written.contains(&n.pos))
                            .collect();
                        tx.send(Done::Stepped {
                            status: next,
                            targets,
                            written,
                            relight,
                        });
                    }),
                );
            }
        }
    }
}

/// The blocks of `new` whose change from `old` (the chunk before a job wrote it) can change
/// light (`ProtoChunk.setBlockState`: `updateSectionStatus`, `checkBlock`).
fn light_changes(light: &dyn LightEngine, old: &ProtoChunk, new: &ProtoChunk) -> Vec<BlockPos> {
    let (pos, min_y) = (old.pos, old.chunk.min_y());
    let mut changed = Vec::new();
    if old.chunk.is_dense() || new.chunk.is_dense() {
        // Section by section in entry order (`(y << 8) | (z << 4) | x`), as for paletted ones.
        let both = old.chunk.dense_blocks().zip(new.chunk.dense_blocks());
        let (mut a, mut b) = ([0u16; 4096], [0u16; 4096]);
        for index in 0..old.chunk.section_count().min(new.chunk.section_count()) {
            if both.is_some_and(|(before, after)| before.same_section(after, index)) {
                continue;
            }
            let (before, after) = (
                old.chunk.section_blocks(index),
                new.chunk.section_blocks(index),
            );
            before.copy_to(&mut a);
            after.copy_to(&mut b);
            if a == b {
                continue;
            }
            let base_y = min_y + index as i32 * 16;
            for (cell, (&a, &b)) in a.iter().zip(&b).enumerate() {
                if a != b && light.changes_light(a, b) {
                    changed.push(BlockPos::new(
                        pos.x * 16 + (cell & 15) as i32,
                        base_y + (cell >> 8) as i32,
                        pos.z * 16 + ((cell >> 4) & 15) as i32,
                    ));
                }
            }
        }
        return changed;
    }
    for (index, (before, after)) in old
        .chunk
        .sections()
        .iter()
        .zip(new.chunk.sections())
        .enumerate()
    {
        if Arc::ptr_eq(before, after) {
            continue;
        }
        let base_y = min_y + index as i32 * 16;
        before
            .blocks()
            .for_each_difference(after.blocks(), |cell, a, b| {
                if light.changes_light(a, b) {
                    changed.push(BlockPos::new(
                        pos.x * 16 + (cell & 15) as i32,
                        base_y + (cell >> 8) as i32,
                        pos.z * 16 + ((cell >> 4) & 15) as i32,
                    ));
                }
            });
    }
    changed
}
