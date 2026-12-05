//! The step from the start to the first tick: the chunks of the saved tickets
//! (`prepareLevels`) and what came in meanwhile.

use std::time::{Duration, Instant};

use super::Server;
use crate::world::ServerWorld;

impl Server {
    /// What came in while the server started (console input, RCON commands) is taken before
    /// the first tick, so it runs in the first tick like Vanilla's console input (a `tick
    /// freeze` then stops the game from the second tick on).
    pub(super) fn take_startup_messages(&mut self) {
        while let Ok(msg) = self.receiver.try_recv() {
            self.dispatch(msg);
        }
    }
}

/// `MinecraftServer.prepareLevels`: the chunks of the saved tickets (forced chunks, portal
/// tickets) become full before the first tick, so forced chunks tick from the first tick on.
pub(super) fn prepare_levels(worlds: &mut [ServerWorld]) {
    let mut waiting: Vec<&mut ServerWorld> = worlds
        .iter_mut()
        .filter(|w| w.has_saved_tickets())
        .collect();
    if waiting.is_empty() {
        return;
    }
    let started = Instant::now();
    let mut next_report = started + Duration::from_secs(5);
    loop {
        let pending: usize = waiting.iter_mut().map(|w| w.prepare_step()).sum();
        if pending == 0 {
            break;
        }
        if Instant::now() >= next_report {
            log::info!("Loading the chunks of the saved chunk tickets: {pending} left");
            next_report += Duration::from_secs(5);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    log::info!(
        "Loaded the chunks of the saved chunk tickets in {} ms",
        started.elapsed().as_millis()
    );
}

/// Opens the tick log named by `SOULSHALE_TICK_LOG` (relative to the working directory), if set.
pub(super) fn open_tick_log() -> Option<std::io::BufWriter<std::fs::File>> {
    let path = std::env::var_os("SOULSHALE_TICK_LOG")?;
    match std::fs::File::create(&path) {
        Ok(file) => Some(std::io::BufWriter::new(file)),
        Err(e) => {
            log::warn!(
                "Cannot create the tick log {}: {e}",
                std::path::Path::new(&path).display()
            );
            None
        }
    }
}
