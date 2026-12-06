//! Microbenchmark of hoppers (#800), ticked by the scenario server (`vanilla` profile).
//! `SCENE=busy`: 256 rings of 4 hoppers passing a stack of 64 items around (every attempt
//! moves an item, like `cargo xtask bench hoppers`). `SCENE=idle`: a storage hall of 4 096
//! hoppers where nothing moves: half empty between empty barrels, half full above full
//! barrels. `TICKS` the ticks (default 100), `SLEEP=0` turns `performance.hoppers.sleep` off.
//! Run with `cargo test --release -p soulshale-test --test hopper_bench -- --ignored
//! --nocapture`; under `cargo xtask callgrind` the cost per tick is the difference of a
//! `TICKS=N` and a `TICKS=2N` run.

use soulshale_base::BlockPos;
use soulshale_test::scenario::Scenario;
use soulshale_test::world::Execution;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// `count` stacks of 64 `item` in slots 0.. as block entity NBT.
fn items(item: &str, count: usize) -> String {
    let stacks: Vec<String> = (0..count)
        .map(|slot| format!("{{Slot:{slot}b,id:\"minecraft:{item}\",count:64}}"))
        .collect();
    format!("{{Items:[{}]}}", stacks.join(","))
}

/// The setup commands and the region of a scene.
fn scene(name: &str) -> (Vec<String>, i32) {
    let y = -60;
    let mut c = Vec::new();
    if name == "idle" {
        let side = 64;
        for x in 0..side {
            for z in 0..side {
                if (x + z) % 2 == 0 {
                    c.push(format!("setblock {x} {} {z} minecraft:barrel", y));
                    c.push(format!("setblock {x} {} {z} minecraft:hopper", y + 1));
                    c.push(format!("setblock {x} {} {z} minecraft:barrel", y + 2));
                } else {
                    c.push(format!(
                        "setblock {x} {y} {z} minecraft:barrel{}",
                        items("stone", 27)
                    ));
                    c.push(format!(
                        "setblock {x} {} {z} minecraft:hopper{}",
                        y + 1,
                        items("stone", 5)
                    ));
                }
            }
        }
        return (c, side);
    }
    for i in 0..16 {
        for j in 0..16 {
            let (x, z) = (1 + 3 * i, 1 + 3 * j);
            c.push(format!(
                "setblock {x} {y} {z} minecraft:hopper[facing=east]{}",
                items("cobblestone", 1)
            ));
            c.push(format!(
                "setblock {} {y} {z} minecraft:hopper[facing=south]",
                x + 1
            ));
            c.push(format!(
                "setblock {} {y} {} minecraft:hopper[facing=west]",
                x + 1,
                z + 1
            ));
            c.push(format!(
                "setblock {x} {y} {} minecraft:hopper[facing=north]",
                z + 1
            ));
        }
    }
    (c, 49)
}

#[test]
#[ignore = "benchmark"]
fn hopper_bench() {
    let name: String = env("SCENE", "busy".to_owned());
    let ticks: u32 = env("TICKS", 100);
    let sleep = env("SLEEP", 1) != 0;
    let (commands, size) = scene(&name);
    let config = if sleep {
        String::new()
    } else {
        "\n[performance.hoppers]\nsleep = false\n".to_owned()
    };
    let text = serde_json::json!({
        "description": "hopper bench",
        "dimensions": true,
        "region": [[0, -64, 0], [size, -50, size]],
        "ticks": ticks,
        "config": config,
    });
    let scenario = Scenario::parse("hopper_bench", &text.to_string()).unwrap();
    let mut world = soulshale_test::server_world::factory(&scenario.world, Execution::Serial);
    for line in &commands {
        world.command(line).unwrap();
    }
    let mut times = Vec::new();
    for _ in 0..ticks {
        let started = std::time::Instant::now();
        hopper_bench_step(world.as_mut());
        times.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut obs = Vec::new();
    world.block_entities(
        BlockPos::new(0, -64, 0),
        BlockPos::new(size, -50, size),
        &mut obs,
    );
    // The observed state, so that runs of two builds can be compared.
    let state = {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        obs.hash(&mut h);
        h.finish()
    };
    let total: f64 = times.iter().sum();
    times.sort_by(f64::total_cmp);
    let p = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
    println!(
        "hoppers {name} (sleep {sleep}): {} block entities (state {state:016x}), {ticks} ticks, \
         total {total:.1} ms, p50 {:.3} ms, p99 {:.3} ms",
        obs.len(),
        p(0.5),
        p(0.99)
    );
}

/// One tick; its own function so callgrind can collect only the ticks.
#[inline(never)]
fn hopper_bench_step(world: &mut dyn soulshale_test::world::ScenarioWorld) {
    world.step();
}
