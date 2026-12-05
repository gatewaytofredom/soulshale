//! The operator subcommands of `soulshale`: `players`, `ping`, `worlds`, `save`, `vanish`,
//! `maintenance`, `restart`, `backup`, `pregen` and `dump`. What changes the server runs on the
//! global owner and answers a moment later; what only reads costs nothing while nobody asks.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use soulshale_command::error::CommandError;
use soulshale_command::{Parsed, Source as _};
use soulshale_game::commands::{CommandId, SoulshaleOp};
use soulshale_protocol::text::style;
use soulshale_protocol::text::{ClickEvent, Component, HoverEvent};

use super::Env;
use super::soulshale_cmd::{arg, count, err, name, not_running, plain, short, t, value, world_arg};
use super::soulshale_debug::{client_short, client_text, ping_value};
use super::source::CommandSource;
use crate::global::Global;
use crate::operator::{maintenance, pregen, restart, vanish};
use crate::player_list::Uuid;
use crate::server::Server;
use crate::world::WorldId;

/// Runs an operator subcommand.
pub(crate) fn run(
    op: SoulshaleOp,
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    env: &mut Env<'_>,
) -> Result<i32, CommandError> {
    let global = env.global;
    match op {
        SoulshaleOp::Players => Ok(players(source, global, page(parsed))),
        SoulshaleOp::Ping => ping(parsed, source, env),
        SoulshaleOp::Worlds => worlds(source, global),
        SoulshaleOp::SaveStatus => save_status(source, global),
        SoulshaleOp::Vanish => vanish_cmd(parsed, source, env),
        SoulshaleOp::Maintenance
        | SoulshaleOp::MaintenanceOn
        | SoulshaleOp::MaintenanceKick
        | SoulshaleOp::MaintenanceOff => maintenance_cmd(op, parsed, source, global),
        SoulshaleOp::Restart | SoulshaleOp::RestartCancel => {
            restart_cmd(op, parsed, source, global)
        }
        SoulshaleOp::BackupNow => backup_now(parsed, source, global),
        SoulshaleOp::BackupStatus | SoulshaleOp::BackupList => {
            backup_cmd(op, page(parsed), source, global)
        }
        SoulshaleOp::PregenStart
        | SoulshaleOp::PregenStatus
        | SoulshaleOp::PregenPause
        | SoulshaleOp::PregenResume
        | SoulshaleOp::PregenCancel => pregen_cmd(op, parsed, source, global),
        SoulshaleOp::Dump => dump(source, global),
        _ => Err(err("unknown", "Unknown subcommand")),
    }
}

/// Runs `task` on the global owner with the source.
fn on_server(
    global: &Global,
    source: &CommandSource,
    task: impl FnOnce(&mut Server, &CommandSource) + Send + 'static,
) -> Result<i32, CommandError> {
    let handle = global.handle.get().ok_or_else(not_running)?;
    let source = source.clone();
    handle.run_global(move |server| task(server, &source));
    Ok(1)
}

fn reply(source: &CommandSource, line: Component) {
    source.send_system(&source.global, line);
}

/// Entries per page of `players` and `backup list`.
const PER_PAGE: usize = 10;

/// The `page` argument, 1 without one.
pub(super) fn page(parsed: &Parsed<CommandId>) -> usize {
    parsed
        .args
        .int("page")
        .and_then(|p| usize::try_from(*p).ok())
        .unwrap_or(1)
}

/// A file name in a line (its full path on hover, a click copies it).
fn file(path: &std::path::Path) -> Component {
    let shown = path.display().to_string();
    let file_name = path
        .file_name()
        .map_or_else(|| shown.clone(), |n| n.to_string_lossy().into_owned());
    style::name(file_name)
        .hover(HoverEvent::ShowText(Component::text(format!(
            "{shown}\nClick to copy the path"
        ))))
        .click(ClickEvent::CopyToClipboard(shown))
}

/// `soulshale players [<page>]`: the players with ping, client and world, by name; a click
/// shows a player's debug.
fn players(source: &CommandSource, global: &Global, page: usize) -> i32 {
    let mut list = global.players.snapshot();
    list.sort_by_key(|p| p.name.to_lowercase());
    // Addresses only for those who may see them in `debug` too.
    let addresses = source.permission_level() >= soulshale_game::commands::level::OWNERS;
    let (entries, page, pages) = style::page(&list, page, PER_PAGE);
    reply(
        source,
        style::header_page(
            t(
                "players",
                "Players online: %s/%s",
                vec![
                    plain(list.len().to_string()),
                    plain(global.players.max_players().to_string()),
                ],
            ),
            page,
            pages,
        ),
    );
    if list.is_empty() {
        reply(
            source,
            style::text(t("players.none", "Nobody is online", vec![])),
        );
    }
    for p in entries {
        let world = global.dimensions.name_or_overworld(p.world);
        let mut hover = format!(
            "{}\n{}\n{}",
            p.uuid,
            client_text(p.bedrock, p.details.as_deref()),
            world
        );
        if addresses {
            let _ = write!(hover, "\n{}", p.ip);
        }
        hover.push_str("\nClick for details");
        let mut line = style::item(style::name(p.name.clone()))
            .append(style::separator())
            .append(ping_value(p.sink.latency_ms()))
            .append(style::separator())
            .append(style::value(client_short(p.bedrock, p.details.as_deref())))
            .append(style::separator())
            .append(style::colored(short(world), style::TEXT));
        if global.players.is_vanished(p.uuid.0) {
            line = line.append(style::colored(" (vanished)", style::DECOR));
        }
        reply(
            source,
            style::run(
                line,
                &format!("/soulshale debug {}", p.name),
                Component::text(hover),
            ),
        );
    }
    if let Some(pager) = style::pager("/soulshale players", page, pages) {
        reply(source, pager);
    }
    i32::try_from(list.len()).unwrap_or(i32::MAX)
}

/// `soulshale ping [<player>]`: the own ping, or another player's with
/// `soulshale.command.ping.others`.
fn ping(
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    env: &mut Env<'_>,
) -> Result<i32, CommandError> {
    let global = env.global;
    let uuid = match parsed.args.selector("player") {
        Some(selector) => {
            let (node, level) = SoulshaleOp::PING_OTHERS;
            let target = super::select::single(env, source, selector)?;
            if target.uuid != source.uuid().unwrap_or(0)
                && !source.meets(&soulshale_command::Requirement {
                    level,
                    permission: Some(node),
                    node_decides: true,
                })
            {
                return Err(err(
                    "ping.others",
                    "You may not see the ping of other players",
                ));
            }
            target.uuid
        }
        None => source
            .uuid()
            .ok_or_else(|| err("ping.player", "Only players have a ping"))?,
    };
    let entry = global
        .players
        .snapshot()
        .into_iter()
        .find(|p| p.uuid == Uuid(uuid))
        .ok_or_else(|| CommandError::new("argument.entity.notfound.player", vec![]))?;
    let ms = entry.sink.latency_ms();
    reply(
        source,
        style::text(t(
            "ping",
            "Ping of %s: %s",
            vec![name(entry.name), arg(ping_value(ms))],
        )),
    );
    Ok(i32::try_from(ms).unwrap_or(i32::MAX))
}

/// What one world tells `worlds` and `save`.
struct WorldFacts {
    id: WorldId,
    dimension: String,
    chunks: usize,
    full_chunks: usize,
    entities: usize,
    players: usize,
    center: (i32, i32),
    save: (usize, Option<usize>, usize),
}

fn world_facts(w: &mut crate::world::ServerWorld) -> WorldFacts {
    let level = w.level();
    WorldFacts {
        id: w.id(),
        dimension: w.dimension().to_owned(),
        chunks: level.chunks.loaded(),
        full_chunks: level.chunks.full(),
        entities: level.entities.store.len(),
        players: level.entities.players.len(),
        center: (
            soulshale_base::math::floor(level.border.center_x()),
            soulshale_base::math::floor(level.border.center_z()),
        ),
        save: level.chunks.save_state(),
    }
}

fn save_text(save: (usize, Option<usize>, usize)) -> String {
    let (changed, round, backlog) = save;
    let mut text = format!("{} changed chunks", style::number(changed as u64));
    if let Some(left) = round {
        let _ = write!(text, ", {} saving", style::number(left as u64));
    }
    if backlog > 0 {
        let _ = write!(
            text,
            ", {} queued",
            crate::diagnostics::bytes(u64::try_from(backlog).unwrap_or(u64::MAX))
        );
    }
    text
}

/// `soulshale worlds`: the loaded worlds; a click teleports to the center of a world.
fn worlds(source: &CommandSource, global: &Global) -> Result<i32, CommandError> {
    on_server(global, source, |server, source| {
        server.gather_worlds(world_facts, {
            let source = source.clone();
            move |facts| {
                let global = Arc::clone(&source.global);
                reply(
                    &source,
                    style::header(t(
                        "worlds",
                        "Worlds: %s",
                        vec![plain(facts.len().to_string())],
                    )),
                );
                for f in facts {
                    let kind = global.dimensions.kind(f.id).unwrap_or("?").to_owned();
                    let (view, simulation) = global.dimensions.distances(f.id).unwrap_or((0, 0));
                    let hover = format!(
                        "{}\nType: {kind}\nFull chunks: {}\nView distance: {view}, simulation \
                         distance: {simulation}\nSaving: {}\nClick to teleport to its center",
                        f.dimension,
                        style::number(f.full_chunks as u64),
                        save_text(f.save)
                    );
                    let line =
                        style::item(style::name(short(&f.dimension))).append(style::text(t(
                            "worlds.entry",
                            ": %s chunks, %s entities, %s players",
                            vec![
                                count(f.chunks as u64),
                                count(f.entities as u64),
                                value(f.players.to_string()),
                            ],
                        )));
                    reply(
                        &source,
                        style::run(
                            line,
                            &format!(
                                "/execute in {} run tp @s {} ~ {}",
                                f.dimension, f.center.0, f.center.1
                            ),
                            Component::text(hover),
                        ),
                    );
                }
            }
        });
    })
}

/// `soulshale save [status]`: what the worlds still have to write.
fn save_status(source: &CommandSource, global: &Global) -> Result<i32, CommandError> {
    on_server(global, source, |server, source| {
        let auto = server
            .global()
            .level
            .auto_save
            .load(std::sync::atomic::Ordering::Relaxed);
        let next = Duration::from_millis(
            u64::try_from(server.ticks_until_autosave().max(0)).unwrap_or(0) * 50,
        );
        reply(source, style::header(t("save", "Save status", vec![])));
        let autosave = t("save.autosave", "Autosave", vec![]);
        reply(
            source,
            if auto {
                style::field(
                    autosave,
                    style::success(Component::text("on")).append(style::text(t(
                        "save.next",
                        ", next round in %s",
                        vec![value(restart::duration_text(next.as_secs()))],
                    ))),
                )
            } else {
                style::hover(
                    style::field(autosave, style::warning(Component::text("off"))),
                    Component::text("/save-on turns it on"),
                )
            },
        );
        server.gather_worlds(world_facts, {
            let source = source.clone();
            move |facts| {
                let mut pending = false;
                for f in &facts {
                    pending |= f.save.1.is_some() || f.save.2 > 0;
                    reply(
                        &source,
                        style::item(style::name(short(&f.dimension)).append(style::colored(
                            format!(": {}", save_text(f.save)),
                            style::TEXT,
                        ))),
                    );
                }
                reply(
                    &source,
                    if pending {
                        style::hover(
                            style::warning(t("save.pending", "Saves are being written", vec![])),
                            Component::text("A stop waits for them"),
                        )
                    } else {
                        style::hover(
                            style::success(t(
                                "save.idle",
                                "Nothing is waiting for the disk",
                                vec![],
                            )),
                            Component::text("Changed chunks are saved by the next round or a stop"),
                        )
                    },
                );
            }
        });
    })
}

/// `soulshale vanish [<player>]`: vanishes the player (itself without an argument) or shows
/// it again; another player needs `soulshale.command.vanish.others`.
fn vanish_cmd(
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    env: &mut Env<'_>,
) -> Result<i32, CommandError> {
    let (uuid, who) = if let Some(selector) = parsed.args.selector("player") {
        let target = super::select::single(env, source, selector)?;
        if target.uuid != source.uuid().unwrap_or(0) && !source.meets(&vanish::others_requirement())
        {
            return Err(err("vanish.others", "You may not vanish other players"));
        }
        (target.uuid, target.name.clone())
    } else {
        let uuid = source
            .uuid()
            .ok_or_else(|| err("vanish.player", "Only players can vanish"))?;
        (uuid, source.display_name().plain())
    };
    on_server(env.global, source, move |server, source| {
        let global = server.global();
        let vanished = !global.players.is_vanished(uuid);
        let line = match vanish::set(global, uuid, vanished) {
            vanish::Outcome::Cancelled => {
                style::error(t("vanish.cancelled", "A plugin prevented it", vec![]))
            }
            _ if vanished => style::success(t("vanish.on", "%s is vanished", vec![name(who)])),
            _ => style::success(t("vanish.off", "%s is visible again", vec![name(who)])),
        };
        reply(source, line);
    })
}

/// `soulshale maintenance [on [<reason>] | kick [<reason>] | off]`.
fn maintenance_cmd(
    op: SoulshaleOp,
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    global: &Global,
) -> Result<i32, CommandError> {
    if op == SoulshaleOp::Maintenance {
        let on = global.operator.maintenance();
        let label = t("maintenance", "Maintenance mode", vec![]);
        reply(source, style::header(label.clone()));
        let (state, button) = match &on {
            Some(_) => (
                style::warning(Component::text("on")),
                style::button(
                    Component::text("Turn off"),
                    Component::text("/soulshale maintenance off"),
                    ClickEvent::SuggestCommand("/soulshale maintenance off".to_owned()),
                ),
            ),
            None => (
                style::success(Component::text("off")),
                style::button(
                    Component::text("Turn on"),
                    Component::text("/soulshale maintenance on [<reason>]"),
                    ClickEvent::SuggestCommand("/soulshale maintenance on ".to_owned()),
                ),
            ),
        };
        reply(
            source,
            style::field(t("maintenance.state", "State", vec![]), state),
        );
        if let Some(reason) = on.filter(|r| !r.is_empty()) {
            reply(
                source,
                style::field(
                    t("maintenance.reason", "Reason", vec![]),
                    style::value(reason),
                ),
            );
        }
        reply(source, button);
        return Ok(i32::from(global.operator.maintenance_on()));
    }
    let reason = (op != SoulshaleOp::MaintenanceOff)
        .then(|| parsed.args.string("reason").cloned().unwrap_or_default());
    let kick = op == SoulshaleOp::MaintenanceKick;
    on_server(global, source, move |server, source| {
        let on = reason.is_some();
        let line = match maintenance::set(server, reason.as_deref(), kick) {
            maintenance::Outcome::Cancelled => {
                style::error(t("maintenance.cancelled", "A plugin prevented it", vec![]))
            }
            maintenance::Outcome::Unchanged if on => style::warning(t(
                "maintenance.already_on",
                "Maintenance mode is already on",
                vec![],
            )),
            maintenance::Outcome::Unchanged => style::warning(t(
                "maintenance.already_off",
                "Maintenance mode is already off",
                vec![],
            )),
            maintenance::Outcome::Changed(kicked) if on && kicked > 0 => style::success(t(
                "maintenance.kicked",
                "Maintenance mode is on, %s players kicked",
                vec![value(kicked.to_string())],
            )),
            maintenance::Outcome::Changed(_) if on => {
                style::success(t("maintenance.enabled", "Maintenance mode is on", vec![]))
            }
            maintenance::Outcome::Changed(_) => {
                style::success(t("maintenance.disabled", "Maintenance mode is off", vec![]))
            }
        };
        reply(source, line);
    })
}

/// `soulshale restart [<seconds> [<reason>]]` and `soulshale restart cancel`.
fn restart_cmd(
    op: SoulshaleOp,
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    global: &Global,
) -> Result<i32, CommandError> {
    if op == SoulshaleOp::RestartCancel {
        return on_server(global, source, |server, source| {
            let line = match restart::cancel(server.global()) {
                Some(_) => {
                    style::success(t("restart.cancelled", "The restart was cancelled", vec![]))
                }
                None => style::error(t("restart.none", "No restart is scheduled", vec![])),
            };
            reply(source, line);
        });
    }
    let seconds = parsed.args.int("seconds").copied();
    let reason = parsed.args.string("reason").cloned().unwrap_or_default();
    on_server(global, source, move |server, source| {
        let seconds = seconds.map_or_else(
            || u64::from(server.config().server.restart.countdown),
            |s| u64::try_from(s).unwrap_or(0),
        );
        let line = if restart::schedule(server.global(), seconds, &reason) {
            style::hover(
                style::success(t(
                    "restart.scheduled",
                    "The server restarts in %s",
                    vec![value(restart::duration_text(seconds))],
                )),
                Component::text(format!(
                    "Exit code: {}",
                    server.config().server.restart.exit_code
                )),
            )
            .append(Component::text(" "))
            .append(style::button(
                Component::text("Cancel"),
                Component::text("/soulshale restart cancel"),
                ClickEvent::RunCommand("/soulshale restart cancel".to_owned()),
            ))
        } else {
            style::error(t(
                "restart.prevented",
                "A plugin prevented the restart",
                vec![],
            ))
        };
        reply(source, line);
    })
}

fn age_text(at: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(at)
        .map_or(0, |d| d.as_secs());
    format!("{} ago", restart::duration_text(secs))
}

/// `soulshale backup [now] [<name>]`: a backup at once; a named one is kept out of the
/// `backup.keep` rotation.
fn backup_now(
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    global: &Global,
) -> Result<i32, CommandError> {
    let label = parsed
        .args
        .string("name")
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty());
    if let Some(label) = &label
        && !soulshale_storage::backup::valid_label(label)
    {
        let rule = t(
            "backup.name",
            "A backup name has 1 to %s letters, digits, - and _",
            vec![plain(soulshale_storage::backup::MAX_LABEL.to_string())],
        );
        return Err(CommandError::new(
            "%s",
            vec![soulshale_command::Arg::Component(Box::new(rule))],
        ));
    }
    on_server(global, source, move |server, source| {
        if label.is_some() && server.backup_running() {
            let line = t(
                "backup.busy",
                "A backup is running; start the named one when it is written",
                vec![],
            );
            reply(source, style::error(line));
            return;
        }
        let waiter = source.clone();
        server
            .global()
            .operator
            .backups
            .wait(Box::new(move |result| backup_result(&waiter, result)));
        let line = if server.backup_running() {
            style::text(t(
                "backup.running",
                "A backup is running; you are told when it is written",
                vec![],
            ))
        } else if server.start_backup(label) {
            style::success(t(
                "backup.started",
                "Backup started; you are told when it is written",
                vec![],
            ))
        } else {
            style::error(t(
                "backup.prevented",
                "A plugin prevented the backup",
                vec![],
            ))
        };
        reply(source, line);
    })
}

/// `soulshale backup status | list [<page>]`.
fn backup_cmd(
    op: SoulshaleOp,
    page: usize,
    source: &CommandSource,
    global: &Global,
) -> Result<i32, CommandError> {
    match op {
        SoulshaleOp::BackupList => on_server(global, source, move |server, source| {
            let rules = &server.config().server.backup;
            let dir = server.global().operator.dir().join(&rules.directory);
            let name = server.config().properties.level_name.clone();
            let source = source.clone();
            // Reading the folder may take a moment on slow disks.
            let spawned = std::thread::Builder::new()
                .name("Backup list".to_owned())
                .spawn(move || backup_list(&source, &dir, &name, page));
            if let Err(e) = spawned {
                log::error!("Cannot list the backups: {e}");
            }
        }),
        _ => on_server(global, source, |server, source| {
            let (running, last) = server.global().operator.backups.status();
            let interval = server.config().server.backup.interval.get();
            reply(source, style::header(t("backup", "Backups", vec![])));
            if let Some(since) = running {
                reply(
                    source,
                    style::field(
                        t("backup.since", "Running since", vec![]),
                        style::value(age_text(since)),
                    ),
                );
            }
            if let Some(last) = last {
                let text = match &last.archive {
                    Ok(path) => file(path).append(style::text(Component::text(format!(
                        " ({}, {:.1} s)",
                        age_text(last.at),
                        last.took.as_secs_f64()
                    )))),
                    Err(e) => style::hover(
                        style::error(Component::text("failed")),
                        Component::text(e.clone()),
                    )
                    .append(style::text(Component::text(format!(
                        " ({})",
                        age_text(last.at)
                    )))),
                };
                reply(source, style::field(t("backup.last", "Last", vec![]), text));
            }
            let auto = match (interval, server.next_backup_in()) {
                (Some(minutes), Some(next)) => style::value(format!(
                    "every {minutes} min, next in {}",
                    restart::duration_text(next.as_secs())
                )),
                _ => style::hover(
                    style::warning(Component::text("off")),
                    Component::text("backup.interval in soulshale.toml"),
                ),
            };
            reply(
                source,
                style::field(t("backup.auto", "Automatic", vec![]), auto),
            );
            reply(
                source,
                style::button(
                    Component::text("Back up now"),
                    Component::text("/soulshale backup [<name>]"),
                    ClickEvent::SuggestCommand("/soulshale backup ".to_owned()),
                )
                .append(Component::text(" "))
                .append(style::button(
                    Component::text("List"),
                    Component::text("/soulshale backup list"),
                    ClickEvent::RunCommand("/soulshale backup list".to_owned()),
                )),
            );
        }),
    }
}

fn backup_result(source: &CommandSource, result: &crate::operator::BackupResult) {
    let line = match &result.archive {
        Ok(path) => style::success(t(
            "backup.done",
            "Backup written: %s (%s)",
            vec![
                arg(file(path)),
                plain(format!("{:.1} s", result.took.as_secs_f64())),
            ],
        )),
        Err(e) => style::error(t(
            "backup.failed",
            "The backup failed: %s",
            vec![plain(e.clone())],
        )),
    };
    reply(source, line);
}

/// The archives of `name` in `dir`, newest first, the page `page`.
fn backup_list(source: &CommandSource, dir: &std::path::Path, name: &str, page: usize) {
    let mut archives: Vec<(String, u64, Option<SystemTime>)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| {
                    let file = e.file_name().to_string_lossy().into_owned();
                    let meta = e.metadata().ok()?;
                    soulshale_storage::backup::archive_parts(&file, name)?;
                    Some((file, meta.len(), meta.modified().ok()))
                })
                .collect()
        })
        .unwrap_or_default();
    archives.sort_by(|a, b| b.0.cmp(&a.0));
    let total: u64 = archives.iter().map(|a| a.1).sum();
    let (entries, page, pages) = style::page(&archives, page, PER_PAGE);
    reply(
        source,
        style::hover(
            style::header_page(
                t(
                    "backup.list",
                    "Backups: %s, %s",
                    vec![
                        plain(archives.len().to_string()),
                        plain(crate::diagnostics::bytes(total)),
                    ],
                ),
                page,
                pages,
            ),
            Component::text(dir.display().to_string()),
        ),
    );
    if archives.is_empty() {
        reply(
            source,
            style::text(t("backup.none", "No backups yet", vec![])),
        );
    }
    for (file_name, size, modified) in entries {
        let age = modified.map(age_text).unwrap_or_default();
        // `world-2026-12-04_22-00-00[-<name>].zip` shows as its time and name; named ones
        // are not deleted by `backup.keep`.
        let (stamp, label) = soulshale_storage::backup::archive_parts(file_name, name)
            .unwrap_or((file_name.as_str(), None));
        let mut entry = style::name(stamp);
        if let Some(label) = label {
            entry = entry.append(Component::text(" ")).append(style::hover(
                style::value(format!("[{label}]")),
                Component::text("Named: kept, not deleted by backup.keep"),
            ));
        }
        let path = dir.join(file_name).display().to_string();
        reply(
            source,
            style::item(
                entry
                    .append(style::separator())
                    .append(style::value(crate::diagnostics::bytes(*size)))
                    .append(style::separator())
                    .append(style::colored(age, style::TEXT)),
            )
            .hover(HoverEvent::ShowText(Component::text(format!(
                "{path}\nClick to copy the path"
            ))))
            .click(ClickEvent::CopyToClipboard(path)),
        );
    }
    if let Some(pager) = style::pager("/soulshale backup list", page, pages) {
        reply(source, pager);
    }
}

/// `soulshale pregen ...`.
fn pregen_cmd(
    op: SoulshaleOp,
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    global: &Global,
) -> Result<i32, CommandError> {
    let world = world_arg(parsed, global)?;
    let jobs = &global.operator.pregen;
    let none = || style::text(t("pregen.none", "No pregeneration is running", vec![]));
    match op {
        SoulshaleOp::PregenStart => pregen_start(parsed, source, global, world),
        SoulshaleOp::PregenPause | SoulshaleOp::PregenResume => {
            let pause = op == SoulshaleOp::PregenPause;
            let n = jobs.set_paused(world, pause);
            jobs.save(global.operator.dir());
            let line = if n == 0 {
                none()
            } else if pause {
                style::success(t(
                    "pregen.paused",
                    "Paused %s pregenerations",
                    vec![value(n.to_string())],
                ))
            } else {
                style::success(t(
                    "pregen.resumed",
                    "Resumed %s pregenerations",
                    vec![value(n.to_string())],
                ))
            };
            reply(source, line);
            Ok(i32::try_from(n).unwrap_or(i32::MAX))
        }
        SoulshaleOp::PregenCancel => {
            let n = jobs.cancel(world);
            let line = if n == 0 {
                none()
            } else {
                style::success(t(
                    "pregen.cancelling",
                    "Cancelling %s pregenerations",
                    vec![value(n.to_string())],
                ))
            };
            reply(source, line);
            Ok(i32::try_from(n).unwrap_or(i32::MAX))
        }
        _ => {
            let list = jobs.list();
            reply(source, style::header(t("pregen", "Pregeneration", vec![])));
            if list.is_empty() {
                reply(source, none());
            }
            for job in &list {
                reply(source, pregen_line(job));
            }
            Ok(i32::try_from(list.len()).unwrap_or(i32::MAX))
        }
    }
}

/// A running pregeneration: world, percent and chunks; rate and time left on hover.
fn pregen_line(job: &pregen::Job) -> Component {
    use std::sync::atomic::Ordering;
    let done = job.done.load(Ordering::Relaxed).min(job.total);
    let permille = done.saturating_mul(1000) / job.total.max(1);
    let mut line = style::item(
        style::name(short(&job.dimension))
            .append(style::colored(": ", style::TEXT))
            .append(style::value(format!(
                "{}.{}%",
                permille / 10,
                permille % 10
            )))
            .append(style::colored(
                format!(
                    " ({}/{} chunks)",
                    style::number(done),
                    style::number(job.total)
                ),
                style::TEXT,
            )),
    );
    if job.paused.load(Ordering::Relaxed) {
        line = line.append(style::colored(" paused", style::WARNING));
    }
    style::hover(line, Component::text(pregen::progress_text(job)))
}

/// `soulshale pregen <world> (<radius> | border) [<center>]`: radius in blocks around the
/// center (the source's position, or the given column); `border` covers the world border.
fn pregen_start(
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    global: &Global,
    world: Option<WorldId>,
) -> Result<i32, CommandError> {
    let world = world.ok_or_else(|| err("pregen.world", "Name a world"))?;
    let center = match parsed.args.coordinates("center") {
        Some(c) => {
            let pos = super::exec::resolve_position(source, c);
            Some((
                soulshale_base::math::floor(pos.x),
                soulshale_base::math::floor(pos.z),
            ))
        }
        None if parsed.args.int("radius").is_some() => Some((
            soulshale_base::math::floor(source.pos.x),
            soulshale_base::math::floor(source.pos.z),
        )),
        None => None,
    };
    let radius = parsed.args.int("radius").copied();
    let source = source.clone();
    global.run_in_world(world, move |w| {
        // The border's square, or the radius in blocks; both to whole chunks.
        let border = &w.level().border;
        let (center, blocks) = match radius {
            Some(r) => (center.unwrap_or((0, 0)), f64::from(r)),
            None => (
                center.unwrap_or((
                    soulshale_base::math::floor(border.center_x()),
                    soulshale_base::math::floor(border.center_z()),
                )),
                border.size() / 2.0,
            ),
        };
        #[allow(
            clippy::cast_possible_truncation,
            reason = "clamped to the largest radius first"
        )]
        let radius = (blocks / 16.0)
            .ceil()
            .clamp(1.0, f64::from(pregen::MAX_RADIUS)) as i32;
        let spec = pregen::Spec {
            world,
            center: (center.0 >> 4, center.1 >> 4),
            radius,
            resume: (0, 0),
            paused: false,
        };
        let global = Arc::clone(&source.global);
        let Some(handle) = global.handle.get() else {
            return;
        };
        handle.run_global(move |server| {
            let line = match pregen::start(server, spec, Some(source.clone())) {
                Ok(job) => style::hover(
                    style::success(t(
                        "pregen.started",
                        "Pregenerating %s chunks of %s",
                        vec![count(job.total), name(short(&job.dimension))],
                    )),
                    Component::text(format!(
                        "Radius {} chunks around chunk {} {}\n/soulshale pregen status shows \
                         the progress",
                        job.radius, job.center.0, job.center.1
                    )),
                ),
                Err(pregen::StartError::Running) => style::error(t(
                    "pregen.running",
                    "This world is being pregenerated already",
                    vec![],
                )),
                Err(pregen::StartError::Cancelled) => style::error(t(
                    "pregen.prevented",
                    "A plugin prevented the pregeneration",
                    vec![],
                )),
            };
            reply(&source, line);
        });
    });
    Ok(1)
}

/// `soulshale dump`: a zip for bug reports in `dumps/`.
fn dump(source: &CommandSource, global: &Global) -> Result<i32, CommandError> {
    on_server(global, source, |server, source| {
        reply(
            source,
            style::text(t("dump.writing", "Writing the dump...", vec![])),
        );
        let source = source.clone();
        crate::operator::dump::create(server, move |result| match result {
            Ok(path) => {
                reply(
                    &source,
                    style::success(t("dump.done", "Dump written: %s", vec![arg(file(&path))])),
                );
                reply(
                    &source,
                    style::warning(t(
                        "dump.check",
                        "Secrets are redacted; check it before sharing",
                        vec![],
                    )),
                );
            }
            Err(e) => reply(
                &source,
                style::error(t("dump.failed", "The dump failed: %s", vec![plain(e)])),
            ),
        });
    })
}
