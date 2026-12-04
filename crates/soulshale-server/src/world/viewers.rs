//! The players the entity tracker sends to this tick ([`Viewer`]s) and what
//! `ServerPlayer.broadcastToPlayer` reads of them.

use soulshale_config::GameMode;
use soulshale_world::entity::EntityFlags;
use soulshale_world::tracking::Viewer;

use super::ServerWorld;

impl ServerWorld {
    /// Fills this tick's viewers and the players that moved to another chunk (anew), and
    /// updates the players' spectator flags the tracker reads.
    pub(super) fn collect_viewers(&mut self) {
        self.viewers.clear();
        self.moved_viewers.clear();
        let ents = &mut self.level.entities;
        for (entity, player) in ents.players.iter_mut() {
            // What `ServerPlayer.broadcastToPlayer` reads of the player.
            if let Some(mut e) = ents.store.get_mut(entity) {
                let spectator = player.game_mode == GameMode::Spectator;
                e.set_flags(EntityFlags::SPECTATOR, spectator);
                e.set_flags(
                    EntityFlags::CAMERA_ELSEWHERE,
                    spectator && player.connection.camera.is_some(),
                );
                let chunks = &player.connection.chunks;
                e.set_flags(
                    EntityFlags::VIEW_FILTERED,
                    !chunks.entity_overrides.is_empty() || chunks.vanish.sees,
                );
                // A vanished player is hidden by default; seers see it through `shown`.
                if chunks.vanish.vanished {
                    e.set_flags(EntityFlags::HIDDEN_BY_DEFAULT, true);
                }
            }
            let view_center = player.chunk_view.center;
            self.viewers.push(Viewer {
                entity,
                view_center,
                view_distance: player.chunk_view.view_distance,
                sent_radius: player.connection.chunks.sent_radius(view_center),
            });
            if std::mem::take(&mut player.connection.movement.chunk_move) {
                self.moved_viewers.push(entity);
            }
        }
    }

    /// [`soulshale_world::tracking::TrackerInput::shown`]: whether a plugin told the player to
    /// see the entity with this UUID (`Player.showEntity` / `hideEntity`).
    pub(super) fn shown(
        entities: &soulshale_game::entities::Entities,
        viewer: soulshale_world::entity::EntityId,
        uuid: u128,
    ) -> Option<bool> {
        let player = entities.player(viewer)?;
        let chunks = &player.connection.chunks;
        if let Some(&shown) = chunks.entity_overrides.get(&uuid) {
            return Some(shown);
        }
        // `soulshale.command.vanish.see`: vanished players stay visible.
        if chunks.vanish.sees
            && entities
                .player_by_uuid(uuid)
                .and_then(|id| entities.player(id))
                .is_some_and(|p| p.connection.chunks.vanish.vanished)
        {
            return Some(true);
        }
        None
    }
}
