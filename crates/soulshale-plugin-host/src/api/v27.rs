//! The host functions added with ABI 1.27: plugin NPCs (mobs and player NPCs a plugin
//! controls), straight movement and melee attacks of mobs; on `soulshale.ai`.

use soulshale_abi::{self as abi, Status, status};

use super::{name_arg, on_world, v2_status, write};
use crate::v2;

/// `npc_spawn` (ABI 1.27).
pub(crate) unsafe extern "C" fn npc_spawn(
    raw: *mut abi::Context,
    world: u32,
    spec: *const abi::NpcSpec,
    out: *mut abi::Uuid,
) -> Status {
    on_world(raw, world, |w| {
        // SAFETY: the plugin passes a valid record or null, valid for the call.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        if (spec.size as usize) < size_of::<abi::NpcSpec>() {
            return status::INVALID_ARGUMENT;
        }
        let Some(kind) = name_arg(spec.entity_type)
            .ok()
            .and_then(|k| v2::keys::intern(k).ok())
        else {
            return status::INVALID_ARGUMENT;
        };
        let handle = v2::Owned::handle(w.v2());
        let npc = abi::v2::ai::NpcSpec {
            size: v2::table_size::<abi::v2::ai::NpcSpec>(),
            kind,
            pos: spec.pos,
            yaw: spec.yaw,
            pitch: spec.pitch,
            uuid: spec.uuid,
            name: spec.name,
            properties: spec.properties,
            flags: spec.flags,
        };
        match v2::AiWrite::spawn_npc(w.v2(), handle, &npc) {
            Ok(_) if out.is_null() => status::OK,
            Ok(uuid) => write(out, uuid),
            Err(e) => e.code,
        }
    })
}

/// `npc_set_profile` (ABI 1.27).
pub(crate) unsafe extern "C" fn npc_set_profile(
    raw: *mut abi::Context,
    world: u32,
    npc: abi::Uuid,
    name: abi::Str,
    props: abi::Str,
) -> Status {
    on_world(raw, world, |w| {
        let (Ok(name), Ok(props)) = (super::arg(name), super::arg(props)) else {
            return status::INVALID_ARGUMENT;
        };
        v2_status(
            v2::AiWrite::set_npc_profile(w.v2(), npc, name, props),
            |()| status::OK,
        )
    })
}

/// `mob_move_to` (ABI 1.27).
pub(crate) unsafe extern "C" fn mob_move_to(
    raw: *mut abi::Context,
    world: u32,
    mob: abi::Uuid,
    to: abi::Vec3,
    speed: f64,
) -> Status {
    on_world(raw, world, |w| {
        v2_status(v2::AiWrite::move_to(w.v2(), mob, to, speed), |()| {
            status::OK
        })
    })
}

/// `entity_attack` (ABI 1.27).
pub(crate) unsafe extern "C" fn entity_attack(
    raw: *mut abi::Context,
    world: u32,
    mob: abi::Uuid,
    target: abi::Uuid,
    out: *mut u32,
) -> Status {
    on_world(raw, world, |w| {
        match v2::AiWrite::attack(w.v2(), mob, target) {
            Ok(_) if out.is_null() => status::OK,
            Ok(hit) => write(out, u32::from(hit)),
            Err(e) => e.code,
        }
    })
}
