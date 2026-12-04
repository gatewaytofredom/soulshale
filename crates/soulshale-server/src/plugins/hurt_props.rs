//! The entity properties of hits, healing and visibility: `NO_DAMAGE_TICKS`, `LAST_DAMAGE`,
//! `MAX_NO_DAMAGE_TICKS` (`LivingEntity.getNoDamageTicks`, `getLastDamage`,
//! `getMaximumNoDamageTicks`), a player's food rates (`HumanEntity.getSaturatedRegenRate`,
//! `getUnsaturatedRegenRate`, `getStarvationRate`) and `VISIBLE_BY_DEFAULT`
//! (`Entity.isVisibleByDefault`).

use soulshale_abi::status;
use soulshale_abi::v2::entities::prop;
use soulshale_game::entities::Entities;
use soulshale_world::entity::{EntityFlags, EntityId};

use super::PluginWorld;
use super::player_props::{float, whole};

type Result<T> = std::result::Result<T, i32>;

/// Vanilla's ticks of invulnerability after a full hit (`invulnerableDuration`).
const NO_DAMAGE_TICKS: i32 = 20;

/// Whether `prop` is one of this module's.
fn ours(prop: u32) -> bool {
    matches!(
        prop,
        prop::NO_DAMAGE_TICKS
            | prop::LAST_DAMAGE
            | prop::MAX_NO_DAMAGE_TICKS
            | prop::VISIBLE_BY_DEFAULT
            | prop::PLAYER_SATURATED_REGEN_RATE
            | prop::PLAYER_UNSATURATED_REGEN_RATE
            | prop::PLAYER_STARVATION_RATE
    )
}

/// Whether `prop` is one of a player's food rates.
fn food_rate(prop: u32) -> bool {
    matches!(
        prop,
        prop::PLAYER_SATURATED_REGEN_RATE
            | prop::PLAYER_UNSATURATED_REGEN_RATE
            | prop::PLAYER_STARVATION_RATE
    )
}

/// One of this module's properties, `None` for the others.
pub(super) fn get(entities: &Entities, id: EntityId, p: u32) -> Option<Result<f64>> {
    if !ours(p) {
        return None;
    }
    if p == prop::VISIBLE_BY_DEFAULT {
        let e = entities.store.get(id)?;
        let hidden = e.flags().contains(EntityFlags::HIDDEN_BY_DEFAULT);
        return Some(Ok(if hidden { 0.0 } else { 1.0 }));
    }
    if food_rate(p) {
        let Some(player) = entities.player(id) else {
            return Some(Err(status::INVALID_ARGUMENT));
        };
        let rates = player.survival.food.rates;
        return Some(Ok(f64::from(match p {
            prop::PLAYER_SATURATED_REGEN_RATE => rates.saturated,
            prop::PLAYER_UNSATURATED_REGEN_RATE => rates.unsaturated,
            _ => rates.starvation,
        })));
    }
    let (cooldown, last, max) = if let Some(player) = entities.player(id) {
        let s = &player.survival;
        (s.damage_cooldown, s.last_hurt, s.max_damage_cooldown)
    } else if let Some(m) = entities.mob(id) {
        let max = entities
            .max_damage_cooldown
            .get(&id)
            .copied()
            .unwrap_or(NO_DAMAGE_TICKS);
        (m.damage_cooldown, m.last_hurt, max)
    } else {
        return Some(Err(status::INVALID_ARGUMENT));
    };
    Some(Ok(match p {
        prop::NO_DAMAGE_TICKS => f64::from(cooldown),
        prop::LAST_DAMAGE => f64::from(last),
        _ => f64::from(max),
    }))
}

/// Sets one of this module's properties, `None` for the others. A changed default visibility
/// makes the world's players check their views again with the next tracker update.
pub(super) fn set(w: &mut PluginWorld<'_>, id: EntityId, p: u32, value: f64) -> Option<Result<()>> {
    if !ours(p) {
        return None;
    }
    let entities = w.0.entities_mut();
    if p == prop::VISIBLE_BY_DEFAULT {
        return Some(set_visible_by_default(entities, id, value));
    }
    if food_rate(p) {
        return Some(set_food_rate(entities, id, p, value));
    }
    Some(set_hurt(entities, id, p, value))
}

fn set_visible_by_default(entities: &mut Entities, id: EntityId, value: f64) -> Result<()> {
    let hidden = whole(value, 0..=1)? == 0;
    let mut e = entities.store.get_mut(id).ok_or(status::NOT_FOUND)?;
    if e.as_ref().flags().contains(EntityFlags::HIDDEN_BY_DEFAULT) == hidden {
        return Ok(());
    }
    e.set_flags(EntityFlags::HIDDEN_BY_DEFAULT, hidden);
    for (_, player) in entities.players.iter_mut() {
        player.connection.movement.chunk_move = true;
    }
    Ok(())
}

fn set_food_rate(entities: &mut Entities, id: EntityId, p: u32, value: f64) -> Result<()> {
    let player = entities.player_mut(id).ok_or(status::INVALID_ARGUMENT)?;
    let rate = whole(value, 0..=i32::MAX)?;
    let rates = &mut player.survival.food.rates;
    match p {
        prop::PLAYER_SATURATED_REGEN_RATE => rates.saturated = rate,
        prop::PLAYER_UNSATURATED_REGEN_RATE => rates.unsaturated = rate,
        _ => rates.starvation = rate,
    }
    Ok(())
}

fn set_hurt(entities: &mut Entities, id: EntityId, p: u32, value: f64) -> Result<()> {
    if let Some(player) = entities.player_mut(id) {
        let s = &mut player.survival;
        match p {
            prop::NO_DAMAGE_TICKS => s.damage_cooldown = whole(value, 0..=i32::MAX)?,
            prop::LAST_DAMAGE => s.last_hurt = float(value, 0.0..=f32::MAX)?,
            _ => s.max_damage_cooldown = whole(value, 0..=i32::MAX)?,
        }
        return Ok(());
    }
    if p == prop::MAX_NO_DAMAGE_TICKS {
        entities.mob(id).ok_or(status::INVALID_ARGUMENT)?;
        // Kept only while it differs from Vanilla's: no memory for the other mobs.
        match whole(value, 0..=i32::MAX)? {
            NO_DAMAGE_TICKS => entities.max_damage_cooldown.remove(&id),
            max => entities.max_damage_cooldown.insert(id, max),
        };
        return Ok(());
    }
    let m = entities.mob_mut(id).ok_or(status::INVALID_ARGUMENT)?;
    match p {
        prop::NO_DAMAGE_TICKS => m.damage_cooldown = whole(value, 0..=i32::MAX)?,
        _ => m.last_hurt = float(value, 0.0..=f32::MAX)?,
    }
    Ok(())
}
