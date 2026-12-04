//! Generated from the ABI's definition of the events by `tests/generated.rs`: do not edit.

#![allow(clippy::doc_markdown, reason = "the documentation is the definition's")]
#![allow(clippy::elidable_lifetime_names, reason = "generated uniformly for records with and without borrowed fields")]

use soulshale_abi::v2 as abi;

use crate::event::Event;

///  `ENTITY_EXHAUSTION`. Since 2.3.
///
/// The record of [`EntityExhaustion`](super::super::EntityExhaustion).
#[derive(Debug)]
pub struct ExhaustionEvent<'a> {
    raw: &'a mut abi::events::ExhaustionEvent,
}

impl<'a> Event<'a> for ExhaustionEvent<'a> {
    type Raw = abi::events::ExhaustionEvent;

    fn wrap(raw: &'a mut abi::events::ExhaustionEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> ExhaustionEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::ExhaustionEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  One of `exhaustion_reason`.
    pub fn reason(&self) -> u32 {
        self.raw.reason
    }

    ///  The exhaustion; changeable.
    pub fn amount(&self) -> f32 {
        self.raw.amount
    }

    /// Changes `amount`.
    pub fn set_amount(&mut self, value: f32) {
        self.raw.amount = value;
    }
}

///  `ITEM_DAMAGE`. Since 2.3.
///
/// The record of [`ItemDamage`](super::super::ItemDamage).
#[derive(Debug)]
pub struct ItemDamageEvent<'a> {
    raw: &'a mut abi::events::ItemDamageEvent,
}

impl<'a> Event<'a> for ItemDamageEvent<'a> {
    type Raw = abi::events::ItemDamageEvent;

    fn wrap(raw: &'a mut abi::events::ItemDamageEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> ItemDamageEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::ItemDamageEvent {
        self.raw
    }

    ///  The entity holding or wearing it.
    pub fn entity(&self) -> abi::Uuid {
        self.raw.entity
    }

    ///  Its type.
    pub fn kind(&self) -> abi::Key {
        self.raw.kind
    }

    ///  The item.
    pub fn item(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.item)
    }

    ///  The damage after Unbreaking; changeable.
    pub fn damage(&self) -> i32 {
        self.raw.damage
    }

    /// Changes `damage`.
    pub fn set_damage(&mut self, value: i32) {
        self.raw.damage = value;
    }

    ///  The damage before Unbreaking.
    pub fn original(&self) -> i32 {
        self.raw.original
    }
}

///  `ITEM_BREAK`. Since 2.3.
///
/// The record of [`ItemBreak`](super::super::ItemBreak).
#[derive(Debug)]
pub struct EntityItemEvent<'a> {
    raw: &'a mut abi::events::EntityItemEvent,
}

impl<'a> Event<'a> for EntityItemEvent<'a> {
    type Raw = abi::events::EntityItemEvent;

    fn wrap(raw: &'a mut abi::events::EntityItemEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> EntityItemEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::EntityItemEvent {
        self.raw
    }

    ///  The entity.
    pub fn entity(&self) -> abi::Uuid {
        self.raw.entity
    }

    ///  Its type.
    pub fn kind(&self) -> abi::Key {
        self.raw.kind
    }

    ///  The item (before it broke).
    pub fn item(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.item)
    }
}

///  `PLAYER_ITEM_MEND`. Since 2.3.
///
/// The record of [`PlayerItemMend`](super::super::PlayerItemMend).
#[derive(Debug)]
pub struct ItemMendEvent<'a> {
    raw: &'a mut abi::events::ItemMendEvent,
}

impl<'a> Event<'a> for ItemMendEvent<'a> {
    type Raw = abi::events::ItemMendEvent;

    fn wrap(raw: &'a mut abi::events::ItemMendEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> ItemMendEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::ItemMendEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The item.
    pub fn item(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.item)
    }

    ///  The equipment slot, one of `players::equipment_slot`.
    pub fn slot(&self) -> u32 {
        self.raw.slot
    }

    ///  The orb.
    pub fn orb(&self) -> abi::Uuid {
        self.raw.orb
    }

    ///  The durability it repairs; changeable.
    pub fn repair(&self) -> i32 {
        self.raw.repair
    }

    /// Changes `repair`.
    pub fn set_repair(&mut self, value: i32) {
        self.raw.repair = value;
    }

    ///  The experience it uses for that.
    pub fn experience(&self) -> i32 {
        self.raw.experience
    }
}

///  `PLAYER_LEVEL_CHANGE`. Since 2.3.
///
/// The record of [`PlayerLevelChange`](super::super::PlayerLevelChange).
#[derive(Debug)]
pub struct LevelChangeEvent<'a> {
    raw: &'a mut abi::events::LevelChangeEvent,
}

impl<'a> Event<'a> for LevelChangeEvent<'a> {
    type Raw = abi::events::LevelChangeEvent;

    fn wrap(raw: &'a mut abi::events::LevelChangeEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> LevelChangeEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::LevelChangeEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The level before.
    pub fn old_level(&self) -> i32 {
        self.raw.old_level
    }

    ///  The level now.
    pub fn new_level(&self) -> i32 {
        self.raw.new_level
    }
}

///  `ENTITY_TOGGLE`. Since 2.3.
///
/// The record of [`EntityToggle`](super::super::EntityToggle).
#[derive(Debug)]
pub struct EntityToggleEvent<'a> {
    raw: &'a mut abi::events::EntityToggleEvent,
}

impl<'a> Event<'a> for EntityToggleEvent<'a> {
    type Raw = abi::events::EntityToggleEvent;

    fn wrap(raw: &'a mut abi::events::EntityToggleEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> EntityToggleEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::EntityToggleEvent {
        self.raw
    }

    ///  The entity.
    pub fn entity(&self) -> abi::Uuid {
        self.raw.entity
    }

    ///  Its type.
    pub fn kind(&self) -> abi::Key {
        self.raw.kind
    }

    ///  One of `toggle_kind`.
    pub fn toggle(&self) -> u32 {
        self.raw.toggle
    }

    ///  Whether it starts.
    pub fn on(&self) -> bool {
        self.raw.on != 0
    }
}

///  `ENTITY_MERGE`. Since 2.3.
///
/// The record of [`EntityMerge`](super::super::EntityMerge).
#[derive(Debug)]
pub struct MergeEvent<'a> {
    raw: &'a mut abi::events::MergeEvent,
}

impl<'a> Event<'a> for MergeEvent<'a> {
    type Raw = abi::events::MergeEvent;

    fn wrap(raw: &'a mut abi::events::MergeEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> MergeEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::MergeEvent {
        self.raw
    }

    ///  The item or orb that merges into the other and goes.
    pub fn entity(&self) -> abi::Uuid {
        self.raw.entity
    }

    ///  Its type.
    pub fn kind(&self) -> abi::Key {
        self.raw.kind
    }

    ///  The one that stays.
    pub fn target(&self) -> abi::Uuid {
        self.raw.target
    }
}

///  `PRE_CREATURE_SPAWN`. Since 2.3.
///
/// The record of [`PreCreatureSpawn`](super::super::PreCreatureSpawn).
#[derive(Debug)]
pub struct PreSpawnEvent<'a> {
    raw: &'a mut abi::events::PreSpawnEvent,
}

impl<'a> Event<'a> for PreSpawnEvent<'a> {
    type Raw = abi::events::PreSpawnEvent;

    fn wrap(raw: &'a mut abi::events::PreSpawnEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PreSpawnEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PreSpawnEvent {
        self.raw
    }

    ///  The mob's type.
    pub fn kind(&self) -> abi::Key {
        self.raw.kind
    }

    ///  Where.
    pub fn at(&self) -> abi::Location {
        self.raw.at
    }

    ///  One of `spawn_reason`.
    pub fn reason(&self) -> u32 {
        self.raw.reason
    }

    ///  The spawner (`spawn_reason::SPAWNER` only).
    pub fn spawner(&self) -> abi::BlockPos {
        self.raw.spawner
    }

    ///  When cancelled: whether the spawner or the spawn cycle stops trying this tick;
    ///  changeable.
    pub fn abort(&self) -> bool {
        self.raw.abort != 0
    }

    /// Changes `abort`.
    pub fn set_abort(&mut self, value: bool) {
        self.raw.abort = abi::Bool::from(value);
    }
}
