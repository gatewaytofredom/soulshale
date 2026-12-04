//! The host functions added with ABI 1.6: typed entity values, passengers, attributes, mob
//! targets, navigation and goals; biomes, light, chunk tickets, the world border, explosions
//! and ray traces; chunk populators; plugin menus; item components and item persistent data.

use soulshale_abi::{self as abi, Status, status};

use super::worlds::{on_v2_world, v1_done, v1_status, v1_write};
use super::{
    arg, block_box, entities::float_value, goal as v1_goal, guard, name_arg, on_world, text_arg,
    v2_status, with, write, write_str,
};
use crate::v2;

pub(crate) unsafe extern "C" fn entity_get(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    prop: u32,
    out: *mut f64,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesRead::get(w.v2(), entity, prop), |v| {
            write(out, v.f)
        })
    })
}

pub(crate) unsafe extern "C" fn entity_set(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    prop: u32,
    value: f64,
) -> Status {
    on_world(raw, world, |w| {
        if !value.is_finite() {
            return status::INVALID_ARGUMENT;
        }
        let value = float_value(value);
        v2_status(v2::EntitiesWrite::set(w.v2(), entity, prop, &value), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn entity_name(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesRead::name(w.v2(), entity), |name| {
            write_str(out, &name)
        })
    })
}

pub(crate) unsafe extern "C" fn entity_set_name(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    name: abi::Str,
    format: u32,
) -> Status {
    on_world(raw, world, |w| match text_arg(name, format) {
        Ok(name) => v2_status(v2::EntitiesWrite::set_name(w.v2(), entity, name), |()| {
            status::OK
        }),
        Err(s) => s,
    })
}

/// Collects the UUIDs of an ABI 2 list; writes up to `cap` of them and the total count.
fn write_uuids(
    out: *mut abi::Uuid,
    cap: usize,
    count: *mut usize,
    list: impl FnOnce(&mut dyn FnMut(&abi::Uuid)) -> v2::Result<()>,
) -> Status {
    if cap > 0 && out.is_null() {
        return status::INVALID_ARGUMENT;
    }
    let mut n = 0usize;
    let found = list(&mut |uuid| {
        if n < cap {
            // SAFETY: the plugin passes `cap` writable entries.
            unsafe { out.add(n).write(*uuid) };
        }
        n += 1;
    });
    v2_status(found, |()| write(count, n))
}

pub(crate) unsafe extern "C" fn entity_passengers(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    out: *mut abi::Uuid,
    cap: usize,
    count: *mut usize,
) -> Status {
    on_world(raw, world, |w| {
        write_uuids(out, cap, count, |f| {
            v2::EntitiesRead::passengers(w.v2(), entity, f)
        })
    })
}

/// `entity_viewers` (ABI 1.19): the players an entity is shown to.
pub(crate) unsafe extern "C" fn entity_viewers(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    out: *mut abi::Uuid,
    cap: usize,
    count: *mut usize,
) -> Status {
    on_world(raw, world, |w| {
        write_uuids(out, cap, count, |f| {
            v2::EntitiesRead::viewers(w.v2(), entity, f)
        })
    })
}

/// `entity_attribute_modifiers` (ABI 1.19): the modifiers of an attribute as JSON.
pub(crate) unsafe extern "C" fn entity_attribute_modifiers(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    attribute: abi::Str,
    out: *mut abi::StrBuf,
) -> Status {
    on_world(raw, world, |w| {
        let Some(attribute) = key_of(attribute) else {
            return status::INVALID_ARGUMENT;
        };
        let mut list = Vec::new();
        let found = v2::EntitiesRead::modifiers(w.v2(), entity, attribute, &mut |m| {
            // SAFETY: the host's string is valid for the call; ids are resource locations,
            // which need no escaping in JSON.
            let id = unsafe { super::str(m.id) };
            list.push(format!(
                "{{\"id\":\"{}\",\"amount\":{:?},\"operation\":{}}}",
                id, m.amount, m.operation
            ));
        });
        v2_status(found, |()| write_str(out, &format!("[{}]", list.join(","))))
    })
}

/// The key of an ABI 1 name argument.
fn key_of(name: abi::Str) -> Option<abi::v2::Key> {
    name_arg(name).ok().and_then(|n| v2::keys::intern(n).ok())
}

pub(crate) unsafe extern "C" fn entity_vehicle(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    out: *mut abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesRead::vehicle(w.v2(), entity), |v| write(out, v))
    })
}

pub(crate) unsafe extern "C" fn entity_mount(
    raw: *mut abi::Context,
    world: u32,
    passenger: abi::Uuid,
    vehicle: abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesWrite::mount(w.v2(), passenger, vehicle), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn entity_dismount(
    raw: *mut abi::Context,
    world: u32,
    passenger: abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::EntitiesWrite::dismount(w.v2(), passenger), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn entity_attribute(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    attribute: abi::Str,
    base: *mut f64,
    value: *mut f64,
) -> Status {
    on_world(raw, world, |w| {
        let Some(attribute) = key_of(attribute) else {
            return status::INVALID_ARGUMENT;
        };
        if base.is_null() || value.is_null() {
            return status::INVALID_ARGUMENT;
        }
        v2_status(
            v2::EntitiesRead::attribute(w.v2(), entity, attribute),
            |a| match write(base, a.base) {
                status::OK => write(value, a.value),
                s => s,
            },
        )
    })
}

pub(crate) unsafe extern "C" fn entity_attribute_set_base(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    attribute: abi::Str,
    value: f64,
) -> Status {
    on_world(raw, world, |w| {
        let Some(attribute) = key_of(attribute) else {
            return status::INVALID_ARGUMENT;
        };
        v2_status(
            v2::EntitiesWrite::set_attribute_base(w.v2(), entity, attribute, value),
            |()| status::OK,
        )
    })
}

pub(crate) unsafe extern "C" fn entity_attribute_modifier(
    raw: *mut abi::Context,
    world: u32,
    entity: abi::Uuid,
    attribute: abi::Str,
    id: abi::Str,
    amount: f64,
    operation: u32,
    add: u32,
) -> Status {
    on_world(raw, world, |w| {
        let (Some(attribute), Ok(id)) = (key_of(attribute), arg(id)) else {
            return status::INVALID_ARGUMENT;
        };
        let result = if add != 0 {
            let modifier = abi::v2::entities::AttributeModifier {
                id: abi::Str::new(id),
                amount,
                operation,
            };
            v2::EntitiesWrite::add_modifier(w.v2(), entity, attribute, &modifier)
        } else {
            v2::EntitiesWrite::remove_modifier(w.v2(), entity, attribute, id)
        };
        v2_status(result, |()| status::OK)
    })
}

pub(crate) unsafe extern "C" fn mob_target(
    raw: *mut abi::Context,
    world: u32,
    mob: abi::Uuid,
    out: *mut abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::AiRead::target(w.v2(), mob), |t| write(out, t))
    })
}

pub(crate) unsafe extern "C" fn mob_set_target(
    raw: *mut abi::Context,
    world: u32,
    mob: abi::Uuid,
    target: abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::AiWrite::set_target(w.v2(), mob, target), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn mob_navigate(
    raw: *mut abi::Context,
    world: u32,
    mob: abi::Uuid,
    to: abi::Vec3,
    speed: f64,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::AiWrite::navigate(w.v2(), mob, to, speed), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn mob_goal_add(
    raw: *mut abi::Context,
    world: u32,
    mob: abi::Uuid,
    spec: *const abi::GoalSpec,
    out: *mut u64,
) -> Status {
    guard(|| {
        // SAFETY: the plugin passes a valid spec or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        if (spec.size as usize) < size_of::<abi::GoalSpec>() || out.is_null() {
            if let Some(drop) = spec.drop {
                // SAFETY: the plugin's drop function for its own user data.
                unsafe { drop(spec.user) };
            }
            return status::INVALID_ARGUMENT;
        }
        // From here the ABI 2 goal owns the ABI 1 goal: dropping it frees the plugin's data.
        let goal = v1_goal::spec(*spec);
        on_world(raw, world, |w| {
            v2_status(v2::AiWrite::add_goal(w.v2(), mob, &goal), |id| {
                write(out, id)
            })
        })
    })
}

pub(crate) unsafe extern "C" fn mob_goal_remove(
    raw: *mut abi::Context,
    world: u32,
    mob: abi::Uuid,
    goal: u64,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::AiWrite::remove_goal(w.v2(), mob, goal), |()| status::OK)
    })
}

pub(crate) unsafe extern "C" fn mob_goals_clear(
    raw: *mut abi::Context,
    world: u32,
    mob: abi::Uuid,
    which: u32,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::AiWrite::clear_goals(w.v2(), mob, which), |()| {
            status::OK
        })
    })
}

pub(crate) unsafe extern "C" fn biome_get(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    out: *mut abi::StrBuf,
) -> Status {
    on_v2_world(raw, world, |w, h| match v2::BlocksRead::biome(w, h, pos) {
        Ok(biome) => write_str(out, v2::keys::name(biome).unwrap_or_default()),
        Err(e) => v1_status(&e),
    })
}

pub(crate) unsafe extern "C" fn biome_set(
    raw: *mut abi::Context,
    world: u32,
    area: *const abi::BlockBox,
    biome: abi::Str,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        let (Some(_), Ok(biome)) = (block_box(area), name_arg(biome)) else {
            return status::INVALID_ARGUMENT;
        };
        let Ok(biome) = v2::keys::intern(biome) else {
            return status::INVALID_ARGUMENT;
        };
        // SAFETY: checked by `block_box`.
        let area = unsafe { *area };
        v1_done(v2::BlocksWrite::set_biome(w, h, area, biome))
    })
}

pub(crate) unsafe extern "C" fn light_get(
    raw: *mut abi::Context,
    world: u32,
    pos: abi::BlockPos,
    sky: *mut u32,
    block: *mut u32,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        if sky.is_null() || block.is_null() {
            return status::INVALID_ARGUMENT;
        }
        match v2::BlocksRead::light(w, h, pos) {
            Ok(light) => match write(sky, light.sky) {
                status::OK => write(block, light.block),
                st => st,
            },
            Err(e) => v1_status(&e),
        }
    })
}

pub(crate) unsafe extern "C" fn chunk_state(
    raw: *mut abi::Context,
    world: u32,
    x: i32,
    z: i32,
    out: *mut u32,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        v1_write(out, v2::ChunksRead::state(w, h, x, z))
    })
}

pub(crate) unsafe extern "C" fn chunk_force_load(
    raw: *mut abi::Context,
    world: u32,
    x: i32,
    z: i32,
    on: u32,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        v1_done(v2::ChunksWrite::set_force_loaded(w, h, x, z, on != 0))
    })
}

pub(crate) unsafe extern "C" fn chunk_ticket(
    raw: *mut abi::Context,
    world: u32,
    x: i32,
    z: i32,
    add: u32,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        v1_done(v2::ChunksWrite::set_ticket(w, h, x, z, add != 0))
    })
}

pub(crate) unsafe extern "C" fn border_get(
    raw: *mut abi::Context,
    world: u32,
    out: *mut abi::BorderInfo,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        let border = v2::WorldsRead::border(w, h).map(|b| abi::BorderInfo {
            size: abi::size_of::<abi::BorderInfo>(),
            center_x: b.center_x,
            center_z: b.center_z,
            diameter: b.diameter,
            target: b.target,
            lerp_ticks: b.lerp_ticks,
            damage_per_block: b.damage_per_block,
            safe_zone: b.safe_zone,
            warning_blocks: b.warning_blocks,
            warning_time: b.warning_time,
        });
        v1_write(out, border)
    })
}

pub(crate) unsafe extern "C" fn border_set(
    raw: *mut abi::Context,
    world: u32,
    border: *const abi::BorderInfo,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(b) = (unsafe { border.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        if (b.size as usize) < size_of::<abi::BorderInfo>() {
            return status::INVALID_ARGUMENT;
        }
        let b = abi::v2::worlds::BorderInfo {
            size: v2::table_size::<abi::v2::worlds::BorderInfo>(),
            center_x: b.center_x,
            center_z: b.center_z,
            diameter: b.diameter,
            target: b.target,
            lerp_ticks: b.lerp_ticks,
            damage_per_block: b.damage_per_block,
            safe_zone: b.safe_zone,
            warning_blocks: b.warning_blocks,
            warning_time: b.warning_time,
        };
        v1_done(v2::WorldsWrite::set_border(w, h, &b))
    })
}

pub(crate) unsafe extern "C" fn explode(
    raw: *mut abi::Context,
    world: u32,
    center: abi::Vec3,
    power: f32,
    flags: u32,
    source: abi::Uuid,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        let spec = abi::v2::worlds::ExplosionSpec {
            size: v2::table_size::<abi::v2::worlds::ExplosionSpec>(),
            center,
            radius: power,
            flags,
            source,
        };
        v1_done(v2::WorldsWrite::explode(w, h, &spec))
    })
}

pub(crate) unsafe extern "C" fn raytrace(
    raw: *mut abi::Context,
    world: u32,
    from: abi::Vec3,
    to: abi::Vec3,
    flags: u32,
    ignore: abi::Uuid,
    out: *mut abi::RayHit,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        let ray = abi::v2::worlds::RaySpec {
            size: v2::table_size::<abi::v2::worlds::RaySpec>(),
            from,
            to,
            flags,
            ignore,
        };
        let hit = v2::WorldsRead::raytrace(w, h, &ray).map(|hit| abi::RayHit {
            size: abi::size_of::<abi::RayHit>(),
            kind: hit.kind,
            pos: hit.pos,
            block: hit.block,
            face: hit.face,
            entity: hit.entity,
        });
        v1_write(out, hit)
    })
}

pub(crate) unsafe extern "C" fn provide_chunk_populator(
    id: abi::PluginId,
    table: *const abi::ChunkPopulatorProvider,
) -> Status {
    with(id, |inner, plugin| {
        // SAFETY: the plugin passes a valid table or null.
        match unsafe { table.as_ref() } {
            Some(table) => super::status_of(inner.add_populator(plugin, table)),
            None if inner.is_reloading(plugin) => status::OK,
            None if !inner.may_register(plugin) => status::WRONG_PHASE,
            None => status::INVALID_ARGUMENT,
        }
    })
}
