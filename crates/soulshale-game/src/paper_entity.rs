//! Entity state Paper and Bukkit add to Vanilla's, which plugins set: whether a living entity
//! collides (`LivingEntity.setCollidable` and its exemptions), whether a mob is aware
//! (`Mob.setAware`: no AI), whether a fireball or primed TNT sets fire (`Explosive.setIsIncendiary`)
//! and a living entity's maximum air (`LivingEntity.setMaximumAir`). Only entities a plugin
//! changed have an entry ([`Entities::paper`]); every check is a no-op in a world without any.
//! Aware and the maximum air are saved under Paper's keys (`Bukkit.Aware`,
//! `Bukkit.MaxAirSupply`) with the other keys of another server ([`Entities::foreign_data`]), so
//! worlds go between Paper and Soulshale with them; Paper keeps the other two only while the
//! entity is loaded, and so does Soulshale.

use soulshale_data::entity::{EntityTypeId, ids};
use soulshale_nbt::Tag;
use soulshale_world::entity::EntityId;

use crate::entities::Entities;

/// Paper's saved key of [`PaperState::aware`].
pub const AWARE_KEY: &str = "Bukkit.Aware";
/// Paper's saved key of [`PaperState::max_air`].
pub const MAX_AIR_KEY: &str = "Bukkit.MaxAirSupply";

/// The Paper state of one entity; [`PaperState::default`] is Vanilla's behaviour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaperState {
    /// `LivingEntity.collides`: false, it neither pushes nor is pushed.
    pub collidable: bool,
    /// The UUIDs of the entities it collides with against [`PaperState::collidable`]
    /// (`collidableExemptions`; only matters while collidable).
    pub exemptions: Vec<u128>,
    /// `Mob.aware`: false, the mob runs no AI (goals, brain, navigation, controls), only
    /// physics.
    pub aware: bool,
    /// `isIncendiary` of a fireball or primed TNT, `None`: Vanilla's choice.
    pub incendiary: Option<bool>,
    /// `maxAirTicks`, `None`: the type's maximum air.
    pub max_air: Option<i32>,
}

impl Default for PaperState {
    fn default() -> Self {
        PaperState {
            collidable: true,
            exemptions: Vec::new(),
            aware: true,
            incendiary: None,
            max_air: None,
        }
    }
}

/// `getMaxAirSupply` of a type: dolphins 4800, axolotls 6000, all others 300.
pub fn default_max_air(kind: EntityTypeId) -> i32 {
    if kind == ids::DOLPHIN {
        4800
    } else if kind == ids::AXOLOTL {
        6000
    } else {
        300
    }
}

impl Entities {
    /// The Paper state of an entity a plugin changed.
    #[inline]
    pub fn paper(&self, id: EntityId) -> Option<&PaperState> {
        if self.paper.is_empty() {
            return None;
        }
        self.paper.get(&id)
    }

    /// `Mob.aware` (true without a plugin's change).
    #[inline]
    pub fn aware(&self, id: EntityId) -> bool {
        self.paper(id).is_none_or(|p| p.aware)
    }

    /// `getMaxAirSupply`: the plugin's maximum or `default`, the type's.
    #[inline]
    pub fn max_air(&self, id: EntityId, default: i32) -> i32 {
        self.paper(id).and_then(|p| p.max_air).unwrap_or(default)
    }

    /// A plugin's `isIncendiary` of a fireball or primed TNT, `None`: Vanilla's choice.
    #[inline]
    pub fn incendiary(&self, id: EntityId) -> Option<bool> {
        self.paper(id).and_then(|p| p.incendiary)
    }

    /// Keeps the entities of `ids` `id` may push and be pushed by as far as the plugins'
    /// collidable state goes (`canCollideWithBukkit` both ways).
    pub fn retain_collidable(&self, id: EntityId, ids: &mut Vec<EntityId>) {
        if self.paper.is_empty() {
            return;
        }
        let uuid = |e: EntityId| self.store.get(e).map_or(0, |e| e.uuid());
        let own = self.paper.get(&id);
        if own.is_some_and(|p| !p.collidable) {
            ids.clear();
            return;
        }
        let me = uuid(id);
        ids.retain(|&o| {
            let other = self.paper.get(&o);
            !(other.is_some_and(|p| !p.collidable || p.exemptions.contains(&me))
                || own.is_some_and(|p| p.exemptions.contains(&uuid(o))))
        });
    }

    /// Changes the Paper state of a living entity, fireball or TNT (`false` when it is gone);
    /// an entry back at the defaults goes.
    pub fn change_paper(&mut self, id: EntityId, change: impl FnOnce(&mut PaperState)) -> bool {
        if !self.store.contains(id) {
            return false;
        }
        let state = self.paper.entry(id).or_default();
        change(state);
        if *state == PaperState::default() {
            self.paper.remove(&id);
        }
        true
    }

    /// Sets `Mob.aware` and Paper's saved key of it.
    pub fn set_aware(&mut self, id: EntityId, aware: bool) -> bool {
        if !self.change_paper(id, |p| p.aware = aware) {
            return false;
        }
        self.set_foreign_key(id, AWARE_KEY, Some(Tag::Byte(i8::from(aware))));
        true
    }

    /// Sets the maximum air (the type's maximum: none of its own) and Paper's saved key of it,
    /// which Paper writes only when it differs from the type's.
    pub fn set_max_air(&mut self, id: EntityId, max: i32) -> bool {
        let Some(kind) = self.store.get(id).map(|e| e.kind()) else {
            return false;
        };
        let own = (max != default_max_air(kind)).then_some(max);
        self.change_paper(id, |p| p.max_air = own);
        self.set_foreign_key(id, MAX_AIR_KEY, own.map(Tag::Int));
        true
    }

    fn set_foreign_key(&mut self, id: EntityId, key: &str, value: Option<Tag>) {
        let mut foreign = self.foreign_data(id).cloned().unwrap_or_default();
        match value {
            Some(v) => foreign.insert(key, v),
            None => {
                foreign.remove(key);
            }
        }
        self.set_foreign_data(id, foreign);
    }

    /// Takes Paper's saved state from the keys of another server an entity was loaded with.
    pub(crate) fn load_paper(&mut self, id: EntityId, foreign: &soulshale_nbt::Compound) {
        let aware = !matches!(foreign.get(AWARE_KEY), Some(Tag::Byte(0)));
        let max_air = match foreign.get(MAX_AIR_KEY) {
            Some(Tag::Int(v)) => Some(*v),
            _ => None,
        };
        if aware && max_air.is_none() {
            return;
        }
        self.change_paper(id, |p| {
            p.aware = aware;
            p.max_air = max_air;
        });
    }
}

#[cfg(test)]
mod tests;
