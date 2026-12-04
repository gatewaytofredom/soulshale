//! ABI 1.x (frozen): function types and the first constant groups.

#![allow(
    clippy::wildcard_imports,
    reason = "the parts of the frozen ABI 1 name each other's declarations, as the one file they were"
)]

use super::*;

decl! {
    types {
        /// Result of a call: [`status::OK`] or an error code of [`status`].
        pub type Status = i32;
        /// Identifies the calling plugin in host calls; the host passes it to `load`.
        pub type PluginId = u32;
        /// The plugin's entry point, exported as `soulshale_plugin_abi`.
        pub type EntryFn = unsafe extern "C" fn() -> *const PluginInfo;
        /// `PluginInfo::load`: register commands, events and providers.
        pub type LoadFn = unsafe extern "C" fn(host: *const HostApi, plugin: PluginId) -> Status;
        /// `PluginInfo::enable` and `PluginInfo::disable`.
        pub type LifecycleFn = unsafe extern "C" fn(ctx: *mut Context) -> Status;
        /// `PluginInfo::save_state`: writes the state to keep over a development reload.
        pub type SaveStateFn = unsafe extern "C" fn(sink: *const ByteSink) -> Status;
        /// `PluginInfo::restore_state`: takes over the state written by the previous build.
        pub type RestoreStateFn = unsafe extern "C" fn(state: Bytes) -> Status;
        /// Receives bytes (copied by the receiver before it returns).
        pub type ByteSinkFn = unsafe extern "C" fn(state: *mut c_void, data: Bytes);
        /// An event handler; `event` points to the record of the event's kind.
        pub type EventFn =
            unsafe extern "C" fn(user: *mut c_void, ctx: *mut Context, event: *mut EventHeader) -> Status;
        /// A scheduled task.
        pub type TaskFn = unsafe extern "C" fn(user: *mut c_void, ctx: *mut Context) -> Status;
        /// Frees user data once the host no longer needs it.
        pub type DropFn = unsafe extern "C" fn(user: *mut c_void);
        /// Runs a command; `result` receives the command's result value.
        pub type CommandFn = unsafe extern "C" fn(
            user: *mut c_void,
            ctx: *mut Context,
            invocation: *const CommandInvocation,
            result: *mut i32,
        ) -> Status;
        /// Answers a custom suggestion provider of a command argument.
        pub type SuggestFn = unsafe extern "C" fn(
            user: *mut c_void,
            ctx: *mut Context,
            request: *const SuggestRequest,
            sink: *const SuggestSink,
        ) -> Status;
        /// Adds one suggestion (copied by the host).
        pub type SuggestAddFn = unsafe extern "C" fn(state: *mut c_void, text: Str);
        /// A permission provider: writes one of [`permission`] to `out`.
        pub type PermissionFn =
            unsafe extern "C" fn(user: *mut c_void, player: Uuid, node: Str, out: *mut u32) -> Status;
        /// Creates the generator of one world; a null instance keeps the built-in generator (a
        /// named generator: the world does not start).
        pub type GeneratorCreateFn = unsafe extern "C" fn(
            user: *mut c_void,
            world: *const WorldInfo,
            instance: *mut *mut c_void,
        ) -> Status;
        /// Fills the blocks of a batch of chunks (`chunks[i]` at `chunks + i * stride` bytes).
        pub type GeneratorRunFn = unsafe extern "C" fn(
            instance: *mut c_void,
            chunks: *const GenChunk,
            count: usize,
            stride: usize,
        ) -> Status;
        /// Destroys a generator instance.
        pub type GeneratorDestroyFn = unsafe extern "C" fn(instance: *mut c_void);
        /// Writes the steps of a generator instance to `out` ([`GenStepMask`]). Since ABI 1.17.
        pub type GeneratorStepsFn =
            unsafe extern "C" fn(instance: *mut c_void, out: *mut GenStepMask) -> Status;
        /// Runs the plugin's part of one generation step (`step`, one of [`gen_step`]) on a
        /// batch of chunks (`chunks[i]` at `chunks + i * stride` bytes). Since ABI 1.17.
        pub type GeneratorStepFn = unsafe extern "C" fn(
            instance: *mut c_void,
            step: u32,
            chunks: *const GenChunk,
            count: usize,
            stride: usize,
        ) -> Status;
        /// Replaces a text (copied by the receiver before it returns; `format` from
        /// [`text_format`]). Since ABI 1.4.
        pub type TextSetFn = unsafe extern "C" fn(state: *mut c_void, text: Str, format: u32);
        /// Asks a plugin goal whether it should run (non-zero: yes). Since ABI 1.6.
        pub type GoalCheckFn = unsafe extern "C" fn(user: *mut c_void, mob: *const GoalMob) -> u32;
        /// Starts or stops a plugin goal. Since ABI 1.6.
        pub type GoalFn = unsafe extern "C" fn(user: *mut c_void, mob: *const GoalMob);
        /// Ticks a plugin goal: it writes what the mob does to `action`. Since ABI 1.6.
        pub type GoalTickFn =
            unsafe extern "C" fn(user: *mut c_void, mob: *const GoalMob, action: *mut GoalAction);
        /// Populates a batch of generated chunks (`chunks[i]` at `chunks + i * stride` bytes):
        /// their blocks are filled in, changes are kept. Since ABI 1.6.
        pub type PopulateFn = unsafe extern "C" fn(
            user: *mut c_void,
            world: *const WorldInfo,
            chunks: *const GenChunk,
            count: usize,
            stride: usize,
        ) -> Status;
        /// A packet listener; the event is valid for the call. Since ABI 1.7.
        pub type PacketFn =
            unsafe extern "C" fn(user: *mut c_void, ctx: *mut Context, event: *mut PacketEvent) -> Status;
        /// Replaces a packet's body (copied by the host before it returns); fails with
        /// [`status::INVALID_ARGUMENT`] for an empty or oversized body. Since ABI 1.7.
        pub type PacketSetFn = unsafe extern "C" fn(state: *mut c_void, body: Bytes) -> Status;
        /// Puts a packet body (copied by the host before it returns) before or after the packet
        /// a listener sees ([`packet_place`]). Since ABI 1.28.
        pub type PacketInsertFn =
            unsafe extern "C" fn(state: *mut c_void, place: u32, body: Bytes) -> Status;
        /// Puts a transaction before or after the packet a listener sees ([`packet_place`]) and
        /// writes its id. Since ABI 1.28.
        pub type PacketTransactionFn =
            unsafe extern "C" fn(state: *mut c_void, place: u32, id: *mut i32) -> Status;
        /// A transaction handler: a client answered a transaction of the plugin. Since ABI 1.28.
        pub type TransactionFn = unsafe extern "C" fn(
            user: *mut c_void,
            ctx: *mut Context,
            event: *const TransactionEvent,
        ) -> Status;
    }
    consts {
        /// Result codes ([`Status`]).
        pub mod status: Status {
            /// Success.
            OK = 0,
            /// A failure without a more specific code.
            ERROR = 1,
            /// The host or plugin does not support this call or value.
            UNSUPPORTED = 2,
            /// The thing does not exist (offline player, unknown key, stale handle).
            NOT_FOUND = 3,
            /// The context does not own this data; schedule a task on its owner instead.
            WRONG_OWNER = 4,
            /// An argument is invalid (bad UTF-8, unknown block state, out of range).
            INVALID_ARGUMENT = 5,
            /// The callee panicked; the panic was contained.
            PANICKED = 6,
            /// The call is not allowed in this phase (e.g. registering after `load`).
            WRONG_PHASE = 7,
            /// The plugin is disabled.
            DISABLED = 8,
        }
        /// Panic strategies ([`PluginInfo::panic_strategy`]).
        pub mod panic_strategy: u32 {
            /// `panic = "unwind"`: panics can be contained. Required.
            UNWIND = 0,
            /// `panic = "abort"`: a panic aborts the process. Refused by the host.
            ABORT = 1,
        }
        /// Log levels.
        pub mod log_level: u32 {
            /// Errors.
            ERROR = 1,
            /// Warnings.
            WARN = 2,
            /// Information.
            INFO = 3,
            /// Debug output.
            DEBUG = 4,
            /// Trace output.
            TRACE = 5,
        }
        /// Text formats of messages.
        pub mod text_format: u32 {
            /// Plain text.
            PLAIN = 0,
            /// A JSON text component, e.g. `{"text":"Hi","color":"gold"}`.
            JSON = 1,
        }
        /// Event kinds ([`EventHeader::kind`]) with the record each one points to.
        pub mod event: u32 {
            /// A player joined ([`PlayerEvent`]), after the join message.
            PLAYER_JOIN = 1,
            /// A player left ([`PlayerEvent`]).
            PLAYER_LEAVE = 2,
            /// A player sends a chat message ([`PlayerTextEvent`]); cancellable.
            PLAYER_CHAT = 3,
            /// A player runs a command ([`PlayerTextEvent`], without `/`); cancellable.
            PLAYER_COMMAND = 4,
            /// The players of a world that moved this tick ([`PlayersMovedEvent`]); batched.
            PLAYERS_MOVED = 5,
            /// An entity is about to take damage ([`EntityDamageEvent`]); cancellable,
            /// the amount can be changed.
            ENTITY_DAMAGE = 6,
            /// A player is about to break a block ([`BlockEvent`]); cancellable.
            BLOCK_BREAK = 7,
            /// A player is about to place a block ([`BlockEvent`]); cancellable.
            BLOCK_PLACE = 8,
            /// A player is about to fall asleep in a bed ([`BlockEvent`]: the bed's head);
            /// cancellable. Since ABI 1.3.
            PLAYER_BED_ENTER = 9,
            /// A player left its bed ([`BlockEvent`]: the bed's head). Since ABI 1.3.
            PLAYER_BED_LEAVE = 10,
            /// A bed or respawn anchor is about to become a player's respawn point
            /// ([`BlockEvent`]); cancellable. Since ABI 1.3.
            PLAYER_SPAWN_CHANGE = 11,
            /// A player logs in, after the server's own checks (bans, whitelist, player limit)
            /// in the login state, before configuration ([`LoginEvent`]); a refusal is a login
            /// disconnect. Runs on the global owner.
            /// Cancelled means refused: handlers may refuse with a message or let a refused
            /// player in. Since ABI 1.4.
            PLAYER_LOGIN = 12,
            /// A player died ([`PlayerDeathEvent`]): the death message and whether it keeps its
            /// inventory can be changed. Since ABI 1.4.
            PLAYER_DEATH = 13,
            /// A mob died ([`EntityDeathEvent`]). Since ABI 1.4.
            ENTITY_DEATH = 14,
            /// A player respawned, after death or the end credits ([`PlayerWorldEvent`]).
            /// Since ABI 1.4.
            PLAYER_RESPAWN = 15,
            /// A player arrived in another world through a portal or a teleport
            /// ([`PlayerWorldEvent`]). Since ABI 1.4.
            PLAYER_CHANGE_WORLD = 16,
            /// A player's game mode is about to change by `/gamemode` or the forced default
            /// game mode ([`GameModeEvent`]); cancellable. Since ABI 1.4.
            PLAYER_GAME_MODE_CHANGE = 17,
            /// A player uses its item on a block or in the air ([`InteractEvent`]);
            /// cancellable: nothing happens and the client is corrected. Since ABI 1.4.
            PLAYER_INTERACT = 18,
            /// A player sent a message on a channel a plugin registered
            /// ([`PluginMessageEvent`]). Since ABI 1.5.
            PLAYER_PLUGIN_MESSAGE = 19,
            /// A player completed an advancement ([`AdvancementEvent`]). Since ABI 1.5.
            PLAYER_ADVANCEMENT_DONE = 20,
            /// A player moved or turned ([`GameEvent`]: `entity` the player, `from`, `to`);
            /// cancellable: the player is set back to `from`. Handlers may change `to`: the
            /// player is teleported there. Fired per player and movement packet. Since ABI 1.6.
            /// Since ABI 1.28 `flags` holds what the client's packet claims:
            /// [`move_flag::ON_GROUND`] and [`move_flag::HORIZONTAL_COLLISION`].
            PLAYER_MOVE = 21,
            /// A player is about to be teleported ([`GameEvent`]: `entity`, `cause` from
            /// [`teleport_cause`], `from`, `to`); cancellable, `to` can be changed (also its
            /// world for players). Since ABI 1.6.
            PLAYER_TELEPORT = 22,
            /// A player uses its item on an entity ([`GameEvent`]: `entity` the player,
            /// `other` the entity clicked, `cause` the [`hand`], `key` the item's id, `to` the
            /// point clicked); cancellable. Since ABI 1.6.
            PLAYER_INTERACT_ENTITY = 23,
            /// A player is about to attack an entity (left click; [`GameEvent`]: `entity` the
            /// player, `other` the target, `key` the item's id); cancellable. Since ABI 1.6.
            PLAYER_ATTACK_ENTITY = 24,
            /// A player drops an item ([`GameEvent`]: `entity`, `item` the stack as SNBT);
            /// cancellable: the item stays in the inventory. Since ABI 1.6.
            PLAYER_DROP_ITEM = 25,
            /// An entity (a player or a mob) picks up an item, arrow or trident
            /// ([`GameEvent`]: `entity` the picker, `other` the item entity, `item` the stack,
            /// `value` how many it takes); cancellable. Since ABI 1.6.
            ENTITY_PICKUP_ITEM = 26,
            /// A player starts (`flags` 1) or stops (0) sneaking ([`GameEvent`]: `entity`).
            /// Since ABI 1.6.
            PLAYER_TOGGLE_SNEAK = 27,
            /// A player starts (`flags` 1) or stops (0) sprinting ([`GameEvent`]: `entity`).
            /// Since ABI 1.6.
            PLAYER_TOGGLE_SPRINT = 28,
            /// A player starts (`flags` 1) or stops (0) flying ([`GameEvent`]: `entity`);
            /// cancellable: the client is corrected. Since ABI 1.6.
            PLAYER_TOGGLE_FLIGHT = 29,
            /// A player selects another hotbar slot ([`GameEvent`]: `entity`, `value` the new
            /// slot, `extra` the previous one); cancellable: the client is set back. Since
            /// ABI 1.6.
            PLAYER_ITEM_HELD = 30,
            /// A player finishes eating or drinking an item ([`GameEvent`]: `entity`, `item`,
            /// `cause` the [`hand`]); cancellable: nothing is consumed and nothing applies.
            /// Since ABI 1.6.
            PLAYER_ITEM_CONSUME = 31,
            /// A player is about to be kicked ([`GameEvent`]: `entity`, `text` the reason as
            /// JSON, `text_out` replaces it); cancellable (not for protocol errors and
            /// shutdown). Since ABI 1.6.
            PLAYER_KICK = 32,
            /// A player's statistic changes ([`GameEvent`]: `entity`, `key` the statistic as
            /// scoreboard criteria name it, e.g. `minecraft.custom:minecraft.jump`, `value` the
            /// new value, `extra` the old one); cancellable. Since ABI 1.6.
            PLAYER_STATISTIC = 33,
            /// A player's client reports a resource pack status ([`GameEvent`]: `entity`,
            /// `key` the pack's UUID, `cause` from [`resource_pack_status`]). Since ABI 1.6.
            PLAYER_RESOURCE_PACK = 34,
            /// A player swaps the items of its hands ([`GameEvent`]: `entity`, `item` the main
            /// hand's, `other_item` the off hand's); cancellable. Since ABI 1.6.
            PLAYER_SWAP_HANDS = 35,
            /// A player gains experience points from an orb ([`GameEvent`]: `entity`, `other`
            /// the orb, `value` the points, changeable). Since ABI 1.6.
            PLAYER_EXP_CHANGE = 36,
            /// A player is about to throw or shoot a projectile from an item it uses
            /// ([`GameEvent`]: `entity`, `key` the projectile's entity type, e.g.
            /// `minecraft:snowball`); cancellable: the item stays. [`PROJECTILE_LAUNCH`] follows
            /// once the projectile exists. Since ABI 1.6.
            PLAYER_LAUNCH_PROJECTILE = 37,
            /// A fishing rod action of a player ([`GameEvent`]: `entity`, `cause` from
            /// [`fish_state`]); cancellable: no cast, or the bobber stays without pulling or
            /// loot. Since ABI 1.6.
            PLAYER_FISH = 38,
            /// An entity is about to be added to a world ([`GameEvent`]: `entity`,
            /// `entity_type`, `cause` from [`spawn_reason`], `to` where, `other` the parent or
            /// spawner entity when there is one); cancellable: it is not added. Not for
            /// players and entities loaded from disk. Since ABI 1.6.
            ENTITY_SPAWN = 40,
            /// An entity died and is about to drop its loot ([`GameEvent`]: `entity`,
            /// `entity_type`, `other` the killer, `key` the damage type, `item` the drops as an
            /// SNBT list, `item_out` replaces them (`[]` for none), `value` the experience,
            /// changeable). Players too, before their inventory drops (`item` is then their
            /// inventory). Since ABI 1.6.
            ENTITY_DROPS = 41,
            /// A mob is about to change its target ([`GameEvent`]: `entity` the mob, `other`
            /// the new target or [`Uuid::NIL`] when it forgets it, `cause` from
            /// [`target_reason`]); cancellable: it keeps its target. Since ABI 1.6.
            ENTITY_TARGET = 42,
            /// An explosion is about to happen ([`GameEvent`]: `entity` its source or
            /// [`Uuid::NIL`] for a block (`pos`, `state`: a bed or respawn anchor), `to` its
            /// centre, `amount` its radius (changeable), `flags` from [`explode_flag`]
            /// (changeable)); cancellable. Since ABI 1.6. `text` names the blocks (not air) it
            /// would blow up as `x,y,z;x,y,z`, and `text_out` in the same form replaces that
            /// list: only the blocks named there are destroyed (servers before 0.1.0-beta.3 leave
            /// `text` empty and ignore `text_out`).
            ENTITY_EXPLODE = 43,
            /// A projectile is launched ([`GameEvent`]: `entity` the projectile,
            /// `entity_type`, `other` its shooter); cancellable: it is removed. Since ABI 1.6.
            PROJECTILE_LAUNCH = 44,
            /// A projectile hits something ([`GameEvent`]: `entity` the projectile, `other` the
            /// entity hit, or for a block `pos`, `state` and `cause` the face hit, `source` its
            /// shooter); cancellable: the hit is ignored. Since ABI 1.6.
            PROJECTILE_HIT = 45,
            /// An entity is about to mount a vehicle ([`GameEvent`]: `entity` the passenger,
            /// `other` the vehicle); cancellable. Since ABI 1.6.
            VEHICLE_ENTER = 46,
            /// An entity is about to leave its vehicle ([`GameEvent`]: `entity` the passenger,
            /// `other` the vehicle); cancellable where Vanilla lets it stay (not when the
            /// vehicle or passenger is removed). Since ABI 1.6.
            VEHICLE_EXIT = 47,
            /// An animal is about to be tamed ([`GameEvent`]: `entity`, `other` the owner);
            /// cancellable: the attempt fails. Since ABI 1.6.
            ENTITY_TAME = 48,
            /// Two animals are about to make a child ([`GameEvent`]: `entity` the child (not
            /// yet added), `other` and `source` the parents, `player` the breeder, `value` the
            /// experience, changeable); cancellable. Since ABI 1.6.
            ENTITY_BREED = 49,
            /// An entity is about to travel through a portal ([`GameEvent`]: `entity`,
            /// `cause` from [`portal_kind`], `from`, `to` the destination, changeable; since
            /// ABI 1.8 also its world, e.g. the nether of an extra world); cancellable.
            /// Players too. Since ABI 1.6.
            ENTITY_PORTAL = 50,
            /// An entity is about to turn into another ([`GameEvent`]: `entity`,
            /// `entity_type`, `key` the new type, `other` the new entity, `cause` from
            /// [`transform_reason`]); cancellable: it stays. Since ABI 1.6.
            ENTITY_TRANSFORM = 51,
            /// A death protection item (totem of undying) is about to save an entity from
            /// death ([`GameEvent`]: `entity`, `entity_type`); cancellable: it dies. Since
            /// ABI 1.6.
            ENTITY_RESURRECT = 52,
            /// A player is about to dye a sheep ([`GameEvent`]: `entity` the sheep, `player`,
            /// `key` the dye colour, e.g. `lime`); cancellable: the dye stays. Since ABI 1.6.
            SHEEP_DYE_WOOL = 53,
            /// An entity is about to drop an item on its own, e.g. a chicken's egg
            /// ([`GameEvent`]: `entity`, `entity_type`, `key` the item); cancellable: nothing
            /// drops. Since ABI 1.6.
            ENTITY_DROP_ITEM = 54,
            /// A command is about to change an attribute of a living entity ([`GameEvent`]:
            /// `entity`, `entity_type`, `key` the attribute, e.g. `minecraft:scale`, `cause`
            /// from [`attribute_change`], `text` the modifier id (empty for the base value),
            /// `amount` the new base value or the modifier's amount, `value` the modifier's
            /// [`attribute_op`]); cancellable: the command fails. Not for the transient
            /// modifiers of effects and equipment. Since ABI 1.13.
            ENTITY_ATTRIBUTE_CHANGE = 55,
            /// A block is broken and about to drop ([`GameEvent`]: `player` who broke it or
            /// [`Uuid::NIL`], `pos`, `state` the broken state, `item` the drops as an SNBT
            /// list, `item_out` replaces them, `value` the experience, changeable);
            /// cancellable: nothing drops. Since ABI 1.6.
            BLOCK_DROP = 60,
            /// A crop, stem, cactus, cane, sapling stage or similar grows ([`GameEvent`]:
            /// `pos`, `key` the old state, `state` the new one); cancellable. Since ABI 1.6.
            BLOCK_GROW = 61,
            /// A block forms (snow, ice, concrete, obsidian, cobblestone; [`GameEvent`] as
            /// [`event::BLOCK_GROW`]); cancellable. Since ABI 1.6.
            BLOCK_FORM = 62,
            /// A block spreads (grass, mycelium, vines, fire, sculk; [`GameEvent`] as
            /// [`event::BLOCK_GROW`], `extra` unused); cancellable. Since ABI 1.6.
            BLOCK_SPREAD = 63,
            /// A block fades (ice and snow melt, coral dies, fire goes out, farmland dries;
            /// [`GameEvent`] as [`event::BLOCK_GROW`]); cancellable. Since ABI 1.6.
            BLOCK_FADE = 64,
            /// Leaves decay ([`GameEvent`]: `pos`, `key` the leaves); cancellable. Since ABI 1.6.
            LEAVES_DECAY = 65,
            /// A fluid flows into a block ([`GameEvent`]: `from` the source block's centre,
            /// `pos` the block it flows into, `key` its old state, `state` the new one);
            /// cancellable. Since ABI 1.6.
            BLOCK_FLUID_FLOW = 66,
            /// Fire destroys a block ([`GameEvent`]: `pos`, `key` the burnt state);
            /// cancellable. Since ABI 1.6.
            BLOCK_BURN = 67,
            /// A block catches fire ([`GameEvent`]: `pos` the fire, `cause` from
            /// [`ignite_cause`], `entity` or `player` the cause when known); cancellable.
            /// Since ABI 1.6.
            BLOCK_IGNITE = 68,
            /// A player uses bone meal ([`GameEvent`]: `player`, `pos`); cancellable. Since
            /// ABI 1.6.
            BLOCK_FERTILIZE = 69,
            /// A sapling or mushroom grows into a tree or huge mushroom ([`GameEvent`]: `pos`,
            /// `key` the sapling state, `player` when bone meal did it); cancellable. Since
            /// ABI 1.6.
            STRUCTURE_GROW = 70,
            /// A piston extends (`cause` 1) or retracts (0) ([`GameEvent`]: `pos`, `state`,
            /// `value` its facing as `Direction` index); cancellable. Since ABI 1.6. `text`
            /// names the blocks it moves, then those it breaks, as `x,y,z;x,y,z` (empty when it
            /// moves none; servers before 0.1.0-beta.3 leave it empty).
            BLOCK_PISTON = 71,
            /// A player changes a sign's text ([`GameEvent`]: `player`, `pos`, `flags` 1 for
            /// the front side, `text` the lines as a JSON array of strings, `text_out`
            /// replaces them (same form)); cancellable. Since ABI 1.6.
            SIGN_CHANGE = 72,
            /// A dispenser or dropper is about to dispense ([`GameEvent`]: `pos`, `state`,
            /// `item` the stack); cancellable. Since ABI 1.6.
            BLOCK_DISPENSE = 73,
            /// A chunk was loaded into memory ([`GameEvent`]: `pos` the chunk's x and z in
            /// `x` and `z`, `flags` 1 when it was generated now). Since ABI 1.6.
            CHUNK_LOAD = 74,
            /// A chunk is about to be unloaded ([`GameEvent`]: `pos` as
            /// [`event::CHUNK_LOAD`]). Since ABI 1.6.
            CHUNK_UNLOAD = 75,
            /// A world is about to be saved ([`GameEvent`]: `world`). Since ABI 1.6.
            WORLD_SAVE = 76,
            /// A world's weather is about to change ([`GameEvent`]: `world`, `cause` the new
            /// [`weather`], `extra` the old one); cancellable. Since ABI 1.6.
            WEATHER_CHANGE = 77,
            /// A world's time is about to skip ahead by sleeping ([`GameEvent`]: `world`,
            /// `value` the ticks skipped, changeable); cancellable. Since ABI 1.6.
            TIME_SKIP = 78,
            /// A nether portal is about to be created ([`GameEvent`]: `pos` its lowest
            /// corner, `entity` the entity whose travel created it or [`Uuid::NIL`] when fire
            /// lit it); cancellable. Since ABI 1.6.
            PORTAL_CREATE = 79,
            /// A world was loaded: an extra world of `soulshale.toml` or `world_create` /
            /// `world_load` ([`GameEvent`]: `world`, `key` its dimension key, `text` its
            /// folder). Since ABI 1.8.
            WORLD_LOAD = 80,
            /// An extra world is about to be unloaded ([`GameEvent`] as
            /// [`event::WORLD_LOAD`], `flags` 1 when its chunks are saved); cancellable: it
            /// stays loaded. Since ABI 1.8.
            WORLD_UNLOAD = 81,
            /// A world's overload regulator changed its level (`performance.overload`,
            /// [`GameEvent`]: `world`, `key` its dimension key, `value` the new level (0: no
            /// load shed), `extra` the old one, `amount` the smoothed tick time in
            /// milliseconds, `text` what the level sheds). Since ABI 1.14.
            WORLD_OVERLOAD = 82,
            /// A player's menu opens ([`GameEvent`]: `entity` the player, `key` the menu type,
            /// e.g. `minecraft:generic_9x3`, `value` the container id, `text` the title as JSON,
            /// `pos` the block when a block opened it, `flags` from [`menu_flag`]);
            /// cancellable: it stays closed. Since ABI 1.6.
            INVENTORY_OPEN = 90,
            /// A player clicks in its open menu ([`GameEvent`]: `entity`, `key` the menu type
            /// (`minecraft:inventory` for its own), `value` the slot (-999 outside), `extra`
            /// the button, `cause` from [`click`], `item` the slot's stack, `other_item` the
            /// cursor's, `flags` from [`menu_flag`]); cancellable: nothing changes and the
            /// client is corrected. Since ABI 1.6.
            INVENTORY_CLICK = 91,
            /// A player drags its cursor stack over slots ([`GameEvent`]: as
            /// [`event::INVENTORY_CLICK`], `text` the slots as a JSON array of numbers,
            /// `extra` the drag type: 0 split, 1 one each, 2 clone); cancellable. Since
            /// ABI 1.6.
            INVENTORY_DRAG = 92,
            /// A player's menu closed ([`GameEvent`]: as [`event::INVENTORY_OPEN`]). Since
            /// ABI 1.6.
            INVENTORY_CLOSE = 93,
            /// A crafting grid's result is computed ([`GameEvent`]: `entity` the player, `key`
            /// the recipe or empty, `item` the result, `item_out` replaces it). Since ABI 1.6.
            CRAFT_PREPARE = 94,
            /// A player takes a crafting result ([`GameEvent`]: as
            /// [`event::INVENTORY_CLICK`], `key` the recipe, `item` the result); cancellable.
            /// Since ABI 1.6.
            CRAFT_ITEM = 95,
            /// An anvil's result is computed ([`GameEvent`]: `entity` the player, `item` the
            /// result, `item_out` replaces it, `value` the level cost, changeable, `text` the
            /// new name). Since ABI 1.6.
            ANVIL_PREPARE = 96,
            /// A furnace, smoker or blast furnace finishes an item ([`GameEvent`]: `pos`,
            /// `state`, `other_item` the input, `item` the result, `item_out` replaces it);
            /// cancellable. Since ABI 1.6.
            FURNACE_SMELT = 97,
            /// A furnace starts burning fuel ([`GameEvent`]: `pos`, `state`, `item` the fuel,
            /// `value` the burn time in ticks, changeable); cancellable. Since ABI 1.6.
            FURNACE_BURN = 98,
            /// A player takes results out of a furnace ([`GameEvent`]: `entity`, `pos`,
            /// `item`, `value` the experience, changeable). Since ABI 1.6.
            FURNACE_EXTRACT = 99,
            /// A hopper or hopper minecart moves an item ([`GameEvent`]: `from` and `to` the
            /// containers' centres, `entity` the hopper minecart or [`Uuid::NIL`], `item` the
            /// stack moved); cancellable. Since ABI 1.6.
            INVENTORY_MOVE_ITEM = 100,
            /// A player enchants an item at an enchanting table ([`GameEvent`]: `entity`,
            /// `pos`, `item` the item, `value` the level cost, `text` the enchantments as SNBT);
            /// cancellable. Since ABI 1.6.
            ENCHANT_ITEM = 101,
            /// A brewing stand finishes brewing ([`GameEvent`]: `pos`, `item` the results as an
            /// SNBT list, `item_out` replaces them); cancellable. Since ABI 1.6.
            BREW = 102,
            /// A Bedrock player of the server's Bedrock frontend answered or closed a form a
            /// plugin sent with `bedrock_send_form` ([`BedrockFormEvent`]). Runs on the global
            /// owner. Since ABI 1.22.
            BEDROCK_FORM_RESPONSE = 110,
        }
        /// Flags of `subscribe_flags`. Since ABI 1.5.
        pub mod subscribe_flag: u32 {
            /// The handler is skipped while the event is cancelled (Bukkit's `ignoreCancelled`).
            IGNORE_CANCELLED = 1,
            /// The handler may run while its plugin is already in a call on the same thread:
            /// an event its own action fires (spawning, an explosion, damage) reaches it at
            /// once, nested, as in Bukkit. It gets its own context; host functions given the
            /// outer call's context answer [`status::INVALID_ARGUMENT`] until the handler
            /// returns. Nesting is limited
            /// ([`limits::MAX_CALL_DEPTH`]). Without it such a call is dropped. Since ABI 1.21.
            NESTED = 2,
        }
        /// Event priorities: handlers run from the lowest to the highest value, then monitors.
        pub mod priority: i32 {
            /// First.
            LOWEST = -200,
            /// Early.
            LOW = -100,
            /// Default.
            NORMAL = 0,
            /// Late.
            HIGH = 100,
            /// Last that may change the event.
            HIGHEST = 200,
            /// Observes the outcome; must not change the event.
            MONITOR = 1000,
        }
        /// Owners a task runs on ([`Owner::kind`]).
        pub mod owner: u32 {
            /// The server thread between ticks (global pre-phase).
            GLOBAL = 0,
            /// A world, between the players' packets and the world's simulation.
            WORLD = 1,
            /// The owner of a block position (today its world; a region later).
            LOCATION = 2,
            /// The owner of an entity; the task ends when the entity is gone.
            ENTITY = 3,
            /// A background thread off the tick (I/O, databases). No world access.
            BACKGROUND = 4,
        }
        /// Command node kinds ([`CommandNode::kind`]).
        pub mod node: u32 {
            /// A literal word.
            LITERAL = 0,
            /// An argument.
            ARGUMENT = 1,
        }
        /// Command argument types ([`CommandNode::arg_type`], [`CommandArg::kind`]).
        pub mod arg: u32 {
            /// `true` or `false` ([`CommandArg::int`] 0 or 1).
            BOOL = 0,
            /// A 32-bit integer, bounds from `min`/`max` ([`CommandArg::int`]).
            INTEGER = 1,
            /// A 64-bit integer ([`CommandArg::int`]).
            LONG = 2,
            /// A 32-bit float ([`CommandArg::float`]).
            FLOAT = 3,
            /// A 64-bit float ([`CommandArg::float`]).
            DOUBLE = 4,
            /// One word ([`CommandArg::text`]).
            WORD = 5,
            /// A word or a quoted string ([`CommandArg::text`]).
            STRING = 6,
            /// The rest of the input ([`CommandArg::text`]).
            GREEDY_STRING = 7,
            /// One player: a name or a selector ([`CommandArg::players`], one entry).
            PLAYER = 8,
            /// Players: names or selectors ([`CommandArg::players`]).
            PLAYERS = 9,
            /// A block position, relative coordinates resolved ([`CommandArg::pos`]).
            BLOCK_POS = 10,
            /// One entity: a selector or a UUID ([`CommandArg::players`], one entry). Since
            /// ABI 1.5.
            ENTITY = 11,
            /// Entities: a selector or a UUID ([`CommandArg::players`]). Since ABI 1.5.
            ENTITIES = 12,
            /// A position, relative and local coordinates resolved ([`CommandArg::vec`]).
            /// Since ABI 1.5.
            VEC3 = 13,
            /// A rotation, relative values resolved ([`CommandArg::vec`]: `x` yaw, `y`
            /// pitch). Since ABI 1.5.
            ROTATION = 14,
            /// A resource location, e.g. `minecraft:stone` ([`CommandArg::text`], with its
            /// namespace). Since ABI 1.5.
            IDENTIFIER = 15,
            /// A block state with optional NBT, as typed ([`CommandArg::text`]). Since ABI 1.5.
            BLOCK_STATE = 16,
            /// An item with optional components, as typed ([`CommandArg::text`]), e.g.
            /// `diamond_sword[damage=5]`. Since ABI 1.5.
            ITEM_STACK = 17,
            /// A text component in SNBT or JSON, as typed ([`CommandArg::text`]). Since
            /// ABI 1.5.
            COMPONENT = 18,
            /// An SNBT compound, as typed ([`CommandArg::text`]). Since ABI 1.5.
            NBT_COMPOUND = 19,
            /// A game mode ([`CommandArg::int`], one of [`game_mode`]). Since ABI 1.5.
            GAME_MODE = 20,
            /// A duration like `5s` or `2d`, in ticks ([`CommandArg::int`]). Since ABI 1.5.
            TIME = 21,
            /// A UUID in its text form ([`CommandArg::text`]). Since ABI 1.5.
            UUID = 22,
        }
        /// Command senders ([`Sender::kind`]).
        pub mod sender: u32 {
            /// The server console.
            CONSOLE = 0,
            /// A player ([`Sender::player`]).
            PLAYER = 1,
            /// A command block or command block minecart. Since ABI 1.5.
            COMMAND_BLOCK = 2,
            /// An entity that is no player, e.g. through `execute as` ([`Sender::player`] holds
            /// its UUID). Since ABI 1.5.
            ENTITY = 3,
        }
        /// Answers of a permission provider.
        pub mod permission: u32 {
            /// Denied.
            DENY = 0,
            /// Granted.
            ALLOW = 1,
            /// Not decided: the server's default applies (operators and the console).
            UNDEFINED = 2,
        }
        /// Special values.
        pub mod limits: u32 {
            /// [`CommandNode::parent`] of top-level nodes.
            ROOT = u32::MAX,
            /// No world ([`Owner::world`], [`Sender::world`]).
            NO_WORLD = u32::MAX,
            /// A block state id that is no block: written by `blocks_get` for positions
            /// outside loaded chunks, skipped by `blocks_set`. Since ABI 1.2.
            NO_BLOCK = u32::MAX,
            /// The most blocks one `blocks_get` or `blocks_set` call covers. Since ABI 1.2.
            MAX_BOX_VOLUME = 1 << 24,
            /// The first event kind `event_register` hands out. Since ABI 1.5.
            FIRST_CUSTOM_EVENT = 192,
            /// How many plugin calls may be nested on one thread
            /// ([`subscribe_flag::NESTED`]); a deeper call is dropped. Since ABI 1.21.
            MAX_CALL_DEPTH = 8,
            /// The longest form JSON `bedrock_send_form` takes, in bytes. Since ABI 1.22.
            MAX_FORM_JSON = 1 << 18,
            /// The last event kind `event_register` hands out. Since ABI 1.5.
            LAST_CUSTOM_EVENT = 255,
            /// The longest plugin message in bytes (Vanilla's limit of client payloads).
            /// Since ABI 1.5.
            MAX_PLUGIN_MESSAGE = 32767,
            /// The most channels a plugin registers. Since ABI 1.5.
            MAX_CHANNELS = 128,
            /// The longest SNBT text the host parses (entity, item and block entity data).
            /// Since ABI 1.5.
            MAX_SNBT = 1 << 21,
            /// The most entries one `set_hosted_plugins` call reports. Since ABI 1.11.
            MAX_HOSTED_PLUGINS = 4096,
        }
        /// Why a login was refused ([`LoginEvent::reason`]). Since ABI 1.4.
        pub mod login_reason: u32 {
            /// Not refused.
            ALLOWED = 0,
            /// The player or its address is banned.
            BANNED = 1,
            /// The whitelist is on and the player is not on it.
            NOT_WHITELISTED = 2,
            /// The server is full.
            FULL = 3,
            /// Refused by a plugin.
            PLUGIN = 4,
        }
        /// What a player does with its item ([`InteractEvent::action`]). Since ABI 1.4.
        pub mod interact: u32 {
            /// Uses the item on a block (right click on a block).
            USE_ON_BLOCK = 0,
            /// Uses the item in the air (right click).
            USE_ITEM = 1,
            /// Hits a block (left click, start of breaking it; `pos`, `face`, `state` set).
            /// Since ABI 1.6.
            LEFT_CLICK_BLOCK = 2,
            /// Swings in the air (left click). Since ABI 1.6.
            LEFT_CLICK_AIR = 3,
            /// Steps on a pressure plate, tripwire or farmland (`pos`, `state` set; `item`
            /// empty). Since ABI 1.6.
            PHYSICAL = 4,
        }
        /// Hands ([`InteractEvent::hand`]). Since ABI 1.4.
        pub mod hand: u32 {
            /// The main hand.
            MAIN = 0,
            /// The off hand.
            OFF = 1,
        }
        /// Game modes ([`GameModeEvent`]). Since ABI 1.4.
        pub mod game_mode: u32 {
            /// Survival.
            SURVIVAL = 0,
            /// Creative.
            CREATIVE = 1,
            /// Adventure.
            ADVENTURE = 2,
            /// Spectator.
            SPECTATOR = 3,
        }
        /// Value types of persistent data, the NBT tag ids they are stored as. Numbers and
        /// arrays are little-endian, strings UTF-8. Since ABI 1.4.
        pub mod data_type: u32 {
            /// One byte (`i8`).
            BYTE = 1,
            /// `i16`.
            SHORT = 2,
            /// `i32`.
            INT = 3,
            /// `i64`.
            LONG = 4,
            /// `f32`.
            FLOAT = 5,
            /// `f64`.
            DOUBLE = 6,
            /// Bytes.
            BYTE_ARRAY = 7,
            /// A UTF-8 string.
            STRING = 8,
            /// A list, as its SNBT text (UTF-8). Since ABI 1.20.
            LIST = 9,
            /// A compound (Bukkit's nested `PersistentDataContainer`), as its SNBT text
            /// (UTF-8). Since ABI 1.20.
            COMPOUND = 10,
            /// `i32` values.
            INT_ARRAY = 11,
            /// `i64` values.
            LONG_ARRAY = 12,
        }
        /// Limits of persistent data. Since ABI 1.4.
        pub mod data_limits: u32 {
            /// The longest value in bytes.
            MAX_VALUE = 1 << 16,
            /// The most keys of one entity.
            MAX_KEYS = 256,
            /// The longest key in bytes.
            MAX_KEY = 256,
        }
        /// Sound categories ([`SoundSpec::source`], `player_stop_sound`), as `/playsound`'s
        /// sources. Since ABI 1.5.
        pub mod sound_source: u32 {
            /// `master`.
            MASTER = 0,
            /// `music`.
            MUSIC = 1,
            /// `record`.
            RECORD = 2,
            /// `weather`.
            WEATHER = 3,
            /// `block`.
            BLOCK = 4,
            /// `hostile`.
            HOSTILE = 5,
            /// `neutral`.
            NEUTRAL = 6,
            /// `player`.
            PLAYER = 7,
            /// `ambient`.
            AMBIENT = 8,
            /// `voice`.
            VOICE = 9,
            /// `ui`.
            UI = 10,
            /// Every category (`player_stop_sound` only).
            ANY = u32::MAX,
        }
        /// Properties of a player for `player_get` and `player_set`. Values are `f64`;
        /// flags are 0 or 1. Since ABI 1.5.
        pub mod player_prop: u32 {
            /// Health (0 kills the player).
            HEALTH = 1,
            /// Maximum health (the `max_health` attribute; read only).
            MAX_HEALTH = 2,
            /// Food level, 0 to 20.
            FOOD = 3,
            /// Saturation, 0 to the food level.
            SATURATION = 4,
            /// Exhaustion, 0 to 40.
            EXHAUSTION = 5,
            /// Experience level.
            XP_LEVEL = 6,
            /// Progress to the next level, 0 to 1.
            XP_PROGRESS = 7,
            /// Total experience points (read only).
            XP_TOTAL = 8,
            /// Game mode, one of [`game_mode`] (set: as `/gamemode`, with the change event).
            GAME_MODE = 9,
            /// Flying now.
            FLYING = 10,
            /// May fly (`Abilities.mayfly`; a game mode change sets it again). Settable since
            /// ABI 1.18; taking it away ends the flight.
            MAY_FLY = 11,
            /// Flying speed, -1 to 1 (Vanilla's default 0.05). Settable since ABI 1.18.
            FLY_SPEED = 12,
            /// Walking speed, -1 to 1 (Vanilla's default 0.1; set: the `movement_speed` base
            /// too). Settable since ABI 1.18.
            WALK_SPEED = 13,
            /// The selected hotbar slot, 0 to 8.
            SELECTED_SLOT = 14,
            /// Air supply in ticks.
            AIR = 15,
            /// Ticks it still burns.
            FIRE_TICKS = 16,
            /// Ignored by the night skip: counts as sleeping while another player sleeps
            /// (Bukkit's `setSleepingIgnored`; not saved). Since ABI 1.12.
            SLEEPING_IGNORED = 17,
            /// The player's own time, only sent to it (Bukkit's `setPlayerTime`; not saved).
            /// Set: an own time that runs on with the world's, this many ticks ahead (0: the
            /// world's time again). Get: the offset of the own time, 0 without one. Since
            /// ABI 1.18.
            PLAYER_TIME = 18,
            /// Set: an own time that stands still at the world's day start plus this many
            /// ticks (`setPlayerTime(time, false)`). Get: 1 when the own time stands still.
            /// Since ABI 1.18.
            PLAYER_TIME_FIXED = 19,
            /// The player's own weather, only sent to it (Bukkit's `setPlayerWeather`; not
            /// saved): 0 the world's, 1 clear, 2 downfall. Since ABI 1.18.
            PLAYER_WEATHER = 20,
            /// Ticks left in which hits only count by what they deal above the last one
            /// (`invulnerableTime`, Bukkit's `setNoDamageTicks`). Since ABI 1.19.
            NO_DAMAGE_TICKS = 21,
        }
        /// Flags of `entity_effect_add`. Since ABI 1.5.
        pub mod effect_flag: u32 {
            /// Ambient (as from a beacon).
            AMBIENT = 1,
            /// Without particles.
            HIDE_PARTICLES = 2,
            /// Without the icon in the inventory and HUD.
            HIDE_ICON = 4,
        }
        /// Scoreboard display slots (`objective_display`), Vanilla's `DisplaySlot` ids; the
        /// team sidebars follow as `SIDEBAR_TEAM_BLACK + colour index`. Since ABI 1.5.
        pub mod display_slot: u32 {
            /// The player list.
            LIST = 0,
            /// The sidebar.
            SIDEBAR = 1,
            /// Below the name.
            BELOW_NAME = 2,
            /// The sidebar of members of black teams (+ colour index up to 15, white).
            SIDEBAR_TEAM_BLACK = 3,
        }
        /// Properties of a boss bar for `bossbar_set`. Since ABI 1.5.
        pub mod bossbar_prop: u32 {
            /// The value, 0 to the maximum.
            VALUE = 0,
            /// The maximum, at least 1.
            MAX = 1,
            /// The colour, one of [`bossbar_color`].
            COLOR = 2,
            /// The style, one of [`bossbar_style`].
            STYLE = 3,
            /// Visible (0 or 1).
            VISIBLE = 4,
        }
        /// Boss bar colours. Since ABI 1.5.
        pub mod bossbar_color: u32 {
            /// Pink.
            PINK = 0,
            /// Blue.
            BLUE = 1,
            /// Red.
            RED = 2,
            /// Green.
            GREEN = 3,
            /// Yellow.
            YELLOW = 4,
            /// Purple.
            PURPLE = 5,
            /// White.
            WHITE = 6,
        }
        /// Boss bar styles. Since ABI 1.5.
        pub mod bossbar_style: u32 {
            /// One bar.
            PROGRESS = 0,
            /// 6 notches.
            NOTCHED_6 = 1,
            /// 10 notches.
            NOTCHED_10 = 2,
            /// 12 notches.
            NOTCHED_12 = 3,
            /// 20 notches.
            NOTCHED_20 = 4,
        }
        /// The server's access lists (`access_set`, `access_get`). Since ABI 1.5.
        pub mod access_list: u32 {
            /// Operators (`ops.json`, level 4 on add).
            OPERATOR = 0,
            /// The whitelist.
            WHITELIST = 1,
            /// Banned players.
            BAN = 2,
            /// Banned IP addresses (the address in `name`).
            IP_BAN = 3,
            /// Whether the whitelist is on (`add` switches it on, otherwise off).
            WHITELIST_ON = 4,
        }
        /// Who has a registered permission node when no provider decides. Since ABI 1.5.
        pub mod permission_default: u32 {
            /// Nobody.
            FALSE = 0,
            /// Everyone.
            TRUE = 1,
            /// Operators (the default of unregistered nodes).
            OP = 2,
            /// Everyone but operators.
            NOT_OP = 3,
        }
        /// Weather (`world_set_weather`). Since ABI 1.5.
        pub mod weather: u32 {
            /// Clear.
            CLEAR = 0,
            /// Rain.
            RAIN = 1,
            /// Thunder.
            THUNDER = 2,
        }
        /// Why a player is teleported ([`event::PLAYER_TELEPORT`]). Since ABI 1.6.
        pub mod teleport_cause: u32 {
            /// Anything else.
            UNKNOWN = 0,
            /// `/tp`, `/teleport`, `/spreadplayers` and similar commands.
            COMMAND = 1,
            /// A plugin (`entity_teleport`).
            PLUGIN = 2,
            /// An ender pearl.
            ENDER_PEARL = 3,
            /// A chorus fruit or another consumable that teleports.
            CONSUMABLE = 4,
            /// A spectator teleports to an entity.
            SPECTATE = 5,
            /// An end gateway.
            END_GATEWAY = 6,
            /// Dismounting a vehicle.
            DISMOUNT = 7,
        }
        /// Resource pack statuses ([`event::PLAYER_RESOURCE_PACK`]), Vanilla's action ids.
        /// Since ABI 1.6.
        pub mod resource_pack_status: u32 {
            /// Loaded.
            SUCCESSFULLY_LOADED = 0,
            /// The player declined it.
            DECLINED = 1,
            /// The download failed.
            FAILED_DOWNLOAD = 2,
            /// The player accepted it.
            ACCEPTED = 3,
            /// Downloaded.
            DOWNLOADED = 4,
            /// The URL is invalid.
            INVALID_URL = 5,
            /// Reloading failed.
            FAILED_RELOAD = 6,
            /// The client discarded it.
            DISCARDED = 7,
        }
        /// Why an entity spawns ([`event::ENTITY_SPAWN`]): Vanilla's `EntitySpawnReason` from
        /// 1 on. Since ABI 1.6.
        pub mod spawn_reason: u32 {
            /// Entities without a Vanilla reason (items, projectiles, experience orbs,
            /// lightning).
            DEFAULT = 0,
            /// Natural spawning.
            NATURAL = 1,
            /// World generation.
            CHUNK_GENERATION = 2,
            /// A monster spawner.
            SPAWNER = 3,
            /// A structure being placed.
            STRUCTURE = 4,
            /// Breeding.
            BREEDING = 5,
            /// Summoned by a mob (evoker vexes, ...).
            MOB_SUMMONED = 6,
            /// A jockey's rider.
            JOCKEY = 7,
            /// An event (cat and phantom spawning, wandering traders).
            EVENT = 8,
            /// A conversion (zombie villager cured, ...).
            CONVERSION = 9,
            /// Zombie reinforcements.
            REINFORCEMENT = 10,
            /// Triggered (golems built, ...).
            TRIGGERED = 11,
            /// Emptied from a bucket.
            BUCKET = 12,
            /// A spawn egg or another spawning item.
            SPAWN_ITEM_USE = 13,
            /// `/summon`.
            COMMAND = 14,
            /// A dispenser.
            DISPENSER = 15,
            /// A patrol.
            PATROL = 16,
            /// A trial spawner.
            TRIAL_SPAWNER = 17,
            /// Arrived from another world.
            DIMENSION_TRAVEL = 18,
            /// A plugin (`entity_spawn`).
            PLUGIN = 19,
        }
        /// Why a mob changes its target ([`event::ENTITY_TARGET`]). Since ABI 1.6.
        pub mod target_reason: u32 {
            /// Anything else.
            UNKNOWN = 0,
            /// The nearest player.
            CLOSEST_PLAYER = 1,
            /// The nearest entity of a kind it hunts.
            CLOSEST_ENTITY = 2,
            /// It was hurt by the target.
            RETALIATE = 3,
            /// Its owner was hurt by or hurt the target.
            OWNER = 4,
            /// It defends a village.
            DEFEND_VILLAGE = 5,
            /// It forgets its target (lost, dead or out of reach).
            FORGET = 6,
            /// Anger (memories, neutral mobs, raids).
            ANGER = 7,
            /// A plugin (`mob_set_target`).
            PLUGIN = 8,
        }
        /// Flags of an explosion ([`event::ENTITY_EXPLODE`], `explode`). Since ABI 1.6.
        pub mod explode_flag: u32 {
            /// It breaks blocks.
            BREAK_BLOCKS = 1,
            /// It sets fire.
            FIRE = 2,
        }
        /// Portals ([`event::ENTITY_PORTAL`]). Since ABI 1.6.
        pub mod portal_kind: u32 {
            /// A nether portal.
            NETHER = 0,
            /// An end portal.
            END = 1,
            /// An end gateway.
            END_GATEWAY = 2,
        }
        /// The environment of a world (Bukkit's `World.Environment`): its dimension type.
        /// Since ABI 1.8.
        pub mod environment: u32 {
            /// `minecraft:overworld`.
            NORMAL = 0,
            /// `minecraft:the_nether`.
            NETHER = 1,
            /// `minecraft:the_end`.
            THE_END = 2,
            /// Another dimension type (a data pack's).
            CUSTOM = 3,
        }
        /// Flags of [`WorldCreate`]. Since ABI 1.8.
        pub mod world_create_flag: u32 {
            /// `seed` is set; without it the seed is random.
            SEED = 1,
            /// No structures are generated.
            NO_STRUCTURES = 2,
            /// Only load a world its folder holds; [`status::NOT_FOUND`] when it holds none
            /// (`world_open`). Since ABI 1.18.
            EXISTING = 4,
        }
        /// Flags of [`WorldDetails`]. Since ABI 1.8.
        pub mod world_flag: u32 {
            /// The world is loaded.
            LOADED = 1,
            /// An extra world (own folder); otherwise a dimension of the default world.
            EXTRA = 2,
        }
        /// Flags of [`BlockTypeInfo`]. Since ABI 1.10.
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
        /// Flags of [`ItemTypeInfo`]. Since ABI 1.10.
        pub mod item_type_flag: u32 {
            /// Has a default `food` component.
            EDIBLE = 1,
            /// Has a default `jukebox_playable` component (a music disc).
            RECORD = 2,
            /// Has a default `compostable` component.
            COMPOSTABLE = 4,
        }
        /// Why an entity turns into another ([`event::ENTITY_TRANSFORM`]). Since ABI 1.6.
        pub mod transform_reason: u32 {
            /// Anything else.
            UNKNOWN = 0,
            /// A zombie villager is cured.
            CURED = 1,
            /// A villager is killed by a zombie and becomes a zombie villager.
            INFECTION = 2,
            /// A zombie drowns, or a husk turns into a zombie.
            DROWNED = 3,
            /// A skeleton freezes into a stray.
            FROZEN = 4,
            /// Struck by lightning (pig, villager, mooshroom, creeper).
            LIGHTNING = 5,
            /// A piglin or hoglin zombifies in the overworld.
            PIGLIN_ZOMBIFIED = 6,
            /// A mooshroom is sheared.
            SHEARED = 7,
            /// A slime or magma cube splits.
            SPLIT = 8,
            /// A tadpole grows up.
            METAMORPHOSIS = 9,
        }
        /// What a player does with a fishing rod ([`event::PLAYER_FISH`]). Since ABI 1.6.
        pub mod fish_state: u32 {
            /// The rod is cast.
            FISHING = 0,
            /// The bobber pulls a hooked entity.
            CAUGHT_ENTITY = 1,
            /// A fish (or other fishing loot) is caught.
            CAUGHT_FISH = 2,
            /// The bobber is reeled in from the ground.
            IN_GROUND = 3,
            /// The bobber is reeled in with nothing.
            REEL_IN = 4,
        }
        /// What set a block on fire ([`event::BLOCK_IGNITE`]). Since ABI 1.6.
        pub mod ignite_cause: u32 {
            /// Anything else.
            UNKNOWN = 0,
            /// Flint and steel or a fire charge used by a player.
            FLINT_AND_STEEL = 1,
            /// Lava.
            LAVA = 2,
            /// Lightning.
            LIGHTNING = 3,
            /// Fire spreading.
            SPREAD = 4,
            /// A fireball.
            FIREBALL = 5,
            /// An explosion.
            EXPLOSION = 6,
            /// A burning projectile.
            ARROW = 7,
        }
        /// Click types of menus ([`event::INVENTORY_CLICK`]), Vanilla's ids. Since ABI 1.6.
        pub mod click: u32 {
            /// Picks up or puts down (left or right click).
            PICKUP = 0,
            /// Shift click.
            QUICK_MOVE = 1,
            /// A number key or the off-hand key (`extra` the hotbar slot, 40 the off hand).
            SWAP = 2,
            /// Middle click (creative).
            CLONE = 3,
            /// Drops (Q, with control the stack).
            THROW = 4,
            /// A drag step.
            QUICK_CRAFT = 5,
            /// Double click: collects the stack.
            PICKUP_ALL = 6,
        }
        /// Flags of menu events. Since ABI 1.6.
        pub mod menu_flag: u32 {
            /// The menu was opened by a plugin (`menu_open`).
            PLUGIN = 1,
        }
        /// Properties of any entity for `entity_get` and `entity_set` (players too). Values
        /// are `f64`; flags 0 or 1. Since ABI 1.6.
        pub mod entity_prop: u32 {
            /// Health of a living entity.
            HEALTH = 1,
            /// Its maximum health (read only; the `max_health` attribute).
            MAX_HEALTH = 2,
            /// Absorption hearts.
            ABSORPTION = 3,
            /// Ticks it still burns.
            FIRE_TICKS = 4,
            /// Ticks it froze in powder snow.
            FREEZE_TICKS = 5,
            /// Air supply in ticks.
            AIR = 6,
            /// Fall distance in blocks.
            FALL_DISTANCE = 7,
            /// Without gravity.
            NO_GRAVITY = 8,
            /// Silent.
            SILENT = 9,
            /// Glowing (the flag of its data, not the effect).
            GLOWING = 10,
            /// Invulnerable (except to creative players and the void).
            INVULNERABLE = 11,
            /// A mob without AI.
            NO_AI = 12,
            /// A mob that never despawns.
            PERSISTENT = 13,
            /// Its custom name is always shown.
            CUSTOM_NAME_VISIBLE = 14,
            /// Invisible (the shared flag, not the effect).
            INVISIBLE = 15,
            /// On the ground (read only).
            ON_GROUND = 16,
            /// The age of an animal or villager (negative: a baby).
            AGE = 17,
            /// Ticks it exists (read only for players).
            TICKS_LIVED = 18,
            /// Ticks before it may use a portal again.
            PORTAL_COOLDOWN = 19,
            /// Sneaking (read only).
            SNEAKING = 20,
            /// Sprinting (read only).
            SPRINTING = 21,
            /// The entity's network id in packets (`Entity.getId`, Bukkit's `getEntityId`;
            /// read only). Since ABI 1.12.
            NETWORK_ID = 22,
            /// The width of its bounding box in blocks, for its current pose and size (read
            /// only). Since ABI 1.24.
            WIDTH = 23,
            /// The height of its bounding box in blocks, for its current pose and size (read
            /// only). Since ABI 1.24.
            HEIGHT = 24,
            /// Its yaw (`yRot`) in degrees; setting it turns it in place without a teleport.
            /// Since ABI 1.27.
            YAW = 25,
            /// Its pitch (`xRot`) in degrees, -90 to 90. Since ABI 1.27.
            PITCH = 26,
            /// The yaw of its head (`yHeadRot`) in degrees. Since ABI 1.27.
            HEAD_YAW = 27,
            /// The yaw of a living entity's body (`yBodyRot`) in degrees. Since ABI 1.27.
            BODY_YAW = 28,
            /// Its pose (`Pose` in protocol order: 0 standing, 1 fall flying, 2 sleeping, 3
            /// swimming, 5 crouching, ...); set only for an NPC ([`HostApi::npc_spawn`]) or a
            /// mannequin. Since ABI 1.27.
            POSE = 29,
            /// An NPC's Vanilla AI (its goals, target selection and kind-specific AI); its
            /// navigation and movement run either way. `INVALID_ARGUMENT` for an entity that
            /// is no NPC. Since ABI 1.27.
            NPC_AI = 30,
            /// Whether a mob follows a path of its navigation (read only). Since ABI 1.27.
            NAVIGATING = 31,
            /// Setting it to 1 makes a mob jump with its next AI tick (`JumpControl.jump`);
            /// reads 0. Since ABI 1.27.
            JUMP = 32,
            /// Whether a player NPC is shown in the tab list. Since ABI 1.27.
            NPC_LISTED = 33,
            /// The hand ([`hand`]) whose item a living entity uses now (`isUsingItem`,
            /// `getUsedItemHand`; Bukkit's `getActiveItemHand`), -1 while it uses none (read
            /// only). Since ABI 1.30.
            ITEM_USE_HAND = 34,
            /// Ticks the item use still takes (`useItemRemaining`; 0 while none goes on). Set
            /// (players): the use going on ends that many ticks from now. Since ABI 1.30.
            ITEM_USE_REMAINING = 35,
            /// Setting it to a hand ([`hand`]) starts using the item in that hand as
            /// `LivingEntity.startUsingItem` does: nothing while an item is in use or the hand
            /// is empty (players; reads 0). Since ABI 1.30.
            ITEM_USE_START = 36,
            /// Setting it ends the item use as one of [`item_use_end`] says; nothing while none
            /// goes on. Mobs take only [`item_use_end::STOP`] (reads 0). Since ABI 1.30.
            ITEM_USE_END = 37,
        }
    }
    structs {

    }
}
