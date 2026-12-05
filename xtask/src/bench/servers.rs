//! The servers of the benchmark scenarios: ids, display names and test server targets.

use crate::Result;
use crate::loadtest::Target;

pub(super) const WORLD_SERVERS: &[&str] = &["soulshale", "paper", "vanilla", "pumpkin"];
/// World scenarios where Paper's throttling rules (activation range, spawning) matter: with the
/// row of Soulshale's default profile.
pub(super) const THROTTLED_SERVERS: &[&str] = &[
    "soulshale",
    "soulshale-paper",
    "paper",
    "vanilla",
    "pumpkin",
];
pub(super) const PLAYER_SERVERS: &[&str] = &[
    "soulshale",
    "soulshale-paper",
    "soulshale-performance",
    "paper",
    "vanilla",
    "pumpkin",
];

/// Column order and display names of the servers.
pub(super) const SERVERS: &[(&str, &str)] = &[
    ("soulshale", "Soulshale"),
    ("soulshale-paper", "Soulshale (paper profile)"),
    ("soulshale-performance", "Soulshale (performance profile)"),
    ("paper", "Paper"),
    ("vanilla", "Vanilla"),
    ("pumpkin", "Pumpkin"),
    ("soulshale-proxy", "soulshale-proxy"),
    ("velocity", "Velocity"),
];

pub(super) fn display(server: &str) -> &str {
    SERVERS
        .iter()
        .find(|(id, _)| *id == server)
        .map_or(server, |(_, name)| name)
}

/// The test server target and the Soulshale rule profile of a server id.
pub(super) fn target_of(server: &str) -> Result<(Target, Option<&'static str>)> {
    Ok(match server {
        // Explicit (#319): the binary's default profile is paper.
        "soulshale" => (Target::Soulshale, Some("vanilla")),
        "soulshale-paper" => (Target::Soulshale, Some("paper")),
        "soulshale-performance" => (Target::Soulshale, Some("performance")),
        "paper" => (Target::Paper, None),
        "vanilla" => (Target::Vanilla, None),
        "pumpkin" => (Target::Pumpkin, None),
        "velocity" => (Target::Velocity, None),
        "soulshale-proxy" => (Target::SoulshaleProxy, None),
        s => return Err(format!("unknown server {s:?}")),
    })
}

/// The Soulshale rule profile variants: one binary, so each runs wherever one of them runs.
const PROFILE_VARIANTS: &[&str] = &["soulshale", "soulshale-paper", "soulshale-performance"];

/// The servers to measure in a scenario, and why requested servers are left out.
///
/// Without `only`: the scenario's own list. With `only` (`--servers`): every requested server
/// the scenario can run, in column order. A Soulshale profile variant runs in every scenario
/// that runs one of them, unless the scenario ignores rule profiles (`profiles` false), where
/// it would only repeat the `soulshale` measurement.
pub(super) fn select(
    scenario: &str,
    servers: &[&'static str],
    profiles: bool,
    only: Option<&[String]>,
) -> (Vec<&'static str>, Vec<String>) {
    let Some(only) = only else {
        return (servers.to_vec(), Vec::new());
    };
    let soulshale = servers.iter().any(|s| PROFILE_VARIANTS.contains(s));
    let mut run = Vec::new();
    let mut skipped = Vec::new();
    for requested in only {
        let id = SERVERS.iter().map(|(id, _)| *id).find(|id| id == requested);
        let Some(id) = id else {
            skipped.push(format!("skip {scenario} on {requested}: unknown server"));
            continue;
        };
        let variant = PROFILE_VARIANTS.contains(&id);
        if servers.contains(&id) || (variant && soulshale && profiles) {
            run.push(id);
        } else if variant && soulshale {
            skipped.push(format!(
                "skip {scenario} on {id}: this scenario does not use rule profiles, \
                 the result would be the same as soulshale's"
            ));
        } else {
            skipped.push(format!(
                "skip {scenario} on {id}: this scenario only runs on {}",
                servers.join(", ")
            ));
        }
    }
    run.sort_by_key(|id| SERVERS.iter().position(|(s, _)| s == id));
    run.dedup();
    (run, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn profile_variants_run_in_every_world_scenario() {
        let o = only(&["soulshale-paper", "soulshale-performance"]);
        let (run, skipped) = select("startup", WORLD_SERVERS, true, Some(&o));
        assert_eq!(run, ["soulshale-paper", "soulshale-performance"]);
        assert_eq!(skipped, Vec::<String>::new());
    }

    #[test]
    fn unavailable_servers_are_named() {
        let o = only(&["soulshale-paper", "velocity", "pumpkin"]);
        let (run, skipped) = select(
            "pregen",
            &["soulshale", "paper", "pumpkin"],
            false,
            Some(&o),
        );
        assert_eq!(run, ["pumpkin"]);
        assert_eq!(skipped.len(), 2);
        assert!(skipped[0].starts_with("skip pregen on soulshale-paper:"));
        assert!(skipped[1].starts_with("skip pregen on velocity:"));
        let (run, skipped) = select("proxy", &["soulshale-proxy", "velocity"], true, Some(&o));
        assert_eq!(run, ["velocity"]);
        assert_eq!(skipped.len(), 2);
    }

    #[test]
    fn without_filter_the_scenario_list_is_kept() {
        let (run, skipped) = select("mobs", THROTTLED_SERVERS, true, None);
        assert_eq!(run, THROTTLED_SERVERS);
        assert_eq!(skipped, Vec::<String>::new());
    }
}
