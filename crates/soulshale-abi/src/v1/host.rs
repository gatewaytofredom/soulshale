//! ABI 1.x (frozen): the host function table.

#![allow(
    clippy::wildcard_imports,
    reason = "the parts of the frozen ABI 1 name each other's declarations, as the one file they were"
)]

use super::*;

decl! {
    types {

    }
    consts {

    }
    structs {
        /// The host's functions for plugins.
        pub struct HostApi {
            /// Size of this record in bytes.
            pub size: u32,
            /// The host's [`ABI_MAJOR`].
            pub abi_major: u16,
            /// The host's [`ABI_MINOR`].
            pub abi_minor: u16,
            /// Logs a message under the plugin's name (`level` from [`log_level`]).
            pub log: unsafe extern "C" fn(PluginId, u32, Str),
            /// The plugin's data folder (`plugins/<id>/`), created by the host.
            pub data_dir: unsafe extern "C" fn(PluginId, *mut StrBuf) -> Status,
            /// Loads `config.toml` from the data folder; writes `defaults` there first when the
            /// file does not exist. Keys are read with the `config_*` functions.
            pub config_load: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// A string value (dotted key, e.g. `messages.join`).
            pub config_string: unsafe extern "C" fn(PluginId, Str, *mut StrBuf) -> Status,
            /// An integer value.
            pub config_int: unsafe extern "C" fn(PluginId, Str, *mut i64) -> Status,
            /// A float value (integers are converted).
            pub config_float: unsafe extern "C" fn(PluginId, Str, *mut f64) -> Status,
            /// A boolean value (0 or 1).
            pub config_bool: unsafe extern "C" fn(PluginId, Str, *mut u32) -> Status,
            /// The value of a `soulshale.toml` rule as TOML text (e.g. `chat.max-pending-messages`).
            pub server_rule: unsafe extern "C" fn(PluginId, Str, *mut StrBuf) -> Status,
            /// The online players: writes up to `cap` UUIDs and the total count.
            pub online_players: unsafe extern "C" fn(PluginId, *mut Uuid, usize, *mut usize) -> Status,
            /// A player's name.
            pub player_name: unsafe extern "C" fn(PluginId, Uuid, *mut StrBuf) -> Status,
            /// A player's world.
            pub player_world: unsafe extern "C" fn(PluginId, Uuid, *mut u32) -> Status,
            /// Sends a system message (format from [`text_format`]).
            pub player_send_message: unsafe extern "C" fn(PluginId, Uuid, Str, u32) -> Status,
            /// Disconnects a player with a reason (format from [`text_format`]).
            pub player_kick: unsafe extern "C" fn(PluginId, Uuid, Str, u32) -> Status,
            /// Whether a player has a permission node (0 or 1).
            pub player_has_permission: unsafe extern "C" fn(PluginId, Uuid, Str, *mut u32) -> Status,
            /// Sends a system message to every player and the log.
            pub broadcast_message: unsafe extern "C" fn(PluginId, Str, u32) -> Status,
            /// The dimension key of a world; [`status::NOT_FOUND`] past the last world.
            pub world_name: unsafe extern "C" fn(PluginId, u32, *mut StrBuf) -> Status,
            /// The numeric id of a block state (`minecraft:stone`, `minecraft:oak_log[axis=x]`)
            /// in the server's data version, for providers.
            pub block_state_id: unsafe extern "C" fn(PluginId, Str, *mut u32) -> Status,
            /// Runs a console command in the next global phase.
            pub run_command: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// Schedules a task; writes its id.
            pub schedule: unsafe extern "C" fn(PluginId, *const TaskSpec, *mut u64) -> Status,
            /// Cancels a task; its `drop` runs.
            pub cancel_task: unsafe extern "C" fn(PluginId, u64) -> Status,
            /// Subscribes to an event kind with a priority (`load` only).
            pub subscribe: unsafe extern "C" fn(PluginId, u32, i32, EventFn, *mut c_void) -> Status,
            /// Adds a command tree. Since ABI 1.12 also after `load` (Bukkit plugins register
            /// commands when they are enabled): the server adds the trees registered during a
            /// tick at its next tick and sends every player its command tree again. A top-level
            /// name that already exists is skipped; trees cannot be removed (hide them with a
            /// node permission the plugin's permission provider denies).
            pub register_command: unsafe extern "C" fn(PluginId, *const CommandSpec) -> Status,
            /// Becomes the permission provider (`load` only; one per server).
            pub set_permission_provider: unsafe extern "C" fn(PluginId, PermissionFn, *mut c_void) -> Status,
            /// Fills the `chunk-generator` slot (`load` only).
            pub provide_chunk_generator:
                unsafe extern "C" fn(PluginId, *const ChunkGeneratorProvider) -> Status,
            /// The world this context owns; [`status::NOT_FOUND`] for global and background
            /// contexts.
            pub owner_world: unsafe extern "C" fn(*mut Context, *mut u32) -> Status,
            /// The block state at a position of the owned world, as text.
            pub block_get: unsafe extern "C" fn(*mut Context, u32, BlockPos, *mut StrBuf) -> Status,
            /// Sets a block state (text) with Vanilla's updates in the owned world.
            pub block_set: unsafe extern "C" fn(*mut Context, u32, BlockPos, Str) -> Status,
            /// The position of a player of the owned world.
            pub player_position: unsafe extern "C" fn(*mut Context, Uuid, *mut Vec3) -> Status,
            /// Sets the header and footer of a player's player list (tab list); both in the
            /// format from [`text_format`], empty text removes them. Since ABI 1.1.
            pub player_set_tab_list: unsafe extern "C" fn(PluginId, Uuid, Str, Str, u32) -> Status,
            /// The text of a numeric block state id (the inverse of `block_state_id`), e.g.
            /// `minecraft:oak_log[axis=y]`. Since ABI 1.2.
            pub block_state_name: unsafe extern "C" fn(PluginId, u32, *mut StrBuf) -> Status,
            /// The numeric block state id at a position of the owned world;
            /// [`status::NOT_FOUND`] outside loaded chunks. Since ABI 1.2.
            pub block_get_id: unsafe extern "C" fn(*mut Context, u32, BlockPos, *mut u32) -> Status,
            /// Sets a block state by numeric id in the owned world (`mode` from [`set_mode`]).
            /// Since ABI 1.2.
            pub block_set_id: unsafe extern "C" fn(*mut Context, u32, BlockPos, u32, u32) -> Status,
            /// Reads the block state ids of a box of the owned world into `out` (`cap` entries,
            /// at least the box's volume, at most [`limits::MAX_BOX_VOLUME`]); positions outside
            /// loaded chunks read [`limits::NO_BLOCK`]. Since ABI 1.2.
            pub blocks_get:
                unsafe extern "C" fn(*mut Context, u32, *const BlockBox, *mut u32, usize) -> Status,
            /// Sets the block states of a box of the owned world from `states` (`len` entries,
            /// the box's volume), in array order with `mode` from [`set_mode`]; entries of
            /// [`limits::NO_BLOCK`] and positions outside loaded chunks are skipped. Writes the
            /// number of blocks that changed to the last argument. Since ABI 1.2.
            pub blocks_set: unsafe extern "C" fn(
                *mut Context,
                u32,
                *const BlockBox,
                *const u32,
                usize,
                u32,
                *mut usize,
            ) -> Status,
            /// Shows a text above a player's hotbar (format from [`text_format`]). Since ABI 1.4.
            pub player_send_action_bar: unsafe extern "C" fn(PluginId, Uuid, Str, u32) -> Status,
            /// Shows a title and subtitle to a player. Since ABI 1.4.
            pub player_send_title: unsafe extern "C" fn(PluginId, Uuid, *const TitleSpec) -> Status,
            /// Reads a persistent data value of an entity of the owned world (players too):
            /// writes its type (from [`data_type`]) and its bytes to `sink`.
            /// [`status::NOT_FOUND`] when the entity is not there or has no such key. Keys are
            /// `namespace:path`; without a namespace the plugin's id is used. The values are
            /// saved with the entity in its NBT (`BukkitValues`). Since ABI 1.4.
            pub entity_data_get: unsafe extern "C" fn(
                *mut Context,
                u32,
                Uuid,
                Str,
                *mut u32,
                *const ByteSink,
            ) -> Status,
            /// Sets a persistent data value of an entity of the owned world (type from
            /// [`data_type`], at most [`data_limits::MAX_VALUE`] bytes, at most
            /// [`data_limits::MAX_KEYS`] keys per entity). Since ABI 1.4.
            pub entity_data_set:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, u32, Bytes) -> Status,
            /// Removes a persistent data value of an entity of the owned world; OK when it
            /// had none. Since ABI 1.4.
            pub entity_data_remove: unsafe extern "C" fn(*mut Context, u32, Uuid, Str) -> Status,
            /// The persistent data keys of an entity of the owned world, one per line, to
            /// `sink`. Since ABI 1.4.
            pub entity_data_keys:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *const ByteSink) -> Status,
            /// Subscribes to an event kind with a priority and flags from [`subscribe_flag`]
            /// (`load` only). Since ABI 1.5.
            pub subscribe_flags:
                unsafe extern "C" fn(PluginId, u32, i32, u32, EventFn, *mut c_void) -> Status,
            /// Removes the plugin's handlers of an event kind, at any time. Since ABI 1.5.
            pub unsubscribe: unsafe extern "C" fn(PluginId, u32) -> Status,
            /// The event kind of a plugin event name (e.g. `economy:balance_change`): the same
            /// kind for the same name in every plugin, from [`limits::FIRST_CUSTOM_EVENT`] on.
            /// Since ABI 1.5.
            pub event_register: unsafe extern "C" fn(PluginId, Str, *mut u32) -> Status,
            /// Fires a plugin event ([`CustomEvent`]) to the handlers of its kind on the calling
            /// thread (not to the firing plugin's own); `ctx` (may be null) is the caller's
            /// context, whose world the handlers may touch.
            /// Writes whether a handler cancelled it. Since ABI 1.5.
            pub event_fire:
                unsafe extern "C" fn(PluginId, *mut Context, u32, Bytes, *mut u32) -> Status,
            /// Offers a service to other plugins: a table of functions (any `repr(C)` record,
            /// static or alive until unregistered) under a name and version; replaces the
            /// plugin's earlier offer of that name. Since ABI 1.5.
            pub service_register:
                unsafe extern "C" fn(PluginId, Str, u32, *const c_void) -> Status,
            /// Withdraws a service of the plugin. Since ABI 1.5.
            pub service_unregister: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// The newest table offered under a name and its version; [`status::NOT_FOUND`]
            /// when nobody offers it. Since ABI 1.5.
            pub service_get:
                unsafe extern "C" fn(PluginId, Str, *mut u32, *mut *const c_void) -> Status,
            /// The enabled plugins, one `id version` per line, in load order. Since ABI 1.5.
            pub plugin_list: unsafe extern "C" fn(PluginId, *const ByteSink) -> Status,
            /// Sets a key of the loaded `config.toml` to a value in TOML (`5`, `"text"`,
            /// `[1, 2]`); dotted keys create tables. Since ABI 1.5.
            pub config_set: unsafe extern "C" fn(PluginId, Str, Str) -> Status,
            /// Writes the loaded configuration to `config.toml`. Since ABI 1.5.
            pub config_save: unsafe extern "C" fn(PluginId) -> Status,
            /// A value of the configuration as TOML text (also lists and tables). Since
            /// ABI 1.5.
            pub config_toml: unsafe extern "C" fn(PluginId, Str, *mut StrBuf) -> Status,
            /// Registers a permission node with who has it when no provider decides (from
            /// [`permission_default`]); `node.*` patterns are not expanded. Since ABI 1.5.
            pub permission_register: unsafe extern "C" fn(PluginId, Str, u32) -> Status,
            /// What the server knows about an online player. Since ABI 1.5.
            pub player_info: unsafe extern "C" fn(PluginId, Uuid, *mut PlayerInfo) -> Status,
            /// An online player's IP address. Since ABI 1.5.
            pub player_address: unsafe extern "C" fn(PluginId, Uuid, *mut StrBuf) -> Status,
            /// Plays a sound to one player. Since ABI 1.5.
            pub player_play_sound: unsafe extern "C" fn(PluginId, Uuid, *const SoundSpec) -> Status,
            /// Stops a sound (empty: all) of a category ([`sound_source`], `ANY` for all) for
            /// a player. Since ABI 1.5.
            pub player_stop_sound: unsafe extern "C" fn(PluginId, Uuid, Str, u32) -> Status,
            /// Shows particles to one player. Since ABI 1.5.
            pub player_spawn_particle:
                unsafe extern "C" fn(PluginId, Uuid, *const ParticleSpec) -> Status,
            /// Sends a player to another server (host and port); the server must accept
            /// transfers. Since ABI 1.5.
            pub player_transfer: unsafe extern "C" fn(PluginId, Uuid, Str, u32) -> Status,
            /// Registers a channel the plugin receives plugin messages on, e.g. `myplugin:sync`
            /// (at most [`limits::MAX_CHANNELS`]), in any phase; older hosts accept it during
            /// `load` only and answer [`status::WRONG_PHASE`] later. Since ABI 1.5.
            pub register_channel: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// Sends a plugin message (custom payload) to a player (at most 1 MiB). Since
            /// ABI 1.5.
            pub player_send_plugin_message:
                unsafe extern "C" fn(PluginId, Uuid, Str, Bytes) -> Status,
            /// Adds a scoreboard objective: name, criterion (e.g. `dummy`), display name.
            /// [`status::INVALID_ARGUMENT`] when it exists. Since ABI 1.5.
            pub objective_add: unsafe extern "C" fn(PluginId, Str, Str, Str, u32) -> Status,
            /// Removes an objective. Since ABI 1.5.
            pub objective_remove: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// Shows an objective in a display slot ([`display_slot`]); an empty name clears
            /// the slot. Since ABI 1.5.
            pub objective_display: unsafe extern "C" fn(PluginId, u32, Str) -> Status,
            /// A score of a holder (a player name or an entity UUID) in an objective;
            /// [`status::NOT_FOUND`] when it has none. Since ABI 1.5.
            pub score_get: unsafe extern "C" fn(PluginId, Str, Str, *mut i32) -> Status,
            /// Sets a score. Since ABI 1.5.
            pub score_set: unsafe extern "C" fn(PluginId, Str, Str, i32) -> Status,
            /// Resets a holder's score in an objective (empty: in all). Since ABI 1.5.
            pub score_reset: unsafe extern "C" fn(PluginId, Str, Str) -> Status,
            /// Adds a team. Since ABI 1.5.
            pub team_add: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// Removes a team. Since ABI 1.5.
            pub team_remove: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// Puts a holder into a team (leaving its old one). Since ABI 1.5.
            pub team_join: unsafe extern "C" fn(PluginId, Str, Str) -> Status,
            /// Takes a holder out of its team. Since ABI 1.5.
            pub team_leave: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// Changes a team option as `/team modify` names it (`displayName`, `color`,
            /// `prefix`, `suffix` take JSON text or a colour name; `friendlyFire`,
            /// `seeFriendlyInvisibles` take `true`/`false`; `nametagVisibility`,
            /// `deathMessageVisibility`, `collisionRule` their Vanilla values). Since ABI 1.5.
            pub team_modify: unsafe extern "C" fn(PluginId, Str, Str, Str) -> Status,
            /// The team of a holder; [`status::NOT_FOUND`] for none. Since ABI 1.5.
            pub team_of: unsafe extern "C" fn(PluginId, Str, *mut StrBuf) -> Status,
            /// Creates a boss bar (a Vanilla custom boss bar, saved with the world) with a
            /// key (`namespace:path`; without a namespace the plugin's id) and a name.
            /// Since ABI 1.5.
            pub bossbar_create: unsafe extern "C" fn(PluginId, Str, Str, u32) -> Status,
            /// Removes a boss bar. Since ABI 1.5.
            pub bossbar_remove: unsafe extern "C" fn(PluginId, Str) -> Status,
            /// Changes a boss bar property ([`bossbar_prop`]). Since ABI 1.5.
            pub bossbar_set: unsafe extern "C" fn(PluginId, Str, u32, i64) -> Status,
            /// Renames a boss bar. Since ABI 1.5.
            pub bossbar_set_name: unsafe extern "C" fn(PluginId, Str, Str, u32) -> Status,
            /// Shows (non-zero) or hides a boss bar for a player. Since ABI 1.5.
            pub bossbar_player: unsafe extern "C" fn(PluginId, Str, Uuid, u32) -> Status,
            /// Tick statistics and player counts. Since ABI 1.5.
            pub server_stats: unsafe extern "C" fn(PluginId, *mut ServerStats) -> Status,
            /// Replaces the server list's message of the day. Since ABI 1.5.
            pub server_set_motd: unsafe extern "C" fn(PluginId, Str, u32) -> Status,
            /// Adds to (non-zero) or removes from an access list ([`access_list`]): player
            /// UUID and name (IP address for `IP_BAN`), reason for bans. Since ABI 1.5.
            pub access_set: unsafe extern "C" fn(PluginId, u32, Uuid, Str, u32, Str) -> Status,
            /// Whether a player (or address) is on an access list (0 or 1). Since ABI 1.5.
            pub access_get: unsafe extern "C" fn(PluginId, u32, Uuid, Str, *mut u32) -> Status,
            /// The time of day of a world in ticks (`/time query daytime` without the
            /// modulo). Since ABI 1.5.
            pub world_time: unsafe extern "C" fn(PluginId, u32, *mut i64) -> Status,
            /// Sets the time of day (`/time set`). Since ABI 1.5.
            pub world_set_time: unsafe extern "C" fn(PluginId, u32, i64) -> Status,
            /// Sets the weather ([`weather`]) for a duration in ticks (-1: Vanilla's random
            /// duration), as `/weather`. Since ABI 1.5.
            pub world_set_weather: unsafe extern "C" fn(PluginId, u32, i32) -> Status,
            /// A game rule's value as `/gamerule` shows it, by its name
            /// (e.g. `keep_inventory`). Since ABI 1.5.
            pub game_rule_get: unsafe extern "C" fn(PluginId, Str, *mut StrBuf) -> Status,
            /// Sets a game rule (`true`, `false` or a number). Since ABI 1.5.
            pub game_rule_set: unsafe extern "C" fn(PluginId, Str, Str) -> Status,
            /// A property ([`player_prop`]) of a player of the owned world. Since ABI 1.5.
            pub player_get: unsafe extern "C" fn(*mut Context, u32, Uuid, u32, *mut f64) -> Status,
            /// Changes a property of a player of the owned world. Since ABI 1.5.
            pub player_set: unsafe extern "C" fn(*mut Context, u32, Uuid, u32, f64) -> Status,
            /// Where an entity (or player) of the owned world is. Since ABI 1.5.
            pub entity_location:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *mut Location) -> Status,
            /// The type of an entity of the owned world, e.g. `minecraft:zombie`. Since
            /// ABI 1.5.
            pub entity_type: unsafe extern "C" fn(*mut Context, u32, Uuid, *mut StrBuf) -> Status,
            /// Teleports an entity of the owned world; players may go to another world
            /// (`Location::world`), other entities only within theirs. Since ABI 1.5.
            pub entity_teleport:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *const Location) -> Status,
            /// Sets an entity's motion in blocks per tick. Since ABI 1.5.
            pub entity_set_velocity: unsafe extern "C" fn(*mut Context, u32, Uuid, Vec3) -> Status,
            /// Spawns an entity as `/summon` does (type, position, SNBT data or empty); writes
            /// its UUID. Since ABI 1.5.
            pub entity_spawn:
                unsafe extern "C" fn(*mut Context, u32, Str, Vec3, Str, *mut Uuid) -> Status,
            /// Removes an entity (not a player) of the owned world. Since ABI 1.5.
            pub entity_remove: unsafe extern "C" fn(*mut Context, u32, Uuid) -> Status,
            /// The entities of the owned world within a radius of a position, nearest first,
            /// optionally of one type (empty: any): writes up to `cap` UUIDs and the total
            /// count. Since ABI 1.5.
            pub entities_near: unsafe extern "C" fn(
                *mut Context,
                u32,
                Vec3,
                f64,
                Str,
                *mut Uuid,
                usize,
                *mut usize,
            ) -> Status,
            /// An entity's data as `/data get entity` shows it, as SNBT to the sink. Since
            /// ABI 1.5.
            pub entity_nbt:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *const ByteSink) -> Status,
            /// Merges SNBT into an entity's data as `/data merge entity` (not players).
            /// Since ABI 1.5.
            pub entity_nbt_merge: unsafe extern "C" fn(*mut Context, u32, Uuid, Str) -> Status,
            /// Gives a living entity an effect (e.g. `minecraft:speed`): duration in ticks
            /// (-1: infinite), amplifier, flags from [`effect_flag`]. Since ABI 1.5.
            pub entity_effect_add:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, i32, i32, u32) -> Status,
            /// Removes an effect (empty: all) from a living entity. Since ABI 1.5.
            pub entity_effect_remove: unsafe extern "C" fn(*mut Context, u32, Uuid, Str) -> Status,
            /// Gives a player an item as `/give` does (what does not fit drops): the item as
            /// SNBT, e.g. `{id:"minecraft:diamond",count:3}`. Since ABI 1.5.
            pub player_give: unsafe extern "C" fn(*mut Context, u32, Uuid, Str) -> Status,
            /// The item in a slot of an entity, slots named as `/item` does
            /// (`container.0`, `weapon.mainhand`, `armor.head`, `enderchest.3`, ...), as SNBT
            /// to the sink (`{}` for an empty slot). Since ABI 1.5.
            pub entity_item_get:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, *const ByteSink) -> Status,
            /// Puts an item (SNBT, `{}` for none) into a slot of an entity. Since ABI 1.5.
            pub entity_item_set: unsafe extern "C" fn(*mut Context, u32, Uuid, Str, Str) -> Status,
            /// The block entity at a position as `/data get block` shows it, as SNBT to the
            /// sink; [`status::NOT_FOUND`] without one. Since ABI 1.5.
            pub block_entity_nbt:
                unsafe extern "C" fn(*mut Context, u32, BlockPos, *const ByteSink) -> Status,
            /// Merges SNBT into a block entity as `/data merge block`; Bukkit's persistent data
            /// (`PublicBukkitValues`) and other servers' keys replace the old value instead (an
            /// empty compound removes it). Since ABI 1.5.
            pub block_entity_merge: unsafe extern "C" fn(*mut Context, u32, BlockPos, Str) -> Status,
            /// Grants (non-zero) or revokes a player's advancement criterion (empty: all of the
            /// advancement), as `/advancement only`. Since ABI 1.5.
            pub advancement_set:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, Str, u32) -> Status,
            /// Whether a player has completed an advancement (0 or 1). Since ABI 1.5.
            pub advancement_done:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, *mut u32) -> Status,
            /// A property ([`entity_prop`]) of an entity (players too) of the owned world.
            /// Since ABI 1.6.
            pub entity_get: unsafe extern "C" fn(*mut Context, u32, Uuid, u32, *mut f64) -> Status,
            /// Changes a property of an entity of the owned world. Since ABI 1.6.
            pub entity_set: unsafe extern "C" fn(*mut Context, u32, Uuid, u32, f64) -> Status,
            /// An entity's custom name as JSON; [`status::NOT_FOUND`] without one. Since
            /// ABI 1.6.
            pub entity_name: unsafe extern "C" fn(*mut Context, u32, Uuid, *mut StrBuf) -> Status,
            /// Sets an entity's custom name (format from [`text_format`]; empty removes it).
            /// Since ABI 1.6.
            pub entity_set_name: unsafe extern "C" fn(*mut Context, u32, Uuid, Str, u32) -> Status,
            /// The passengers of an entity, first the controlling one: writes up to `cap`
            /// UUIDs and the total count. Since ABI 1.6.
            pub entity_passengers:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *mut Uuid, usize, *mut usize) -> Status,
            /// The vehicle of an entity; [`status::NOT_FOUND`] when it rides nothing. Since
            /// ABI 1.6.
            pub entity_vehicle: unsafe extern "C" fn(*mut Context, u32, Uuid, *mut Uuid) -> Status,
            /// Mounts an entity (first) on a vehicle (second) as `/ride mount` (it leaves its
            /// old vehicle). Since ABI 1.6.
            pub entity_mount: unsafe extern "C" fn(*mut Context, u32, Uuid, Uuid) -> Status,
            /// Dismounts an entity as `/ride dismount`. Since ABI 1.6.
            pub entity_dismount: unsafe extern "C" fn(*mut Context, u32, Uuid) -> Status,
            /// An attribute (e.g. `minecraft:movement_speed`) of a living entity: writes its
            /// base and its value with modifiers. Since ABI 1.6.
            pub entity_attribute:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, *mut f64, *mut f64) -> Status,
            /// Sets an attribute's base value as `/attribute ... base set`. Since ABI 1.6.
            pub entity_attribute_set_base:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, f64) -> Status,
            /// Adds (non-zero) or removes an attribute modifier as `/attribute ... modifier`:
            /// attribute, modifier id (`namespace:path`; without a namespace the plugin's id),
            /// amount, operation from [`attribute_op`]. Since ABI 1.6.
            pub entity_attribute_modifier: unsafe extern "C" fn(
                *mut Context,
                u32,
                Uuid,
                Str,
                Str,
                f64,
                u32,
                u32,
            ) -> Status,
            /// The target of a mob; [`status::NOT_FOUND`] for none. Since ABI 1.6.
            pub mob_target: unsafe extern "C" fn(*mut Context, u32, Uuid, *mut Uuid) -> Status,
            /// Sets the target of a mob ([`Uuid::NIL`] forgets it), with the target event.
            /// Since ABI 1.6.
            pub mob_set_target: unsafe extern "C" fn(*mut Context, u32, Uuid, Uuid) -> Status,
            /// Lets a mob walk to a position with a speed modifier (1 normal) by its own path
            /// finding; a speed of 0 or less stops it. [`status::NOT_FOUND`] when no path is
            /// found. Since ABI 1.6.
            pub mob_navigate: unsafe extern "C" fn(*mut Context, u32, Uuid, Vec3, f64) -> Status,
            /// Adds a plugin goal to one mob; writes its id. Mobs without plugin goals keep
            /// Vanilla's goals and random sequence unchanged. Since ABI 1.6.
            pub mob_goal_add:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *const GoalSpec, *mut u64) -> Status,
            /// Removes a plugin goal; its `drop` runs. Since ABI 1.6.
            pub mob_goal_remove: unsafe extern "C" fn(*mut Context, u32, Uuid, u64) -> Status,
            /// Removes a mob's Vanilla goals ([`goal_clear`] bits). Since ABI 1.6.
            pub mob_goals_clear: unsafe extern "C" fn(*mut Context, u32, Uuid, u32) -> Status,
            /// The biome at a position of the owned world, e.g. `minecraft:plains`. Since
            /// ABI 1.6.
            pub biome_get: unsafe extern "C" fn(*mut Context, u32, BlockPos, *mut StrBuf) -> Status,
            /// Sets the biome of a box of the owned world as `/fillbiome` (loaded chunks;
            /// clients get the chunks again). Since ABI 1.6.
            pub biome_set: unsafe extern "C" fn(*mut Context, u32, *const BlockBox, Str) -> Status,
            /// The sky and block light (0 to 15) at a position of the owned world. Since
            /// ABI 1.6.
            pub light_get:
                unsafe extern "C" fn(*mut Context, u32, BlockPos, *mut u32, *mut u32) -> Status,
            /// How far a chunk of the owned world is loaded ([`chunk_state`]). Since ABI 1.6.
            pub chunk_state: unsafe extern "C" fn(*mut Context, u32, i32, i32, *mut u32) -> Status,
            /// Force-loads (non-zero) a chunk or ends it, as `/forceload` (saved with the
            /// world). Since ABI 1.6.
            pub chunk_force_load: unsafe extern "C" fn(*mut Context, u32, i32, i32, u32) -> Status,
            /// Adds (non-zero) or removes the plugin's ticket on a chunk: it stays loaded and
            /// ticking while a plugin holds one (not saved; dropped when the plugin is
            /// disabled). Since ABI 1.6.
            pub chunk_ticket: unsafe extern "C" fn(*mut Context, u32, i32, i32, u32) -> Status,
            /// The world border of the owned world. Since ABI 1.6.
            pub border_get: unsafe extern "C" fn(*mut Context, u32, *mut BorderInfo) -> Status,
            /// Changes the world border as `/worldborder` (clients are told). Since ABI 1.6.
            pub border_set: unsafe extern "C" fn(*mut Context, u32, *const BorderInfo) -> Status,
            /// An explosion in the owned world as TNT makes it: centre, radius (power), flags
            /// from [`explode_flag`], the source entity or [`Uuid::NIL`]. Since ABI 1.6.
            pub explode: unsafe extern "C" fn(*mut Context, u32, Vec3, f32, u32, Uuid) -> Status,
            /// Traces a ray from `from` to `to` through the owned world (flags from
            /// [`raytrace_flag`], an entity to ignore or [`Uuid::NIL`]); writes the nearest
            /// hit (`kind` [`ray_hit::MISS`] for none). Since ABI 1.6.
            pub raytrace: unsafe extern "C" fn(
                *mut Context,
                u32,
                Vec3,
                Vec3,
                u32,
                Uuid,
                *mut RayHit,
            ) -> Status,
            /// Adds a chunk populator (`load` only; several per server, in load order). Since
            /// ABI 1.6.
            pub provide_chunk_populator:
                unsafe extern "C" fn(PluginId, *const ChunkPopulatorProvider) -> Status,
            /// Opens a plugin menu for a player of the owned world (its old menu closes);
            /// writes the container id. Clicks fire [`event::INVENTORY_CLICK`] with
            /// [`menu_flag::PLUGIN`]; uncancelled clicks move items as in a chest. Since
            /// ABI 1.6.
            pub menu_open:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *const MenuSpec, *mut u32) -> Status,
            /// The item in a slot of a player's open menu (any menu, slots numbered as clicks
            /// report them), as SNBT to the sink (`{}` for none). Since ABI 1.6.
            pub menu_item:
                unsafe extern "C" fn(*mut Context, u32, Uuid, u32, *const ByteSink) -> Status,
            /// Puts an item (SNBT, `{}` for none) into a slot of a player's open menu. Since
            /// ABI 1.6.
            pub menu_set_item: unsafe extern "C" fn(*mut Context, u32, Uuid, u32, Str) -> Status,
            /// Closes a player's open menu. Since ABI 1.6.
            pub menu_close: unsafe extern "C" fn(*mut Context, u32, Uuid) -> Status,
            /// A component of an item (SNBT) as SNBT to the sink, e.g. `minecraft:custom_name`
            /// of `{id:"minecraft:stone",count:1,components:{...}}`, defaults of the item type
            /// included; [`status::NOT_FOUND`] when it has none. Since ABI 1.6.
            pub item_component:
                unsafe extern "C" fn(PluginId, Str, Str, *const ByteSink) -> Status,
            /// Sets a component of an item (SNBT value; empty removes it, also a default) and
            /// writes the item as SNBT to the sink; the value is checked as Vanilla's codec
            /// reads it. Since ABI 1.6.
            pub item_set_component:
                unsafe extern "C" fn(PluginId, Str, Str, Str, *const ByteSink) -> Status,
            /// Reads a persistent data value of an item (SNBT), stored as Paper stores it
            /// (`minecraft:custom_data` → `PublicBukkitValues`): writes its type ([`data_type`])
            /// and bytes. Keys as for entities. Since ABI 1.6.
            pub item_data_get:
                unsafe extern "C" fn(PluginId, Str, Str, *mut u32, *const ByteSink) -> Status,
            /// Sets a persistent data value of an item and writes the item as SNBT. Since
            /// ABI 1.6.
            pub item_data_set:
                unsafe extern "C" fn(PluginId, Str, Str, u32, Bytes, *const ByteSink) -> Status,
            /// Removes a persistent data value of an item and writes the item as SNBT. Since
            /// ABI 1.6.
            pub item_data_remove:
                unsafe extern "C" fn(PluginId, Str, Str, *const ByteSink) -> Status,
            /// The persistent data keys of an item, one per line. Since ABI 1.6.
            pub item_data_keys: unsafe extern "C" fn(PluginId, Str, *const ByteSink) -> Status,
            /// Adds a packet listener; writes its handle. Allowed at any time and from any
            /// thread. Packet types without a listener cost the server nothing. Since ABI 1.7.
            pub packet_subscribe:
                unsafe extern "C" fn(PluginId, *const PacketSpec, *mut u64) -> Status,
            /// Removes a packet listener by its handle; calls that are running finish first.
            /// Since ABI 1.7.
            pub packet_unsubscribe: unsafe extern "C" fn(PluginId, u64) -> Status,
            /// The id of a packet by its name in a state ([`packet_state`]) and direction
            /// ([`packet_direction`]), e.g. `set_entity_data`. Ids change between Minecraft
            /// versions, names rarely. Since ABI 1.7.
            pub packet_id: unsafe extern "C" fn(PluginId, u32, u32, Str, *mut i32) -> Status,
            /// The name of a packet by its id. Since ABI 1.7.
            pub packet_name: unsafe extern "C" fn(PluginId, u32, u32, i32, *mut StrBuf) -> Status,
            /// Sends a play packet body (`id` + fields, the server's protocol version) to a
            /// player, in order with the server's packets from this thread; flags from
            /// [`packet_send`]. Since ABI 1.7.
            pub packet_send: unsafe extern "C" fn(PluginId, Uuid, Bytes, u32) -> Status,
            /// The protocol version packet bodies are encoded for. Since ABI 1.7.
            pub protocol_version: unsafe extern "C" fn(PluginId, *mut i32) -> Status,
            /// Creates an extra world, or loads it when its folder holds one (which keeps its
            /// seed and generator), and writes its world index. It loads in the next global
            /// phase ([`event::WORLD_LOAD`]); until then it is not usable. Since ABI 1.8.
            pub world_create:
                unsafe extern "C" fn(PluginId, *const WorldCreate, *mut u32) -> Status,
            /// Loads the extra world of a folder (the name) and writes its world index;
            /// [`status::NOT_FOUND`] when the folder holds none. Loads as `world_create` does.
            /// Since ABI 1.8.
            pub world_load: unsafe extern "C" fn(PluginId, Str, *mut u32) -> Status,
            /// Unloads an extra world in the next global phase, its chunks saved when `save`
            /// is non-zero. [`status::WRONG_OWNER`] for the default world's dimensions,
            /// [`status::INVALID_ARGUMENT`] while players are in it. Since ABI 1.8.
            pub world_unload: unsafe extern "C" fn(PluginId, u32, u32) -> Status,
            /// The number of world indices (loaded or not); every world is below it. Since
            /// ABI 1.8.
            pub world_count: unsafe extern "C" fn(PluginId, *mut u32) -> Status,
            /// What a world is and its folder (the default world's `level-name` for its
            /// dimensions). Since ABI 1.8.
            pub world_info:
                unsafe extern "C" fn(PluginId, u32, *mut WorldDetails, *mut StrBuf) -> Status,
            /// Moves an online player to a place in any loaded world, from any thread
            /// (between the ticks of its world; to another world like `/tp`, with the
            /// teleport event). Since ABI 1.8.
            pub player_move: unsafe extern "C" fn(PluginId, Uuid, *const Location) -> Status,
            /// Feeds a serverbound play packet body (`id` + fields, the server's protocol
            /// version) into a player's connection as if the client sent it: it passes the
            /// packet listeners (unless [`packet_send::SKIP_LISTENERS`]), the validating
            /// decoder and the player's rate limits, and is handled in order with the
            /// client's packets. Fails with [`status::INVALID_ARGUMENT`] for a body that does
            /// not decode, [`status::NOT_FOUND`] for a player who is offline and
            /// [`status::ERROR`] while too many fed packets wait. Since ABI 1.8.
            pub packet_receive: unsafe extern "C" fn(PluginId, Uuid, Bytes, u32) -> Status,
            /// The entities of the owned world whose bounding box intersects the box from
            /// `min` to `max` (each side at most 2048 blocks), in the order of the world's
            /// entity sections, optionally of one type (empty: any): writes up to `cap`
            /// records and the total count, one call for Bukkit's `getNearbyEntities`.
            /// Since ABI 1.9.
            pub entities_in_box: unsafe extern "C" fn(
                *mut Context,
                u32,
                Vec3,
                Vec3,
                Str,
                *mut EntityInfo,
                usize,
                *mut usize,
            ) -> Status,
            /// The name of an entity type by its numeric id ([`EntityInfo::kind`]), e.g.
            /// `minecraft:zombie`. Since ABI 1.9.
            pub entity_type_name: unsafe extern "C" fn(PluginId, u32, *mut StrBuf) -> Status,
            /// Static facts of a block type by name (e.g. `minecraft:stone`); `NOT_FOUND` for
            /// an unknown block. Since ABI 1.10.
            pub block_type_info: unsafe extern "C" fn(PluginId, Str, *mut BlockTypeInfo) -> Status,
            /// Static facts of an item type by name (e.g. `minecraft:diamond_sword`);
            /// `NOT_FOUND` for an unknown item. Since ABI 1.10.
            pub item_type_info: unsafe extern "C" fn(PluginId, Str, *mut ItemTypeInfo) -> Status,
            /// The entry names of a registry (e.g. `minecraft:enchantment`), static or loaded
            /// from the data packs, one per line in protocol id order; `NOT_FOUND` for an
            /// unknown registry. Since ABI 1.10.
            pub registry_entries: unsafe extern "C" fn(PluginId, Str, *const ByteSink) -> Status,
            /// The tags of a registry loaded from the data packs: with an empty tag the tag
            /// names, else the entry names of that tag (resolved), one per line; `NOT_FOUND` for
            /// an unknown registry or tag. Since ABI 1.10.
            pub registry_tag: unsafe extern "C" fn(PluginId, Str, Str, *const ByteSink) -> Status,
            /// Sends an online player its command tree again (after its permissions changed),
            /// from any thread; `NOT_FOUND` for a player who is offline. Since ABI 1.10.
            pub player_update_commands: unsafe extern "C" fn(PluginId, Uuid) -> Status,
            /// Replaces the plugins this plugin hosts (`count` records `stride` bytes apart, at
            /// most [`limits::MAX_HOSTED_PLUGINS`]; 0 clears them), from any thread. On
            /// `INVALID_ARGUMENT` (bad UTF-8, too long, too many) the previous list stays.
            /// Since ABI 1.11.
            pub set_hosted_plugins:
                unsafe extern "C" fn(PluginId, *const HostedPlugin, usize, usize) -> Status,
            /// The path of Mojang's server jar of this Minecraft version (the bundler jar with
            /// the inner server jar and its libraries under `META-INF/`), checked against the
            /// pinned SHA-1; downloaded into the server's cache first when needed, which blocks
            /// (call it from `load` or a background thread, never from a tick). `ERROR` when the
            /// jar cannot be had (offline without a local copy). Mojang's code is never shipped
            /// with Soulshale; this is the copy the user's server downloads. Since ABI 1.14.
            pub vanilla_server_jar: unsafe extern "C" fn(PluginId, *mut StrBuf) -> Status,
            /// Reserves `count` (1 to 2^20) consecutive network entity ids from the server's
            /// counter and writes the first: ids for entities that exist only in packets a
            /// plugin sends (holograms, NPCs), so they never collide with the server's own.
            /// From any thread. Since ABI 1.14.
            pub entity_ids_reserve: unsafe extern "C" fn(PluginId, u32, *mut i32) -> Status,
            /// The data packs the server loaded: writes the world's `datapacks` folder to the
            /// buffer and the selected pack ids in load order to the sink, one per line
            /// (`vanilla`, a feature pack's name, `file/<name>` for a pack in that folder),
            /// as in `level.dat`. From any thread after `load`. Since ABI 1.14.
            pub data_packs: unsafe extern "C" fn(PluginId, *mut StrBuf, *const ByteSink) -> Status,
            /// Registers a named world generator (`load` only): worlds choose it with
            /// `generator = "plugin:<name>[:<id>]"` (`name` of letters, digits, `_`, `-`, `.`;
            /// `bukkit` is the Bukkit layer's, chosen with `bukkit:<Plugin>[:<id>]`). Unlike
            /// `provide_chunk_generator` it replaces nothing and needs no `provides` entry; a
            /// null instance from `create` means the plugin has no generator for that world, which
            /// then does not start. `ERROR` when the name is taken. Since ABI 1.15.
            pub register_generator:
                unsafe extern "C" fn(PluginId, Str, *const ChunkGeneratorProvider) -> Status,
            /// The weather of a world (`size` set by the caller). The weather is the server's
            /// (Vanilla keeps one for all dimensions), so every world reports the same. From
            /// any thread; `NOT_FOUND` for an unknown world. Since ABI 1.16.
            pub world_weather: unsafe extern "C" fn(PluginId, u32, *mut WeatherInfo) -> Status,
            /// A statistic of a player of this world by its scoreboard criteria name (e.g.
            /// `minecraft.custom:minecraft.play_time`, `minecraft.mined:minecraft.stone`);
            /// 0 for one it never counted, `NOT_FOUND` for an unknown statistic or a player
            /// who is not here. Since ABI 1.16.
            pub player_statistic:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, *mut i32) -> Status,
            /// Sets a statistic of a player of this world (0 or more), as Vanilla's
            /// `setValue`: scoreboard objectives on it follow and the client learns it with
            /// its next statistics request. Since ABI 1.16.
            pub player_set_statistic:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, i32) -> Status,
            /// The teams of the main scoreboard as a JSON array of their names in creation
            /// order. From any thread. Since ABI 1.17.
            pub team_list: unsafe extern "C" fn(PluginId, *mut StrBuf) -> Status,
            /// A team of the main scoreboard as a JSON object: `name`, its options under their
            /// `team_modify` names (`displayName`, `prefix`, `suffix` as JSON text, `color` as a
            /// colour name or `reset`, `friendlyFire`, `seeFriendlyInvisibles` as booleans,
            /// `nametagVisibility`, `deathMessageVisibility`, `collisionRule` as their Vanilla
            /// values) and `players`, the members in join order. [`status::NOT_FOUND`] for an
            /// unknown team. From any thread. Since ABI 1.17.
            pub team_info: unsafe extern "C" fn(PluginId, Str, *mut StrBuf) -> Status,
            /// The keys of all custom boss bars (also those of `/bossbar` and of other
            /// plugins) as a JSON array. From any thread. Since ABI 1.17.
            pub bossbar_list: unsafe extern "C" fn(PluginId, *mut StrBuf) -> Status,
            /// A custom boss bar as a JSON object: `key`, `name` (JSON text), `value`, `max`,
            /// `color` ([`bossbar_color`]), `style` ([`bossbar_style`]), `visible` and
            /// `players`, the UUIDs it is shown to. [`status::NOT_FOUND`] for an unknown key.
            /// From any thread. Since ABI 1.17.
            pub bossbar_info: unsafe extern "C" fn(PluginId, Str, *mut StrBuf) -> Status,
            /// `world_create` (with [`world_create_flag::EXISTING`]: `world_load`) that, in a
            /// context of the global owner, opens the world before it returns: the context can
            /// use it at once (Bukkit's `createWorld`). Its [`event::WORLD_LOAD`] follows in the
            /// next global phase. In other contexts the world loads in the next global phase,
            /// as with `world_create`. Since ABI 1.18.
            pub world_open:
                unsafe extern "C" fn(*mut Context, *const WorldCreate, *mut u32) -> Status,
            /// A world's spawn: where players without a respawn point appear in it (for the
            /// default world's dimensions the server's spawn). Since ABI 1.18.
            pub world_spawn: unsafe extern "C" fn(*mut Context, u32, *mut Location) -> Status,
            /// Sets a world's spawn (`location.world` is ignored): for an extra world its own,
            /// for a dimension of the default world the server's, as `/setworldspawn` there.
            /// Since ABI 1.18.
            pub world_set_spawn:
                unsafe extern "C" fn(*mut Context, u32, *const Location) -> Status,
            /// Loads a chunk of the owned world now, generating it when it never was, as
            /// Bukkit's synchronous chunk access: the owner waits. It stays loaded only as long
            /// as the world keeps it (a ticket keeps it longer). Since ABI 1.18.
            pub chunk_load: unsafe extern "C" fn(*mut Context, u32, i32, i32) -> Status,
            /// The players an entity of the owned world is shown to (Vanilla's
            /// `ServerEntity.seenBy` after the last tracker update): writes up to `cap` UUIDs and
            /// the total count. Since ABI 1.19.
            pub entity_viewers:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *mut Uuid, usize, *mut usize) -> Status,
            /// The modifiers of an attribute (e.g. `minecraft:scale`) of a living entity of the
            /// owned world, its own then those of a player's equipment, as a JSON array of
            /// `{"id", "amount", "operation"}` (operation from [`attribute_op`]). Since ABI 1.19.
            pub entity_attribute_modifiers:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Str, *mut StrBuf) -> Status,
            /// What the server's Bedrock frontend knows about a player who joined through it,
            /// as a JSON object: `xuid` (empty when not authenticated), `username` (the
            /// gamertag), `javaName`, `version` (the game version), `language` (e.g. `en_US`),
            /// `deviceOs`, `uiProfile` and `inputMode` (the client's numbers) and `deviceModel`.
            /// [`status::NOT_FOUND`] for a Java player or one not online. From any thread.
            /// Since ABI 1.22.
            pub bedrock_player: unsafe extern "C" fn(PluginId, Uuid, *mut StrBuf) -> Status,
            /// Sends a Bedrock form (its JSON as the Bedrock form protocol defines it, with
            /// `type` `form`, `modal` or `custom_form`, at most [`limits::MAX_FORM_JSON`]
            /// bytes) to a player of the Bedrock frontend and writes its id; the answer comes as
            /// [`event::BEDROCK_FORM_RESPONSE`]. [`status::NOT_FOUND`] for a Java player,
            /// [`status::INVALID_ARGUMENT`] for invalid JSON, [`status::ERROR`] when the player
            /// has too many open forms. From any thread. Since ABI 1.22.
            pub bedrock_send_form: unsafe extern "C" fn(PluginId, Uuid, Str, *mut u32) -> Status,
            /// The saved data of a player (`players/data/<uuid>.dat`, or `.dat_old` when that is
            /// missing or damaged), upgraded to this version's format by the server's data
            /// fixers, after the server's queued writes of it: uncompressed NBT with a named root
            /// compound (as Mojang's `NbtIo.write`) to the sink. For an online player it is the
            /// last save, not the live state. [`status::NOT_FOUND`] when the player has none,
            /// [`status::ERROR`] when the file cannot be read. Reads the file on the calling
            /// thread; from any thread. Since ABI 1.23.
            pub player_data_load: unsafe extern "C" fn(PluginId, Uuid, *const ByteSink) -> Status,
            /// Changes the saved data of an offline player (an editor of offline inventories):
            /// the top-level keys of `nbt` (uncompressed, a named root compound in this
            /// version's format) replace those of the file, the other keys stay. Written in the
            /// background in order with the server's own writes; a join reads it.
            /// [`status::WRONG_PHASE`] while the player is online or joining (the live state is
            /// the truth then and is saved when the player leaves), [`status::INVALID_ARGUMENT`]
            /// for NBT that does not decode. From any thread. Since ABI 1.23.
            pub player_data_save: unsafe extern "C" fn(PluginId, Uuid, Bytes) -> Status,
            /// The data of an entry of a data-driven registry (e.g. `minecraft:enchantment`,
            /// `minecraft:sharpness`) as loaded from the data packs: its JSON to the sink.
            /// [`status::NOT_FOUND`] for an unknown registry or entry. From any thread. Since
            /// ABI 1.24.
            pub registry_entry: unsafe extern "C" fn(PluginId, Str, Str, *const ByteSink) -> Status,
            /// Captures a chunk for [`HostApi::chunk_capture_nbt`] (map renderers, Mojang's
            /// `ChunkMap.read`): a full chunk in memory as it is now (a shared copy, cheap
            /// here), any other its saved record, read when the capture is completed. The
            /// capture's handle to `out`; [`HostApi::chunk_capture_nbt`] frees it.
            /// [`status::INVALID_ARGUMENT`] outside the world's coordinate limits. On the
            /// world's owner. Since ABI 1.25.
            pub chunk_capture: unsafe extern "C" fn(*mut Context, u32, i32, i32, *mut u64) -> Status,
            /// Completes a capture of [`HostApi::chunk_capture`]: the chunk as Vanilla's chunk
            /// NBT, as a region file holds it (a named root with an empty name, uncompressed),
            /// to the sink; [`status::NOT_FOUND`] for a chunk that was never saved or an
            /// unknown handle. Frees the handle, also on failure. From any thread but a world's
            /// owner: it may wait for storage. Since ABI 1.25.
            pub chunk_capture_nbt: unsafe extern "C" fn(PluginId, u64, *const ByteSink) -> Status,
            /// Reads whole sections of a chunk ([`ChunkData`]: blocks as palette and indices,
            /// biomes, block entities). With the context of a callback that owns the world it
            /// runs at once. With a null context, from a thread that runs no plugin callback
            /// (the plugin's own threads), it is queued to the world's owner, runs between the
            /// world's ticks and the call waits for it; [`status::WRONG_OWNER`] from a callback
            /// that does not own the world (waiting there could deadlock).
            /// [`status::NOT_FOUND`] for a chunk that is not loaded (see [`batch_flag::LOAD`])
            /// or an unloaded world, [`status::INVALID_ARGUMENT`] for a section outside the
            /// world's height. Since ABI 1.26.
            pub chunk_read: unsafe extern "C" fn(PluginId, *mut Context, u32, *mut ChunkData) -> Status,
            /// Writes whole sections of a chunk ([`ChunkData`]) on the world's owner, with the
            /// same threads as `chunk_read`: blocks (in fast mode without
            /// [`batch_flag::UPDATE`]), biomes and block entity data. Light and heightmaps are
            /// recomputed; players get each changed section once (one section update, after the
            /// world's next tick) and changed biomes with one biome update per chunk.
            /// [`status::INVALID_ARGUMENT`] for an unknown block state or biome id, a palette
            /// index out of range or a section outside the world's height; nothing is written
            /// then. Since ABI 1.26.
            pub chunk_write: unsafe extern "C" fn(PluginId, *mut Context, u32, *mut ChunkData) -> Status,
            /// Spawns an NPC ([`NpcSpec`]) in the owned world and writes its UUID: a mob, or a
            /// player NPC that clients see as a player with the spec's profile and tab list
            /// entry. It moves with Soulshale's physics; `mob_navigate`, `mob_move_to`,
            /// `entity_set` ([`entity_prop::YAW`], [`entity_prop::NPC_AI`], ...),
            /// `entity_item_set` and `entity_attack` control it, and the usual events report
            /// what happens to it. It is never saved and never despawns; `entity_remove` removes
            /// it. [`status::INVALID_ARGUMENT`] for an unknown or non-living type, a bad name or
            /// properties, a UUID in use. Since ABI 1.27.
            pub npc_spawn:
                unsafe extern "C" fn(*mut Context, u32, *const NpcSpec, *mut Uuid) -> Status,
            /// Changes a player NPC's profile (name and properties as in [`NpcSpec`]): its
            /// viewers get the player again. [`status::INVALID_ARGUMENT`] for an entity that is
            /// no player NPC. Since ABI 1.27.
            pub npc_set_profile: unsafe extern "C" fn(*mut Context, u32, Uuid, Str, Str) -> Status,
            /// Makes a mob walk straight towards a point at a speed modifier
            /// (`MoveControl.setWantedPosition`), for one AI tick, without pathfinding; a plugin
            /// that finds its own paths calls it every tick. Since ABI 1.27.
            pub mob_move_to: unsafe extern "C" fn(*mut Context, u32, Uuid, Vec3, f64) -> Status,
            /// A mob's melee attack on an entity of the owned world (`Mob.doHurtTarget`: its
            /// attack damage with its weapon, knockback and enchantments, the attack event), with
            /// the swing of its arm; writes 1 when it hit. Since ABI 1.27.
            pub entity_attack:
                unsafe extern "C" fn(*mut Context, u32, Uuid, Uuid, *mut u32) -> Status,
            /// The collision boxes of the blocks of the owned world that intersect `area`, as
            /// entities collide with them (Vanilla's `getBlockCollisions` in the empty
            /// collision context; flags from [`collide_flag`]: the world border's too, cut to
            /// the area): writes up to `cap` boxes and the total count. Chunks that are not
            /// loaded have none. [`status::INVALID_ARGUMENT`] for a side longer than
            /// [`query_limits::MAX_EXTENT`]. On the world's owner, also inside events fired
            /// while a player's packets are handled. Since ABI 1.28.
            pub collision_boxes: unsafe extern "C" fn(
                *mut Context,
                u32,
                Aabb,
                u32,
                *mut Aabb,
                usize,
                *mut usize,
            ) -> Status,
            /// What a box of the owned world overlaps ([`box_hit`] bits; flags from
            /// [`collide_flag`]), with the limits and threads of `collision_boxes`. Since ABI
            /// 1.28.
            pub box_check: unsafe extern "C" fn(*mut Context, u32, Aabb, u32, *mut u32) -> Status,
            /// Collides a movement of a box with the owned world as Vanilla's `Entity.collide`
            /// does (blocks, the world border, the step up), the same physics the server's own
            /// movement check uses: what is left of the movement. With the threads of
            /// `collision_boxes`. Since ABI 1.28.
            pub collide_move: unsafe extern "C" fn(
                *mut Context,
                u32,
                *const MoveQuery,
                *mut MoveResult,
            ) -> Status,
            /// A player's movement state in the owned world ([`PlayerState`]). Since ABI 1.28.
            pub player_state:
                unsafe extern "C" fn(*mut Context, u32, Uuid, *mut PlayerState) -> Status,
            /// What the server knows about an online player's client ([`ClientInfo`]), its game
            /// version's name (e.g. `1.20.4` or a Bedrock version such as `1.26.60`) and the
            /// brand it sent (`minecraft:brand`, e.g. `vanilla`; empty when it sent none) to the
            /// buffers (each may be null). [`status::NOT_FOUND`] for a player who is not online.
            /// From any thread. Since ABI 1.28.
            pub client_info: unsafe extern "C" fn(
                PluginId,
                Uuid,
                *mut ClientInfo,
                *mut StrBuf,
                *mut StrBuf,
            ) -> Status,
            /// Adds a transaction handler; writes its handle. A transaction is a `ping` with an
            /// id from [`transaction_id::FIRST`] up; its answer reaches the handlers of the
            /// plugin that sent it, never the packet listeners or the server. Without handlers
            /// the server neither looks at `ping` nor at `pong` packets. From any thread. Since
            /// ABI 1.28.
            pub transaction_subscribe:
                unsafe extern "C" fn(PluginId, *const TransactionSpec, *mut u64) -> Status,
            /// Removes a transaction handler by its handle; calls that are running finish first.
            /// Since ABI 1.28.
            pub transaction_unsubscribe: unsafe extern "C" fn(PluginId, u64) -> Status,
            /// Sends a transaction to a player, in order with the packets sent from this thread
            /// (as `packet_send`), and writes its id; the round trip counts from when the
            /// connection writes it. [`status::NOT_FOUND`] for a player who is offline,
            /// [`status::WRONG_PHASE`] without a transaction handler. From any thread. Since
            /// ABI 1.28.
            pub transaction_send: unsafe extern "C" fn(PluginId, Uuid, *mut i32) -> Status,
        }
    }
}
