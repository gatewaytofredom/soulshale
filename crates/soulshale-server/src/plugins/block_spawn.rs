//! Block entity NBT (`/data`) and the world spawn (`/setworldspawn`) for plugins.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Vanilla's numeric casts: `as` truncates, saturates and rounds like Java's primitive conversions"
)]

use super::ReadWorld;

use soulshale_abi::status;
use soulshale_base::{BlockPos, Vec3};
use soulshale_nbt::Compound;
use soulshale_plugin_host::Location;

use super::PluginWorld;

type Result<T> = std::result::Result<T, i32>;

/// `FoodData`'s exhaustion cap.

pub(super) fn block_entity_nbt(w: &impl ReadWorld, [x, y, z]: [i32; 3]) -> Result<Compound> {
    w.level()?
        .block_entity_nbt(BlockPos::new(x, y, z))
        .ok_or(status::NOT_FOUND)
}

/// `/data merge block`.
pub(super) fn merge_block_entity_nbt(
    w: &mut PluginWorld<'_>,
    [x, y, z]: [i32; 3],
    nbt: &Compound,
) -> Result<()> {
    let pos = BlockPos::new(x, y, z);
    let level = w.0.level_mut();
    let old = level.block_entity_nbt(pos).ok_or(status::NOT_FOUND)?;
    let mut merged = old.clone();
    crate::commands::merge_compound(&mut merged, nbt);
    // A foreign key (Bukkit's persistent data) is the plugin's whole value: it replaces the old
    // one, so a removed persistent data key goes; an empty compound removes the key.
    for (key, value) in nbt.iter() {
        if soulshale_game::level::block_entity::foreign_key(key) {
            merged.insert(key, value.clone());
        }
    }
    if merged == old || level.load_block_entity_nbt(pos, &merged) {
        Ok(())
    } else {
        Err(status::INVALID_ARGUMENT)
    }
}

/// The world's spawn, where players without a respawn point appear in it.
pub(crate) fn spawn(w: &PluginWorld<'_>) -> Location {
    let (pos, yaw) = w.0.players.level.spawn;
    Location {
        world: u32::from(w.0.id().0),
        pos: [pos.x, pos.y, pos.z],
        yaw,
        pitch: 0.0,
    }
}

/// Sets the world's spawn: an extra world's own, else the server's (`/setworldspawn`).
pub(crate) fn set_spawn(w: &mut PluginWorld<'_>, pos: [f64; 3], yaw: f32, pitch: f32) {
    let id = w.0.id();
    let block = BlockPos::new(
        pos[0].floor() as i32,
        pos[1].floor() as i32,
        pos[2].floor() as i32,
    );
    if w.1.dimensions.folder(id).is_some() {
        w.0.players.level.spawn = (
            Vec3::new(
                f64::from(block.x) + 0.5,
                f64::from(block.y),
                f64::from(block.z) + 0.5,
            ),
            yaw,
        );
        return;
    }
    let dimension = w.1.dimensions.name_or_overworld(id).to_owned();
    crate::commands::world_cmd::set_respawn(w.1, &dimension, block, yaw, pitch);
}
