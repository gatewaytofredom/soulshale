//! The operator subcommands of `soulshale`: `players`, `ping`, `worlds`, `save`, `vanish`,
//! `maintenance`, `restart`, `backup`, `pregen` and `dump`. What changes the server runs on the
//! global owner and answers a moment later; what only reads costs nothing while nobody asks.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use soulshale_command::error::CommandError;
use soulshale_command::{Parsed, Source as _};
use soulshale_game::commands::{CommandId, SoulshaleOp};
use soulshale_protocol::text::{ClickEvent, Color, Component, HoverEvent, NamedColor};

use super::Env;
use super::soulshale_cmd::{err, field, header, named, not_running, plain, t, value, world_arg};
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
        SoulshaleOp::Players => Ok(players(source, global)),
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
        SoulshaleOp::BackupStatus | SoulshaleOp::BackupNow | SoulshaleOp::BackupList => {
            backup_cmd(op, source, global)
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

fn green(c: Component) -> Component {
    c.color(Color::Named(NamedColor::Green))
}

fn red(c: Component) -> Component {
    c.color(Color::Named(NamedColor::Red))
}

fn ping_value(ms: u32) -> Component {
    let color = match ms {
        ..150 => NamedColor::Green,
        150..300 => NamedColor::Yellow,
        _ => NamedColor::Red,
    };
    named(format!("{ms} ms"), color)
}

fn short(dimension: &str) -> &str {
    dimension.strip_prefix("minecraft:").unwrap_or(dimension)
}

/// `soulshale players`: every player with ping, client and world; a click shows its debug.
fn players(source: &CommandSource, global: &Global) -> i32 {
    let list = global.players.snapshot();
    // Addresses only for those who may see them in `debug` too.
    let addresses = source.permission_level() >= soulshale_game::commands::level::OWNERS;
    reply(
        source,
        header(t(
            "players",
            "Players online: %s",
            vec![value(list.len().to_string())],
        )),
    );
    for p in &list {
        let world = global.dimensions.name_or_overworld(p.world);
        let client = super::soulshale_cmd::client_text(p.bedrock, p.details.as_deref());
        let mut hover = format!("{}\n{}\n{client}", p.name, p.uuid);
        if addresses {
            let _ = write!(hover, "\n{}", p.ip);
        }
        let mut line = named(format!(" {}", p.name), NamedColor::Yellow)
            .append(named(" · ", NamedColor::DarkGray))
            .append(ping_value(p.sink.latency_ms()))
            .append(named(" · ", NamedColor::DarkGray))
            .append(named(client, NamedColor::Aqua))
            .append(named(" · ", NamedColor::DarkGray))
            .append(named(short(world).to_owned(), NamedColor::Gray));
        if global.players.is_vanished(p.uuid.0) {
            line = line.append(named(" (vanished)", NamedColor::DarkGray));
        }
        reply(
            source,
            line.hover(HoverEvent::ShowText(Component::text(hover)))
                .click(ClickEvent::RunCommand(format!(
                    "/soulshale debug {}",
                    p.name
                ))),
        );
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
        t(
            "ping",
            "Ping of %s: %s",
            vec![plain(entry.name), super::soulshale_cmd::arg(ping_value(ms))],
        )
        .color(Color::Named(NamedColor::Gray)),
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
    let mut text = format!("{changed} changed chunks");
    if let Some(left) = round {
        let _ = write!(text, ", saving ({left} chunks left)");
    }
    if backlog > 0 {
        let _ = write!(
            text,
            ", {} waiting for the disk",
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
                    header(t(
                        "worlds",
                        "Worlds: %s",
                        vec![value(facts.len().to_string())],
                    )),
                );
                for f in facts {
                    let kind = global.dimensions.kind(f.id).unwrap_or("?").to_owned();
                    let (view, simulation) = global.dimensions.distances(f.id).unwrap_or((0, 0));
                    let hover = format!(
                        "{}\nType {kind}\nView distance {view}, simulation distance \
                         {simulation}\n{}\nClick to teleport to its center",
                        f.dimension,
                        save_text(f.save)
                    );
                    let line = named(format!(" {}", short(&f.dimension)), NamedColor::Yellow)
                        .append(named(
                            format!(
                                ": {} chunks ({} full), {} entities, {} players",
                                f.chunks, f.full_chunks, f.entities, f.players
                            ),
                            NamedColor::Gray,
                        ))
                        .hover(HoverEvent::ShowText(Component::text(hover)))
                        .click(ClickEvent::RunCommand(format!(
                            "/execute in {} run tp @s {} ~ {}",
                            f.dimension, f.center.0, f.center.1
                        )));
                    reply(&source, line);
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
        let first = if auto {
            t(
                "save.auto",
                "Autosave: on, next round in %s",
                vec![value(restart::duration_text(next.as_secs()))],
            )
        } else {
            t("save.off", "Autosave: off (save-off)", vec![])
        };
        reply(source, header(first));
        server.gather_worlds(world_facts, {
            let source = source.clone();
            move |facts| {
                let mut pending = false;
                for f in &facts {
                    pending |= f.save.1.is_some() || f.save.2 > 0;
                    reply(
                        &source,
                        named(
                            format!(" {}: {}", short(&f.dimension), save_text(f.save)),
                            NamedColor::Gray,
                        ),
                    );
                }
                reply(
                    &source,
                    if pending {
                        t(
                            "save.pending",
                            "Saves are being written; a stop waits for them",
                            vec![],
                        )
                        .color(Color::Named(NamedColor::Yellow))
                    } else {
                        green(t(
                            "save.idle",
                            "Nothing is being written; changed chunks are saved by the next round or a stop",
                            vec![],
                        ))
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
    let (uuid, name) = if let Some(selector) = parsed.args.selector("player") {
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
                red(t("vanish.cancelled", "A plugin prevented it", vec![]))
            }
            _ if vanished => green(t("vanish.on", "%s is vanished", vec![plain(name)])),
            _ => green(t("vanish.off", "%s is visible again", vec![plain(name)])),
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
        let line = match global.operator.maintenance() {
            Some(reason) if reason.is_empty() => {
                t("maintenance.on", "Maintenance mode: on", vec![])
            }
            Some(reason) => t(
                "maintenance.reason",
                "Maintenance mode: on (%s)",
                vec![plain(reason)],
            ),
            None => t("maintenance.off", "Maintenance mode: off", vec![]),
        };
        reply(source, header(line));
        return Ok(i32::from(global.operator.maintenance_on()));
    }
    let reason = (op != SoulshaleOp::MaintenanceOff)
        .then(|| parsed.args.string("reason").cloned().unwrap_or_default());
    let kick = op == SoulshaleOp::MaintenanceKick;
    on_server(global, source, move |server, source| {
        let on = reason.is_some();
        let line = match maintenance::set(server, reason.as_deref(), kick) {
            maintenance::Outcome::Cancelled => {
                red(t("maintenance.cancelled", "A plugin prevented it", vec![]))
            }
            maintenance::Outcome::Unchanged => t(
                "maintenance.unchanged",
                "Maintenance mode already is so",
                vec![],
            ),
            maintenance::Outcome::Changed(kicked) if on => green(t(
                "maintenance.enabled",
                "Maintenance mode is on; %s players were kicked",
                vec![value(kicked.to_string())],
            )),
            maintenance::Outcome::Changed(_) => {
                green(t("maintenance.disabled", "Maintenance mode is off", vec![]))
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
                Some(_) => green(t("restart.cancelled", "The restart was cancelled", vec![])),
                None => red(t("restart.none", "No restart is scheduled", vec![])),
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
            green(t(
                "restart.scheduled",
                "The server restarts in %s (exit code %s)",
                vec![
                    value(restart::duration_text(seconds)),
                    plain(server.config().server.restart.exit_code.to_string()),
                ],
            ))
        } else {
            red(t(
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

/// `soulshale backup [status | now | list]`.
fn backup_cmd(
    op: SoulshaleOp,
    source: &CommandSource,
    global: &Global,
) -> Result<i32, CommandError> {
    match op {
        SoulshaleOp::BackupNow => on_server(global, source, |server, source| {
            let waiter = source.clone();
            server
                .global()
                .operator
                .backups
                .wait(Box::new(move |result| backup_result(&waiter, result)));
            if server.backup_running() {
                reply(
                    source,
                    t(
                        "backup.running",
                        "A backup is running; you are told when it is written",
                        vec![],
                    ),
                );
            } else if server.start_backup() {
                reply(source, t("backup.started", "Backup started", vec![]));
            } else {
                reply(
                    source,
                    red(t(
                        "backup.prevented",
                        "A plugin prevented the backup",
                        vec![],
                    )),
                );
            }
        }),
        SoulshaleOp::BackupList => on_server(global, source, |server, source| {
            let rules = &server.config().server.backup;
            let dir = server.global().operator.dir().join(&rules.directory);
            let name = server.config().properties.level_name.clone();
            let source = source.clone();
            // Reading the folder may take a moment on slow disks.
            let spawned = std::thread::Builder::new()
                .name("Backup list".to_owned())
                .spawn(move || backup_list(&source, &dir, &name));
            if let Err(e) = spawned {
                log::error!("Cannot list the backups: {e}");
            }
        }),
        _ => on_server(global, source, |server, source| {
            let (running, last) = server.global().operator.backups.status();
            let interval = server.config().server.backup.interval.get();
            reply(source, header(t("backup", "Backups:", vec![])));
            if let Some(since) = running {
                reply(
                    source,
                    field(
                        "backup.since",
                        "Running since: %s",
                        named(age_text(since), NamedColor::Aqua),
                    ),
                );
            }
            if let Some(last) = last {
                let text = match &last.archive {
                    Ok(path) => format!(
                        "{} ({}, {:.1}s)",
                        path.display(),
                        age_text(last.at),
                        last.took.as_secs_f64()
                    ),
                    Err(e) => format!("failed: {e} ({})", age_text(last.at)),
                };
                reply(
                    source,
                    field("backup.last", "Last: %s", named(text, NamedColor::Aqua)),
                );
            }
            let auto = match (interval, server.next_backup_in()) {
                (Some(minutes), Some(next)) => format!(
                    "every {minutes} minutes, next in {}",
                    restart::duration_text(next.as_secs())
                ),
                _ => "off (backup.interval)".to_owned(),
            };
            reply(
                source,
                field(
                    "backup.auto",
                    "Automatic: %s",
                    named(auto, NamedColor::Aqua),
                ),
            );
        }),
    }
}

fn backup_result(source: &CommandSource, result: &crate::operator::BackupResult) {
    let line = match &result.archive {
        Ok(path) => green(t(
            "backup.done",
            "Backup written: %s (%s)",
            vec![
                super::soulshale_cmd::arg(
                    named(path.display().to_string(), NamedColor::Aqua)
                        .click(ClickEvent::CopyToClipboard(path.display().to_string())),
                ),
                plain(format!("{:.1}s", result.took.as_secs_f64())),
            ],
        )),
        Err(e) => red(t(
            "backup.failed",
            "The backup failed: %s",
            vec![plain(e.clone())],
        )),
    };
    reply(source, line);
}

/// The archives of `name` in `dir`, newest first.
fn backup_list(source: &CommandSource, dir: &std::path::Path, name: &str) {
    let prefix = format!("{name}-");
    let mut archives: Vec<(String, u64, Option<SystemTime>)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| {
                    let file = e.file_name().to_string_lossy().into_owned();
                    let meta = e.metadata().ok()?;
                    (file.starts_with(&prefix)
                        && std::path::Path::new(&file)
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("zip")))
                    .then(|| (file, meta.len(), meta.modified().ok()))
                })
                .collect()
        })
        .unwrap_or_default();
    archives.sort_by(|a, b| b.0.cmp(&a.0));
    let total: u64 = archives.iter().map(|a| a.1).sum();
    reply(
        source,
        header(t(
            "backup.list",
            "Backups in %s: %s (%s)",
            vec![
                plain(dir.display().to_string()),
                value(archives.len().to_string()),
                plain(crate::diagnostics::bytes(total)),
            ],
        )),
    );
    for (file, size, modified) in archives {
        let age = modified.map(age_text).unwrap_or_default();
        reply(
            source,
            named(format!(" {file}"), NamedColor::Yellow).append(named(
                format!(" · {} · {age}", crate::diagnostics::bytes(size)),
                NamedColor::Gray,
            )),
        );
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
    match op {
        SoulshaleOp::PregenStart => pregen_start(parsed, source, global, world),
        SoulshaleOp::PregenPause | SoulshaleOp::PregenResume => {
            let pause = op == SoulshaleOp::PregenPause;
            let n = jobs.set_paused(world, pause);
            jobs.save(global.operator.dir());
            let line = if pause {
                t(
                    "pregen.paused",
                    "Paused %s pregenerations",
                    vec![value(n.to_string())],
                )
            } else {
                t(
                    "pregen.resumed",
                    "Resumed %s pregenerations",
                    vec![value(n.to_string())],
                )
            };
            reply(source, line);
            Ok(i32::try_from(n).unwrap_or(i32::MAX))
        }
        SoulshaleOp::PregenCancel => {
            let n = jobs.cancel(world);
            reply(
                source,
                t(
                    "pregen.cancelling",
                    "Cancelling %s pregenerations",
                    vec![value(n.to_string())],
                ),
            );
            Ok(i32::try_from(n).unwrap_or(i32::MAX))
        }
        _ => {
            let list = jobs.list();
            if list.is_empty() {
                reply(
                    source,
                    t("pregen.none", "No pregeneration is running", vec![]),
                );
            }
            for job in &list {
                reply(source, named(pregen::progress_text(job), NamedColor::Gray));
            }
            Ok(i32::try_from(list.len()).unwrap_or(i32::MAX))
        }
    }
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
                Ok(job) => green(t(
                    "pregen.started",
                    "Pregenerating %s chunks of %s (radius %s chunks around chunk %s %s)",
                    vec![
                        value(job.total.to_string()),
                        plain(job.dimension.clone()),
                        plain(job.radius.to_string()),
                        plain(job.center.0.to_string()),
                        plain(job.center.1.to_string()),
                    ],
                )),
                Err(pregen::StartError::Running) => red(t(
                    "pregen.running",
                    "This world is being pregenerated already",
                    vec![],
                )),
                Err(pregen::StartError::Cancelled) => red(t(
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
        reply(source, t("dump.writing", "Writing the dump...", vec![]));
        let source = source.clone();
        crate::operator::dump::create(server, move |result| {
            let line = match result {
                Ok(path) => {
                    let shown = path.display().to_string();
                    green(t(
                        "dump.done",
                        "Dump written: %s (passwords and secrets are redacted; check it before sharing)",
                        vec![super::soulshale_cmd::arg(
                            named(shown.clone(), NamedColor::Aqua)
                                .click(ClickEvent::CopyToClipboard(shown)),
                        )],
                    ))
                }
                Err(e) => red(t("dump.failed", "The dump failed: %s", vec![plain(e)])),
            };
            reply(&source, line);
        });
    })
}
