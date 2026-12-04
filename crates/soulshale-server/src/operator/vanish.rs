//! Vanish (`/soulshale vanish`): a vanished player's entity is hidden by default (what
//! Bukkit's `isVisibleByDefault` and `canSee` read), it is off the tab lists, the server list's
//! count and sample, and joins and leaves without a message. Players with
//! `soulshale.command.vanish.see` still see it. The vanished players are kept across restarts.

use soulshale_game::commands::SoulshaleOp;
use soulshale_game::player::Connection;
use soulshale_protocol::packets::play::clientbound::PlayerInfoRemove;
use soulshale_protocol::types::Uuid as WireUuid;
use soulshale_world::entity::EntityFlags;

use crate::global::Global;
use crate::player_list::Uuid;

/// Whether a player sees vanished players: the permission plugin's answer, else operators of
/// the node's default level.
pub(crate) fn sees(global: &Global, uuid: u128) -> bool {
    let (node, level) = SoulshaleOp::VANISH_SEE;
    let op_level = global.access.op_level(uuid);
    global
        .plugins
        .permission_answer(uuid, node, op_level.is_some())
        .unwrap_or_else(|| op_level.is_some_and(|l| l >= level))
}

/// A joining player (in its world, before the tab list goes out): whether it is vanished (it
/// joins without a message). Costs one flag test while nobody is vanished.
pub(crate) fn on_join(global: &Global, uuid: u128, connection: &mut Connection) -> bool {
    let chunks = &mut connection.chunks;
    if !global.players.any_vanished() {
        return false;
    }
    let vanished = global.players.is_vanished(uuid);
    let sees = sees(global, uuid);
    chunks.vanish.vanished = vanished;
    chunks.vanish.sees = sees;
    global.players.set_sees_vanished(Uuid(uuid), sees);
    vanished
}

/// Restores the vanished players of the state file at the start.
pub(crate) fn restore(global: &Global) {
    for uuid in global.operator.take_restored_vanished() {
        global.players.set_vanished(uuid, true);
    }
}

/// What [`set`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Changed,
    Unchanged,
    /// A plugin cancelled it (`PLAYER_VANISH`).
    Cancelled,
}

/// Vanishes a player (online or not) or shows it again. Runs on the global owner.
pub(crate) fn set(global: &Global, uuid: u128, vanished: bool) -> Outcome {
    if global.players.is_vanished(uuid) == vanished {
        return Outcome::Unchanged;
    }
    if !super::events::vanish(global, uuid, vanished) {
        return Outcome::Cancelled;
    }
    global.players.set_vanished(uuid, vanished);
    global.operator.save(&global.players.vanished());
    refresh(global, uuid, vanished);
    Outcome::Changed
}

/// Applies a change of `uuid`: who sees vanished players, its entity's default and the tab
/// lists of the players that do not see it.
fn refresh(global: &Global, uuid: u128, vanished: bool) {
    let players = global.players.snapshot();
    let mut seeing = Vec::with_capacity(players.len());
    for p in &players {
        let sees = sees(global, p.uuid.0);
        global.players.set_sees_vanished(p.uuid, sees);
        seeing.push((p.uuid.0, sees));
    }
    let entry = global
        .players
        .info_entries()
        .into_iter()
        .find(|e| e.uuid == uuid);
    for p in &players {
        if p.uuid.0 == uuid || seeing.iter().any(|&(u, s)| u == p.uuid.0 && s) {
            continue;
        }
        if vanished {
            p.sink.send(&PlayerInfoRemove {
                ids: vec![WireUuid(uuid)],
            });
        } else if let Some(entry) = &entry {
            p.sink
                .send(&soulshale_game::player::join::player_info_add([entry]));
        }
    }
    for world in global.dimensions.worlds() {
        let seeing = seeing.clone();
        global.run_in_world(world, move |w| {
            let entities = w.entities_mut();
            let ids: Vec<(soulshale_world::entity::EntityId, u128)> = entities
                .players
                .iter()
                .filter_map(|(id, _)| entities.store.get(id).map(|e| (id, e.uuid())))
                .collect();
            for (id, player_uuid) in ids {
                let Some(player) = entities.player_mut(id) else {
                    continue;
                };
                let chunks = &mut player.connection.chunks;
                if let Some(&(_, sees)) = seeing.iter().find(|&&(u, _)| u == player_uuid) {
                    chunks.vanish.sees = sees;
                }
                if player_uuid == uuid {
                    chunks.vanish.vanished = vanished;
                }
                // `ChunkMap.updatePlayer` for every entity: the views are checked again.
                player.connection.movement.chunk_move = true;
            }
            if !vanished
                && let Some(id) = entities.player_by_uuid(uuid)
                && let Some(mut e) = entities.store.get_mut(id)
            {
                e.set_flags(EntityFlags::HIDDEN_BY_DEFAULT, false);
            }
        });
    }
}

/// Whether the source may vanish another player (`soulshale.command.vanish.others`).
pub(crate) fn others_requirement() -> soulshale_command::Requirement {
    let (node, level) = SoulshaleOp::VANISH_OTHERS;
    soulshale_command::Requirement {
        level,
        permission: Some(node),
        node_decides: true,
    }
}
