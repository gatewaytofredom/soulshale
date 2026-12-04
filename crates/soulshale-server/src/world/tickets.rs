//! The players' chunk tickets: one load and one simulation ticket per view centre, and
//! `performance.chunks.player-max-load-rate` (Paper's per-player chunk load rate): a moving
//! player's tickets follow it only as fast as the chunks entering its view fit into the rate.

use soulshale_base::ChunkPos;
use soulshale_base::hash::FxHashMap;
use soulshale_config::WorldRules;
use soulshale_world::chunks::{Chunks, TicketId};
use soulshale_world::entity::EntityId;

/// One player's step of [`super::ServerWorld::update_player_tickets`]: its load and simulation
/// tickets at its view centre, moved there only when `moved` (`ChunkMap.move`) or when it has
/// none yet.
pub(super) fn place_player_tickets(
    chunks: &mut Chunks,
    centers: &mut FxHashMap<ChunkPos, (u32, TicketId, TicketId)>,
    player_tickets: &mut FxHashMap<EntityId, ChunkPos>,
    id: EntityId,
    player: &soulshale_game::player::PlayerData,
    spectators_generate_chunks: bool,
    moved: bool,
) {
    // `ChunkMap.removeEntity` → `updatePlayerStatus(false)`: a dead player removed at the end
    // of `tickDeath` holds no tickets until it respawns.
    if player.survival.removed
        || !spectators_generate_chunks && player.game_mode == soulshale_config::GameMode::Spectator
    {
        if let Some(old) = player_tickets.remove(&id) {
            chunks.remove_spawn_player(old);
            release_center(chunks, centers, old);
        }
        return;
    }
    let center = player.chunk_view.center;
    let old = player_tickets.get(&id).copied();
    if old == Some(center) || old.is_some() && !moved {
        return;
    }
    player_tickets.insert(id, center);
    // `ChunkMap.move`: `removePlayer` at the old chunk, then `addPlayer` at the new one.
    if let Some(old) = old {
        chunks.remove_spawn_player(old);
    }
    chunks.add_spawn_player(center);
    let alone = old.and_then(|old| {
        centers
            .get(&old)
            .is_some_and(|entry| entry.0 == 1)
            .then_some(old)
    });
    if let Some(entry) = centers.get_mut(&center) {
        entry.0 += 1;
    } else if let Some(old) = alone {
        // The only player at its old centre: move those tickets, touching only the chunks
        // whose level changes.
        if let Some(entry) = centers.remove(&old) {
            chunks.move_ticket(entry.1, center);
            chunks.move_simulation_ticket(entry.2, center);
            centers.insert(center, entry);
        }
        return;
    } else {
        let ticket = chunks.add_ticket(center, chunks.player_ticket_level());
        let sim = chunks.add_simulation_ticket(center, chunks.player_simulation_level());
        centers.insert(center, (1, ticket, sim));
    }
    // The new tickets first, then the old ones: chunks in both views stay loaded.
    if let Some(old) = old {
        release_center(chunks, centers, old);
    }
}

/// Drops one player from the tickets at `pos`; the last one removes them.
pub(super) fn release_center(
    chunks: &mut Chunks,
    centers: &mut FxHashMap<ChunkPos, (u32, TicketId, TicketId)>,
    pos: ChunkPos,
) {
    if let Some(entry) = centers.get_mut(&pos) {
        entry.0 = entry.0.saturating_sub(1);
        if entry.0 == 0 {
            let (_, ticket, sim) = *entry;
            centers.remove(&pos);
            chunks.remove_ticket(ticket);
            chunks.remove_simulation_ticket(sim);
        }
    }
}

/// The load budgets of the players of one world.
#[derive(Debug, Default)]
pub(super) struct LoadRates {
    /// Chunks the player may load now (at most one second of the rate; below zero while it
    /// pays off a move larger than the rate) and whether its
    /// tickets wait behind its view centre.
    budgets: FxHashMap<EntityId, (f32, bool)>,
    /// Chunks per second; `None` = off.
    rate: Option<f32>,
}

impl LoadRates {
    /// With the limit of `performance.chunks.player-max-load-rate`.
    pub(super) fn new(rules: &WorldRules) -> LoadRates {
        let mut rates = LoadRates::default();
        rates.set_rules(rules);
        rates
    }

    /// Takes the limit of `performance.chunks.player-max-load-rate`.
    pub(super) fn set_rules(&mut self, rules: &WorldRules) {
        self.rate = rules.chunks.max_load_rate.get().map(f32::from);
        if self.rate.is_none() {
            self.budgets.clear();
        }
    }

    /// Once per tick and player with tickets at `old`: whether its tickets move to the centre
    /// of its view now. `moved`: the server took a client move this tick (Vanilla moves the
    /// tickets only then). Without a limit, `moved`. A first ticket, a jump beyond the view
    /// and a ticket that already is at the centre are not limited; a ticket held back follows
    /// without waiting for the next client move.
    pub(super) fn allows(
        &mut self,
        id: EntityId,
        old: Option<ChunkPos>,
        center: ChunkPos,
        view_distance: i32,
        moved: bool,
    ) -> bool {
        let Some(rate) = self.rate else {
            return moved;
        };
        let entry = self.budgets.entry(id).or_insert((rate, false));
        entry.0 = (entry.0 + rate / 20.0).min(rate);
        let Some(old) = old else {
            return moved;
        };
        if old == center || !moved && !entry.1 {
            entry.1 = false;
            return moved;
        }
        let side = i64::from(view_distance.max(0)) * 2 + 1;
        let dx = i64::from(old.x.abs_diff(center.x));
        let dz = i64::from(old.z.abs_diff(center.z));
        if dx >= side || dz >= side {
            entry.1 = false;
            return true;
        }
        // The chunks of the new square that the old one did not hold.
        let entering = side * side - (side - dx) * (side - dz);
        #[allow(
            clippy::cast_precision_loss,
            reason = "at most (2 * 32 + 1)² = 4225 chunks, exact in f32"
        )]
        let cost = entering as f32;
        // A rate below one row of chunks moves the tickets once its budget is full and pays
        // the rest off later, so the long-run rate holds.
        if entry.0 >= cost.min(rate) {
            entry.0 -= cost;
            entry.1 = false;
            true
        } else {
            entry.1 = true;
            false
        }
    }

    /// Forgets the players that are gone.
    pub(super) fn retain(&mut self, alive: impl Fn(EntityId) -> bool) {
        if !self.budgets.is_empty() {
            self.budgets.retain(|&id, _| alive(id));
        }
    }
}
