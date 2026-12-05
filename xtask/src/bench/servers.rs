//! The servers of the benchmark scenarios: ids, display names and test server targets.

use crate::Result;
use crate::loadtest::Target;

pub(super) const WORLD_SERVERS: &[&str] = &["soulshale", "paper", "vanilla", "divinemc", "pumpkin"];
/// World scenarios where Paper's throttling rules (activation range, spawning) matter: with the
/// row of Soulshale's default profile.
pub(super) const THROTTLED_SERVERS: &[&str] = &[
    "soulshale",
    "soulshale-paper",
    "paper",
    "vanilla",
    "divinemc",
    "pumpkin",
];
pub(super) const PLAYER_SERVERS: &[&str] = &[
    "soulshale",
    "soulshale-paper",
    "soulshale-performance",
    "paper",
    "vanilla",
    "divinemc",
    "pumpkin",
];

/// Servers that are measured but never published (internal comparisons only): `bench publish`
/// and `bench all --publish` drop their results before writing `benchmarks/`.
pub(super) const INTERNAL_SERVERS: &[&str] = &["divinemc"];

/// Column order and display names of the servers.
pub(super) const SERVERS: &[(&str, &str)] = &[
    ("soulshale", "Soulshale"),
    ("soulshale-paper", "Soulshale (paper profile)"),
    ("soulshale-performance", "Soulshale (performance profile)"),
    ("paper", "Paper"),
    ("vanilla", "Vanilla"),
    ("divinemc", "DivineMC"),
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
        "divinemc" => (Target::DivineMc, None),
        "pumpkin" => (Target::Pumpkin, None),
        "velocity" => (Target::Velocity, None),
        "soulshale-proxy" => (Target::SoulshaleProxy, None),
        s => return Err(format!("unknown server {s:?}")),
    })
}
