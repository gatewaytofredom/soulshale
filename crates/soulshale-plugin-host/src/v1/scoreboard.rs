//! The ABI 1 functions of server-wide state: the scoreboard, teams, boss bars, server statistics, the MOTD and the access lists.

#[allow(
    clippy::wildcard_imports,
    reason = "the helpers and imports of the ABI 1 adapter"
)]
use super::*;

pub(super) unsafe extern "C" fn objective_add(
    id: abi::PluginId,
    name: abi::Str,
    criteria: abi::Str,
    display: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (
            name_arg(name),
            name_arg(criteria),
            text_arg(display, format),
        ) {
            (Ok(name), Ok(criteria), Ok(display)) => v2_done(ScoreboardGlobal::objective_add(
                server, caller, name, criteria, display,
            )),
            _ => status::INVALID_ARGUMENT,
        }
    })
}

pub(super) unsafe extern "C" fn objective_remove(id: abi::PluginId, name: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match name_arg(name) {
        Ok(name) => v2_done(ScoreboardGlobal::objective_remove(server, caller, name)),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn objective_display(
    id: abi::PluginId,
    slot: u32,
    name: abi::Str,
) -> Status {
    on_server_v2(id, |server, caller| match arg(name) {
        Ok(name) => v2_done(ScoreboardGlobal::objective_display(
            server, caller, slot, name,
        )),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn score_get(
    id: abi::PluginId,
    objective: abi::Str,
    holder: abi::Str,
    out: *mut i32,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (name_arg(objective), name_arg(holder)) {
            (Ok(objective), Ok(holder)) => {
                match ScoreboardGlobal::score(server, caller, objective, holder) {
                    Ok(v) => write(out, v),
                    Err(e) => e.code,
                }
            }
            _ => status::INVALID_ARGUMENT,
        }
    })
}

pub(super) unsafe extern "C" fn score_set(
    id: abi::PluginId,
    objective: abi::Str,
    holder: abi::Str,
    value: i32,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (name_arg(objective), name_arg(holder)) {
            (Ok(objective), Ok(holder)) => v2_done(ScoreboardGlobal::score_set(
                server, caller, objective, holder, value,
            )),
            _ => status::INVALID_ARGUMENT,
        }
    })
}

pub(super) unsafe extern "C" fn score_reset(
    id: abi::PluginId,
    objective: abi::Str,
    holder: abi::Str,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (arg(objective), name_arg(holder)) {
            (Ok(objective), Ok(holder)) => v2_done(ScoreboardGlobal::score_reset(
                server, caller, objective, holder,
            )),
            _ => status::INVALID_ARGUMENT,
        }
    })
}

pub(super) unsafe extern "C" fn team_add(id: abi::PluginId, name: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match name_arg(name) {
        Ok(name) => v2_done(ScoreboardGlobal::team_add(server, caller, name)),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn team_remove(id: abi::PluginId, name: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match name_arg(name) {
        Ok(name) => v2_done(ScoreboardGlobal::team_remove(server, caller, name)),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn team_join(
    id: abi::PluginId,
    team: abi::Str,
    holder: abi::Str,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (name_arg(team), name_arg(holder)) {
            (Ok(team), Ok(holder)) => {
                v2_done(ScoreboardGlobal::team_join(server, caller, team, holder))
            }
            _ => status::INVALID_ARGUMENT,
        }
    })
}

pub(super) unsafe extern "C" fn team_leave(id: abi::PluginId, holder: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match name_arg(holder) {
        Ok(holder) => v2_done(ScoreboardGlobal::team_leave(server, caller, holder)),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn team_modify(
    id: abi::PluginId,
    team: abi::Str,
    option: abi::Str,
    value: abi::Str,
) -> Status {
    const OPTIONS: [&str; 9] = [
        "displayName",
        "color",
        "prefix",
        "suffix",
        "friendlyFire",
        "seeFriendlyInvisibles",
        "nametagVisibility",
        "deathMessageVisibility",
        "collisionRule",
    ];
    on_server_v2(id, |server, caller| {
        let (Ok(team), Ok(option), Ok(value)) = (name_arg(team), name_arg(option), arg(value))
        else {
            return status::INVALID_ARGUMENT;
        };
        match OPTIONS
            .iter()
            .position(|o| *o == option)
            .and_then(|i| u32::try_from(i).ok())
        {
            Some(option) => v2_done(ScoreboardGlobal::team_set(
                server, caller, team, option, value,
            )),
            None => status::INVALID_ARGUMENT,
        }
    })
}

pub(super) unsafe extern "C" fn team_of(
    id: abi::PluginId,
    holder: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    on_server_v2(id, |server, caller| match name_arg(holder) {
        Ok(holder) => match ScoreboardGlobal::team_of(server, caller, holder) {
            Ok(team) => write_str(out, &team),
            Err(e) => e.code,
        },
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn team_list(id: abi::PluginId, out: *mut abi::StrBuf) -> Status {
    on_server_v2(id, |server, caller| {
        let mut names = Vec::new();
        let listed = ScoreboardGlobal::teams(server, caller, &mut |t| {
            // SAFETY: the server's strings are valid during the call.
            names.push(unsafe { str(*t) }.to_owned());
        });
        match listed {
            Ok(()) => write_str(out, &serde_json::json!(names).to_string()),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn team_info(
    id: abi::PluginId,
    team: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    on_server_v2(id, |server, caller| {
        let team = match name_arg(team) {
            Ok(team) => team,
            Err(s) => return s,
        };
        let mut json = String::new();
        let found = ScoreboardGlobal::team(server, caller, team, &mut |t| {
            // SAFETY: the server's strings and lists are valid during the call.
            let s = |s: abi::Str| unsafe { str(s) };
            let text = |t: abi::Str| {
                serde_json::from_str(s(t)).unwrap_or_else(|_| serde_json::Value::from(s(t)))
            };
            // SAFETY: as above.
            let members: Vec<&str> = unsafe { crate::v2::generate::items_arg(t.members) }
                .iter()
                .map(|m| s(*m))
                .collect();
            json = serde_json::json!({
                "name": s(t.name),
                "displayName": text(t.display_name),
                "prefix": text(t.prefix),
                "suffix": text(t.suffix),
                "color": s(t.color),
                "friendlyFire": t.friendly_fire != 0,
                "seeFriendlyInvisibles": t.see_friendly_invisibles != 0,
                "nametagVisibility": s(t.nametag_visibility),
                "deathMessageVisibility": s(t.death_message_visibility),
                "collisionRule": s(t.collision_rule),
                "players": members,
            })
            .to_string();
        });
        match found {
            Ok(()) => write_str(out, &json),
            Err(e) => e.code,
        }
    })
}

/// Runs a boss bar function of the ABI 2 side with the plugin's full key.
pub(super) fn boss_bar(
    id: abi::PluginId,
    key: abi::Str,
    f: impl FnOnce(&dyn crate::v2::Server, &crate::v2::Caller<'_>, &str) -> Status,
) -> Status {
    with(id, |inner, plugin| match key_arg(plugin, key) {
        Ok(key) => f(server!(inner).api(), &crate::v2::Caller::new(plugin), &key),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn bossbar_create(
    id: abi::PluginId,
    key: abi::Str,
    name: abi::Str,
    format: u32,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        match text_arg(name, format) {
            Ok(name) => v2_done(BossBarsGlobal::create(server, caller, key, name)),
            Err(s) => s,
        }
    })
}

pub(super) unsafe extern "C" fn bossbar_remove(id: abi::PluginId, key: abi::Str) -> Status {
    boss_bar(id, key, |server, caller, key| {
        v2_done(BossBarsGlobal::remove(server, caller, key))
    })
}

pub(super) unsafe extern "C" fn bossbar_set(
    id: abi::PluginId,
    key: abi::Str,
    prop: u32,
    value: i64,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        let mut state = match BossBarsGlobal::get(server, caller, key) {
            Ok(state) => state,
            Err(e) => return e.code,
        };
        let Ok(int) = i32::try_from(value) else {
            return status::INVALID_ARGUMENT;
        };
        let index = u32::try_from(value).unwrap_or(u32::MAX);
        match prop {
            abi::bossbar_prop::VALUE => state.value = int,
            abi::bossbar_prop::MAX => state.max = int,
            abi::bossbar_prop::COLOR => state.color = index,
            abi::bossbar_prop::STYLE => state.style = index,
            abi::bossbar_prop::VISIBLE => state.visible = u32::from(value != 0),
            _ => return status::INVALID_ARGUMENT,
        }
        v2_done(BossBarsGlobal::set(server, caller, key, &state))
    })
}

pub(super) unsafe extern "C" fn bossbar_set_name(
    id: abi::PluginId,
    key: abi::Str,
    name: abi::Str,
    format: u32,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        match text_arg(name, format) {
            Ok(name) => v2_done(BossBarsGlobal::set_name(server, caller, key, name)),
            Err(s) => s,
        }
    })
}

pub(super) unsafe extern "C" fn bossbar_player(
    id: abi::PluginId,
    key: abi::Str,
    player: abi::Uuid,
    show: u32,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        v2_done(BossBarsGlobal::show(server, caller, key, player, show != 0))
    })
}

pub(super) unsafe extern "C" fn bossbar_list(id: abi::PluginId, out: *mut abi::StrBuf) -> Status {
    on_server_v2(id, |server, caller| {
        let mut keys = Vec::new();
        let listed = BossBarsGlobal::list(server, caller, &mut |k| {
            // SAFETY: the server's strings are valid during the call.
            keys.push(unsafe { str(*k) }.to_owned());
        });
        match listed {
            Ok(()) => write_str(out, &serde_json::json!(keys).to_string()),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn bossbar_info(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        let mut json = String::new();
        let found = BossBarsGlobal::info(server, caller, key, &mut |b| {
            // SAFETY: the server's strings and lists are valid during the call.
            let s = |s: abi::Str| unsafe { str(s) };
            // SAFETY: as above.
            let players: Vec<String> = unsafe { crate::v2::generate::items_arg(b.players) }
                .iter()
                .map(|p| {
                    let v = p.to_u128();
                    format!(
                        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
                        v >> 96,
                        (v >> 80) & 0xffff,
                        (v >> 64) & 0xffff,
                        (v >> 48) & 0xffff,
                        v & 0xffff_ffff_ffff
                    )
                })
                .collect();
            json = serde_json::json!({
                "key": s(b.key),
                "name": serde_json::from_str::<serde_json::Value>(s(b.name))
                    .unwrap_or_else(|_| serde_json::Value::from(s(b.name))),
                "value": b.state.value,
                "max": b.state.max,
                "color": b.state.color,
                "style": b.state.style,
                "visible": b.state.visible != 0,
                "players": players,
            })
            .to_string();
        });
        match found {
            Ok(()) => write_str(out, &json),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn server_stats(
    id: abi::PluginId,
    out: *mut abi::ServerStats,
) -> Status {
    on_server_v2(id, |server, caller| {
        match ServerGlobal::stats(server, caller) {
            Ok(stats) => write(
                out,
                abi::ServerStats {
                    size: abi::size_of::<abi::ServerStats>(),
                    tick: stats.tick,
                    mspt: stats.mspt,
                    tps: stats.tps,
                    tick_rate: stats.tick_rate,
                    online: stats.online,
                    max_players: stats.max_players,
                },
            ),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn server_set_motd(
    id: abi::PluginId,
    motd: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text_arg(motd, format) {
        Ok(motd) => v2_done(ServerGlobal::set_motd(server, caller, motd)),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn access_set(
    id: abi::PluginId,
    list: u32,
    player: abi::Uuid,
    name: abi::Str,
    add: u32,
    reason: abi::Str,
) -> Status {
    on_server_v2(id, |server, caller| {
        let entry = abi::v2::server::AccessEntry {
            size: abi::size_of::<abi::v2::server::AccessEntry>(),
            list,
            player,
            name,
            reason,
        };
        v2_done(ServerGlobal::access_set(server, caller, &entry, add != 0))
    })
}

pub(super) unsafe extern "C" fn access_get(
    id: abi::PluginId,
    list: u32,
    player: abi::Uuid,
    name: abi::Str,
    out: *mut u32,
) -> Status {
    on_server_v2(id, |server, caller| match arg(name) {
        Ok(name) => match ServerGlobal::access_get(server, caller, list, player, name) {
            Ok(on) => write(out, u32::from(on)),
            Err(e) => e.code,
        },
        Err(s) => s,
    })
}
