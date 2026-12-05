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

/// `MinecraftServer.setInitialSpawn` of a new world: the generator's origin chunk (the noise
/// spawn search), then the first chunk with a respawn column in a spiral of 11 × 11 chunks
/// around it. `flat_height` is the flat generator's layer height (`getSpawnHeight`).
pub(super) fn initial_spawn(
    worlds: &mut [ServerWorld],
    global: &crate::global::Global,
    flat_height: Option<i32>,
) {
    let Some(world) = worlds.first_mut() else {
        return;
    };
    let spawn = world.search_initial_spawn(flat_height);
    log::info!(
        "Spawn of the new world: {}, {}, {}",
        spawn.x,
        spawn.y,
        spawn.z
    );
    global.level.set_spawn(soulshale_storage::level_dat::Spawn {
        dimension: "minecraft:overworld".to_owned(),
        pos: [spawn.x, spawn.y, spawn.z],
        yaw: 0.0,
        pitch: 0.0,
    });
    let at = soulshale_base::Vec3::new(
        f64::from(spawn.x) + 0.5,
        f64::from(spawn.y),
        f64::from(spawn.z) + 0.5,
    );
    global.systems.set_spawn(at);
    for world in worlds.iter_mut() {
        world.players.level.spawn = (at, 0.0);
    }
}
