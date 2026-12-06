//! One partition's kind data and side state ([`KindPart`]).

use soulshale_base::hash::FxHashMap;
use soulshale_world::entity::{Dense, EntityId};

use soulshale_data::entity::{EntityTypeId, ids};

use super::{EntityExtra, FallingBlockData, KnotData, PrimedTntData, Riding, is_mob_kind};
use crate::experience_orb::ExperienceOrbData;
use crate::item_entity::ItemData;
use crate::mob::MobData;
use crate::mob::boss::special::{SpecialData, is_special_kind};
use crate::mob::projectile::ArrowData;
use crate::player::PlayerData;

/// The kind stores and the side state of the entities of one partition of
/// [`super::Entities`]: everything of an entity besides its core columns, which live in the
/// store's partition with the same index. Side maps are keyed by the entity and hold only the
/// entities that have such state.
#[derive(Debug, Default)]
pub struct KindPart {
    /// Player kind data.
    pub players: Dense<PlayerData>,
    /// Item entity kind data.
    pub items: Dense<ItemData>,
    /// Falling block kind data.
    pub falling_blocks: Dense<FallingBlockData>,
    /// Mob kind data (every type with a [`crate::mob::Kind`]).
    pub mobs: Dense<MobData>,
    /// Arrow kind data.
    pub arrows: Dense<ArrowData>,
    /// Primed TNT kind data.
    pub primed_tnts: Dense<PrimedTntData>,
    /// Area effect cloud kind data.
    pub clouds: Dense<crate::effect::cloud::CloudData>,
    /// Experience orb kind data.
    pub experience_orbs: Dense<ExperienceOrbData>,
    /// Kind data of the bosses' non-living entities (skulls, crystals, fireballs).
    pub specials: Dense<SpecialData>,
    /// Boat kind data (every type of [`crate::vehicle::BoatKind`]).
    pub boats: Dense<crate::vehicle::BoatData>,
    /// Leash knot kind data.
    pub knots: Dense<KnotData>,
    /// Projectile kind data besides arrows (every type of [`crate::mob::missile::MissileKind`]).
    pub missiles: Dense<crate::mob::missile::MissileData>,
    /// Minecart kind data (every type of [`crate::minecart::MinecartKind`]).
    pub minecarts: Dense<crate::minecart::MinecartData>,
    /// Lightning bolt kind data.
    pub bolts: Dense<crate::lightning::LightningData>,
    /// Decoration kind data: item frames, paintings, cushions, markers, interactions and
    /// displays (see [`crate::decoration`]).
    pub decor: Dense<crate::decoration::Decor>,
    /// Entity tags (`Entity.tags`) of the entities that have any.
    pub(crate) tags: std::collections::HashMap<EntityId, Vec<String>>,
    /// Plugins' persistent data (`BukkitValues`, as Paper saves it) of the entities that have
    /// any.
    pub(crate) persistent: std::collections::HashMap<EntityId, soulshale_nbt::Compound>,
    /// The keys Paper, Spigot and Bukkit add to saved entities
    /// ([`super::foreign_entity_key`]) of the entities loaded with any: kept as they are and
    /// saved again.
    pub(crate) foreign: std::collections::HashMap<EntityId, soulshale_nbt::Compound>,
    /// The Paper state of the entities a plugin changed ([`super::Entities::paper`]); empty
    /// in a world without any.
    pub(crate) paper: FxHashMap<EntityId, crate::paper_entity::PaperState>,
    /// Why and where entities were added while plugins were loaded
    /// ([`super::Entities::spawn_info`]); empty in a world without plugins.
    pub(crate) spawn_info: FxHashMap<EntityId, crate::paper_extra::SpawnInfo>,
    /// `DATA_ARROW_COUNT_ID` and `removeArrowTime` of the mobs with arrows stuck in them
    /// (players keep theirs in their survival state).
    pub stuck_arrows: FxHashMap<EntityId, crate::mob::projectile::StuckArrows>,
    /// The combat trackers of the mobs that took damage (players keep theirs in their
    /// survival state; `recheckStatus` runs when one is recorded to or read).
    pub combat: FxHashMap<EntityId, crate::survival::combat::CombatTracker>,
    /// Rare `Entity` and `Mob` NBT state of the entities that have any.
    pub(crate) extras: std::collections::HashMap<EntityId, EntityExtra>,
    /// Vehicles and their passengers: the vehicle of each passenger of this partition and the
    /// passengers of each vehicle of this partition.
    pub(crate) riding: Riding,
    /// The leashed entities of this partition and what holds them (`leashHolder`): a player,
    /// mob or leash knot.
    pub leashes: FxHashMap<EntityId, EntityId>,
    /// `LeashData.angularMomentum` of the leashed entities.
    pub leash_momentum: FxHashMap<EntityId, f64>,
    /// The portal state (`portalProcess`, `portalCooldown`) of the entities besides players
    /// that are in a portal or cool down after one; players keep theirs in their data.
    pub portals: FxHashMap<EntityId, crate::portal::PortalState>,
    /// The mobs a plugin gave other ticks of invulnerability after a full hit than Vanilla's
    /// 20 (`LivingEntity.setMaximumNoDamageTicks`; not saved).
    pub max_damage_cooldown: FxHashMap<EntityId, i32>,
    /// The attributes plugins gave mobs and players beyond their type's
    /// (`Attributable.registerAttribute`; not saved).
    pub registered_attributes: FxHashMap<EntityId, Vec<crate::effect::attribute::Attribute>>,
    /// The equipment of the mobs that held any when a plugin listening to
    /// `EQUIPMENT_CHANGE` last saw them (`lastEquipmentItems`, by `EquipmentSlot` ordinal):
    /// empty while no plugin listens ([`crate::mob::equipment::changed_event`]).
    pub equipment_seen: FxHashMap<EntityId, Box<[crate::item::ItemStack; 8]>>,
}

impl KindPart {
    /// Removes a kind store row; returns the entity that moved into it.
    pub(super) fn remove_kind_row(&mut self, kind: EntityTypeId, row: u32) -> Option<EntityId> {
        if kind == ids::PLAYER {
            self.players.swap_remove(row).and_then(|(_, moved)| moved)
        } else if kind == ids::ITEM {
            self.items.swap_remove(row).and_then(|(_, moved)| moved)
        } else if kind == ids::FALLING_BLOCK {
            self.falling_blocks
                .swap_remove(row)
                .and_then(|(_, moved)| moved)
        } else if crate::mob::projectile::is_arrow_kind(kind) {
            self.arrows.swap_remove(row).and_then(|(_, moved)| moved)
        } else if is_mob_kind(kind) {
            self.mobs.swap_remove(row).and_then(|(_, moved)| moved)
        } else if crate::mob::missile::is_missile_kind(kind) {
            self.missiles.swap_remove(row).and_then(|(_, moved)| moved)
        } else if kind == ids::AREA_EFFECT_CLOUD {
            self.clouds.swap_remove(row).and_then(|(_, moved)| moved)
        } else if is_special_kind(kind) {
            self.specials.swap_remove(row).and_then(|(_, moved)| moved)
        } else if kind == ids::TNT {
            self.primed_tnts
                .swap_remove(row)
                .and_then(|(_, moved)| moved)
        } else if kind == ids::EXPERIENCE_ORB {
            self.experience_orbs
                .swap_remove(row)
                .and_then(|(_, moved)| moved)
        } else if crate::vehicle::BoatKind::of(kind).is_some() {
            self.boats.swap_remove(row).and_then(|(_, moved)| moved)
        } else if kind == ids::LEASH_KNOT {
            self.knots.swap_remove(row).and_then(|(_, moved)| moved)
        } else if crate::minecart::MinecartKind::of(kind).is_some() {
            self.minecarts.swap_remove(row).and_then(|(_, moved)| moved)
        } else if kind == ids::LIGHTNING_BOLT {
            self.bolts.swap_remove(row).and_then(|(_, moved)| moved)
        } else if crate::decoration::is_decor_kind(kind) {
            self.decor.swap_remove(row).and_then(|(_, moved)| moved)
        } else {
            None
        }
    }

    /// Drops the side state of a removed entity.
    pub(super) fn forget(&mut self, id: EntityId) {
        if !self.portals.is_empty() {
            self.portals.remove(&id);
        }
        if !self.max_damage_cooldown.is_empty() {
            self.max_damage_cooldown.remove(&id);
        }
        if !self.equipment_seen.is_empty() {
            self.equipment_seen.remove(&id);
        }
        if !self.registered_attributes.is_empty() {
            self.registered_attributes.remove(&id);
        }
        self.forget_player(id);
        if !self.combat.is_empty() {
            self.combat.remove(&id);
        }
    }

    /// Drops the side state a removed player has.
    pub(super) fn forget_player(&mut self, id: EntityId) {
        self.tags.remove(&id);
        self.persistent.remove(&id);
        if !self.foreign.is_empty() {
            self.foreign.remove(&id);
        }
        if !self.paper.is_empty() {
            self.paper.remove(&id);
        }
        if !self.spawn_info.is_empty() {
            self.spawn_info.remove(&id);
        }
        self.extras.remove(&id);
        if !self.stuck_arrows.is_empty() {
            self.stuck_arrows.remove(&id);
        }
    }
}
