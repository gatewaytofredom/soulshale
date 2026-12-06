//! Fast flyers under overload (#798, `performance.chunks.overload-flyer-radius`): while the
//! chunk jobs cannot keep up, the generation of chunks that only a fast flyer's view needs and
//! that lie beyond the radius around it waits ("parked"), so the jobs go to the chunks around
//! the flyers first. Parked chunks are let through while the jobs have room, and all of them
//! once the overload is over. Only the order of the work changes, never its result: a chunk
//! that a step of another chunk, a ticket that is not a flyer's (other players, forced chunks,
//! plugins, the spawn) or a flyer's own radius needs is never parked.

use soulshale_base::ChunkPos;
use soulshale_base::hash::FxHashSet;
use soulshale_chunk::ChunkStatus;

use super::TicketId;
use super::levels::{MAX_TICKET_LEVEL, required_status};

/// Ticks in a row the jobs must be saturated before chunks are parked (one second).
const PRESSURE_ON: u8 = 20;
/// The most pressure kept: after this many ticks without saturation the overload is over.
const PRESSURE_MAX: u8 = 40;

/// A fast flyer whose view the chunk system may fill nearest first under overload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flyer {
    /// The player's load ticket (one the flyer holds alone).
    pub ticket: TicketId,
    /// Where the ticket is.
    pub center: ChunkPos,
    /// Where the flyer's view heads ([`super::Chunks::set_focus`]).
    pub focus: ChunkPos,
}

/// The state of the flyer radius of one world.
#[derive(Debug, Default)]
pub(super) struct Flyers {
    /// Chunks around a flyer's centre and focus that are never parked; 0 = off.
    radius: u8,
    list: Vec<Flyer>,
    /// Saturated ticks counted up, others down (at most [`PRESSURE_MAX`]).
    pressure: u8,
    /// Chunks are parked.
    active: bool,
    /// Chunks whose next job step waits.
    parked: FxHashSet<ChunkPos>,
    /// Parked chunks let through while the jobs have room.
    released: FxHashSet<ChunkPos>,
}

impl Flyers {
    /// Whether `pos` waits for room.
    pub(super) fn is_parked(&self, pos: ChunkPos) -> bool {
        !self.parked.is_empty() && self.parked.contains(&pos)
    }

    /// Whether `pos` lies beyond the radius of every flyer.
    fn beyond(&self, pos: ChunkPos) -> bool {
        let radius = i32::from(self.radius);
        !self.list.is_empty()
            && self.list.iter().all(|flyer| {
                pos.chessboard_distance(flyer.center) > radius
                    && pos.chessboard_distance(flyer.focus) > radius
            })
    }

    /// The distance of `pos` to the nearest flyer's focus.
    fn distance(&self, pos: ChunkPos) -> i32 {
        self.list
            .iter()
            .map(|flyer| pos.chessboard_distance(flyer.focus))
            .min()
            .unwrap_or(i32::MAX)
    }
}

impl super::Chunks {
    /// Sets the fast flyers and the radius around them (`overload-flyer-radius`; 0 = off,
    /// which lets every parked chunk go at once).
    pub fn set_flyers(&mut self, radius: u8, flyers: &[Flyer]) {
        self.flyers.radius = radius;
        self.flyers.list.clear();
        if radius == 0 {
            self.flyers.pressure = 0;
            self.end_parking();
            return;
        }
        self.flyers.list.extend_from_slice(flyers);
    }

    /// Whether the chunk system parks chunks of fast flyers now.
    pub fn parks_flyer_chunks(&self) -> bool {
        self.flyers.active
    }

    /// Before a job step `next` of `pos` is planned: `None` parks the chunk instead (while the
    /// jobs are overloaded and only a flyer's view beyond its radius needs the step). `Some`
    /// runs it, with `false` when only the generation of the chunks around it needs the step:
    /// then the chunk places no generation ticket of its own, whose pyramid would make all of
    /// its own neighbours needed in turn.
    pub(super) fn flyer_step(&mut self, pos: ChunkPos, next: ChunkStatus) -> Option<bool> {
        if !self.flyers.active {
            return Some(true);
        }
        let own = matches!(next, ChunkStatus::Spawn | ChunkStatus::Full)
            || self.flyers.released.contains(&pos)
            // Its generation already runs for the chunks around it.
            || self.generation_tickets.contains_key(&pos)
            || !self.flyers.beyond(pos)
            || self.needed_by_tickets(pos, next);
        if own || self.needed_by_generation(pos, next) {
            self.flyers.parked.remove(&pos);
            return Some(own);
        }
        self.flyers.parked.insert(pos);
        None
    }

    /// Whether the generation of a chunk around `pos` needs its step `next`.
    fn needed_by_generation(&self, pos: ChunkPos, next: ChunkStatus) -> bool {
        required_status(self.generation.level(pos)) >= Some(next)
    }

    /// Whether a ticket that is not a flyer's needs the step `next` of `pos`.
    fn needed_by_tickets(&self, pos: ChunkPos, next: ChunkStatus) -> bool {
        let flyers = &self.flyers.list;
        self.tickets.iter().any(|(id, &(at, level))| {
            let reached =
                u32::from(level).saturating_add(pos.chessboard_distance(at).unsigned_abs());
            u8::try_from(reached)
                .ok()
                .filter(|&reached| reached <= MAX_TICKET_LEVEL)
                .is_some_and(|reached| required_status(reached) >= Some(next))
                && !flyers.iter().any(|flyer| flyer.ticket == *id)
        })
    }

    /// A chunk waits on `pos`: a parked `pos` is checked again (the waiting chunk's generation
    /// ticket now asks for it).
    pub(super) fn unpark(&mut self, pos: ChunkPos) {
        if self.flyers.is_parked(pos) {
            self.flyers.parked.remove(&pos);
            self.enqueue(pos);
        }
    }

    /// Once per tick after the jobs were started: measures the overload, lets parked chunks go
    /// that nothing parks any more or that fit into the room the jobs have, and ends the parking
    /// once the overload is over. Nothing while the radius is off.
    pub(super) fn update_flyers(&mut self) {
        if self.flyers.radius == 0 {
            return;
        }
        let saturated = self.in_flight >= self.settings.max_jobs
            && self.check.last().is_some_and(|entry| entry.0);
        let flyers = &mut self.flyers;
        flyers.pressure = if saturated {
            flyers.pressure.saturating_add(1).min(PRESSURE_MAX)
        } else {
            flyers.pressure.saturating_sub(1)
        };
        if !flyers.active {
            flyers.active = flyers.pressure >= PRESSURE_ON && !flyers.list.is_empty();
            return;
        }
        if flyers.pressure == 0 {
            self.end_parking();
            return;
        }
        self.recheck_parked();
        if !saturated && self.in_flight < self.settings.max_jobs / 2 {
            self.release_parked();
        }
    }

    /// Lets go the parked chunks that are gone, no longer needed or no longer to park.
    fn recheck_parked(&mut self) {
        let holders = &self.holders;
        self.flyers.released.retain(|pos| {
            holders
                .get(pos)
                .is_some_and(|h| h.status() < required_status(h.level))
        });
        if self.flyers.parked.is_empty() {
            return;
        }
        let parked = std::mem::take(&mut self.flyers.parked);
        let mut go = Vec::new();
        for &pos in &parked {
            let Some(holder) = self.holders.get(&pos) else {
                continue;
            };
            let Some(next) = holder.status().and_then(ChunkStatus::next) else {
                continue;
            };
            if holder.status() >= required_status(holder.level) {
                continue;
            }
            if self.flyers.beyond(pos)
                && !self.needed_by_tickets(pos, next)
                && !self.needed_by_generation(pos, next)
            {
                self.flyers.parked.insert(pos);
            } else {
                go.push(pos);
            }
        }
        for pos in go {
            self.enqueue(pos);
        }
    }

    /// The jobs have room and nothing else waits for them: the parked chunks nearest to a
    /// flyer go, up to a quarter of the jobs at a time.
    fn release_parked(&mut self) {
        if self.check.last().is_some_and(|entry| entry.0) {
            return;
        }
        let room = (self.settings.max_jobs / 4)
            .max(1)
            .saturating_sub(self.flyers.released.len());
        if room == 0 || self.flyers.parked.is_empty() {
            return;
        }
        let mut nearest: Vec<_> = self
            .flyers
            .parked
            .iter()
            .map(|&pos| (self.flyers.distance(pos), pos))
            .collect();
        nearest.sort_unstable();
        nearest.truncate(room);
        for (_, pos) in nearest {
            self.flyers.parked.remove(&pos);
            self.flyers.released.insert(pos);
            self.enqueue(pos);
        }
    }

    /// The overload is over or the radius off: every parked chunk goes.
    fn end_parking(&mut self) {
        self.flyers.active = false;
        self.flyers.released.clear();
        for pos in std::mem::take(&mut self.flyers.parked) {
            self.enqueue(pos);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use soulshale_base::{BlockPos, ChunkPos};
    use soulshale_chunk::light::ChunkLight;
    use soulshale_chunk::slots::{
        ChunkGenerator, ChunkStatus, LightEngine, Neighbours, NullCodec, NullStore, ProtoChunk,
        WorldInfo,
    };

    use super::Flyer;
    use crate::chunks::{ChunkSettings, ChunkSlots, Chunks, Executor};

    /// Empty chunks, every step a no-op.
    struct Blank(WorldInfo);

    impl ChunkGenerator for Blank {
        fn new_chunk(&self, pos: ChunkPos) -> ProtoChunk {
            ProtoChunk::empty(pos, &self.0)
        }

        fn generate(&self, _: ChunkStatus, _: &mut [ProtoChunk], _: &mut Neighbours<'_>) {}
    }

    struct NoLight;

    impl LightEngine for NoLight {
        fn initialize_light(&self, _: &mut [ProtoChunk]) {}
        fn light_chunks(&self, _: &mut [ProtoChunk], _: &mut Neighbours<'_>) {}
        fn relight(&self, _: &[BlockPos], _: &Neighbours<'_>) -> Vec<(ChunkPos, ChunkLight)> {
            Vec::new()
        }
    }

    /// A pool that runs only as many jobs per tick as the test lets it.
    #[derive(Default)]
    struct Slow(Mutex<VecDeque<Box<dyn FnOnce() + Send>>>);

    impl Executor for Slow {
        fn spawn(&self, _: u32, job: Box<dyn FnOnce() + Send>) {
            self.0.lock().unwrap().push_back(job);
        }
    }

    impl Slow {
        fn run(&self, jobs: usize) {
            for _ in 0..jobs {
                let Some(job) = self.0.lock().unwrap().pop_front() else {
                    return;
                };
                job();
            }
        }
    }

    const FLYER: ChunkPos = ChunkPos::new(0, 0);
    const RADIUS: u8 = 2;

    /// A world with a flyer at the origin (view distance 6) on a slow pool.
    fn world() -> (Chunks, Arc<Slow>, Flyer) {
        soulshale_chunk::facts::install_vanilla(&[], &[], 1);
        let info = WorldInfo {
            dimension: "minecraft:overworld".to_owned(),
            dir: std::env::temp_dir(),
            min_y: 0,
            height: 16,
            seed: 0,
            has_sky_light: true,
            biomes: Arc::from(["minecraft:plains".to_owned()]),
            default_biome: 0,
            air: 0,
        };
        let pool = Arc::new(Slow::default());
        let slots = ChunkSlots {
            store: Arc::new(NullStore),
            codec: Arc::new(NullCodec),
            generator: Arc::new(Blank(info.clone())),
            light: Arc::new(NoLight),
            executor: pool.clone(),
        };
        let settings = ChunkSettings {
            view_distance: 6,
            simulation_distance: 6,
            max_jobs: 4,
            vanilla_feature_order: false,
            ..ChunkSettings::default()
        };
        let mut chunks = Chunks::new(info, settings, slots);
        let level = chunks.player_ticket_level();
        let ticket = chunks.add_ticket(FLYER, level);
        let flyer = Flyer {
            ticket,
            center: FLYER,
            focus: FLYER,
        };
        chunks.set_flyers(RADIUS, &[flyer]);
        (chunks, pool, flyer)
    }

    /// One tick after the pool ran `jobs` jobs.
    fn step(chunks: &mut Chunks, pool: &Slow, jobs: usize) {
        pool.run(jobs);
        chunks.tick();
        chunks.end_tick();
    }

    /// One tick after the pool ran everything, also what finished jobs started.
    fn drain(chunks: &mut Chunks, pool: &Slow) {
        while !pool.0.lock().unwrap().is_empty() {
            pool.run(usize::MAX);
            chunks.pump();
        }
        chunks.tick();
        chunks.end_tick();
    }

    fn full_within(chunks: &Chunks, center: ChunkPos, radius: i32) -> bool {
        (-radius..=radius).all(|dx| {
            (-radius..=radius).all(|dz| chunks.is_full(ChunkPos::new(center.x + dx, center.z + dz)))
        })
    }

    /// Under overload the flyer's radius fills first and nothing another ticket needs waits;
    /// once the jobs keep up, the rest of the view fills in and the parking ends.
    #[test]
    fn overloaded_flyer_fills_its_radius_first_then_the_rest() {
        let (mut chunks, pool, _) = world();
        let forced = ChunkPos::new(6, 0);
        chunks.add_ticket(forced, 31);
        let mut parked_seen = false;
        for _ in 0..20_000 {
            step(&mut chunks, &pool, 3);
            let parked = &chunks.flyers.parked;
            parked_seen |= !parked.is_empty();
            assert!(
                parked
                    .iter()
                    .all(|pos| pos.chessboard_distance(FLYER) > i32::from(RADIUS))
            );
            assert!(parked.iter().all(|pos| pos.chessboard_distance(forced) > 3));
            if full_within(&chunks, FLYER, i32::from(RADIUS)) && full_within(&chunks, forced, 2) {
                break;
            }
        }
        assert!(parked_seen && chunks.parks_flyer_chunks());
        assert!(full_within(&chunks, FLYER, i32::from(RADIUS)));
        assert!(full_within(&chunks, forced, 2));
        // The view's edge is not there yet.
        assert!(!full_within(&chunks, FLYER, 8));
        // Room again: everything follows.
        for _ in 0..100 {
            drain(&mut chunks, &pool);
        }
        assert!(!chunks.parks_flyer_chunks());
        assert!(chunks.flyers.parked.is_empty());
        assert!(full_within(&chunks, FLYER, 8));
    }

    /// Switched off, the parked chunks go at once.
    #[test]
    fn radius_off_lets_every_parked_chunk_go() {
        let (mut chunks, pool, _) = world();
        for _ in 0..20_000 {
            step(&mut chunks, &pool, 3);
            if !chunks.flyers.parked.is_empty() {
                break;
            }
        }
        assert!(!chunks.flyers.parked.is_empty());
        chunks.set_flyers(0, &[]);
        assert!(chunks.flyers.parked.is_empty() && !chunks.parks_flyer_chunks());
        for _ in 0..10 {
            drain(&mut chunks, &pool);
        }
        assert!(full_within(&chunks, FLYER, 8));
    }

    /// A job step a chunk no longer needs after its level rose is skipped if it did not
    /// start.
    #[test]
    fn steps_beyond_the_new_requirement_are_skipped() {
        let (mut chunks, pool, flyer) = world();
        chunks.set_flyers(0, &[]);
        chunks.remove_ticket(flyer.ticket);
        let pos = ChunkPos::new(30, 0);
        let ticket = chunks.add_ticket(pos, 33);
        let ring = ChunkStatus::around_full(1);
        let mut held = None;
        for _ in 0..20_000 {
            pool.run(3);
            chunks.tick();
            if let Some(holder) = chunks.holders.get(&pos)
                && holder.busy
                && holder.planned > ring
                && holder.unneeded.is_some()
            {
                held = holder.planned;
                break;
            }
        }
        let step = held.expect("a held step");
        // Only the ring around the full chunk next to it from now on.
        chunks.add_ticket(ChunkPos::new(pos.x + 1, pos.z), 33);
        chunks.remove_ticket(ticket);
        chunks.tick();
        let holder = chunks.holders.get(&pos).expect("kept");
        assert_eq!(super::required_status(holder.level), ring);
        let unneeded = holder.unneeded.as_ref().expect("in flight");
        assert!(unneeded.load(std::sync::atomic::Ordering::Relaxed));
        pool.run(usize::MAX);
        chunks.tick();
        let status = chunks
            .holders
            .get(&pos)
            .and_then(crate::chunks::Holder::status);
        assert!(status < Some(step), "{status:?} {step:?}");
    }
}
