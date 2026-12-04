//! The ABI 1 functions of the plugin lifecycle: log, data folder and config, scheduling, events, commands, permissions, services, slot providers and hosted plugins.

#[allow(
    clippy::wildcard_imports,
    reason = "the helpers and imports of the ABI 1 adapter"
)]
use super::*;

pub(super) unsafe extern "C" fn log(id: abi::PluginId, level: u32, message: abi::Str) {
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

pub(super) unsafe extern "C" fn data_dir(id: abi::PluginId, out: *mut abi::StrBuf) -> Status {
    with(id, |_, plugin| {
        write_str(out, &plugin.data_dir.to_string_lossy())
    })
}

pub(super) unsafe extern "C" fn config_load(id: abi::PluginId, defaults: abi::Str) -> Status {
    with(id, |_, plugin| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(defaults) = (unsafe { str_checked(defaults) }) else {
            return status::INVALID_ARGUMENT;
        };
        status_of(plugin.config_load(defaults))
    })
}

/// Looks up a dotted key in the plugin's config and converts it with `f`.
pub(super) fn config_value(
    id: abi::PluginId,
    key: abi::Str,
    f: impl FnOnce(&str, &toml::Value) -> crate::v2::Result<Status>,
) -> Status {
    with(id, |_, plugin| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(key) = (unsafe { str_checked(key) }) else {
            return status::INVALID_ARGUMENT;
        };
        plugin
            .config_value(key, |v| f(key, v))
            .unwrap_or_else(|e| e.code)
    })
}

pub(super) unsafe extern "C" fn config_string(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    config_value(id, key, |_, v| match v {
        toml::Value::String(s) => Ok(write_str(out, s)),
        _ => Ok(status::INVALID_ARGUMENT),
    })
}

pub(super) unsafe extern "C" fn config_int(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut i64,
) -> Status {
    config_value(id, key, |_, v| match v {
        toml::Value::Integer(i) => Ok(write(out, *i)),
        _ => Ok(status::INVALID_ARGUMENT),
    })
}

pub(super) unsafe extern "C" fn config_float(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut f64,
) -> Status {
    config_value(id, key, |key, v| {
        crate::v2::data::float_value(key, v).map(|f| write(out, f))
    })
}

pub(super) unsafe extern "C" fn config_bool(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut u32,
) -> Status {
    config_value(id, key, |_, v| match v {
        toml::Value::Boolean(b) => Ok(write(out, u32::from(*b))),
        _ => Ok(status::INVALID_ARGUMENT),
    })
}

pub(super) unsafe extern "C" fn player_has_permission(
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
            u32::from(crate::permissions::has_permission(
                inner,
                player.to_u128(),
                node,
                operator,
            )),
        )
    })
}

pub(super) unsafe extern "C" fn schedule(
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
        let request = crate::scheduler::Request::v1(inner, plugin, spec);
        match request.and_then(|r| inner.tasks.schedule(inner, plugin, &r)) {
            Ok(task) => write(out, task),
            Err(s) => s,
        }
    });
    if result != status::OK {
        drop_user();
    }
    result
}

pub(super) unsafe extern "C" fn cancel_task(id: abi::PluginId, task: u64) -> Status {
    with(id, |inner, plugin| {
        inner.tasks.cancel(inner, plugin.local, task)
    })
}

pub(super) unsafe extern "C" fn subscribe(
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

pub(super) unsafe extern "C" fn register_command(
    id: abi::PluginId,
    spec: *const abi::CommandSpec,
) -> Status {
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

pub(super) unsafe extern "C" fn set_permission_provider(
    id: abi::PluginId,
    check: abi::PermissionFn,
    user: *mut c_void,
) -> Status {
    with(id, |inner, plugin| {
        status_of(inner.set_permission_provider(plugin, check, user))
    })
}

pub(super) unsafe extern "C" fn provide_chunk_generator(
    id: abi::PluginId,
    table: *const abi::ChunkGeneratorProvider,
) -> Status {
    with(id, |inner, plugin| {
        // SAFETY: the plugin passes a valid table or null.
        match unsafe { crate::generator::read_table(table) } {
            Some(table) => status_of(inner.provide_generator(plugin, &table)),
            None if inner.is_reloading(plugin) => status::OK,
            None if !inner.may_register(plugin) => status::WRONG_PHASE,
            None => status::INVALID_ARGUMENT,
        }
    })
}

pub(super) unsafe extern "C" fn register_generator(
    id: abi::PluginId,
    name: abi::Str,
    table: *const abi::ChunkGeneratorProvider,
) -> Status {
    with(id, |inner, plugin| {
        // SAFETY: the plugin's string is valid for the call.
        let Some(name) = (unsafe { str_checked(name) }) else {
            return status::INVALID_ARGUMENT;
        };
        // SAFETY: the plugin passes a valid table or null.
        match unsafe { crate::generator::read_table(table) } {
            Some(table) => status_of(inner.add_generator(plugin, name, &table)),
            None if inner.is_reloading(plugin) => status::OK,
            None if !inner.may_register(plugin) => status::WRONG_PHASE,
            None => status::INVALID_ARGUMENT,
        }
    })
}

pub(super) unsafe extern "C" fn owner_world(raw: *mut abi::Context, out: *mut u32) -> Status {
    guard(|| {
        // SAFETY: the plugin passes the context of the running callback.
        let Some(ctx) = (unsafe { ctx(raw) }) else {
            return status::INVALID_ARGUMENT;
        };
        match ctx.world.as_deref() {
            Some(w) => write(out, w.handle().index),
            None => status::NOT_FOUND,
        }
    })
}

pub(super) unsafe extern "C" fn subscribe_flags(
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

pub(super) unsafe extern "C" fn unsubscribe(id: abi::PluginId, kind: u32) -> Status {
    with(id, |inner, plugin| {
        inner.events.remove(plugin.local, Some(kind));
        status::OK
    })
}

pub(super) unsafe extern "C" fn event_register(
    id: abi::PluginId,
    name: abi::Str,
    out: *mut u32,
) -> Status {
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

pub(super) unsafe extern "C" fn event_fire(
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
        match inner.fire_custom_kind(kind, (plugin.local, plugin.id()), data, world, false) {
            Ok(_) if cancelled.is_null() => status::OK,
            Ok(c) => write(cancelled, u32::from(c)),
            Err(s) => s,
        }
    })
}

pub(super) unsafe extern "C" fn service_register(
    id: abi::PluginId,
    name: abi::Str,
    version: u32,
    table: *const c_void,
) -> Status {
    with(id, |inner, plugin| match arg(name) {
        Ok(name) => status_of(inner.provide_service(plugin, name, version, table)),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn service_unregister(id: abi::PluginId, name: abi::Str) -> Status {
    with(id, |inner, plugin| {
        let Ok(name) = arg(name) else {
            return status::INVALID_ARGUMENT;
        };
        inner.withdraw_service(plugin, name);
        status::OK
    })
}

pub(super) unsafe extern "C" fn service_get(
    id: abi::PluginId,
    name: abi::Str,
    version: *mut u32,
    table: *mut *const c_void,
) -> Status {
    with(id, |inner, _| {
        let Ok(name) = arg(name) else {
            return status::INVALID_ARGUMENT;
        };
        match inner.find_service(name) {
            Ok((v, t)) => {
                if !version.is_null() {
                    write(version, v);
                }
                write(table, t)
            }
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn plugin_list(
    id: abi::PluginId,
    sink: *const abi::ByteSink,
) -> Status {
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

pub(super) unsafe extern "C" fn config_set(
    id: abi::PluginId,
    key: abi::Str,
    value: abi::Str,
) -> Status {
    with(id, |_, plugin| {
        let (Ok(key), Ok(value)) = (arg(key), arg(value)) else {
            return status::INVALID_ARGUMENT;
        };
        status_of(plugin.config_set(key, value))
    })
}

pub(super) unsafe extern "C" fn config_save(id: abi::PluginId) -> Status {
    with(id, |_, plugin| status_of(plugin.config_save()))
}

pub(super) unsafe extern "C" fn config_toml(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    config_value(id, key, |_, v| {
        crate::v2::data::toml_text(v).map(|text| write_str(out, &text))
    })
}

pub(super) unsafe extern "C" fn permission_register(
    id: abi::PluginId,
    node: abi::Str,
    default: u32,
) -> Status {
    with(id, |inner, _| match arg(node) {
        Ok(node) => status_of(inner.register_permission(node, default)),
        Err(s) => s,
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
            reason: String::new(),
        });
    }
    Some(entries)
}

pub(super) unsafe extern "C" fn set_hosted_plugins(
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
