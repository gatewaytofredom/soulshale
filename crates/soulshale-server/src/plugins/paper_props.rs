//! The entity properties Paper adds to Vanilla's (entities 2.5): `COLLIDABLE`, `AWARE`,
//! `INCENDIARY` and `MAX_AIR`, and the collidable exemptions (`COLLIDABLE_EXEMPT`). The game
//! keeps them in [`soulshale_game::paper_entity`] and gives each its behaviour.

use soulshale_abi::status;
use soulshale_abi::v2::Value;
use soulshale_abi::v2::entities::{ActionSpec, prop};
use soulshale_data::entity::ids;
use soulshale_game::entities::Entities;
use soulshale_game::mob::Family;
use soulshale_game::survival::player::MAX_AIR;
use soulshale_world::entity::EntityId;

use super::PluginWorld;
use super::player_props::{any_entity, whole};

type Result<T> = std::result::Result<T, i32>;

fn ours(p: u32) -> bool {
    matches!(
        p,
        prop::COLLIDABLE | prop::AWARE | prop::INCENDIARY | prop::MAX_AIR
    )
}

fn living(entities: &Entities, id: EntityId) -> bool {
    entities.mob(id).is_some() || entities.player(id).is_some()
}

/// A `Mob` (no armor stand or mannequin).
fn mob(entities: &Entities, id: EntityId) -> bool {
    entities
        .mob(id)
        .is_some_and(|m| m.kind.family() != Family::Decor)
}

/// A fireball (`AbstractHurtingProjectile`) or primed TNT: Bukkit's `Explosive`.
fn explosive(entities: &Entities, id: EntityId) -> bool {
    entities.store.get(id).is_some_and(|e| {
        let k = e.kind();
        k == ids::FIREBALL
            || k == ids::SMALL_FIREBALL
            || k == ids::DRAGON_FIREBALL
            || k == ids::WITHER_SKULL
            || k == ids::WIND_CHARGE
            || k == ids::BREEZE_WIND_CHARGE
            || k == ids::TNT
    })
}

fn flag(on: bool) -> f64 {
    if on { 1.0 } else { 0.0 }
}

/// One of this module's properties, `None` for the others; `INVALID_ARGUMENT` for an entity
/// without it.
pub(super) fn get(entities: &Entities, id: EntityId, p: u32) -> Option<Result<f64>> {
    if !ours(p) {
        return None;
    }
    let paper = entities.paper(id);
    Some(match p {
        prop::COLLIDABLE if living(entities, id) => Ok(flag(paper.is_none_or(|s| s.collidable))),
        prop::AWARE if mob(entities, id) => Ok(flag(entities.aware(id))),
        prop::INCENDIARY if explosive(entities, id) => {
            Ok(entities.incendiary(id).map_or(-1.0, flag))
        }
        prop::MAX_AIR => max_air(entities, id).map(f64::from),
        _ => Err(status::INVALID_ARGUMENT),
    })
}

fn max_air(entities: &Entities, id: EntityId) -> Result<i32> {
    if let Some(p) = entities.player(id) {
        return Ok(p.survival.max_air.unwrap_or(MAX_AIR));
    }
    let kind = entities.store.get(id).map(|e| e.kind());
    match kind {
        Some(kind) if entities.mob(id).is_some() => {
            Ok(entities.max_air(id, soulshale_game::paper_entity::default_max_air(kind)))
        }
        _ => Err(status::INVALID_ARGUMENT),
    }
}

/// Sets one of this module's properties, `None` for the others. Flags take 0 or 1,
/// `INCENDIARY` also -1, `MAX_AIR` whole ticks.
pub(super) fn set(w: &mut PluginWorld<'_>, id: EntityId, p: u32, value: f64) -> Option<Result<()>> {
    if !ours(p) {
        return None;
    }
    let entities = w.0.entities_mut();
    Some(set_in(entities, id, p, value))
}

fn set_in(entities: &mut Entities, id: EntityId, p: u32, value: f64) -> Result<()> {
    let done = match p {
        prop::COLLIDABLE if living(entities, id) => {
            let on = whole(value, 0..=1)? == 1;
            entities.change_paper(id, |s| s.collidable = on)
        }
        prop::AWARE if mob(entities, id) => entities.set_aware(id, whole(value, 0..=1)? == 1),
        prop::INCENDIARY if explosive(entities, id) => {
            let on = match whole(value, -1..=1)? {
                -1 => None,
                v => Some(v == 1),
            };
            entities.change_paper(id, |s| s.incendiary = on)
        }
        prop::MAX_AIR => {
            let max = whole(value, 0..=i32::MAX)?;
            if let Some(p) = entities.player_mut(id) {
                p.survival.max_air = (max != MAX_AIR).then_some(max);
                true
            } else if entities.mob(id).is_some() {
                entities.set_max_air(id, max)
            } else {
                false
            }
        }
        _ => false,
    };
    if done {
        Ok(())
    } else {
        Err(status::INVALID_ARGUMENT)
    }
}

/// `COLLIDABLE_EXEMPT`: changes the exemptions of a living entity; writes whether anything
/// changed.
pub(super) fn exempt(w: &mut PluginWorld<'_>, entity: u128, spec: &ActionSpec) -> Result<Value> {
    let entities = w.0.entities_mut();
    let id = any_entity(entities, entity)?;
    if !living(entities, id) {
        return Err(status::INVALID_ARGUMENT);
    }
    if !(0..=2).contains(&spec.arg) {
        return Err(status::INVALID_ARGUMENT);
    }
    let target = spec.target.to_u128();
    let mut changed = false;
    let known = entities.change_paper(id, |s| {
        let list = &mut s.exemptions;
        let before = list.len();
        match spec.arg {
            0 => list.retain(|&u| u != target),
            1 if !list.contains(&target) => list.push(target),
            2 => list.clear(),
            _ => {}
        }
        changed = list.len() != before;
    });
    if !known {
        return Err(status::NOT_FOUND);
    }
    Ok(super::entity_actions::flag(changed))
}
