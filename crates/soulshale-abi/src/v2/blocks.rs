//! `soulshale.blocks`: blocks of a world on their owner: states, boxes of states, block
//! entities, biomes and light.

use super::prelude::*;

decl! {
    types {}
    consts {
        /// How blocks are changed (`set`, `set_box`).
        pub mod set_mode: u32 {
            /// Vanilla's `setBlock` with neighbour and shape updates.
            UPDATE = 0,
            /// Without neighbour and shape updates (no physics); clients still see the change.
            NO_PHYSICS = 1,
        }
        /// Limits of block boxes.
        pub mod block_limits: u32 {
            /// The most blocks one `get_box` or `set_box` call covers.
            MAX_BOX_VOLUME = 1 << 24,
        }
    }
    structs {
        /// The light at a position.
        pub struct Light {
            /// Sky light, 0 to 15.
            pub sky: u32,
            /// Block light, 0 to 15.
            pub block: u32,
        }
    }
}

output_by_pointer!(Light);

interface! {
    /// Blocks on their owner. States are numeric ([`BlockState`]); `parse_state` and
    /// `state_text` convert them from and to text. Block arrays over a [`BlockBox`] are indexed
    /// `((y - min.y) * size_z + (z - min.z)) * size_x + (x - min.x)`.
    pub interface Blocks = "soulshale.blocks" (2, 0), export soulshale_blocks {
        /// The state of a text (`minecraft:stone`, `minecraft:oak_log[axis=x]`).
        fn parse_state(plugin: PluginId, text: Str) -> BlockState [global];
        /// The text of a state, e.g. `minecraft:oak_log[axis=y]`.
        fn state_text(plugin: PluginId, state: BlockState) -> Str [global];
        /// The block type of a state.
        fn state_type(plugin: PluginId, state: BlockState) -> Key [global];
        /// The state at a position; [`status::NOT_LOADED`] outside loaded chunks.
        fn get(ctx: Ctx, world: WorldHandle, pos: BlockPos) -> BlockState [read(world, pos)];
        /// Sets a state (`mode` from [`set_mode`]); writes whether the block changed.
        fn set(ctx: Ctx, world: WorldHandle, pos: BlockPos, state: BlockState, mode: u32) -> Bool [write(world, pos)];
        /// The states of a box into `out` (its volume, at most
        /// [`block_limits::MAX_BOX_VOLUME`]); [`block_state::NONE`] outside loaded chunks.
        fn get_box(ctx: Ctx, world: WorldHandle, area: BlockBox, out: ItemsMut<BlockState>) [read(world)];
        /// Sets the states of a box (its volume, in array order); entries of
        /// [`block_state::NONE`] and positions outside loaded chunks are skipped. Writes how
        /// many blocks changed.
        fn set_box(ctx: Ctx, world: WorldHandle, area: BlockBox, states: Items<BlockState>, mode: u32) -> u64 [write(world)];
        /// The block entity as `/data get block` shows it, as SNBT; [`status::NOT_FOUND`]
        /// without one.
        fn entity_nbt(ctx: Ctx, world: WorldHandle, pos: BlockPos) -> Str [read(world, pos)];
        /// Merges SNBT into a block entity as `/data merge block`; persistent data
        /// (`PublicBukkitValues`) and other servers' keys replace the old value instead (an
        /// empty compound removes it).
        fn merge_entity_nbt(ctx: Ctx, world: WorldHandle, pos: BlockPos, snbt: Str) [write(world, pos)];
        /// The biome at a position.
        fn biome(ctx: Ctx, world: WorldHandle, pos: BlockPos) -> Key [read(world, pos)];
        /// Sets the biome of a box as `/fillbiome` (loaded chunks; clients get the chunks
        /// again).
        fn set_biome(ctx: Ctx, world: WorldHandle, area: BlockBox, biome: Key) [write(world)];
        /// The sky and block light at a position.
        fn light(ctx: Ctx, world: WorldHandle, pos: BlockPos) -> Light [read(world, pos)];
    }
}

unit!(Blocks);
