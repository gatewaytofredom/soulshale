//! Which world owns what, for the owner checks of ABI 2.

use soulshale_abi::v2::WorldHandle;
use soulshale_plugin_host::v2::{Owned, Subject};

use super::{LevelView, PluginWorld, ReadWorld};

/// Whether a world (`id`, its entities) owns `subject`: today a world owns its blocks and
/// entities.
fn owns(world: &impl ReadWorld, subject: &Subject) -> bool {
    match *subject {
        Subject::World(handle) | Subject::Block(handle, _) => handle.index == world.world_id(),
        Subject::Entity(uuid) => world
            .entities()
            .is_ok_and(|e| e.store.by_uuid(uuid.to_u128()).is_some()),
    }
}

impl Owned for PluginWorld<'_> {
    fn handle(&self) -> WorldHandle {
        WorldHandle {
            index: self.world_id(),
            generation: 0,
        }
    }

    fn owns(&self, subject: &Subject) -> bool {
        owns(self, subject)
    }
}

impl Owned for LevelView<'_> {
    fn handle(&self) -> WorldHandle {
        WorldHandle {
            index: self.world_id(),
            generation: 0,
        }
    }

    fn owns(&self, subject: &Subject) -> bool {
        owns(self, subject)
    }
}
