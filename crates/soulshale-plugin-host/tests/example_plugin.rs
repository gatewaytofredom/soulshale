//! Builds the example plugin (`examples/hello-plugin`) as a real `cdylib` and runs it through
//! the C ABI: validation and `load`, its command in a Brigadier tree with suggestions, the join
//! event with persistent data and the action bar, login, interaction and death events, a
//! periodic background task, the `chunk-generator` slot and a development reload that keeps its
//! state. ABI 1.5: the join message, scoreboard, boss bar, sound, particles and MOTD, player
//! properties, effects, items and entity spawning from tasks, `Vec3` arguments, plugin
//! messages, advancements, plugin events with `ignore_cancelled`, services, permission
//! defaults and saving the config. ABI 1.6: a plugin menu with a click event and item
//! persistent data, entity names, attribute modifiers, a plugin goal, the retired callback of
//! an entity task, a ray trace and the experience of drops.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use soulshale_base::ChunkPos;
use soulshale_chunk::slots::{
    ChunkGeneratorProvider, ChunkStatus, FlatGeneratorProvider, Neighbours, WorldInfo,
};
use soulshale_command::Dispatcher;
use soulshale_data::block::BlockId;
use soulshale_nbt::{Compound, Tag};
use soulshale_plugin_host::{
    Arg, ArgValue, BlockBox, BossBarOp, GameEvent, InteractTarget, Location, Menu, NewText,
    Particles, PluginGoal, PluginHost, ScoreReply, ScoreboardOp, Sender, ServerAccess, SetMode,
    Settings, Sound, Text, WorldAccess, loader,
};

const PLAYER: u128 = 0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5;

#[derive(Default)]
struct FakeServer {
    messages: Mutex<Vec<(u128, String)>>,
    action_bars: Mutex<Vec<String>>,
    online_calls: AtomicUsize,
    /// Everything else the plugin did, as debug text.
    calls: Mutex<Vec<String>>,
}

impl FakeServer {
    fn record(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }

    fn called(&self, prefix: &str) -> Vec<String> {
        let calls = self.calls.lock().unwrap();
        calls
            .iter()
            .filter(|c| c.starts_with(prefix))
            .cloned()
            .collect()
    }
}

impl ServerAccess for FakeServer {
    fn v2(&self) -> &dyn soulshale_plugin_host::v2::Server {
        self
    }

    fn item_set_component(
        &self,
        item: &Compound,
        component: &str,
        value: Option<&Tag>,
    ) -> Result<Compound, i32> {
        let mut item = item.clone();
        let mut components = match item.remove("components") {
            Some(Tag::Compound(c)) => c,
            _ => Compound::new(),
        };
        match value {
            Some(v) => {
                components.insert(component.to_owned(), v.clone());
            }
            None => {
                components.remove(component);
            }
        }
        item.insert("components".to_owned(), Tag::Compound(components));
        Ok(item)
    }
    fn play_sound(&self, _: u128, sound: &Sound<'_>) -> bool {
        self.record(format!("sound {}", sound.sound));
        true
    }
    fn spawn_particle(&self, _: u128, particles: &Particles<'_>) -> Result<(), i32> {
        self.record(format!(
            "particle {} {}",
            particles.particle, particles.count
        ));
        Ok(())
    }
    fn send_plugin_message(&self, _: u128, channel: &str, data: &[u8]) -> bool {
        self.record(format!(
            "message {channel} {}",
            String::from_utf8_lossy(data)
        ));
        true
    }
    fn scoreboard(&self, op: ScoreboardOp<'_>) -> Result<ScoreReply, i32> {
        self.record(format!("scoreboard {op:?}"));
        match op {
            ScoreboardOp::GetScore { .. } => Err(soulshale_abi::status::NOT_FOUND),
            _ => Ok(ScoreReply::Done),
        }
    }
    fn boss_bar(&self, op: BossBarOp<'_>) -> Result<(), i32> {
        self.record(format!("bossbar {op:?}"));
        Ok(())
    }
    fn set_motd(&self, motd: Text<'_>) -> bool {
        self.record(format!("motd {motd:?}"));
        true
    }
    fn online_players(&self) -> Vec<u128> {
        self.online_calls.fetch_add(1, Ordering::Relaxed);
        vec![PLAYER]
    }
    fn send_action_bar(&self, _: u128, text: Text<'_>) -> bool {
        let (Text::Plain(s) | Text::Json(s)) = text;
        self.action_bars.lock().unwrap().push(s.to_owned());
        true
    }
    fn player_name(&self, player: u128) -> Option<String> {
        (player == PLAYER).then(|| "Alex".to_owned())
    }
    fn player_world(&self, player: u128) -> Option<u32> {
        (player == PLAYER).then_some(0)
    }
    fn send_message(&self, player: u128, text: Text<'_>) -> bool {
        let text = match text {
            Text::Plain(s) | Text::Json(s) => s.to_owned(),
        };
        self.messages.lock().unwrap().push((player, text));
        true
    }
    fn kick(&self, _: u128, _: Text<'_>) -> bool {
        true
    }
    fn set_tab_list(&self, _: u128, _: Text<'_>, _: Text<'_>) -> bool {
        true
    }
    fn broadcast(&self, _: Text<'_>) {}
    fn is_operator(&self, _: u128) -> bool {
        false
    }
    fn world_name(&self, world: u32) -> Option<String> {
        ["minecraft:overworld", "minecraft:the_nether"]
            .get(world as usize)
            .map(|s| (*s).to_owned())
    }
    fn block_state_id(&self, state: &str) -> Option<u32> {
        let name = state.split('[').next()?;
        Some(u32::from(BlockId::by_name(name)?.default_state().0))
    }
    fn block_state_name(&self, state: u32) -> Option<String> {
        let state = soulshale_data::block::BlockState(u16::try_from(state).ok()?);
        state.is_valid().then(|| state.block().name().to_owned())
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
}

/// A world holding the player's persistent data, recording what plugins change.
#[derive(Default)]
struct FakeWorld {
    data: Compound,
    changes: Vec<String>,
    goals: Vec<PluginGoal>,
    menu_items: String,
}

impl WorldAccess for FakeWorld {
    fn v2(&mut self) -> &mut dyn soulshale_plugin_host::v2::World {
        self
    }

    fn set_entity_name(&mut self, entity: u128, name: Option<Text<'_>>) -> Result<(), i32> {
        self.changes.push(format!(
            "name {entity} {:?}",
            name.map(|n| n.as_str().to_owned())
        ));
        Ok(())
    }
    fn attribute_modifier(
        &mut self,
        entity: u128,
        attribute: &str,
        id: &str,
        change: Option<(f64, u32)>,
    ) -> Result<(), i32> {
        self.changes
            .push(format!("modifier {entity} {attribute} {id} {change:?}"));
        Ok(())
    }
    fn add_goal(&mut self, entity: u128, goal: PluginGoal) -> Result<u64, i32> {
        self.changes.push(format!(
            "goal {entity} priority={} flags={}",
            goal.priority(),
            goal.flags()
        ));
        self.goals.push(goal);
        Ok(self.goals.len() as u64)
    }
    fn open_menu(&mut self, player: u128, menu: &Menu<'_>) -> Result<u32, i32> {
        assert_eq!(player, PLAYER);
        self.changes.push(format!("menu {}", menu.menu_type));
        self.menu_items = menu.items.to_owned();
        Ok(3)
    }
    fn close_menu(&mut self, _: u128) -> Result<(), i32> {
        self.changes.push("close menu".to_owned());
        Ok(())
    }
    fn raytrace(
        &self,
        from: [f64; 3],
        to: [f64; 3],
        flags: u32,
        ignore: Option<u128>,
    ) -> Result<soulshale_abi::RayHit, i32> {
        assert_eq!(ignore, Some(PLAYER));
        assert!(flags & soulshale_abi::raytrace_flag::BLOCKS != 0);
        assert!((to[2] - from[2] - 50.0).abs() < 1e-9, "{from:?} {to:?}");
        Ok(soulshale_abi::RayHit {
            size: 0,
            kind: soulshale_abi::ray_hit::BLOCK,
            pos: soulshale_abi::Vec3 {
                x: 1.0,
                y: 65.0,
                z: 9.0,
            },
            block: soulshale_abi::BlockPos { x: 1, y: 65, z: 9 },
            face: 2,
            entity: soulshale_abi::Uuid::NIL,
        })
    }
    fn id(&self) -> u32 {
        0
    }
    fn block(&self, pos: [i32; 3]) -> Option<String> {
        (pos == [1, 65, 9]).then(|| "minecraft:oak_log[axis=y]".to_owned())
    }
    fn set_block(&mut self, _: [i32; 3], _: &str) -> Result<(), i32> {
        Ok(())
    }
    fn player_position(&self, player: u128) -> Option<[f64; 3]> {
        (player == PLAYER).then_some([1.0, 64.0, 2.0])
    }
    fn entity_location(&self, entity: u128) -> Result<Location, i32> {
        if entity != PLAYER {
            return Err(soulshale_abi::status::NOT_FOUND);
        }
        Ok(Location {
            world: 0,
            pos: [1.0, 64.0, 2.0],
            yaw: 0.0,
            pitch: 0.0,
        })
    }
    fn player_set(&mut self, _: u128, prop: u32, value: f64) -> Result<(), i32> {
        self.changes.push(format!("prop {prop} {value}"));
        Ok(())
    }
    fn add_effect(
        &mut self,
        _: u128,
        effect: &str,
        duration: i32,
        _: i32,
        _: u32,
    ) -> Result<(), i32> {
        self.changes.push(format!("effect {effect} {duration}"));
        Ok(())
    }
    fn give_item(&mut self, _: u128, item: &Compound) -> Result<(), i32> {
        self.changes.push(format!(
            "give {}",
            soulshale_nbt::snbt::to_string(&Tag::Compound(item.clone()))
        ));
        Ok(())
    }
    fn spawn_entity(&mut self, kind: &str, pos: [f64; 3], nbt: &Compound) -> Result<u128, i32> {
        let glowing = nbt.get("Glowing").is_some();
        self.changes
            .push(format!("spawn {kind} {pos:?} glowing={glowing}"));
        Ok(42)
    }
    fn has_entity(&self, entity: u128) -> bool {
        entity == PLAYER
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
    fn entity_data(&self, entity: u128) -> Result<Option<&Compound>, i32> {
        if entity != PLAYER {
            return Err(soulshale_abi::status::NOT_FOUND);
        }
        Ok((!self.data.is_empty()).then_some(&self.data))
    }
    fn entity_data_mut(&mut self, entity: u128) -> Result<&mut Compound, i32> {
        if entity != PLAYER {
            return Err(soulshale_abi::status::NOT_FOUND);
        }
        Ok(&mut self.data)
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
            "soulshale-example-hello",
            "--target-dir",
        ])
        .arg(&target)
        .status()
        .expect("run cargo");
    assert!(status.success(), "building the example plugin failed");
    target
        .join("debug")
        .join(loader::library_file("soulshale_example_hello"))
}

fn world(dimension: &str) -> WorldInfo {
    WorldInfo {
        dimension: dimension.to_owned(),
        dir: PathBuf::new(),
        min_y: -64,
        height: 384,
        seed: 0,
        has_sky_light: true,
        biomes: Arc::from(vec!["minecraft:plains".to_owned()]),
        default_biome: 0,
        air: 0,
    }
}

/// Chunk facts: only air matters for writing blocks.
fn install_facts() {
    use soulshale_chunk::facts;
    let flags: Vec<u8> = (0..soulshale_data::block::STATE_COUNT)
        .map(|i| {
            if i == 0 {
                facts::AIR
            } else {
                facts::BLOCKS_MOTION
            }
        })
        .collect();
    facts::install(facts::Tables {
        block_flags: Box::leak(flags.into_boxed_slice()),
        biome_count: 1,
    });
}

#[test]
fn example_plugin_runs_through_the_abi() {
    install_facts();
    let library = build_example();
    let dir = std::env::temp_dir().join(format!("soulshale-plugin-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let package = dir.join("plugins/hello");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::copy(
        root().join("examples/hello-plugin/plugin.toml"),
        package.join("plugin.toml"),
    )
    .unwrap();
    std::fs::copy(&library, package.join(library.file_name().unwrap())).unwrap();
    let config = std::fs::read_to_string(root().join("examples/hello-plugin/config.toml"))
        .unwrap()
        .replace("enabled = false", "enabled = true")
        .replace("refuse = \"\"", "refuse = \"Herobrine\"");
    std::fs::write(package.join("config.toml"), config).unwrap();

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
    assert_eq!(host.plugins(), ["hello"]);
    let server = Arc::new(FakeServer::default());
    host.set_server(Arc::clone(&server) as Arc<dyn ServerAccess>);

    let mut dispatcher = Dispatcher::<u32>::new();
    host.register_commands(&mut dispatcher, |n| n);
    let hello = dispatcher.find(&["hello"]).expect("/hello is in the tree");
    let hello_command = dispatcher.node(hello).unwrap().command.unwrap();
    let name = dispatcher.child(hello, "name").unwrap();
    let name_node = dispatcher.node(name).unwrap();
    let (name_command, provider) = (name_node.command.unwrap(), name_node.suggests.unwrap());

    host.enable_all(&mut soulshale_plugin_host::NoWorlds);
    // Enabling creates the objective (shown in the player list), the boss bar and the MOTD.
    assert_eq!(
        server.called("scoreboard"),
        [
            "scoreboard GetScore { objective: \"hello_joins\", holder: \"#check\" }",
            "scoreboard AddObjective { name: \"hello_joins\", criteria: \"dummy\", display: Json(\"{\\\"text\\\":\\\"Joins\\\",\\\"color\\\":\\\"gold\\\"}\") }",
            "scoreboard Display { slot: 0, objective: Some(\"hello_joins\") }",
        ]
    );
    assert_eq!(
        server.called("bossbar").len(),
        2,
        "{:?}",
        server.called("bossbar")
    );
    assert!(server.called("bossbar")[0].contains("hello:welcome"));
    assert_eq!(
        server.called("motd"),
        ["motd Plain(\"A Soulshale server with Hello\")"]
    );
    let mut overworld = FakeWorld::default();
    let joined = host.player_join(&mut overworld, PLAYER, "Alex", "\"Alex joined the game\"");
    assert!(
        matches!(&joined, Some(NewText::Json(m)) if m.contains("Alex joined the fun")),
        "{joined:?}"
    );
    assert!(
        server
            .called("scoreboard SetScore")
            .first()
            .is_some_and(|c| c.contains("value: 1")),
        "{:?}",
        server.called("scoreboard")
    );
    assert!(server.called("bossbar Player").len() == 1);
    assert_eq!(
        server.called("sound"),
        ["sound minecraft:entity.player.levelup"]
    );
    let sender = Sender {
        kind: soulshale_abi::sender::CONSOLE,
        player: Some(PLAYER),
        world: Some(0),
        pos: [0.0; 3],
    };
    assert_eq!(
        host.execute_command(hello_command, &sender, "hello", &[], None),
        Some(1)
    );
    let steve = [Arg {
        name: "name".into(),
        value: ArgValue::Text("Steve".into()),
    }];
    assert_eq!(
        host.execute_command(name_command, &sender, "hello Steve", &steve, None),
        Some(2)
    );
    assert_eq!(host.suggest(provider, &sender, &[], ""), ["Alex"]);
    let messages: Vec<String> = server
        .messages
        .lock()
        .unwrap()
        .iter()
        .map(|(_, m)| m.clone())
        .collect();
    assert!(
        messages[0].contains("Welcome to Soulshale, Alex!"),
        "{messages:?}"
    );
    assert!(messages[1].contains("Hello, Alex!"), "{messages:?}");
    assert!(messages[2].contains("Hello, Steve!"), "{messages:?}");

    // Persistent data: the join counter under the plugin's namespace, and the action bar.
    host.player_join(&mut overworld, PLAYER, "Alex", "");
    assert_eq!(overworld.data.get("hello:joins"), Some(&Tag::Int(2)));
    assert_eq!(
        *server.action_bars.lock().unwrap(),
        ["Visit #1", "Visit #2"]
    );

    // Login: the configured name is refused with its message, others pass untouched.
    let refused = host
        .player_login(
            7,
            "Herobrine",
            "127.0.0.1",
            soulshale_abi::login_reason::ALLOWED,
            "",
        )
        .expect("the example listens to logins");
    assert!(refused.refused);
    assert!(
        matches!(&refused.message, Some(NewText::Json(m)) if m.contains("This name is reserved.")),
        "{refused:?}"
    );
    let full = host
        .player_login(
            8,
            "Steve",
            "127.0.0.1",
            soulshale_abi::login_reason::FULL,
            "\"full\"",
        )
        .unwrap();
    assert!(full.refused && full.message.is_none());

    // Protection: fire starting is cancelled, other items are not; deaths keep the inventory.
    let block = InteractTarget {
        pos: [0, 64, 0],
        face: 1,
        state: "minecraft:stone",
    };
    assert!(!host.player_interact(
        None,
        0,
        PLAYER,
        soulshale_abi::interact::USE_ON_BLOCK,
        0,
        "minecraft:flint_and_steel",
        Some(block)
    ));
    assert!(host.player_interact(
        None,
        0,
        PLAYER,
        soulshale_abi::interact::USE_ITEM,
        0,
        "minecraft:stick",
        None
    ));
    let death = host
        .player_death(
            None,
            0,
            PLAYER,
            "minecraft:fall",
            None,
            "\"Alex fell\"",
            false,
        )
        .expect("the example listens to deaths");
    assert!(death.keep_inventory);
    assert!(
        matches!(&death.message, Some(NewText::Json(m)) if m.contains("Alex died and kept everything")),
        "{death:?}"
    );

    // `/hello treat` and `/hello pig <pos>` change the world from tasks on its owner.
    let treat = dispatcher.child(hello, "treat").unwrap();
    let treat = dispatcher.node(treat).unwrap().command.unwrap();
    assert_eq!(
        host.execute_command(treat, &sender, "hello treat", &[], None),
        Some(1)
    );
    let pig = dispatcher.child(hello, "pig").unwrap();
    let pos = dispatcher.child(pig, "pos").unwrap();
    let pig = dispatcher.node(pos).unwrap().command.unwrap();
    let at = [Arg {
        name: "pos".into(),
        value: ArgValue::Vec3([3.5, 65.0, 4.5]),
    }];
    assert_eq!(
        host.execute_command(pig, &sender, "hello pig 3.5 65 4.5", &at, None),
        Some(1)
    );
    host.run_world_tasks(&mut overworld, 0);
    let food = soulshale_abi::v2::entities::prop::PLAYER_FOOD;
    let saturation = soulshale_abi::v2::entities::prop::PLAYER_SATURATION;
    assert_eq!(
        overworld.changes,
        [
            format!("prop {food} 20"),
            format!("prop {saturation} 5"),
            "effect minecraft:speed 200".to_owned(),
            "give {id:\"minecraft:cookie\",count:1}".to_owned(),
            "spawn minecraft:pig [3.5, 65.0, 4.5] glowing=true".to_owned(),
            "name 42 Some(\"{\\\"text\\\":\\\"Homebody\\\",\\\"color\\\":\\\"light_purple\\\"}\")"
                .to_owned(),
            "modifier 42 minecraft:movement_speed hello:homebody Some((0.5, 1))".to_owned(),
            format!(
                "goal 42 priority=1 flags={}",
                soulshale_abi::goal_flag::MOVE
            ),
        ]
    );
    // The pig's goal walks it home once it is more than four blocks away.
    let goal = &overworld.goals[0];
    let mut mob = soulshale_abi::v2::ai::GoalMob {
        size: soulshale_abi::size_of::<soulshale_abi::v2::ai::GoalMob>(),
        mob: soulshale_abi::Uuid::from_u128(42),
        world: soulshale_abi::v2::WorldHandle {
            index: 0,
            generation: 0,
        },
        pos: soulshale_abi::Vec3 {
            x: 4.5,
            y: 65.0,
            z: 5.5,
        },
        yaw: 0.0,
        pitch: 0.0,
        health: 10.0,
        on_ground: 1,
        navigating: 0,
        target: soulshale_abi::Uuid::NIL,
        target_pos: soulshale_abi::Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        game_time: 0,
    };
    assert!(!goal.can_use(&mob));
    mob.pos.x = 20.0;
    assert!(goal.can_use(&mob));
    goal.start(&mob);
    let action = goal.tick(&mob);
    assert_eq!(
        action.actions,
        soulshale_abi::goal_action::MOVE | soulshale_abi::goal_action::LOOK
    );
    assert_eq!(
        (action.move_to.x, action.move_to.z, action.speed),
        (3.5, 4.5, 1.0)
    );
    // The pig is not in this fake world: its task's retired callback runs instead.
    host.run_world_tasks(&mut overworld, 1);
    assert!(
        server
            .messages
            .lock()
            .unwrap()
            .iter()
            .any(|(_, m)| m.contains("The homebody pig is gone"))
    );
    overworld.goals.clear();

    // `/hello menu` opens a plugin menu whose button is marked with item persistent data;
    // a click on it is cancelled and gives a cookie.
    let menu = dispatcher.child(hello, "menu").unwrap();
    let menu = dispatcher.node(menu).unwrap().command.unwrap();
    assert_eq!(
        host.execute_command(menu, &sender, "hello menu", &[], None),
        Some(1)
    );
    overworld.changes.clear();
    host.run_world_tasks(&mut overworld, 2);
    assert_eq!(overworld.changes, ["menu minecraft:generic_9x1"]);
    let items = overworld.menu_items.clone();
    assert!(items.starts_with("[{Slot:4b,"), "{items}");
    assert!(
        items.contains("PublicBukkitValues:{\"hello:button\":1b}"),
        "{items}"
    );
    let button = items
        .strip_prefix("[{Slot:4b,")
        .and_then(|i| i.strip_suffix(']'))
        .map(|i| format!("{{{i}"))
        .unwrap();
    let mut click = GameEvent {
        kind: soulshale_abi::event::INVENTORY_CLICK,
        entity: PLAYER,
        key: "minecraft:generic_9x1",
        item: &button,
        value: 4,
        flags: soulshale_abi::menu_flag::PLUGIN,
        ..GameEvent::default()
    };
    assert!(host.game_event(Some(&mut overworld), &mut click));
    assert!(click.cancelled);
    // Clicks in other menus are left alone.
    let mut chest = GameEvent {
        kind: soulshale_abi::event::INVENTORY_CLICK,
        entity: PLAYER,
        item: &button,
        ..GameEvent::default()
    };
    host.game_event(None, &mut chest);
    assert!(!chest.cancelled);
    host.run_world_tasks(&mut overworld, 3);
    assert_eq!(
        overworld.changes,
        [
            "menu minecraft:generic_9x1",
            "close menu",
            "give {id:\"minecraft:cookie\",count:1}"
        ]
    );

    // Mobs drop twice the experience; natural phantoms do not spawn.
    let mut drops = GameEvent {
        kind: soulshale_abi::event::ENTITY_DROPS,
        entity_type: "minecraft:zombie",
        item: "[]",
        value: 5,
        ..GameEvent::default()
    };
    host.game_event(None, &mut drops);
    assert_eq!(drops.value, 10);
    let mut phantom = GameEvent {
        kind: soulshale_abi::event::ENTITY_SPAWN,
        entity_type: "minecraft:phantom",
        cause: soulshale_abi::spawn_reason::NATURAL,
        ..GameEvent::default()
    };
    host.game_event(None, &mut phantom);
    assert!(phantom.cancelled);
    // Nobody listens to fluids: the event is not even built.
    let mut flow = GameEvent {
        kind: soulshale_abi::event::BLOCK_FLUID_FLOW,
        ..GameEvent::default()
    };
    assert!(!host.game_event(None, &mut flow));

    // `/hello look` traces a ray along the player's view.
    let look = dispatcher.child(hello, "look").unwrap();
    let look = dispatcher.node(look).unwrap().command.unwrap();
    assert_eq!(
        host.execute_command(look, &sender, "hello look", &[], None),
        Some(1)
    );
    host.run_world_tasks(&mut overworld, 4);
    assert!(
        server
            .messages
            .lock()
            .unwrap()
            .iter()
            .any(|(_, m)| m.contains("You look at minecraft:oak_log[axis=y] at 1 65 9")),
        "{:?}",
        server.messages.lock().unwrap()
    );
    assert_eq!(server.called("particle"), ["particle minecraft:heart 5"]);

    // Plugin messages on the registered channel are answered; others do not reach it.
    host.plugin_message(0, PLAYER, "hello:ping", b"abc");
    host.plugin_message(0, PLAYER, "other:ping", b"abc");
    assert_eq!(server.called("message"), ["message hello:pong abc"]);

    // Advancements and another plugin's event (skipped while cancelled).
    host.advancement_done(0, PLAYER, "minecraft:story/root");
    assert_eq!(
        host.fire_event("economy:payment", "economy", b"5 coins", false),
        Some(false)
    );
    assert_eq!(
        host.fire_event("economy:payment", "economy", b"6 coins", true),
        Some(true)
    );
    assert_eq!(
        host.fire_event("nobody:listens", "economy", b"", false),
        None
    );
    assert_eq!(
        server.action_bars.lock().unwrap()[3..],
        ["Well done: minecraft:story/root", "Payment: 5 coins"]
    );

    // The service other plugins call: two greetings so far.
    #[repr(C)]
    struct GreeterApi {
        size: u32,
        greetings: extern "C" fn() -> u64,
    }
    let (version, table) = host
        .service("hello:greeter")
        .expect("the example offers it");
    assert_eq!(version, 1);
    // SAFETY: the example documents this layout; its library stays loaded.
    let greeter = unsafe { &*table.cast::<GreeterApi>() };
    assert!(greeter.size as usize >= size_of::<GreeterApi>());
    assert_eq!((greeter.greetings)(), 2);

    // Permission defaults without a provider.
    assert!(!host.has_permission(PLAYER, "hello.pad", false));
    assert!(host.has_permission(PLAYER, "hello.pad", true));
    assert!(host.has_permission(PLAYER, "hello.treat", false));
    assert!(!host.has_permission(PLAYER, "other.node", false));

    // The periodic background task runs every 6000 ticks.
    let before = server.online_calls.load(Ordering::Relaxed);
    host.run_global_tasks(5999, &mut soulshale_plugin_host::NoWorlds);
    assert_eq!(server.online_calls.load(Ordering::Relaxed), before);
    host.run_global_tasks(6000, &mut soulshale_plugin_host::NoWorlds);
    host.run_global_tasks(12000, &mut soulshale_plugin_host::NoWorlds);
    assert_eq!(server.online_calls.load(Ordering::Relaxed), before + 2);

    let (id, provider) = host
        .take_chunk_generator(|| Box::new(FlatGeneratorProvider))
        .expect("the example fills the chunk-generator slot");
    assert_eq!(id, "hello");
    let overworld = world("minecraft:overworld");
    let generator = provider.create(&overworld).unwrap();
    let mut chunk = generator.new_chunk(ChunkPos::new(3, -2));
    generator.generate(
        ChunkStatus::Terrain,
        std::slice::from_mut(&mut chunk),
        &mut Neighbours::new(&mut []),
    );
    let id = |name: &str| BlockId::by_name(name).unwrap().default_state().0;
    assert_eq!(chunk.chunk.block(5, -64, 7), Some(id("minecraft:bedrock")));
    assert_eq!(chunk.chunk.block(5, 0, 7), Some(id("minecraft:stone")));
    assert_eq!(
        chunk.chunk.block(5, 64, 7),
        Some(id("minecraft:grass_block"))
    );
    assert_eq!(chunk.chunk.block(5, 65, 7), Some(0));
    // Other dimensions keep the built-in generator.
    assert!(provider.create(&world("minecraft:the_nether")).is_ok());

    // ABI 1.15: the named generator `hello` generates any world that chooses it, with the
    // world's id; one it has no generator for must not start.
    assert_eq!(host.generator_names(), ["hello"]);
    assert!(host.named_generator("terra").is_none());
    let named = host
        .named_generator("hello")
        .expect("the example registers it");
    assert_eq!(named.plugin(), "hello");
    let farm = world("minecraft:farm");
    let generator = named
        .create(&farm, "farm", "70", &FlatGeneratorProvider)
        .unwrap();
    let mut chunk = generator.new_chunk(ChunkPos::new(-1, 4));
    generator.generate(
        ChunkStatus::Terrain,
        std::slice::from_mut(&mut chunk),
        &mut Neighbours::new(&mut []),
    );
    assert_eq!(
        chunk.chunk.block(0, 70, 0),
        Some(id("minecraft:grass_block"))
    );
    assert_eq!(chunk.chunk.block(0, 71, 0), Some(0));
    assert!(
        named
            .create(&farm, "farm", "", &FlatGeneratorProvider)
            .is_ok()
    );
    let error = named
        .create(&farm, "farm", "high", &FlatGeneratorProvider)
        .err()
        .expect("no generator");
    assert!(error.contains("no generator \"high\""), "{error}");

    // A development reload keeps the state (two greetings so far).
    host.reload("hello").expect("reload");
    assert_eq!(
        host.execute_command(hello_command, &sender, "hello", &[], None),
        Some(3)
    );
    host.disable_all();
    // `disable` saved the greeting count into the config.
    let saved = std::fs::read_to_string(package.join("config.toml")).unwrap();
    assert!(saved.contains("greetings = 3"), "{saved}");
    let _ = std::fs::remove_dir_all(&dir);
}

mod v2_fakes {
    //! The ABI 2 side of the fakes.

    use std::sync::Mutex;
    use std::sync::atomic::Ordering;

    use soulshale_abi::v2::ItemStack;
    use soulshale_abi::v2::ai::GoalSpec;
    use soulshale_abi::v2::bossbars::BossBarState;
    use soulshale_abi::v2::entities::{AttributeModifier, EffectSpec, SpawnSpec};
    use soulshale_abi::v2::inventories::MenuSpec;
    use soulshale_abi::v2::players::{ParticleSpec, PlayerInfo, SoundSpec};
    use soulshale_abi::v2::{DataValue, Key, Location, Str, Uuid, Value, Vec3, WorldHandle};
    use soulshale_nbt::{Compound, Tag, snbt};
    use soulshale_plugin_host::v2::Error;
    use soulshale_plugin_host::v2::{self, Owned, Subject, keys, persistent};
    use soulshale_plugin_host::{PluginGoal, Text};

    use super::{FakeServer, FakeWorld, PLAYER};

    /// The stacks plugins hold, by handle - 1.
    static STACKS: Mutex<Vec<Option<Compound>>> = Mutex::new(Vec::new());

    fn stack_of(stack: ItemStack) -> v2::Result<Compound> {
        let stacks = STACKS.lock().unwrap();
        let index = usize::try_from(stack).unwrap().wrapping_sub(1);
        stacks
            .get(index)
            .cloned()
            .flatten()
            .ok_or_else(|| Error::not_found("no stack"))
    }

    fn edit(stack: ItemStack, f: impl FnOnce(&mut Compound)) -> v2::Result<()> {
        let mut stacks = STACKS.lock().unwrap();
        let index = usize::try_from(stack).unwrap().wrapping_sub(1);
        let item = stacks
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or_else(|| Error::not_found("no stack"))?;
        f(item);
        Ok(())
    }

    /// A compound inside `c`, created when missing.
    fn child<'a>(c: &'a mut Compound, key: &str) -> &'a mut Compound {
        if !matches!(c.get(key), Some(Tag::Compound(_))) {
            c.insert(key.to_owned(), Tag::Compound(Compound::new()));
        }
        match c.get_mut(key) {
            Some(Tag::Compound(c)) => c,
            _ => unreachable!(),
        }
    }

    /// The persistent data of an item, as the server keeps it.
    fn values_of(item: &mut Compound) -> &mut Compound {
        child(
            child(child(item, "components"), "minecraft:custom_data"),
            "PublicBukkitValues",
        )
    }

    impl v2::ItemsGlobal for FakeServer {
        fn from_snbt(&self, _: &v2::Caller<'_>, text: &str) -> v2::Result<ItemStack> {
            let item = snbt::parse_compound(text).map_err(|_| Error::invalid("SNBT"))?;
            let mut stacks = STACKS.lock().unwrap();
            stacks.push(Some(item));
            Ok(u64::try_from(stacks.len()).unwrap())
        }

        fn to_snbt(&self, _: &v2::Caller<'_>, stack: ItemStack) -> v2::Result<String> {
            Ok(snbt::to_string(&Tag::Compound(stack_of(stack)?)))
        }

        fn release(&self, _: &v2::Caller<'_>, stack: ItemStack) -> v2::Result<()> {
            edit(stack, |_| ())?;
            let index = usize::try_from(stack).unwrap() - 1;
            STACKS.lock().unwrap()[index] = None;
            Ok(())
        }

        fn set_count(&self, _: &v2::Caller<'_>, stack: ItemStack, count: u32) -> v2::Result<()> {
            edit(stack, |item| {
                item.insert("count".to_owned(), Tag::Int(i32::try_from(count).unwrap()));
            })
        }

        fn set_component(
            &self,
            _: &v2::Caller<'_>,
            stack: ItemStack,
            name: &str,
            value: &str,
        ) -> v2::Result<()> {
            let value = (!value.is_empty())
                .then(|| snbt::parse(value).map_err(|_| Error::invalid("SNBT")))
                .transpose()?;
            edit(stack, |item| {
                let components = child(item, "components");
                match value {
                    Some(v) => {
                        components.insert(name.to_owned(), v);
                    }
                    None => {
                        components.remove(name);
                    }
                }
            })
        }

        fn data(
            &self,
            caller: &v2::Caller<'_>,
            stack: ItemStack,
            key: &str,
            out: &mut dyn FnMut(&DataValue),
        ) -> v2::Result<()> {
            let key =
                persistent::qualified_key(caller.id(), key).ok_or_else(|| Error::invalid("key"))?;
            let mut item = stack_of(stack)?;
            let tag = values_of(&mut item)
                .get(&key)
                .cloned()
                .ok_or_else(|| Error::not_found("no data"))?;
            let (kind, bytes) = persistent::bytes_of(&tag);
            out(&DataValue {
                kind,
                bytes: soulshale_abi::v2::Bytes {
                    ptr: bytes.as_ptr(),
                    len: bytes.len(),
                },
            });
            Ok(())
        }

        fn set_data(
            &self,
            caller: &v2::Caller<'_>,
            stack: ItemStack,
            key: &str,
            value: &DataValue,
        ) -> v2::Result<()> {
            let key =
                persistent::qualified_key(caller.id(), key).ok_or_else(|| Error::invalid("key"))?;
            // SAFETY: the plugin's bytes are valid for the call.
            let bytes = unsafe { v2::generate::bytes_arg(value.bytes) };
            let tag = persistent::tag(value.kind, bytes).ok_or_else(|| Error::invalid("value"))?;
            edit(stack, |item| {
                values_of(item).insert(key, tag);
            })
        }
    }

    impl v2::BedrockGlobal for FakeServer {}
    impl v2::WorldHandles for FakeServer {
        fn current_handle(&self, index: u32) -> Option<soulshale_abi::v2::WorldHandle> {
            Some(soulshale_abi::v2::WorldHandle {
                index,
                generation: 0,
            })
        }
    }
    impl v2::BossBarsGlobal for FakeServer {
        fn create(&self, _: &v2::Caller<'_>, key: &str, name: Text<'_>) -> v2::Result<()> {
            self.record(format!("bossbar Create {{ key: {key:?}, name: {name:?} }}"));
            Ok(())
        }
        fn get(&self, _: &v2::Caller<'_>, _: &str) -> v2::Result<BossBarState> {
            Ok(BossBarState {
                size: soulshale_abi::size_of::<BossBarState>(),
                value: 0,
                max: 100,
                color: 0,
                style: 0,
                visible: 1,
            })
        }
        fn set(&self, _: &v2::Caller<'_>, key: &str, state: &BossBarState) -> v2::Result<()> {
            self.record(format!(
                "bossbar Set {{ key: {key:?}, color: {} }}",
                state.color
            ));
            Ok(())
        }
        fn show(&self, _: &v2::Caller<'_>, key: &str, player: Uuid, shown: bool) -> v2::Result<()> {
            self.record(format!(
                "bossbar Player {{ key: {key:?}, player: {}, show: {shown} }}",
                player.to_u128()
            ));
            Ok(())
        }
    }
    impl v2::ChunksGlobal for FakeServer {}
    impl v2::CommandsGlobal for FakeServer {}
    impl v2::DataGlobal for FakeServer {}
    impl v2::HostingGlobal for FakeServer {}
    impl v2::PlayersGlobal for FakeServer {
        fn online(&self, _: &v2::Caller<'_>, out: &mut dyn FnMut(&Uuid)) -> v2::Result<()> {
            self.online_calls.fetch_add(1, Ordering::Relaxed);
            out(&Uuid::from_u128(super::PLAYER));
            Ok(())
        }
        fn name(&self, _: &v2::Caller<'_>, player: Uuid) -> v2::Result<String> {
            (player.to_u128() == super::PLAYER)
                .then(|| "Alex".to_owned())
                .ok_or_else(|| v2::Error::not_found("offline"))
        }
        fn info(&self, _: &v2::Caller<'_>, player: Uuid) -> v2::Result<PlayerInfo> {
            if player.to_u128() != super::PLAYER {
                return Err(v2::Error::not_found("offline"));
            }
            Ok(PlayerInfo {
                size: soulshale_abi::size_of::<PlayerInfo>(),
                world: WorldHandle {
                    index: 0,
                    generation: 0,
                },
                game_mode: 0,
                op_level: 0,
                ping: 0,
            })
        }
        fn send_message(&self, _: &v2::Caller<'_>, player: Uuid, text: Text<'_>) -> v2::Result<()> {
            let (Text::Plain(s) | Text::Json(s)) = text;
            self.messages
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((player.to_u128(), s.to_owned()));
            Ok(())
        }
        fn send_action_bar(&self, _: &v2::Caller<'_>, _: Uuid, text: Text<'_>) -> v2::Result<()> {
            let (Text::Plain(s) | Text::Json(s)) = text;
            self.action_bars
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(s.to_owned());
            Ok(())
        }
        fn kick(&self, _: &v2::Caller<'_>, _: Uuid, _: Text<'_>) -> v2::Result<()> {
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
        fn play_sound(&self, _: &v2::Caller<'_>, _: Uuid, sound: &SoundSpec) -> v2::Result<()> {
            // SAFETY: the plugin's record is valid for the call.
            let name = unsafe { v2::record_str(sound.sound) }?;
            self.record(format!("sound {name}"));
            Ok(())
        }
        fn spawn_particle(
            &self,
            _: &v2::Caller<'_>,
            _: Uuid,
            particles: &ParticleSpec,
        ) -> v2::Result<()> {
            // SAFETY: the plugin's record is valid for the call.
            let text = unsafe { v2::record_str(particles.particle) }?;
            let name = text.split('{').next().unwrap_or_default().trim();
            self.record(format!("particle {name} {}", particles.count));
            Ok(())
        }
    }
    impl v2::NetworkGlobal for FakeServer {
        fn send_plugin_message(
            &self,
            _: &v2::Caller<'_>,
            _: Uuid,
            channel: &str,
            data: &[u8],
        ) -> v2::Result<()> {
            self.record(format!(
                "message {channel} {}",
                String::from_utf8_lossy(data)
            ));
            Ok(())
        }
    }
    impl v2::SchedulerGlobal for FakeServer {}
    impl v2::ScoreboardGlobal for FakeServer {
        fn objective_add(
            &self,
            _: &v2::Caller<'_>,
            name: &str,
            criteria: &str,
            display: Text<'_>,
        ) -> v2::Result<()> {
            self.record(format!(
                "scoreboard AddObjective {{ name: {name:?}, criteria: {criteria:?}, display: {display:?} }}"
            ));
            Ok(())
        }
        fn objective_display(&self, _: &v2::Caller<'_>, slot: u32, name: &str) -> v2::Result<()> {
            let objective = (!name.is_empty()).then_some(name);
            self.record(format!(
                "scoreboard Display {{ slot: {slot}, objective: {objective:?} }}"
            ));
            Ok(())
        }
        fn score(&self, _: &v2::Caller<'_>, objective: &str, holder: &str) -> v2::Result<i32> {
            self.record(format!(
                "scoreboard GetScore {{ objective: {objective:?}, holder: {holder:?} }}"
            ));
            Err(v2::Error::not_found("no score"))
        }
        fn score_set(
            &self,
            _: &v2::Caller<'_>,
            objective: &str,
            holder: &str,
            value: i32,
        ) -> v2::Result<()> {
            self.record(format!(
                "scoreboard SetScore {{ objective: {objective:?}, holder: {holder:?}, value: {value} }}"
            ));
            Ok(())
        }
    }
    impl v2::ServerGlobal for FakeServer {
        fn broadcast(&self, _: &v2::Caller<'_>, _: Text<'_>) -> v2::Result<()> {
            Ok(())
        }
        fn set_motd(&self, _: &v2::Caller<'_>, motd: Text<'_>) -> v2::Result<()> {
            self.record(format!("motd {motd:?}"));
            Ok(())
        }
    }
    impl v2::AiRead for FakeWorld {}
    impl v2::AiWrite for FakeWorld {
        fn add_goal(&mut self, mob: Uuid, goal: &GoalSpec) -> v2::Result<u64> {
            let goal = PluginGoal::of_caller(goal)?;
            self.changes.push(format!(
                "goal {} priority={} flags={}",
                mob.to_u128(),
                goal.priority(),
                goal.flags()
            ));
            self.goals.push(goal);
            Ok(self.goals.len() as u64)
        }
    }
    impl v2::ChunksRead for FakeWorld {}
    impl v2::ChunksWrite for FakeWorld {}
    impl v2::EntitiesRead for FakeWorld {
        fn location(&self, entity: Uuid) -> v2::Result<Location> {
            if entity.to_u128() != PLAYER {
                return Err(v2::Error::not_found("no such entity"));
            }
            Ok(Location {
                world: self.handle(),
                pos: Vec3 {
                    x: 1.0,
                    y: 64.0,
                    z: 2.0,
                },
                yaw: 0.0,
                pitch: 0.0,
            })
        }

        fn data(&self, entity: Uuid, key: &str, out: &mut dyn FnMut(&DataValue)) -> v2::Result<()> {
            if entity.to_u128() != PLAYER {
                return Err(v2::Error::not_found("no such entity"));
            }
            let key = persistent::key(key)?;
            let tag = self
                .data
                .get(&key)
                .ok_or_else(|| v2::Error::not_found("no value"))?;
            persistent::deliver(tag, out);
            Ok(())
        }

        fn data_keys(&self, entity: Uuid, out: &mut dyn FnMut(&Str)) -> v2::Result<()> {
            if entity.to_u128() != PLAYER {
                return Err(v2::Error::not_found("no such entity"));
            }
            for (k, _) in self.data.iter() {
                out(&Str::new(k));
            }
            Ok(())
        }
    }

    impl v2::EntitiesWrite for FakeWorld {
        fn spawn(&mut self, _world: WorldHandle, spec: &SpawnSpec) -> v2::Result<Uuid> {
            let kind = keys::require(spec.kind)?;
            // SAFETY: the plugin's string is valid for the call.
            let text = unsafe { std::slice::from_raw_parts(spec.nbt.ptr, spec.nbt.len) };
            let nbt =
                soulshale_nbt::snbt::parse_compound(std::str::from_utf8(text).unwrap()).unwrap();
            let glowing = nbt.get("Glowing").is_some();
            let pos = [spec.pos.x, spec.pos.y, spec.pos.z];
            self.changes
                .push(format!("spawn {kind} {pos:?} glowing={glowing}"));
            Ok(Uuid::from_u128(42))
        }

        fn set(&mut self, _entity: Uuid, prop: u32, value: &Value) -> v2::Result<()> {
            self.changes.push(format!("prop {prop} {}", value.f));
            Ok(())
        }

        fn set_name(&mut self, entity: Uuid, name: Text<'_>) -> v2::Result<()> {
            let name = (!name.as_str().is_empty()).then(|| name.as_str().to_owned());
            self.changes
                .push(format!("name {} {name:?}", entity.to_u128()));
            Ok(())
        }

        fn add_modifier(
            &mut self,
            entity: Uuid,
            attribute: Key,
            modifier: &AttributeModifier,
        ) -> v2::Result<()> {
            // SAFETY: the plugin's string is valid for the call.
            let id = unsafe { std::slice::from_raw_parts(modifier.id.ptr, modifier.id.len) };
            let id = std::str::from_utf8(id).map_err(|_| v2::Error::invalid("not UTF-8"))?;
            let id = persistent::key(id)?;
            let change = Some((modifier.amount, modifier.operation));
            self.changes.push(format!(
                "modifier {} {} {id} {change:?}",
                entity.to_u128(),
                keys::require(attribute)?
            ));
            Ok(())
        }

        fn add_effect(&mut self, _entity: Uuid, effect: &EffectSpec) -> v2::Result<()> {
            self.changes.push(format!(
                "effect {} {}",
                keys::require(effect.effect)?,
                effect.duration_ticks
            ));
            Ok(())
        }

        fn set_data(&mut self, entity: Uuid, key: &str, value: &DataValue) -> v2::Result<()> {
            if entity.to_u128() != PLAYER {
                return Err(v2::Error::not_found("no such entity"));
            }
            let key = persistent::key(key)?;
            self.data.insert(key, persistent::to_tag(value)?);
            Ok(())
        }

        fn remove_data(&mut self, entity: Uuid, key: &str) -> v2::Result<()> {
            if entity.to_u128() != PLAYER {
                return Err(v2::Error::not_found("no such entity"));
            }
            let key = persistent::key(key)?;
            self.data.remove(&key);
            Ok(())
        }
    }
    impl v2::InventoriesRead for FakeWorld {}
    impl v2::InventoriesWrite for FakeWorld {
        fn give(&mut self, _: Uuid, stack: ItemStack) -> v2::Result<()> {
            let item = stack_of(stack)?;
            self.changes
                .push(format!("give {}", snbt::to_string(&Tag::Compound(item))));
            Ok(())
        }

        fn open_menu(&mut self, player: Uuid, spec: &MenuSpec) -> v2::Result<u32> {
            assert_eq!(player.to_u128(), super::PLAYER);
            // SAFETY: the host passes strings and items valid for the call.
            let (menu_type, items) = unsafe {
                (
                    v2::generate::str_arg(spec.menu_type)?,
                    v2::generate::items_arg(spec.items),
                )
            };
            self.changes.push(format!("menu {menu_type}"));
            let mut list = Vec::new();
            for item in items {
                let mut c = Compound::new();
                c.insert(
                    "Slot".to_owned(),
                    Tag::Byte(i8::try_from(item.slot).unwrap()),
                );
                for (k, v) in stack_of(item.stack)?.iter() {
                    c.insert(k.to_owned(), v.clone());
                }
                list.push(Tag::Compound(c));
            }
            self.menu_items = snbt::to_string(&Tag::List(soulshale_nbt::List(list)));
            Ok(3)
        }

        fn close_menu(&mut self, _: Uuid) -> v2::Result<()> {
            self.changes.push("close menu".to_owned());
            Ok(())
        }
    }
    impl v2::PlayersRead for FakeWorld {}
    impl v2::PlayersWrite for FakeWorld {}
    impl v2::WorldsWrite for FakeWorld {}

    impl Owned for FakeWorld {
        fn handle(&self) -> WorldHandle {
            WorldHandle {
                index: 0,
                generation: 0,
            }
        }

        fn owns(&self, subject: &Subject) -> bool {
            match *subject {
                Subject::Entity(entity) => {
                    soulshale_plugin_host::WorldAccess::has_entity(self, entity.to_u128())
                }
                Subject::World(_) | Subject::Block(..) => true,
            }
        }
    }
}

mod v2_world_fakes {
    //! The worlds and blocks of the fakes in ABI 2.

    use soulshale_abi::v2::worlds::{RayHit, RaySpec, WorldInfo, raytrace_flag};
    use soulshale_abi::v2::{
        BlockBox, BlockPos, BlockState, Str, Uuid, Vec3, WorldHandle, block_state, status,
    };
    use soulshale_data::block::BlockId;
    use soulshale_plugin_host::v2::{self, Caller, Error, Result};

    use super::{FakeServer, FakeWorld, PLAYER};

    const WORLDS: [&str; 2] = ["minecraft:overworld", "minecraft:the_nether"];

    fn world(h: WorldHandle) -> Result<&'static str> {
        WORLDS
            .get(h.index as usize)
            .copied()
            .filter(|_| h.generation == 0)
            .ok_or_else(|| Error::not_found("no world"))
    }

    impl v2::WorldsGlobal for FakeServer {
        fn list(&self, _: &Caller<'_>, out: &mut dyn FnMut(&WorldHandle)) -> Result<()> {
            for index in 0..2 {
                out(&WorldHandle {
                    index,
                    generation: 0,
                });
            }
            Ok(())
        }

        fn info(
            &self,
            _: &Caller<'_>,
            h: WorldHandle,
            out: &mut dyn FnMut(&WorldInfo),
        ) -> Result<()> {
            let name = world(h)?;
            out(&WorldInfo {
                size: 0,
                world: h,
                environment: 0,
                flags: 1,
                seed: 0,
                dimension: Str::new(name),
                folder: Str::new("world"),
                min_y: -64,
                height: 384,
            });
            Ok(())
        }
    }

    fn text(state: soulshale_data::block::BlockState) -> String {
        let mut text = state.block().name().to_owned();
        let properties: Vec<String> = state
            .properties()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        if !properties.is_empty() {
            text.push_str(&format!("[{}]", properties.join(",")));
        }
        text
    }

    impl v2::BlocksGlobal for FakeServer {
        fn parse_state(&self, _: &Caller<'_>, text: &str) -> Result<BlockState> {
            let name = text.split('[').next().unwrap_or_default();
            BlockId::by_name(name)
                .map(|b| u32::from(b.default_state().0))
                .ok_or_else(|| Error::invalid("unknown block"))
        }

        fn state_text(&self, _: &Caller<'_>, state: BlockState) -> Result<String> {
            let state = soulshale_data::block::BlockState(
                u16::try_from(state).map_err(|_| Error::invalid("bad state"))?,
            );
            if !state.is_valid() {
                return Err(Error::invalid("bad state"));
            }
            Ok(text(state))
        }
    }

    impl v2::BlocksRead for FakeWorld {
        fn get(&self, _: WorldHandle, pos: BlockPos) -> Result<BlockState> {
            let log = BlockId::by_name("minecraft:oak_log").map(|b| u32::from(b.default_state().0));
            match log {
                Some(log) if (pos.x, pos.y, pos.z) == (1, 65, 9) => Ok(log),
                _ => Err(Error::code(status::NOT_LOADED)),
            }
        }

        fn get_box(&self, _: WorldHandle, _: BlockBox, out: &mut [BlockState]) -> Result<()> {
            out.fill(block_state::NONE);
            Ok(())
        }
    }

    impl v2::BlocksWrite for FakeWorld {
        fn set(&mut self, _: WorldHandle, _: BlockPos, _: BlockState, _: u32) -> Result<bool> {
            Ok(false)
        }

        fn set_box(
            &mut self,
            _: WorldHandle,
            _: BlockBox,
            _: &[BlockState],
            _: u32,
        ) -> Result<u64> {
            Ok(0)
        }
    }

    impl v2::WorldsRead for FakeWorld {
        fn raytrace(&self, _: WorldHandle, ray: &RaySpec) -> Result<RayHit> {
            assert_eq!(ray.ignore.to_u128(), PLAYER);
            assert!(ray.flags & raytrace_flag::BLOCKS != 0);
            assert!(
                (ray.to.z - ray.from.z - 50.0).abs() < 1e-9,
                "{:?} {:?}",
                ray.from,
                ray.to
            );
            Ok(RayHit {
                size: 0,
                kind: soulshale_abi::v2::worlds::ray_hit::BLOCK,
                pos: Vec3 {
                    x: 1.0,
                    y: 65.0,
                    z: 9.0,
                },
                block: BlockPos { x: 1, y: 65, z: 9 },
                face: 2,
                entity: Uuid::NIL,
            })
        }
    }
}
