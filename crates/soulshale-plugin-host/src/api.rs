//! The host's C functions ([`abi::HostApi`]) and the per-call context.
//!
//! Every function catches panics of the host (a panic must not unwind into plugin code) and
//! checks its pointers. Thread-safe functions resolve the calling plugin from its id;
//! owner-bound functions read the [`CallCtx`] the host passed to the current callback.

use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Arc, PoisonError};

use soulshale_abi::{self as abi, Status, status};

use soulshale_nbt::Tag;

mod batch;
mod v16;
mod v18;
mod v27;
mod v28;
use v16::*;
use v18::*;
use v27::*;

use crate::v2::{
    BedrockGlobal, BossBarsGlobal, HostingGlobal, PlayersGlobal, PlayersRead, PlayersWrite,
    ScoreboardGlobal, ServerGlobal,
};
use crate::{BlockBox, GlobalWorlds, Inner, Location, Plugin, SetMode, Text, WorldAccess};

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

/// What a callback may touch: when the call runs on a world's owner, that world; when it runs
/// on the global owner, every loaded world.
pub(crate) struct CallCtx<'w, 'p> {
    pub(crate) world: Option<&'w mut dyn WorldAccess>,
    /// Every loaded world, for a callback of the global owner.
    pub(crate) worlds: Option<&'w mut dyn GlobalWorlds>,
    /// The plugin called.
    pub(crate) plugin: &'p Plugin,
}

impl<'w, 'p> CallCtx<'w, 'p> {
    pub(crate) fn new(world: Option<&'w mut dyn WorldAccess>, plugin: &'p Plugin) -> Self {
        CallCtx {
            world,
            worlds: None,
            plugin,
        }
    }

    /// A context of the global owner, with every loaded world.
    pub(crate) fn global(worlds: &'w mut dyn GlobalWorlds, plugin: &'p Plugin) -> Self {
        CallCtx {
            world: None,
            worlds: Some(worlds),
            plugin,
        }
    }

    /// The context of a plugin's `enable` or `disable`: the exclusive owner with every world
    /// for plugins that ask for it (all of ABI 1), the global owner without worlds otherwise.
    pub(crate) fn lifecycle(worlds: &'w mut dyn GlobalWorlds, plugin: &'p Plugin) -> Self {
        if plugin.info.exclusive_lifecycle() {
            CallCtx::global(worlds, plugin)
        } else {
            CallCtx {
                world: None,
                worlds: None,
                plugin,
            }
        }
    }

    /// The pointer handed to the plugin; valid until `self` is dropped, which host functions
    /// check ([`ctx`]).
    pub(crate) fn as_raw(&mut self) -> *mut abi::Context {
        let raw = std::ptr::from_mut(self);
        LIVE.with_borrow_mut(|live| live.push(raw.addr()));
        raw.cast()
    }
}

impl Drop for CallCtx<'_, '_> {
    fn drop(&mut self) {
        let addr = std::ptr::from_mut(self).addr();
        LIVE.with_borrow_mut(|live| {
            if let Some(i) = live.iter().rposition(|&a| a == addr) {
                live.swap_remove(i);
            }
        });
    }
}

thread_local! {
    /// The contexts handed to callbacks of this thread that are still running ([`ctx`]).
    static LIVE: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// The contexts host functions of this thread hold right now ([`ctx`]).
    static IN_USE: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// A context a host function holds; [`ctx`] refuses it to others until dropped.
pub(crate) struct CtxRef<'a> {
    ctx: &'a mut CallCtx<'a, 'a>,
}

impl<'a> std::ops::Deref for CtxRef<'a> {
    type Target = CallCtx<'a, 'a>;

    fn deref(&self) -> &Self::Target {
        self.ctx
    }
}

impl std::ops::DerefMut for CtxRef<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.ctx
    }
}

impl Drop for CtxRef<'_> {
    fn drop(&mut self) {
        let addr = std::ptr::from_mut(&mut *self.ctx).addr();
        IN_USE.with_borrow_mut(|held| {
            if let Some(i) = held.iter().rposition(|&a| a == addr) {
                held.swap_remove(i);
            }
        });
    }
}

/// The context of the current callback; `None` for null and for a context a host function
/// of this thread holds already (an outer call's context used inside a nested handler, see
/// [`abi::subscribe_flag::NESTED`]): that would be a second mutable borrow of its world.
///
/// # Safety
///
/// `raw` must be null or come from [`CallCtx::as_raw`] of a context that is still borrowed by
/// a running callback of this thread.
pub(crate) unsafe fn ctx<'a>(raw: *mut abi::Context) -> Option<CtxRef<'a>> {
    let addr = raw.addr();
    if raw.is_null()
        || !LIVE.with_borrow(|live| live.contains(&addr))
        || IN_USE.with_borrow(|held| held.contains(&addr))
    {
        return None;
    }
    // SAFETY: guaranteed by the caller; no host function of this thread holds it.
    let ctx = unsafe { raw.cast::<CallCtx<'a, 'a>>().as_mut() }?;
    IN_USE.with_borrow_mut(|held| held.push(addr));
    Some(CtxRef { ctx })
}

/// Reborrows an optional world for one call.
pub(crate) fn reborrow<'s>(
    world: &'s mut Option<&mut dyn WorldAccess>,
) -> Option<&'s mut dyn WorldAccess> {
    match world {
        Some(w) => Some(&mut **w),
        None => None,
    }
}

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

/// A borrowed ABI string as `&str`; `None` for invalid UTF-8.
///
/// # Safety
///
/// `s` must point to `s.len` readable bytes that outlive `'a`.
pub(crate) unsafe fn str_checked<'a>(s: abi::Str) -> Option<&'a str> {
    if s.len == 0 || s.ptr.is_null() {
        return Some("");
    }
    // SAFETY: guaranteed by the caller.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(s.ptr, s.len) }).ok()
}

/// A borrowed ABI string as `&str`; invalid UTF-8 becomes empty.
///
/// # Safety
///
/// As [`str_checked`].
pub(crate) unsafe fn str<'a>(s: abi::Str) -> &'a str {
    // SAFETY: guaranteed by the caller.
    unsafe { str_checked(s) }.unwrap_or_default()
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

/// The server, or `WRONG_PHASE` before it runs.
macro_rules! server {
    ($inner:expr) => {
        match $inner.server() {
            Some(server) => server,
            None => return status::WRONG_PHASE,
        }
    };
}

/// Runs a v1 function of the calling plugin on the server's ABI 2 side (the v1 adapter).
fn on_server_v2(
    id: abi::PluginId,
    f: impl FnOnce(&dyn crate::v2::Server, &crate::v2::Caller<'_>) -> Status,
) -> Status {
    with(id, |inner, plugin| {
        f(server!(inner).v2(), &crate::v2::Caller::new(plugin))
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

unsafe extern "C" fn log(id: abi::PluginId, level: u32, message: abi::Str) {
    let _ = with(id, |_, plugin| {
        let level = match level {
            abi::log_level::ERROR => log::Level::Error,
            abi::log_level::WARN => log::Level::Warn,
            abi::log_level::DEBUG => log::Level::Debug,
            abi::log_level::TRACE => log::Level::Trace,
            _ => log::Level::Info,
        };
        // SAFETY: the plugin's string is valid for the call.
        let message = unsafe { str(message) };
        log::log!(target: "soulshale::plugin", level, "[{}] {message}", plugin.id());
        status::OK
    });
}

unsafe extern "C" fn data_dir(id: abi::PluginId, out: *mut abi::StrBuf) -> Status {
    with(id, |_, plugin| {
        write_str(out, &plugin.data_dir.to_string_lossy())
    })
}

/// Largest plugin config read.
const MAX_CONFIG: u64 = 1024 * 1024;

unsafe extern "C" fn config_load(id: abi::PluginId, defaults: abi::Str) -> Status {
    with(id, |_, plugin| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(defaults) = (unsafe { str_checked(defaults) }) else {
            return status::INVALID_ARGUMENT;
        };
        let path = plugin.data_dir.join("config.toml");
        if !path.exists()
            && !defaults.is_empty()
            && let Err(e) = std::fs::write(&path, defaults)
        {
            log::error!("[{}] Cannot write {}: {e}", plugin.id(), path.display());
            return status::ERROR;
        }
        match read_config(&path) {
            Ok(table) => {
                *plugin.config.lock().unwrap_or_else(PoisonError::into_inner) = Some(table);
                status::OK
            }
            Err(e) => {
                log::error!("[{}] {}: {e}", plugin.id(), path.display());
                status::INVALID_ARGUMENT
            }
        }
    })
}

fn read_config(path: &Path) -> Result<toml::Table, String> {
    use std::io::Read as _;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(toml::Table::new()),
        Err(e) => return Err(e.to_string()),
    };
    let mut text = String::new();
    file.take(MAX_CONFIG)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    text.parse().map_err(|e: toml::de::Error| e.to_string())
}

/// Looks up a dotted key in the plugin's config and converts it with `f`.
fn config_value(
    id: abi::PluginId,
    key: abi::Str,
    f: impl FnOnce(&toml::Value) -> Status,
) -> Status {
    with(id, |_, plugin| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(key) = (unsafe { str_checked(key) }) else {
            return status::INVALID_ARGUMENT;
        };
        let config = plugin.config.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(table) = config.as_ref() else {
            return status::WRONG_PHASE;
        };
        let mut parts = key.split('.');
        let first = parts.next().and_then(|k| table.get(k));
        match parts.try_fold(first, |v, k| Some(v.and_then(|v| v.get(k)))) {
            Some(Some(value)) => f(value),
            _ => status::NOT_FOUND,
        }
    })
}

unsafe extern "C" fn config_string(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    config_value(id, key, |v| match v {
        toml::Value::String(s) => write_str(out, s),
        _ => status::INVALID_ARGUMENT,
    })
}

unsafe extern "C" fn config_int(id: abi::PluginId, key: abi::Str, out: *mut i64) -> Status {
    config_value(id, key, |v| match v {
        toml::Value::Integer(i) => write(out, *i),
        _ => status::INVALID_ARGUMENT,
    })
}

unsafe extern "C" fn config_float(id: abi::PluginId, key: abi::Str, out: *mut f64) -> Status {
    config_value(id, key, |v| match v {
        toml::Value::Float(f) => write(out, *f),
        toml::Value::Integer(i) => write(out, *i as f64),
        _ => status::INVALID_ARGUMENT,
    })
}

unsafe extern "C" fn config_bool(id: abi::PluginId, key: abi::Str, out: *mut u32) -> Status {
    config_value(id, key, |v| match v {
        toml::Value::Boolean(b) => write(out, u32::from(*b)),
        _ => status::INVALID_ARGUMENT,
    })
}

unsafe extern "C" fn server_rule(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    with(id, |inner, _| {
        // SAFETY: the plugin's string is valid for the call.
        let key = unsafe { str(key) };
        match server!(inner).rule(key) {
            Some(value) => write_str(out, &value),
            None => status::NOT_FOUND,
        }
    })
}

unsafe extern "C" fn online_players(
    id: abi::PluginId,
    out: *mut abi::Uuid,
    cap: usize,
    count: *mut usize,
) -> Status {
    on_server_v2(id, |server, caller| {
        let mut players = Vec::new();
        if let Err(e) = PlayersGlobal::online(server, caller, &mut |p| players.push(*p)) {
            return e.code;
        }
        if !out.is_null() {
            for (i, player) in players.iter().take(cap).enumerate() {
                // SAFETY: the buffer has `cap` entries.
                unsafe { out.add(i).write(*player) };
            }
        }
        write(count, players.len())
    })
}

unsafe extern "C" fn player_name(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_server_v2(id, |server, caller| {
        match PlayersGlobal::name(server, caller, player) {
            Ok(name) => write_str(out, &name),
            Err(e) => e.code,
        }
    })
}

unsafe extern "C" fn player_world(id: abi::PluginId, player: abi::Uuid, out: *mut u32) -> Status {
    on_server_v2(id, |server, caller| {
        match PlayersGlobal::info(server, caller, player) {
            Ok(info) => write(out, info.world.index),
            Err(e) => e.code,
        }
    })
}

unsafe extern "C" fn player_send_message(
    id: abi::PluginId,
    player: abi::Uuid,
    message: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text(message, format) {
        Some(text) => v2_done(PlayersGlobal::send_message(server, caller, player, text)),
        None => status::INVALID_ARGUMENT,
    })
}

unsafe extern "C" fn player_kick(
    id: abi::PluginId,
    player: abi::Uuid,
    reason: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text(reason, format) {
        Some(text) => v2_done(PlayersGlobal::kick(server, caller, player, text)),
        None => status::INVALID_ARGUMENT,
    })
}

unsafe extern "C" fn player_set_tab_list(
    id: abi::PluginId,
    player: abi::Uuid,
    header: abi::Str,
    footer: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| {
        let (Some(header), Some(footer)) = (text(header, format), text(footer, format)) else {
            return status::INVALID_ARGUMENT;
        };
        v2_done(PlayersGlobal::set_tab_list(
            server, caller, player, header, footer,
        ))
    })
}

unsafe extern "C" fn player_send_action_bar(
    id: abi::PluginId,
    player: abi::Uuid,
    message: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text(message, format) {
        Some(text) => v2_done(PlayersGlobal::send_action_bar(server, caller, player, text)),
        None => status::INVALID_ARGUMENT,
    })
}

unsafe extern "C" fn player_send_title(
    id: abi::PluginId,
    player: abi::Uuid,
    spec: *const abi::TitleSpec,
) -> Status {
    on_server_v2(id, |server, caller| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        if (spec.size as usize) < size_of::<abi::TitleSpec>() {
            return status::INVALID_ARGUMENT;
        }
        let title = abi::v2::players::TitleSpec {
            size: abi::size_of::<abi::v2::players::TitleSpec>(),
            title: v2_text(spec.title, spec.format),
            subtitle: v2_text(spec.subtitle, spec.format),
            fade_in_ticks: spec.fade_in,
            stay_ticks: spec.stay,
            fade_out_ticks: spec.fade_out,
        };
        v2_done(PlayersGlobal::send_title(server, caller, player, &title))
    })
}

unsafe extern "C" fn player_has_permission(
    id: abi::PluginId,
    player: abi::Uuid,
    node: abi::Str,
    out: *mut u32,
) -> Status {
    with(id, |inner, _| {
        // SAFETY: the plugin's string is valid for the call.
        let node = unsafe { str(node) };
        let operator = server!(inner).is_operator(player.to_u128());
        write(
            out,
            u32::from(has_permission(inner, player.to_u128(), node, operator)),
        )
    })
}

/// The permission provider's answer, or the default (operators have every node).
pub(crate) fn has_permission(inner: &Inner, player: u128, node: &str, operator: bool) -> bool {
    provider_answer(inner, player, node)
        .unwrap_or_else(|| default_permission(inner, node, operator))
}

/// The provider's explicit answer, else a registered default; `None` when nobody decides.
pub(crate) fn permission_answer(
    inner: &Inner,
    player: u128,
    node: &str,
    operator: bool,
) -> Option<bool> {
    provider_answer(inner, player, node).or_else(|| registered_default(inner, node, operator))
}

/// What the permission provider answers, if it decides the node. A `soulshale.command.<sub>`
/// node it does not decide falls back to the node of the old name, `vanillite.command.<sub>`
/// (#480), so existing permission setups keep working.
fn provider_answer(inner: &Inner, player: u128, node: &str) -> Option<bool> {
    provider_answer_exact(inner, player, node).or_else(|| {
        let sub = node.strip_prefix("soulshale.command.")?;
        provider_answer_exact(inner, player, &format!("vanillite.command.{sub}"))
    })
}

/// What the permission provider answers for exactly `node`.
fn provider_answer_exact(inner: &Inner, player: u128, node: &str) -> Option<bool> {
    // Copied out: no lock is held while the provider runs (another thread may wait for it).
    let (plugin, check, user) = {
        let provider = inner
            .permission
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let provider = provider.as_ref()?;
        (
            inner.plugin(provider.plugin)?,
            provider.check,
            provider.user,
        )
    };
    let mut answer = abi::permission::UNDEFINED;
    let s = plugin.call("permission check", || {
        // SAFETY: the provider's function and user data are valid for the life of its library.
        unsafe {
            check(
                user.0,
                abi::Uuid::from_u128(player),
                abi::Str::new(node),
                &mut answer,
            )
        }
    });
    match (s, answer) {
        (status::OK, abi::permission::ALLOW) => Some(true),
        (status::OK, abi::permission::DENY) => Some(false),
        _ => None,
    }
}

/// Who has a node without a provider's answer: its registered default, else operators.
/// Bukkit's command permissions with the default `TRUE` (`CommandPermissions`): everyone has
/// them unless a plugin registers the node otherwise or the permission provider decides.
const DEFAULT_TRUE: [&str; 2] = ["bukkit.command.plugins", "bukkit.command.version"];

fn default_permission(inner: &Inner, node: &str, operator: bool) -> bool {
    registered_default(inner, node, operator)
        .unwrap_or_else(|| DEFAULT_TRUE.contains(&node) || operator)
}

/// The default a plugin registered for a node.
fn registered_default(inner: &Inner, node: &str, operator: bool) -> Option<bool> {
    let defaults = inner
        .permission_defaults
        .read()
        .unwrap_or_else(PoisonError::into_inner);
    match defaults.get(node).copied()? {
        abi::permission_default::TRUE => Some(true),
        abi::permission_default::FALSE => Some(false),
        abi::permission_default::NOT_OP => Some(!operator),
        _ => Some(operator),
    }
}

unsafe extern "C" fn broadcast_message(
    id: abi::PluginId,
    message: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text(message, format) {
        Some(text) => v2_done(ServerGlobal::broadcast(server, caller, text)),
        None => status::INVALID_ARGUMENT,
    })
}

unsafe extern "C" fn world_name(id: abi::PluginId, world: u32, out: *mut abi::StrBuf) -> Status {
    with(id, |inner, _| match server!(inner).world_name(world) {
        Some(name) => write_str(out, &name),
        None => status::NOT_FOUND,
    })
}

unsafe extern "C" fn block_state_id(id: abi::PluginId, state: abi::Str, out: *mut u32) -> Status {
    with(id, |inner, _| {
        // SAFETY: the plugin's string is valid for the call.
        let state = unsafe { str(state) };
        match server!(inner).block_state_id(state) {
            Some(v) => write(out, v),
            None => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn block_state_name(
    id: abi::PluginId,
    state: u32,
    out: *mut abi::StrBuf,
) -> Status {
    with(id, |inner, _| {
        match server!(inner).block_state_name(state) {
            Some(name) => write_str(out, &name),
            None => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn run_command(id: abi::PluginId, command: abi::Str) -> Status {
    with(id, |inner, plugin| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(command) = (unsafe { str_checked(command) }) else {
            return status::INVALID_ARGUMENT;
        };
        log::info!("[{}] runs the console command: {command}", plugin.id());
        server!(inner).run_command(command);
        status::OK
    })
}

unsafe extern "C" fn schedule(
    id: abi::PluginId,
    spec: *const abi::TaskSpec,
    out: *mut u64,
) -> Status {
    if spec.is_null() {
        return status::INVALID_ARGUMENT;
    }
    // SAFETY: non-null; every version of the record starts with `size`.
    let size = unsafe { spec.cast::<u32>().read() } as usize;
    let spec = if size >= size_of::<abi::TaskSpec>() {
        // SAFETY: the plugin passes a record of at least this ABI's size.
        unsafe { *spec }
    } else if size >= std::mem::offset_of!(abi::TaskSpec, retired) {
        // An ABI 1.5 record: everything before `retired`.
        // SAFETY: the plugin passes `size` readable bytes, all fields read lie within them.
        unsafe {
            abi::TaskSpec {
                size: size as u32,
                owner: (&raw const (*spec).owner).read(),
                delay: (&raw const (*spec).delay).read(),
                period: (&raw const (*spec).period).read(),
                run: (&raw const (*spec).run).read(),
                drop: (&raw const (*spec).drop).read(),
                user: (&raw const (*spec).user).read(),
                retired: None,
            }
        }
    } else {
        return status::INVALID_ARGUMENT;
    };
    let spec = &spec;
    let drop_user = || {
        if let Some(drop) = spec.drop {
            // SAFETY: the plugin's drop function for its own user data.
            unsafe { drop(spec.user) };
        }
    };
    let result = with(id, |inner, plugin| {
        match inner.tasks.schedule(inner, plugin, spec) {
            Ok(task) => write(out, task),
            Err(s) => s,
        }
    });
    if result != status::OK {
        drop_user();
    }
    result
}

unsafe extern "C" fn cancel_task(id: abi::PluginId, task: u64) -> Status {
    with(id, |inner, plugin| {
        inner.tasks.cancel(inner, plugin.local, task)
    })
}

unsafe extern "C" fn subscribe(
    id: abi::PluginId,
    kind: u32,
    priority: i32,
    callback: abi::EventFn,
    user: *mut c_void,
) -> Status {
    with(id, |inner, plugin| {
        if !inner.may_register(plugin) {
            return status::WRONG_PHASE;
        }
        inner
            .events
            .add(plugin.local, kind, priority, 0, callback, user)
    })
}

unsafe extern "C" fn register_command(id: abi::PluginId, spec: *const abi::CommandSpec) -> Status {
    with(id, |inner, plugin| {
        // Since ABI 1.12 also after `load`: the server adds the tree in its next tick.
        if !inner.may_register(plugin) && !inner.is_running() {
            return status::WRONG_PHASE;
        }
        // SAFETY: the plugin passes a valid spec or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        inner.commands.register(inner, plugin, spec)
    })
}

unsafe extern "C" fn set_permission_provider(
    id: abi::PluginId,
    check: abi::PermissionFn,
    user: *mut c_void,
) -> Status {
    with(id, |inner, plugin| {
        if !inner.may_register(plugin) {
            return status::WRONG_PHASE;
        }
        let mut provider = inner
            .permission
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(existing) = provider.as_ref()
            && existing.plugin != plugin.local
        {
            let other = inner.plugin(existing.plugin).map(|p| p.id().to_owned());
            log::error!(
                "Plugin {} cannot become the permission provider: {} already is",
                plugin.id(),
                other.unwrap_or_default()
            );
            return status::ERROR;
        }
        *provider = Some(crate::PermissionProvider {
            plugin: plugin.local,
            check,
            user: crate::SendPtr(user),
        });
        status::OK
    })
}

unsafe extern "C" fn provide_chunk_generator(
    id: abi::PluginId,
    table: *const abi::ChunkGeneratorProvider,
) -> Status {
    with(id, |inner, plugin| {
        if inner.is_reloading(plugin) {
            // The slot was filled at startup; the old build's provider stays.
            log::warn!(
                "[{}] a new chunk generator takes effect after a restart",
                plugin.id()
            );
            return status::OK;
        }
        if !inner.may_register(plugin) {
            return status::WRONG_PHASE;
        }
        // SAFETY: the plugin passes a valid table or null.
        let Some(table) = (unsafe { crate::generator::read_table(table) }) else {
            return status::INVALID_ARGUMENT;
        };
        let table = &table;
        if !plugin
            .manifest
            .provides
            .iter()
            .any(|p| p == "chunk-generator")
        {
            log::error!(
                "Plugin {} provides a chunk generator but does not declare it: add \
                 provides = [\"chunk-generator\"] to its plugin.toml",
                plugin.id()
            );
            return status::UNSUPPORTED;
        }
        if table.data_version != 0 && table.data_version != inner.settings.data_version {
            log::error!(
                "Plugin {}: its chunk generator is built for data version {}, this server has {}",
                plugin.id(),
                table.data_version,
                inner.settings.data_version
            );
            return status::UNSUPPORTED;
        }
        let mut slot = inner
            .generator
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((other, _)) = slot.as_ref() {
            let other = inner
                .plugin(*other)
                .map(|p| p.id().to_owned())
                .unwrap_or_default();
            log::error!(
                "Slot chunk-generator is already filled by plugin {other}; plugin {} cannot replace it",
                plugin.id()
            );
            return status::ERROR;
        }
        *slot = Some((plugin.local, *table));
        status::OK
    })
}

/// Whether `name` can name a generator: 1 to 64 letters, digits, `_`, `-` and `.`.
pub(crate) fn valid_generator_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

unsafe extern "C" fn register_generator(
    id: abi::PluginId,
    name: abi::Str,
    table: *const abi::ChunkGeneratorProvider,
) -> Status {
    with(id, |inner, plugin| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(name) = (unsafe { str_checked(name) }) else {
            return status::INVALID_ARGUMENT;
        };
        if inner.is_reloading(plugin) {
            // Worlds created their generators at startup; the old build's provider stays.
            log::warn!(
                "[{}] a new generator {name} takes effect after a restart",
                plugin.id()
            );
            return status::OK;
        }
        if !inner.may_register(plugin) {
            return status::WRONG_PHASE;
        }
        // SAFETY: the plugin passes a valid table or null.
        let Some(table) = (unsafe { crate::generator::read_table(table) }) else {
            return status::INVALID_ARGUMENT;
        };
        let table = &table;
        if !valid_generator_name(name) {
            return status::INVALID_ARGUMENT;
        }
        if table.data_version != 0 && table.data_version != inner.settings.data_version {
            log::error!(
                "Plugin {}: its generator {name} is built for data version {}, this server has {}",
                plugin.id(),
                table.data_version,
                inner.settings.data_version
            );
            return status::UNSUPPORTED;
        }
        let mut named = inner
            .named_generators
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((_, other, _)) = named.iter().find(|(n, _, _)| n == name) {
            let other = inner
                .plugin(*other)
                .map(|p| p.id().to_owned())
                .unwrap_or_default();
            log::error!(
                "Generator {name} is already registered by plugin {other}; plugin {} cannot \
                 register it too",
                plugin.id()
            );
            return status::ERROR;
        }
        named.push((name.to_owned(), plugin.local, *table));
        status::OK
    })
}

/// Runs `f` with `world` when the context owns it: the world a callback runs on, or any
/// loaded world for a callback of the global owner; else [`status::WRONG_OWNER`].
fn with_owned(
    raw: *mut abi::Context,
    world: u32,
    f: impl FnOnce(&mut dyn WorldAccess) -> Status,
) -> Status {
    // SAFETY: the plugin passes the context of the running callback.
    let Some(mut ctx) = (unsafe { ctx(raw) }) else {
        return status::INVALID_ARGUMENT;
    };
    if let Some(w) = ctx.world.as_deref_mut()
        && w.id() == world
    {
        return f(w);
    }
    let Some(worlds) = ctx.worlds.as_deref_mut() else {
        return status::WRONG_OWNER;
    };
    let mut f = Some(f);
    worlds.with_world(world, &mut |w| f.take().map_or(status::ERROR, |f| f(w)))
}

unsafe extern "C" fn owner_world(raw: *mut abi::Context, out: *mut u32) -> Status {
    guard(|| {
        // SAFETY: the plugin passes the context of the running callback.
        let Some(ctx) = (unsafe { ctx(raw) }) else {
            return status::INVALID_ARGUMENT;
        };
        match ctx.world.as_deref() {
            Some(w) => write(out, w.id()),
            None => status::NOT_FOUND,
        }
    })
}

unsafe extern "C" fn block_get(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    out: *mut abi::StrBuf,
) -> Status {
    on_world(raw, world, |w| match w.block([pos.x, pos.y, pos.z]) {
        Some(state) => write_str(out, &state),
        None => status::NOT_FOUND,
    })
}

unsafe extern "C" fn block_set(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    state: abi::Str,
) -> Status {
    on_world(raw, world, |w| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(state) = (unsafe { str_checked(state) }) else {
            return status::INVALID_ARGUMENT;
        };
        match w.set_block([pos.x, pos.y, pos.z], state) {
            Ok(()) => status::OK,
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn block_get_id(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    out: *mut u32,
) -> Status {
    on_world(raw, world, |w| match w.block_id([pos.x, pos.y, pos.z]) {
        Some(state) => write(out, state),
        None => status::NOT_FOUND,
    })
}

unsafe extern "C" fn block_set_id(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    state: u32,
    mode: u32,
) -> Status {
    on_world(raw, world, |w| match SetMode::from_abi(mode) {
        Some(mode) => match w.set_block_id([pos.x, pos.y, pos.z], state, mode) {
            Ok(_) => status::OK,
            Err(s) => s,
        },
        None => status::INVALID_ARGUMENT,
    })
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

unsafe extern "C" fn blocks_get(
    raw: *mut abi::Context,
    world: u32,
    area: *const abi::BlockBox,
    out: *mut u32,
    cap: usize,
) -> Status {
    on_world(raw, world, |w| {
        let Some((area, volume)) = block_box(area) else {
            return status::INVALID_ARGUMENT;
        };
        if out.is_null() || cap < volume {
            return status::INVALID_ARGUMENT;
        }
        // SAFETY: the plugin passes `cap` writable entries.
        let out = unsafe { std::slice::from_raw_parts_mut(out, volume) };
        w.blocks(area, out);
        status::OK
    })
}

unsafe extern "C" fn blocks_set(
    raw: *mut abi::Context,
    world: u32,
    area: *const abi::BlockBox,
    states: *const u32,
    len: usize,
    mode: u32,
    changed: *mut usize,
) -> Status {
    on_world(raw, world, |w| {
        let Some((area, volume)) = block_box(area) else {
            return status::INVALID_ARGUMENT;
        };
        let Some(mode) = SetMode::from_abi(mode) else {
            return status::INVALID_ARGUMENT;
        };
        if states.is_null() || len != volume || changed.is_null() {
            return status::INVALID_ARGUMENT;
        }
        // SAFETY: the plugin passes `len` readable entries.
        let states = unsafe { std::slice::from_raw_parts(states, len) };
        match w.set_blocks(area, states, mode) {
            Ok(n) => write(changed, n),
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn player_position(
    raw: *mut abi::Context,
    player: abi::Uuid,
    out: *mut abi::Vec3,
) -> Status {
    guard(|| {
        // SAFETY: the plugin passes the context of the running callback.
        let Some(ctx) = (unsafe { ctx(raw) }) else {
            return status::INVALID_ARGUMENT;
        };
        let Some(world) = ctx.world.as_deref() else {
            return status::WRONG_OWNER;
        };
        match world.player_position(player.to_u128()) {
            Some([x, y, z]) => write(out, abi::Vec3 { x, y, z }),
            None => status::WRONG_OWNER,
        }
    })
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

/// The full persistent data key of a plugin's key: `namespace:path` as given, or the plugin's
/// id as namespace. `None` for keys that are no resource location or too long.
fn data_key(plugin: &Plugin, key: abi::Str) -> Option<String> {
    // SAFETY: the plugin's string is valid for the call.
    let key = unsafe { str_checked(key) }?;
    let (namespace, path) = key.split_once(':').unwrap_or((plugin.id(), key));
    let valid = |s: &str, slash: bool| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'_' | b'-' | b'.')
                    || (slash && b == b'/')
            })
    };
    let full = format!("{namespace}:{path}");
    (valid(namespace, false)
        && valid(path, true)
        && full.len() <= abi::data_limits::MAX_KEY as usize)
        .then_some(full)
}

/// A persistent data value from its type and bytes.
fn data_tag(kind: u32, bytes: &[u8]) -> Option<Tag> {
    fn array<const N: usize, T>(bytes: &[u8], f: fn([u8; N]) -> T) -> Option<Vec<T>> {
        let (chunks, rest) = bytes.as_chunks::<N>();
        rest.is_empty()
            .then(|| chunks.iter().map(|c| f(*c)).collect())
    }
    use abi::data_type as t;
    Some(match kind {
        t::BYTE => Tag::Byte(i8::from_le_bytes(bytes.try_into().ok()?)),
        t::SHORT => Tag::Short(i16::from_le_bytes(bytes.try_into().ok()?)),
        t::INT => Tag::Int(i32::from_le_bytes(bytes.try_into().ok()?)),
        t::LONG => Tag::Long(i64::from_le_bytes(bytes.try_into().ok()?)),
        t::FLOAT => Tag::Float(f32::from_le_bytes(bytes.try_into().ok()?)),
        t::DOUBLE => Tag::Double(f64::from_le_bytes(bytes.try_into().ok()?)),
        t::BYTE_ARRAY => Tag::ByteArray(array(bytes, i8::from_le_bytes)?),
        t::STRING => Tag::String(std::str::from_utf8(bytes).ok()?.to_owned()),
        t::INT_ARRAY => Tag::IntArray(array(bytes, i32::from_le_bytes)?),
        t::LONG_ARRAY => Tag::LongArray(array(bytes, i64::from_le_bytes)?),
        t::LIST | t::COMPOUND => {
            let tag = soulshale_nbt::snbt::parse(std::str::from_utf8(bytes).ok()?).ok()?;
            match (&tag, kind) {
                (Tag::List(_), t::LIST) | (Tag::Compound(_), t::COMPOUND) => tag,
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// The type and bytes of a persistent data value (lists and compounds as SNBT).
fn tag_data(tag: &Tag) -> Option<(u32, Vec<u8>)> {
    use abi::data_type as t;
    Some(match tag {
        Tag::Byte(v) => (t::BYTE, v.to_le_bytes().to_vec()),
        Tag::Short(v) => (t::SHORT, v.to_le_bytes().to_vec()),
        Tag::Int(v) => (t::INT, v.to_le_bytes().to_vec()),
        Tag::Long(v) => (t::LONG, v.to_le_bytes().to_vec()),
        Tag::Float(v) => (t::FLOAT, v.to_le_bytes().to_vec()),
        Tag::Double(v) => (t::DOUBLE, v.to_le_bytes().to_vec()),
        Tag::ByteArray(v) => (
            t::BYTE_ARRAY,
            v.iter().flat_map(|b| b.to_le_bytes()).collect(),
        ),
        Tag::String(v) => (t::STRING, v.as_bytes().to_vec()),
        Tag::IntArray(v) => (
            t::INT_ARRAY,
            v.iter().flat_map(|b| b.to_le_bytes()).collect(),
        ),
        Tag::LongArray(v) => (
            t::LONG_ARRAY,
            v.iter().flat_map(|b| b.to_le_bytes()).collect(),
        ),
        Tag::List(_) => (t::LIST, soulshale_nbt::snbt::to_string(tag).into_bytes()),
        Tag::Compound(_) => (
            t::COMPOUND,
            soulshale_nbt::snbt::to_string(tag).into_bytes(),
        ),
    })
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

/// The full data key of a context call's plugin.
fn ctx_key(raw: *mut abi::Context, key: abi::Str) -> Option<String> {
    // SAFETY: the plugin passes the context of the running callback.
    data_key(unsafe { ctx(raw) }?.plugin, key)
}

unsafe extern "C" fn entity_data_get(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    key: abi::Str,
    kind: *mut u32,
    sink: *const abi::ByteSink,
) -> Status {
    guard(|| {
        let Some(key) = ctx_key(raw, key) else {
            return status::INVALID_ARGUMENT;
        };
        with_owned(raw, world, |w| {
            let data = match w.entity_data(entity.to_u128()) {
                Ok(data) => data,
                Err(s) => return s,
            };
            let Some(tag) = data.and_then(|d| d.get(&key)) else {
                return status::NOT_FOUND;
            };
            let Some((t, bytes)) = tag_data(tag) else {
                return status::UNSUPPORTED;
            };
            match write(kind, t) {
                status::OK => write_sink(sink, &bytes),
                s => s,
            }
        })
    })
}

unsafe extern "C" fn entity_data_set(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    key: abi::Str,
    kind: u32,
    value: abi::Bytes,
) -> Status {
    guard(|| {
        let Some(key) = ctx_key(raw, key) else {
            return status::INVALID_ARGUMENT;
        };
        if value.len > abi::data_limits::MAX_VALUE as usize
            || (value.len > 0 && value.ptr.is_null())
        {
            return status::INVALID_ARGUMENT;
        }
        let bytes = if value.len == 0 {
            &[][..]
        } else {
            // SAFETY: the plugin passes `len` readable bytes.
            unsafe { std::slice::from_raw_parts(value.ptr, value.len) }
        };
        let Some(tag) = data_tag(kind, bytes) else {
            return status::INVALID_ARGUMENT;
        };
        with_owned(raw, world, |w| {
            let data = match w.entity_data_mut(entity.to_u128()) {
                Ok(data) => data,
                Err(s) => return s,
            };
            if data.get(&key).is_none() && data.len() >= abi::data_limits::MAX_KEYS as usize {
                return status::INVALID_ARGUMENT;
            }
            data.insert(key, tag);
            status::OK
        })
    })
}

unsafe extern "C" fn entity_data_remove(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    key: abi::Str,
) -> Status {
    guard(|| {
        let Some(key) = ctx_key(raw, key) else {
            return status::INVALID_ARGUMENT;
        };
        with_owned(raw, world, |w| match w.entity_data_mut(entity.to_u128()) {
            Ok(data) => {
                data.remove(&key);
                status::OK
            }
            Err(s) => s,
        })
    })
}

unsafe extern "C" fn entity_data_keys(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    sink: *const abi::ByteSink,
) -> Status {
    guard(|| {
        with_owned(raw, world, |w| {
            let keys = match w.entity_data(entity.to_u128()) {
                Ok(data) => data
                    .map(|d| d.iter().map(|(k, _)| k).collect::<Vec<_>>().join("\n"))
                    .unwrap_or_default(),
                Err(s) => return s,
            };
            write_sink(sink, keys.as_bytes())
        })
    })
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
fn done(r: Result<(), Status>) -> Status {
    r.err().unwrap_or(status::OK)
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

/// Writes a compound as SNBT to a plugin's sink.
fn write_snbt(sink: *const abi::ByteSink, c: soulshale_nbt::Compound) -> Status {
    write_sink(
        sink,
        soulshale_nbt::snbt::to_string(&Tag::Compound(c)).as_bytes(),
    )
}

/// A full resource location of a plugin's key (its id as default namespace).
fn key_arg(plugin: &Plugin, key: abi::Str) -> Result<String, Status> {
    data_key(plugin, key).ok_or(status::INVALID_ARGUMENT)
}

unsafe extern "C" fn subscribe_flags(
    id: abi::PluginId,
    kind: u32,
    priority: i32,
    flags: u32,
    callback: abi::EventFn,
    user: *mut c_void,
) -> Status {
    with(id, |inner, plugin| {
        if !inner.may_register(plugin) {
            return status::WRONG_PHASE;
        }
        inner
            .events
            .add(plugin.local, kind, priority, flags, callback, user)
    })
}

unsafe extern "C" fn unsubscribe(id: abi::PluginId, kind: u32) -> Status {
    with(id, |inner, plugin| {
        inner.events.remove(plugin.local, Some(kind));
        status::OK
    })
}

unsafe extern "C" fn event_register(id: abi::PluginId, name: abi::Str, out: *mut u32) -> Status {
    with(id, |inner, _| {
        let name = match arg(name) {
            Ok(n) if !n.is_empty() && n.len() <= 256 => n,
            _ => return status::INVALID_ARGUMENT,
        };
        match inner.events.custom_kind(name) {
            Some(kind) => write(out, kind),
            None => status::UNSUPPORTED,
        }
    })
}

unsafe extern "C" fn event_fire(
    id: abi::PluginId,
    raw: *mut abi::Context,
    kind: u32,
    data: abi::Bytes,
    cancelled: *mut u32,
) -> Status {
    with(id, |inner, plugin| {
        // SAFETY: the plugin passes bytes valid for the call.
        let Some(data) = (unsafe { bytes(data) }) else {
            return status::INVALID_ARGUMENT;
        };
        // SAFETY: the plugin passes the context of its running callback, or null.
        let mut held = unsafe { ctx(raw) };
        let world = held.as_mut().and_then(|c| reborrow(&mut c.world));
        match inner.fire_custom(kind, (plugin.local, plugin.id()), data, world, false) {
            Ok(_) if cancelled.is_null() => status::OK,
            Ok(c) => write(cancelled, u32::from(c)),
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn service_register(
    id: abi::PluginId,
    name: abi::Str,
    version: u32,
    table: *const c_void,
) -> Status {
    with(id, |inner, plugin| {
        let name = match arg(name) {
            Ok(n) if !n.is_empty() && n.len() <= 256 => n,
            _ => return status::INVALID_ARGUMENT,
        };
        if table.is_null() {
            return status::INVALID_ARGUMENT;
        }
        let mut services = inner
            .services
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        services.retain(|s| !(s.plugin == plugin.local && s.name == name));
        services.push(crate::Service {
            plugin: plugin.local,
            name: name.to_owned(),
            version,
            table: crate::SendPtr(table.cast_mut()),
        });
        status::OK
    })
}

unsafe extern "C" fn service_unregister(id: abi::PluginId, name: abi::Str) -> Status {
    with(id, |inner, plugin| {
        let Ok(name) = arg(name) else {
            return status::INVALID_ARGUMENT;
        };
        inner
            .services
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|s| !(s.plugin == plugin.local && s.name == name));
        status::OK
    })
}

unsafe extern "C" fn service_get(
    id: abi::PluginId,
    name: abi::Str,
    version: *mut u32,
    table: *mut *const c_void,
) -> Status {
    with(id, |inner, _| {
        let Ok(name) = arg(name) else {
            return status::INVALID_ARGUMENT;
        };
        let services = inner
            .services
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(service) = services.iter().rev().find(|s| {
            s.name == name
                && inner
                    .plugin(s.plugin)
                    .is_some_and(|p| p.enabled.load(std::sync::atomic::Ordering::Acquire))
        }) else {
            return status::NOT_FOUND;
        };
        if !version.is_null() {
            write(version, service.version);
        }
        write(table, service.table.0.cast_const())
    })
}

unsafe extern "C" fn plugin_list(id: abi::PluginId, sink: *const abi::ByteSink) -> Status {
    with(id, |inner, _| {
        let list = inner
            .plugins
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|p| p.enabled.load(std::sync::atomic::Ordering::Acquire))
            .map(|p| format!("{} {}", p.id(), p.manifest.version))
            .collect::<Vec<_>>()
            .join("\n");
        write_sink(sink, list.as_bytes())
    })
}

unsafe extern "C" fn config_set(id: abi::PluginId, key: abi::Str, value: abi::Str) -> Status {
    with(id, |_, plugin| {
        let (Ok(key), Ok(value)) = (arg(key), arg(value)) else {
            return status::INVALID_ARGUMENT;
        };
        // A TOML value parses as the value of a one-key document.
        let Ok(mut doc) = format!("v = {value}").parse::<toml::Table>() else {
            return status::INVALID_ARGUMENT;
        };
        let Some(value) = doc.remove("v") else {
            return status::INVALID_ARGUMENT;
        };
        let mut config = plugin.config.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(table) = config.as_mut() else {
            return status::WRONG_PHASE;
        };
        let parts: Vec<&str> = key.split('.').collect();
        let Some((last, path)) = parts.split_last() else {
            return status::INVALID_ARGUMENT;
        };
        if parts.iter().any(|p| p.is_empty()) {
            return status::INVALID_ARGUMENT;
        }
        let mut at = table;
        for part in path {
            let entry = at
                .entry((*part).to_owned())
                .or_insert_with(|| toml::Value::Table(toml::Table::new()));
            let toml::Value::Table(next) = entry else {
                return status::INVALID_ARGUMENT;
            };
            at = next;
        }
        at.insert((*last).to_owned(), value);
        status::OK
    })
}

unsafe extern "C" fn config_save(id: abi::PluginId) -> Status {
    with(id, |_, plugin| {
        let text = {
            let config = plugin.config.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(table) = config.as_ref() else {
                return status::WRONG_PHASE;
            };
            match toml::to_string_pretty(table) {
                Ok(text) => text,
                Err(_) => return status::ERROR,
            }
        };
        let path = plugin.data_dir.join("config.toml");
        match std::fs::write(&path, text) {
            Ok(()) => status::OK,
            Err(e) => {
                log::error!("[{}] Cannot write {}: {e}", plugin.id(), path.display());
                status::ERROR
            }
        }
    })
}

unsafe extern "C" fn config_toml(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    config_value(id, key, |v| match v {
        toml::Value::Table(t) => match toml::to_string(t) {
            Ok(text) => write_str(out, &text),
            Err(_) => status::ERROR,
        },
        v => write_str(out, &v.to_string()),
    })
}

unsafe extern "C" fn permission_register(
    id: abi::PluginId,
    node: abi::Str,
    default: u32,
) -> Status {
    with(id, |inner, _| {
        let node = match arg(node) {
            Ok(n) if !n.is_empty() && n.len() <= 256 => n,
            _ => return status::INVALID_ARGUMENT,
        };
        if default > abi::permission_default::NOT_OP {
            return status::INVALID_ARGUMENT;
        }
        inner
            .permission_defaults
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(node.to_owned(), default);
        status::OK
    })
}

unsafe extern "C" fn player_info(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::PlayerInfo,
) -> Status {
    on_server_v2(id, |server, caller| {
        match PlayersGlobal::info(server, caller, player) {
            Ok(info) => write(
                out,
                abi::PlayerInfo {
                    size: abi::size_of::<abi::PlayerInfo>(),
                    world: info.world.index,
                    game_mode: info.game_mode,
                    op_level: info.op_level,
                    ping: info.ping,
                },
            ),
            Err(e) => e.code,
        }
    })
}

unsafe extern "C" fn player_address(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_server_v2(id, |server, caller| {
        let mut address = String::new();
        let found = PlayersGlobal::client(server, caller, player, &mut |c| {
            // SAFETY: the server's strings are valid during the call.
            unsafe { str(c.address) }.clone_into(&mut address);
        });
        match found {
            Ok(()) => write_str(out, &address),
            Err(e) => e.code,
        }
    })
}

/// `bedrock_player` (ABI 1.22): what the Bedrock frontend knows about a player, as JSON.
unsafe extern "C" fn bedrock_player(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_server_v2(id, |server, caller| {
        let mut json = String::new();
        let found = BedrockGlobal::player(server, caller, player, &mut |b| {
            // SAFETY: the server's strings are valid during the call.
            let s = |s: abi::Str| unsafe { str(s) };
            json = serde_json::json!({
                "xuid": s(b.xuid), "username": s(b.username), "javaName": s(b.java_name),
                "version": s(b.version), "language": s(b.language), "deviceOs": b.device_os,
                "uiProfile": b.ui_profile, "inputMode": b.input_mode,
                "deviceModel": s(b.device_model),
            })
            .to_string();
        });
        match found {
            Ok(()) => write_str(out, &json),
            Err(e) => e.code,
        }
    })
}

/// `player_data_load` (ABI 1.23): a player's saved data, upgraded, as NBT.
unsafe extern "C" fn player_data_load(
    id: abi::PluginId,
    player: abi::Uuid,
    sink: *const abi::ByteSink,
) -> Status {
    on_server_v2(id, |server, caller| {
        match PlayersGlobal::saved_data(server, caller, player) {
            Ok(nbt) => write_sink(sink, &nbt),
            Err(e) => e.code,
        }
    })
}

/// `player_data_save` (ABI 1.23): merges NBT into an offline player's saved data.
unsafe extern "C" fn player_data_save(
    id: abi::PluginId,
    player: abi::Uuid,
    nbt: abi::Bytes,
) -> Status {
    on_server_v2(id, |server, caller| {
        // SAFETY: the plugin passes bytes valid for the call.
        match unsafe { bytes(nbt) } {
            Some(nbt) => v2_done(PlayersGlobal::save_data(server, caller, player, nbt)),
            None => status::INVALID_ARGUMENT,
        }
    })
}

/// `bedrock_send_form` (ABI 1.22): sends a form's JSON to a Bedrock player.
unsafe extern "C" fn bedrock_send_form(
    id: abi::PluginId,
    player: abi::Uuid,
    json: abi::Str,
    form: *mut u32,
) -> Status {
    on_server_v2(id, |server, caller| {
        if json.len > abi::limits::MAX_FORM_JSON as usize {
            return status::INVALID_ARGUMENT;
        }
        let json = match arg(json) {
            Ok(j) => j,
            Err(s) => return s,
        };
        match BedrockGlobal::send_form(server, caller, player, json) {
            Ok(sent) => write(form, sent),
            Err(e) => e.code,
        }
    })
}

unsafe extern "C" fn player_play_sound(
    id: abi::PluginId,
    player: abi::Uuid,
    spec: *const abi::SoundSpec,
) -> Status {
    on_server_v2(id, |server, caller| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        let sound = abi::v2::players::SoundSpec {
            size: abi::size_of::<abi::v2::players::SoundSpec>(),
            sound: spec.sound,
            source: spec.source,
            pos: spec.pos,
            volume: spec.volume,
            pitch: spec.pitch,
            seed: spec.seed,
        };
        v2_done(PlayersGlobal::play_sound(server, caller, player, &sound))
    })
}

unsafe extern "C" fn player_stop_sound(
    id: abi::PluginId,
    player: abi::Uuid,
    sound: abi::Str,
    source: u32,
) -> Status {
    on_server_v2(id, |server, caller| match arg(sound) {
        Ok(sound) => v2_done(PlayersGlobal::stop_sound(
            server, caller, player, sound, source,
        )),
        Err(s) => s,
    })
}

unsafe extern "C" fn player_spawn_particle(
    id: abi::PluginId,
    player: abi::Uuid,
    spec: *const abi::ParticleSpec,
) -> Status {
    on_server_v2(id, |server, caller| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        let particles = abi::v2::players::ParticleSpec {
            size: abi::size_of::<abi::v2::players::ParticleSpec>(),
            particle: spec.particle,
            pos: spec.pos,
            delta: spec.delta,
            speed: spec.speed,
            count: spec.count,
            force: spec.force,
        };
        v2_done(PlayersGlobal::spawn_particle(
            server, caller, player, &particles,
        ))
    })
}

unsafe extern "C" fn player_transfer(
    id: abi::PluginId,
    player: abi::Uuid,
    host: abi::Str,
    port: u32,
) -> Status {
    on_server_v2(id, |server, caller| match arg(host) {
        Ok(host) => v2_done(PlayersGlobal::transfer(server, caller, player, host, port)),
        Err(s) => s,
    })
}

/// Whether a channel name is a resource location.
fn valid_channel(channel: &str) -> bool {
    channel.len() <= 256
        && channel.split_once(':').is_some_and(|(ns, path)| {
            !ns.is_empty()
                && !path.is_empty()
                && ns.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
                })
                && path.bytes().all(|b| {
                    b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || matches!(b, b'_' | b'-' | b'.' | b'/')
                })
        })
}

unsafe extern "C" fn register_channel(id: abi::PluginId, channel: abi::Str) -> Status {
    // Any phase: plugin layers (Bukkit) learn their channels only while enabling.
    with(id, |inner, plugin| {
        let channel = match arg(channel) {
            Ok(c) if valid_channel(c) => c,
            _ => return status::INVALID_ARGUMENT,
        };
        let mut channels = inner
            .channels
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let mine = channels.iter().filter(|(p, _)| *p == plugin.local).count();
        if mine >= abi::limits::MAX_CHANNELS as usize {
            return status::INVALID_ARGUMENT;
        }
        if !channels
            .iter()
            .any(|(p, c)| *p == plugin.local && c == channel)
        {
            channels.push((plugin.local, channel.to_owned()));
        }
        status::OK
    })
}

unsafe extern "C" fn player_send_plugin_message(
    id: abi::PluginId,
    player: abi::Uuid,
    channel: abi::Str,
    data: abi::Bytes,
) -> Status {
    with(id, |inner, _| {
        let channel = match arg(channel) {
            Ok(c) if valid_channel(c) => c,
            _ => return status::INVALID_ARGUMENT,
        };
        // SAFETY: the plugin passes bytes valid for the call.
        let Some(data) = (unsafe { bytes(data) }) else {
            return status::INVALID_ARGUMENT;
        };
        if data.len() > 1 << 20 {
            return status::INVALID_ARGUMENT;
        }
        if server!(inner).send_plugin_message(player.to_u128(), channel, data) {
            status::OK
        } else {
            status::NOT_FOUND
        }
    })
}

/// A non-empty name of a plugin (objective, holder, team, entity type).
fn name_arg<'a>(s: abi::Str) -> Result<&'a str, Status> {
    match arg(s) {
        Ok(n) if !n.is_empty() && n.len() <= 32767 => Ok(n),
        _ => Err(status::INVALID_ARGUMENT),
    }
}

unsafe extern "C" fn objective_add(
    id: abi::PluginId,
    name: abi::Str,
    criteria: abi::Str,
    display: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (
            name_arg(name),
            name_arg(criteria),
            text_arg(display, format),
        ) {
            (Ok(name), Ok(criteria), Ok(display)) => v2_done(ScoreboardGlobal::objective_add(
                server, caller, name, criteria, display,
            )),
            _ => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn objective_remove(id: abi::PluginId, name: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match name_arg(name) {
        Ok(name) => v2_done(ScoreboardGlobal::objective_remove(server, caller, name)),
        Err(s) => s,
    })
}

unsafe extern "C" fn objective_display(id: abi::PluginId, slot: u32, name: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match arg(name) {
        Ok(name) => v2_done(ScoreboardGlobal::objective_display(
            server, caller, slot, name,
        )),
        Err(s) => s,
    })
}

unsafe extern "C" fn score_get(
    id: abi::PluginId,
    objective: abi::Str,
    holder: abi::Str,
    out: *mut i32,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (name_arg(objective), name_arg(holder)) {
            (Ok(objective), Ok(holder)) => {
                match ScoreboardGlobal::score(server, caller, objective, holder) {
                    Ok(v) => write(out, v),
                    Err(e) => e.code,
                }
            }
            _ => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn score_set(
    id: abi::PluginId,
    objective: abi::Str,
    holder: abi::Str,
    value: i32,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (name_arg(objective), name_arg(holder)) {
            (Ok(objective), Ok(holder)) => v2_done(ScoreboardGlobal::score_set(
                server, caller, objective, holder, value,
            )),
            _ => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn score_reset(
    id: abi::PluginId,
    objective: abi::Str,
    holder: abi::Str,
) -> Status {
    on_server_v2(id, |server, caller| {
        match (arg(objective), name_arg(holder)) {
            (Ok(objective), Ok(holder)) => v2_done(ScoreboardGlobal::score_reset(
                server, caller, objective, holder,
            )),
            _ => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn team_add(id: abi::PluginId, name: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match name_arg(name) {
        Ok(name) => v2_done(ScoreboardGlobal::team_add(server, caller, name)),
        Err(s) => s,
    })
}

unsafe extern "C" fn team_remove(id: abi::PluginId, name: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match name_arg(name) {
        Ok(name) => v2_done(ScoreboardGlobal::team_remove(server, caller, name)),
        Err(s) => s,
    })
}

unsafe extern "C" fn team_join(id: abi::PluginId, team: abi::Str, holder: abi::Str) -> Status {
    on_server_v2(id, |server, caller| {
        match (name_arg(team), name_arg(holder)) {
            (Ok(team), Ok(holder)) => {
                v2_done(ScoreboardGlobal::team_join(server, caller, team, holder))
            }
            _ => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn team_leave(id: abi::PluginId, holder: abi::Str) -> Status {
    on_server_v2(id, |server, caller| match name_arg(holder) {
        Ok(holder) => v2_done(ScoreboardGlobal::team_leave(server, caller, holder)),
        Err(s) => s,
    })
}

unsafe extern "C" fn team_modify(
    id: abi::PluginId,
    team: abi::Str,
    option: abi::Str,
    value: abi::Str,
) -> Status {
    const OPTIONS: [&str; 9] = [
        "displayName",
        "color",
        "prefix",
        "suffix",
        "friendlyFire",
        "seeFriendlyInvisibles",
        "nametagVisibility",
        "deathMessageVisibility",
        "collisionRule",
    ];
    on_server_v2(id, |server, caller| {
        let (Ok(team), Ok(option), Ok(value)) = (name_arg(team), name_arg(option), arg(value))
        else {
            return status::INVALID_ARGUMENT;
        };
        match OPTIONS
            .iter()
            .position(|o| *o == option)
            .and_then(|i| u32::try_from(i).ok())
        {
            Some(option) => v2_done(ScoreboardGlobal::team_set(
                server, caller, team, option, value,
            )),
            None => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn team_of(id: abi::PluginId, holder: abi::Str, out: *mut abi::StrBuf) -> Status {
    on_server_v2(id, |server, caller| match name_arg(holder) {
        Ok(holder) => match ScoreboardGlobal::team_of(server, caller, holder) {
            Ok(team) => write_str(out, &team),
            Err(e) => e.code,
        },
        Err(s) => s,
    })
}

unsafe extern "C" fn team_list(id: abi::PluginId, out: *mut abi::StrBuf) -> Status {
    on_server_v2(id, |server, caller| {
        let mut names = Vec::new();
        let listed = ScoreboardGlobal::teams(server, caller, &mut |t| {
            // SAFETY: the server's strings are valid during the call.
            names.push(unsafe { str(*t) }.to_owned());
        });
        match listed {
            Ok(()) => write_str(out, &serde_json::json!(names).to_string()),
            Err(e) => e.code,
        }
    })
}

unsafe extern "C" fn team_info(id: abi::PluginId, team: abi::Str, out: *mut abi::StrBuf) -> Status {
    on_server_v2(id, |server, caller| {
        let team = match name_arg(team) {
            Ok(team) => team,
            Err(s) => return s,
        };
        let mut json = String::new();
        let found = ScoreboardGlobal::team(server, caller, team, &mut |t| {
            // SAFETY: the server's strings and lists are valid during the call.
            let s = |s: abi::Str| unsafe { str(s) };
            let text = |t: abi::Str| {
                serde_json::from_str(s(t)).unwrap_or_else(|_| serde_json::Value::from(s(t)))
            };
            // SAFETY: as above.
            let members: Vec<&str> = unsafe { crate::v2::generate::items_arg(t.members) }
                .iter()
                .map(|m| s(*m))
                .collect();
            json = serde_json::json!({
                "name": s(t.name),
                "displayName": text(t.display_name),
                "prefix": text(t.prefix),
                "suffix": text(t.suffix),
                "color": s(t.color),
                "friendlyFire": t.friendly_fire != 0,
                "seeFriendlyInvisibles": t.see_friendly_invisibles != 0,
                "nametagVisibility": s(t.nametag_visibility),
                "deathMessageVisibility": s(t.death_message_visibility),
                "collisionRule": s(t.collision_rule),
                "players": members,
            })
            .to_string();
        });
        match found {
            Ok(()) => write_str(out, &json),
            Err(e) => e.code,
        }
    })
}

/// Runs a boss bar function of the ABI 2 side with the plugin's full key.
fn boss_bar(
    id: abi::PluginId,
    key: abi::Str,
    f: impl FnOnce(&dyn crate::v2::Server, &crate::v2::Caller<'_>, &str) -> Status,
) -> Status {
    with(id, |inner, plugin| match key_arg(plugin, key) {
        Ok(key) => f(server!(inner).v2(), &crate::v2::Caller::new(plugin), &key),
        Err(s) => s,
    })
}

unsafe extern "C" fn bossbar_create(
    id: abi::PluginId,
    key: abi::Str,
    name: abi::Str,
    format: u32,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        match text_arg(name, format) {
            Ok(name) => v2_done(BossBarsGlobal::create(server, caller, key, name)),
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn bossbar_remove(id: abi::PluginId, key: abi::Str) -> Status {
    boss_bar(id, key, |server, caller, key| {
        v2_done(BossBarsGlobal::remove(server, caller, key))
    })
}

unsafe extern "C" fn bossbar_set(
    id: abi::PluginId,
    key: abi::Str,
    prop: u32,
    value: i64,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        let mut state = match BossBarsGlobal::get(server, caller, key) {
            Ok(state) => state,
            Err(e) => return e.code,
        };
        let Ok(int) = i32::try_from(value) else {
            return status::INVALID_ARGUMENT;
        };
        let index = u32::try_from(value).unwrap_or(u32::MAX);
        match prop {
            abi::bossbar_prop::VALUE => state.value = int,
            abi::bossbar_prop::MAX => state.max = int,
            abi::bossbar_prop::COLOR => state.color = index,
            abi::bossbar_prop::STYLE => state.style = index,
            abi::bossbar_prop::VISIBLE => state.visible = u32::from(value != 0),
            _ => return status::INVALID_ARGUMENT,
        }
        v2_done(BossBarsGlobal::set(server, caller, key, &state))
    })
}

unsafe extern "C" fn bossbar_set_name(
    id: abi::PluginId,
    key: abi::Str,
    name: abi::Str,
    format: u32,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        match text_arg(name, format) {
            Ok(name) => v2_done(BossBarsGlobal::set_name(server, caller, key, name)),
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn bossbar_player(
    id: abi::PluginId,
    key: abi::Str,
    player: abi::Uuid,
    show: u32,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        v2_done(BossBarsGlobal::show(server, caller, key, player, show != 0))
    })
}

unsafe extern "C" fn bossbar_list(id: abi::PluginId, out: *mut abi::StrBuf) -> Status {
    on_server_v2(id, |server, caller| {
        let mut keys = Vec::new();
        let listed = BossBarsGlobal::list(server, caller, &mut |k| {
            // SAFETY: the server's strings are valid during the call.
            keys.push(unsafe { str(*k) }.to_owned());
        });
        match listed {
            Ok(()) => write_str(out, &serde_json::json!(keys).to_string()),
            Err(e) => e.code,
        }
    })
}

unsafe extern "C" fn bossbar_info(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    boss_bar(id, key, |server, caller, key| {
        let mut json = String::new();
        let found = BossBarsGlobal::info(server, caller, key, &mut |b| {
            // SAFETY: the server's strings and lists are valid during the call.
            let s = |s: abi::Str| unsafe { str(s) };
            // SAFETY: as above.
            let players: Vec<String> = unsafe { crate::v2::generate::items_arg(b.players) }
                .iter()
                .map(|p| {
                    let v = p.to_u128();
                    format!(
                        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
                        v >> 96,
                        (v >> 80) & 0xffff,
                        (v >> 64) & 0xffff,
                        (v >> 48) & 0xffff,
                        v & 0xffff_ffff_ffff
                    )
                })
                .collect();
            json = serde_json::json!({
                "key": s(b.key),
                "name": serde_json::from_str::<serde_json::Value>(s(b.name))
                    .unwrap_or_else(|_| serde_json::Value::from(s(b.name))),
                "value": b.state.value,
                "max": b.state.max,
                "color": b.state.color,
                "style": b.state.style,
                "visible": b.state.visible != 0,
                "players": players,
            })
            .to_string();
        });
        match found {
            Ok(()) => write_str(out, &json),
            Err(e) => e.code,
        }
    })
}

unsafe extern "C" fn server_stats(id: abi::PluginId, out: *mut abi::ServerStats) -> Status {
    on_server_v2(id, |server, caller| {
        match ServerGlobal::stats(server, caller) {
            Ok(stats) => write(
                out,
                abi::ServerStats {
                    size: abi::size_of::<abi::ServerStats>(),
                    tick: stats.tick,
                    mspt: stats.mspt,
                    tps: stats.tps,
                    tick_rate: stats.tick_rate,
                    online: stats.online,
                    max_players: stats.max_players,
                },
            ),
            Err(e) => e.code,
        }
    })
}

unsafe extern "C" fn server_set_motd(id: abi::PluginId, motd: abi::Str, format: u32) -> Status {
    on_server_v2(id, |server, caller| match text_arg(motd, format) {
        Ok(motd) => v2_done(ServerGlobal::set_motd(server, caller, motd)),
        Err(s) => s,
    })
}

unsafe extern "C" fn access_set(
    id: abi::PluginId,
    list: u32,
    player: abi::Uuid,
    name: abi::Str,
    add: u32,
    reason: abi::Str,
) -> Status {
    on_server_v2(id, |server, caller| {
        let entry = abi::v2::server::AccessEntry {
            size: abi::size_of::<abi::v2::server::AccessEntry>(),
            list,
            player,
            name,
            reason,
        };
        v2_done(ServerGlobal::access_set(server, caller, &entry, add != 0))
    })
}

unsafe extern "C" fn access_get(
    id: abi::PluginId,
    list: u32,
    player: abi::Uuid,
    name: abi::Str,
    out: *mut u32,
) -> Status {
    on_server_v2(id, |server, caller| match arg(name) {
        Ok(name) => match ServerGlobal::access_get(server, caller, list, player, name) {
            Ok(on) => write(out, u32::from(on)),
            Err(e) => e.code,
        },
        Err(s) => s,
    })
}

unsafe extern "C" fn world_time(id: abi::PluginId, world: u32, out: *mut i64) -> Status {
    with(id, |inner, _| match server!(inner).world_time(world) {
        Some(time) => write(out, time),
        None => status::NOT_FOUND,
    })
}

unsafe extern "C" fn world_set_time(id: abi::PluginId, world: u32, time: i64) -> Status {
    with(id, |inner, _| {
        done(server!(inner).set_world_time(world, time))
    })
}

unsafe extern "C" fn world_set_weather(id: abi::PluginId, kind: u32, duration: i32) -> Status {
    with(id, |inner, _| {
        if kind > abi::weather::THUNDER || duration < -1 {
            return status::INVALID_ARGUMENT;
        }
        done(server!(inner).set_weather(0, kind, duration))
    })
}

unsafe extern "C" fn world_weather(
    id: abi::PluginId,
    world: u32,
    out: *mut abi::WeatherInfo,
) -> Status {
    with(id, |inner, _| match server!(inner).weather(world) {
        Some(w) => write(
            out,
            abi::WeatherInfo {
                size: abi::size_of::<abi::WeatherInfo>(),
                weather: w.weather,
                rain_time: w.rain_time,
                thunder_time: w.thunder_time,
                clear_time: w.clear_time,
            },
        ),
        None => status::NOT_FOUND,
    })
}

unsafe extern "C" fn game_rule_get(
    id: abi::PluginId,
    name: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    with(id, |inner, _| {
        let Ok(name) = arg(name) else {
            return status::INVALID_ARGUMENT;
        };
        match server!(inner).game_rule(name) {
            Some(value) => write_str(out, &value),
            None => status::NOT_FOUND,
        }
    })
}

unsafe extern "C" fn game_rule_set(id: abi::PluginId, name: abi::Str, value: abi::Str) -> Status {
    with(id, |inner, _| {
        let (Ok(name), Ok(value)) = (arg(name), arg(value)) else {
            return status::INVALID_ARGUMENT;
        };
        done(server!(inner).set_game_rule(name, value))
    })
}

/// Runs `f` on the owned world of a context call (host panics turned into an error).
fn on_world(
    raw: *mut abi::Context,
    world: u32,
    f: impl FnOnce(&mut dyn WorldAccess) -> Status,
) -> Status {
    guard(|| with_owned(raw, world, f))
}

unsafe extern "C" fn player_get(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    prop: u32,
    out: *mut f64,
) -> Status {
    on_world(raw, world, |w| match w.player_get(player.to_u128(), prop) {
        Ok(v) => write(out, v),
        Err(s) => s,
    })
}

unsafe extern "C" fn player_set(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    prop: u32,
    value: f64,
) -> Status {
    on_world(raw, world, |w| {
        if !value.is_finite() {
            return status::INVALID_ARGUMENT;
        }
        done(w.player_set(player.to_u128(), prop, value))
    })
}

unsafe extern "C" fn player_statistic(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    name: abi::Str,
    out: *mut i32,
) -> Status {
    on_world(raw, world, |w| match arg(name) {
        Ok(name) => match PlayersRead::statistic(&*w.v2(), player, name) {
            Ok(v) => write(out, v),
            Err(e) => e.code,
        },
        Err(s) => s,
    })
}

unsafe extern "C" fn player_set_statistic(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    name: abi::Str,
    value: i32,
) -> Status {
    on_world(raw, world, |w| match arg(name) {
        Ok(name) => v2_done(PlayersWrite::set_statistic(w.v2(), player, name, value)),
        Err(s) => s,
    })
}

fn to_abi_location(l: Location) -> abi::Location {
    abi::Location {
        world: l.world,
        pos: abi::Vec3 {
            x: l.pos[0],
            y: l.pos[1],
            z: l.pos[2],
        },
        yaw: l.yaw,
        pitch: l.pitch,
    }
}

unsafe extern "C" fn entity_location(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    out: *mut abi::Location,
) -> Status {
    on_world(raw, world, |w| match w.entity_location(entity.to_u128()) {
        Ok(l) => write(out, to_abi_location(l)),
        Err(s) => s,
    })
}

unsafe extern "C" fn entity_type(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_world(raw, world, |w| match w.entity_type(entity.to_u128()) {
        Ok(t) => write_str(out, &t),
        Err(s) => s,
    })
}

/// Whether a position is finite and inside the world's coordinate limits.
fn valid_pos(p: [f64; 3]) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() < 3.0e7)
}

unsafe extern "C" fn world_spawn(
    raw: *mut abi::Context,
    world: u32,
    out: *mut abi::Location,
) -> Status {
    on_world(raw, world, |w| match w.spawn() {
        Ok(l) => write(out, to_abi_location(l)),
        Err(s) => s,
    })
}

unsafe extern "C" fn chunk_load(raw: *mut abi::Context, world: u32, x: i32, z: i32) -> Status {
    on_world(raw, world, |w| done(w.load_chunk(x, z)))
}

unsafe extern "C" fn world_set_spawn(
    raw: *mut abi::Context,
    world: u32,
    to: *const abi::Location,
) -> Status {
    on_world(raw, world, |w| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(to) = (unsafe { to.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        let pos = [to.pos.x, to.pos.y, to.pos.z];
        if !valid_pos(pos) || !to.yaw.is_finite() || !to.pitch.is_finite() {
            return status::INVALID_ARGUMENT;
        }
        done(w.set_spawn(pos, to.yaw, to.pitch))
    })
}

unsafe extern "C" fn entity_teleport(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    to: *const abi::Location,
) -> Status {
    on_world(raw, world, |w| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(to) = (unsafe { to.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        let pos = [to.pos.x, to.pos.y, to.pos.z];
        if !valid_pos(pos) || !to.yaw.is_finite() || !to.pitch.is_finite() {
            return status::INVALID_ARGUMENT;
        }
        done(w.teleport(
            entity.to_u128(),
            Location {
                world: to.world,
                pos,
                yaw: to.yaw,
                pitch: to.pitch,
            },
        ))
    })
}

unsafe extern "C" fn entity_set_velocity(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    v: abi::Vec3,
) -> Status {
    on_world(raw, world, |w| {
        let v = [v.x, v.y, v.z];
        if v.iter().any(|c| !c.is_finite() || c.abs() > 10.0) {
            return status::INVALID_ARGUMENT;
        }
        done(w.set_velocity(entity.to_u128(), v))
    })
}

unsafe extern "C" fn entity_spawn(
    raw: *mut abi::Context,
    world: u32,
    kind: abi::Str,
    pos: abi::Vec3,
    nbt: abi::Str,
    out: *mut abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        let (Ok(kind), Ok(nbt)) = (name_arg(kind), snbt(nbt)) else {
            return status::INVALID_ARGUMENT;
        };
        let pos = [pos.x, pos.y, pos.z];
        if !valid_pos(pos) {
            return status::INVALID_ARGUMENT;
        }
        match w.spawn_entity(kind, pos, &nbt) {
            Ok(_) if out.is_null() => status::OK,
            Ok(uuid) => write(out, abi::Uuid::from_u128(uuid)),
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn entity_remove(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
) -> Status {
    on_world(raw, world, |w| done(w.remove_entity(entity.to_u128())))
}

unsafe extern "C" fn entities_near(
    raw: *mut abi::Context,
    world: u32,
    center: abi::Vec3,
    radius: f64,
    kind: abi::Str,
    out: *mut abi::Uuid,
    cap: usize,
    count: *mut usize,
) -> Status {
    on_world(raw, world, |w| {
        let Ok(kind) = opt_arg(kind) else {
            return status::INVALID_ARGUMENT;
        };
        let center = [center.x, center.y, center.z];
        if !valid_pos(center) || !radius.is_finite() || !(0.0..=1024.0).contains(&radius) {
            return status::INVALID_ARGUMENT;
        }
        if cap > 0 && out.is_null() {
            return status::INVALID_ARGUMENT;
        }
        let found = w.entities_near(center, radius, kind);
        for (i, uuid) in found.iter().take(cap).enumerate() {
            // SAFETY: the plugin passes `cap` writable entries.
            unsafe { out.add(i).write(abi::Uuid::from_u128(*uuid)) };
        }
        write(count, found.len())
    })
}

unsafe extern "C" fn entities_in_box(
    raw: *mut abi::Context,
    world: u32,
    min: abi::Vec3,
    max: abi::Vec3,
    kind: abi::Str,
    out: *mut abi::EntityInfo,
    cap: usize,
    count: *mut usize,
) -> Status {
    on_world(raw, world, |w| {
        let Ok(kind) = opt_arg(kind) else {
            return status::INVALID_ARGUMENT;
        };
        let (min, max) = ([min.x, min.y, min.z], [max.x, max.y, max.z]);
        let sides_ok = (0..3).all(|i| max[i] >= min[i] && max[i] - min[i] <= 2048.0);
        if !valid_pos(min) || !valid_pos(max) || !sides_ok || (cap > 0 && out.is_null()) {
            return status::INVALID_ARGUMENT;
        }
        let mut n = 0usize;
        w.entities_in_box(min, max, kind, &mut |e| {
            if n < cap {
                let record = abi::EntityInfo {
                    uuid: abi::Uuid::from_u128(e.uuid),
                    pos: abi::Vec3 {
                        x: e.pos[0],
                        y: e.pos[1],
                        z: e.pos[2],
                    },
                    yaw: e.yaw,
                    pitch: e.pitch,
                    kind: e.kind,
                };
                // SAFETY: the plugin passes `cap` writable entries.
                unsafe { out.add(n).write(record) };
            }
            n += 1;
        });
        write(count, n)
    })
}

unsafe extern "C" fn entity_type_name(
    id: abi::PluginId,
    kind: u32,
    out: *mut abi::StrBuf,
) -> Status {
    with(id, |_, _| {
        let info = usize::try_from(kind)
            .ok()
            .and_then(|k| soulshale_data::entity::ENTITY_TYPES.get(k));
        match info {
            Some(info) => write_str(out, info.name),
            None => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn block_type_info(
    id: abi::PluginId,
    name: abi::Str,
    out: *mut abi::BlockTypeInfo,
) -> Status {
    use soulshale_data::block::{BlockId, BlockKind, flags, ids};
    with(id, |inner, _| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(block) = BlockId::by_name(unsafe { str(name) }) else {
            return status::NOT_FOUND;
        };
        let info = block.info();
        let state = block.default_state();
        let mut f = 0;
        let mut set = |on: bool, flag: u32| {
            if on {
                f |= flag;
            }
        };
        set(state.is_air(), abi::block_type_flag::AIR);
        set(
            state.has(flags::SOLID) && block != ids::COBWEB && block != ids::BAMBOO_SAPLING,
            abi::block_type_flag::SOLID,
        );
        set(
            state.has(flags::REDSTONE_CONDUCTOR),
            abi::block_type_flag::OCCLUDING,
        );
        set(
            state.has(flags::IGNITED_BY_LAVA),
            abi::block_type_flag::FLAMMABLE,
        );
        set(
            server!(inner).block_burnable(u32::from(state.0)),
            abi::block_type_flag::BURNABLE,
        );
        set(
            matches!(
                info.kind,
                BlockKind::ColoredFallingBlock
                    | BlockKind::ConcretePowderBlock
                    | BlockKind::AnvilBlock
                    | BlockKind::DragonEggBlock
                    | BlockKind::BrushableBlock
                    | BlockKind::PointedDripstoneBlock
            ),
            abi::block_type_flag::GRAVITY,
        );
        set(
            info.block_entity != u16::MAX,
            abi::block_type_flag::BLOCK_ENTITY,
        );
        set(
            state.has(flags::REPLACEABLE),
            abi::block_type_flag::REPLACEABLE,
        );
        set(state.has(flags::LIQUID), abi::block_type_flag::LIQUID);
        set(info.item != u16::MAX, abi::block_type_flag::ITEM);
        write(
            out,
            abi::BlockTypeInfo {
                size: abi::size_of::<abi::BlockTypeInfo>(),
                default_state: u32::from(state.0),
                state_count: u32::from(info.state_count),
                flags: f,
                hardness: info.hardness,
                blast_resistance: info.blast_resistance,
                friction: info.friction,
                speed_factor: info.speed_factor,
                jump_factor: info.jump_factor,
            },
        )
    })
}

unsafe extern "C" fn item_type_info(
    id: abi::PluginId,
    name: abi::Str,
    out: *mut abi::ItemTypeInfo,
) -> Status {
    use soulshale_data::item::{ItemId, Rarity};
    with(id, |_, _| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(item) = ItemId::by_name(unsafe { str(name) }) else {
            return status::NOT_FOUND;
        };
        let info = item.info();
        let mut f = 0;
        if info.food.is_some() {
            f |= abi::item_type_flag::EDIBLE;
        }
        if !info.jukebox_song.is_empty() {
            f |= abi::item_type_flag::RECORD;
        }
        if !info.compostable.is_empty() {
            f |= abi::item_type_flag::COMPOSTABLE;
        }
        write(
            out,
            abi::ItemTypeInfo {
                size: abi::size_of::<abi::ItemTypeInfo>(),
                max_stack_size: u32::from(info.max_stack_size),
                max_damage: u32::from(info.max_damage),
                block_state: item
                    .block()
                    .map_or(u32::MAX, |b| u32::from(b.default_state().0)),
                flags: f,
                rarity: match info.rarity {
                    Rarity::Common => 0,
                    Rarity::Uncommon => 1,
                    Rarity::Rare => 2,
                    Rarity::Epic => 3,
                },
                equip_slot: if info.equip_slot == 255 {
                    u32::MAX
                } else {
                    u32::from(info.equip_slot)
                },
            },
        )
    })
}

unsafe extern "C" fn registry_entries(
    id: abi::PluginId,
    name: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    with(id, |inner, _| {
        let Ok(name) = arg(name) else {
            return status::INVALID_ARGUMENT;
        };
        let list = match soulshale_data::registry::Registry::by_name(name) {
            Some(r) => r.entries.join("\n"),
            None => match server!(inner).registry_entries(name) {
                Some(entries) => entries.join("\n"),
                None => return status::NOT_FOUND,
            },
        };
        write_sink(sink, list.as_bytes())
    })
}

unsafe extern "C" fn registry_tag(
    id: abi::PluginId,
    registry: abi::Str,
    tag: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    with(id, |inner, _| {
        let (Ok(registry), Ok(tag)) = (arg(registry), arg(tag)) else {
            return status::INVALID_ARGUMENT;
        };
        match server!(inner).registry_tag(registry, tag) {
            Some(entries) => write_sink(sink, entries.join("\n").as_bytes()),
            None => status::NOT_FOUND,
        }
    })
}

/// Captures of `chunk_capture` by handle (and the last handle given out), until
/// `chunk_capture_nbt` completes them.
type Captures = (
    u64,
    std::collections::HashMap<u64, Box<dyn crate::ChunkCaptured>>,
);
static CAPTURES: std::sync::Mutex<Option<Captures>> = std::sync::Mutex::new(None);
/// Captures a plugin may hold at once: a plugin that never completes its captures cannot grow
/// the host's memory without bound.
const MAX_CAPTURES: usize = 1 << 16;

/// `chunk_capture` (ABI 1.25): a chunk captured on its world's owner for another thread.
unsafe extern "C" fn chunk_capture(
    raw: *mut abi::Context,
    world: u32,
    x: i32,
    z: i32,
    out: *mut u64,
) -> Status {
    if !valid_chunk(x, z) {
        return status::INVALID_ARGUMENT;
    }
    on_world(raw, world, |w| match w.chunk_capture(x, z) {
        Ok(capture) => {
            let mut captures = CAPTURES.lock().unwrap_or_else(PoisonError::into_inner);
            let (next, map) = captures.get_or_insert_with(Default::default);
            if map.len() >= MAX_CAPTURES {
                return status::ERROR;
            }
            *next = next.wrapping_add(1).max(1);
            let handle = *next;
            map.insert(handle, capture);
            drop(captures);
            write(out, handle)
        }
        Err(s) => s,
    })
}

/// `chunk_capture_nbt` (ABI 1.25): completes a capture into chunk NBT (any thread but an owner).
unsafe extern "C" fn chunk_capture_nbt(
    id: abi::PluginId,
    handle: u64,
    sink: *const abi::ByteSink,
) -> Status {
    with(id, |_, _| {
        let capture = CAPTURES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .and_then(|(_, map)| map.remove(&handle));
        let Some(capture) = capture else {
            return status::NOT_FOUND;
        };
        match capture.nbt() {
            Ok(Some(bytes)) => write_sink(sink, &bytes),
            Ok(None) => status::NOT_FOUND,
            Err(s) => s,
        }
    })
}

/// `registry_entry` (ABI 1.24): the JSON of a data-driven registry entry.
unsafe extern "C" fn registry_entry(
    id: abi::PluginId,
    registry: abi::Str,
    key: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    with(id, |inner, _| {
        let (Ok(registry), Ok(key)) = (arg(registry), arg(key)) else {
            return status::INVALID_ARGUMENT;
        };
        match server!(inner).registry_entry(registry, key) {
            Some(json) => write_sink(sink, json.as_bytes()),
            None => status::NOT_FOUND,
        }
    })
}

/// Copies the records of `set_hosted_plugins`; `None` when one is invalid.
///
/// # Safety
///
/// `records` must point to `count` records `stride` bytes apart whose strings are valid for
/// the call (or may be null when `count` is 0).
pub(crate) unsafe fn copy_hosted(
    records: *const abi::HostedPlugin,
    count: usize,
    stride: usize,
) -> Option<Vec<crate::PluginEntry>> {
    const SHORT: usize = 256;
    const LONG: usize = 4096;
    if count == 0 {
        return Some(Vec::new());
    }
    let max = usize::try_from(abi::limits::MAX_HOSTED_PLUGINS).unwrap_or(0);
    if records.is_null() || count > max || stride < size_of::<abi::HostedPlugin>() {
        return None;
    }
    let text = |s: abi::Str, limit: usize| -> Option<String> {
        // SAFETY: the plugin's strings are valid for the call.
        let s = unsafe { str_checked(s) }?;
        (s.len() <= limit).then(|| s.to_owned())
    };
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        // SAFETY: the caller passes `count` records `stride` bytes apart.
        let raw = unsafe {
            &*records
                .cast::<u8>()
                .add(i * stride)
                .cast::<abi::HostedPlugin>()
        };
        if usize::try_from(raw.size).unwrap_or(0) < size_of::<abi::HostedPlugin>() {
            return None;
        }
        let name = text(raw.name, SHORT)?;
        if name.trim().is_empty() {
            return None;
        }
        let authors = text(raw.authors, LONG)?;
        entries.push(crate::PluginEntry {
            group: Some(text(raw.group, SHORT)?).filter(|g| !g.is_empty()),
            name,
            version: text(raw.version, SHORT)?,
            description: text(raw.description, LONG)?,
            authors: authors
                .split(", ")
                .filter(|a| !a.trim().is_empty())
                .map(str::to_owned)
                .collect(),
            website: text(raw.website, SHORT)?,
            enabled: raw.enabled != 0,
        });
    }
    Some(entries)
}

unsafe extern "C" fn set_hosted_plugins(
    id: abi::PluginId,
    records: *const abi::HostedPlugin,
    count: usize,
    stride: usize,
) -> Status {
    with(id, |inner, plugin| {
        // SAFETY: the plugin passes valid records.
        match unsafe { copy_hosted(records, count, stride) } {
            Some(entries) => {
                inner.set_hosted(plugin.local, entries);
                status::OK
            }
            None => status::INVALID_ARGUMENT,
        }
    })
}

unsafe extern "C" fn vanilla_server_jar(id: abi::PluginId, out: *mut abi::StrBuf) -> Status {
    on_server_v2(
        id,
        |server, caller| match HostingGlobal::vanilla_server_jar(server, caller) {
            Ok(path) => write_str(out, &path),
            Err(e) => e.code,
        },
    )
}

unsafe extern "C" fn entity_ids_reserve(id: abi::PluginId, count: u32, out: *mut i32) -> Status {
    on_server_v2(
        id,
        |server, caller| match HostingGlobal::reserve_entity_ids(server, caller, count) {
            Ok(first) => write(out, first),
            Err(e) => e.code,
        },
    )
}

unsafe extern "C" fn data_packs(
    id: abi::PluginId,
    folder: *mut abi::StrBuf,
    sink: *const abi::ByteSink,
) -> Status {
    with(id, |inner, _| {
        let Some((dir, ids)) = server!(inner).data_packs() else {
            return status::UNSUPPORTED;
        };
        let s = write_str(folder, &dir.to_string_lossy());
        if s != status::OK {
            return s;
        }
        write_sink(sink, ids.join("\n").as_bytes())
    })
}

unsafe extern "C" fn player_update_commands(id: abi::PluginId, player: abi::Uuid) -> Status {
    with(id, |inner, _| {
        if server!(inner).update_commands(player.to_u128()) {
            status::OK
        } else {
            status::NOT_FOUND
        }
    })
}

unsafe extern "C" fn entity_nbt(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    sink: *const abi::ByteSink,
) -> Status {
    on_world(raw, world, |w| match w.entity_nbt(entity.to_u128()) {
        Ok(c) => write_snbt(sink, c),
        Err(s) => s,
    })
}

unsafe extern "C" fn entity_nbt_merge(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    nbt: abi::Str,
) -> Status {
    on_world(raw, world, |w| match snbt(nbt) {
        Ok(nbt) => done(w.merge_entity_nbt(entity.to_u128(), &nbt)),
        Err(s) => s,
    })
}

unsafe extern "C" fn entity_effect_add(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    effect: abi::Str,
    duration: i32,
    amplifier: i32,
    flags: u32,
) -> Status {
    on_world(raw, world, |w| {
        let Ok(effect) = name_arg(effect) else {
            return status::INVALID_ARGUMENT;
        };
        if duration < -1 || !(0..=255).contains(&amplifier) || flags > 7 {
            return status::INVALID_ARGUMENT;
        }
        done(w.add_effect(entity.to_u128(), effect, duration, amplifier, flags))
    })
}

unsafe extern "C" fn entity_effect_remove(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    effect: abi::Str,
) -> Status {
    on_world(raw, world, |w| match opt_arg(effect) {
        Ok(effect) => done(w.remove_effect(entity.to_u128(), effect)),
        Err(s) => s,
    })
}

unsafe extern "C" fn player_give(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    item: abi::Str,
) -> Status {
    on_world(raw, world, |w| match snbt(item) {
        Ok(item) if !item.is_empty() => done(w.give_item(player.to_u128(), &item)),
        Ok(_) => status::INVALID_ARGUMENT,
        Err(s) => s,
    })
}

unsafe extern "C" fn entity_item_get(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    slot: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    on_world(raw, world, |w| {
        let Ok(slot) = name_arg(slot) else {
            return status::INVALID_ARGUMENT;
        };
        match w.item(entity.to_u128(), slot) {
            Ok(item) => write_snbt(sink, item),
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn entity_item_set(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    slot: abi::Str,
    item: abi::Str,
) -> Status {
    on_world(raw, world, |w| {
        let (Ok(slot), Ok(item)) = (name_arg(slot), snbt(item)) else {
            return status::INVALID_ARGUMENT;
        };
        done(w.set_item(entity.to_u128(), slot, &item))
    })
}

fn block_pos(p: abi::BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

unsafe extern "C" fn block_entity_nbt(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    sink: *const abi::ByteSink,
) -> Status {
    on_world(raw, world, |w| match w.block_entity_nbt(block_pos(pos)) {
        Ok(c) => write_snbt(sink, c),
        Err(s) => s,
    })
}

unsafe extern "C" fn block_entity_merge(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    nbt: abi::Str,
) -> Status {
    on_world(raw, world, |w| match snbt(nbt) {
        Ok(nbt) => done(w.merge_block_entity_nbt(block_pos(pos), &nbt)),
        Err(s) => s,
    })
}

unsafe extern "C" fn advancement_set(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    advancement: abi::Str,
    criterion: abi::Str,
    grant: u32,
) -> Status {
    on_world(raw, world, |w| {
        let (Ok(advancement), Ok(criterion)) = (name_arg(advancement), arg(criterion)) else {
            return status::INVALID_ARGUMENT;
        };
        v2_done(PlayersWrite::set_advancement(
            w.v2(),
            player,
            advancement,
            criterion,
            grant != 0,
        ))
    })
}

unsafe extern "C" fn advancement_done(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    advancement: abi::Str,
    out: *mut u32,
) -> Status {
    on_world(raw, world, |w| match name_arg(advancement) {
        Ok(advancement) => match PlayersRead::advancement_done(&*w.v2(), player, advancement) {
            Ok(done) => write(out, u32::from(done)),
            Err(e) => e.code,
        },
        Err(s) => s,
    })
}

unsafe extern "C" fn packet_subscribe(
    id: abi::PluginId,
    spec: *const abi::PacketSpec,
    out: *mut u64,
) -> Status {
    // SAFETY: the plugin passes a valid spec or null.
    let Some(spec) = (unsafe { spec.as_ref() }) else {
        return status::INVALID_ARGUMENT;
    };
    let result = if (spec.size as usize) < size_of::<abi::PacketSpec>() || out.is_null() {
        status::INVALID_ARGUMENT
    } else {
        with(id, |inner, plugin| match inner.packets.add(plugin, spec) {
            Ok(handle) => write(out, handle),
            Err(s) => s,
        })
    };
    if result != status::OK
        && let Some(drop) = spec.drop
    {
        // SAFETY: the plugin's drop function for its own user data, which no listener took.
        unsafe { drop(spec.user) };
    }
    result
}

unsafe extern "C" fn packet_unsubscribe(id: abi::PluginId, handle: u64) -> Status {
    with(id, |inner, plugin| {
        inner.packets.remove(plugin.local, Some(handle))
    })
}

unsafe extern "C" fn packet_id(
    id: abi::PluginId,
    state: u32,
    direction: u32,
    name: abi::Str,
    out: *mut i32,
) -> Status {
    with(id, |_, _| {
        let name = match arg(name) {
            Ok(name) => name,
            Err(s) => return s,
        };
        match crate::packets::id_of(direction, state, name) {
            Ok(packet) => write(out, packet),
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn packet_name(
    id: abi::PluginId,
    state: u32,
    direction: u32,
    packet: i32,
    out: *mut abi::StrBuf,
) -> Status {
    with(id, |_, _| {
        match crate::packets::name_of(direction, state, packet) {
            Ok(name) => write_str(out, name),
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn packet_send(
    id: abi::PluginId,
    player: abi::Uuid,
    body: abi::Bytes,
    flags: u32,
) -> Status {
    with(id, |inner, _| {
        if flags & !abi::packet_send::SKIP_LISTENERS != 0 {
            return status::UNSUPPORTED;
        }
        // SAFETY: the plugin passes bytes valid for the call.
        let Some(body) = (unsafe { bytes(body) }) else {
            return status::INVALID_ARGUMENT;
        };
        if !crate::packets::sendable(body) {
            return status::INVALID_ARGUMENT;
        }
        let skip = flags & abi::packet_send::SKIP_LISTENERS != 0;
        if server!(inner).send_packet(player.to_u128(), body.to_vec(), skip) {
            status::OK
        } else {
            status::NOT_FOUND
        }
    })
}

unsafe extern "C" fn packet_receive(
    id: abi::PluginId,
    player: abi::Uuid,
    body: abi::Bytes,
    flags: u32,
) -> Status {
    with(id, |inner, _| {
        if flags & !abi::packet_send::SKIP_LISTENERS != 0 {
            return status::UNSUPPORTED;
        }
        // SAFETY: the plugin passes bytes valid for the call.
        let Some(body) = (unsafe { bytes(body) }) else {
            return status::INVALID_ARGUMENT;
        };
        if !crate::packets::receivable(body) {
            return status::INVALID_ARGUMENT;
        }
        let skip = flags & abi::packet_send::SKIP_LISTENERS != 0;
        match server!(inner).receive_packet(player.to_u128(), body.to_vec(), skip) {
            Ok(()) => status::OK,
            Err(s) => s,
        }
    })
}

unsafe extern "C" fn protocol_version(id: abi::PluginId, out: *mut i32) -> Status {
    with(id, |_, _| write(out, soulshale_protocol::PROTOCOL_VERSION))
}
