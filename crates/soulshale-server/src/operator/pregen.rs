//! Chunk pregeneration (`/soulshale pregen`): every chunk of a square around a center is
//! generated (or loaded) by the world's normal chunk pipeline, in a spiral from the center.
//! A world keeps at most `pregen.max-chunks-in-flight` chunks with a ticket at once and admits
//! none while the ticks are slow, so players never wait for it; finished chunks lose their
//! ticket and are saved and unloaded like any other. Progress survives restarts in
//! [`STATE_FILE`]. A world without a pregeneration costs one `None` test per tick.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use soulshale_base::ChunkPos;
use soulshale_protocol::text::{Arg, Color, Component, NamedColor};
use soulshale_world::chunks::{FULL_LEVEL, TicketId};

use super::lock;
use crate::commands::CommandSource;
use crate::global::Global;
use crate::server::Server;
use crate::world::{ServerWorld, WorldId};

/// The file of the unfinished pregenerations, in the server folder.
pub(crate) const STATE_FILE: &str = "soulshale-pregen.json";

/// The largest radius in chunks (the world's 30 million blocks).
pub(crate) const MAX_RADIUS: i32 = 1_875_000;

/// Chunks already full that one tick skips at most.
const SKIPS_PER_TICK: usize = 4096;

/// Seconds between two progress lines in the log.
const LOG_INTERVAL: Duration = Duration::from_secs(30);

/// A pregeneration of one world, shared by the world that runs it and the commands.
pub(crate) struct Job {
    pub(crate) world: WorldId,
    pub(crate) dimension: String,
    /// The center chunk.
    pub(crate) center: (i32, i32),
    /// Radius in chunks.
    pub(crate) radius: i32,
    /// Chunks of the square.
    pub(crate) total: u64,
    /// Chunks done, those before a restart included.
    pub(crate) done: AtomicU64,
    /// Every chunk of the spiral before this index is done.
    resume_at: AtomicU64,
    pub(crate) paused: AtomicBool,
    cancelled: AtomicBool,
    /// When it started (or resumed after a restart), and the chunks done then.
    pub(crate) started: (Instant, u64),
    /// Chunks with a ticket at once.
    max_in_flight: usize,
    /// Who started it, told when it ends.
    source: Option<CommandSource>,
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Job")
            .field("dimension", &self.dimension)
            .field("center", &self.center)
            .field("radius", &self.radius)
            .finish_non_exhaustive()
    }
}

impl Job {
    /// Chunks per second since it started.
    #[allow(
        clippy::cast_precision_loss,
        reason = "chunk counts stay far below 2^52"
    )]
    pub(crate) fn rate(&self) -> f64 {
        let secs = self.started.0.elapsed().as_secs_f64();
        let done = self
            .done
            .load(Ordering::Relaxed)
            .saturating_sub(self.started.1);
        if secs < 1.0 { 0.0 } else { done as f64 / secs }
    }

    fn event(&self) -> super::events::Pregen {
        super::events::Pregen {
            world: self.world,
            center: self.center,
            radius: self.radius,
            chunks: self.done.load(Ordering::Relaxed),
        }
    }
}

/// The running pregenerations.
#[derive(Debug, Default)]
pub(crate) struct Jobs {
    list: Mutex<Vec<Arc<Job>>>,
}

impl Jobs {
    /// The running pregenerations.
    pub(crate) fn list(&self) -> Vec<Arc<Job>> {
        lock(&self.list).clone()
    }

    /// The pregeneration of a world.
    pub(crate) fn of(&self, world: WorldId) -> Option<Arc<Job>> {
        lock(&self.list).iter().find(|j| j.world == world).cloned()
    }

    /// Pauses or resumes the pregeneration of `world` (all: `None`); how many changed.
    pub(crate) fn set_paused(&self, world: Option<WorldId>, paused: bool) -> usize {
        let list = lock(&self.list);
        let mut changed = 0;
        for job in list.iter().filter(|j| world.is_none_or(|w| w == j.world)) {
            if job.paused.swap(paused, Ordering::Relaxed) != paused {
                changed += 1;
            }
        }
        changed
    }

    /// Cancels the pregeneration of `world` (all: `None`); how many. Their worlds end them
    /// with their next tick.
    pub(crate) fn cancel(&self, world: Option<WorldId>) -> usize {
        let list = lock(&self.list);
        let mut cancelled = 0;
        for job in list.iter().filter(|j| world.is_none_or(|w| w == j.world)) {
            if !job.cancelled.swap(true, Ordering::Relaxed) {
                cancelled += 1;
            }
        }
        cancelled
    }

    /// Writes the unfinished pregenerations to [`STATE_FILE`] (none: the file goes).
    pub(crate) fn save(&self, dir: &std::path::Path) {
        let path = dir.join(STATE_FILE);
        let entries: Vec<serde_json::Value> = lock(&self.list)
            .iter()
            .filter(|j| !j.cancelled.load(Ordering::Relaxed))
            .map(|j| {
                serde_json::json!({
                    "world": j.dimension,
                    "center_x": j.center.0,
                    "center_z": j.center.1,
                    "radius": j.radius,
                    "resume_at": j.resume_at.load(Ordering::Relaxed),
                    "done": j.done.load(Ordering::Relaxed),
                    "paused": j.paused.load(Ordering::Relaxed),
                })
            })
            .collect();
        if entries.is_empty() {
            if let Err(e) = std::fs::remove_file(&path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                log::warn!("Cannot remove {}: {e}", path.display());
            }
            return;
        }
        let text = serde_json::to_string_pretty(&entries).unwrap_or_default();
        let tmp = dir.join(format!("{STATE_FILE}.tmp"));
        if let Err(e) = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, &path)) {
            log::warn!("Cannot write {}: {e}", path.display());
        }
    }

    fn remove(&self, job: &Arc<Job>) {
        lock(&self.list).retain(|j| !Arc::ptr_eq(j, job));
    }
}

/// The `index`th chunk of the square spiral around the center: the center, then ring after
/// ring.
pub(crate) fn spiral(index: u64) -> (i64, i64) {
    let n = index + 1;
    let root = n.isqrt();
    let ceil = if root * root < n { root + 1 } else { root };
    let k = i64::try_from(ceil / 2).unwrap_or(0);
    let n = i64::try_from(n).unwrap_or(i64::MAX);
    let side = 2 * k;
    let mut m = (2 * k + 1) * (2 * k + 1);
    if n >= m - side {
        return (k - (m - n), -k);
    }
    m -= side;
    if n >= m - side {
        return (-k, -k + (m - n));
    }
    m -= side;
    if n >= m - side {
        return (-k + (m - n), k);
    }
    (k, k - (m - n - side))
}

/// What a pregeneration covers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spec {
    pub(crate) world: WorldId,
    pub(crate) center: (i32, i32),
    pub(crate) radius: i32,
    /// Where a resumed one goes on, and the chunks it had done.
    pub(crate) resume: (u64, u64),
    pub(crate) paused: bool,
}

/// Why [`start`] did not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartError {
    /// The world runs one already.
    Running,
    /// A plugin cancelled it (`WORLD_PREGEN_START`).
    Cancelled,
}

/// Starts a pregeneration on the server.
pub(crate) fn start(
    server: &mut Server,
    spec: Spec,
    source: Option<CommandSource>,
) -> Result<Arc<Job>, StartError> {
    let global = Arc::clone(server.global_arc());
    let jobs = &global.operator.pregen;
    if jobs.of(spec.world).is_some() {
        return Err(StartError::Running);
    }
    let side = u64::from(spec.radius.unsigned_abs()) * 2 + 1;
    let job = Arc::new(Job {
        world: spec.world,
        dimension: global.dimensions.name_or_overworld(spec.world).to_owned(),
        center: spec.center,
        radius: spec.radius,
        total: side * side,
        done: AtomicU64::new(spec.resume.1),
        resume_at: AtomicU64::new(spec.resume.0),
        paused: AtomicBool::new(spec.paused),
        cancelled: AtomicBool::new(false),
        started: (Instant::now(), spec.resume.1),
        max_in_flight: usize::try_from(server.config().server.pregen.max_chunks_in_flight)
            .unwrap_or(64),
        source,
    });
    if !super::events::pregen(&global, job.event(), None) {
        return Err(StartError::Cancelled);
    }
    lock(&jobs.list).push(Arc::clone(&job));
    jobs.save(global.operator.dir());
    log::info!(
        "Pregenerating {} chunks of {} around chunk {} {} (radius {})",
        job.total,
        job.dimension,
        job.center.0,
        job.center.1,
        job.radius
    );
    let run = Run {
        job: Arc::clone(&job),
        next: spec.resume.0,
        admitted: Vec::new(),
        last_log: Instant::now(),
    };
    global.run_in_world(spec.world, move |w| {
        w.plugin_tickets.pregen = Some(Box::new(run));
    });
    Ok(job)
}

/// Resumes the pregenerations of [`STATE_FILE`] at the start.
pub(crate) fn resume(server: &mut Server) {
    let path = server.global().operator.dir().join(STATE_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(serde_json::Value::Array(entries)) = serde_json::from_str::<serde_json::Value>(&text)
    else {
        log::warn!("Ignoring the unreadable {}", path.display());
        return;
    };
    for entry in entries {
        let int = |key: &str| entry.get(key).and_then(serde_json::Value::as_i64);
        let world = entry
            .get("world")
            .and_then(serde_json::Value::as_str)
            .and_then(|d| server.global().dimensions.world(d));
        let (Some(world), Some(x), Some(z), Some(radius)) =
            (world, int("center_x"), int("center_z"), int("radius"))
        else {
            continue;
        };
        let spec = Spec {
            world,
            center: (i32::try_from(x).unwrap_or(0), i32::try_from(z).unwrap_or(0)),
            radius: i32::try_from(radius).unwrap_or(1).clamp(1, MAX_RADIUS),
            resume: (
                u64::try_from(int("resume_at").unwrap_or(0)).unwrap_or(0),
                u64::try_from(int("done").unwrap_or(0)).unwrap_or(0),
            ),
            paused: entry
                .get("paused")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
        };
        if start(server, spec, None).is_ok() {
            log::info!("Resumed the pregeneration of the last run");
        }
    }
}

/// A world's part of a pregeneration, kept with its chunk requests.
#[derive(Debug)]
pub(crate) struct Run {
    job: Arc<Job>,
    /// The next index of the spiral.
    next: u64,
    /// The chunks with a ticket: spiral index, chunk, ticket.
    admitted: Vec<(u64, ChunkPos, TicketId)>,
    last_log: Instant,
}

/// Whether the last ticks left room: their average below 80 % of the tick time.
fn ticks_have_room(global: &Global) -> bool {
    let budget_ms = 1000.0 / f64::from(global.tick_rate().tick_rate()).max(0.1);
    global
        .tick_times
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .window(20)
        .is_none_or(|w| w.mean < budget_ms * 0.8)
}

/// Before the world's chunk runtime ticks: ends a cancelled pregeneration, else gives the next
/// chunks their tickets.
pub(crate) fn admit(world: &mut ServerWorld, global: &Global) {
    let Some(mut run) = world.plugin_tickets.pregen.take() else {
        return;
    };
    let job = Arc::clone(&run.job);
    // A pregeneration keeps an empty server from pausing.
    global.plugin_chunk_work.store(true, Ordering::Relaxed);
    if job.cancelled.load(Ordering::Relaxed) {
        for (_, _, ticket) in run.admitted.drain(..) {
            world.chunks_mut().remove_ticket(ticket);
        }
        finish(global, job, false);
        return;
    }
    if !job.paused.load(Ordering::Relaxed) && ticks_have_room(global) {
        let center = (i64::from(job.center.0), i64::from(job.center.1));
        let mut skipped = 0;
        while run.admitted.len() < job.max_in_flight
            && run.next < job.total
            && skipped < SKIPS_PER_TICK
        {
            let index = run.next;
            run.next += 1;
            let (dx, dz) = spiral(index);
            let pos = ChunkPos::new(
                i32::try_from(center.0 + dx).unwrap_or(0),
                i32::try_from(center.1 + dz).unwrap_or(0),
            );
            if world.chunks().is_full(pos) {
                job.done.fetch_add(1, Ordering::Relaxed);
                skipped += 1;
                continue;
            }
            let ticket = world.chunks_mut().add_ticket_deferred(pos, FULL_LEVEL);
            run.admitted.push((index, pos, ticket));
        }
    }
    world.plugin_tickets.pregen = Some(run);
}

/// After the world's chunk runtime ticked: the chunks that became full lose their ticket; the
/// pregeneration ends when every chunk is done.
pub(crate) fn collect(world: &mut ServerWorld, global: &Global) {
    let Some(mut run) = world.plugin_tickets.pregen.take() else {
        return;
    };
    let job = Arc::clone(&run.job);
    let mut released = Vec::new();
    run.admitted.retain(|&(_, pos, ticket)| {
        let full = world.chunks().is_full(pos);
        if full {
            released.push(ticket);
        }
        !full
    });
    for ticket in released {
        world.chunks_mut().remove_ticket(ticket);
        job.done.fetch_add(1, Ordering::Relaxed);
    }
    let resume_at = run
        .admitted
        .iter()
        .map(|&(i, ..)| i)
        .min()
        .unwrap_or(run.next);
    job.resume_at.store(resume_at, Ordering::Relaxed);
    if run.next >= job.total && run.admitted.is_empty() {
        finish(global, job, true);
        return;
    }
    if run.last_log.elapsed() >= LOG_INTERVAL && !job.paused.load(Ordering::Relaxed) {
        run.last_log = Instant::now();
        log::info!("{}", progress_text(&job));
    }
    world.plugin_tickets.pregen = Some(run);
}

/// `minecraft:overworld: 12.5% (1234/9801 chunks, 120.0 chunks/s, about 1m 11s left)`.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "chunk counts stay far below 2^52; the seconds left are finite and not negative"
)]
pub(crate) fn progress_text(job: &Job) -> String {
    let done = job.done.load(Ordering::Relaxed).min(job.total);
    let percent = done as f64 * 100.0 / job.total.max(1) as f64;
    let rate = job.rate();
    let left = if rate > 0.0 {
        let secs = (job.total - done) as f64 / rate;
        format!(
            ", about {} left",
            super::restart::duration_text(secs as u64)
        )
    } else {
        String::new()
    };
    let paused = if job.paused.load(Ordering::Relaxed) {
        ", paused"
    } else {
        ""
    };
    format!(
        "Pregenerating {}: {percent:.1}% ({done}/{} chunks, {rate:.1} chunks/s{left}{paused})",
        job.dimension, job.total
    )
}

/// Ends a pregeneration: off the list, `WORLD_PREGEN_FINISH`, a line for who started it.
fn finish(global: &Global, job: Arc<Job>, finished: bool) {
    let Some(handle) = global.handle.get() else {
        return;
    };
    handle.run_global(move |server: &mut Server| {
        let global = Arc::clone(server.global_arc());
        global.operator.pregen.remove(&job);
        global.operator.pregen.save(global.operator.dir());
        super::events::pregen(&global, job.event(), Some(finished));
        let done = job.done.load(Ordering::Relaxed).min(job.total);
        let line = if finished {
            Component::translatable_args(
                "soulshale.command.pregen.finished",
                vec![
                    Arg::String(job.dimension.clone()),
                    Arg::String(done.to_string()),
                ],
            )
            .fallback("Pregeneration of %s finished: %s chunks")
            .color(Color::Named(NamedColor::Green))
        } else {
            Component::translatable_args(
                "soulshale.command.pregen.cancelled",
                vec![
                    Arg::String(job.dimension.clone()),
                    Arg::String(done.to_string()),
                    Arg::String(job.total.to_string()),
                ],
            )
            .fallback("Pregeneration of %s cancelled after %s of %s chunks")
            .color(Color::Named(NamedColor::Yellow))
        };
        log::info!("{}", global.console_text(&line));
        if let Some(source) = &job.source
            && !matches!(source.kind, crate::commands::SourceKind::Console)
        {
            source.send_system(&global, line);
        }
    });
}
