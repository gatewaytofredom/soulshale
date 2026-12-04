//! Plugin tasks on owners. There is no main thread: a task only touches what its owner owns.
//!
//! - global: the server thread between ticks, without worlds (ABI 2 `GLOBAL`);
//! - exclusive: the same with every world lent, while no world ticks (ABI 2 `EXCLUSIVE`, and
//!   every global task of ABI 1, whose global owner lends the worlds); logged when it is slow;
//! - a world: worlds, regions (the world of a block today) and entities (the world the entity
//!   is in, following players to other worlds);
//! - background threads.
//!
//! Each owner has its own queue ordered by due tick, so a tick takes only its due tasks (no
//! scan of the waiting ones) and owners never wait for each other's queue.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

use soulshale_abi::{self as abi, Status, status, v2};

use crate::api::CallCtx;
use crate::v2::{Error, Subject};
use crate::{GlobalWorlds, Inner, Plugin, SendPtr, WorldAccess};

/// A stop-the-world task slower than this is logged as a warning.
const SLOW_EXCLUSIVE: Duration = Duration::from_millis(50);

thread_local! {
    /// Set while a background task runs on this thread.
    static IN_BACKGROUND: Cell<bool> = const { Cell::new(false) };
}

/// The queue of an owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Queue {
    /// The global owner, without worlds (and delayed background tasks until they are due).
    Global,
    /// The exclusive owner: every world lent.
    Exclusive,
    /// A world (by index).
    World(u32),
}

#[derive(Debug)]
struct Task {
    id: u64,
    plugin: u32,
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

/// What a schedule call asks for, from a task spec of either ABI.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request {
    queue: Queue,
    entity: Option<u128>,
    background: bool,
    delay: u64,
    period: u64,
    run: abi::TaskFn,
    retired: Option<abi::TaskFn>,
    drop: Option<abi::DropFn>,
    user: *mut std::ffi::c_void,
}

impl Request {
    /// The request of an ABI 1 spec: its global owner is the exclusive one.
    pub(crate) fn v1(inner: &Inner, plugin: &Plugin, spec: &abi::TaskSpec) -> Result<Self, Status> {
        let background = spec.owner.kind == abi::owner::BACKGROUND;
        let queue = match spec.owner.kind {
            abi::owner::BACKGROUND | abi::owner::GLOBAL => {
                if background {
                    Queue::Global
                } else {
                    Queue::Exclusive
                }
            }
            abi::owner::WORLD | abi::owner::LOCATION | abi::owner::ENTITY => {
                world_queue(inner, spec.owner.world)?
            }
            _ => return Err(status::UNSUPPORTED),
        };
        Ok(Request {
            queue,
            entity: (spec.owner.kind == abi::owner::ENTITY).then(|| spec.owner.entity.to_u128()),
            background,
            delay: spec.delay,
            // Background tasks repeat since ABI 1.4; older plugins asked for one run.
            period: if background && plugin.info.abi_major == 1 && plugin.info.abi_minor < 4 {
                0
            } else {
                spec.period
            },
            run: spec.run,
            retired: spec
                .retired
                .filter(|_| spec.owner.kind == abi::owner::ENTITY),
            drop: spec.drop,
            user: spec.user,
        })
    }

    /// The request of an ABI 2 spec.
    pub(crate) fn v2(inner: &Inner, spec: &v2::scheduler::TaskSpec) -> crate::v2::Result<Self> {
        let owner = &spec.owner;
        let entity = (owner.kind == v2::owner::ENTITY).then(|| owner.entity.to_u128());
        let queue = match owner.kind {
            v2::owner::GLOBAL | v2::owner::BACKGROUND => Queue::Global,
            v2::owner::EXCLUSIVE => Queue::Exclusive,
            v2::owner::WORLD | v2::owner::REGION => world_queue(inner, owner.world.index)?,
            v2::owner::ENTITY => {
                let world = if owner.world.index == v2::WorldHandle::NONE.index {
                    entity
                        .and_then(|e| inner.server()?.player_world(e))
                        .ok_or_else(|| {
                            Error::not_found("the owner names no world (see scheduler.of_entity)")
                        })?
                } else {
                    owner.world.index
                };
                world_queue(inner, world)?
            }
            _ => return Err(Error::invalid("unknown owner kind")),
        };
        Ok(Request {
            queue,
            entity,
            background: owner.kind == v2::owner::BACKGROUND,
            delay: spec.delay_ticks,
            period: spec.period_ticks,
            run: spec.run,
            retired: spec.retired.filter(|_| entity.is_some()),
            drop: spec.drop,
            user: spec.user,
        })
    }
}

/// The queue of a world, refused when the server knows no such world.
fn world_queue(inner: &Inner, world: u32) -> Result<Queue, Status> {
    if let Some(server) = inner.server()
        && server.world_name(world).is_none()
    {
        return Err(status::NOT_FOUND);
    }
    Ok(Queue::World(world))
}

/// The waiting tasks of one owner, by due tick and id.
#[derive(Debug, Default)]
struct Waiting {
    due: BTreeMap<(u64, u64), Task>,
    /// The due tick of each waiting task.
    at: HashMap<u64, u64>,
}

impl Waiting {
    fn push(&mut self, due: u64, task: Task) {
        self.at.insert(task.id, due);
        self.due.insert((due, task.id), task);
    }

    fn remove(&mut self, id: u64, plugin: u32) -> Option<Task> {
        let due = *self.at.get(&id)?;
        if self.due.get(&(due, id)).is_none_or(|t| t.plugin != plugin) {
            return None;
        }
        self.at.remove(&id);
        self.due.remove(&(due, id))
    }

    /// Takes the tasks due at `tick`, in due order.
    fn take_due(&mut self, tick: u64) -> Vec<Task> {
        let mut due = Vec::new();
        while let Some(entry) = self.due.first_entry() {
            if entry.key().0 > tick {
                break;
            }
            let task = entry.remove();
            self.at.remove(&task.id);
            due.push(task);
        }
        due
    }

    fn drain(&mut self, keep: impl Fn(&Task) -> bool) -> Vec<Task> {
        let ids: Vec<(u64, u64)> = self
            .due
            .iter()
            .filter(|(_, t)| !keep(t))
            .map(|(k, _)| *k)
            .collect();
        ids.into_iter()
            .filter_map(|key| {
                self.at.remove(&key.1);
                self.due.remove(&key)
            })
            .collect()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Tasks {
    next_id: AtomicU64,
    queues: RwLock<HashMap<Queue, Arc<Mutex<Waiting>>>>,
    /// Tasks cancelled while they ran (they are not put back), with a count for the fast path.
    cancelled: Mutex<std::collections::HashSet<u64>>,
    cancelled_count: AtomicUsize,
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
    /// The queue of an owner, created on first use.
    fn queue(&self, queue: Queue) -> Arc<Mutex<Waiting>> {
        if let Some(q) = self
            .queues
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&queue)
        {
            return Arc::clone(q);
        }
        Arc::clone(
            self.queues
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(queue)
                .or_default(),
        )
    }

    /// The queue of an owner if it has one.
    fn existing(&self, queue: Queue) -> Option<Arc<Mutex<Waiting>>> {
        self.queues
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&queue)
            .cloned()
    }

    fn all(&self) -> Vec<Arc<Mutex<Waiting>>> {
        self.queues
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect()
    }

    fn push(&self, queue: Queue, due: u64, task: Task) {
        self.queue(queue)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(due, task);
    }

    /// Schedules a task; its id. On an error the caller frees the user data.
    pub(crate) fn schedule(
        &self,
        inner: &Inner,
        plugin: &Plugin,
        request: &Request,
    ) -> Result<u64, Status> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let now = inner.tick.load(Ordering::Acquire);
        let task = Task {
            id,
            plugin: plugin.local,
            period: request.period,
            entity: request.entity,
            background: request.background,
            run: request.run,
            retired: request.retired,
            drop: request.drop,
            user: SendPtr(request.user),
        };
        if request.background && request.delay == 0 {
            let server = inner.server().ok_or(status::WRONG_PHASE)?;
            let host = HostRef(inner.self_arc().ok_or(status::WRONG_PHASE)?);
            server.spawn_background(Box::new(move || run_background(&host.0, task)));
            return Ok(id);
        }
        self.push(request.queue, now.saturating_add(request.delay), task);
        Ok(id)
    }

    pub(crate) fn cancel(&self, inner: &Inner, plugin: u32, id: u64) -> Status {
        let removed = self.all().into_iter().find_map(|q| {
            q.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(id, plugin)
        });
        if let Some(task) = removed {
            drop_task(inner, &task);
        } else {
            // Running now (or unknown): it is not put back.
            self.cancelled
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id);
            self.cancelled_count.fetch_add(1, Ordering::Release);
        }
        status::OK
    }

    fn take_due(&self, queue: Queue, tick: u64) -> Vec<Task> {
        self.existing(queue).map_or_else(Vec::new, |q| {
            q.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take_due(tick)
        })
    }

    /// Whether a task was cancelled while it ran (forgets it).
    fn was_cancelled(&self, id: u64) -> bool {
        if self.cancelled_count.load(Ordering::Acquire) == 0 {
            return false;
        }
        let removed = self
            .cancelled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
        if removed {
            self.cancelled_count.fetch_sub(1, Ordering::Release);
        }
        removed
    }

    /// Puts a periodic task back, or frees it.
    fn finish(&self, inner: &Inner, task: Task, queue: Queue, tick: u64, ran: Status) {
        let cancelled = self.was_cancelled(task.id);
        let alive = inner
            .plugin(task.plugin)
            .is_some_and(|p| p.enabled.load(Ordering::Acquire));
        if task.period == 0 || cancelled || !alive || ran == status::PANICKED {
            drop_task(inner, &task);
            return;
        }
        self.push(queue, tick.saturating_add(task.period), task);
    }

    /// Runs the due global tasks (without worlds), then the due exclusive ones, with every
    /// world lent before the first of those runs.
    pub(crate) fn run_global(&self, inner: &Inner, tick: u64, worlds: &mut dyn GlobalWorlds) {
        for task in self.take_due(Queue::Global, tick) {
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
            let ran = run_with(inner, &task, task.run, None);
            self.finish(inner, task, Queue::Global, tick, ran);
        }
        let mut lent = false;
        for task in self.take_due(Queue::Exclusive, tick) {
            if !lent {
                worlds.lend();
                lent = true;
            }
            let ran = match inner.plugin(task.plugin) {
                Some(plugin) => {
                    let start = Instant::now();
                    let mut ctx = CallCtx::global(worlds, &plugin);
                    let ran = call_task(&plugin, &task, task.run, &mut ctx);
                    log_exclusive(&plugin, start.elapsed());
                    ran
                }
                None => status::NOT_FOUND,
            };
            self.finish(inner, task, Queue::Exclusive, tick, ran);
        }
    }

    pub(crate) fn run_world(&self, inner: &Inner, world: &mut dyn WorldAccess, tick: u64) {
        let id = world.v2().handle().index;
        for task in self.take_due(Queue::World(id), tick) {
            if let Some(entity) = task.entity
                && !world
                    .v2()
                    .owns(&Subject::Entity(abi::Uuid::from_u128(entity)))
            {
                // The entity left this world: a player continues on its new world, anything
                // else ends.
                let moved = inner.server().and_then(|s| s.player_world(entity));
                match moved {
                    Some(w) if w != id => {
                        let due = tick;
                        self.push(Queue::World(w), due, task);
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
            let ran = run_with(inner, &task, task.run, Some(&mut *world));
            self.finish(inner, task, Queue::World(id), tick, ran);
        }
    }

    /// Drops every task of a plugin (disabled or reloaded).
    pub(crate) fn drop_plugin(&self, inner: &Inner, plugin: u32) {
        let removed: Vec<Task> = self
            .all()
            .into_iter()
            .flat_map(|q| {
                q.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .drain(|t| t.plugin != plugin)
            })
            .collect();
        for task in &removed {
            drop_task(inner, task);
        }
    }

    /// Drops every task (shutdown).
    pub(crate) fn clear(&self, inner: &Inner) {
        let removed: Vec<Task> = self
            .all()
            .into_iter()
            .flat_map(|q| {
                q.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .drain(|_| false)
            })
            .collect();
        for task in &removed {
            drop_task(inner, task);
        }
    }
}

/// Logs a stop-the-world task: a warning when it held the worlds long.
fn log_exclusive(plugin: &Plugin, took: Duration) {
    if took >= SLOW_EXCLUSIVE {
        log::warn!(
            "Plugin {} stopped every world for {} ms (an exclusive task)",
            plugin.id(),
            took.as_millis()
        );
    } else {
        log::trace!(
            "Plugin {} stopped every world for {} µs (an exclusive task)",
            plugin.id(),
            took.as_micros()
        );
    }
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
    IN_BACKGROUND.set(true);
    let ran = run_with(inner, &task, task.run, None);
    IN_BACKGROUND.set(false);
    let tick = inner.tick.load(Ordering::Acquire);
    inner.tasks.finish(inner, task, Queue::Global, tick, ran);
}

/// The owner of a callback's context ([`v2::scheduler::Scheduler::current`]).
pub(crate) fn current(ctx: &mut CallCtx<'_, '_>) -> v2::Owner {
    let none = v2::Owner {
        kind: v2::owner::GLOBAL,
        world: v2::WorldHandle::NONE,
        pos: abi::BlockPos { x: 0, y: 0, z: 0 },
        entity: abi::Uuid::from_u128(0),
    };
    if let Some(world) = ctx.world.as_deref_mut() {
        return v2::Owner {
            kind: v2::owner::WORLD,
            world: world.v2().handle(),
            ..none
        };
    }
    let kind = if ctx.worlds.is_some() {
        v2::owner::EXCLUSIVE
    } else if IN_BACKGROUND.get() {
        v2::owner::BACKGROUND
    } else {
        v2::owner::GLOBAL
    };
    v2::Owner { kind, ..none }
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
