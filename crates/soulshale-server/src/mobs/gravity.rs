//! The tick of falling blocks and primed TNT in a world's entity tick.

use soulshale_data::entity::ids;
use soulshale_game::block::falling;
use soulshale_game::entities::Entities;
use soulshale_game::level::Level;
use soulshale_game::portal;
use soulshale_world::entity::EntityId;

use super::{END_DIMENSION, WorldMobs};
use crate::global::Global;
use crate::survival::WorldSurvival;

impl WorldMobs {
    /// `FallingBlockEntity.tick` or `PrimedTnt.tick` of `id` with the level's entities taken
    /// out as `ents`; returns them. TNT handles the portal before it moves, a falling block
    /// right after (inside [`falling::resume_tick`]).
    pub(super) fn tick_gravity_entity(
        &mut self,
        level: &mut Level,
        mut ents: Entities,
        survival: &mut WorldSurvival,
        global: &Global,
        dimension: &str,
        id: EntityId,
    ) -> Entities {
        let in_end = dimension == END_DIMENSION;
        let falling = ents
            .store
            .get(id)
            .is_some_and(|e| e.kind() == ids::FALLING_BLOCK);
        if !falling && portal::tick_portal(level, &mut ents, id, in_end, &mut self.cx.travel) {
            return ents;
        }
        level.entities = ents;
        if falling {
            // The entities a landing block hurts take the damage before it lands.
            if let Some(resume) = falling::tick_until_hurt(level, id, in_end, &mut self.cx) {
                self.apply_explosion_hurts(level, survival, global, dimension);
                falling::resume_tick(level, id, resume, in_end, &mut self.cx);
            }
        } else {
            soulshale_game::entities::tick_entity(level, id, ids::TNT);
        }
        self.apply_explosion_hurts(level, survival, global, dimension);
        self.apply_actions(level, survival, global, dimension);
        let mut ents = std::mem::take(&mut level.entities);
        if !falling {
            portal::enter_portals(level, &mut ents, id, &mut self.cx.gateways);
        }
        ents
    }
}
