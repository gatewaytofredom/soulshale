//! The players the entity tracker sends to this tick ([`Viewer`]s) and what
//! `ServerPlayer.broadcastToPlayer` reads of them.

use soulshale_config::GameMode;
use soulshale_world::entity::EntityFlags;
use soulshale_world::tracking::Viewer;

use super::ServerWorld;

impl ServerWorld {
    /// Fills this tick's viewers and the players that moved to another chunk, and updates the
    /// players' spectator flags the tracker reads.
    pub(super) fn collect_viewers(&mut self) {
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
}
