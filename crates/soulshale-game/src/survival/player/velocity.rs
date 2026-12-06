//! Bukkit's `PlayerVelocityEvent`, moved out of the parent module to keep it within the file
//! size limit.

use soulshale_world::entity::{EntityFlags, EntityMut};

use super::Env;

/// `ServerEntity.sendChanges` of a hurt player (`hurtMarked`): the velocity its client is about
/// to get, which a plugin may change; cancelled, the client keeps its own.
pub(super) fn hurt_marked(entity: &mut EntityMut<'_>, env: &Env<'_>) {
    if !entity.as_ref().flags().contains(EntityFlags::HURT_MARKED) {
        return;
    }
    let uuid = entity.as_ref().uuid();
    let velocity = entity.as_ref().velocity();
    match crate::gameplay_actions::player_velocity(env.hooks, env.hook_world, uuid, velocity) {
        None => entity.set_flags(EntityFlags::HURT_MARKED, false),
        Some(v) if v != velocity => entity.set_velocity(v),
        Some(_) => {}
    }
}
