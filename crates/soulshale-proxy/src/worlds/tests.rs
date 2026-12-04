//! Worlds: creation from the template, invites, ports handed out up to `max-running` and given
//! back after the stop, deletion after `delete-after-days`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use soulshale_protocol::types::Uuid;

use super::{Me, Outcome, Worlds, server_name};
use crate::config::{ProxyConfig, Worlds as Settings};

fn settings(dir: &std::path::Path) -> Settings {
    let text = "enabled = true\nports = \"40000-40001\"\nmax-running = 5\n\
                delete-after-days = 1\ntemplate = \"template\"\n\
                [worlds.on-demand]\nstart = { command = \"./run\", output = \"log.txt\" }\n\
                stop = { input = \"stop\" }\n";
    let config = ProxyConfig::parse(&format!("try = []\n[worlds]\n{text}")).unwrap();
    std::fs::create_dir_all(dir.join("template")).unwrap();
    std::fs::write(dir.join("template/server.properties"), "x=1\n").unwrap();
    config.worlds
}

fn me(id: u128, name: &str) -> Me<'_> {
    Me {
        id: Uuid(id),
        name,
        server: None,
    }
}

#[tokio::test]
async fn create_invite_ports_and_retention() {
    let dir = std::env::temp_dir().join(format!("soulshale-worlds-t-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let worlds = Arc::new(Worlds::open(&settings(&dir), &dir).unwrap());
    // Three worlds, but only two ports.
    for (id, name) in [(1, "One"), (2, "Two"), (3, "Three")] {
        assert!(matches!(worlds.home(me(id, name)), Outcome::Go(_)));
    }
    assert!(
        dir.join("worlds")
            .join(Uuid(1).simple())
            .join("server.properties")
            .is_file()
    );
    let a = worlds.target(&server_name(Uuid(1))).unwrap().unwrap();
    let b = worlds.target(&server_name(Uuid(2))).unwrap().unwrap();
    assert_ne!(a.address, b.address);
    assert!(worlds.target(&server_name(Uuid(3))).unwrap().is_err());
    assert!(worlds.target("world-nobody").is_none());
    // Invites: by name, then bound to the UUID that used it.
    let shared_less =
        |w: &Worlds, who: Me<'_>, owner: &str| matches!(w.join(who, owner), Outcome::Go(_));
    assert!(!shared_less(&worlds, me(4, "Friend"), "one"));
    {
        let mut state = worlds.lock();
        let first = state.worlds.first_mut().unwrap();
        first.invited.push(super::store::Friend {
            name: "Friend".to_owned(),
            uuid: None,
        });
    }
    assert!(shared_less(&worlds, me(4, "Friend"), "one"));
    assert!(!shared_less(&worlds, me(5, "friend"), "one"));
    // Stopped worlds give their port back after the grace time; unused ones are deleted.
    let on_demand = crate::ondemand::OnDemand::new(Arc::new(crate::ondemand::System::default()));
    on_demand.observe(&server_name(Uuid(1)), false);
    on_demand.observe(&server_name(Uuid(2)), false);
    let later = Instant::now() + Duration::from_secs(120);
    worlds.tick(&on_demand, &HashMap::new(), later);
    assert!(worlds.target(&server_name(Uuid(3))).unwrap().is_ok());
    {
        let mut state = worlds.lock();
        for w in state.worlds.iter_mut().filter(|w| w.owner != Uuid(3)) {
            w.last_used = 0;
        }
        state.last_retention = None;
    }
    worlds.tick(
        &on_demand,
        &HashMap::new(),
        later + Duration::from_secs(120),
    );
    let left: Vec<Uuid> = worlds.lock().worlds.iter().map(|w| w.owner).collect();
    assert_eq!(left, [Uuid(3)]);
    std::fs::remove_dir_all(&dir).unwrap();
}
