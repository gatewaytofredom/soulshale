//! `soulshale plugins` (#568): the plugins with their state and version, and the manager of
//! the plugins a plugin hosts (the Paper/Spigot layer's Java plugins): `reload` loads all of
//! them anew while players stay online, `reload <plugin>`, `enable`, `disable` and `load
//! <file>` act on one. The hosting plugin does the single operations and answers the sender
//! itself; reloading all restarts it (`PluginHost::restart`).

use soulshale_command::Arg as ErrArg;
use soulshale_command::Parsed;
use soulshale_command::error::CommandError;
use soulshale_game::commands::{CommandId, SoulshaleOp};
use soulshale_plugin_host::{PluginEntry, RestartDone, manager_op};
use soulshale_protocol::text::{Arg, ClickEvent, Color, Component, NamedColor};

use super::source::CommandSource;
use crate::global::Global;
use crate::server::Server;

/// Answers a reload of all hosted plugins once it ended.
pub(crate) type Reply = Box<dyn FnOnce(&Global, Vec<Component>) + Send>;

/// A text of these commands: key `soulshale.command.plugins.<key>`, English fallback.
fn t(key: &str, fallback: &str, args: Vec<Arg>) -> Component {
    Component::translatable_args(format!("soulshale.command.plugins.{key}"), args)
        .fallback(fallback)
}

fn colored(c: Component, color: NamedColor) -> Component {
    c.color(Color::Named(color))
}

fn value(text: impl Into<String>) -> Arg {
    Arg::Component(Box::new(colored(Component::text(text), NamedColor::Aqua)))
}

fn err(key: &str, fallback: &str, args: Vec<Arg>) -> CommandError {
    CommandError::new(
        "%s",
        vec![ErrArg::Component(Box::new(t(key, fallback, args)))],
    )
}

/// Runs a `soulshale plugins` subcommand.
pub(crate) fn run(
    op: SoulshaleOp,
    parsed: &Parsed<CommandId>,
    source: &CommandSource,
    global: &Global,
) -> Result<i32, CommandError> {
    let name = |arg: &str| parsed.args.string(arg).map(|s| s.trim().to_owned());
    let (code, target) = match op {
        SoulshaleOp::Plugins => return Ok(list(source, global)),
        SoulshaleOp::PluginsReload => match name("plugin") {
            Some(plugin) => (manager_op::RELOAD, plugin),
            None => return reload_all(source, global),
        },
        SoulshaleOp::PluginsEnable => (manager_op::ENABLE, name("plugin").unwrap_or_default()),
        SoulshaleOp::PluginsDisable => (manager_op::DISABLE, name("plugin").unwrap_or_default()),
        _ => (manager_op::LOAD, name("file").unwrap_or_default()),
    };
    global
        .plugins
        .manage(code, &target, &source.plugin_sender())
        .map_err(|e| {
            err(
                "unavailable",
                "The plugins cannot be managed now: %s",
                vec![Arg::String(e)],
            )
        })?;
    Ok(1)
}

/// `soulshale plugins [list]`: a line per plugin, native ones first, then the hosted ones by
/// group; enabled ones green, the others red.
fn list(source: &CommandSource, global: &Global) -> i32 {
    let entries = global.plugins.list();
    for line in list_lines(&entries, global.plugins.plugin_manager().is_some()) {
        source.send_system(global, line);
    }
    i32::try_from(entries.len()).unwrap_or(i32::MAX)
}

fn list_lines(entries: &[PluginEntry], managed: bool) -> Vec<Component> {
    let mut sorted: Vec<&PluginEntry> = entries.iter().collect();
    sorted.sort_by_key(|e| (e.group.clone(), e.name.to_lowercase()));
    let mut lines = vec![colored(
        t(
            "list",
            "Plugins (%s):",
            vec![value(entries.len().to_string())],
        ),
        NamedColor::Gold,
    )];
    for entry in sorted {
        let (state, color) = if entry.enabled {
            (t("enabled", "enabled", vec![]), NamedColor::Green)
        } else {
            (t("disabled", "disabled", vec![]), NamedColor::Red)
        };
        lines.push(
            Component::text(" - ")
                .append(colored(Component::text(entry.name.clone()), color))
                .append(colored(
                    Component::text(format!(" {} ", entry.version)),
                    NamedColor::Gray,
                ))
                .append(colored(state, color))
                .append(colored(
                    Component::text(format!(
                        " ({})",
                        entry.group.as_deref().unwrap_or("Soulshale")
                    )),
                    NamedColor::DarkGray,
                )),
        );
    }
    if managed {
        let command = "/soulshale plugins reload";
        lines.push(colored(
            t(
                "hint",
                "%s loads all Java plugins anew; enable, disable, reload or load one with /soulshale plugins <action> <plugin>",
                vec![Arg::Component(Box::new(
                    colored(Component::text(command), NamedColor::Aqua)
                        .click(ClickEvent::SuggestCommand(command.to_owned())),
                ))],
            ),
            NamedColor::Gray,
        ));
    }
    lines
}

/// `soulshale plugins reload`: restarts the hosting plugin on the server thread; the summary
/// follows when it is enabled again.
fn reload_all(source: &CommandSource, global: &Global) -> Result<i32, CommandError> {
    if global.plugins.plugin_manager().is_none() {
        return Err(err(
            "none",
            "No installed plugin hosts plugins that can be reloaded",
            vec![],
        ));
    }
    let handle = global
        .handle
        .get()
        .ok_or_else(|| err("not_running", "The server is not running", vec![]))?;
    let source = source.clone();
    handle.run_global(move |server: &mut Server| {
        source.send_system(
            &source.global,
            colored(
                t("reloading", "Reloading all Java plugins...", vec![]),
                NamedColor::Gray,
            ),
        );
        let to = source.clone();
        let reply: Reply = Box::new(move |global, lines| {
            for line in lines {
                to.send_system(global, line);
            }
        });
        if let Err(e) = server.reload_hosted_plugins(reply, source.uuid().is_some()) {
            source.send_failure(
                &source.global,
                t(
                    "reload_failed",
                    "Reloading the plugins failed: %s",
                    vec![Arg::String(e)],
                ),
            );
        }
    });
    Ok(1)
}

/// The summary of a finished reload: how many hosted plugins run, which do not, the time.
pub(crate) fn reload_summary(done: &RestartDone, entries: &[PluginEntry]) -> Vec<Component> {
    let seconds = format!("{:.1}", done.elapsed.as_secs_f64());
    if let Err(e) = &done.result {
        return vec![colored(
            t(
                "reload_broken",
                "Reloading the Java plugins failed after %s s: %s. They stay off until the next reload or restart; see the server log",
                vec![value(seconds), Arg::String(e.clone())],
            ),
            NamedColor::Red,
        )];
    }
    let hosted: Vec<&PluginEntry> = entries.iter().filter(|e| e.group.is_some()).collect();
    let off: Vec<&str> = hosted
        .iter()
        .filter(|e| !e.enabled)
        .map(|e| e.name.as_str())
        .collect();
    let mut lines = vec![colored(
        t(
            "reloaded",
            "Reloaded %s Java plugins in %s s",
            vec![
                value((hosted.len() - off.len()).to_string()),
                value(seconds),
            ],
        ),
        NamedColor::Green,
    )];
    if !off.is_empty() {
        lines.push(colored(
            t(
                "reloaded_off",
                "Not running: %s (disabled or failed; see the server log)",
                vec![Arg::String(off.join(", "))],
            ),
            NamedColor::Red,
        ));
    }
    lines
}

/// Jar files in the plugins folder, for the tab completion of `soulshale plugins load`.
pub(crate) fn files(global: &Global) -> Vec<String> {
    let Ok(dir) = std::fs::read_dir(global.plugins.dir()) else {
        return Vec::new();
    };
    let mut names: Vec<String> = dir
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            std::path::Path::new(n)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("jar"))
        })
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn entry(name: &str, group: Option<&str>, enabled: bool) -> PluginEntry {
        PluginEntry {
            group: group.map(str::to_owned),
            name: name.into(),
            version: "1.0".into(),
            description: String::new(),
            authors: Vec::new(),
            website: String::new(),
            enabled,
            reason: String::new(),
        }
    }

    fn english(c: &Component) -> String {
        c.to_string_in(&|_| None)
    }

    #[test]
    fn reload_summary_counts_the_hosted_plugins_and_names_the_ones_off() {
        let entries = [
            entry("soulshale-jvm", None, true),
            entry("LuckPerms", Some("Bukkit"), true),
            entry("Broken", Some("Paper"), false),
        ];
        let done = RestartDone {
            plugin: "soulshale-jvm".into(),
            result: Ok(()),
            elapsed: Duration::from_millis(2340),
        };
        let lines: Vec<String> = reload_summary(&done, &entries)
            .iter()
            .map(english)
            .collect();
        assert_eq!(
            lines,
            [
                "Reloaded 1 Java plugins in 2.3 s",
                "Not running: Broken (disabled or failed; see the server log)",
            ]
        );
    }
}
