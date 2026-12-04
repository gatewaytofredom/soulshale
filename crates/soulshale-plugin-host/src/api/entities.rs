//! ABI 1's entity functions on `soulshale.entities`: the v1 records, names and property
//! codes converted to ABI 2's.

use soulshale_abi::{self as abi, Status, status};

use super::{
    arg, ctx, guard, name_arg, on_world, opt_arg, str, v2_status, write, write_sink, write_str,
};
use crate::v2;

pub(crate) unsafe extern "C" fn player_position(
    raw: *mut abi::Context,
    player: abi::Uuid,
    out: *mut abi::Vec3,
) -> Status {
    guard(|| {
        // SAFETY: the plugin passes the context of the running callback.
        let Some(mut ctx) = (unsafe { ctx(raw) }) else {
            return status::INVALID_ARGUMENT;
        };
        let Some(world) = ctx.world.as_deref_mut() else {
            return status::WRONG_OWNER;
        };
        match v2::EntitiesRead::location(world.v2(), player) {
            Ok(l) => write(out, l.pos),
            Err(_) => status::WRONG_OWNER,
        }
    })
}

pub(crate) unsafe extern "C" fn entity_data_get(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    key: abi::Str,
    kind: *mut u32,
    sink: *const abi::ByteSink,
) -> Status {
    on_world(raw, world, |w| {
        let key = match arg(key) {
            Ok(k) => k,
            Err(s) => return s,
        };
        let mut result = status::NOT_FOUND;
        let found = v2::EntitiesRead::data(w.v2(), entity, key, &mut |v| {
            result = match write(kind, v.kind) {
                status::OK => write_sink(sink, unsafe_bytes(v.bytes)),
                s => s,
            };
        });
        v2_status(found, |()| result)
    })
}

/// The bytes of a value the host handed out for the call.
pub(crate) fn unsafe_bytes<'a>(b: abi::Bytes) -> &'a [u8] {
    if b.len == 0 || b.ptr.is_null() {
        return &[];
    }
    // SAFETY: the host's bytes are valid for the call.
    unsafe { std::slice::from_raw_parts(b.ptr, b.len) }
}

pub(crate) unsafe extern "C" fn entity_data_set(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    key: abi::Str,
    kind: u32,
    value: abi::Bytes,
) -> Status {
    on_world(raw, world, |w| {
        let key = match arg(key) {
            Ok(k) => k,
            Err(s) => return s,
        };
        let value = abi::v2::DataValue { kind, bytes: value };
        match v2::EntitiesWrite::set_data(w.v2(), entity, key, &value) {
            Ok(()) => status::OK,
            // ABI 1 refuses a key over the limit as an invalid argument.
            Err(e) if e.code == abi::v2::status::LIMIT => status::INVALID_ARGUMENT,
            Err(e) => e.code,
        }
    })
}

pub(crate) unsafe extern "C" fn entity_data_remove(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    key: abi::Str,
) -> Status {
    on_world(raw, world, |w| match arg(key) {
        Ok(key) => v2_status(v2::EntitiesWrite::remove_data(w.v2(), entity, key), |()| {
            status::OK
        }),
        Err(s) => s,
    })
}

pub(crate) unsafe extern "C" fn entity_data_keys(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    sink: *const abi::ByteSink,
) -> Status {
    on_world(raw, world, |w| {
        let mut keys = Vec::new();
        let found = v2::EntitiesRead::data_keys(w.v2(), entity, &mut |k| {
            // SAFETY: the host's string is valid for the call.
            keys.push(unsafe { str(*k) }.to_owned());
        });
        v2_status(found, |()| write_sink(sink, keys.join("\n").as_bytes()))
    })
}

pub(crate) unsafe extern "C" fn player_get(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    prop: u32,
    out: *mut f64,
) -> Status {
    on_world(raw, world, |w| match player_prop(prop) {
        Some(prop) => v2_status(v2::EntitiesRead::get(w.v2(), player, prop), |v| {
            write(out, v.f)
        }),
        None => status::INVALID_ARGUMENT,
    })
}

/// The ABI 2 entity property of an ABI 1 player property.
pub(crate) fn player_prop(prop: u32) -> Option<u32> {
    use abi::player_prop as v1;
    use abi::v2::entities::prop as p;
    Some(match prop {
        v1::HEALTH => p::HEALTH,
        v1::MAX_HEALTH => p::MAX_HEALTH,
        v1::AIR => p::AIR,
        v1::FIRE_TICKS => p::FIRE_TICKS,
        v1::FOOD => p::PLAYER_FOOD,
        v1::SATURATION => p::PLAYER_SATURATION,
        v1::EXHAUSTION => p::PLAYER_EXHAUSTION,
        v1::XP_LEVEL => p::PLAYER_XP_LEVEL,
        v1::XP_PROGRESS => p::PLAYER_XP_PROGRESS,
        v1::XP_TOTAL => p::PLAYER_XP_TOTAL,
        v1::GAME_MODE => p::PLAYER_GAME_MODE,
        v1::FLYING => p::PLAYER_FLYING,
        v1::MAY_FLY => p::PLAYER_MAY_FLY,
        v1::FLY_SPEED => p::PLAYER_FLY_SPEED,
        v1::WALK_SPEED => p::PLAYER_WALK_SPEED,
        v1::SELECTED_SLOT => p::PLAYER_SELECTED_SLOT,
        v1::SLEEPING_IGNORED => p::PLAYER_SLEEPING_IGNORED,
        v1::PLAYER_TIME => p::PLAYER_TIME,
        v1::PLAYER_TIME_FIXED => p::PLAYER_TIME_FIXED,
        v1::PLAYER_WEATHER => p::PLAYER_WEATHER,
        _ => return None,
    })
}

/// A number as an ABI 2 property value.
pub(crate) fn float_value(v: f64) -> abi::v2::Value {
    abi::v2::Value {
        tag: abi::v2::value_tag::FLOAT,
        i: 0,
        f: v,
        v: abi::Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        uuid: abi::Uuid::NIL,
        key: abi::v2::key::NONE,
        text: abi::Str::new(""),
    }
}

pub(crate) unsafe extern "C" fn player_set(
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
        match player_prop(prop) {
            Some(prop) => v2_status(
                v2::EntitiesWrite::set(w.v2(), player, prop, &float_value(value)),
                |()| status::OK,
            ),
            None => status::INVALID_ARGUMENT,
        }
    })
}

pub(crate) unsafe extern "C" fn entity_location(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    out: *mut abi::Location,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesRead::location(w.v2(), entity), |l| {
            write(
                out,
                abi::Location {
                    world: l.world.index,
                    pos: l.pos,
                    yaw: l.yaw,
                    pitch: l.pitch,
                },
            )
        })
    })
}

pub(crate) unsafe extern "C" fn entity_type(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesRead::kind(w.v2(), entity), |k| {
            write_str(out, v2::keys::name(k).unwrap_or_default())
        })
    })
}

pub(crate) unsafe extern "C" fn entity_teleport(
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
        let to = abi::v2::Location {
            world: abi::v2::WorldHandle {
                index: to.world,
                generation: 0,
            },
            pos: to.pos,
            yaw: to.yaw,
            pitch: to.pitch,
        };
        v2_status(v2::EntitiesWrite::teleport(w.v2(), entity, &to), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn entity_set_velocity(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    v: abi::Vec3,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesWrite::set_velocity(w.v2(), entity, v), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn entity_spawn(
    raw: *mut abi::Context,
    world: u32,
    kind: abi::Str,
    pos: abi::Vec3,
    nbt: abi::Str,
    out: *mut abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        let Some(kind) = name_arg(kind).ok().and_then(|k| v2::keys::intern(k).ok()) else {
            return status::INVALID_ARGUMENT;
        };
        let handle = v2::Owned::handle(w.v2());
        let spec = abi::v2::entities::SpawnSpec {
            size: v2::table_size::<abi::v2::entities::SpawnSpec>(),
            kind,
            pos,
            yaw: 0.0,
            pitch: 0.0,
            nbt,
        };
        match v2::EntitiesWrite::spawn(w.v2(), handle, &spec) {
            Ok(_) if out.is_null() => status::OK,
            Ok(uuid) => write(out, uuid),
            Err(e) => e.code,
        }
    })
}

pub(crate) unsafe extern "C" fn entity_remove(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesWrite::remove(w.v2(), entity), |()| status::OK)
    })
}

/// The key of an optional type name of ABI 1 (empty: any).
pub(crate) fn kind_key(kind: abi::Str) -> Result<abi::v2::Key, Status> {
    match opt_arg(kind)? {
        Some(name) => v2::keys::intern(name).map_err(|e| e.code),
        None => Ok(abi::v2::key::NONE),
    }
}

pub(crate) unsafe extern "C" fn entities_near(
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
        let Ok(kind) = kind_key(kind) else {
            return status::INVALID_ARGUMENT;
        };
        if cap > 0 && out.is_null() {
            return status::INVALID_ARGUMENT;
        }
        let handle = v2::Owned::handle(w.v2());
        let mut n = 0usize;
        let found = v2::EntitiesRead::near(w.v2(), handle, center, radius, kind, &mut |uuid| {
            if n < cap {
                // SAFETY: the plugin passes `cap` writable entries.
                unsafe { out.add(n).write(*uuid) };
            }
            n += 1;
        });
        v2_status(found, |()| write(count, n))
    })
}

pub(crate) unsafe extern "C" fn entities_in_box(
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
        let Ok(kind) = kind_key(kind) else {
            return status::INVALID_ARGUMENT;
        };
        if cap > 0 && out.is_null() {
            return status::INVALID_ARGUMENT;
        }
        let handle = v2::Owned::handle(w.v2());
        let area = abi::Aabb { min, max };
        let mut n = 0usize;
        let found = v2::EntitiesRead::in_box(w.v2(), handle, area, kind, &mut |e| {
            if n < cap {
                let kind = v2::keys::name(e.kind)
                    .and_then(soulshale_data::entity::EntityTypeId::by_name)
                    .map_or(u32::MAX, |k| u32::from(k.0));
                let record = abi::EntityInfo {
                    uuid: e.uuid,
                    pos: e.pos,
                    yaw: e.yaw,
                    pitch: e.pitch,
                    kind,
                };
                // SAFETY: the plugin passes `cap` writable entries.
                unsafe { out.add(n).write(record) };
            }
            n += 1;
        });
        v2_status(found, |()| write(count, n))
    })
}

pub(crate) unsafe extern "C" fn entity_nbt(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    sink: *const abi::ByteSink,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesRead::nbt(w.v2(), entity), |snbt| {
            write_sink(sink, snbt.as_bytes())
        })
    })
}

pub(crate) unsafe extern "C" fn entity_nbt_merge(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    nbt: abi::Str,
) -> Status {
    on_world(raw, world, |w| match arg(nbt) {
        Ok(nbt) => v2_status(v2::EntitiesWrite::merge_nbt(w.v2(), entity, nbt), |()| {
            status::OK
        }),
        Err(s) => s,
    })
}

pub(crate) unsafe extern "C" fn entity_effect_add(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    effect: abi::Str,
    duration: i32,
    amplifier: i32,
    flags: u32,
) -> Status {
    on_world(raw, world, |w| {
        let Some(effect) = name_arg(effect).ok().and_then(|e| v2::keys::intern(e).ok()) else {
            return status::INVALID_ARGUMENT;
        };
        let spec = abi::v2::entities::EffectSpec {
            size: v2::table_size::<abi::v2::entities::EffectSpec>(),
            effect,
            duration_ticks: duration,
            amplifier,
            flags,
        };
        v2_status(v2::EntitiesWrite::add_effect(w.v2(), entity, &spec), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn entity_effect_remove(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    effect: abi::Str,
) -> Status {
    on_world(raw, world, |w| match kind_key(effect) {
        Ok(effect) => v2_status(
            v2::EntitiesWrite::remove_effect(w.v2(), entity, effect),
            |()| status::OK,
        ),
        Err(s) => s,
    })
}
