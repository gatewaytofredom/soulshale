//! The frozen ABI 1.30 adapter: the C functions of [`abi::HostApi`] on top of the ABI 2 traits.
//!
//! Every function catches panics of the host (a panic must not unwind into plugin code) and
//! checks its pointers. Thread-safe functions resolve the calling plugin from its id;
//! owner-bound functions read the [`CallCtx`] the host passed to the current callback.

use std::ffi::c_void;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, PoisonError};

use soulshale_abi::{self as abi, Status, status};

macro_rules! server {
    ($inner:expr) => {
        match $inner.server() {
            Some(server) => server,
            None => return status::WRONG_PHASE,
        }
    };
}

pub(crate) mod batch;
mod data;
mod entities;
mod goal;
pub(crate) mod lifecycle;
mod players;
mod scoreboard;
mod stacks;
mod v16;
pub(crate) mod v18;
mod v27;
mod v28;
mod worlds;
#[allow(
    clippy::wildcard_imports,
    reason = "the table names every function of the area"
)]
use data::*;
use entities::{
    entities_in_box, entities_near, entity_data_get, entity_data_keys, entity_data_remove,
    entity_data_set, entity_effect_add, entity_effect_remove, entity_location, entity_nbt,
    entity_nbt_merge, entity_remove, entity_set_velocity, entity_spawn, entity_teleport,
    entity_type, player_get, player_position, player_set,
};
#[allow(
    clippy::wildcard_imports,
    reason = "the table names every function of the area"
)]
use lifecycle::*;
#[allow(
    clippy::wildcard_imports,
    reason = "the table names every function of the area"
)]
use players::*;
#[allow(
    clippy::wildcard_imports,
    reason = "the table names every function of the area"
)]
use scoreboard::*;
use stacks::{
    entity_item_get, entity_item_set, item_component, item_data_get, item_data_keys,
    item_data_remove, item_data_set, item_set_component, lines, menu_close, menu_item, menu_open,
    menu_set_item, player_give, server_items, v1_status, write_lines,
};
#[allow(
    clippy::wildcard_imports,
    reason = "the table names every function of the area"
)]
use v16::*;
#[allow(
    clippy::wildcard_imports,
    reason = "the table names every function of the area"
)]
use v18::*;
#[allow(
    clippy::wildcard_imports,
    reason = "the table names every function of the area"
)]
use v27::*;
use worlds::{
    block_entity_merge, block_entity_nbt, block_get, block_get_id, block_set, block_set_id,
    block_state_id, block_state_name, blocks_get, blocks_set, chunk_capture, chunk_capture_nbt,
    chunk_load, game_rule_get, game_rule_set, world_name, world_set_spawn, world_set_time,
    world_set_weather, world_spawn, world_time, world_weather,
};

use crate::context::{ctx, reborrow, str, str_checked};
use crate::v2::{
    BedrockGlobal, BossBarsGlobal, HostingGlobal, PlayersGlobal, PlayersRead, PlayersWrite,
    ScoreboardGlobal, ServerGlobal,
};
use crate::{BlockBox, Inner, Plugin, Text};

/// The table every plugin gets in `load`.
pub(crate) static HOST_API: abi::HostApi = abi::HostApi {
    size: abi::size_of::<abi::HostApi>(),
    abi_major: abi::ABI_MAJOR,
    abi_minor: abi::ABI_MINOR,
    log,
    data_dir,
    config_load,
    config_string,
    config_int,
    config_float,
    config_bool,
    server_rule,
    online_players,
    player_name,
    player_world,
    player_send_message,
    player_kick,
    player_has_permission,
    broadcast_message,
    world_name,
    block_state_id,
    run_command,
    schedule,
    cancel_task,
    subscribe,
    register_command,
    set_permission_provider,
    provide_chunk_generator,
    owner_world,
    block_get,
    block_set,
    player_position,
    player_set_tab_list,
    block_state_name,
    block_get_id,
    block_set_id,
    blocks_get,
    blocks_set,
    player_send_action_bar,
    player_send_title,
    entity_data_get,
    entity_data_set,
    entity_data_remove,
    entity_data_keys,
    subscribe_flags,
    unsubscribe,
    event_register,
    event_fire,
    service_register,
    service_unregister,
    service_get,
    plugin_list,
    config_set,
    config_save,
    config_toml,
    permission_register,
    player_info,
    player_address,
    player_play_sound,
    player_stop_sound,
    player_spawn_particle,
    player_transfer,
    register_channel,
    player_send_plugin_message,
    objective_add,
    objective_remove,
    objective_display,
    score_get,
    score_set,
    score_reset,
    team_add,
    team_remove,
    team_join,
    team_leave,
    team_modify,
    team_of,
    bossbar_create,
    bossbar_remove,
    bossbar_set,
    bossbar_set_name,
    bossbar_player,
    server_stats,
    server_set_motd,
    access_set,
    access_get,
    world_time,
    world_set_time,
    world_set_weather,
    game_rule_get,
    game_rule_set,
    player_get,
    player_set,
    entity_location,
    entity_type,
    entity_teleport,
    entity_set_velocity,
    entity_spawn,
    entity_remove,
    entities_near,
    entity_nbt,
    entity_nbt_merge,
    entity_effect_add,
    entity_effect_remove,
    player_give,
    entity_item_get,
    entity_item_set,
    block_entity_nbt,
    block_entity_merge,
    advancement_set,
    advancement_done,
    entity_get,
    entity_set,
    entity_name,
    entity_set_name,
    entity_passengers,
    entity_vehicle,
    entity_mount,
    entity_dismount,
    entity_attribute,
    entity_attribute_set_base,
    entity_attribute_modifier,
    mob_target,
    mob_set_target,
    mob_navigate,
    mob_goal_add,
    mob_goal_remove,
    mob_goals_clear,
    biome_get,
    biome_set,
    light_get,
    chunk_state,
    chunk_force_load,
    chunk_ticket,
    border_get,
    border_set,
    explode,
    raytrace,
    provide_chunk_populator,
    menu_open,
    menu_item,
    menu_set_item,
    menu_close,
    item_component,
    item_set_component,
    item_data_get,
    item_data_set,
    item_data_remove,
    item_data_keys,
    packet_subscribe,
    packet_unsubscribe,
    packet_id,
    packet_name,
    packet_send,
    protocol_version,
    world_create,
    world_load,
    world_unload,
    world_count,
    world_info,
    player_move,
    packet_receive,
    entities_in_box,
    entity_type_name,
    block_type_info,
    item_type_info,
    registry_entries,
    registry_tag,
    player_update_commands,
    set_hosted_plugins,
    vanilla_server_jar,
    entity_ids_reserve,
    data_packs,
    register_generator,
    world_weather,
    player_statistic,
    player_set_statistic,
    team_list,
    team_info,
    bossbar_list,
    bossbar_info,
    world_open,
    world_spawn,
    world_set_spawn,
    chunk_load,
    entity_viewers,
    entity_attribute_modifiers,
    bedrock_player,
    bedrock_send_form,
    player_data_load,
    player_data_save,
    registry_entry,
    chunk_capture,
    chunk_capture_nbt,
    chunk_read: batch::chunk_read,
    chunk_write: batch::chunk_write,
    npc_spawn,
    npc_set_profile,
    mob_move_to,
    entity_attack,
    collision_boxes: v28::collision_boxes,
    box_check: v28::box_check,
    collide_move: v28::collide_move,
    player_state: v28::player_state,
    client_info: v28::client_info,
    transaction_subscribe: v28::transaction_subscribe,
    transaction_unsubscribe: v28::transaction_unsubscribe,
    transaction_send: v28::transaction_send,
};

/// Runs `f`, turning a host panic into [`status::ERROR`].
fn guard(f: impl FnOnce() -> Status) -> Status {
    panic::catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        log::error!("A host function panicked; the call failed");
        status::ERROR
    })
}

/// Resolves the calling plugin and runs `f` with it.
fn with(id: abi::PluginId, f: impl FnOnce(&Arc<Inner>, &Arc<Plugin>) -> Status) -> Status {
    guard(|| match Inner::resolve(id) {
        Some((inner, plugin)) => f(&inner, &plugin),
        None => status::INVALID_ARGUMENT,
    })
}

/// Writes a string into a caller buffer (see [`abi::StrBuf`]).
fn write_str(out: *mut abi::StrBuf, s: &str) -> Status {
    // SAFETY: the plugin passes a valid buffer record or null.
    let Some(out) = (unsafe { out.as_mut() }) else {
        return status::INVALID_ARGUMENT;
    };
    let n = s.len().min(out.cap);
    if n > 0 && !out.ptr.is_null() {
        // SAFETY: the buffer has `cap` writable bytes.
        unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), out.ptr, n) };
    }
    out.len = s.len();
    status::OK
}

/// Writes a value to an output pointer.
fn write<T>(out: *mut T, value: T) -> Status {
    if out.is_null() {
        return status::INVALID_ARGUMENT;
    }
    // SAFETY: non-null; the plugin passes a valid output for the call.
    unsafe { out.write(value) };
    status::OK
}

fn text<'a>(s: abi::Str, format: u32) -> Option<Text<'a>> {
    // SAFETY: the plugin's string is valid for the call.
    let s = unsafe { str_checked(s) }?;
    match format {
        abi::text_format::PLAIN => Some(Text::Plain(s)),
        abi::text_format::JSON => Some(Text::Json(s)),
        _ => None,
    }
}

/// Runs a v1 function of the calling plugin on the server's ABI 2 side (the v1 adapter).
fn on_server_v2(
    id: abi::PluginId,
    f: impl FnOnce(&dyn crate::v2::Server, &crate::v2::Caller<'_>) -> Status,
) -> Status {
    with(id, |inner, plugin| {
        f(server!(inner).api(), &crate::v2::Caller::new(plugin))
    })
}

/// The status of a result of the ABI 2 side.
fn v2_done<T>(r: crate::v2::Result<T>) -> Status {
    r.err().map_or(status::OK, |e| e.code)
}

/// A v2 text record of a plugin's v1 text and format.
fn v2_text(text: abi::Str, format: u32) -> abi::v2::Text {
    abi::v2::Text { text, format }
}

/// Runs `f` with `world` when the context owns it: the world a callback runs on, or any
/// loaded world for a callback of the global owner; else [`status::WRONG_OWNER`].
fn with_owned(
    raw: *mut abi::Context,
    world: u32,
    f: impl FnOnce(&mut dyn crate::v2::World) -> Status,
) -> Status {
    // SAFETY: the plugin passes the context of the running callback.
    let Some(mut ctx) = (unsafe { ctx(raw) }) else {
        return status::INVALID_ARGUMENT;
    };
    if let Some(w) = ctx.world.as_deref_mut()
        && w.handle().index == world
    {
        return f(w);
    }
    let Some(worlds) = ctx.worlds.as_deref_mut() else {
        return status::WRONG_OWNER;
    };
    let mut f = Some(f);
    worlds.with_world(world, &mut |w| f.take().map_or(status::ERROR, |f| f(w)))
}

/// The box behind `area` and its volume, if it is valid and not larger than
/// [`abi::limits::MAX_BOX_VOLUME`].
fn block_box(area: *const abi::BlockBox) -> Option<(BlockBox, usize)> {
    // SAFETY: the plugin passes a valid record or null.
    let area = unsafe { area.as_ref() }?;
    let (min, max) = (area.min, area.max);
    let size = |lo: i32, hi: i32| (hi >= lo).then(|| u64::from(hi.abs_diff(lo)) + 1);
    let volume = size(min.x, max.x)? * size(min.y, max.y)? * size(min.z, max.z)?;
    if volume > u64::from(abi::limits::MAX_BOX_VOLUME) {
        return None;
    }
    let area = BlockBox {
        min: [min.x, min.y, min.z],
        max: [max.x, max.y, max.z],
    };
    Some((area, usize::try_from(volume).ok()?))
}

/// A [`abi::ByteSinkFn`] that appends to the `Vec<u8>` behind `state`.
pub(crate) unsafe extern "C" fn collect_bytes(state: *mut c_void, data: abi::Bytes) {
    let _ = guard(|| {
        // SAFETY: the host passes its own `Vec<u8>` as state for the call.
        let Some(out) = (unsafe { state.cast::<Vec<u8>>().as_mut() }) else {
            return status::INVALID_ARGUMENT;
        };
        if data.len > 0 && !data.ptr.is_null() {
            // SAFETY: the plugin passes bytes valid for the call.
            out.extend_from_slice(unsafe { std::slice::from_raw_parts(data.ptr, data.len) });
        }
        status::OK
    });
}

/// The full persistent data key of a plugin's key ([`crate::v2::persistent::qualified_key`]).
fn data_key(plugin: &Plugin, key: abi::Str) -> Option<String> {
    // SAFETY: the plugin's string is valid for the call.
    let key = unsafe { str_checked(key) }?;
    crate::v2::persistent::qualified_key(plugin.id(), key)
}

/// Hands bytes to a plugin's sink.
fn write_sink(sink: *const abi::ByteSink, data: &[u8]) -> Status {
    // SAFETY: the plugin passes a valid sink record or null.
    let Some(sink) = (unsafe { sink.as_ref() }) else {
        return status::INVALID_ARGUMENT;
    };
    // SAFETY: the plugin's sink copies the bytes before it returns.
    unsafe { (sink.write)(sink.state, abi::Bytes::new(data)) };
    status::OK
}

// ---- ABI 1.5 ----

/// Borrowed bytes as a slice; `None` for a null pointer with a length.
///
/// # Safety
///
/// `b` must point to `b.len` readable bytes that outlive `'a`.
unsafe fn bytes<'a>(b: abi::Bytes) -> Option<&'a [u8]> {
    if b.len == 0 {
        return Some(&[]);
    }
    if b.ptr.is_null() {
        return None;
    }
    // SAFETY: guaranteed by the caller.
    Some(unsafe { std::slice::from_raw_parts(b.ptr, b.len) })
}

/// A plugin string, `INVALID_ARGUMENT` for bad UTF-8.
fn arg<'a>(s: abi::Str) -> Result<&'a str, Status> {
    // SAFETY: the plugin's string is valid for the call.
    unsafe { str_checked(s) }.ok_or(status::INVALID_ARGUMENT)
}

/// A plugin string, `None` when empty.
fn opt_arg<'a>(s: abi::Str) -> Result<Option<&'a str>, Status> {
    arg(s).map(|s| (!s.is_empty()).then_some(s))
}

/// A text with its format, `INVALID_ARGUMENT` for bad UTF-8 or an unknown format.
fn text_arg<'a>(s: abi::Str, format: u32) -> Result<Text<'a>, Status> {
    text(s, format).ok_or(status::INVALID_ARGUMENT)
}

/// Turns a `Result` into a status.
/// The status of a host result (ABI 1 has no messages).
pub(crate) fn status_of(result: crate::v2::Result<()>) -> Status {
    result.err().map_or(status::OK, |e| e.code)
}

/// The status of an ABI 2 result: `f` of its value, or its error's code.
pub(crate) fn v2_status<T>(r: crate::v2::Result<T>, f: impl FnOnce(T) -> Status) -> Status {
    match r {
        Ok(v) => f(v),
        Err(e) => e.code,
    }
}

/// Parses an SNBT compound of a plugin (empty text: an empty compound).
fn snbt(s: abi::Str) -> Result<soulshale_nbt::Compound, Status> {
    let text = arg(s)?;
    if text.len() > abi::limits::MAX_SNBT as usize {
        return Err(status::INVALID_ARGUMENT);
    }
    if text.trim().is_empty() {
        return Ok(soulshale_nbt::Compound::new());
    }
    soulshale_nbt::snbt::parse_compound(text).map_err(|_| status::INVALID_ARGUMENT)
}

/// A full resource location of a plugin's key (its id as default namespace).
fn key_arg(plugin: &Plugin, key: abi::Str) -> Result<String, Status> {
    data_key(plugin, key).ok_or(status::INVALID_ARGUMENT)
}

/// A non-empty name of a plugin (objective, holder, team, entity type).
fn name_arg<'a>(s: abi::Str) -> Result<&'a str, Status> {
    match arg(s) {
        Ok(n) if !n.is_empty() && n.len() <= 32767 => Ok(n),
        _ => Err(status::INVALID_ARGUMENT),
    }
}

/// Runs `f` on the owned world of a context call (host panics turned into an error).
fn on_world(
    raw: *mut abi::Context,
    world: u32,
    f: impl FnOnce(&mut dyn crate::v2::World) -> Status,
) -> Status {
    guard(|| with_owned(raw, world, f))
}
