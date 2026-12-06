//! The [`MobContext`] of a tiled zone's job: what the world's lends a zone (the tick's
//! environment and settings, a share of the path budget, the waiting searches of its mobs),
//! and what a zone gives back at the join (queued world changes, searches, requests).

use soulshale_world::entity::EntityId;

use super::MobContext;

impl MobContext {
    /// One context per zone of a tiled round; `zone_of` places the mobs whose waiting path
    /// searches move along. The path budget is shared out evenly with the world's.
    pub fn split_zones(
        &mut self,
        count: usize,
        zone_of: impl Fn(EntityId) -> Option<usize>,
    ) -> Vec<MobContext> {
        let share = self.path_budget / (count as u64 + 1);
        if self.path_budget != u64::MAX {
            self.path_budget -= share * count as u64;
        }
        let budget = if self.path_budget == u64::MAX {
            u64::MAX
        } else {
            share
        };
        self.paths
            .split_zones(count, zone_of)
            .into_iter()
            .map(|paths| MobContext {
                team_push: self.team_push.clone(),
                paths,
                env: self.env,
                settings: self.settings,
                path_budget: budget,
                has_players: self.has_players,
                sensor_range: self.sensor_range,
                ..MobContext::default()
            })
            .collect()
    }

    /// Takes a zone's context back: its queued world changes and requests follow the world's
    /// (the caller applies the actions), its path searches join the world's queue.
    pub fn absorb(&mut self, mut zone: MobContext) {
        self.paths.absorb(std::mem::take(&mut zone.paths));
        self.actions.append(&mut zone.actions);
        self.block_causes.append(&mut zone.block_causes);
        self.discarded.append(&mut zone.discarded);
        self.dragon_events.append(&mut zone.dragon_events);
        self.menus.append(&mut zone.menus);
        self.gateways.append(&mut zone.gateways);
        self.travel.append(&mut zone.travel);
        self.boss_bars.extend(zone.boss_bars.drain());
    }
}
