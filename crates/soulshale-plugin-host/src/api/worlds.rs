//! The v1 world, block and chunk functions on the ABI 2 traits ([`crate::v2`]): v1 names a
//! world by its index, so these build the world's current handle.

use soulshale_abi::v2::status as codes;
use soulshale_abi::{self as abi, Status, status};

use super::{arg, block_box, ctx, on_world, str, str_checked, write, write_sink, write_str};
use crate::v2::{self, Caller, Error};
use crate::{Inner, Plugin, WorldAccess};

/// The v1 status of an ABI 2 error: codes ABI 1 lacks become the one it used for them.
pub(crate) fn v1_status(e: &Error) -> Status {
    match e.code {
        codes::NOT_LOADED => status::NOT_FOUND,
        codes::LIMIT | codes::DENIED => status::ERROR,
        codes::BUFFER_TOO_SMALL => status::INVALID_ARGUMENT,
        code => code,
    }
}

/// Turns an ABI 2 result into a v1 status.
pub(crate) fn v1_done(r: v2::Result<()>) -> Status {
    r.err().map_or(status::OK, |e| v1_status(&e))
}

/// Writes an ABI 2 result to a v1 output.
pub(crate) fn v1_write<T>(out: *mut T, r: v2::Result<T>) -> Status {
    match r {
        Ok(v) => write(out, v),
        Err(e) => v1_status(&e),
    }
}

/// Runs a server function of a v1 call: the server and the calling plugin.
pub(crate) fn on_server(
    id: abi::PluginId,
    f: impl FnOnce(&dyn v2::Server, &Caller<'_>) -> Status,
) -> Status {
    super::with(
        id,
        |inner: &std::sync::Arc<Inner>, plugin: &std::sync::Arc<Plugin>| match inner.server() {
            Some(server) => f(server.v2(), &Caller::new(plugin)),
            None => status::WRONG_PHASE,
        },
    )
}

/// The current handle of the world with index `index`.
pub(crate) fn handle(
    server: &dyn v2::Server,
    caller: Caller<'_>,
    index: u32,
) -> Option<abi::v2::WorldHandle> {
    let mut found = None;
    let _ = v2::WorldsGlobal::list(server, &caller, &mut |h: &abi::v2::WorldHandle| {
        if h.index == index {
            found = Some(*h);
        }
    });
    found
}

/// The current handle of world `index` for a v1 call with the context `raw`.
pub(crate) fn current(raw: *mut abi::Context, index: u32) -> abi::v2::WorldHandle {
    // SAFETY: the plugin passes the context of the running callback; it is released at once.
    let server = unsafe { super::ctx(raw) }
        .and_then(|ctx| crate::Inner::resolve(ctx.plugin.abi_id))
        .and_then(|(inner, _)| inner.server().cloned());
    match server {
        Some(server) => v2::world_handle(server.v2(), index),
        None => abi::v2::WorldHandle {
            index,
            generation: 0,
        },
    }
}

/// Runs a world function of a v1 call on the owned world `world` with its handle.
pub(crate) fn on_v2_world(
    raw: *mut abi::Context,
    world: u32,
    f: impl FnOnce(&mut dyn v2::World, abi::v2::WorldHandle) -> Status,
) -> Status {
    on_world(raw, world, |w: &mut dyn WorldAccess| {
        let w = w.v2();
        let handle = w.handle();
        f(w, handle)
    })
}

/// Writes a string result of ABI 2 to a v1 buffer.
pub(crate) fn v1_write_str(out: *mut abi::StrBuf, r: v2::Result<String>) -> Status {
    match r {
        Ok(s) => write_str(out, &s),
        Err(e) => v1_status(&e),
    }
}

pub(crate) unsafe extern "C" fn world_name(
    id: abi::PluginId,
    world: u32,
    out: *mut abi::StrBuf,
) -> Status {
    on_server(id, |server, caller| {
        let Some(world) = handle(server, *caller, world) else {
            return status::NOT_FOUND;
        };
        let mut name = String::new();
        let info = v2::WorldsGlobal::info(server, caller, world, &mut |info| {
            // SAFETY: the server's strings are valid for the call.
            unsafe { str(info.dimension) }.clone_into(&mut name);
        });
        match info {
            Ok(()) => write_str(out, &name),
            Err(e) => v1_status(&e),
        }
    })
}

pub(crate) unsafe extern "C" fn block_state_id(
    id: abi::PluginId,
    state: abi::Str,
    out: *mut u32,
) -> Status {
    on_server(id, |server, caller| {
        // SAFETY: the plugin's string is valid for the call.
        let state = unsafe { str(state) };
        v1_write(out, v2::BlocksGlobal::parse_state(server, caller, state))
    })
}

pub(crate) unsafe extern "C" fn block_state_name(
    id: abi::PluginId,
    state: u32,
    out: *mut abi::StrBuf,
) -> Status {
    on_server(id, |server, caller| {
        v1_write_str(out, v2::BlocksGlobal::state_text(server, caller, state))
    })
}

pub(crate) unsafe extern "C" fn block_get(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    out: *mut abi::StrBuf,
) -> Status {
    let mut state = 0;
    let s = on_v2_world(raw, world, |w, h| {
        v1_write(&raw mut state, v2::BlocksRead::get(w, h, pos))
    });
    if s != status::OK {
        return s;
    }
    let Some(id) = plugin_of(raw) else {
        return status::INVALID_ARGUMENT;
    };
    on_server(id, |server, caller| {
        v1_write_str(out, v2::BlocksGlobal::state_text(server, caller, state))
    })
}

pub(crate) unsafe extern "C" fn block_set(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    state: abi::Str,
) -> Status {
    let Some(id) = plugin_of(raw) else {
        return status::INVALID_ARGUMENT;
    };
    let mut parsed = 0;
    let s = on_server(id, |server, caller| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(state) = (unsafe { str_checked(state) }) else {
            return status::INVALID_ARGUMENT;
        };
        v1_write(
            &raw mut parsed,
            v2::BlocksGlobal::parse_state(server, caller, state),
        )
    });
    if s != status::OK {
        return s;
    }
    on_v2_world(raw, world, |w, h| {
        let set = v2::BlocksWrite::set(w, h, pos, parsed, abi::v2::blocks::set_mode::UPDATE);
        v1_done(set.map(drop))
    })
}

pub(crate) unsafe extern "C" fn block_get_id(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    out: *mut u32,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        v1_write(out, v2::BlocksRead::get(w, h, pos))
    })
}

pub(crate) unsafe extern "C" fn block_set_id(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    state: u32,
    mode: u32,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        v1_done(v2::BlocksWrite::set(w, h, pos, state, mode).map(drop))
    })
}

pub(crate) unsafe extern "C" fn blocks_get(
    raw: *mut abi::Context,
    world: u32,
    area: *const abi::BlockBox,
    out: *mut u32,
    cap: usize,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        let Some((_, volume)) = block_box(area) else {
            return status::INVALID_ARGUMENT;
        };
        if out.is_null() || cap < volume {
            return status::INVALID_ARGUMENT;
        }
        // SAFETY: the plugin passes `cap` writable entries; checked by `block_box`.
        let (out, area) = unsafe { (std::slice::from_raw_parts_mut(out, volume), *area) };
        v1_done(v2::BlocksRead::get_box(w, h, area, out))
    })
}

pub(crate) unsafe extern "C" fn blocks_set(
    raw: *mut abi::Context,
    world: u32,
    area: *const abi::BlockBox,
    states: *const u32,
    len: usize,
    mode: u32,
    changed: *mut usize,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        let Some((_, volume)) = block_box(area) else {
            return status::INVALID_ARGUMENT;
        };
        if states.is_null() || len != volume || changed.is_null() {
            return status::INVALID_ARGUMENT;
        }
        // SAFETY: the plugin passes `len` readable entries; checked by `block_box`.
        let (states, area) = unsafe { (std::slice::from_raw_parts(states, len), *area) };
        match v2::BlocksWrite::set_box(w, h, area, states, mode) {
            Ok(n) => write(changed, usize::try_from(n).unwrap_or(usize::MAX)),
            Err(e) => v1_status(&e),
        }
    })
}

pub(crate) unsafe extern "C" fn world_time(id: abi::PluginId, world: u32, out: *mut i64) -> Status {
    on_server(id, |server, caller| match handle(server, *caller, world) {
        Some(world) => v1_write(out, v2::WorldsGlobal::time(server, caller, world)),
        None => status::NOT_FOUND,
    })
}

pub(crate) unsafe extern "C" fn world_set_time(id: abi::PluginId, world: u32, time: i64) -> Status {
    on_server(id, |server, caller| match handle(server, *caller, world) {
        Some(world) => v1_done(v2::WorldsGlobal::set_time(server, caller, world, time)),
        None => status::NOT_FOUND,
    })
}

pub(crate) unsafe extern "C" fn world_set_weather(
    id: abi::PluginId,
    kind: u32,
    duration: i32,
) -> Status {
    on_server(id, |server, caller| match handle(server, *caller, 0) {
        Some(world) => v1_done(v2::WorldsGlobal::set_weather(
            server, caller, world, kind, duration,
        )),
        None => status::NOT_FOUND,
    })
}

pub(crate) unsafe extern "C" fn world_weather(
    id: abi::PluginId,
    world: u32,
    out: *mut abi::WeatherInfo,
) -> Status {
    on_server(id, |server, caller| {
        let Some(world) = handle(server, *caller, world) else {
            return status::NOT_FOUND;
        };
        let weather = v2::WorldsGlobal::weather(server, caller, world).map(|w| abi::WeatherInfo {
            size: abi::size_of::<abi::WeatherInfo>(),
            weather: w.weather,
            rain_time: w.rain_time,
            thunder_time: w.thunder_time,
            clear_time: w.clear_time,
        });
        v1_write(out, weather)
    })
}

pub(crate) unsafe extern "C" fn game_rule_get(
    id: abi::PluginId,
    name: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    on_server(id, |server, caller| {
        let (Ok(name), Some(world)) = (arg(name), handle(server, *caller, 0)) else {
            return status::INVALID_ARGUMENT;
        };
        v1_write_str(
            out,
            v2::WorldsGlobal::game_rule(server, caller, world, name),
        )
    })
}

pub(crate) unsafe extern "C" fn game_rule_set(
    id: abi::PluginId,
    name: abi::Str,
    value: abi::Str,
) -> Status {
    on_server(id, |server, caller| {
        let (Ok(name), Ok(value), Some(world)) =
            (arg(name), arg(value), handle(server, *caller, 0))
        else {
            return status::INVALID_ARGUMENT;
        };
        v1_done(v2::WorldsGlobal::set_game_rule(
            server, caller, world, name, value,
        ))
    })
}

pub(crate) unsafe extern "C" fn world_spawn(
    raw: *mut abi::Context,
    world: u32,
    out: *mut abi::Location,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        let spawn = v2::WorldsRead::spawn(w, h).map(|l| abi::Location {
            world: l.world.index,
            pos: l.pos,
            yaw: l.yaw,
            pitch: l.pitch,
        });
        v1_write(out, spawn)
    })
}

pub(crate) unsafe extern "C" fn chunk_load(
    raw: *mut abi::Context,
    world: u32,
    x: i32,
    z: i32,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        v1_done(v2::ChunksWrite::load(w, h, x, z))
    })
}

pub(crate) unsafe extern "C" fn world_set_spawn(
    raw: *mut abi::Context,
    world: u32,
    to: *const abi::Location,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(to) = (unsafe { to.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        let to = abi::v2::Location {
            world: h,
            pos: to.pos,
            yaw: to.yaw,
            pitch: to.pitch,
        };
        v1_done(v2::WorldsWrite::set_spawn(w, h, &to))
    })
}

/// `chunk_capture` (ABI 1.25): a chunk captured on its world's owner for another thread.
pub(crate) unsafe extern "C" fn chunk_capture(
    raw: *mut abi::Context,
    world: u32,
    x: i32,
    z: i32,
    out: *mut u64,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        v1_write(out, v2::ChunksRead::capture(w, h, x, z))
    })
}

/// `chunk_capture_nbt` (ABI 1.25): completes a capture into chunk NBT (any thread but an owner).
pub(crate) unsafe extern "C" fn chunk_capture_nbt(
    id: abi::PluginId,
    handle: u64,
    sink: *const abi::ByteSink,
) -> Status {
    on_server(id, |server, caller| {
        match v2::ChunksGlobal::capture_nbt(server, caller, handle) {
            Ok(bytes) => write_sink(sink, &bytes),
            Err(e) => v1_status(&e),
        }
    })
}

pub(crate) unsafe extern "C" fn block_entity_nbt(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    sink: *const abi::ByteSink,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        match v2::BlocksRead::entity_nbt(w, h, pos) {
            Ok(text) => write_sink(sink, text.as_bytes()),
            Err(e) => v1_status(&e),
        }
    })
}

pub(crate) unsafe extern "C" fn block_entity_merge(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    nbt: abi::Str,
) -> Status {
    on_v2_world(raw, world, |w, h| match arg(nbt) {
        Ok(text) if text.len() <= abi::limits::MAX_SNBT as usize => {
            v1_done(v2::BlocksWrite::merge_entity_nbt(w, h, pos, text))
        }
        _ => status::INVALID_ARGUMENT,
    })
}

/// The plugin of a running callback's context.
fn plugin_of(raw: *mut abi::Context) -> Option<abi::PluginId> {
    // SAFETY: the plugin passes the context of the running callback.
    unsafe { ctx(raw) }.map(|c| c.plugin.abi_id)
}
