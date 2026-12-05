//! Personal worlds (`[worlds]`): every player who asks with `/world` gets a server of their own,
//! created from a template folder and started on demand like `[servers.<name>.on-demand]`.
//! Owners invite friends; nobody else can reach a world (it is no entry of `[servers]`, so
//! `/server` and the `BungeeCord` channel do not know it).
//!
//! A world runs as server `world-<owner UUID>` on a port taken from `ports` when it starts and
//! given back once it has stopped, so `max-running` bounds the processes, not the worlds.
//! Nothing here runs without `enabled = true`.

mod command;
mod delete;
mod limit;
mod store;
mod text;
pub(crate) mod tree;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant, SystemTime};

use soulshale_protocol::types::Uuid;

use crate::config::{Action, OnDemand, Worlds as Settings};
use crate::ondemand::{self, State};

pub(crate) use command::{Me, Outcome, run as command};
use store::World;

/// Prefix of the server name of a world.
const PREFIX: &str = "world-";
/// A port stays with a world this long after it was handed out or used, so a start that is
/// about to begin keeps it.
const PORT_GRACE: Duration = Duration::from_secs(60);
/// Changes such as `last-used` are written at most this often (invites at once).
const SAVE_EVERY: Duration = Duration::from_secs(60);
/// How often worlds unused for `delete-after-days` are looked for.
const RETENTION_EVERY: Duration = Duration::from_secs(3600);

/// What connecting to a world needs.
#[derive(Debug)]
pub(crate) struct Target {
    pub(crate) address: String,
    pub(crate) settings: Arc<OnDemand>,
}

/// A world's state in memory besides what is saved.
#[derive(Debug, Clone, Copy)]
struct Runtime {
    /// Last time its port was handed out or a player was on it.
    touched: Instant,
}

struct Book {
    worlds: Vec<World>,
    runtime: HashMap<Uuid, Runtime>,
    /// When each player created or deleted a world within the last hour (Unix seconds).
    changes: store::Changes,
    /// Owners who typed `/world delete` and when.
    confirm: HashMap<Uuid, Instant>,
    /// Owners whose world is being deleted.
    deleting: HashSet<Uuid>,
    dirty: bool,
    last_save: Instant,
    last_retention: Option<Instant>,
}

/// The worlds and their ports.
pub(crate) struct Worlds {
    /// The settings; replaced by a reload.
    settings: RwLock<Arc<Settings>>,
    /// The proxy's folder (the template is relative to it).
    dir: PathBuf,
    /// Folder with one folder per world.
    folder: PathBuf,
    file: PathBuf,
    state: Mutex<Book>,
}

impl std::fmt::Debug for Worlds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worlds")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// Unix seconds now.
fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The server name of `owner`'s world.
pub(crate) fn server_name(owner: Uuid) -> String {
    format!("{PREFIX}{}", owner.simple())
}

/// The owner of the world with server name `name`.
fn owner_of(name: &str) -> Option<Uuid> {
    name.strip_prefix(PREFIX).and_then(Uuid::parse)
}

impl Worlds {
    /// Loads the worlds of `settings` with paths relative to `dir` (the proxy's folder).
    pub(crate) fn open(settings: &Settings, dir: &Path) -> Result<Self, String> {
        let folder = dir.join(&settings.folder);
        std::fs::create_dir_all(&folder)
            .map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
        let file = folder.join("worlds.json");
        let (worlds, changes) = store::load(&file)?;
        log::info!(
            "Personal worlds: {} in {}, {} may run at once",
            worlds.len(),
            folder.display(),
            settings.slots()
        );
        Ok(Self {
            settings: RwLock::new(Arc::new(settings.clone())),
            dir: dir.to_path_buf(),
            folder,
            file,
            state: Mutex::new(Book {
                worlds,
                runtime: HashMap::new(),
                changes,
                confirm: HashMap::new(),
                deleting: HashSet::new(),
                dirty: false,
                last_save: Instant::now(),
                last_retention: None,
            }),
        })
    }

    /// The current settings.
    pub(crate) fn settings(&self) -> Arc<Settings> {
        match self.settings.read() {
            Ok(s) => Arc::clone(&s),
            Err(e) => Arc::clone(&e.into_inner()),
        }
    }

    /// `proxy reload`: new settings (the folder stays).
    pub(crate) fn set_settings(&self, settings: &Settings) {
        let new = Arc::new(settings.clone());
        match self.settings.write() {
            Ok(mut s) => *s = new,
            Err(e) => *e.into_inner() = new,
        }
    }

    /// The template folder, if one is set.
    fn template(&self) -> Option<PathBuf> {
        self.settings().template.as_ref().map(|t| self.dir.join(t))
    }

    fn lock(&self) -> MutexGuard<'_, Book> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Writes the worlds now.
    fn save(&self, state: &mut Book) {
        state.dirty = false;
        state.last_save = Instant::now();
        let now = now_secs();
        state.changes.retain(|_, times| {
            limit::prune(times, now);
            !times.is_empty()
        });
        if let Err(e) = store::save(&self.file, &state.worlds, &state.changes) {
            log::warn!("Cannot save the worlds: {e}");
        }
    }

    /// The folder of `owner`'s world.
    fn world_dir(&self, owner: Uuid) -> PathBuf {
        self.folder.join(owner.simple())
    }

    /// The servers of worlds that have a port (running, or about to), for the idle check
    /// after a proxy restart.
    pub(crate) fn with_ports(&self) -> Vec<(String, String)> {
        self.lock()
            .worlds
            .iter()
            .filter_map(|w| Some((server_name(w.owner), self.address(w.port?))))
            .collect()
    }

    fn address(&self, port: u16) -> String {
        format!("{}:{port}", self.settings().host)
    }

    /// How to reach and start world `name`, handing it a port if it has none; `None` if `name`
    /// is no world, `Err` if every slot is taken.
    pub(crate) fn target(&self, name: &str) -> Option<Result<Target, String>> {
        let owner = owner_of(name)?;
        let mut state = self.lock();
        if state.deleting.contains(&owner) {
            return Some(Err("This world is being deleted.".to_owned()));
        }
        let used: Vec<u16> = state.worlds.iter().filter_map(|w| w.port).collect();
        let slots = self.settings().slots();
        let world = state.worlds.iter_mut().find(|w| w.owner == owner)?;
        world.last_used = now_secs();
        let port = if let Some(p) = world.port {
            p
        } else {
            let (first, last) = self.settings().ports;
            let free = (first..=last).find(|p| !used.contains(p));
            let Some(p) = free.filter(|_| used.len() < slots) else {
                return Some(Err(format!(
                    "All {slots} worlds that can run at once are running. Please try again in \
                     a few minutes."
                )));
            };
            world.port = Some(p);
            p
        };
        let world = world.clone();
        state.runtime.insert(
            owner,
            Runtime {
                touched: Instant::now(),
            },
        );
        self.save(&mut state);
        drop(state);
        Some(Ok(Target {
            address: self.address(port),
            settings: Arc::new(self.start_settings(&world, port)),
        }))
    }

    /// The on-demand settings of one world: its folder, port and owner for the start command.
    fn start_settings(&self, world: &World, port: u16) -> OnDemand {
        let mut settings = OnDemand::clone(&self.settings().on_demand);
        let dir = self.world_dir(world.owner);
        if let Action::Command {
            dir: run_in,
            output,
            env,
            ..
        } = &mut settings.start
        {
            *output = output.as_ref().map(|o| dir.join(o));
            env.extend([
                ("SOULSHALE_WORLD_ID", world.owner.simple()),
                ("SOULSHALE_WORLD_OWNER", world.owner_name.clone()),
                ("SOULSHALE_WORLD_OWNER_UUID", world.owner.to_string()),
                ("SOULSHALE_WORLD_HOST", self.settings().host.clone()),
                ("SOULSHALE_WORLD_PORT", port.to_string()),
            ]);
            if !world.difficulty.is_empty() {
                env.push(("SOULSHALE_WORLD_DIFFICULTY", world.difficulty.clone()));
            }
            *run_in = Some(dir);
        }
        settings.starting_message = settings
            .starting_message
            .replace("{server}", &format!("{}'s world", world.owner_name));
        settings
    }

    /// Settings for the idle stop of world `name` (no port is handed out).
    pub(crate) fn idle_settings(&self, name: &str) -> Option<(Arc<OnDemand>, String)> {
        let owner = owner_of(name)?;
        let state = self.lock();
        let port = state.worlds.iter().find(|w| w.owner == owner)?.port?;
        Some((Arc::clone(&self.settings().on_demand), self.address(port)))
    }

    /// Every few seconds: marks worlds with players as used, gives back the ports of stopped
    /// worlds, deletes worlds unused for `delete-after-days` and saves.
    pub(crate) fn tick(
        self: &Arc<Self>,
        on_demand: &ondemand::OnDemand,
        players: &HashMap<Arc<str>, usize>,
        now: Instant,
    ) {
        let mut state = self.lock();
        let secs = now_secs();
        let Book {
            worlds,
            runtime,
            dirty,
            ..
        } = &mut *state;
        for world in worlds.iter_mut() {
            let Some(port) = world.port else {
                continue;
            };
            let name = server_name(world.owner);
            let rt = runtime
                .entry(world.owner)
                .or_insert(Runtime { touched: now });
            if players.get(name.as_str()).copied().unwrap_or(0) > 0 {
                rt.touched = now;
                world.last_used = secs;
                *dirty = true;
                continue;
            }
            let idle = now.saturating_duration_since(rt.touched) >= PORT_GRACE;
            if idle && matches!(on_demand.state(&name), State::Stopped | State::Unknown) {
                log::debug!("World {name} gave back port {port}");
                world.port = None;
                *dirty = true;
            }
        }
        let retention_due = state
            .last_retention
            .is_none_or(|t| now.saturating_duration_since(t) >= RETENTION_EVERY);
        if retention_due {
            state.last_retention = Some(now);
            self.delete_unused(&mut state, on_demand, secs);
        }
        if state.dirty && now.saturating_duration_since(state.last_save) >= SAVE_EVERY {
            self.save(&mut state);
        }
    }

    /// Deletes the worlds (folders and entries) nobody joined for `delete-after-days`.
    fn delete_unused(&self, state: &mut Book, on_demand: &ondemand::OnDemand, secs: u64) {
        let keep = self.settings().delete_after.as_secs();
        if keep == 0 {
            return;
        }
        let old: Vec<Uuid> = state
            .worlds
            .iter()
            .filter(|w| {
                w.port.is_none()
                    && secs.saturating_sub(w.last_used) >= keep
                    && matches!(
                        on_demand.state(&server_name(w.owner)),
                        State::Stopped | State::Unknown
                    )
            })
            .map(|w| w.owner)
            .collect();
        if old.is_empty() {
            return;
        }
        state.worlds.retain(|w| !old.contains(&w.owner));
        self.save(state);
        let dirs: Vec<PathBuf> = old.iter().map(|o| self.world_dir(*o)).collect();
        log::info!(
            "Deleting {} worlds unused for {} days",
            dirs.len(),
            keep / 86_400
        );
        tokio::task::spawn_blocking(move || {
            for dir in dirs {
                if let Err(e) = std::fs::remove_dir_all(&dir)
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    log::warn!("Cannot delete {}: {e}", dir.display());
                }
            }
        });
    }

    /// The server `/lobby` goes to: `lobby`, else the first of the try order.
    pub(crate) fn lobby(&self, shared: &crate::Shared) -> Option<String> {
        if self.settings().lobby.is_empty() {
            shared.config().try_order.first().cloned()
        } else {
            Some(self.settings().lobby.clone())
        }
    }

    /// Whether `server` is the lobby.
    pub(crate) fn is_lobby(&self, server: &str, shared: &crate::Shared) -> bool {
        self.lobby(shared).is_some_and(|l| l == server)
    }

    /// Writes unsaved changes (on shutdown).
    pub(crate) fn flush(&self) {
        let mut state = self.lock();
        if state.dirty {
            self.save(&mut state);
        }
    }

    /// The names of the world servers that have a port, for the shutdown.
    pub(crate) fn running(&self) -> Vec<String> {
        self.with_ports().into_iter().map(|(n, _)| n).collect()
    }
}

/// Copies the template folder into a new world's folder; symbolic links stay links (a shared
/// data cache, for example).
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(entry.path())?, &target)?;
            #[cfg(not(unix))]
            std::fs::copy(entry.path(), &target)?;
        } else if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
