//! What the chunks do while no job is in flight: free the job buffers (#291) and move the data
//! of the loaded chunks into fresh memory once many chunks unloaded (#508).

use std::sync::Arc;

use soulshale_base::ChunkPos;

use super::Chunks;
use super::cold::Slot;

/// Ticks without a chunk job after which the slots' job buffers are freed (30 s), and again
/// every such interval while no job runs.
const IDLE_TRIM_TICKS: u64 = 30 * 20;

/// Chunks compacted per tick: about 50 KiB each, so a round costs the tick well under a
/// millisecond however many chunks are loaded.
const COMPACT_PER_TICK: usize = 32;

/// The idle state of a world's chunks.
#[derive(Debug, Default)]
pub(super) struct Idle {
    /// The last tick a job was in flight.
    last_busy: u64,
    /// The job buffers were freed since the last job.
    trimmed: bool,
    /// Chunks unloaded since the last compaction round started.
    pub(super) unloaded: usize,
    /// Chunks the running compaction round has still to copy.
    queue: Vec<ChunkPos>,
}

impl Chunks {
    /// Frees the job buffers of the generator and the light engine once no job has been in
    /// flight for [`IDLE_TRIM_TICKS`], and again every such interval while none is: chunks
    /// unloaded meanwhile hand their dense section arrays back to the generator's pool.
    ///
    /// Then, if at least as many chunks unloaded since the last round as are loaded now (a
    /// player flew through new terrain and stopped), the loaded chunks are compacted
    /// ([`soulshale_chunk::chunk::Chunk::compact`]), a few per tick: their arrays were spread
    /// over allocator pages that the unloaded chunks shared, which stayed resident for them
    /// (after a fast flight about as much memory as the loaded chunks hold); the copies fill
    /// pages together and the old pages go back to the system.
    pub(super) fn trim_when_idle(&mut self) {
        if self.in_flight > 0 {
            self.idle.last_busy = self.tick;
            self.idle.trimmed = false;
            return;
        }
        let idle = self.tick - self.idle.last_busy;
        if idle < IDLE_TRIM_TICKS {
            return;
        }
        if !self.idle.trimmed || idle.is_multiple_of(IDLE_TRIM_TICKS) {
            self.idle.trimmed = true;
            self.slots.generator.trim_idle();
            self.slots.light.release_memory();
            if self.idle.queue.is_empty() && self.idle.unloaded >= self.holders.len().max(1) {
                self.idle.unloaded = 0;
                self.idle.queue.extend(self.holders.keys().copied());
            }
        }
        self.compact_some();
    }

    /// Compacts the next [`COMPACT_PER_TICK`] chunks of the running round. Chunks a job or a
    /// snapshot holds are skipped; cold chunks keep their packed form.
    fn compact_some(&mut self) {
        if self.idle.queue.is_empty() {
            return;
        }
        let at = self.idle.queue.len().saturating_sub(COMPACT_PER_TICK);
        let batch: Vec<ChunkPos> = self.idle.queue.drain(at..).collect();
        let holders = self.holders.map_mut();
        for pos in batch {
            let Some(holder) = holders.get_mut(&pos) else {
                continue;
            };
            if holder.busy {
                continue;
            }
            if let Slot::Live(chunk) = &mut holder.chunk
                && let Some(chunk) = Arc::get_mut(chunk)
            {
                chunk.chunk.compact();
            }
        }
    }
}
