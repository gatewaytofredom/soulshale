//! Plugin tasks on owners: the global owner (server thread between ticks), worlds (also for
//! locations; regions later), entities (on the entity's world while it exists) and background
//! threads. There is no main thread: a task only touches what its owner owns.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use soulshale_abi::{self as abi, Status, status};

use crate::api::CallCtx;
use crate::{GlobalWorlds, Inner, Plugin, SendPtr, WorldAccess};

#[derive(Debug)]
struct Task {
    id: u64,
    plugin: u32,
    due: u64,
    period: u64,
    /// The entity an entity task follows.
    entity: Option<u128>,
    /// Runs on a background thread (waits on the global queue while delayed).
    background: bool,
    run: abi::TaskFn,
    /// Runs instead of `run` when the entity of an entity task is gone.
    retired: Option<abi::TaskFn>,
    drop: Option<abi::DropFn>,
    user: SendPtr,
}

#[derive(Debug, Default)]
struct Queues {
    global: Vec<Task>,
    worlds: HashMap<u32, Vec<Task>>,
    /// Tasks cancelled while running (they are not put back).
    cancelled: HashSet<u64>,
    /// Tasks that run once their chunk request ended, by task id ([`Tasks::request_chunk`]).
    chunk_requests: HashMap<u64, Task>,
}

/// A chunk request that ended in a world ([`crate::PluginHost::chunk_requests_done`]).
#[derive(Debug, Clone, Copy)]
pub struct ChunkRequestDone {
    /// The request's token ([`crate::ServerAccess::request_chunk`]).
    pub token: u64,
}

/// A plugin's chunk request, queued to its world ([`crate::ServerAccess::request_chunk`]).
#[derive(Debug, Clone, Copy)]
pub struct ChunkRequest<'a> {
    /// The world index.
    pub world: u32,
    /// The requesting plugin's id (its chunk ticket).
    pub plugin: &'a str,
    /// The chunk.
    pub x: i32,
    /// The chunk.
    pub z: i32,
    /// Generate the chunk when it does not exist yet.
    pub generate: bool,
    /// Reported back in [`ChunkRequestDone`] once the request ended.
    pub token: u64,
}

impl crate::PluginHost {
    /// Runs the tasks due on the global owner (call once per tick in the global pre-phase).
    pub fn run_global_tasks(&self, tick: u64, worlds: &mut dyn GlobalWorlds) {
        self.inner.tick.store(tick, Ordering::Release);
        self.inner.tasks.run_global(&self.inner, tick, worlds);
    }

    /// Runs the tasks due on a world (call once per world tick, with the world borrowed).
    pub fn run_world_tasks(&self, world: &mut dyn WorldAccess, tick: u64) {
        self.inner.tasks.run_world(&self.inner, world, tick);
    }

    /// Runs the callbacks of the chunk requests that ended in `world`.
    pub fn chunk_requests_done(&self, world: &mut dyn WorldAccess, done: &[ChunkRequestDone]) {
        self.inner
            .tasks
            .chunk_requests_done(&self.inner, world, done);
    }
}

#[derive(Debug, Default)]
pub(crate) struct Tasks {
    next_id: AtomicU64,
    queues: Mutex<Queues>,
}

/// Frees a task's user data through the plugin.
fn drop_task(inner: &Inner, task: &Task) {
    let (Some(drop), Some(plugin)) = (task.drop, inner.plugin(task.plugin)) else {
        return;
    };
    plugin.call_always("dropping a task", || {
        // SAFETY: the plugin's drop function for its own user data, called once.
        unsafe { drop(task.user.0) };
        status::OK
    });
}

impl Tasks {
    pub(crate) fn schedule(
        &self,
        inner: &Inner,
        plugin: &Plugin,
        spec: &abi::TaskSpec,
    ) -> Result<u64, Status> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let now = inner.tick.load(Ordering::Acquire);
        let background = spec.owner.kind == abi::owner::BACKGROUND;
        let task = Task {
            id,
            plugin: plugin.local,
            due: now.saturating_add(spec.delay),
            // Background tasks repeat since ABI 1.4; older plugins asked for one run.
            period: if background && plugin.info.abi_minor < 4 {
                0
            } else {
                spec.period
            },
            entity: (spec.owner.kind == abi::owner::ENTITY).then(|| spec.owner.entity.to_u128()),
            background,
            run: spec.run,
            retired: spec
                .retired
                .filter(|_| spec.owner.kind == abi::owner::ENTITY),
            drop: spec.drop,
            user: SendPtr(spec.user),
        };
        match spec.owner.kind {
            abi::owner::BACKGROUND if spec.delay == 0 => {
                let server = inner.server().ok_or(status::WRONG_PHASE)?;
                let host = HostRef(inner.self_arc().ok_or(status::WRONG_PHASE)?);
                server.spawn_background(Box::new(move || run_background(&host.0, task)));
                return Ok(id);
            }
            abi::owner::BACKGROUND | abi::owner::GLOBAL => {
                // A delayed background task waits on the global queue, then moves off.
                self.queues
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .global
                    .push(task);
            }
            abi::owner::WORLD | abi::owner::LOCATION | abi::owner::ENTITY => {
                if let Some(server) = inner.server()
                    && server.world_name(spec.owner.world).is_none()
                {
                    return Err(status::NOT_FOUND);
                }
                self.queues
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .worlds
                    .entry(spec.owner.world)
                    .or_default()
                    .push(task);
            }
            _ => return Err(status::UNSUPPORTED),
        }
        Ok(id)
    }

    pub(crate) fn cancel(&self, inner: &Inner, plugin: u32, id: u64) -> Status {
        let removed = {
            let mut queues = self.queues.lock().unwrap_or_else(PoisonError::into_inner);
            let mut found = None;
            let Queues { global, worlds, .. } = &mut *queues;
            for queue in std::iter::once(global).chain(worlds.values_mut()) {
                if let Some(i) = queue.iter().position(|t| t.id == id && t.plugin == plugin) {
                    found = Some(queue.swap_remove(i));
                    break;
                }
            }
            if found.is_none() {
                queues.cancelled.insert(id);
            }
            found
        };
        match removed {
            Some(task) => {
                drop_task(inner, &task);
                status::OK
            }
            None => status::OK,
        }
    }

    /// Requests a chunk of `world` for `plugin`: the server loads (with `generate` also
    /// generates) it in its parallel chunk pipeline and `spec.run` runs on the world's owner
    /// once the request ended, while the chunk is still loaded (it is not when it never existed
    /// without `generate` or could not be read). Any thread may call it.
    #[allow(
        dead_code,
        reason = "the host function of `soulshale.chunks` 2.1 `request` calls it once the ABI 2.0 host is built"
    )]
    pub(crate) fn request_chunk(
        &self,
        inner: &Inner,
        plugin: &Plugin,
        world: u32,
        (x, z): (i32, i32),
        generate: bool,
        spec: &abi::TaskSpec,
    ) -> Result<u64, Status> {
        let server = inner.server().ok_or(status::WRONG_PHASE)?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let task = Task {
            id,
            plugin: plugin.local,
            due: 0,
            period: 0,
            entity: None,
            background: false,
            run: spec.run,
            retired: None,
            drop: spec.drop,
            user: SendPtr(spec.user),
        };
        self.queues
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .chunk_requests
            .insert(id, task);
        if let Err(e) = server.request_chunk(ChunkRequest {
            world,
            plugin: plugin.id(),
            x,
            z,
            generate,
            token: id,
        }) {
            // Refused: the caller keeps its user data.
            self.queues
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .chunk_requests
                .remove(&id);
            return Err(e);
        }
        Ok(id)
    }

    /// Runs the tasks of the chunk requests that ended in `world`.
    pub(crate) fn chunk_requests_done(
        &self,
        inner: &Inner,
        world: &mut dyn WorldAccess,
        done: &[ChunkRequestDone],
    ) {
        for d in done {
            let task = self
                .queues
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .chunk_requests
                .remove(&d.token);
            if let Some(task) = task {
                run(inner, &task, Some(&mut *world));
                drop_task(inner, &task);
            }
        }
    }

    /// Takes the due tasks out of a queue.
    fn take_due(&self, world: Option<u32>, tick: u64) -> Vec<Task> {
        let mut queues = self.queues.lock().unwrap_or_else(PoisonError::into_inner);
        let queue = match world {
            None => &mut queues.global,
            Some(w) => match queues.worlds.get_mut(&w) {
                Some(q) => q,
                None => return Vec::new(),
            },
        };
        if queue.is_empty() {
            return Vec::new();
        }
        let mut due = Vec::new();
        let mut i = 0;
        while i < queue.len() {
            if queue.get(i).is_some_and(|t| t.due <= tick) {
                due.push(queue.swap_remove(i));
            } else {
                i += 1;
            }
        }
        // Run in scheduling order.
        due.sort_by_key(|t| t.id);
        due
    }

    /// Puts a periodic task back, or frees it.
    fn finish(&self, inner: &Inner, mut task: Task, world: Option<u32>, tick: u64, ran: Status) {
        let cancelled = self
            .queues
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .cancelled
            .remove(&task.id);
        let alive = inner
            .plugin(task.plugin)
            .is_some_and(|p| p.enabled.load(Ordering::Acquire));
        if task.period == 0 || cancelled || !alive || ran == status::PANICKED {
            drop_task(inner, &task);
            return;
        }
        task.due = tick.saturating_add(task.period);
        let mut queues = self.queues.lock().unwrap_or_else(PoisonError::into_inner);
        match world {
            None => queues.global.push(task),
            Some(w) => queues.worlds.entry(w).or_default().push(task),
        }
    }

    /// Runs the due global tasks, with every world lent before the first one runs.
    pub(crate) fn run_global(&self, inner: &Inner, tick: u64, worlds: &mut dyn GlobalWorlds) {
        let mut lent = false;
        for task in self.take_due(None, tick) {
            if task.background {
                // A delayed background task: now off to a background thread.
                if let (Some(server), Some(host)) = (inner.server(), inner.self_arc()) {
                    let host = HostRef(host);
                    server.spawn_background(Box::new(move || run_background(&host.0, task)));
                } else {
                    drop_task(inner, &task);
                }
                continue;
            }
            if !lent {
                worlds.lend();
                lent = true;
            }
            let ran = match inner.plugin(task.plugin) {
                Some(plugin) => {
                    let mut ctx = CallCtx::global(worlds, &plugin);
                    call_task(&plugin, &task, task.run, &mut ctx)
                }
                None => status::NOT_FOUND,
            };
            self.finish(inner, task, None, tick, ran);
        }
    }

    pub(crate) fn run_world(&self, inner: &Inner, world: &mut dyn WorldAccess, tick: u64) {
        let id = world.id();
        for task in self.take_due(Some(id), tick) {
            if let Some(entity) = task.entity
                && !world.has_entity(entity)
            {
                // The entity left this world: a player continues on its new world, anything
                // else ends.
                let moved = inner.server().and_then(|s| s.player_world(entity));
                match moved {
                    Some(w) if w != id => {
                        self.queues
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .worlds
                            .entry(w)
                            .or_default()
                            .push(task);
                    }
                    _ => {
                        if let Some(retired) = task.retired {
                            run_with(inner, &task, retired, Some(&mut *world));
                        }
                        drop_task(inner, &task);
                    }
                }
                continue;
            }
            let ran = run(inner, &task, Some(&mut *world));
            self.finish(inner, task, Some(id), tick, ran);
        }
    }

    /// Drops every task of a plugin (disabled or reloaded).
    pub(crate) fn drop_plugin(&self, inner: &Inner, plugin: u32) {
        let removed: Vec<Task> = {
            let mut queues = self.queues.lock().unwrap_or_else(PoisonError::into_inner);
            let Queues {
                global,
                worlds,
                chunk_requests,
                ..
            } = &mut *queues;
            let mut removed: Vec<Task> = chunk_requests
                .extract_if(|_, t| t.plugin == plugin)
                .map(|(_, t)| t)
                .collect();
            for queue in std::iter::once(global).chain(worlds.values_mut()) {
                let mut i = 0;
                while i < queue.len() {
                    if queue.get(i).is_some_and(|t| t.plugin == plugin) {
                        removed.push(queue.swap_remove(i));
                    } else {
                        i += 1;
                    }
                }
            }
            removed
        };
        for task in &removed {
            drop_task(inner, task);
        }
    }

    /// Drops every task (shutdown).
    pub(crate) fn clear(&self, inner: &Inner) {
        let removed: Vec<Task> = {
            let mut queues = self.queues.lock().unwrap_or_else(PoisonError::into_inner);
            let mut removed: Vec<Task> = std::mem::take(&mut queues.global);
            removed.extend(queues.chunk_requests.drain().map(|(_, t)| t));
            for queue in queues.worlds.values_mut() {
                removed.append(queue);
            }
            removed
        };
        for task in &removed {
            drop_task(inner, task);
        }
    }
}

fn run(inner: &Inner, task: &Task, world: Option<&mut dyn WorldAccess>) -> Status {
    run_with(inner, task, task.run, world)
}

/// Runs one of a task's functions (`run` or `retired`).
fn run_with(
    inner: &Inner,
    task: &Task,
    f: abi::TaskFn,
    world: Option<&mut dyn WorldAccess>,
) -> Status {
    let Some(plugin) = inner.plugin(task.plugin) else {
        return status::NOT_FOUND;
    };
    let mut ctx = CallCtx::new(world, &plugin);
    call_task(&plugin, task, f, &mut ctx)
}

/// Calls one of a task's functions with a context.
fn call_task(plugin: &Plugin, task: &Task, f: abi::TaskFn, ctx: &mut CallCtx<'_, '_>) -> Status {
    plugin.call("a scheduled task", || {
        // SAFETY: the plugin's task and user data live until its drop function runs.
        unsafe { f(task.user.0, ctx.as_raw()) }
    })
}

/// A host reference for a background job.
struct HostRef(Arc<Inner>);

/// Runs a background task; a periodic one waits on the global queue for its next run.
fn run_background(inner: &Inner, task: Task) {
    let ran = run(inner, &task, None);
    let tick = inner.tick.load(Ordering::Acquire);
    inner.tasks.finish(inner, task, None, tick, ran);
}

impl Inner {
    /// A strong reference to this host (for background jobs).
    pub(crate) fn self_arc(&self) -> Option<Arc<Inner>> {
        crate::HOSTS
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(usize::from(self.index))?
            .upgrade()
    }
}
