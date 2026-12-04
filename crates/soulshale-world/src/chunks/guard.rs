//! Chunk steps that fail: a panicking step must not leave its chunks busy for ever (#607).

use std::panic::{AssertUnwindSafe, catch_unwind};

use soulshale_base::ChunkPos;
use std::sync::Arc;

use soulshale_chunk::slots::{ChunkGenerator, ChunkStatus, Neighbours, ProtoChunk};

/// Runs a step of chunk `pos` towards `status`. If it panics, the error is logged with the
/// chunk and the job goes on as if the step had changed nothing: the chunks a step works on
/// change only when it ends (the generator puts its results back last), so the chunk keeps
/// what it had and moves on to full instead of waiting for ever, also after every restart.
pub(super) fn run(pos: ChunkPos, status: ChunkStatus, step: impl FnOnce()) {
    if let Err(payload) = catch_unwind(AssertUnwindSafe(step)) {
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".to_owned());
        log::error!(
            "Step {status:?} of chunk {}, {} failed; the chunk goes on without it: {message}",
            pos.x,
            pos.z
        );
    }
}

/// [`run`] of the generator's step `status` for the job of chunk `pos`.
pub(super) fn generate(
    generator: &dyn ChunkGenerator,
    pos: ChunkPos,
    status: ChunkStatus,
    targets: &mut [ProtoChunk],
    neighbours: &mut [Arc<ProtoChunk>],
) {
    run(pos, status, || {
        generator.generate(status, targets, &mut Neighbours::new(neighbours));
    });
}
