//! The server-wide side of the plugin API: scoreboard, boss bars, access lists, world time,
//! weather and game rules. Each change works like the Vanilla command that does the same
//! (`/scoreboard`, `/team`, `/bossbar`, `/op`, `/whitelist`, `/ban`, `/time`, `/weather`,
//! `/gamerule`) without its feedback.

use soulshale_abi::{bossbar_prop, status};
use soulshale_game::scoreboard::{COLOR_NAMES, Team};
use soulshale_game::survival::rules::{Rule, RuleType};
use soulshale_plugin_host::{AccessOp, BossBarOp, ScoreReply, ScoreboardOp};

use super::component;
use crate::global::Global;
use crate::player_list::Uuid;

type Result<T> = std::result::Result<T, i32>;

/// Runs a scoreboard operation of ABI 1 ([`super::scoreboard`]).
pub(super) fn scoreboard(global: &Global, op: ScoreboardOp<'_>) -> Result<ScoreReply> {
    use super::scoreboard as board;
    let code = |e: soulshale_plugin_host::v2::Error| e.code;
    Ok(match op {
        ScoreboardOp::AddObjective {
            name,
            criteria,
            display,
        } => board::objective_add(global, name, criteria, component(display))
            .map(|()| ScoreReply::Done)
            .map_err(code)?,
        ScoreboardOp::RemoveObjective { name } => board::objective_remove(global, name)
            .map(|()| ScoreReply::Done)
            .map_err(code)?,
        ScoreboardOp::Display { slot, objective } => {
            board::objective_display(global, slot, objective)
                .map(|()| ScoreReply::Done)
                .map_err(code)?
        }
        ScoreboardOp::GetScore { objective, holder } => {
            ScoreReply::Score(board::score(global, objective, holder).map_err(code)?)
        }
        ScoreboardOp::SetScore {
            objective,
            holder,
            value,
        } => board::score_set(global, objective, holder, value)
            .map(|()| ScoreReply::Done)
            .map_err(code)?,
        ScoreboardOp::ResetScore { objective, holder } => {
            board::score_reset(global, objective, holder)
                .map(|()| ScoreReply::Done)
                .map_err(code)?
        }
        ScoreboardOp::AddTeam { name } => board::team_add(global, name)
            .map(|()| ScoreReply::Done)
            .map_err(code)?,
        ScoreboardOp::RemoveTeam { name } => board::team_remove(global, name)
            .map(|()| ScoreReply::Done)
            .map_err(code)?,
        ScoreboardOp::JoinTeam { team, holder } => board::team_join(global, team, holder)
            .map(|()| ScoreReply::Done)
            .map_err(code)?,
        ScoreboardOp::LeaveTeam { holder } => board::team_leave(global, holder)
            .map(|()| ScoreReply::Done)
            .map_err(code)?,
        ScoreboardOp::ModifyTeam {
            team,
            option,
            value,
        } => board::team_modify(global, team, option, value)
            .map(|()| ScoreReply::Done)
            .map_err(code)?,
        ScoreboardOp::TeamOf { holder } => {
            ScoreReply::Team(board::team_of(global, holder).map_err(code)?)
        }
        ScoreboardOp::Teams => {
            let board = global.systems.scoreboard();
            let names: Vec<&str> = board.teams().map(|t| t.name.as_str()).collect();
            ScoreReply::Json(serde_json::json!(names).to_string())
        }
        ScoreboardOp::TeamInfo { team } => {
            let board = global.systems.scoreboard();
            let team = board.team(team).ok_or(status::NOT_FOUND)?;
            ScoreReply::Json(team_json(team))
        }
    })
}

/// A team as the JSON object of `team_info`, its options under their `/team modify` names.
fn team_json(team: &Team) -> String {
    let color = team
        .color
        .and_then(|c| COLOR_NAMES.get(usize::from(c)).copied())
        .unwrap_or("reset");
    serde_json::json!({
        "name": team.name,
        "displayName": team.display_name.to_json(),
        "prefix": team.prefix.to_json(),
        "suffix": team.suffix.to_json(),
        "color": color,
        "friendlyFire": team.allow_friendly_fire,
        "seeFriendlyInvisibles": team.see_friendly_invisibles,
        "nametagVisibility": team.nametag_visibility.name(),
        "deathMessageVisibility": team.death_message_visibility.name(),
        "collisionRule": team.collision_rule.name(),
        "players": team.players,
    })
    .to_string()
}

/// The custom boss bar keys (`None`) or one boss bar, as the JSON of `bossbar_list` and
/// `bossbar_info`.
pub(super) fn boss_bar_query(global: &Global, key: Option<&str>) -> Result<String> {
    let bars = global.systems.bossbars();
    let Some(key) = key else {
        let keys: Vec<&str> = bars.events().map(|b| b.custom_id.as_str()).collect();
        return Ok(serde_json::json!(keys).to_string());
    };
    let bar = bars.get(key).ok_or(status::NOT_FOUND)?;
    let players: Vec<String> = bar.shown().iter().map(|p| Uuid(*p).to_string()).collect();
    Ok(serde_json::json!({
        "key": bar.custom_id,
        "name": bar.name().to_json(),
        "value": bar.value(),
        "max": bar.max(),
        "color": crate::bossbars::color_id(bar.color()),
        "style": crate::bossbars::overlay_id(bar.overlay()),
        "visible": bar.visible(),
        "players": players,
    })
    .to_string())
}

/// Changes a custom boss bar of ABI 1 and sends the change ([`super::bossbars`]).
pub(super) fn boss_bar(global: &Global, op: BossBarOp<'_>) -> Result<()> {
    use super::bossbars as bars;
    let code = |e: soulshale_plugin_host::v2::Error| e.code;
    match op {
        BossBarOp::Create { key, name } => bars::create(global, key, component(name)),
        BossBarOp::Remove { key } => bars::remove(global, key),
        BossBarOp::Set { key, prop, value } => bars::update(global, key, |bar, out| {
            let invalid = || soulshale_plugin_host::v2::Error::code(status::INVALID_ARGUMENT);
            let int = i32::try_from(value).map_err(|_| invalid())?;
            let index = u8::try_from(value).map_err(|_| invalid());
            match prop {
                bossbar_prop::VALUE if int >= 0 => bar.set_value(int, out),
                bossbar_prop::MAX if int >= 1 => bar.set_max(int, out),
                bossbar_prop::COLOR if value <= 6 => {
                    bar.set_color(crate::bossbars::color_of(index?), out);
                }
                bossbar_prop::STYLE if value <= 4 => {
                    bar.set_overlay(crate::bossbars::overlay_of(index?), out);
                }
                bossbar_prop::VISIBLE => bar.set_visible(value != 0, out),
                _ => return Err(invalid()),
            }
            Ok(())
        }),
        BossBarOp::SetName { key, name } => bars::update(global, key, |bar, out| {
            bar.set_name(component(name), out);
            Ok(())
        }),
        BossBarOp::Player { key, player, show } => bars::show(global, key, player, show),
    }
    .map_err(code)
}

/// Reads or changes an access list of ABI 1 ([`super::server`]).
pub(super) fn access(global: &Global, op: AccessOp<'_>) -> Result<bool> {
    match op.change {
        None => super::server::access_get(global, op.list, op.player, op.name),
        Some((add, why)) => {
            super::server::access_set(global, op.list, op.player, op.name, add, why)
        }
    }
    .map_err(|e| e.code)
}

/// The default clock of a world (`getDefaultClock`).
fn world_clock(global: &Global, world: u32) -> Option<usize> {
    global
        .dimensions
        .default_clock(crate::world::WorldId(u16::try_from(world).ok()?))
}

/// The total ticks of a world's default clock; 0 for a world whose dimension type has none
/// (`Level.getDefaultClockTime`: the Nether, the End).
pub(super) fn world_time(global: &Global, world: u32) -> Option<i64> {
    global
        .dimensions
        .name(crate::world::WorldId(u16::try_from(world).ok()?))?;
    let Some(clock) = world_clock(global, world) else {
        return Some(0);
    };
    Some(
        global
            .level
            .clocks()
            .clocks
            .get(clock)
            .map_or(0, |c| c.total_ticks),
    )
}

/// `/time set` on a world's default clock.
pub(super) fn set_world_time(global: &Global, world: u32, time: i64) -> Result<()> {
    let clock = world_clock(global, world).ok_or(status::NOT_FOUND)?;
    global.level.clocks().set_total_ticks(clock, time);
    crate::commands::clock_changed(global, clock);
    Ok(())
}

/// `/weather`.
pub(super) fn set_weather(global: &Global, weather: u32, duration: i32) -> Result<()> {
    use crate::commands::Weather;
    let kind = match weather {
        soulshale_abi::weather::CLEAR => Weather::Clear,
        soulshale_abi::weather::RAIN => Weather::Rain,
        soulshale_abi::weather::THUNDER => Weather::Thunder,
        _ => return Err(status::INVALID_ARGUMENT),
    };
    crate::commands::set_weather(global, kind, (duration >= 0).then_some(duration));
    Ok(())
}

/// A game rule by its name, with or without the `minecraft:` namespace.
fn rule(name: &str) -> Option<Rule> {
    Rule::by_name(name.strip_prefix("minecraft:").unwrap_or(name))
}

/// `/gamerule <rule>`.
pub(super) fn game_rule(global: &Global, name: &str) -> Option<String> {
    let rule = rule(name)?;
    Some(rule.serialize(global.level.rules().get(rule)))
}

/// `/gamerule <rule> <value>`.
pub(super) fn set_game_rule(global: &Global, name: &str, value: &str) -> Result<()> {
    let rule = rule(name).ok_or(status::NOT_FOUND)?;
    let value = match rule.info().kind {
        RuleType::Bool => match value {
            "true" => 1,
            "false" => 0,
            _ => return Err(status::INVALID_ARGUMENT),
        },
        RuleType::Int { min, max } => value
            .parse::<i32>()
            .ok()
            .filter(|v| (min..=max).contains(v))
            .ok_or(status::INVALID_ARGUMENT)?,
    };
    global.level.rules_mut().set(rule, value);
    crate::commands::on_game_rule_changed(global, rule, value);
    Ok(())
}
