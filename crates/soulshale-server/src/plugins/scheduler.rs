//! `soulshale.scheduler` for plugins (ABI 2): the owner of an entity.

use soulshale_abi::v2::{BlockPos, Owner, Uuid, WorldHandle, owner};
use soulshale_plugin_host::v2::{Caller, Error, Result, SchedulerGlobal};

use super::Services;

impl SchedulerGlobal for Services {
    /// The entity owner of `entity`: its world is known for online players; other entities
    /// are found by the scheduler when their task runs (the server keeps no index of every
    /// entity across worlds).
    fn of_entity(&self, _caller: &Caller<'_>, entity: Uuid) -> Result<Owner> {
        let global = self.global.upgrade().ok_or_else(Error::wrong_phase)?;
        let world = global
            .players
            .world_of(crate::player_list::Uuid(entity.to_u128()))
            .map_or(WorldHandle::NONE, |w| WorldHandle {
                index: u32::from(w.0),
                generation: 0,
            });
        Ok(Owner {
            kind: owner::ENTITY,
            world,
            pos: BlockPos { x: 0, y: 0, z: 0 },
            entity,
        })
    }
}
