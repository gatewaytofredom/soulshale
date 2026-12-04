//! Generated from the ABI's definition of the events by `tests/generated.rs`: do not edit.

#![allow(clippy::doc_markdown, reason = "the documentation is the definition's")]
#![allow(clippy::elidable_lifetime_names, reason = "generated uniformly for records with and without borrowed fields")]

use soulshale_abi::v2 as abi;

use crate::event::Event;

///  `PLAYER_JOIN` and `PLAYER_LEAVE`.
///
/// The record of [`PlayerJoin`](super::super::PlayerJoin), [`PlayerLeave`](super::super::PlayerLeave).
#[derive(Debug)]
pub struct PlayerJoinEvent<'a> {
    raw: &'a mut abi::events::PlayerJoinEvent,
}

impl<'a> Event<'a> for PlayerJoinEvent<'a> {
    type Raw = abi::events::PlayerJoinEvent;

    fn wrap(raw: &'a mut abi::events::PlayerJoinEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerJoinEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerJoinEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  Its name.
    pub fn name(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.name) }
    }

    ///  Its world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The join or leave message as a JSON text component (empty for none).
    pub fn message(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.message) }
    }

    ///  Replaces the message; an empty text shows none.
    pub fn set_message(&mut self, text: &crate::Text) {
        crate::event::set_text(self.raw.message_out, text);
    }
}

///  `PLAYER_LOGIN`.
///
/// The record of [`PlayerLogin`](super::super::PlayerLogin).
#[derive(Debug)]
pub struct LoginEvent<'a> {
    raw: &'a mut abi::events::LoginEvent,
}

impl<'a> Event<'a> for LoginEvent<'a> {
    type Raw = abi::events::LoginEvent;

    fn wrap(raw: &'a mut abi::events::LoginEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> LoginEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::LoginEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  Its name.
    pub fn name(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.name) }
    }

    ///  Its IP address.
    pub fn address(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.address) }
    }

    ///  Why the server refused it, one of `login_reason` (`ALLOWED` when not).
    pub fn reason(&self) -> u32 {
        self.raw.reason
    }

    ///  The refusal message as a JSON text component; empty when not refused.
    pub fn message(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.message) }
    }

    ///  Replaces the refusal message.
    pub fn set_message(&mut self, text: &crate::Text) {
        crate::event::set_text(self.raw.message_out, text);
    }
}

///  `PLAYER_CHAT` and `PLAYER_COMMAND`.
///
/// The record of [`PlayerChat`](super::super::PlayerChat), [`PlayerCommand`](super::super::PlayerCommand).
#[derive(Debug)]
pub struct PlayerTextEvent<'a> {
    raw: &'a mut abi::events::PlayerTextEvent,
}

impl<'a> Event<'a> for PlayerTextEvent<'a> {
    type Raw = abi::events::PlayerTextEvent;

    fn wrap(raw: &'a mut abi::events::PlayerTextEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerTextEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerTextEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  Its name.
    pub fn name(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.name) }
    }

    ///  The message, or the command line without `/`.
    pub fn text(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.text) }
    }

    ///  Replaces the text: for chat what the players see (the message stays signed, the
    ///  new text is sent as its unsigned content), for commands the command line that
    ///  runs (plain).
    pub fn set_text(&mut self, text: &crate::Text) {
        crate::event::set_text(self.raw.text_out, text);
    }
}

///  `PLAYERS_MOVED`: all moves of one world in one tick.
///
/// The record of [`PlayersMoved`](super::super::PlayersMoved).
#[derive(Debug)]
pub struct PlayersMovedEvent<'a> {
    raw: &'a mut abi::events::PlayersMovedEvent,
}

impl<'a> Event<'a> for PlayersMovedEvent<'a> {
    type Raw = abi::events::PlayersMovedEvent;

    fn wrap(raw: &'a mut abi::events::PlayersMovedEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayersMovedEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayersMovedEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The moves.
    pub fn moves(&self) -> &'a [abi::events::PlayerMove] {
        // SAFETY: the host's list is valid during the handler.
        unsafe { crate::event::slice(self.raw.moves) }
    }
}

///  `PLAYER_MOVE`.
///
/// The record of [`PlayerMove`](super::super::PlayerMove).
#[derive(Debug)]
pub struct PlayerMoveEvent<'a> {
    raw: &'a mut abi::events::PlayerMoveEvent,
}

impl<'a> Event<'a> for PlayerMoveEvent<'a> {
    type Raw = abi::events::PlayerMoveEvent;

    fn wrap(raw: &'a mut abi::events::PlayerMoveEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerMoveEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerMoveEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  Where it was.
    pub fn from(&self) -> abi::Location {
        self.raw.from
    }

    ///  Where it moves; changeable: the player is teleported there.
    pub fn to(&self) -> abi::Location {
        self.raw.to
    }

    /// Changes `to`.
    pub fn set_to(&mut self, value: abi::Location) {
        self.raw.to = value;
    }

    ///  What the client's packet claims (`worlds::move_flag`: `ON_GROUND`,
    ///  `HORIZONTAL_COLLISION`).
    pub fn flags(&self) -> u32 {
        self.raw.flags
    }
}

///  `PLAYER_TELEPORT`.
///
/// The record of [`PlayerTeleport`](super::super::PlayerTeleport).
#[derive(Debug)]
pub struct PlayerTeleportEvent<'a> {
    raw: &'a mut abi::events::PlayerTeleportEvent,
}

impl<'a> Event<'a> for PlayerTeleportEvent<'a> {
    type Raw = abi::events::PlayerTeleportEvent;

    fn wrap(raw: &'a mut abi::events::PlayerTeleportEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerTeleportEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerTeleportEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  One of `teleport_cause`.
    pub fn cause(&self) -> u32 {
        self.raw.cause
    }

    ///  Where it is.
    pub fn from(&self) -> abi::Location {
        self.raw.from
    }

    ///  Where it goes; changeable, also its world.
    pub fn to(&self) -> abi::Location {
        self.raw.to
    }

    /// Changes `to`.
    pub fn set_to(&mut self, value: abi::Location) {
        self.raw.to = value;
    }
}

///  `PLAYER_INTERACT`.
///
/// The record of [`PlayerInteract`](super::super::PlayerInteract).
#[derive(Debug)]
pub struct InteractEvent<'a> {
    raw: &'a mut abi::events::InteractEvent,
}

impl<'a> Event<'a> for InteractEvent<'a> {
    type Raw = abi::events::InteractEvent;

    fn wrap(raw: &'a mut abi::events::InteractEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> InteractEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::InteractEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  One of `interact`.
    pub fn action(&self) -> u32 {
        self.raw.action
    }

    ///  One of `hand`.
    pub fn hand(&self) -> u32 {
        self.raw.hand
    }

    ///  The item in that hand.
    pub fn item(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.item)
    }

    ///  The block (`USE_ON_BLOCK`, `LEFT_CLICK_BLOCK`, `PHYSICAL`).
    pub fn pos(&self) -> abi::BlockPos {
        self.raw.pos
    }

    ///  The face clicked, one of `face`.
    pub fn face(&self) -> u32 {
        self.raw.face
    }

    ///  The block's state (`block_state::NONE` without a block).
    pub fn state(&self) -> abi::BlockState {
        self.raw.state
    }
}

///  `PLAYER_INTERACT_ENTITY` and `PLAYER_ATTACK_ENTITY`.
///
/// The record of [`PlayerInteractEntity`](super::super::PlayerInteractEntity), [`PlayerAttackEntity`](super::super::PlayerAttackEntity).
#[derive(Debug)]
pub struct InteractEntityEvent<'a> {
    raw: &'a mut abi::events::InteractEntityEvent,
}

impl<'a> Event<'a> for InteractEntityEvent<'a> {
    type Raw = abi::events::InteractEntityEvent;

    fn wrap(raw: &'a mut abi::events::InteractEntityEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> InteractEntityEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::InteractEntityEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The entity.
    pub fn entity(&self) -> abi::Uuid {
        self.raw.entity
    }

    ///  One of `hand` (the main hand for attacks).
    pub fn hand(&self) -> u32 {
        self.raw.hand
    }

    ///  The item in that hand.
    pub fn item(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.item)
    }

    ///  The point clicked on the entity (interactions).
    pub fn point(&self) -> abi::Vec3 {
        self.raw.point
    }
}

///  `PLAYER_DROP_ITEM` and `PLAYER_ITEM_CONSUME`.
///
/// The record of [`PlayerDropItem`](super::super::PlayerDropItem), [`PlayerItemConsume`](super::super::PlayerItemConsume).
#[derive(Debug)]
pub struct PlayerItemEvent<'a> {
    raw: &'a mut abi::events::PlayerItemEvent,
}

impl<'a> Event<'a> for PlayerItemEvent<'a> {
    type Raw = abi::events::PlayerItemEvent;

    fn wrap(raw: &'a mut abi::events::PlayerItemEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerItemEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerItemEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The stack.
    pub fn item(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.item)
    }

    ///  One of `hand` (consuming).
    pub fn hand(&self) -> u32 {
        self.raw.hand
    }
}

///  `PLAYER_TOGGLE_SNEAK`, `PLAYER_TOGGLE_SPRINT` and `PLAYER_TOGGLE_FLIGHT`.
///
/// The record of [`PlayerToggleSneak`](super::super::PlayerToggleSneak), [`PlayerToggleSprint`](super::super::PlayerToggleSprint), [`PlayerToggleFlight`](super::super::PlayerToggleFlight).
#[derive(Debug)]
pub struct PlayerToggleEvent<'a> {
    raw: &'a mut abi::events::PlayerToggleEvent,
}

impl<'a> Event<'a> for PlayerToggleEvent<'a> {
    type Raw = abi::events::PlayerToggleEvent;

    fn wrap(raw: &'a mut abi::events::PlayerToggleEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerToggleEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerToggleEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  Whether it starts.
    pub fn on(&self) -> bool {
        self.raw.on != 0
    }
}

///  `PLAYER_ITEM_HELD`.
///
/// The record of [`PlayerItemHeld`](super::super::PlayerItemHeld).
#[derive(Debug)]
pub struct ItemHeldEvent<'a> {
    raw: &'a mut abi::events::ItemHeldEvent,
}

impl<'a> Event<'a> for ItemHeldEvent<'a> {
    type Raw = abi::events::ItemHeldEvent;

    fn wrap(raw: &'a mut abi::events::ItemHeldEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> ItemHeldEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::ItemHeldEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The new hotbar slot.
    pub fn slot(&self) -> u32 {
        self.raw.slot
    }

    ///  The previous one.
    pub fn previous(&self) -> u32 {
        self.raw.previous
    }
}

///  `PLAYER_KICK`.
///
/// The record of [`PlayerKick`](super::super::PlayerKick).
#[derive(Debug)]
pub struct KickEvent<'a> {
    raw: &'a mut abi::events::KickEvent,
}

impl<'a> Event<'a> for KickEvent<'a> {
    type Raw = abi::events::KickEvent;

    fn wrap(raw: &'a mut abi::events::KickEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> KickEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::KickEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The reason as a JSON text component.
    pub fn reason(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.reason) }
    }

    ///  Replaces the reason.
    pub fn set_reason(&mut self, text: &crate::Text) {
        crate::event::set_text(self.raw.reason_out, text);
    }
}

///  `PLAYER_STATISTIC`.
///
/// The record of [`PlayerStatistic`](super::super::PlayerStatistic).
#[derive(Debug)]
pub struct StatisticEvent<'a> {
    raw: &'a mut abi::events::StatisticEvent,
}

impl<'a> Event<'a> for StatisticEvent<'a> {
    type Raw = abi::events::StatisticEvent;

    fn wrap(raw: &'a mut abi::events::StatisticEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> StatisticEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::StatisticEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The statistic as scoreboard criteria name it, e.g.
    ///  `minecraft.custom:minecraft.jump`.
    pub fn statistic(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.statistic) }
    }

    ///  The new value.
    pub fn value(&self) -> i32 {
        self.raw.value
    }

    ///  The old value.
    pub fn previous(&self) -> i32 {
        self.raw.previous
    }
}

///  `PLAYER_RESOURCE_PACK`.
///
/// The record of [`PlayerResourcePack`](super::super::PlayerResourcePack).
#[derive(Debug)]
pub struct ResourcePackEvent<'a> {
    raw: &'a mut abi::events::ResourcePackEvent,
}

impl<'a> Event<'a> for ResourcePackEvent<'a> {
    type Raw = abi::events::ResourcePackEvent;

    fn wrap(raw: &'a mut abi::events::ResourcePackEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> ResourcePackEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::ResourcePackEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The pack.
    pub fn pack(&self) -> abi::Uuid {
        self.raw.pack
    }

    ///  One of `resource_pack_status`.
    pub fn status(&self) -> u32 {
        self.raw.status
    }
}

///  `PLAYER_SWAP_HANDS`.
///
/// The record of [`PlayerSwapHands`](super::super::PlayerSwapHands).
#[derive(Debug)]
pub struct SwapHandsEvent<'a> {
    raw: &'a mut abi::events::SwapHandsEvent,
}

impl<'a> Event<'a> for SwapHandsEvent<'a> {
    type Raw = abi::events::SwapHandsEvent;

    fn wrap(raw: &'a mut abi::events::SwapHandsEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> SwapHandsEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::SwapHandsEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The main hand's stack.
    pub fn main_hand(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.main_hand)
    }

    ///  The off hand's stack.
    pub fn off_hand(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.off_hand)
    }
}

///  `PLAYER_EXP_CHANGE`.
///
/// The record of [`PlayerExpChange`](super::super::PlayerExpChange).
#[derive(Debug)]
pub struct ExpChangeEvent<'a> {
    raw: &'a mut abi::events::ExpChangeEvent,
}

impl<'a> Event<'a> for ExpChangeEvent<'a> {
    type Raw = abi::events::ExpChangeEvent;

    fn wrap(raw: &'a mut abi::events::ExpChangeEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> ExpChangeEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::ExpChangeEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The orb.
    pub fn orb(&self) -> abi::Uuid {
        self.raw.orb
    }

    ///  The points; changeable.
    pub fn amount(&self) -> i32 {
        self.raw.amount
    }

    /// Changes `amount`.
    pub fn set_amount(&mut self, value: i32) {
        self.raw.amount = value;
    }
}

///  `PLAYER_LAUNCH_PROJECTILE`.
///
/// The record of [`PlayerLaunchProjectile`](super::super::PlayerLaunchProjectile).
#[derive(Debug)]
pub struct LaunchProjectileEvent<'a> {
    raw: &'a mut abi::events::LaunchProjectileEvent,
}

impl<'a> Event<'a> for LaunchProjectileEvent<'a> {
    type Raw = abi::events::LaunchProjectileEvent;

    fn wrap(raw: &'a mut abi::events::LaunchProjectileEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> LaunchProjectileEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::LaunchProjectileEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The projectile's entity type, e.g. the key of `minecraft:snowball`.
    pub fn projectile(&self) -> abi::Key {
        self.raw.projectile
    }
}

///  `PLAYER_FISH`.
///
/// The record of [`PlayerFish`](super::super::PlayerFish).
#[derive(Debug)]
pub struct FishEvent<'a> {
    raw: &'a mut abi::events::FishEvent,
}

impl<'a> Event<'a> for FishEvent<'a> {
    type Raw = abi::events::FishEvent;

    fn wrap(raw: &'a mut abi::events::FishEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> FishEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::FishEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  One of `fish_state`.
    pub fn state(&self) -> u32 {
        self.raw.state
    }
}

///  `PLAYER_BED_ENTER`, `PLAYER_BED_LEAVE`, `PLAYER_SPAWN_CHANGE`, `BLOCK_BREAK`,
///  `BLOCK_PLACE` and `BLOCK_FERTILIZE`.
///
/// The record of [`PlayerBedEnter`](super::super::PlayerBedEnter), [`PlayerBedLeave`](super::super::PlayerBedLeave), [`PlayerSpawnChange`](super::super::PlayerSpawnChange), [`BlockBreak`](super::super::BlockBreak), [`BlockPlace`](super::super::BlockPlace), [`BlockFertilize`](super::super::BlockFertilize).
#[derive(Debug)]
pub struct PlayerBlockEvent<'a> {
    raw: &'a mut abi::events::PlayerBlockEvent,
}

impl<'a> Event<'a> for PlayerBlockEvent<'a> {
    type Raw = abi::events::PlayerBlockEvent;

    fn wrap(raw: &'a mut abi::events::PlayerBlockEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerBlockEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerBlockEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The block.
    pub fn pos(&self) -> abi::BlockPos {
        self.raw.pos
    }

    ///  The state broken, the one to be placed, the bed's.
    pub fn state(&self) -> abi::BlockState {
        self.raw.state
    }
}

///  `PLAYER_DEATH`.
///
/// The record of [`PlayerDeath`](super::super::PlayerDeath).
#[derive(Debug)]
pub struct PlayerDeathEvent<'a> {
    raw: &'a mut abi::events::PlayerDeathEvent,
}

impl<'a> Event<'a> for PlayerDeathEvent<'a> {
    type Raw = abi::events::PlayerDeathEvent;

    fn wrap(raw: &'a mut abi::events::PlayerDeathEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerDeathEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerDeathEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The damage type that killed it.
    pub fn damage_type(&self) -> abi::Key {
        self.raw.damage_type
    }

    ///  The entity responsible (`Uuid::NIL` for none).
    pub fn killer(&self) -> abi::Uuid {
        self.raw.killer
    }

    ///  The death message as a JSON text component; empty when none is shown.
    pub fn message(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.message) }
    }

    ///  Replaces the death message; an empty text shows none.
    pub fn set_message(&mut self, text: &crate::Text) {
        crate::event::set_text(self.raw.message_out, text);
    }

    ///  Whether the player keeps its inventory and experience; changeable.
    pub fn keep_inventory(&self) -> bool {
        self.raw.keep_inventory != 0
    }

    /// Changes `keep_inventory`.
    pub fn set_keep_inventory(&mut self, value: bool) {
        self.raw.keep_inventory = abi::Bool::from(value);
    }
}

///  `PLAYER_RESPAWN` and `PLAYER_CHANGE_WORLD`.
///
/// The record of [`PlayerRespawn`](super::super::PlayerRespawn), [`PlayerChangeWorld`](super::super::PlayerChangeWorld).
#[derive(Debug)]
pub struct PlayerWorldEvent<'a> {
    raw: &'a mut abi::events::PlayerWorldEvent,
}

impl<'a> Event<'a> for PlayerWorldEvent<'a> {
    type Raw = abi::events::PlayerWorldEvent;

    fn wrap(raw: &'a mut abi::events::PlayerWorldEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PlayerWorldEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PlayerWorldEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The world it came from.
    pub fn from(&self) -> abi::WorldHandle {
        self.raw.from
    }

    ///  Where it is now.
    pub fn to(&self) -> abi::Location {
        self.raw.to
    }
}

///  `PLAYER_GAME_MODE_CHANGE`.
///
/// The record of [`PlayerGameModeChange`](super::super::PlayerGameModeChange).
#[derive(Debug)]
pub struct GameModeEvent<'a> {
    raw: &'a mut abi::events::GameModeEvent,
}

impl<'a> Event<'a> for GameModeEvent<'a> {
    type Raw = abi::events::GameModeEvent;

    fn wrap(raw: &'a mut abi::events::GameModeEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> GameModeEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::GameModeEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  Its game mode, one of `game_mode`.
    pub fn from(&self) -> u32 {
        self.raw.from
    }

    ///  The new game mode.
    pub fn to(&self) -> u32 {
        self.raw.to
    }
}

///  `PLAYER_ADVANCEMENT_DONE`.
///
/// The record of [`PlayerAdvancementDone`](super::super::PlayerAdvancementDone).
#[derive(Debug)]
pub struct AdvancementEvent<'a> {
    raw: &'a mut abi::events::AdvancementEvent,
}

impl<'a> Event<'a> for AdvancementEvent<'a> {
    type Raw = abi::events::AdvancementEvent;

    fn wrap(raw: &'a mut abi::events::AdvancementEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> AdvancementEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::AdvancementEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The advancement, e.g. `minecraft:story/mine_stone`.
    pub fn advancement(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.advancement) }
    }
}

///  `PLAYER_PLUGIN_MESSAGE`.
///
/// The record of [`PlayerPluginMessage`](super::super::PlayerPluginMessage).
#[derive(Debug)]
pub struct PluginMessageEvent<'a> {
    raw: &'a mut abi::events::PluginMessageEvent,
}

impl<'a> Event<'a> for PluginMessageEvent<'a> {
    type Raw = abi::events::PluginMessageEvent;

    fn wrap(raw: &'a mut abi::events::PluginMessageEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PluginMessageEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PluginMessageEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The channel, e.g. `myplugin:sync`.
    pub fn channel(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.channel) }
    }

    ///  The payload.
    pub fn data(&self) -> &'a [u8] {
        let b = self.raw.data;
        if b.len == 0 || b.ptr.is_null() {
            return &[];
        }
        // SAFETY: the host's bytes are valid during the handler.
        unsafe { std::slice::from_raw_parts(b.ptr, b.len) }
    }
}

///  `PLAYER_CUSTOM_CLICK`. Since 2.1.
///
/// The record of [`PlayerCustomClick`](super::super::PlayerCustomClick).
#[derive(Debug)]
pub struct CustomClickEvent<'a> {
    raw: &'a mut abi::events::CustomClickEvent,
}

impl<'a> Event<'a> for CustomClickEvent<'a> {
    type Raw = abi::events::CustomClickEvent;

    fn wrap(raw: &'a mut abi::events::CustomClickEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> CustomClickEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::CustomClickEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The action's id, e.g. `myplugin:confirm`.
    pub fn id(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.id) }
    }

    ///  The action's payload as SNBT (a dialog's inputs as a compound); empty without one.
    pub fn payload(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.payload) }
    }
}

///  `PLAYER_FOOD_LEVEL_CHANGE`. Since 2.2.
///
/// The record of [`PlayerFoodLevelChange`](super::super::PlayerFoodLevelChange).
#[derive(Debug)]
pub struct FoodLevelEvent<'a> {
    raw: &'a mut abi::events::FoodLevelEvent,
}

impl<'a> Event<'a> for FoodLevelEvent<'a> {
    type Raw = abi::events::FoodLevelEvent;

    fn wrap(raw: &'a mut abi::events::FoodLevelEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> FoodLevelEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::FoodLevelEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The new food level (may be above 20 when eating; the server clamps it);
    ///  changeable.
    pub fn food_level(&self) -> i32 {
        self.raw.food_level
    }

    /// Changes `food_level`.
    pub fn set_food_level(&mut self, value: i32) {
        self.raw.food_level = value;
    }

    ///  The food item eaten; empty for exhaustion, the Saturation effect and cake.
    pub fn item(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.item)
    }
}

///  `PLAYER_BUCKET`. Since 2.2.
///
/// The record of [`PlayerBucket`](super::super::PlayerBucket).
#[derive(Debug)]
pub struct BucketEvent<'a> {
    raw: &'a mut abi::events::BucketEvent,
}

impl<'a> Event<'a> for BucketEvent<'a> {
    type Raw = abi::events::BucketEvent;

    fn wrap(raw: &'a mut abi::events::BucketEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> BucketEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::BucketEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  One of `bucket_action`.
    pub fn action(&self) -> u32 {
        self.raw.action
    }

    ///  One of `hand`.
    pub fn hand(&self) -> u32 {
        self.raw.hand
    }

    ///  The block the fluid goes into (`EMPTY`) or comes from (`FILL`).
    pub fn pos(&self) -> abi::BlockPos {
        self.raw.pos
    }

    ///  The block clicked.
    pub fn clicked(&self) -> abi::BlockPos {
        self.raw.clicked
    }

    ///  The face clicked, one of `face`.
    pub fn face(&self) -> u32 {
        self.raw.face
    }

    ///  The bucket in the hand.
    pub fn bucket(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.bucket)
    }

    ///  What the hand holds afterwards; changeable (write another stack, which the
    ///  host copies, or change this one).
    pub fn result(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.result)
    }
}

///  `PLAYER_LOCALE_CHANGE`. Since 2.2.
///
/// The record of [`PlayerLocaleChange`](super::super::PlayerLocaleChange).
#[derive(Debug)]
pub struct LocaleChangeEvent<'a> {
    raw: &'a mut abi::events::LocaleChangeEvent,
}

impl<'a> Event<'a> for LocaleChangeEvent<'a> {
    type Raw = abi::events::LocaleChangeEvent;

    fn wrap(raw: &'a mut abi::events::LocaleChangeEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> LocaleChangeEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::LocaleChangeEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The new language, e.g. `en_us`.
    pub fn locale(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.locale) }
    }
}

///  `PLAYER_PICKUP_ARROW`. Since 2.2.
///
/// The record of [`PlayerPickupArrow`](super::super::PlayerPickupArrow).
#[derive(Debug)]
pub struct PickupArrowEvent<'a> {
    raw: &'a mut abi::events::PickupArrowEvent,
}

impl<'a> Event<'a> for PickupArrowEvent<'a> {
    type Raw = abi::events::PickupArrowEvent;

    fn wrap(raw: &'a mut abi::events::PickupArrowEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PickupArrowEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PickupArrowEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The arrow or trident.
    pub fn arrow(&self) -> abi::Uuid {
        self.raw.arrow
    }

    ///  The stack the player gets.
    pub fn item(&self) -> crate::event::ItemRef<'a> {
        crate::event::ItemRef::new(self.raw.item)
    }
}

///  `PLAYER_EGG_THROW`. Since 2.2.
///
/// The record of [`PlayerEggThrow`](super::super::PlayerEggThrow).
#[derive(Debug)]
pub struct EggThrowEvent<'a> {
    raw: &'a mut abi::events::EggThrowEvent,
}

impl<'a> Event<'a> for EggThrowEvent<'a> {
    type Raw = abi::events::EggThrowEvent;

    fn wrap(raw: &'a mut abi::events::EggThrowEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> EggThrowEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::EggThrowEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The player who threw it.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The egg.
    pub fn egg(&self) -> abi::Uuid {
        self.raw.egg
    }

    ///  Whether mobs hatch; changeable.
    pub fn hatching(&self) -> bool {
        self.raw.hatching != 0
    }

    /// Changes `hatching`.
    pub fn set_hatching(&mut self, value: bool) {
        self.raw.hatching = abi::Bool::from(value);
    }

    ///  How many hatch; changeable.
    pub fn hatches(&self) -> u32 {
        self.raw.hatches
    }

    /// Changes `hatches`.
    pub fn set_hatches(&mut self, value: u32) {
        self.raw.hatches = value;
    }

    ///  The entity type that hatches, e.g. the key of `minecraft:chicken`; changeable
    ///  (another mob hatches as an adult).
    pub fn hatch_type(&self) -> abi::Key {
        self.raw.hatch_type
    }

    /// Changes `hatch_type`.
    pub fn set_hatch_type(&mut self, value: abi::Key) {
        self.raw.hatch_type = value;
    }
}

///  `PLAYER_RECIPE_BOOK_CLICK`. Since 2.2.
///
/// The record of [`PlayerRecipeBookClick`](super::super::PlayerRecipeBookClick).
#[derive(Debug)]
pub struct RecipeBookClickEvent<'a> {
    raw: &'a mut abi::events::RecipeBookClickEvent,
}

impl<'a> Event<'a> for RecipeBookClickEvent<'a> {
    type Raw = abi::events::RecipeBookClickEvent;

    fn wrap(raw: &'a mut abi::events::RecipeBookClickEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> RecipeBookClickEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::RecipeBookClickEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The recipe, e.g. `minecraft:oak_planks`.
    pub fn recipe(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.recipe) }
    }

    ///  Whether as many as possible are placed (shift click); changeable.
    pub fn make_all(&self) -> bool {
        self.raw.make_all != 0
    }

    /// Changes `make_all`.
    pub fn set_make_all(&mut self, value: bool) {
        self.raw.make_all = abi::Bool::from(value);
    }
}

///  `PLAYER_ADVANCEMENT_CRITERION`. Since 2.2.
///
/// The record of [`PlayerAdvancementCriterion`](super::super::PlayerAdvancementCriterion).
#[derive(Debug)]
pub struct AdvancementCriterionEvent<'a> {
    raw: &'a mut abi::events::AdvancementCriterionEvent,
}

impl<'a> Event<'a> for AdvancementCriterionEvent<'a> {
    type Raw = abi::events::AdvancementCriterionEvent;

    fn wrap(raw: &'a mut abi::events::AdvancementCriterionEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> AdvancementCriterionEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::AdvancementCriterionEvent {
        self.raw
    }

    ///  The player.
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The advancement, e.g. `minecraft:story/mine_stone`.
    pub fn advancement(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.advancement) }
    }

    ///  The criterion's name.
    pub fn criterion(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.criterion) }
    }
}
