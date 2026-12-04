//! Commands a plugin runs now (`soulshale.commands.run`, #600): the result comes back at once
//! and the next line sees what the previous one did.

use super::*;
use crate::commands::plugin_run::{self, Sender};

#[test]
fn a_plugin_command_runs_at_once_with_its_result() {
    let dir = std::env::temp_dir().join(format!("soulshale-plugin-run-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("eula.txt"), "eula=true\n").unwrap();
    fs::write(
        dir.join("server.properties"),
        "view-distance=2\nsimulation-distance=2\n",
    )
    .unwrap();
    fs::write(dir.join(SOULSHALE_FILE), "profile = \"vanilla\"\n").unwrap();
    let mut builder = ServerBuilder::new(&dir);
    builder.vanilla_pack(VanillaPack::None).network(false);
    builder.harness = true;
    let mut server = builder.start().expect("server starts");
    let global = Arc::clone(&server.global);
    let world = match &mut server.worlds {
        Worlds::Sequential(worlds) => worlds[0].as_mut().unwrap(),
        Worlds::Parallel(_) => panic!("sequential worlds"),
    };
    let mut run = |line: &str| plugin_run::run(world, &global, Sender::Console, line).unwrap();

    let added = run("scoreboard objectives add t dummy");
    assert!(
        added.known && added.parsed && added.successes == 1,
        "{added:?}"
    );
    let set = run("scoreboard players set a t 7");
    assert_eq!((set.successes, set.result), (1, 7), "{set:?}");
    let stored = run("execute store result score b t run scoreboard players get a t");
    assert_eq!(stored.result, 7, "{stored:?}");
    let read = run("scoreboard players get b t");
    assert_eq!((read.successes, read.result), (1, 7), "{read:?}");

    let unknown = run("no_such_command");
    assert!(!unknown.known && !unknown.parsed, "{unknown:?}");
    let bad = run("scoreboard players set a t x");
    assert!(bad.known && !bad.parsed, "{bad:?}");
    let _ = fs::remove_dir_all(&dir);
}
