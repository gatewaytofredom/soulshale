//! The item functions of ABI 1 (slots of entities, `player_give`, plugin menus, item
//! components and item persistent data) on top of `soulshale.items` and
//! `soulshale.inventories`: ABI 1 passes stacks as SNBT, ABI 2 as handles.

use soulshale_abi::v2::{self, item_stack};
use soulshale_abi::{self as abi, Status, status};
use soulshale_nbt::Tag;

use super::{arg, ctx, guard, name_arg, opt_arg, snbt, with_owned, write, write_sink};
use crate::v2::{Caller, Error, InventoriesRead, InventoriesWrite, Server, World};

/// The longest menu title in bytes.
const MAX_TITLE: usize = 32 * 1024;

/// A status of an ABI 2 result.
fn code<T>(r: &crate::v2::Result<T>) -> Status {
    r.as_ref().map_or_else(|e| e.code, |_| status::OK)
}

/// Runs `f` with the server and the owned world of a context call.
fn world_items<R>(
    raw: *mut abi::Context,
    world: u32,
    f: impl FnOnce(&mut dyn World, &dyn Server, &Caller<'_>) -> crate::v2::Result<R>,
) -> Result<R, Status> {
    // SAFETY: checked against the contexts of this thread's running callbacks.
    let id = unsafe { ctx(raw) }
        .ok_or(status::INVALID_ARGUMENT)?
        .plugin
        .abi_id;
    let mut result = None;
    let s = crate::v2::generate::run(|| {
        crate::v2::global(id, |server, caller| {
            let s = with_owned(raw, world, |w| {
                let r = f(w, server, caller);
                let s = code(&r);
                result = Some(r);
                s
            });
            match s {
                status::OK => Ok(()),
                s => Err(Error::code(s)),
            }
        })
    });
    match result {
        Some(r) => r.map_err(|e| e.code),
        None => Err(s),
    }
}

/// Runs `f` with the server for a call of any thread.
pub(super) fn server_items<R>(
    id: abi::PluginId,
    f: impl FnOnce(&dyn Server, &Caller<'_>) -> crate::v2::Result<R>,
) -> Result<R, Status> {
    let mut result = None;
    let s = crate::v2::generate::run(|| {
        crate::v2::global(id, |server, caller| {
            result = Some(f(server, caller));
            Ok(())
        })
    });
    match result {
        Some(r) => r.map_err(|e| e.code),
        None => Err(s),
    }
}

/// Runs `f` with a handle of `item` (SNBT) and releases it.
fn with_stack<R>(
    server: &dyn Server,
    caller: Caller<'_>,
    item: &str,
    f: impl FnOnce(v2::ItemStack) -> crate::v2::Result<R>,
) -> crate::v2::Result<R> {
    let caller = &caller;
    let stack = server.from_snbt(caller, item)?;
    let result = f(stack);
    server.release(caller, stack)?;
    result
}

/// The SNBT of a stack, which it releases.
fn take_snbt(
    server: &dyn Server,
    caller: Caller<'_>,
    stack: v2::ItemStack,
) -> crate::v2::Result<String> {
    let caller = &caller;
    let snbt = server.to_snbt(caller, stack);
    server.release(caller, stack)?;
    snbt
}

/// The checked SNBT text of a stack argument.
fn item_text<'a>(item: abi::Str) -> Result<&'a str, Status> {
    snbt(item)?;
    arg(item)
}

fn sink_result(sink: *const abi::ByteSink, r: Result<String, Status>) -> Status {
    match r {
        Ok(s) => write_sink(sink, s.as_bytes()),
        Err(s) => s,
    }
}

pub(crate) unsafe extern "C" fn player_give(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    item: abi::Str,
) -> Status {
    guard(|| {
        let item = match snbt(item) {
            Ok(c) if !c.is_empty() => c,
            Ok(_) => return status::INVALID_ARGUMENT,
            Err(s) => return s,
        };
        let count = match item.get("count").map(Tag::as_i64) {
            None => None,
            Some(Some(n)) => match u32::try_from(n) {
                Ok(n) => Some(n),
                Err(_) => return status::INVALID_ARGUMENT,
            },
            Some(None) => return status::INVALID_ARGUMENT,
        };
        let text = soulshale_nbt::snbt::to_string(&Tag::Compound(item));
        let r = world_items(raw, world, |w, server, caller| {
            with_stack(server, *caller, &text, |stack| {
                if stack == item_stack::EMPTY {
                    return Err(Error::invalid("unknown item"));
                }
                if let Some(count) = count {
                    server.set_count(caller, stack, count)?;
                }
                InventoriesWrite::give(w, player, stack)
            })
        });
        r.err().unwrap_or(status::OK)
    })
}

pub(crate) unsafe extern "C" fn entity_item_get(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    slot: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    guard(|| {
        let Ok(slot) = name_arg(slot) else {
            return status::INVALID_ARGUMENT;
        };
        let r = world_items(raw, world, |w, server, caller| {
            let stack = InventoriesRead::slot(&*w, entity, slot)?;
            take_snbt(server, *caller, stack)
        });
        sink_result(sink, r)
    })
}

pub(crate) unsafe extern "C" fn entity_item_set(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    slot: abi::Str,
    item: abi::Str,
) -> Status {
    guard(|| {
        let (Ok(slot), Ok(item)) = (name_arg(slot), item_text(item)) else {
            return status::INVALID_ARGUMENT;
        };
        let r = world_items(raw, world, |w, server, caller| {
            with_stack(server, *caller, item, |stack| {
                InventoriesWrite::set_slot(w, entity, slot, stack)
            })
        });
        r.err().unwrap_or(status::OK)
    })
}

/// The stacks of a plugin menu from an SNBT list of stacks with `Slot`.
fn menu_items(
    server: &dyn Server,
    caller: Caller<'_>,
    list: &str,
    out: &mut Vec<v2::inventories::SlotItem>,
) -> crate::v2::Result<()> {
    let caller = &caller;
    if list.trim().is_empty() {
        return Ok(());
    }
    let Ok(Tag::List(list)) = soulshale_nbt::snbt::parse(list) else {
        return Err(Error::invalid("the items are no SNBT list"));
    };
    for tag in &list.0 {
        let Tag::Compound(c) = tag else {
            return Err(Error::invalid("an item is no compound"));
        };
        let slot = c
            .get("Slot")
            .and_then(Tag::as_i64)
            .and_then(|s| u32::try_from(s).ok())
            .ok_or_else(|| Error::invalid("an item has no slot"))?;
        let mut item = c.clone();
        item.remove("Slot");
        let stack = server.from_snbt(
            caller,
            &soulshale_nbt::snbt::to_string(&Tag::Compound(item)),
        )?;
        out.push(v2::inventories::SlotItem { slot, stack });
    }
    Ok(())
}

pub(crate) unsafe extern "C" fn menu_open(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    spec: *const abi::MenuSpec,
    out: *mut u32,
) -> Status {
    guard(|| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        if (spec.size as usize) < size_of::<abi::MenuSpec>() || out.is_null() {
            return status::INVALID_ARGUMENT;
        }
        let (Ok(_), Ok(title), Ok(items)) =
            (name_arg(spec.menu_type), arg(spec.title), arg(spec.items))
        else {
            return status::INVALID_ARGUMENT;
        };
        if title.len() > MAX_TITLE || items.len() > abi::limits::MAX_SNBT as usize {
            return status::INVALID_ARGUMENT;
        }
        let r = world_items(raw, world, |w, server, caller| {
            let mut slots = Vec::new();
            let mut result = menu_items(server, *caller, items, &mut slots);
            if result.is_ok() {
                let spec = v2::inventories::MenuSpec {
                    size: crate::v2::table_size::<v2::inventories::MenuSpec>(),
                    menu_type: spec.menu_type,
                    title: v2::Text {
                        text: spec.title,
                        format: spec.format,
                    },
                    items: v2::Items::new(&slots),
                    container: 0,
                    bound: 0,
                    block: v2::BlockPos { x: 0, y: 0, z: 0 },
                    offers: v2::Str::EMPTY,
                };
                result = InventoriesWrite::open_menu(w, player, &spec).and_then(|id| {
                    match write(out, id) {
                        status::OK => Ok(()),
                        s => Err(Error::code(s)),
                    }
                });
            }
            for slot in slots {
                server.release(caller, slot.stack)?;
            }
            result
        });
        r.err().unwrap_or(status::OK)
    })
}

pub(crate) unsafe extern "C" fn menu_item(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    slot: u32,
    sink: *const abi::ByteSink,
) -> Status {
    guard(|| {
        let r = world_items(raw, world, |w, server, caller| {
            let stack = InventoriesRead::menu_slot(&*w, player, slot)?;
            take_snbt(server, *caller, stack)
        });
        sink_result(sink, r)
    })
}

pub(crate) unsafe extern "C" fn menu_set_item(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    slot: u32,
    item: abi::Str,
) -> Status {
    guard(|| {
        let item = match item_text(item) {
            Ok(item) => item,
            Err(s) => return s,
        };
        let r = world_items(raw, world, |w, server, caller| {
            with_stack(server, *caller, item, |stack| {
                InventoriesWrite::set_menu_slot(w, player, slot, stack)
            })
        });
        r.err().unwrap_or(status::OK)
    })
}

pub(crate) unsafe extern "C" fn menu_close(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
) -> Status {
    guard(|| {
        let r = world_items(raw, world, |w, _, _| {
            InventoriesWrite::close_menu(w, player)
        });
        r.err().unwrap_or(status::OK)
    })
}

/// Runs `f` with a handle of a non-empty `item` (SNBT): ABI 1 refuses the empty stack.
fn with_item<R>(
    server: &dyn Server,
    caller: Caller<'_>,
    item: &str,
    f: impl FnOnce(v2::ItemStack) -> crate::v2::Result<R>,
) -> crate::v2::Result<R> {
    let caller = &caller;
    with_stack(server, *caller, item, |stack| {
        if stack == item_stack::EMPTY {
            return Err(Error::invalid("the empty stack"));
        }
        f(stack)
    })
}

pub(crate) unsafe extern "C" fn item_component(
    id: abi::PluginId,
    item: abi::Str,
    component: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    let (Ok(item), Ok(component)) = (item_text(item), name_arg(component)) else {
        return status::INVALID_ARGUMENT;
    };
    let r = server_items(id, |server, caller| {
        with_item(server, *caller, item, |stack| {
            server.component(caller, stack, component)
        })
    });
    sink_result(sink, r)
}

pub(crate) unsafe extern "C" fn item_set_component(
    id: abi::PluginId,
    item: abi::Str,
    component: abi::Str,
    value: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    let (Ok(item), Ok(component), Ok(value)) =
        (item_text(item), name_arg(component), opt_arg(value))
    else {
        return status::INVALID_ARGUMENT;
    };
    let r = server_items(id, |server, caller| {
        with_item(server, *caller, item, |stack| {
            server.set_component(caller, stack, component, value.unwrap_or(""))?;
            server.to_snbt(caller, stack)
        })
    });
    sink_result(sink, r)
}

pub(crate) unsafe extern "C" fn item_data_get(
    id: abi::PluginId,
    item: abi::Str,
    key: abi::Str,
    kind: *mut u32,
    sink: *const abi::ByteSink,
) -> Status {
    let (Ok(item), Ok(key)) = (item_text(item), arg(key)) else {
        return status::INVALID_ARGUMENT;
    };
    let r = server_items(id, |server, caller| {
        with_stack(server, *caller, item, |stack| {
            let mut found = None;
            server.data(caller, stack, key, &mut |value| {
                // SAFETY: the value's bytes are valid during the push.
                let bytes = unsafe { crate::v2::generate::bytes_arg(value.bytes) };
                found = Some((value.kind, bytes.to_vec()));
            })?;
            found.ok_or_else(|| Error::not_found("no such data"))
        })
    });
    match r {
        Ok((t, bytes)) => match write(kind, t) {
            status::OK => write_sink(sink, &bytes),
            s => s,
        },
        Err(s) => s,
    }
}

pub(crate) unsafe extern "C" fn item_data_set(
    id: abi::PluginId,
    item: abi::Str,
    key: abi::Str,
    kind: u32,
    value: abi::Bytes,
    sink: *const abi::ByteSink,
) -> Status {
    let (Ok(item), Ok(key)) = (item_text(item), arg(key)) else {
        return status::INVALID_ARGUMENT;
    };
    let value = v2::DataValue { kind, bytes: value };
    let r = server_items(id, |server, caller| {
        with_stack(server, *caller, item, |stack| {
            server
                .set_data(caller, stack, key, &value)
                .map_err(|e| match e.code {
                    v2::status::LIMIT => Error::code(status::INVALID_ARGUMENT),
                    _ => e,
                })?;
            server.to_snbt(caller, stack)
        })
    });
    sink_result(sink, r)
}

pub(crate) unsafe extern "C" fn item_data_remove(
    id: abi::PluginId,
    item: abi::Str,
    key: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    let (Ok(item), Ok(key)) = (item_text(item), arg(key)) else {
        return status::INVALID_ARGUMENT;
    };
    let r = server_items(id, |server, caller| {
        with_stack(server, *caller, item, |stack| {
            server.remove_data(caller, stack, key)?;
            server.to_snbt(caller, stack)
        })
    });
    sink_result(sink, r)
}

pub(crate) unsafe extern "C" fn item_data_keys(
    id: abi::PluginId,
    item: abi::Str,
    sink: *const abi::ByteSink,
) -> Status {
    let Ok(item) = item_text(item) else {
        return status::INVALID_ARGUMENT;
    };
    let r = server_items(id, |server, caller| {
        with_stack(server, *caller, item, |stack| {
            let mut keys = Vec::new();
            server.data_keys(caller, stack, &mut |key| {
                // SAFETY: the key is valid during the push.
                keys.push(unsafe { super::str(*key) }.to_owned());
            })?;
            Ok(keys.join("\n"))
        })
    });
    sink_result(sink, r)
}

/// The status of an ABI 2 call without a result.
pub(super) fn v1_status(r: Result<(), Status>) -> Status {
    r.err().unwrap_or(status::OK)
}

/// The elements a list function pushes, one per line (ABI 1's lists).
pub(super) fn lines(
    f: impl FnOnce(&mut dyn FnMut(&v2::Str)) -> crate::v2::Result<()>,
) -> crate::v2::Result<String> {
    let mut text = String::new();
    f(&mut |s| {
        if !text.is_empty() {
            text.push('\n');
        }
        // SAFETY: the element is valid during the push.
        text.push_str(unsafe { super::str(*s) });
    })?;
    Ok(text)
}

/// Writes lines of a list function to a plugin's sink.
pub(super) fn write_lines(sink: *const abi::ByteSink, r: Result<String, Status>) -> Status {
    sink_result(sink, r)
}
