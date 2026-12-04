//! ABI 1.x (frozen): the later constant groups and the basic records.

#![allow(
    clippy::wildcard_imports,
    reason = "the parts of the frozen ABI 1 name each other's declarations, as the one file they were"
)]

use super::*;

decl! {
    types {

    }
    consts {
        /// How [`entity_prop::ITEM_USE_END`] ends an item use. Since ABI 1.30.
        pub mod item_use_end: u32 {
            /// `stopUsingItem`: the use stops without its effect (Bukkit's `clearActiveItem`).
            STOP = 0,
            /// `releaseUsingItem`, as when the client lets go: a drawn bow shoots, a trident
            /// is thrown, a crossbow loaded just in time stays loaded.
            RELEASE = 1,
            /// `completeUsingItem`: the use finishes now, a consumable is consumed (Bukkit's
            /// `completeUsingActiveItem`); with another item in the hand it is released.
            COMPLETE = 2,
        }
        /// Attribute modifier operations (`entity_attribute_modifier`), as `/attribute`.
        /// Since ABI 1.6.
        pub mod attribute_op: u32 {
            /// `add_value`.
            ADD_VALUE = 0,
            /// `add_multiplied_base`.
            ADD_MULTIPLIED_BASE = 1,
            /// `add_multiplied_total`.
            ADD_MULTIPLIED_TOTAL = 2,
        }
        /// What [`event::ENTITY_ATTRIBUTE_CHANGE`] changes ([`GameEvent::cause`]). Since
        /// ABI 1.13.
        pub mod attribute_change: u32 {
            /// The base value is set (`base set`, `base reset`).
            BASE = 0,
            /// A modifier is added.
            MODIFIER_ADD = 1,
            /// A modifier is removed.
            MODIFIER_REMOVE = 2,
        }
        /// What a plugin goal controls ([`GoalSpec::flags`]), Vanilla's `Goal.Flag`. Since
        /// ABI 1.6.
        pub mod goal_flag: u32 {
            /// Movement.
            MOVE = 1,
            /// Looking.
            LOOK = 2,
            /// Jumping.
            JUMP = 4,
            /// The target (target selector goals).
            TARGET = 8,
        }
        /// What a plugin goal's tick does ([`GoalAction::actions`]). Since ABI 1.6.
        pub mod goal_action: u32 {
            /// Walk to `move_to` at `speed` (the navigation's path finding).
            MOVE = 1,
            /// Look at `look_at`.
            LOOK = 2,
            /// Jump.
            JUMP = 4,
            /// Target `target` ([`Uuid::NIL`] forgets the target).
            TARGET = 8,
            /// Stop moving.
            STOP = 16,
        }
        /// Which Vanilla goals `mob_goals_clear` removes. Since ABI 1.6.
        pub mod goal_clear: u32 {
            /// The goal selector's goals.
            GOALS = 1,
            /// The target selector's goals.
            TARGETS = 2,
        }
        /// What a ray stops at (`raytrace`). Since ABI 1.6.
        pub mod raytrace_flag: u32 {
            /// Block collision shapes.
            BLOCKS = 1,
            /// Fluids (sources and flowing).
            FLUIDS = 2,
            /// Entities that can be hit (not spectators).
            ENTITIES = 4,
        }
        /// What a ray hit ([`RayHit::kind`]). Since ABI 1.6.
        pub mod ray_hit: u32 {
            /// Nothing.
            MISS = 0,
            /// A block.
            BLOCK = 1,
            /// An entity.
            ENTITY = 2,
        }
        /// How far a chunk is loaded (`chunk_state`), Vanilla's `FullChunkStatus`. Since
        /// ABI 1.6.
        pub mod chunk_state: u32 {
            /// Not loaded.
            UNLOADED = 0,
            /// Loaded at the border: blocks readable, nothing ticks.
            FULL = 1,
            /// Blocks tick.
            BLOCK_TICKING = 2,
            /// Blocks and entities tick.
            ENTITY_TICKING = 3,
        }
        /// When a chunk populator runs ([`ChunkPopulatorProvider::stage`]). Since ABI 1.6.
        pub mod gen_stage: u32 {
            /// After the terrain, surface and carvers, before the features.
            AFTER_SURFACE = 1,
            /// After the features (trees, ores, structures' pieces), as Bukkit's
            /// `BlockPopulator`.
            AFTER_FEATURES = 2,
        }
        /// The generation steps of a plugin generator ([`GenStepMask`]): flags of the masks
        /// and the ids `run_step` gets. In each step the built-in part runs first, then the
        /// plugin's (Bukkit: Vanilla noise, `generateNoise`, Vanilla surface, `generateSurface`,
        /// `generateBedrock`, Vanilla carvers, `generateCaves`). Since ABI 1.17.
        pub mod gen_step: u32 {
            /// The terrain shape (noise, aquifers, ore veins).
            NOISE = 1,
            /// The surface rules.
            SURFACE = 2,
            /// The carvers (caves, canyons).
            CAVES = 4,
            /// The features, before the plugin's `POPULATE` (built-in only).
            DECORATIONS = 8,
            /// The structures: starts, and their pieces with the features (built-in only).
            STRUCTURES = 16,
            /// The first animals of new chunks (built-in only).
            MOBS = 32,
            /// The biomes, before the terrain. Without either part chunks keep the default
            /// biome.
            BIOMES = 64,
            /// The plugin's populators on the 3×3 area of each chunk after the features step
            /// (Bukkit's `BlockPopulator`; plugin only).
            POPULATE = 128,
            /// The plugin's bedrock after its surface (plugin only).
            BEDROCK = 256,
        }
        /// Protocol states of packets. Since ABI 1.7.
        pub mod packet_state: u32 {
            /// The first packet of a connection.
            HANDSHAKE = 0,
            /// The server list ping.
            STATUS = 1,
            /// Login, up to the client's acknowledgement.
            LOGIN = 2,
            /// Configuration (registries, resource packs).
            CONFIGURATION = 3,
            /// In a world.
            PLAY = 4,
        }
        /// Packet directions. Since ABI 1.7.
        pub mod packet_direction: u32 {
            /// From the server to a client.
            CLIENTBOUND = 0,
            /// From a client to the server.
            SERVERBOUND = 1,
        }
        /// Special packet ids. Since ABI 1.7.
        pub mod packet_id: i32 {
            /// [`PacketSpec::id`]: every packet of the state and direction.
            ANY = -1,
        }
        /// Flags of a packet listener ([`PacketSpec::flags`]). Since ABI 1.7.
        pub mod packet_listen: u32 {
            /// Clientbound only: the listener does not depend on the receiver. The host calls
            /// it once per encoded packet where the packet is encoded once for many receivers
            /// (then without a player, [`packet_event::BROADCAST`]); its decision holds for all
            /// of them, and a replacement is still one buffer shared by all. Broadcast
            /// listeners run before the listeners per receiver.
            BROADCAST = 1,
            /// The listener is skipped while the packet is cancelled.
            IGNORE_CANCELLED = 2,
            /// For a `serialized` plugin: the listener runs without the plugin's lock, on the
            /// network threads, at the same time as the plugin's other calls and as itself for
            /// other connections. The packets of one connection and direction still come one at
            /// a time and in order; a connection's clientbound and serverbound packets may come
            /// at the same time on two threads. The listener and what it touches must be
            /// thread-safe; host calls back into the plugin from it take the lock as usual. No
            /// effect for a `concurrent` plugin. Since ABI 1.29 (older hosts refuse the flag
            /// with [`status::UNSUPPORTED`](crate::status::UNSUPPORTED)).
            CONCURRENT = 4,
        }
        /// Flags of a packet event ([`PacketEvent::flags`]). Since ABI 1.7.
        pub mod packet_event: u32 {
            /// The packet is encoded once for many receivers and this call decides for all of
            /// them: [`PacketEvent::player`] is nil and [`PacketEvent::connection`] 0.
            BROADCAST = 1,
            /// An earlier listener replaced the body.
            REPLACED = 2,
        }
        /// Flags of `packet_send` and `packet_receive`. Since ABI 1.7.
        pub mod packet_send: u32 {
            /// The packet passes no packet listener.
            SKIP_LISTENERS = 1,
        }
        /// Limits of the packet interface. Since ABI 1.7.
        pub mod packet_limits: u32 {
            /// The longest packet body in bytes (Vanilla's limit of an uncompressed packet).
            MAX_BODY = 1 << 23,
        }
        /// What an NPC starts with ([`NpcSpec::flags`]). Since ABI 1.27.
        pub mod npc_flag: u32 {
            /// A player NPC is shown in the tab list.
            LISTED = 1,
            /// The NPC's Vanilla AI runs (goals, target selection); without it only its
            /// navigation and movement do.
            AI = 2,
        }
        /// How `block_set_id` and `blocks_set` change blocks. Since ABI 1.2.
        pub mod set_mode: u32 {
            /// Like `block_set`: Vanilla's `setBlock` with neighbour and shape updates.
            UPDATE = 0,
            /// Without neighbour and shape updates (no physics); clients still see the change.
            NO_PHYSICS = 1,
        }
        /// Options of [`HostApi::chunk_read`] and [`HostApi::chunk_write`] ([`ChunkData::flags`]).
        /// Since ABI 1.26.
        pub mod batch_flag: u32 {
            /// Loads the chunk first when it is not loaded (generating it if needed), as
            /// `getChunkAt`; without it a chunk that is not loaded fails with
            /// [`status::NOT_FOUND`].
            LOAD = 1,
            /// Writes with Vanilla's updates for every changed block (`setBlock` with neighbour
            /// and shape updates, `onPlace` and drops), as [`set_mode::UPDATE`]. Without it the
            /// blocks are set as they are, like a world editor's fast mode: no neighbour or shape
            /// updates, no `onPlace`, no drops; block entities, points of interest, heightmaps
            /// and light follow the new blocks either way.
            UPDATE = 2,
        }
        /// What collision queries collide with besides blocks (`collision_boxes`, `box_check`).
        /// Since ABI 1.28.
        pub mod collide_flag: u32 {
            /// The world border, as entities collide with it.
            BORDER = 1,
        }
        /// What `box_check` found in a box. Since ABI 1.28.
        pub mod box_hit: u32 {
            /// A block's collision shape overlaps the box (Vanilla's `noCollision` is false;
            /// touching faces do not count), or the world border with [`collide_flag::BORDER`].
            COLLISION = 1,
            /// A block the box touches holds a fluid (`containsAnyLiquid`).
            LIQUID = 2,
        }
        /// Bits of [`MoveQuery::flags`], [`MoveResult::flags`] and the `flags` of
        /// [`event::PLAYER_MOVE`]. Since ABI 1.28.
        pub mod move_flag: u32 {
            /// Query: the box stands on the ground, so it may step up. Result: the movement
            /// ends on the ground (`verticalCollisionBelow`). Event: the client says so.
            ON_GROUND = 1,
            /// Result: the movement was cut along X.
            COLLIDED_X = 2,
            /// Result: the movement was cut along Y.
            COLLIDED_Y = 4,
            /// Result: the movement was cut along Z.
            COLLIDED_Z = 8,
            /// Result: cut along X or Z (`horizontalCollision`). Event: the client says so.
            HORIZONTAL_COLLISION = 16,
        }
        /// Bits of [`PlayerState::flags`]. Since ABI 1.28.
        pub mod player_flag: u32 {
            /// On the ground as the server holds it (the last accepted move's claim).
            ON_GROUND = 1,
            /// Sprinting.
            SPRINTING = 2,
            /// The sneak key is held (`isShiftKeyDown`).
            SNEAKING = 4,
            /// Swimming.
            SWIMMING = 8,
            /// Gliding with an elytra.
            FALL_FLYING = 16,
            /// A passenger of a vehicle.
            PASSENGER = 32,
            /// The fields marked "detailed" are filled: the player's data was readable. It is not
            /// while the server handles that player's packets (events such as
            /// [`event::PLAYER_MOVE`] fired from a packet); [`event::PLAYERS_MOVED`] and tasks
            /// always see it.
            DETAILED = 1 << 16,
            /// Detailed: flying (`Abilities.flying`).
            FLYING = 1 << 17,
            /// Detailed: a teleport waits for the client's confirmation
            /// ([`PlayerState::teleport_id`]); its moves are ignored until then.
            AWAITING_TELEPORT = 1 << 18,
            /// Detailed: the client has loaded the world after joining or respawning
            /// (`player_loaded`).
            CLIENT_LOADED = 1 << 19,
        }
        /// Bits of [`PlayerState::input`]: the keys of the client's last `player_input`.
        /// Since ABI 1.28.
        pub mod input_key: u32 {
            /// Forward.
            FORWARD = 1,
            /// Backward.
            BACKWARD = 2,
            /// Left.
            LEFT = 4,
            /// Right.
            RIGHT = 8,
            /// Jump.
            JUMP = 16,
            /// Sneak.
            SHIFT = 32,
            /// Sprint.
            SPRINT = 64,
        }
        /// The edition of a player's client ([`ClientInfo::edition`]). Since ABI 1.28.
        pub mod client_edition: u32 {
            /// Java Edition.
            JAVA = 0,
            /// Bedrock Edition, through the server's Bedrock frontend.
            BEDROCK = 1,
        }
        /// Bits of [`ClientInfo::flags`]. Since ABI 1.28.
        pub mod client_flag: u32 {
            /// The multi-version layer translates for the client: it speaks an older protocol
            /// than the server.
            TRANSLATED = 1,
            /// The connection is in-process (a test bot, the Bedrock frontend): Java packets
            /// to it make no network round trip.
            VIRTUAL = 2,
        }
        /// The input mode of a Bedrock client ([`ClientInfo::input_mode`], its
        /// `CurrentInputMode`). Since ABI 1.28.
        pub mod input_mode: u32 {
            /// Not known (Java clients do not tell).
            UNKNOWN = 0,
            /// Mouse and keyboard.
            MOUSE = 1,
            /// Touch screen.
            TOUCH = 2,
            /// Gamepad.
            GAMEPAD = 3,
            /// Motion controller (VR).
            MOTION_CONTROLLER = 4,
        }
        /// Where [`PacketOut::insert`] and [`PacketOut::transaction`] put a packet. Since ABI
        /// 1.28.
        pub mod packet_place: u32 {
            /// Right before the packet the listener sees.
            BEFORE = 0,
            /// Right after it.
            AFTER = 1,
        }
        /// Transaction ids. Since ABI 1.28.
        pub mod transaction_id: i32 {
            /// The host's transactions use ids from here up (a `ping` packet's id); plugins that
            /// send their own `ping` packets keep below it.
            FIRST = 0x4000_0000,
        }
        /// Limits of the anti-cheat queries. Since ABI 1.28.
        pub mod query_limits: u32 {
            /// The longest side of a box `collision_boxes` and `box_check` take, and the
            /// longest movement `collide_move` takes along an axis, in blocks.
            MAX_EXTENT = 64,
            /// Transactions that may wait for their answer at once, over all players; older
            /// ones are forgotten (never answered) to make room.
            MAX_PENDING = 65536,
        }
    }
    structs {
        /// A borrowed UTF-8 string, valid for the call.
        pub struct Str {
            /// First byte (may dangle when `len` is 0).
            pub ptr: *const u8,
            /// Length in bytes.
            pub len: usize,
        }
        /// Borrowed bytes, valid for the call.
        pub struct Bytes {
            /// First byte (may dangle when `len` is 0).
            pub ptr: *const u8,
            /// Length in bytes.
            pub len: usize,
        }
        /// A caller-owned output buffer for a string. The callee writes up to `cap` bytes and
        /// sets `len` to the full length; when `len > cap` the caller retries with more room.
        pub struct StrBuf {
            /// The buffer.
            pub ptr: *mut u8,
            /// Its capacity in bytes.
            pub cap: usize,
            /// Set by the callee: the full length of the string.
            pub len: usize,
        }
        /// A UUID as two big-endian halves (`hi` holds the first 8 bytes). Players and entities
        /// are identified by it; a UUID that is no longer present fails with
        /// [`status::NOT_FOUND`].
        pub struct Uuid {
            /// Most significant bits.
            pub hi: u64,
            /// Least significant bits.
            pub lo: u64,
        }
        /// A block position.
        pub struct BlockPos {
            /// X.
            pub x: i32,
            /// Y.
            pub y: i32,
            /// Z.
            pub z: i32,
        }
        /// A position.
        pub struct Vec3 {
            /// X.
            pub x: f64,
            /// Y.
            pub y: f64,
            /// Z.
            pub z: f64,
        }
        /// A box of block positions, both corners inclusive (`min` ≤ `max` on every axis).
        /// Block arrays over a box are indexed `((y - min.y) * size_z + (z - min.z)) * size_x +
        /// (x - min.x)` (as [`GenChunk`]). Since ABI 1.2.
        pub struct BlockBox {
            /// The lowest corner.
            pub min: BlockPos,
            /// The highest corner.
            pub max: BlockPos,
        }
        /// An axis-aligned box in world coordinates. Since ABI 1.28.
        pub struct Aabb {
            /// The lowest corner.
            pub min: Vec3,
            /// The highest corner.
            pub max: Vec3,
        }
        /// One 16×16×16 section of a [`ChunkData`]: block states as a palette with 4096
        /// indices, and the 64 biomes. Since ABI 1.26.
        pub struct ChunkSection {
            /// Section Y (block Y >> 4), inside the world's height.
            pub y: i32,
            /// Entries of `palette`: written by reads (1 to 4096), given by writes.
            pub palette_len: u32,
            /// Numeric block state ids. Reads need room for 4096 entries. In writes an entry of
            /// [`limits::NO_BLOCK`] keeps the block that is there.
            pub palette: *mut u32,
            /// 4096 indices into `palette`, at `(y * 16 + z) * 16 + x` in section coordinates
            /// (`0..16`). Null in a write that changes only biomes; reads always need it.
            pub indices: *mut u16,
            /// 64 numeric biome ids (the line numbers of `registry_entries` for
            /// `minecraft:worldgen/biome`) at `(y * 4 + z) * 4 + x` in quart coordinates
            /// (`0..4`); null to skip them. In writes an entry of [`limits::NO_BLOCK`] keeps the
            /// biome that is there.
            pub biomes: *mut u32,
        }
        /// A batch of whole sections of one chunk for [`HostApi::chunk_read`] and
        /// [`HostApi::chunk_write`]. Since ABI 1.26.
        pub struct ChunkData {
            /// Size of this record in bytes.
            pub size: u32,
            /// Chunk X.
            pub x: i32,
            /// Chunk Z.
            pub z: i32,
            /// Flags from [`batch_flag`].
            pub flags: u32,
            /// The sections, `section_count` records of `section_stride` bytes each.
            pub sections: *mut ChunkSection,
            /// Number of sections.
            pub section_count: u32,
            /// Size of one section record in bytes.
            pub section_stride: u32,
            /// Reads: receives the chunk's block entities as `/data get block` shows them (with
            /// `x`, `y`, `z` and `id`) as binary NBT: an uncompressed compound with an empty name
            /// holding the list `block_entities` (as a region file's chunk NBT is framed); null to
            /// skip them. Unused by writes.
            pub block_entities_out: *const ByteSink,
            /// Writes: block entity data in the same binary form, compounds with absolute `x`,
            /// `y`, `z`, merged after the blocks are written as `/data merge block` (positions
            /// without a block entity or outside the chunk are skipped); empty for none. Unused
            /// by reads.
            pub block_entities_in: Bytes,
            /// Writes: set to the number of blocks that changed.
            pub changed: u32,
        }
        /// What a plugin library reports about itself before any other of its code runs.
        pub struct PluginInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// [`ABI_MAJOR`] the plugin was built against.
            pub abi_major: u16,
            /// [`ABI_MINOR`] the plugin was built against (the minimum it needs).
            pub abi_minor: u16,
            /// One of [`panic_strategy`]; only `UNWIND` is accepted.
            pub panic_strategy: u32,
            /// Data version of the Minecraft release a provider was built for; 0 when the
            /// plugin provides no system (providers work with numeric block state ids).
            pub data_version: i32,
            /// Version of the SDK that built the plugin.
            pub sdk_version: Str,
            /// Target triple the library was built for, e.g. `x86_64-unknown-linux-gnu`.
            pub target: Str,
            /// Registers commands, events and providers. Registries are writable only here.
            pub load: LoadFn,
            /// Starts the plugin after the worlds exist.
            pub enable: LifecycleFn,
            /// Stops the plugin at shutdown or before a development reload.
            pub disable: LifecycleFn,
            /// Development reload: writes the state the next build takes over.
            pub save_state: Option<SaveStateFn>,
            /// Development reload: takes over the state of the previous build.
            pub restore_state: Option<RestoreStateFn>,
        }
        /// A receiver of bytes.
        pub struct ByteSink {
            /// Size of this record in bytes.
            pub size: u32,
            /// Passed to `write`.
            pub state: *mut c_void,
            /// Receives a chunk of bytes; may be called several times.
            pub write: ByteSinkFn,
        }
        /// The start of every event record.
        pub struct EventHeader {
            /// Size of the whole event record in bytes.
            pub size: u32,
            /// One of [`event`].
            pub kind: u32,
            /// Non-zero when cancelled. Handlers of cancellable events may set or clear it.
            pub cancelled: u32,
        }
        /// [`event::PLAYER_JOIN`] and [`event::PLAYER_LEAVE`].
        pub struct PlayerEvent {
            /// Header.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// Its name.
            pub name: Str,
            /// Its world.
            pub world: u32,
            /// The join or leave message as a JSON text component (empty for none). Since
            /// ABI 1.5.
            pub message: Str,
            /// Replaces the join or leave message; an empty text shows none. Since ABI 1.5.
            pub message_out: *const TextOut,
        }
        /// [`event::PLAYER_CHAT`] and [`event::PLAYER_COMMAND`].
        pub struct PlayerTextEvent {
            /// Header.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// Its name.
            pub name: Str,
            /// The message, or the command line without `/`.
            pub text: Str,
            /// Replaces the text: for chat what the players see (format from
            /// [`text_format`]; the message stays signed, the new text is sent as its unsigned
            /// content as Vanilla's chat decoration does), for commands the command line that
            /// runs (plain). Since ABI 1.6.
            pub text_out: *const TextOut,
        }
        /// One move of [`PlayersMovedEvent`].
        pub struct PlayerMove {
            /// The player.
            pub player: Uuid,
            /// Position at the start of the tick.
            pub from: Vec3,
            /// Position after its movement packets.
            pub to: Vec3,
        }
        /// [`event::PLAYERS_MOVED`]: all moves of one world in one tick.
        pub struct PlayersMovedEvent {
            /// Header.
            pub header: EventHeader,
            /// The world.
            pub world: u32,
            /// The moves (`moves[i]` at `moves + i * stride` bytes).
            pub moves: *const PlayerMove,
            /// Number of moves.
            pub count: usize,
            /// Size of one move record in bytes.
            pub stride: usize,
        }
        /// [`event::ENTITY_DAMAGE`].
        pub struct EntityDamageEvent {
            /// Header.
            pub header: EventHeader,
            /// The world.
            pub world: u32,
            /// The entity.
            pub entity: Uuid,
            /// Its type, e.g. `minecraft:player`.
            pub entity_type: Str,
            /// The damage type, e.g. `minecraft:fall`.
            pub damage_type: Str,
            /// The damage after armour-independent scaling; handlers may change it.
            pub amount: f32,
            /// The entity responsible (the shooter of a projectile; [`Uuid::NIL`] for none).
            /// Since ABI 1.6.
            pub attacker: Uuid,
            /// The entity that hit directly (the projectile; [`Uuid::NIL`] for none). Since
            /// ABI 1.6.
            pub direct: Uuid,
        }
        /// [`event::BLOCK_BREAK`], [`event::BLOCK_PLACE`], [`event::PLAYER_BED_ENTER`],
        /// [`event::PLAYER_BED_LEAVE`] and [`event::PLAYER_SPAWN_CHANGE`].
        pub struct BlockEvent {
            /// Header.
            pub header: EventHeader,
            /// The world.
            pub world: u32,
            /// The player.
            pub player: Uuid,
            /// The block.
            pub pos: BlockPos,
            /// The block state broken, or the one to be placed, e.g. `minecraft:oak_log[axis=y]`.
            pub state: Str,
        }
        /// Where a handler writes a replacement text. Since ABI 1.4.
        pub struct TextOut {
            /// Size of this record in bytes.
            pub size: u32,
            /// Passed to `set`.
            pub state: *mut c_void,
            /// Replaces the text; the last call wins.
            pub set: TextSetFn,
        }
        /// [`event::PLAYER_LOGIN`]. Since ABI 1.4.
        pub struct LoginEvent {
            /// Header; `cancelled` is non-zero while the login is refused.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// Its name.
            pub name: Str,
            /// Its IP address.
            pub address: Str,
            /// Why the server refused it, one of [`login_reason`] (`ALLOWED` when not).
            pub reason: u32,
            /// The refusal message as a JSON text component; empty when not refused.
            pub message: Str,
            /// Replaces the refusal message.
            pub message_out: *const TextOut,
        }
        /// [`event::PLAYER_DEATH`]. Since ABI 1.4.
        pub struct PlayerDeathEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The world.
            pub world: u32,
            /// The player.
            pub player: Uuid,
            /// The damage type that killed it, e.g. `minecraft:fall`.
            pub damage_type: Str,
            /// The entity responsible ([`Uuid::NIL`] for none).
            pub killer: Uuid,
            /// The death message as a JSON text component; empty when none is shown.
            pub message: Str,
            /// Replaces the death message; an empty text shows none.
            pub message_out: *const TextOut,
            /// Non-zero when the player keeps its inventory and experience; handlers may
            /// change it.
            pub keep_inventory: u32,
        }
        /// [`event::ENTITY_DEATH`]. Since ABI 1.4.
        pub struct EntityDeathEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The world.
            pub world: u32,
            /// The entity.
            pub entity: Uuid,
            /// Its type, e.g. `minecraft:zombie`.
            pub entity_type: Str,
            /// The damage type that killed it.
            pub damage_type: Str,
            /// The entity responsible ([`Uuid::NIL`] for none).
            pub killer: Uuid,
        }
        /// [`event::PLAYER_RESPAWN`] and [`event::PLAYER_CHANGE_WORLD`]. Since ABI 1.4.
        pub struct PlayerWorldEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The world it came from.
            pub from: u32,
            /// The world it is in now.
            pub world: u32,
            /// Its position there.
            pub pos: Vec3,
        }
        /// [`event::PLAYER_GAME_MODE_CHANGE`]. Since ABI 1.4.
        pub struct GameModeEvent {
            /// Header.
            pub header: EventHeader,
            /// The player's world.
            pub world: u32,
            /// The player.
            pub player: Uuid,
            /// Its game mode, one of [`game_mode`].
            pub from: u32,
            /// The new game mode.
            pub to: u32,
        }
        /// [`event::PLAYER_INTERACT`]. Since ABI 1.4.
        pub struct InteractEvent {
            /// Header.
            pub header: EventHeader,
            /// The world.
            pub world: u32,
            /// The player.
            pub player: Uuid,
            /// One of [`interact`].
            pub action: u32,
            /// One of [`hand`].
            pub hand: u32,
            /// The item in that hand, e.g. `minecraft:flint_and_steel` (`minecraft:air` for none).
            pub item: Str,
            /// The block used (`USE_ON_BLOCK`).
            pub pos: BlockPos,
            /// The clicked face (`USE_ON_BLOCK`): 0 down, 1 up, 2 north, 3 south, 4 west, 5 east.
            pub face: u32,
            /// The block state used (`USE_ON_BLOCK`; empty otherwise).
            pub state: Str,
        }
    }
}
