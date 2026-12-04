//! `soulshale.data`: the plugin's configuration, the server's rules, registries, tags, keys and
//! data packs.

use super::prelude::*;

decl! {
    types {}
    consts {
        /// Flags of [`BlockTypeInfo`].
        pub mod block_type_flag: u32 {
            /// An air block.
            AIR = 1,
            /// Blocks motion (`BlockState.blocksMotion`).
            SOLID = 2,
            /// A redstone conductor (a full, opaque block).
            OCCLUDING = 4,
            /// Ignited by lava.
            FLAMMABLE = 8,
            /// Fire can spread to it (ignite odds above 0).
            BURNABLE = 16,
            /// Falls when unsupported (`Fallable`).
            GRAVITY = 32,
            /// Has a block entity.
            BLOCK_ENTITY = 64,
            /// Replaceable when placing a block.
            REPLACEABLE = 128,
            /// A liquid.
            LIQUID = 256,
            /// Has an item.
            ITEM = 512,
        }
        /// Flags of [`ItemTypeInfo`].
        pub mod item_type_flag: u32 {
            /// Has a default `food` component.
            EDIBLE = 1,
            /// Has a default `jukebox_playable` component (a music disc).
            RECORD = 2,
            /// Has a default `compostable` component.
            COMPOSTABLE = 4,
        }
    }
    structs {
        /// Static facts of a block type (`block_type`).
        pub struct BlockTypeInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// Its default block state.
            pub default_state: BlockState,
            /// The number of its block states.
            pub state_count: u32,
            /// Flags from [`block_type_flag`] (of the default state).
            pub flags: u32,
            /// Destroy time (`-1` for unbreakable blocks).
            pub hardness: f32,
            /// Explosion resistance.
            pub blast_resistance: f32,
            /// Friction (slipperiness).
            pub friction: f32,
            /// Speed factor of entities on it.
            pub speed_factor: f32,
            /// Jump factor of entities on it.
            pub jump_factor: f32,
        }
        /// Static facts of an item type (`item_type`).
        pub struct ItemTypeInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// The default maximum stack size.
            pub max_stack_size: u32,
            /// The default durability, 0 without one.
            pub max_damage: u32,
            /// The default state of the block it places, [`block_state::NONE`] for none.
            pub block_state: BlockState,
            /// Flags from [`item_type_flag`] (of its default components).
            pub flags: u32,
            /// The default rarity: 0 common, 1 uncommon, 2 rare, 3 epic.
            pub rarity: u32,
            /// The `EquipmentSlot` ordinal of the default `equippable` component (mainhand,
            /// offhand, feet, legs, chest, head, body, saddle), `u32::MAX` for none.
            pub equip_slot: u32,
        }
    }
}

output_by_pointer!(BlockTypeInfo, ItemTypeInfo);

interface! {
    /// Configuration, rules, registries, tags, keys and data packs.
    pub interface Data = "soulshale.data" (2, 0), export soulshale_data {
        /// Loads `config.toml` from the data folder; writes `defaults` there first when the
        /// file does not exist. Keys are read with the `config_*` functions.
        fn config_load(plugin: PluginId, defaults: Str) [host];
        /// A string value (dotted key, e.g. `messages.join`).
        fn config_string(plugin: PluginId, key: Str) -> Str [host];
        /// An integer value.
        fn config_int(plugin: PluginId, key: Str) -> i64 [host];
        /// A float value (integers are converted).
        fn config_float(plugin: PluginId, key: Str) -> f64 [host];
        /// A boolean value (0 or 1).
        fn config_bool(plugin: PluginId, key: Str) -> Bool [host];
        /// A value as TOML text (also lists and tables).
        fn config_toml(plugin: PluginId, key: Str) -> Str [host];
        /// Sets a key to a value in TOML (`5`, `"text"`, `[1, 2]`); dotted keys create tables.
        fn config_set(plugin: PluginId, key: Str, toml: Str) [host];
        /// Writes the loaded configuration to `config.toml`.
        fn config_save(plugin: PluginId) [host];
        /// The value of a `soulshale.toml` rule as TOML text (e.g.
        /// `chat.max-pending-messages`).
        fn server_rule(plugin: PluginId, name: Str) -> Str [global];
        /// The key of a name (`minecraft:stone`; without a namespace `minecraft`): the same key
        /// for the same name until the server stops. Any well-formed name has a key, known to the
        /// game or not.
        fn key(plugin: PluginId, name: Str) -> Key [host];
        /// The name of a key.
        fn key_name(plugin: PluginId, key: Key) -> Str [host];
        /// The entry names of a registry (e.g. `minecraft:enchantment`), static or loaded from
        /// the data packs, in protocol id order; [`status::NOT_FOUND`] for an unknown registry.
        fn registry_entries(plugin: PluginId, registry: Str) -> Each<Str> [global];
        /// The data of an entry of a data-driven registry as loaded from the data packs, as
        /// JSON; [`status::NOT_FOUND`] for an unknown registry or entry.
        fn registry_entry(plugin: PluginId, registry: Str, entry: Str) -> Str [global];
        /// The tag names of a registry loaded from the data packs.
        fn registry_tags(plugin: PluginId, registry: Str) -> Each<Str> [global];
        /// The entries of a tag of a registry (resolved); [`status::NOT_FOUND`] for an unknown
        /// registry or tag.
        fn tag_entries(plugin: PluginId, registry: Str, tag: Str) -> Each<Str> [global];
        /// The world's `datapacks` folder.
        fn data_pack_dir(plugin: PluginId) -> Str [global];
        /// The selected data packs in load order (`vanilla`, a feature pack's name,
        /// `file/<name>` for a pack in the folder), as in `level.dat`.
        fn data_packs(plugin: PluginId) -> Each<Str> [global];
        /// Static facts of a block type; [`status::NOT_FOUND`] for an unknown block.
        fn block_type(plugin: PluginId, block: Key) -> BlockTypeInfo [global];
        /// Static facts of an item type; [`status::NOT_FOUND`] for an unknown item.
        fn item_type(plugin: PluginId, item: Key) -> ItemTypeInfo [global];
    }
}

unit!(Data);
