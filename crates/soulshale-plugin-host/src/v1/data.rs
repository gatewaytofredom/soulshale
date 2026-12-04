//! The ABI 1 functions of server data and the network: rules, console commands, registries and types, data packs, plugin channels and packets.

#[allow(
    clippy::wildcard_imports,
    reason = "the helpers and imports of the ABI 1 adapter"
)]
use super::*;

pub(super) unsafe extern "C" fn server_rule(
    id: abi::PluginId,
    key: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    let Ok(key) = arg(key) else {
        return status::INVALID_ARGUMENT;
    };
    match server_items(id, |server, caller| server.server_rule(caller, key)) {
        Ok(value) => write_str(out, &value),
        Err(s) => s,
    }
}

pub(super) unsafe extern "C" fn run_command(id: abi::PluginId, command: abi::Str) -> Status {
    let Ok(command) = arg(command) else {
        return status::INVALID_ARGUMENT;
    };
    v1_status(server_items(id, |server, caller| {
        server.run_console(caller, command)
    }))
}

/// Whether a channel name is a resource location.
pub(super) unsafe extern "C" fn register_channel(id: abi::PluginId, channel: abi::Str) -> Status {
    // Any phase: plugin layers (Bukkit) learn their channels only while enabling.
    with(id, |inner, plugin| match arg(channel) {
        Ok(channel) => status_of(inner.register_channel(plugin, channel)),
        Err(_) => status::INVALID_ARGUMENT,
    })
}

pub(super) unsafe extern "C" fn player_send_plugin_message(
    id: abi::PluginId,
    player: abi::Uuid,
    channel: abi::Str,
    data: abi::Bytes,
) -> Status {
    let Ok(channel) = arg(channel) else {
        return status::INVALID_ARGUMENT;
    };
    // SAFETY: the plugin passes bytes valid for the call.
    let Some(data) = (unsafe { bytes(data) }) else {
        return status::INVALID_ARGUMENT;
    };
    v1_status(server_items(id, |server, caller| {
        server.send_plugin_message(caller, player, channel, data)
    }))
}

pub(super) unsafe extern "C" fn entity_type_name(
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

pub(super) unsafe extern "C" fn block_type_info(
    id: abi::PluginId,
    name: abi::Str,
    out: *mut abi::BlockTypeInfo,
) -> Status {
    let Ok(Ok(block)) = arg(name).map(crate::v2::keys::intern) else {
        return status::NOT_FOUND;
    };
    match server_items(id, |server, caller| server.block_type(caller, block)) {
        Ok(i) => write(
            out,
            abi::BlockTypeInfo {
                size: abi::size_of::<abi::BlockTypeInfo>(),
                default_state: i.default_state,
                state_count: i.state_count,
                flags: i.flags,
                hardness: i.hardness,
                blast_resistance: i.blast_resistance,
                friction: i.friction,
                speed_factor: i.speed_factor,
                jump_factor: i.jump_factor,
            },
        ),
        Err(s) => s,
    }
}

pub(super) unsafe extern "C" fn item_type_info(
    id: abi::PluginId,
    name: abi::Str,
    out: *mut abi::ItemTypeInfo,
) -> Status {
    let Ok(Ok(item)) = arg(name).map(crate::v2::keys::intern) else {
        return status::NOT_FOUND;
    };
    match server_items(id, |server, caller| server.item_type(caller, item)) {
        Ok(i) => write(
            out,
            abi::ItemTypeInfo {
                size: abi::size_of::<abi::ItemTypeInfo>(),
                max_stack_size: i.max_stack_size,
                max_damage: i.max_damage,
                block_state: i.block_state,
                flags: i.flags,
                rarity: i.rarity,
                equip_slot: i.equip_slot,
            },
        ),
        Err(s) => s,
    }
}

pub(super) unsafe extern "C" fn registry_entries(
    id: abi::PluginId,
    name: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    let Ok(name) = arg(name) else {
        return status::INVALID_ARGUMENT;
    };
    write_lines(
        sink,
        server_items(id, |server, caller| {
            lines(|out| server.registry_entries(caller, name, out))
        }),
    )
}

pub(super) unsafe extern "C" fn registry_tag(
    id: abi::PluginId,
    registry: abi::Str,
    tag: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    let (Ok(registry), Ok(tag)) = (arg(registry), arg(tag)) else {
        return status::INVALID_ARGUMENT;
    };
    write_lines(
        sink,
        server_items(id, |server, caller| {
            lines(|out| {
                if tag.is_empty() {
                    server.registry_tags(caller, registry, out)
                } else {
                    server.tag_entries(caller, registry, tag, out)
                }
            })
        }),
    )
}

/// `registry_entry` (ABI 1.24): the JSON of a data-driven registry entry.
pub(super) unsafe extern "C" fn registry_entry(
    id: abi::PluginId,
    registry: abi::Str,
    key: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    let (Ok(registry), Ok(key)) = (arg(registry), arg(key)) else {
        return status::INVALID_ARGUMENT;
    };
    match server_items(id, |server, caller| {
        server.registry_entry(caller, registry, key)
    }) {
        Ok(json) => write_sink(sink, json.as_bytes()),
        Err(s) => s,
    }
}

pub(super) unsafe extern "C" fn vanilla_server_jar(
    id: abi::PluginId,
    out: *mut abi::StrBuf,
) -> Status {
    with(id, |inner, plugin| {
        let call = crate::v2::HostCall { inner, plugin };
        match crate::v2::hosting::HostingHost::vanilla_server_jar(&call) {
            Ok(path) => write_str(out, &path),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn entity_ids_reserve(
    id: abi::PluginId,
    count: u32,
    out: *mut i32,
) -> Status {
    on_server_v2(
        id,
        |server, caller| match HostingGlobal::reserve_entity_ids(server, caller, count) {
            Ok(first) => write(out, first),
            Err(e) => e.code,
        },
    )
}

pub(super) unsafe extern "C" fn data_packs(
    id: abi::PluginId,
    folder: *mut abi::StrBuf,
    sink: *const abi::ByteSink,
) -> Status {
    let r = server_items(id, |server, caller| {
        let dir = server.data_pack_dir(caller)?;
        Ok((dir, lines(|out| server.data_packs(caller, out))?))
    });
    match r {
        Ok((dir, packs)) => match write_str(folder, &dir) {
            status::OK => write_sink(sink, packs.as_bytes()),
            s => s,
        },
        Err(s) => s,
    }
}

pub(super) unsafe extern "C" fn player_update_commands(
    id: abi::PluginId,
    player: abi::Uuid,
) -> Status {
    v1_status(server_items(id, |server, caller| {
        server.update(caller, player)
    }))
}

pub(super) unsafe extern "C" fn packet_subscribe(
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

pub(super) unsafe extern "C" fn packet_unsubscribe(id: abi::PluginId, handle: u64) -> Status {
    with(id, |inner, plugin| {
        inner.packets.remove(plugin.local, Some(handle))
    })
}

pub(super) unsafe extern "C" fn packet_id(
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

pub(super) unsafe extern "C" fn packet_name(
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

pub(super) unsafe extern "C" fn packet_send(
    id: abi::PluginId,
    player: abi::Uuid,
    body: abi::Bytes,
    flags: u32,
) -> Status {
    // SAFETY: the plugin passes bytes valid for the call.
    let Some(body) = (unsafe { bytes(body) }) else {
        return status::INVALID_ARGUMENT;
    };
    v1_status(server_items(id, |server, caller| {
        server.send(caller, player, body, flags)
    }))
}

pub(super) unsafe extern "C" fn packet_receive(
    id: abi::PluginId,
    player: abi::Uuid,
    body: abi::Bytes,
    flags: u32,
) -> Status {
    // SAFETY: the plugin passes bytes valid for the call.
    let Some(body) = (unsafe { bytes(body) }) else {
        return status::INVALID_ARGUMENT;
    };
    v1_status(server_items(id, |server, caller| {
        server.receive(caller, player, body, flags)
    }))
}

pub(super) unsafe extern "C" fn protocol_version(id: abi::PluginId, out: *mut i32) -> Status {
    with(id, |_, _| write(out, soulshale_protocol::PROTOCOL_VERSION))
}
