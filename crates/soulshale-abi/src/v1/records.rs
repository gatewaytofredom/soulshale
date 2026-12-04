//! ABI 1.x (frozen): records of events, specs and providers.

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
        /// A title for `player_send_title`. Since ABI 1.4.
        pub struct TitleSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The title; empty for none.
            pub title: Str,
            /// The subtitle; empty for none.
            pub subtitle: Str,
            /// Format of both, from [`text_format`].
            pub format: u32,
            /// Ticks to fade in.
            pub fade_in: i32,
            /// Ticks to stay.
            pub stay: i32,
            /// Ticks to fade out.
            pub fade_out: i32,
        }
        /// [`event::PLAYER_PLUGIN_MESSAGE`]. Since ABI 1.5.
        pub struct PluginMessageEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player's world.
            pub world: u32,
            /// The player.
            pub player: Uuid,
            /// The channel, e.g. `myplugin:sync`.
            pub channel: Str,
            /// The payload.
            pub data: Bytes,
        }
        /// [`event::PLAYER_ADVANCEMENT_DONE`]. Since ABI 1.5.
        pub struct AdvancementEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player's world.
            pub world: u32,
            /// The player.
            pub player: Uuid,
            /// The advancement, e.g. `minecraft:story/mine_stone`.
            pub advancement: Str,
        }
        /// [`event::BEDROCK_FORM_RESPONSE`]. Since ABI 1.22.
        pub struct BedrockFormEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player (its Java UUID).
            pub player: Uuid,
            /// The form's id from `bedrock_send_form`.
            pub form: u32,
            /// Non-zero when the player closed the form without an answer (`data` is empty).
            pub closed: u32,
            /// The client's answer as JSON text, as the Bedrock form protocol defines it (a
            /// button index, a boolean or an array of values); checked to be JSON.
            pub data: Str,
        }
        /// An event of a kind from `event_register`, fired by a plugin with `event_fire`.
        /// Since ABI 1.5.
        pub struct CustomEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The name the kind was registered with.
            pub name: Str,
            /// The id of the plugin that fired it.
            pub source: Str,
            /// The payload, in a format the plugins agree on.
            pub data: Bytes,
        }
        /// A sound for `player_play_sound`. Since ABI 1.5.
        pub struct SoundSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The sound event, e.g. `minecraft:entity.experience_orb.pickup` (also sounds of
            /// resource packs).
            pub sound: Str,
            /// One of [`sound_source`].
            pub source: u32,
            /// Where it plays.
            pub pos: Vec3,
            /// Volume (1 is normal; above 1 widens its range).
            pub volume: f32,
            /// Pitch, 0.5 to 2.
            pub pitch: f32,
            /// Seed of the sound's variant choice.
            pub seed: i64,
        }
        /// Particles for `player_spawn_particle`. Since ABI 1.5.
        pub struct ParticleSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The particle as `/particle` takes it: its id with options as SNBT, e.g.
            /// `minecraft:dust{color:[1.0,0.0,0.0],scale:1.0}`.
            pub particle: Str,
            /// Where they appear.
            pub pos: Vec3,
            /// The spread on each axis (with `count` 0: the direction of motion).
            pub delta: Vec3,
            /// Speed.
            pub speed: f32,
            /// Count (0: one particle moving along `delta`).
            pub count: i32,
            /// Non-zero to show them up to 512 blocks away (`force`), else 32.
            pub force: u32,
        }
        /// A world's weather (`world_weather`), as `level.dat` keeps it: times in ticks, 0
        /// when not set (Vanilla then rolls a new one). Since ABI 1.16.
        pub struct WeatherInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// The weather now, one of [`weather`].
            pub weather: u32,
            /// Ticks until the rain starts or stops (`rainTime`).
            pub rain_time: i32,
            /// Ticks until the thunder starts or stops (`thunderTime`).
            pub thunder_time: i32,
            /// Ticks of clear weather left that `/weather clear` set (`clearWeatherTime`).
            pub clear_time: i32,
        }
        /// What `player_info` reports about an online player. Since ABI 1.5.
        pub struct PlayerInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// Its world.
            pub world: u32,
            /// Its game mode, one of [`game_mode`].
            pub game_mode: u32,
            /// Its operator level, 0 for none.
            pub op_level: u32,
            /// Its latency in milliseconds, as the player list shows it.
            pub ping: i32,
        }
        /// What `server_stats` reports. Since ABI 1.5.
        pub struct ServerStats {
            /// Size of this record in bytes.
            pub size: u32,
            /// The server's tick count.
            pub tick: u64,
            /// Average milliseconds per tick over the last 100 ticks.
            pub mspt: f64,
            /// Ticks per second over the last 100 ticks (at most the tick rate).
            pub tps: f64,
            /// The tick rate (20 unless changed with `/tick rate`).
            pub tick_rate: f64,
            /// Online players.
            pub online: u32,
            /// The player limit.
            pub max_players: u32,
        }
        /// A place in a world. Since ABI 1.5.
        pub struct Location {
            /// The world.
            pub world: u32,
            /// The position.
            pub pos: Vec3,
            /// Yaw in degrees.
            pub yaw: f32,
            /// Pitch in degrees.
            pub pitch: f32,
        }
        /// Where a task runs.
        pub struct Owner {
            /// One of [`owner`].
            pub kind: u32,
            /// The world (`WORLD`, `LOCATION`, `ENTITY`).
            pub world: u32,
            /// The position (`LOCATION`).
            pub pos: BlockPos,
            /// The entity (`ENTITY`).
            pub entity: Uuid,
        }
        /// A task to schedule.
        pub struct TaskSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// Where it runs.
            pub owner: Owner,
            /// Ticks before the first run (0 = the owner's next turn).
            pub delay: u64,
            /// Ticks between runs; 0 runs it once. Background tasks repeat on a background
            /// thread for plugins built against ABI 1.4 or later (before, it is ignored).
            pub period: u64,
            /// The task.
            pub run: TaskFn,
            /// Frees `user` when the task is finished or cancelled.
            pub drop: Option<DropFn>,
            /// Passed to `run` and `drop`.
            pub user: *mut c_void,
            /// `ENTITY` tasks: runs once instead of `run` when the task is due and its entity
            /// is gone (removed, dead or unloaded; Folia's "retired" callback), on the world
            /// it was in, then `drop`. Since ABI 1.6.
            pub retired: Option<TaskFn>,
        }
        /// One node of a command tree.
        pub struct CommandNode {
            /// Index of the parent in the node array, or [`limits::ROOT`]. Parents come first.
            pub parent: u32,
            /// One of [`node`].
            pub kind: u32,
            /// The literal, or the argument's name.
            pub name: Str,
            /// One of [`arg`] (arguments only).
            pub arg_type: u32,
            /// Non-zero when `min` applies.
            pub has_min: u32,
            /// Lower bound of numeric arguments.
            pub min: f64,
            /// Non-zero when `max` applies.
            pub has_max: u32,
            /// Upper bound of numeric arguments.
            pub max: f64,
            /// Permission level needed (0 = everyone .. 4 = owners).
            pub level: u32,
            /// Permission node needed besides the level; empty for none.
            pub permission: Str,
            /// The plugin's number of the command that runs when the input ends here; 0 = none.
            pub executes: u32,
            /// The plugin's number of the suggestion provider of this argument; 0 = none.
            pub suggests: u32,
        }
        /// A command tree to add to the server's command tree.
        pub struct CommandSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The nodes (`nodes[i]` at `nodes + i * stride` bytes).
            pub nodes: *const CommandNode,
            /// Number of nodes.
            pub count: usize,
            /// Size of one node record in bytes.
            pub stride: usize,
            /// Runs the commands of this tree.
            pub execute: CommandFn,
            /// Answers the suggestion providers of this tree.
            pub suggest: Option<SuggestFn>,
            /// Passed to `execute` and `suggest`; never freed (commands live as long as the server).
            pub user: *mut c_void,
        }
        /// Who runs a command.
        pub struct Sender {
            /// One of [`sender`].
            pub kind: u32,
            /// The player (`PLAYER`).
            pub player: Uuid,
            /// The sender's world, or [`limits::NO_WORLD`].
            pub world: u32,
            /// The sender's position.
            pub pos: Vec3,
        }
        /// A parsed command argument.
        pub struct CommandArg {
            /// The argument's name.
            pub name: Str,
            /// One of [`arg`].
            pub kind: u32,
            /// Integer and boolean values.
            pub int: i64,
            /// Float values.
            pub float: f64,
            /// String values.
            pub text: Str,
            /// Block positions.
            pub pos: BlockPos,
            /// Players selected by `PLAYER` and `PLAYERS` arguments.
            pub players: *const Uuid,
            /// Number of players.
            pub player_count: usize,
            /// Positions and rotations (`VEC3`, `ROTATION`). Since ABI 1.5.
            pub vec: Vec3,
        }
        /// A command to run.
        pub struct CommandInvocation {
            /// Size of this record in bytes.
            pub size: u32,
            /// The plugin's number of the command ([`CommandNode::executes`]).
            pub command: u32,
            /// Who runs it.
            pub sender: Sender,
            /// The whole command line without `/`.
            pub line: Str,
            /// The arguments (`args[i]` at `args + i * stride` bytes).
            pub args: *const CommandArg,
            /// Number of arguments.
            pub arg_count: usize,
            /// Size of one argument record in bytes.
            pub arg_stride: usize,
        }
        /// A request for suggestions of a custom provider.
        pub struct SuggestRequest {
            /// Size of this record in bytes.
            pub size: u32,
            /// The plugin's number of the provider ([`CommandNode::suggests`]).
            pub provider: u32,
            /// Who asks.
            pub sender: Sender,
            /// The text of the argument typed so far.
            pub remaining: Str,
            /// The arguments parsed before this one.
            pub args: *const CommandArg,
            /// Number of arguments.
            pub arg_count: usize,
            /// Size of one argument record in bytes.
            pub arg_stride: usize,
        }
        /// Where suggestions go.
        pub struct SuggestSink {
            /// Size of this record in bytes.
            pub size: u32,
            /// Passed to `add`.
            pub state: *mut c_void,
            /// Adds one suggestion; the host filters by the typed prefix and the budget.
            pub add: SuggestAddFn,
        }
        /// The world a generator is created for.
        pub struct WorldInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// Dimension key, e.g. `minecraft:overworld`.
            pub dimension: Str,
            /// Lowest block Y.
            pub min_y: i32,
            /// Height in blocks.
            pub height: u32,
            /// World seed.
            pub seed: i64,
            /// The world's name: the folder of an extra world, `level-name` for the default
            /// world's dimensions. Since ABI 1.15.
            pub name: Str,
            /// The id a world passes to a named generator (`plugin:<name>:<id>`, Bukkit's
            /// `Plugin:id`); empty without one and in the `chunk-generator` slot. Since ABI 1.15.
            pub generator_id: Str,
            /// The world's biome keys by numeric biome id (registry order, e.g.
            /// `minecraft:plains`), `biome_count` entries; valid for the call. Since ABI 1.17.
            pub biomes: *const Str,
            /// Number of entries of `biomes`. Since ABI 1.17.
            pub biome_count: usize,
        }
        /// The steps of a generator instance ([`ChunkGeneratorProvider::steps`]): [`gen_step`]
        /// flags. Since ABI 1.17.
        pub struct GenStepMask {
            /// Size of this record in bytes (set by the host).
            pub size: u32,
            /// The built-in parts that run.
            pub built_in: u32,
            /// The plugin's parts `run_step` is called for.
            pub plugin: u32,
        }
        /// One chunk of a generator batch, or with `radius` > 0 the area around it: dense block
        /// and biome arrays, pre-filled with what the chunks hold (air before the terrain).
        /// Generators run on many world generation threads at once; records and arrays are
        /// valid only during the call. Since ABI 1.17 readers check `stride` before they read
        /// the fields after `len`.
        pub struct GenChunk {
            /// Chunk X (the centre with `radius` > 0).
            pub x: i32,
            /// Chunk Z (the centre with `radius` > 0).
            pub z: i32,
            /// Numeric block state ids of the provider's data version, index
            /// `((y - min_y) * w + z) * w + x` with `w = 16 * (2 * radius + 1)` and `x`, `z` in
            /// `0..w` from the area's lowest corner; changed entries are kept, ids that name no
            /// block state are ignored. Null (`len` 0) in the biome step.
            pub blocks: *mut u32,
            /// Number of entries (`w * w * height`).
            pub len: usize,
            /// Numeric biome ids ([`WorldInfo::biomes`]) of the 4×4×4 cells, index
            /// `((qy * q) + qz) * q + qx` with `q = 4 * (2 * radius + 1)`,
            /// `qy = (y - min_y) / 4`. Changes are kept in the biome step, in terrain steps
            /// without a built-in terrain part and in the populate step; unknown ids are
            /// ignored. Null when the call has none. Since ABI 1.17.
            pub biomes: *mut u32,
            /// Number of entries of `biomes` (`q * q * height / 4`). Since ABI 1.17.
            pub biomes_len: usize,
            /// Chunks around the centre the arrays cover: 1 in the populate step (the 3×3 area,
            /// the host's write radius: nothing outside it is kept), 0 otherwise. Since ABI 1.17.
            pub radius: u32,
            /// Lowest block Y. Since ABI 1.17.
            pub min_y: i32,
            /// Height in blocks. Since ABI 1.17.
            pub height: u32,
        }
        /// A chunk generator provider (the `chunk-generator` slot). Called from many threads
        /// at once: instances must be thread-safe.
        pub struct ChunkGeneratorProvider {
            /// Size of this record in bytes.
            pub size: u32,
            /// Data version of the block state ids the provider writes.
            pub data_version: i32,
            /// Passed to `create`; never freed.
            pub user: *mut c_void,
            /// Creates the generator of a world.
            pub create: GeneratorCreateFn,
            /// Generates the terrain of a batch of chunks.
            pub generate: GeneratorRunFn,
            /// Destroys an instance.
            pub destroy: GeneratorDestroyFn,
            /// The steps of an instance, asked once after `create`: the built-in parts that
            /// run and the plugin's parts `run_step` is called for. Not set: `generate` fills
            /// the terrain alone, as before ABI 1.17. Since ABI 1.17.
            pub steps: Option<GeneratorStepsFn>,
            /// Runs the plugin's part of a step right after its built-in part (in its place
            /// when that does not run), for the steps of [`GenStepMask::plugin`]. Called from
            /// many threads at once. Since ABI 1.17.
            pub run_step: Option<GeneratorStepFn>,
        }
        /// The record of the event kinds added since ABI 1.6. Which fields a kind fills, and
        /// which its handlers may change, is documented at the kind; the others are zero,
        /// empty or [`Uuid::NIL`]. Handlers get a context that owns the event's world only
        /// where its kind says so; elsewhere they change the record or schedule a task.
        pub struct GameEvent {
            /// Header.
            pub header: EventHeader,
            /// The world.
            pub world: u32,
            /// The player or entity the event is about.
            pub entity: Uuid,
            /// Its type, e.g. `minecraft:zombie`.
            pub entity_type: Str,
            /// A second entity: the target, vehicle, owner, parent, killer or item entity.
            pub other: Uuid,
            /// Its type.
            pub other_type: Str,
            /// A third entity: the direct one (projectile), the other parent, the shooter.
            pub source: Uuid,
            /// The player behind it (who broke, bred, ignited).
            pub player: Uuid,
            /// A code of the kind: a reason, cause or action.
            pub cause: u32,
            /// An identifier of the kind: an item, statistic, menu type, recipe or old state.
            pub key: Str,
            /// A block.
            pub pos: BlockPos,
            /// A block state, e.g. `minecraft:wheat[age=7]`.
            pub state: Str,
            /// Where from.
            pub from: Location,
            /// Where to; changeable where the kind says so.
            pub to: Location,
            /// An item stack (`{id:"minecraft:stone",count:3}`) or a list of stacks, as SNBT.
            pub item: Str,
            /// A second item stack as SNBT (the cursor, the input, the off hand).
            pub other_item: Str,
            /// Replaces `item` (SNBT; the format argument is ignored).
            pub item_out: *const TextOut,
            /// A text (JSON text component unless the kind says otherwise).
            pub text: Str,
            /// Replaces `text`.
            pub text_out: *const TextOut,
            /// A number: a radius, a damage; changeable where the kind says so.
            pub amount: f64,
            /// An integer: a slot, a count, an experience; changeable where the kind says so.
            pub value: i64,
            /// A second integer: the previous value, a button.
            pub extra: i64,
            /// Flags of the kind.
            pub flags: u32,
        }
        /// A new extra world for `world_create` (Bukkit's `WorldCreator`). Since ABI 1.8.
        pub struct WorldCreate {
            /// Size of this record in bytes.
            pub size: u32,
            /// Its name and folder (letters, digits, `_`, `-`, `.`); the dimension key is
            /// `minecraft:<name in lower case>`.
            pub name: Str,
            /// One of [`environment`] (not `CUSTOM`).
            pub environment: u32,
            /// `normal`, `flat`, `void`, `amplified`, `large_biomes`, the key of a
            /// dimension whose generator it takes, or a named plugin generator
            /// (`plugin:<name>[:<id>]`, `bukkit:<Plugin>[:<id>]`; since ABI 1.15); empty for
            /// `normal`.
            pub generator: Str,
            /// The seed with [`world_create_flag::SEED`].
            pub seed: i64,
            /// Flags from [`world_create_flag`].
            pub flags: u32,
        }
        /// An entity as `entities_in_box` reports it. Since ABI 1.9.
        pub struct EntityInfo {
            /// Its UUID.
            pub uuid: Uuid,
            /// Its position.
            pub pos: Vec3,
            /// Yaw in degrees.
            pub yaw: f32,
            /// Pitch in degrees.
            pub pitch: f32,
            /// The numeric id of its type (`entity_type_name` names it).
            pub kind: u32,
        }
        /// Static facts of a block type, as `block_type_info` reports them. Since ABI 1.10.
        pub struct BlockTypeInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// Its default block state id.
            pub default_state: u32,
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
        /// Static facts of an item type, as `item_type_info` reports them. Since ABI 1.10.
        pub struct ItemTypeInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// The default maximum stack size.
            pub max_stack_size: u32,
            /// The default durability, 0 without one.
            pub max_damage: u32,
            /// The default block state of the block it places, `u32::MAX` for none.
            pub block_state: u32,
            /// Flags from [`item_type_flag`] (of its default components).
            pub flags: u32,
            /// The default rarity: 0 common, 1 uncommon, 2 rare, 3 epic.
            pub rarity: u32,
            /// The `EquipmentSlot` ordinal of the default `equippable` component (mainhand,
            /// offhand, feet, legs, chest, head, body, saddle), `u32::MAX` for none.
            pub equip_slot: u32,
        }
        /// A plugin another plugin hosts (the Paper/Spigot layer's Bukkit plugins), for
        /// `/plugins`, `/version <plugin>` and Query. The host copies every string; names,
        /// versions, groups and websites are at most 256 bytes, descriptions and authors 4 KiB.
        /// Since ABI 1.11.
        pub struct HostedPlugin {
            /// Size of this record in bytes.
            pub size: u32,
            /// 1 when the hosted plugin is enabled.
            pub enabled: u32,
            /// The section `/plugins` lists it under, e.g. `Bukkit` or `Paper`.
            pub group: Str,
            /// Its name.
            pub name: Str,
            /// Its version.
            pub version: Str,
            /// Its description; may be empty.
            pub description: Str,
            /// Its authors, separated by `, `; may be empty.
            pub authors: Str,
            /// Its website; may be empty.
            pub website: Str,
        }
        /// What `world_info` tells about a world. Since ABI 1.8.
        pub struct WorldDetails {
            /// Size of this record in bytes.
            pub size: u32,
            /// One of [`environment`].
            pub environment: u32,
            /// Flags from [`world_flag`].
            pub flags: u32,
            /// Its seed.
            pub seed: i64,
        }
        /// A world border for `border_get` and `border_set`, as `/worldborder` shows it.
        /// Since ABI 1.6.
        pub struct BorderInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// Centre X.
            pub center_x: f64,
            /// Centre Z.
            pub center_z: f64,
            /// The diameter now.
            pub diameter: f64,
            /// The diameter it grows or shrinks to (`set`: equal to `diameter` for none).
            pub target: f64,
            /// Ticks until it reaches `target`.
            pub lerp_ticks: i64,
            /// Damage per block outside the safe zone per second.
            pub damage_per_block: f64,
            /// Blocks outside the border without damage.
            pub safe_zone: f64,
            /// Warning distance in blocks.
            pub warning_blocks: i32,
            /// Warning time in seconds.
            pub warning_time: i32,
        }
        /// What a ray hit (`raytrace`). Since ABI 1.6.
        pub struct RayHit {
            /// Size of this record in bytes.
            pub size: u32,
            /// One of [`ray_hit`].
            pub kind: u32,
            /// The point hit.
            pub pos: Vec3,
            /// The block hit (`BLOCK`).
            pub block: BlockPos,
            /// The face hit (`BLOCK`): 0 down, 1 up, 2 north, 3 south, 4 west, 5 east.
            pub face: u32,
            /// The entity hit (`ENTITY`).
            pub entity: Uuid,
        }
        /// A menu a plugin opens for a player (`menu_open`). Since ABI 1.6.
        pub struct MenuSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The menu type: `minecraft:generic_9x1` to `generic_9x6`, `generic_3x3`,
            /// `crafter_3x3`, `hopper`, `shulker_box`.
            pub menu_type: Str,
            /// The title.
            pub title: Str,
            /// Format of the title, from [`text_format`].
            pub format: u32,
            /// The items as an SNBT list of stacks with `Slot` (`[{Slot:0b,id:"minecraft:stone",
            /// count:1}]`); empty for none.
            pub items: Str,
        }
        /// What a plugin goal sees of its mob. Since ABI 1.6.
        pub struct GoalMob {
            /// Size of this record in bytes.
            pub size: u32,
            /// The mob.
            pub mob: Uuid,
            /// The world.
            pub world: u32,
            /// Its position.
            pub pos: Vec3,
            /// Its yaw.
            pub yaw: f32,
            /// Its pitch.
            pub pitch: f32,
            /// Its health.
            pub health: f32,
            /// Non-zero on the ground.
            pub on_ground: u32,
            /// Non-zero while its navigation follows a path.
            pub navigating: u32,
            /// Its target ([`Uuid::NIL`] for none).
            pub target: Uuid,
            /// The target's position.
            pub target_pos: Vec3,
            /// The world's game time.
            pub game_time: i64,
        }
        /// What a plugin goal's tick makes its mob do. Since ABI 1.6.
        pub struct GoalAction {
            /// Size of this record in bytes.
            pub size: u32,
            /// Bits of [`goal_action`].
            pub actions: u32,
            /// Where to walk (`MOVE`).
            pub move_to: Vec3,
            /// Speed modifier of the walk (1 is the mob's normal speed).
            pub speed: f64,
            /// Where to look (`LOOK`).
            pub look_at: Vec3,
            /// The new target (`TARGET`).
            pub target: Uuid,
        }
        /// A goal a plugin adds to one mob (`mob_goal_add`). Its functions run on the mob's
        /// owner during its AI tick, without a context. Since ABI 1.6.
        pub struct GoalSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// Priority as Vanilla's goals have it: lower runs first and may interrupt higher.
            pub priority: i32,
            /// Bits of [`goal_flag`] the goal controls.
            pub flags: u32,
            /// Non-zero for the target selector, zero for the goal selector.
            pub target: u32,
            /// Whether it should start.
            pub can_use: GoalCheckFn,
            /// Whether it should go on (none: `can_use`).
            pub can_continue: Option<GoalCheckFn>,
            /// Called when it starts.
            pub start: Option<GoalFn>,
            /// Called when it stops.
            pub stop: Option<GoalFn>,
            /// Called every tick while it runs.
            pub tick: GoalTickFn,
            /// Frees `user` when the goal or the mob is gone.
            pub drop: Option<DropFn>,
            /// Passed to the functions.
            pub user: *mut c_void,
        }
        /// A chunk populator (Bukkit's `BlockPopulator`): runs on generated chunks after a
        /// stage of the built-in generation, from many threads at once. Since ABI 1.6.
        pub struct ChunkPopulatorProvider {
            /// Size of this record in bytes.
            pub size: u32,
            /// Data version of the block state ids it reads and writes.
            pub data_version: i32,
            /// One of [`gen_stage`].
            pub stage: u32,
            /// Passed to `populate`; never freed.
            pub user: *mut c_void,
            /// Populates a batch of chunks.
            pub populate: PopulateFn,
        }
        /// A packet listener for `packet_subscribe`. Since ABI 1.7.
        pub struct PacketSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// One of [`packet_direction`].
            pub direction: u32,
            /// One of [`packet_state`].
            pub state: u32,
            /// The packet id in that state and direction (`packet_id` resolves a name), or
            /// [`packet_id::ANY`].
            pub id: i32,
            /// One of [`priority`], or any value between: listeners run from the lowest to the
            /// highest, then the monitors.
            pub priority: i32,
            /// [`packet_listen`] bits.
            pub flags: u32,
            /// The listener. It runs where packets are written and read: on network threads,
            /// for many connections at once (a broadcast listener also on the thread that
            /// encodes the packet), with a context that owns no world. The packets of one
            /// connection arrive in order.
            pub run: PacketFn,
            /// Frees `user` once the listener is removed and no call is running.
            pub drop: Option<DropFn>,
            /// Passed to `run` and `drop`.
            pub user: *mut c_void,
        }
        /// Where a packet listener writes a replacement body. Since ABI 1.7.
        pub struct PacketOut {
            /// Size of this record in bytes.
            pub size: u32,
            /// Passed to `set`.
            pub state: *mut c_void,
            /// Replaces the body (`id` + fields; the id may differ); the last call wins.
            pub set: PacketSetFn,
            /// Sends another play packet body (`id` + fields) right before or after this packet
            /// ([`packet_place`]), to this connection only and past the packet listeners; in
            /// call order, also when the packet is cancelled. Only in the receiver stage of a
            /// clientbound play packet: [`status::WRONG_PHASE`] in a broadcast or serverbound
            /// call. Since ABI 1.28.
            pub insert: PacketInsertFn,
            /// Puts a transaction right before or after this packet ([`packet_place`]) and
            /// writes its id: a `ping` the client answers with a `pong` once it has handled
            /// every packet before it, reported to the plugin's transaction handlers
            /// (`transaction_subscribe`) with the round trip. Before and after a velocity,
            /// teleport or block change this tells when the client applied it. The same rules
            /// as `insert`; [`status::WRONG_PHASE`] without a transaction handler. Since ABI
            /// 1.28.
            pub transaction: PacketTransactionFn,
        }
        /// What a packet listener sees. Since ABI 1.7.
        pub struct PacketEvent {
            /// Size of this record in bytes.
            pub size: u32,
            /// One of [`packet_direction`].
            pub direction: u32,
            /// One of [`packet_state`].
            pub state: u32,
            /// The packet id the body starts with.
            pub id: i32,
            /// Non-zero when cancelled: a clientbound packet is not sent, a serverbound one
            /// not handled. Listeners may set or clear it.
            pub cancelled: u32,
            /// [`packet_event`] bits.
            pub flags: u32,
            /// The protocol version the body is encoded for (the server's own; clients of
            /// other versions are translated behind the listeners).
            pub protocol: i32,
            /// The connection, a number unique in this server run (0 in a broadcast call).
            pub connection: u64,
            /// The player the packet goes to or comes from; nil before its login finished and
            /// in a broadcast call.
            pub player: Uuid,
            /// The packet body: the id as a `VarInt`, then the fields.
            pub body: Bytes,
            /// Replaces the body. Monitors must not use it.
            pub out: *const PacketOut,
            /// The connection's remote address (`ip:port`, an IPv6 address in brackets; of a
            /// virtual connection the one its opener gave; behind a forwarding proxy the
            /// player's forwarded address once the login is done); empty in a broadcast call.
            /// Since ABI 1.16.
            pub address: Str,
        }
        /// An NPC to spawn ([`HostApi::npc_spawn`]): an entity a plugin controls, which is
        /// never saved and never despawns. Since ABI 1.27.
        pub struct NpcSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The entity type: `minecraft:player` for a player NPC (clients see a player with
            /// the profile below; the server keeps a mannequin), else a living entity's type.
            pub entity_type: Str,
            /// Where it spawns.
            pub pos: Vec3,
            /// Yaw (also of its head and body) in degrees.
            pub yaw: f32,
            /// Pitch in degrees.
            pub pitch: f32,
            /// Its UUID; [`Uuid::NIL`] for a random one.
            pub uuid: Uuid,
            /// A player NPC's profile name (1 to 16 characters).
            pub name: Str,
            /// A player NPC's profile properties as a JSON array of `{"name", "value",
            /// "signature"}` (`textures` carries the skin); empty for none.
            pub properties: Str,
            /// Bits of [`npc_flag`].
            pub flags: u32,
        }
        /// A movement to collide (`collide_move`). Since ABI 1.28.
        pub struct MoveQuery {
            /// Size of this record in bytes.
            pub size: u32,
            /// [`move_flag::ON_GROUND`] when the box stands on the ground.
            pub flags: u32,
            /// The moving box, e.g. a player's bounding box ([`PlayerState::bounds`]).
            pub bounds: Aabb,
            /// The movement in blocks, at most [`query_limits::MAX_EXTENT`] along each axis.
            pub movement: Vec3,
            /// How high the box steps up onto blocks (the `step_height` attribute; 0.6 for
            /// players), 0 for no step.
            pub step_height: f32,
        }
        /// What `collide_move` answers. Since ABI 1.28.
        pub struct MoveResult {
            /// Size of this record in bytes.
            pub size: u32,
            /// [`move_flag`] bits.
            pub flags: u32,
            /// The movement that is left after the collisions, including a step up.
            pub movement: Vec3,
        }
        /// A player's movement state as the server holds it (`player_state`). Fields marked
        /// "detailed" are only filled with [`player_flag::DETAILED`]. Since ABI 1.28.
        pub struct PlayerState {
            /// Size of this record in bytes.
            pub size: u32,
            /// [`player_flag`] bits.
            pub flags: u32,
            /// Position of the feet.
            pub pos: Vec3,
            /// The bounding box at `pos` in its current pose.
            pub bounds: Aabb,
            /// Motion in blocks per tick (`getDeltaMovement`).
            pub velocity: Vec3,
            /// Yaw in degrees.
            pub yaw: f32,
            /// Pitch in degrees.
            pub pitch: f32,
            /// Detailed: the distance fallen since it last stood on the ground (`fallDistance`).
            pub fall_distance: f64,
            /// Detailed: the attack strength an attack would have now, 0 to 1
            /// (`getAttackStrengthScale(0.5)`).
            pub attack_strength: f32,
            /// Detailed: [`input_key`] bits of the client's last `player_input`.
            pub input: u32,
            /// Detailed: the id of the teleport the client has not confirmed yet, -1 for none.
            pub teleport_id: i32,
        }
        /// What `client_info` reports about a player's client. Since ABI 1.28.
        pub struct ClientInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// One of [`client_edition`].
            pub edition: u32,
            /// The Java protocol version the client speaks (older ones through the multi-version
            /// layer); for Bedrock clients the server's own, which the frontend speaks for them.
            pub protocol: i32,
            /// [`client_flag`] bits.
            pub flags: u32,
            /// One of [`input_mode`] (Bedrock clients only).
            pub input_mode: u32,
            /// The Bedrock client's `DeviceOS` number, 0 for Java clients.
            pub device_os: i32,
        }
        /// A transaction handler for `transaction_subscribe`. Since ABI 1.28.
        pub struct TransactionSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The handler. It runs on the network thread that reads the answer, before the
            /// client's packets after it are handled, with a context that owns no world.
            pub run: TransactionFn,
            /// Frees `user` once the handler is removed and no call is running.
            pub drop: Option<DropFn>,
            /// Passed to `run` and `drop`.
            pub user: *mut c_void,
        }
        /// A client answered a transaction ([`TransactionFn`]). Since ABI 1.28.
        pub struct TransactionEvent {
            /// Size of this record in bytes.
            pub size: u32,
            /// The transaction's id.
            pub id: i32,
            /// The connection, as [`PacketEvent::connection`].
            pub connection: u64,
            /// The player.
            pub player: Uuid,
            /// Nanoseconds from when the server wrote the transaction to the connection until
            /// the answer arrived.
            pub round_trip: u64,
        }
    }
}
