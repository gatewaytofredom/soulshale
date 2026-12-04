//! Builds the 1.x anti-cheat test plugin (`crates/soulshale-plugin-host/tests/v1/anticheat`) as a real `cdylib` and
//! drives the anti-cheat interface of ABI 1.28 through the C ABI: transactions put around a
//! knockback for the pushed player only and answered through the packet tap (and never seen
//! by anyone else), the timer check on movement packets as they arrive, a ground claim in the
//! air caught with `collide_move`, and a hit beyond the reach caught with `player_state`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use soulshale_abi::{self as abi, entity_prop, move_flag};
use soulshale_plugin_host::{
    BlockBox, ClientFacts, GameEvent, Location, PlayerInfo, PluginHost, Sender, ServerAccess,
    SetMode, Settings, Text, WorldAccess, loader,
};
use soulshale_protocol::frame::encode_body;
use soulshale_protocol::packets::play::clientbound::{Ping, SetEntityMotion};
use soulshale_protocol::packets::play::serverbound::{MoveFlags, MovePlayerPos, Pong};
use soulshale_protocol::tap::{Around, Peer, Verdict};
use soulshale_protocol::types::LpVec3;
use soulshale_protocol::{Decode, Direction, Packet, Reader, State};

const ALEX: u128 = 0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5;
const STEVE: u128 = 0x8667_ba71_b85a_4004_af54_457a_9734_eed7;
/// Alex's entity id on its client.
const ALEX_ID: i32 = 42;

#[derive(Default)]
struct FakeServer {
    messages: Mutex<Vec<String>>,
    kicks: Mutex<Vec<u128>>,
}

impl ServerAccess for FakeServer {
    fn v2(&self) -> &dyn soulshale_plugin_host::v2::Server {
        self
    }

    fn online_players(&self) -> Vec<u128> {
        vec![ALEX, STEVE]
    }
    fn player_name(&self, player: u128) -> Option<String> {
        (player == ALEX).then(|| "Alex".to_owned())
    }
    fn player_world(&self, _: u128) -> Option<u32> {
        Some(0)
    }
    fn send_message(&self, _: u128, text: Text<'_>) -> bool {
        let (Text::Plain(s) | Text::Json(s)) = text;
        self.messages.lock().unwrap().push(s.to_owned());
        true
    }
    fn kick(&self, player: u128, _: Text<'_>) -> bool {
        self.kicks.lock().unwrap().push(player);
        true
    }
    fn set_tab_list(&self, _: u128, _: Text<'_>, _: Text<'_>) -> bool {
        true
    }
    fn broadcast(&self, _: Text<'_>) {}
    fn is_operator(&self, _: u128) -> bool {
        true
    }
    fn world_name(&self, _: u32) -> Option<String> {
        Some("minecraft:overworld".to_owned())
    }
    fn block_state_id(&self, _: &str) -> Option<u32> {
        None
    }
    fn block_state_name(&self, _: u32) -> Option<String> {
        None
    }
    fn rule(&self, _: &str) -> Option<String> {
        None
    }
    fn run_command(&self, _: &str) {}
    fn spawn_background(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
    fn shutdown(&self, reason: &str) {
        panic!("unexpected shutdown: {reason}");
    }
    fn player_info(&self, _: u128) -> Option<PlayerInfo> {
        Some(PlayerInfo {
            world: 0,
            game_mode: abi::game_mode::SURVIVAL,
            op_level: 4,
            ping: 0,
            address: String::new(),
        })
    }
    fn client_info(&self, _: u128) -> Option<ClientFacts> {
        Some(ClientFacts {
            protocol: soulshale_protocol::PROTOCOL_VERSION,
            version: soulshale_protocol::VERSION_ID.to_owned(),
            brand: "vanilla".to_owned(),
            ..ClientFacts::default()
        })
    }
}

/// A world of air above a floor at y = 64: Alex stands at the origin, Steve 5 blocks away.
struct FakeWorld;

impl WorldAccess for FakeWorld {
    fn v2(&mut self) -> &mut dyn soulshale_plugin_host::v2::World {
        self
    }

    fn id(&self) -> u32 {
        0
    }
    fn block(&self, _: [i32; 3]) -> Option<String> {
        Some("minecraft:air".to_owned())
    }
    fn set_block(&mut self, _: [i32; 3], _: &str) -> Result<(), i32> {
        Ok(())
    }
    fn player_position(&self, _: u128) -> Option<[f64; 3]> {
        None
    }
    fn has_entity(&self, _: u128) -> bool {
        true
    }
    fn block_id(&self, _: [i32; 3]) -> Option<u32> {
        None
    }
    fn set_block_id(&mut self, _: [i32; 3], _: u32, _: SetMode) -> Result<bool, i32> {
        Ok(false)
    }
    fn set_blocks(&mut self, _: BlockBox, _: &[u32], _: SetMode) -> Result<usize, i32> {
        Ok(0)
    }
    fn entity_get(&self, entity: u128, prop: u32) -> Result<f64, i32> {
        match (entity, prop) {
            (ALEX, entity_prop::NETWORK_ID) => Ok(f64::from(ALEX_ID)),
            (_, entity_prop::WIDTH) => Ok(0.6),
            (_, entity_prop::HEIGHT) => Ok(1.8),
            _ => Err(abi::status::NOT_FOUND),
        }
    }
    fn entity_location(&self, entity: u128) -> Result<Location, i32> {
        let x = if entity == STEVE { 5.0 } else { 0.0 };
        Ok(Location {
            world: 0,
            pos: [x, 64.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
        })
    }
    fn box_check(&self, _: [f64; 6], _: bool) -> Result<u32, i32> {
        Ok(0)
    }
    fn collide_move(
        &self,
        bounds: [f64; 6],
        [x, y, z]: [f64; 3],
        _: f32,
        _: bool,
    ) -> Result<([f64; 3], u32), i32> {
        // The floor's top is y = 64.
        if bounds[1] + y < 64.0 {
            return Ok((
                [x, 64.0 - bounds[1], z],
                move_flag::COLLIDED_Y | move_flag::ON_GROUND,
            ));
        }
        Ok(([x, y, z], 0))
    }
    fn player_state(&self, _: u128) -> Result<abi::PlayerState, i32> {
        let v = |x, y, z| abi::Vec3 { x, y, z };
        Ok(abi::PlayerState {
            size: abi::size_of::<abi::PlayerState>(),
            flags: abi::player_flag::ON_GROUND,
            pos: v(0.0, 64.0, 0.0),
            bounds: abi::Aabb {
                min: v(-0.3, 64.0, -0.3),
                max: v(0.3, 65.8, 0.3),
            },
            velocity: v(0.0, 0.0, 0.0),
            // Looking towards +X, at Steve.
            yaw: -90.0,
            pitch: 0.0,
            fall_distance: 0.0,
            attack_strength: 1.0,
            input: 0,
            teleport_id: -1,
        })
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Builds the example in its own target directory (the outer cargo holds the workspace's).
fn build_example() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root().join("target"), PathBuf::from)
        .join("plugin-tests");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(root())
        .args([
            "build",
            "-q",
            "-p",
            "soulshale-v1-anticheat",
            "--target-dir",
        ])
        .arg(&target)
        .status()
        .expect("run cargo");
    assert!(status.success(), "building the example plugin failed");
    target
        .join("debug")
        .join(loader::library_file("soulshale_v1_anticheat"))
}

fn peer(player: u128) -> Peer {
    Peer {
        connection: 7,
        player,
        address: None,
    }
}

fn ping_id(body: &[u8]) -> i32 {
    let mut reader = Reader::new(body);
    assert_eq!(reader.varint().unwrap(), Ping::ID, "a ping");
    Ping::decode(&mut reader).unwrap().id
}

fn place(x: f64, y: f64) -> Location {
    Location {
        world: 0,
        pos: [x, y, 0.0],
        yaw: -90.0,
        pitch: 0.0,
    }
}

fn event(kind: u32, from: Location, to: Location, flags: u32) -> GameEvent<'static> {
    GameEvent {
        kind,
        cancelled: false,
        world: 0,
        entity: ALEX,
        entity_type: "minecraft:player",
        other: 0,
        other_type: "",
        source: 0,
        player: ALEX,
        cause: 0,
        key: "",
        pos: [0; 3],
        state: "",
        from,
        to,
        item: "",
        other_item: "",
        text: "",
        amount: 0.0,
        value: 0,
        extra: 0,
        flags,
        item_out: None,
        text_out: None,
    }
}

#[test]
fn anticheat_plugin_uses_transactions_and_the_servers_physics() {
    let library = build_example();
    let dir = std::env::temp_dir().join(format!("soulshale-anticheat-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let package = dir.join("plugins/anticheat");
    std::fs::create_dir_all(&package).unwrap();
    for file in ["plugin.toml", "config.toml"] {
        std::fs::copy(
            root()
                .join("crates/soulshale-plugin-host/tests/v1/anticheat")
                .join(file),
            package.join(file),
        )
        .unwrap();
    }
    std::fs::copy(&library, package.join(library.file_name().unwrap())).unwrap();
    let host = PluginHost::load(
        &dir.join("plugins"),
        Settings {
            enabled: true,
            skip_crashed: true,
            development: true,
            pins: String::new(),
            data_version: 1,
            server_jar: None,
        },
    )
    .expect("plugins load");
    assert_eq!(host.plugins(), ["anticheat"]);
    let server = Arc::new(FakeServer::default());
    host.set_server(Arc::clone(&server) as Arc<dyn ServerAccess>);
    let mut dispatcher = soulshale_command::Dispatcher::<u32>::new();
    host.register_commands(&mut dispatcher, |n| n);
    let status = dispatcher
        .find(&["anticheat"])
        .and_then(|node| dispatcher.node(node).unwrap().command)
        .expect("/anticheat exists");
    host.enable_all(&mut soulshale_plugin_host::NoWorlds);
    let tap = Arc::clone(host.packet_tap());
    host.player_join(&mut FakeWorld, ALEX, "Alex", "\"Alex joined the game\"");

    // With a transaction handler the tap looks at pings and pongs; at nothing else new.
    assert!(tap.wants(Direction::Clientbound, State::Play, Ping::ID));
    assert!(tap.wants(Direction::Serverbound, State::Play, Pong::ID));
    assert!(tap.wants(Direction::Clientbound, State::Play, SetEntityMotion::ID));

    // A knockback for Alex is put between two transactions, for Alex only.
    let push = encode_body(&SetEntityMotion {
        entity_id: ALEX_ID,
        movement: LpVec3::default(),
    });
    let mut around = Around::default();
    assert_eq!(
        tap.clientbound_around(peer(ALEX), State::Play, &push, true, &mut around),
        Verdict::Pass
    );
    let ([before], [after]) = (around.before.as_slice(), around.after.as_slice()) else {
        panic!("one transaction on each side, got {around:?}");
    };
    let (before, after) = (ping_id(before), ping_id(after));
    assert!(before >= abi::transaction_id::FIRST && after > before);
    let mut around = Around::default();
    let push_other = encode_body(&SetEntityMotion {
        entity_id: ALEX_ID + 1,
        movement: LpVec3::default(),
    });
    tap.clientbound_around(peer(ALEX), State::Play, &push_other, true, &mut around);
    assert!(around.is_empty(), "another entity's velocity stays alone");
    // A transaction passes the tap on its way out: the connection times it there.
    let ping = encode_body(&Ping { id: after });
    assert_eq!(
        tap.clientbound(peer(ALEX), State::Play, &ping, true),
        Verdict::Pass
    );

    // The answers go to the plugin and nowhere else; a pong of another id passes.
    for id in [before, after] {
        let pong = encode_body(&Pong { id });
        assert_eq!(
            tap.serverbound(peer(ALEX), State::Play, &pong),
            Verdict::Drop
        );
    }
    let foreign = encode_body(&Pong { id: 5 });
    assert_eq!(
        tap.serverbound(peer(ALEX), State::Play, &foreign),
        Verdict::Pass
    );
    let alex = Sender {
        kind: abi::sender::PLAYER,
        player: Some(ALEX),
        world: Some(0),
        pos: [0.0; 3],
    };
    assert_eq!(
        host.execute_command(status, &alex, "anticheat", &[], None),
        Some(1)
    );
    {
        let messages = server.messages.lock().unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Alex: Java") && m.contains(" ms,") && m.contains("timer 0")),
            "the round trip arrived: {messages:?}"
        );
    }

    // Timer: 30 movement packets at once, far faster than one per 50 ms.
    let step = encode_body(&MovePlayerPos {
        x: 0.0,
        y: 64.0,
        z: 0.0,
        flags: MoveFlags {
            on_ground: true,
            horizontal_collision: false,
        },
    });
    let cancelled = (0..30)
        .filter(|_| tap.serverbound(peer(ALEX), State::Play, &step) == Verdict::Drop)
        .count();
    assert!(
        cancelled >= 20,
        "the timer check cancels the burst: {cancelled}"
    );

    // The knockback's moves are over: a ground claim two blocks above the floor is set back.
    for _ in 0..40 {
        let mut walk = event(
            abi::event::PLAYER_MOVE,
            place(0.0, 64.0),
            place(0.1, 64.0),
            move_flag::ON_GROUND,
        );
        host.game_event(Some(&mut FakeWorld), &mut walk);
        assert!(!walk.cancelled, "walking on the floor passes");
    }
    let mut spoof = event(
        abi::event::PLAYER_MOVE,
        place(0.0, 66.5),
        place(0.0, 66.0),
        move_flag::ON_GROUND,
    );
    host.game_event(Some(&mut FakeWorld), &mut spoof);
    assert!(spoof.cancelled, "the ground claim in the air is set back");

    // Steve's box is 4.7 blocks from Alex's eyes: beyond the reach.
    let mut hit = event(
        abi::event::PLAYER_ATTACK_ENTITY,
        place(0.0, 64.0),
        place(0.0, 64.0),
        0,
    );
    hit.other = STEVE;
    host.game_event(Some(&mut FakeWorld), &mut hit);
    assert!(hit.cancelled, "the hit beyond the reach is cancelled");
    assert!(
        server.kicks.lock().unwrap().is_empty(),
        "kick-at 0 never kicks"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

mod v2_fakes {
    //! The ABI 2 side of the fakes.

    use soulshale_abi::v2::entities::prop;
    use soulshale_abi::v2::players::{ClientInfo, PlayerInfo, PlayerState};
    use soulshale_abi::v2::{Location, Str, Uuid, Value, Vec3, WorldHandle, key, value_tag};
    use soulshale_abi::{self as abi};
    use soulshale_plugin_host::Text;
    use soulshale_plugin_host::v2::{self, Owned, Subject};

    use super::{ALEX, ALEX_ID, FakeServer, FakeWorld, STEVE};

    impl v2::BedrockGlobal for FakeServer {}
    impl v2::WorldHandles for FakeServer {
        fn current_handle(&self, index: u32) -> Option<soulshale_abi::v2::WorldHandle> {
            Some(soulshale_abi::v2::WorldHandle {
                index,
                generation: 0,
            })
        }
    }
    impl v2::BlocksGlobal for FakeServer {}
    impl v2::BossBarsGlobal for FakeServer {}
    impl v2::ChunksGlobal for FakeServer {}
    impl v2::CommandsGlobal for FakeServer {}
    impl v2::DataGlobal for FakeServer {}
    impl v2::HostingGlobal for FakeServer {}
    impl v2::ItemsGlobal for FakeServer {}
    impl v2::NetworkGlobal for FakeServer {}
    impl v2::PlayersGlobal for FakeServer {
        fn online(&self, _: &v2::Caller<'_>, out: &mut dyn FnMut(&Uuid)) -> v2::Result<()> {
            for p in [super::ALEX, super::STEVE] {
                out(&Uuid::from_u128(p));
            }
            Ok(())
        }
        fn name(&self, _: &v2::Caller<'_>, player: Uuid) -> v2::Result<String> {
            (player.to_u128() == super::ALEX)
                .then(|| "Alex".to_owned())
                .ok_or_else(|| v2::Error::not_found("offline"))
        }
        fn info(&self, _: &v2::Caller<'_>, _: Uuid) -> v2::Result<PlayerInfo> {
            Ok(PlayerInfo {
                size: abi::size_of::<PlayerInfo>(),
                world: WorldHandle {
                    index: 0,
                    generation: 0,
                },
                game_mode: abi::game_mode::SURVIVAL,
                op_level: 4,
                ping: 0,
            })
        }
        fn client(
            &self,
            _: &v2::Caller<'_>,
            _: Uuid,
            out: &mut dyn FnMut(&ClientInfo),
        ) -> v2::Result<()> {
            out(&ClientInfo {
                size: abi::size_of::<ClientInfo>(),
                edition: 0,
                protocol: soulshale_protocol::PROTOCOL_VERSION,
                flags: 0,
                input_mode: 0,
                device_os: 0,
                version: abi::Str::new(soulshale_protocol::VERSION_ID),
                brand: abi::Str::new("vanilla"),
                address: abi::Str::new(""),
            });
            Ok(())
        }
        fn send_message(&self, _: &v2::Caller<'_>, _: Uuid, text: Text<'_>) -> v2::Result<()> {
            let (Text::Plain(s) | Text::Json(s)) = text;
            self.messages
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(s.to_owned());
            Ok(())
        }
        fn kick(&self, _: &v2::Caller<'_>, player: Uuid, _: Text<'_>) -> v2::Result<()> {
            self.kicks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(player.to_u128());
            Ok(())
        }
        fn set_tab_list(
            &self,
            _: &v2::Caller<'_>,
            _: Uuid,
            _: Text<'_>,
            _: Text<'_>,
        ) -> v2::Result<()> {
            Ok(())
        }
    }
    impl v2::SchedulerGlobal for FakeServer {}
    impl v2::ScoreboardGlobal for FakeServer {}
    impl v2::ServerGlobal for FakeServer {
        fn broadcast(&self, _: &v2::Caller<'_>, _: Text<'_>) -> v2::Result<()> {
            Ok(())
        }
    }
    impl v2::WorldsGlobal for FakeServer {}
    impl v2::AiRead for FakeWorld {}
    impl v2::AiWrite for FakeWorld {}
    impl v2::BlocksRead for FakeWorld {}
    impl v2::BlocksWrite for FakeWorld {}
    impl v2::ChunksRead for FakeWorld {}
    impl v2::ChunksWrite for FakeWorld {}
    impl v2::EntitiesRead for FakeWorld {
        fn get(&self, entity: Uuid, p: u32) -> v2::Result<Value> {
            let f = match (entity.to_u128(), p) {
                (ALEX, prop::NETWORK_ID) => f64::from(ALEX_ID),
                (_, prop::WIDTH) => 0.6,
                (_, prop::HEIGHT) => 1.8,
                _ => return Err(v2::Error::not_found("no such property")),
            };
            Ok(Value {
                tag: value_tag::FLOAT,
                i: 0,
                f,
                v: Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                uuid: Uuid::NIL,
                key: key::NONE,
                text: Str::new(""),
            })
        }

        fn location(&self, entity: Uuid) -> v2::Result<Location> {
            let x = if entity.to_u128() == STEVE { 5.0 } else { 0.0 };
            Ok(Location {
                world: self.handle(),
                pos: Vec3 { x, y: 64.0, z: 0.0 },
                yaw: 0.0,
                pitch: 0.0,
            })
        }
    }
    impl v2::EntitiesWrite for FakeWorld {}
    impl v2::InventoriesRead for FakeWorld {}
    impl v2::InventoriesWrite for FakeWorld {}
    impl v2::PlayersRead for FakeWorld {
        fn state(&self, _: Uuid) -> v2::Result<PlayerState> {
            let v = |x, y, z| abi::Vec3 { x, y, z };
            Ok(PlayerState {
                size: abi::size_of::<PlayerState>(),
                flags: abi::player_flag::ON_GROUND,
                pos: v(0.0, 64.0, 0.0),
                bounds: abi::Aabb {
                    min: v(-0.3, 64.0, -0.3),
                    max: v(0.3, 65.8, 0.3),
                },
                velocity: v(0.0, 0.0, 0.0),
                // Looking towards +X, at Steve.
                yaw: -90.0,
                pitch: 0.0,
                fall_distance: 0.0,
                attack_strength: 1.0,
                input: 0,
                teleport_id: -1,
            })
        }
    }
    impl v2::PlayersWrite for FakeWorld {}
    impl v2::WorldsWrite for FakeWorld {}

    impl Owned for FakeWorld {
        fn handle(&self) -> WorldHandle {
            WorldHandle {
                index: 0,
                generation: 0,
            }
        }

        fn owns(&self, _subject: &Subject) -> bool {
            true
        }
    }
}

mod v2_world_fakes {
    //! The movement queries of the fake world in ABI 2: air above a floor at y = 64.

    use soulshale_abi::v2::worlds::{MoveQuery, MoveResult, move_flag};
    use soulshale_abi::v2::{Aabb, Vec3, WorldHandle};
    use soulshale_plugin_host::v2::{self, Result};

    use super::FakeWorld;

    impl v2::WorldsRead for FakeWorld {
        fn box_check(&self, _: WorldHandle, _: Aabb, _: u32) -> Result<u32> {
            Ok(0)
        }

        fn collide_move(&self, _: WorldHandle, q: &MoveQuery) -> Result<MoveResult> {
            let Vec3 { x, y, z } = q.movement;
            // The floor's top is y = 64.
            let (movement, flags) = if q.bounds.min.y + y < 64.0 {
                (
                    Vec3 {
                        x,
                        y: 64.0 - q.bounds.min.y,
                        z,
                    },
                    move_flag::COLLIDED_Y | move_flag::ON_GROUND,
                )
            } else {
                (q.movement, 0)
            };
            Ok(MoveResult {
                size: 0,
                flags,
                movement,
            })
        }
    }
}
