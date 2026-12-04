//! `soulshale.players`: online players by UUID: identity, messages, titles, the tab list,
//! sounds and particles, kicks and transfers, the client, saved data; on the player's owner its
//! movement state, statistics and advancements. A player is also an entity
//! ([`entities`](super::entities::Entities)) for its position, properties and data.

use super::prelude::*;

decl! {
    types {}
    consts {
        /// Sound categories ([`SoundSpec::source`], `stop_sound`), as `/playsound`'s sources.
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
            /// Every category (`stop_sound` only).
            ANY = u32::MAX,
        }
        /// Bits of [`PlayerState::flags`].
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
            /// while the server handles that player's packets (events fired from a packet such
            /// as `PLAYER_MOVE`); `PLAYERS_MOVED` and tasks always see it.
            DETAILED = 1 << 16,
            /// Detailed: flying (`Abilities.flying`).
            FLYING = 1 << 17,
            /// Detailed: a teleport waits for the client's confirmation
            /// ([`PlayerState::teleport_id`]); its moves are ignored until then.
            AWAITING_TELEPORT = 1 << 18,
            /// Detailed: the client has loaded the world after joining or respawning.
            CLIENT_LOADED = 1 << 19,
        }
        /// Bits of [`PlayerState::input`]: the keys of the client's last `player_input`.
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
        /// The edition of a player's client ([`ClientInfo::edition`]).
        pub mod client_edition: u32 {
            /// Java Edition.
            JAVA = 0,
            /// Bedrock Edition, through the server's Bedrock frontend.
            BEDROCK = 1,
        }
        /// Bits of [`ClientInfo::flags`].
        pub mod client_flag: u32 {
            /// The multi-version layer translates for the client: it speaks an older protocol
            /// than the server.
            TRANSLATED = 1,
            /// The connection is in-process (a test bot, the Bedrock frontend).
            VIRTUAL = 2,
        }
        /// The input mode of a Bedrock client ([`ClientInfo::input_mode`]).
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
    }
    structs {
        /// A title for `send_title`.
        pub struct TitleSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The title; empty for none.
            pub title: Text,
            /// The subtitle; empty for none.
            pub subtitle: Text,
            /// Ticks to fade in.
            pub fade_in_ticks: i32,
            /// Ticks to stay.
            pub stay_ticks: i32,
            /// Ticks to fade out.
            pub fade_out_ticks: i32,
        }
        /// A sound for `play_sound`.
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
        /// Particles for `spawn_particle`.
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
            pub force: Bool,
        }
        /// What the server knows about an online player (`info`).
        pub struct PlayerInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// Its world.
            pub world: WorldHandle,
            /// Its game mode, one of [`game_mode`].
            pub game_mode: u32,
            /// Its operator level, 0 for none.
            pub op_level: u32,
            /// Its latency in milliseconds, as the player list shows it.
            pub ping: i32,
        }
        /// What the server knows about an online player's client (`client`).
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
            /// Its game version's name, e.g. `1.20.4` or a Bedrock version such as `1.26.60`.
            pub version: Str,
            /// The brand it sent (`minecraft:brand`, e.g. `vanilla`); empty when it sent none.
            pub brand: Str,
            /// Its address (`ip:port`, an IPv6 address in brackets; behind a forwarding proxy
            /// the forwarded one).
            pub address: Str,
        }
        /// A player's movement state as the server holds it (`state`). Fields marked
        /// "detailed" are only filled with [`player_flag::DETAILED`].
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
            /// Detailed: the distance fallen since it last stood on the ground.
            pub fall_distance: f64,
            /// Detailed: the attack strength an attack would have now, 0 to 1
            /// (`getAttackStrengthScale(0.5)`).
            pub attack_strength: f32,
            /// Detailed: [`input_key`] bits of the client's last `player_input`.
            pub input: u32,
            /// Detailed: the id of the teleport the client has not confirmed yet, -1 for none.
            pub teleport_id: i32,
        }
    }
}

output_by_pointer!(PlayerInfo, PlayerState);

interface! {
    /// Online players.
    pub interface Players = "soulshale.players" (2, 3), export soulshale_players {
        /// The online players.
        fn online(plugin: PluginId) -> Each<Uuid> [global];
        /// The UUID of an online player by name (case-insensitive); [`status::NOT_FOUND`] for
        /// none.
        fn find(plugin: PluginId, name: Str) -> Uuid [global];
        /// A player's name.
        fn name(plugin: PluginId, player: Uuid) -> Str [global];
        /// What the server knows about an online player.
        fn info(plugin: PluginId, player: Uuid) -> PlayerInfo [global];
        /// What the server knows about an online player's client (one element).
        fn client(plugin: PluginId, player: Uuid) -> Each<ClientInfo> [global];
        /// Sends a system message.
        fn send_message(plugin: PluginId, player: Uuid, message: Text) [global];
        /// Shows a text above the player's hotbar.
        fn send_action_bar(plugin: PluginId, player: Uuid, text: Text) [global];
        /// Shows a title and subtitle.
        fn send_title(plugin: PluginId, player: Uuid, title: In<TitleSpec>) [global];
        /// Sets the header and footer of the player's player list; empty texts remove them.
        fn set_tab_list(plugin: PluginId, player: Uuid, header: Text, footer: Text) [global];
        /// Plays a sound to the player.
        fn play_sound(plugin: PluginId, player: Uuid, sound: In<SoundSpec>) [global];
        /// Stops a sound (empty: all) of a category ([`sound_source`], `ANY` for all).
        fn stop_sound(plugin: PluginId, player: Uuid, sound: Str, source: u32) [global];
        /// Shows particles to the player.
        fn spawn_particle(plugin: PluginId, player: Uuid, particles: In<ParticleSpec>) [global];
        /// Disconnects the player with a reason.
        fn kick(plugin: PluginId, player: Uuid, reason: Text) [global];
        /// Sends the player to another server (host and port); the server must accept
        /// transfers.
        fn transfer(plugin: PluginId, player: Uuid, host: Str, port: u32) [global];
        /// Moves the player to a place in any loaded world, from any thread (between the ticks
        /// of its world; to another world like `/tp`, with the teleport event).
        fn move_to(plugin: PluginId, player: Uuid, to: In<Location>) [global];
        /// The saved data of a player (`players/data/<uuid>.dat`, or `.dat_old` when that is
        /// missing or damaged), upgraded to this version's format, after the server's queued
        /// writes of it: uncompressed NBT with a named root compound. For an online player it
        /// is the last save, not the live state. [`status::NOT_FOUND`] when the player has
        /// none. Reads the file on the calling thread.
        fn saved_data(plugin: PluginId, player: Uuid) -> Bytes [global];
        /// Changes the saved data of an offline player: the top-level keys of `nbt`
        /// (uncompressed, a named root compound in this version's format) replace those of the
        /// file. [`status::WRONG_PHASE`] while the player is online or joining.
        fn save_data(plugin: PluginId, player: Uuid, nbt: Bytes) [global];
        /// The player's movement state.
        fn state(ctx: Ctx, player: Uuid) -> PlayerState [read(player)];
        /// A statistic by its scoreboard criteria name (e.g.
        /// `minecraft.custom:minecraft.play_time`); 0 for one it never counted,
        /// [`status::NOT_FOUND`] for an unknown statistic.
        fn statistic(ctx: Ctx, player: Uuid, name: Str) -> i32 [read(player)];
        /// Sets a statistic (0 or more), as Vanilla's `setValue`.
        fn set_statistic(ctx: Ctx, player: Uuid, name: Str, value: i32) [write(player)];
        /// Whether the player has completed an advancement (0 or 1).
        fn advancement_done(ctx: Ctx, player: Uuid, advancement: Str) -> Bool [read(player)];
        /// Grants (non-zero) or revokes an advancement's criterion (empty: all of it), as
        /// `/advancement only`.
        fn set_advancement(ctx: Ctx, player: Uuid, advancement: Str, criterion: Str, granted: Bool) [write(player)];
        /// Since 2.1. Hides an entity from the player (non-zero) or shows it again
        /// (`Player.hideEntity` / `showEntity`), in any world, also one whose
        /// [`super::entities::prop::VISIBLE_BY_DEFAULT`] is off. Kept with the player while it
        /// is online; the entity leaves or enters the player's view with the next tick.
        fn set_entity_hidden(ctx: Ctx, player: Uuid, entity: Uuid, hidden: Bool) [write(player)];
        /// Since 2.2. Shows the player a dialog, as `/dialog show`: a registered dialog's id
        /// (e.g. `minecraft:server_links`) or an inline dialog definition as SNBT (a compound,
        /// as `/dialog show` takes it); [`status::NOT_FOUND`] for an unknown id,
        /// [`status::INVALID`] for SNBT that does not parse.
        fn show_dialog(ctx: Ctx, player: Uuid, dialog: Str) [write(player)];
        /// Since 2.2. Closes the player's dialog, as `/dialog clear`.
        fn clear_dialog(ctx: Ctx, player: Uuid) [write(player)];
        /// Since 2.3. The player says `text` in chat (Bukkit's `Player.chat`) as an unsigned
        /// message: the chat event, then everyone sees it like the player's own. Not for
        /// commands; at most 256 characters, without illegal characters.
        fn chat(ctx: Ctx, player: Uuid, text: Str) [write(player)];
    }
}

unit!(Players);
