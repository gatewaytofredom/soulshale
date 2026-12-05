//! `performance.memory.release-when-empty`: what an empty server frees, and when.

use super::Server;
use crate::world::ServerWorld;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Ticks after an empty server released its memory until what that freed (also in jobs that
/// were still running) is handed back to the system.
const EMPTY_RELEASE_SETTLE_TICKS: u32 = 100;
/// Ticks after the start until a server nobody joined yet releases its memory the first time
/// (`performance.memory.release-when-empty`): the start's world generation is over by then.
pub(super) const START_RELEASE_TICKS: u64 = 40;
/// Ticks after a server-list ping without a join during which an empty server does not release
/// its memory again: clients refresh the list every few minutes, and every release would make
/// the next ping read the advancements and build the spawn generator again.
const HINT_HOLD_TICKS: u64 = 5 * 60 * 20;

impl Server {
    /// A tick without worlds: while the server is paused (`joins`: players may still join) and
    /// while `soulshale plugins reload` runs, where worlds and joins wait until the hosted
    /// plugins are enabled again, so no player acts while their protection is off (like
    /// Paper, which does not tick during a reload). Console commands and global tasks run.
    pub(super) fn held_tick(&mut self, started: u64, joins: bool) {
        self.global_pre_phase();
        if joins {
            self.joins_this_tick = 0;
            self.accept_joins();
        }
        self.leave_held_tick(started);
    }

    /// Ends a tick that ran no world.
    pub(super) fn leave_held_tick(&mut self, started: u64) {
        let clock = self.global.clock;
        if self.global.diagnostics.profiler.is_active() {
            // A profile ends while paused too; the held ticks run no world.
            let spent = Duration::from_nanos(clock.now().saturating_sub(started));
            self.profile_tick(crate::profiler::ServerLaps {
                before: spent,
                worlds: Duration::ZERO,
                after: Duration::ZERO,
                total: spent,
            });
        }
        self.heartbeat.leave();
        self.budget.leave_tick(clock.now().saturating_sub(started));
        self.watch.progress.store(clock.now(), Ordering::Relaxed);
    }

    /// Counts the ticks the server is empty, towards `pause-when-empty-seconds`. Plugins'
    /// chunk work (pregeneration) counts as activity; without plugins it never is.
    pub(super) fn count_empty_tick(&mut self) {
        let plugin_work = self.global.plugin_chunk_work.swap(false, Ordering::Relaxed);
        if self.global.players.count() == 0
            && !self.global.tick_rate().is_sprinting()
            && !plugin_work
        {
            self.empty_ticks += 1;
        } else {
            self.empty_ticks = 0;
        }
    }

    /// `performance.memory.release-when-empty`: after that time without players (and again
    /// every such interval while the server stays empty; the first time soon after the start
    /// if nobody joined) the worlds free what they can build again, and a little later the
    /// allocator hands the freed memory back to the system.
    pub(super) fn release_memory_when_empty(&mut self) {
        if self.empty_ticks == 0 {
            self.memory_settle_ticks = 0;
            return;
        }
        if self.memory_settle_ticks > 0 {
            self.memory_settle_ticks -= 1;
            if self.memory_settle_ticks == 0 {
                // On this thread: nobody is online to notice, and the workers stay untouched.
                self.budget.release_idle_memory();
            }
        }
        let Some(seconds) = self.config.server.memory.release_when_empty.get() else {
            return;
        };
        // Nobody joined since the start while the server was empty for every tick so far.
        let after_start =
            self.empty_ticks == START_RELEASE_TICKS && self.tick_count < self.empty_ticks;
        if !after_start && !self.empty_ticks.is_multiple_of(u64::from(seconds) * 20) {
            return;
        }
        if self
            .last_join_hint
            .is_some_and(|hint| self.tick_count.saturating_sub(hint) < HINT_HOLD_TICKS)
        {
            // Someone is watching the server list: keep what a join needs instead of building
            // it again after every ping.
            return;
        }
        log::debug!("Server empty: releasing memory");
        self.global.templates.trim();
        self.global.systems.release_advancements();
        self.compute.release_memory();
        let keep_generators = self.budget.keeps_rebuildable();
        for id in self.loaded_worlds() {
            self.run_in_world(
                id,
                Box::new(move |w: &mut ServerWorld| w.release_memory(keep_generators)),
            );
        }
        self.memory_settle_ticks = EMPTY_RELEASE_SETTLE_TICKS;
        self.generators_released = !keep_generators;
    }
}

#[cfg(test)]
#[path = "pause_tests.rs"]
mod pause_tests;

#[cfg(test)]
#[path = "pregen_tests.rs"]
mod pregen_tests;
