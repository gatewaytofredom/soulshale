//! `/world` and `/lobby`.

use std::sync::Arc;

use soulshale_protocol::text::{ClickEvent, Color, Component, HoverEvent, NamedColor};
use soulshale_protocol::types::Uuid;

use super::store::{Friend, World};
use super::{Worlds, copy_tree, now_secs, server_name};
use crate::{Control, Shared};

/// The answer to a command.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// A chat line.
    Reply(Box<Component>),
    /// Connect to this server (a world or the lobby).
    Go(Arc<str>),
}

/// Who runs the command.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Me<'a> {
    pub(crate) id: Uuid,
    pub(crate) name: &'a str,
    /// The server the player is on.
    pub(crate) server: Option<&'a str>,
}

const DIFFICULTIES: [&str; 4] = ["peaceful", "easy", "normal", "hard"];

/// Subcommands of `/world`, for tab completion.
pub(crate) const SUBCOMMANDS: [&str; 7] = [
    "join",
    "invite",
    "uninvite",
    "list",
    "difficulty",
    "help",
    "home",
];

fn red(text: impl Into<String>) -> Outcome {
    Outcome::Reply(Box::new(
        Component::text(text).color(Color::Named(NamedColor::Red)),
    ))
}

fn yellow(text: impl Into<String>) -> Outcome {
    Outcome::Reply(Box::new(
        Component::text(text).color(Color::Named(NamedColor::Yellow)),
    ))
}

const HELP: &str = "Your own world:\n\
    /world - go to your world (created on first use)\n\
    /world invite <player> - let a friend join your world\n\
    /world uninvite <player> - take an invite back\n\
    /world join <player> - join the world of a friend who invited you\n\
    /world list - your world, your friends and the worlds you may join\n\
    /world difficulty <peaceful|easy|normal|hard> - change your world's difficulty\n\
    /lobby - back to the lobby";

/// Runs `/lobby` (`world` false) or `/world <args>`.
pub(crate) fn run(
    shared: &Shared,
    worlds: &Worlds,
    me: Me<'_>,
    world: bool,
    args: &[&str],
) -> Outcome {
    if !world {
        return match worlds.lobby(shared) {
            Some(l) if me.server == Some(l.as_str()) => red("You are already in the lobby."),
            Some(l) => Outcome::Go(Arc::from(l.as_str())),
            None => red("There is no lobby."),
        };
    }
    match args {
        [] | ["home"] => worlds.home(me),
        ["join", owner] => worlds.join(me, owner),
        ["invite", friend] => worlds.invite(shared, me, friend),
        ["uninvite", friend] => worlds.uninvite(shared, me, friend),
        ["list"] => worlds.list(shared, me),
        ["difficulty", level] => worlds.difficulty(shared, me, level),
        _ => yellow(HELP),
    }
}

/// Whether `name` can be a player name (Java names, Bedrock names with their prefix).
fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

impl Worlds {
    /// `/world`: the player's own world, created on first use.
    pub(super) fn home(&self, me: Me<'_>) -> Outcome {
        let name = server_name(me.id);
        if me.server == Some(name.as_str()) {
            return red("You are already in your world.");
        }
        let mut state = self.lock();
        if let Some(w) = state.worlds.iter_mut().find(|w| w.owner == me.id) {
            if w.owner_name != me.name {
                me.name.clone_into(&mut w.owner_name);
                self.save(&mut state);
            }
            return Outcome::Go(Arc::from(name));
        }
        if state.worlds.len() >= self.settings.max_worlds {
            return red("No more worlds can be created right now. Please ask the server team.");
        }
        let dir = self.world_dir(me.id);
        if !dir.exists() {
            let made = match &self.template {
                Some(t) => copy_tree(t, &dir),
                None => std::fs::create_dir_all(&dir),
            };
            if let Err(e) = made {
                log::warn!("Cannot create the world folder {}: {e}", dir.display());
                // A half-copied folder would be taken as the world next time.
                let _ = std::fs::remove_dir_all(&dir);
                return red("Your world could not be created. Please try again later.");
            }
        }
        let now = now_secs();
        state.worlds.push(World {
            owner: me.id,
            owner_name: me.name.to_owned(),
            created: now,
            last_used: now,
            difficulty: String::new(),
            port: None,
            invited: Vec::new(),
        });
        self.save(&mut state);
        log::info!("Created the world of {}", me.name);
        Outcome::Go(Arc::from(name))
    }

    /// `/world join <owner>`.
    pub(super) fn join(&self, me: Me<'_>, owner: &str) -> Outcome {
        let mut state = self.lock();
        let Some(world) = state
            .worlds
            .iter_mut()
            .find(|w| w.owner_name.eq_ignore_ascii_case(owner))
        else {
            return red(format!("{owner} has no world."));
        };
        let name = server_name(world.owner);
        if me.server == Some(name.as_str()) {
            return red("You are already in this world.");
        }
        if world.owner != me.id {
            let Some(friend) = world.invited.iter_mut().find(|f| f.is(me.id, me.name)) else {
                return red(format!("{} has not invited you.", world.owner_name));
            };
            if friend.uuid.is_none() || friend.name != me.name {
                friend.uuid = Some(me.id);
                me.name.clone_into(&mut friend.name);
                self.save(&mut state);
            }
        }
        Outcome::Go(Arc::from(name))
    }

    /// `/world invite <name>`.
    fn invite(&self, shared: &Shared, me: Me<'_>, friend: &str) -> Outcome {
        if !valid_name(friend) {
            return red(format!("{friend} is not a player name."));
        }
        if friend.eq_ignore_ascii_case(me.name) {
            return red("You can always join your own world.");
        }
        let online = online_id(shared, friend);
        let mut state = self.lock();
        let Some(world) = state.worlds.iter_mut().find(|w| w.owner == me.id) else {
            return red("You have no world yet: create it with /world first.");
        };
        let already = world
            .invited
            .iter()
            .any(|f| match (f.uuid, online.as_ref()) {
                (Some(a), Some((b, _))) => a == *b,
                _ => f.name.eq_ignore_ascii_case(friend),
            });
        if already {
            return red(format!("{friend} is already invited."));
        }
        if world.invited.len() >= self.settings.max_invites {
            return red(format!(
                "You can invite at most {} players.",
                self.settings.max_invites
            ));
        }
        let (uuid, exact) = match &online {
            Some((id, name)) => (Some(*id), name.clone()),
            None => (None, friend.to_owned()),
        };
        world.invited.push(Friend {
            name: exact.clone(),
            uuid,
        });
        self.save(&mut state);
        drop(state);
        if online.is_some() {
            let command = format!("/world join {}", me.name);
            let line = Component::text(format!("{} invited you to their world. ", me.name))
                .color(Color::Named(NamedColor::Yellow))
                .append(
                    Component::text("[Join]")
                        .color(Color::Named(NamedColor::Green))
                        .click(ClickEvent::RunCommand(command.clone()))
                        .hover(HoverEvent::ShowText(Component::text(command))),
                );
            shared.control_by_name(&exact, Control::Chat(line));
        }
        yellow(format!(
            "Invited {exact}. They join with /world join {}.",
            me.name
        ))
    }

    /// `/world uninvite <name>`: a friend on the world now goes back to the lobby.
    fn uninvite(&self, shared: &Shared, me: Me<'_>, friend: &str) -> Outcome {
        let mut state = self.lock();
        let Some(world) = state.worlds.iter_mut().find(|w| w.owner == me.id) else {
            return red("You have no world yet.");
        };
        let before = world.invited.len();
        world
            .invited
            .retain(|f| !f.name.eq_ignore_ascii_case(friend));
        if world.invited.len() == before {
            return red(format!("{friend} is not invited."));
        }
        self.save(&mut state);
        drop(state);
        let here = server_name(me.id);
        let lobby = self.lobby(shared);
        let on_world = shared.players.lock().ok().and_then(|players| {
            players
                .values()
                .find(|p| {
                    p.name.eq_ignore_ascii_case(friend) && p.server.as_deref() == Some(&*here)
                })
                .map(|p| p.control.clone())
        });
        if let (Some(control), Some(lobby)) = (on_world, lobby) {
            let line = Component::text(format!("{} took back your invite.", me.name))
                .color(Color::Named(NamedColor::Yellow));
            let _ = control.try_send(Control::Chat(line));
            let _ = control.try_send(Control::Send(Arc::from(lobby.as_str())));
        }
        yellow(format!("{friend} can no longer join your world."))
    }

    /// `/world list`.
    fn list(&self, shared: &Shared, me: Me<'_>) -> Outcome {
        let state = self.lock();
        let running = |w: &World| {
            if shared.on_demand.state(&server_name(w.owner)) == crate::ondemand::State::Running {
                "running"
            } else {
                "sleeping"
            }
        };
        let mut out = match state.worlds.iter().find(|w| w.owner == me.id) {
            None => "You have no world yet: create it with /world.".to_owned(),
            Some(w) => {
                let friends: Vec<&str> = w.invited.iter().map(|f| f.name.as_str()).collect();
                let difficulty = if w.difficulty.is_empty() {
                    "default"
                } else {
                    &w.difficulty
                };
                format!(
                    "Your world ({}, difficulty {difficulty}). Invited: {}.",
                    running(w),
                    if friends.is_empty() {
                        "nobody".to_owned()
                    } else {
                        friends.join(", ")
                    }
                )
            }
        };
        let mut guest: Vec<String> = state
            .worlds
            .iter()
            .filter(|w| w.invited.iter().any(|f| f.is(me.id, me.name)))
            .map(|w| format!("{} ({})", w.owner_name, running(w)))
            .collect();
        guest.sort_unstable();
        if !guest.is_empty() {
            out.push_str("\nWorlds you may join with /world join <player>: ");
            out.push_str(&guest.join(", "));
            out.push('.');
        }
        yellow(out)
    }

    /// `/world difficulty <level>`: saved for the next start and set at once if it runs.
    fn difficulty(&self, shared: &Shared, me: Me<'_>, level: &str) -> Outcome {
        let level = level.to_ascii_lowercase();
        if !DIFFICULTIES.contains(&level.as_str()) {
            return red("Usage: /world difficulty <peaceful|easy|normal|hard>");
        }
        let mut state = self.lock();
        let Some(world) = state.worlds.iter_mut().find(|w| w.owner == me.id) else {
            return red("You have no world yet: create it with /world.");
        };
        level.clone_into(&mut world.difficulty);
        self.save(&mut state);
        drop(state);
        let name = server_name(me.id);
        if shared.on_demand.state(&name) == crate::ondemand::State::Running
            && let Err(e) = shared
                .on_demand
                .console(&name, &format!("difficulty {level}"))
        {
            log::warn!("Cannot set the difficulty of {name}: {e}");
            return yellow(format!(
                "The difficulty of your world is {level} from its next start."
            ));
        }
        yellow(format!("The difficulty of your world is now {level}."))
    }
}

/// The UUID and exact name of the online player named `name`.
fn online_id(shared: &Shared, name: &str) -> Option<(Uuid, String)> {
    let players = shared.players.lock().ok()?;
    players
        .iter()
        .find(|(_, p)| p.name.eq_ignore_ascii_case(name))
        .map(|(id, p)| (*id, p.name.clone()))
}
