//! Generated from the ABI's definition of the events by `tests/generated.rs`: do not edit.

#![allow(clippy::doc_markdown, reason = "the documentation is the definition's")]
#![allow(clippy::wildcard_imports, reason = "every record of the events")]

use soulshale_abi::v2 as abi;

use super::EventKind;
use super::records::*;

///  An entity is about to mount a vehicle (`VehicleEvent`); cancellable.
#[derive(Debug)]
pub enum VehicleEnter {}

impl EventKind for VehicleEnter {
    const KIND: u32 = abi::events::event::VEHICLE_ENTER;
    type Event<'a> = VehicleEvent<'a>;
}

///  An entity is about to leave its vehicle (`VehicleEvent`); cancellable where
///  Vanilla lets it stay.
#[derive(Debug)]
pub enum VehicleExit {}

impl EventKind for VehicleExit {
    const KIND: u32 = abi::events::event::VEHICLE_EXIT;
    type Event<'a> = VehicleEvent<'a>;
}

///  Since 2.5. A boat or minecart is about to be placed from its item
///  (`VehicleEvent`: `passenger` is the player who
///  places it); cancellable: nothing is placed and the item stays.
#[derive(Debug)]
pub enum VehicleCreate {}

impl EventKind for VehicleCreate {
    const KIND: u32 = abi::events::event::VEHICLE_CREATE;
    type Event<'a> = VehicleEvent<'a>;
}

///  Since 2.5. A boat or minecart is about to take damage
///  (`VehicleDamageEvent`); cancellable.
#[derive(Debug)]
pub enum VehicleDamage {}

impl EventKind for VehicleDamage {
    const KIND: u32 = abi::events::event::VEHICLE_DAMAGE;
    type Event<'a> = VehicleDamageEvent<'a>;
}

///  Since 2.5. A boat or minecart is about to break from damage
///  (`VehicleDamageEvent`); cancellable: it
///  stays with its damage.
#[derive(Debug)]
pub enum VehicleDestroy {}

impl EventKind for VehicleDestroy {
    const KIND: u32 = abi::events::event::VEHICLE_DESTROY;
    type Event<'a> = VehicleDamageEvent<'a>;
}

///  Since 2.5. A boat or minecart moved this tick
///  (`VehicleMoveEvent`). Read-only context.
#[derive(Debug)]
pub enum VehicleMove {}

impl EventKind for VehicleMove {
    const KIND: u32 = abi::events::event::VEHICLE_MOVE;
    type Event<'a> = VehicleMoveEvent<'a>;
}

///  Since 2.5. A boat or minecart ticks (`VehicleEvent`,
///  no passenger). Read-only context.
#[derive(Debug)]
pub enum VehicleUpdate {}

impl EventKind for VehicleUpdate {
    const KIND: u32 = abi::events::event::VEHICLE_UPDATE;
    type Event<'a> = VehicleEvent<'a>;
}

///  Since 2.5. A boat or minecart ran into a block
///  (`VehicleBlockEvent`). Read-only context.
#[derive(Debug)]
pub enum VehicleBlockCollision {}

impl EventKind for VehicleBlockCollision {
    const KIND: u32 = abi::events::event::VEHICLE_BLOCK_COLLISION;
    type Event<'a> = VehicleBlockEvent<'a>;
}

///  Since 2.5. A boat or minecart is about to push or pick up an entity
///  (`VehicleCollisionEvent`); cancellable:
///  neither happens.
#[derive(Debug)]
pub enum VehicleEntityCollision {}

impl EventKind for VehicleEntityCollision {
    const KIND: u32 = abi::events::event::VEHICLE_ENTITY_COLLISION;
    type Event<'a> = VehicleCollisionEvent<'a>;
}

///  A player is about to break a block (`PlayerBlockEvent`); cancellable.
#[derive(Debug)]
pub enum BlockBreak {}

impl EventKind for BlockBreak {
    const KIND: u32 = abi::events::event::BLOCK_BREAK;
    type Event<'a> = PlayerBlockEvent<'a>;
}

///  A player is about to place a block (`PlayerBlockEvent`); cancellable.
#[derive(Debug)]
pub enum BlockPlace {}

impl EventKind for BlockPlace {
    const KIND: u32 = abi::events::event::BLOCK_PLACE;
    type Event<'a> = PlayerBlockEvent<'a>;
}

///  A broken block is about to drop (`BlockDropEvent`); cancellable.
#[derive(Debug)]
pub enum BlockDrop {}

impl EventKind for BlockDrop {
    const KIND: u32 = abi::events::event::BLOCK_DROP;
    type Event<'a> = BlockDropEvent<'a>;
}

///  A crop, stem, cactus, cane, sapling stage or similar grows
///  (`BlockChangeEvent`); cancellable.
#[derive(Debug)]
pub enum BlockGrow {}

impl EventKind for BlockGrow {
    const KIND: u32 = abi::events::event::BLOCK_GROW;
    type Event<'a> = BlockChangeEvent<'a>;
}

///  A block forms: snow, ice, concrete, obsidian, cobblestone
///  (`BlockChangeEvent`); cancellable.
#[derive(Debug)]
pub enum BlockForm {}

impl EventKind for BlockForm {
    const KIND: u32 = abi::events::event::BLOCK_FORM;
    type Event<'a> = BlockChangeEvent<'a>;
}

///  A block spreads: grass, mycelium, vines, fire, sculk (`BlockChangeEvent`);
///  cancellable.
#[derive(Debug)]
pub enum BlockSpread {}

impl EventKind for BlockSpread {
    const KIND: u32 = abi::events::event::BLOCK_SPREAD;
    type Event<'a> = BlockChangeEvent<'a>;
}

///  A block fades: ice and snow melt, coral dies, fire goes out, farmland dries
///  (`BlockChangeEvent`); cancellable.
#[derive(Debug)]
pub enum BlockFade {}

impl EventKind for BlockFade {
    const KIND: u32 = abi::events::event::BLOCK_FADE;
    type Event<'a> = BlockChangeEvent<'a>;
}

///  Leaves decay (`BlockChangeEvent`); cancellable.
#[derive(Debug)]
pub enum LeavesDecay {}

impl EventKind for LeavesDecay {
    const KIND: u32 = abi::events::event::LEAVES_DECAY;
    type Event<'a> = BlockChangeEvent<'a>;
}

///  A fluid flows into a block (`FluidFlowEvent`); cancellable.
#[derive(Debug)]
pub enum BlockFluidFlow {}

impl EventKind for BlockFluidFlow {
    const KIND: u32 = abi::events::event::BLOCK_FLUID_FLOW;
    type Event<'a> = FluidFlowEvent<'a>;
}

///  Fire destroys a block (`BlockChangeEvent`); cancellable.
#[derive(Debug)]
pub enum BlockBurn {}

impl EventKind for BlockBurn {
    const KIND: u32 = abi::events::event::BLOCK_BURN;
    type Event<'a> = BlockChangeEvent<'a>;
}

///  A block catches fire (`IgniteEvent`); cancellable.
#[derive(Debug)]
pub enum BlockIgnite {}

impl EventKind for BlockIgnite {
    const KIND: u32 = abi::events::event::BLOCK_IGNITE;
    type Event<'a> = IgniteEvent<'a>;
}

///  A player uses bone meal (`PlayerBlockEvent`); cancellable.
#[derive(Debug)]
pub enum BlockFertilize {}

impl EventKind for BlockFertilize {
    const KIND: u32 = abi::events::event::BLOCK_FERTILIZE;
    type Event<'a> = PlayerBlockEvent<'a>;
}

///  A sapling or mushroom grows into a tree or huge mushroom
///  (`StructureGrowEvent`); cancellable.
#[derive(Debug)]
pub enum StructureGrow {}

impl EventKind for StructureGrow {
    const KIND: u32 = abi::events::event::STRUCTURE_GROW;
    type Event<'a> = StructureGrowEvent<'a>;
}

///  A piston extends or retracts (`PistonEvent`); cancellable.
#[derive(Debug)]
pub enum BlockPiston {}

impl EventKind for BlockPiston {
    const KIND: u32 = abi::events::event::BLOCK_PISTON;
    type Event<'a> = PistonEvent<'a>;
}

///  A player changes a sign's text (`SignChangeEvent`); cancellable.
#[derive(Debug)]
pub enum SignChange {}

impl EventKind for SignChange {
    const KIND: u32 = abi::events::event::SIGN_CHANGE;
    type Event<'a> = SignChangeEvent<'a>;
}

///  A dispenser or dropper is about to dispense (`DispenseEvent`); cancellable.
#[derive(Debug)]
pub enum BlockDispense {}

impl EventKind for BlockDispense {
    const KIND: u32 = abi::events::event::BLOCK_DISPENSE;
    type Event<'a> = DispenseEvent<'a>;
}

///  Since 2.3. A sculk sensor or shrieker is about to receive a game event
///  (`BlockGameEvent`); cancellable.
#[derive(Debug)]
pub enum BlockReceiveGameEvent {}

impl EventKind for BlockReceiveGameEvent {
    const KIND: u32 = abi::events::event::BLOCK_RECEIVE_GAME_EVENT;
    type Event<'a> = BlockGameEvent<'a>;
}

///  A player's menu opens (`MenuEvent`); cancellable: it stays closed.
#[derive(Debug)]
pub enum InventoryOpen {}

impl EventKind for InventoryOpen {
    const KIND: u32 = abi::events::event::INVENTORY_OPEN;
    type Event<'a> = MenuEvent<'a>;
}

///  A player clicks in its open menu (`ClickEvent`); cancellable: nothing changes
///  and the client is corrected.
#[derive(Debug)]
pub enum InventoryClick {}

impl EventKind for InventoryClick {
    const KIND: u32 = abi::events::event::INVENTORY_CLICK;
    type Event<'a> = ClickEvent<'a>;
}

///  A player drags its cursor stack over slots (`DragEvent`); cancellable.
#[derive(Debug)]
pub enum InventoryDrag {}

impl EventKind for InventoryDrag {
    const KIND: u32 = abi::events::event::INVENTORY_DRAG;
    type Event<'a> = DragEvent<'a>;
}

///  A player's menu closed (`MenuEvent`).
#[derive(Debug)]
pub enum InventoryClose {}

impl EventKind for InventoryClose {
    const KIND: u32 = abi::events::event::INVENTORY_CLOSE;
    type Event<'a> = MenuEvent<'a>;
}

///  A crafting grid's result is computed (`CraftPrepareEvent`).
#[derive(Debug)]
pub enum CraftPrepare {}

impl EventKind for CraftPrepare {
    const KIND: u32 = abi::events::event::CRAFT_PREPARE;
    type Event<'a> = CraftPrepareEvent<'a>;
}

///  A player takes a crafting result (`CraftEvent`); cancellable.
#[derive(Debug)]
pub enum CraftItem {}

impl EventKind for CraftItem {
    const KIND: u32 = abi::events::event::CRAFT_ITEM;
    type Event<'a> = CraftEvent<'a>;
}

///  An anvil's result is computed (`AnvilPrepareEvent`).
#[derive(Debug)]
pub enum AnvilPrepare {}

impl EventKind for AnvilPrepare {
    const KIND: u32 = abi::events::event::ANVIL_PREPARE;
    type Event<'a> = AnvilPrepareEvent<'a>;
}

///  A furnace, smoker or blast furnace finishes an item (`SmeltEvent`);
///  cancellable.
#[derive(Debug)]
pub enum FurnaceSmelt {}

impl EventKind for FurnaceSmelt {
    const KIND: u32 = abi::events::event::FURNACE_SMELT;
    type Event<'a> = SmeltEvent<'a>;
}

///  A furnace starts burning fuel (`FuelBurnEvent`); cancellable.
#[derive(Debug)]
pub enum FurnaceBurn {}

impl EventKind for FurnaceBurn {
    const KIND: u32 = abi::events::event::FURNACE_BURN;
    type Event<'a> = FuelBurnEvent<'a>;
}

///  A player takes results out of a furnace (`FurnaceExtractEvent`).
#[derive(Debug)]
pub enum FurnaceExtract {}

impl EventKind for FurnaceExtract {
    const KIND: u32 = abi::events::event::FURNACE_EXTRACT;
    type Event<'a> = FurnaceExtractEvent<'a>;
}

///  A hopper or hopper minecart moves an item (`ItemMoveEvent`); cancellable.
#[derive(Debug)]
pub enum InventoryMoveItem {}

impl EventKind for InventoryMoveItem {
    const KIND: u32 = abi::events::event::INVENTORY_MOVE_ITEM;
    type Event<'a> = ItemMoveEvent<'a>;
}

///  A player enchants an item at an enchanting table (`EnchantEvent`); cancellable.
#[derive(Debug)]
pub enum EnchantItem {}

impl EventKind for EnchantItem {
    const KIND: u32 = abi::events::event::ENCHANT_ITEM;
    type Event<'a> = EnchantEvent<'a>;
}

///  A brewing stand finishes brewing (`BrewEvent`); cancellable.
#[derive(Debug)]
pub enum Brew {}

impl EventKind for Brew {
    const KIND: u32 = abi::events::event::BREW;
    type Event<'a> = BrewEvent<'a>;
}

///  Since 2.5. A smithing table, grindstone, stonecutter, loom or cartography table
///  computed its result (`ResultPrepareEvent`).
#[derive(Debug)]
pub enum PrepareResult {}

impl EventKind for PrepareResult {
    const KIND: u32 = abi::events::event::PREPARE_RESULT;
    type Event<'a> = ResultPrepareEvent<'a>;
}

///  Since 2.5. An enchanting table computed its offers for an item
///  (`EnchantPrepareEvent`); cancellable: no
///  offers.
#[derive(Debug)]
pub enum EnchantPrepare {}

impl EventKind for EnchantPrepare {
    const KIND: u32 = abi::events::event::ENCHANT_PREPARE;
    type Event<'a> = EnchantPrepareEvent<'a>;
}

///  Since 2.5. A furnace, smoker or blast furnace starts cooking an item
///  (`CookStartEvent`).
#[derive(Debug)]
pub enum FurnaceStartSmelt {}

impl EventKind for FurnaceStartSmelt {
    const KIND: u32 = abi::events::event::FURNACE_START_SMELT;
    type Event<'a> = CookStartEvent<'a>;
}

///  Since 2.5. A campfire starts cooking an item
///  (`CookStartEvent`).
#[derive(Debug)]
pub enum CampfireStart {}

impl EventKind for CampfireStart {
    const KIND: u32 = abi::events::event::CAMPFIRE_START;
    type Event<'a> = CookStartEvent<'a>;
}

///  Since 2.5. A brewing stand starts brewing
///  (`CookStartEvent`).
#[derive(Debug)]
pub enum BrewingStart {}

impl EventKind for BrewingStart {
    const KIND: u32 = abi::events::event::BREWING_START;
    type Event<'a> = CookStartEvent<'a>;
}

///  Since 2.5. A campfire finishes cooking an item
///  (`SmeltEvent`); cancellable: the item stays.
#[derive(Debug)]
pub enum CampfireCook {}

impl EventKind for CampfireCook {
    const KIND: u32 = abi::events::event::CAMPFIRE_COOK;
    type Event<'a> = SmeltEvent<'a>;
}

///  Since 2.5. A brewing stand is about to take fuel
///  (`BrewFuelEvent`); cancellable.
#[derive(Debug)]
pub enum BrewingFuel {}

impl EventKind for BrewingFuel {
    const KIND: u32 = abi::events::event::BREWING_FUEL;
    type Event<'a> = BrewFuelEvent<'a>;
}

///  Since 2.5. A hopper or hopper minecart is about to pick up an item entity
///  (`ContainerPickupEvent`); cancellable.
#[derive(Debug)]
pub enum InventoryPickupItem {}

impl EventKind for InventoryPickupItem {
    const KIND: u32 = abi::events::event::INVENTORY_PICKUP_ITEM;
    type Event<'a> = ContainerPickupEvent<'a>;
}

///  Since 2.5. A hopper looks for the container it pulls from or pushes into
///  (`HopperSearchEvent`).
#[derive(Debug)]
pub enum HopperSearch {}

impl EventKind for HopperSearch {
    const KIND: u32 = abi::events::event::HOPPER_SEARCH;
    type Event<'a> = HopperSearchEvent<'a>;
}

///  Since 2.5. A crafter is about to craft
///  (`CrafterCraftEvent`); cancellable.
#[derive(Debug)]
pub enum CrafterCraft {}

impl EventKind for CrafterCraft {
    const KIND: u32 = abi::events::event::CRAFTER_CRAFT;
    type Event<'a> = CrafterCraftEvent<'a>;
}

///  Since 2.5. A creative player sets a slot of its inventory
///  (`CreativeSlotEvent`); cancellable.
#[derive(Debug)]
pub enum InventoryCreative {}

impl EventKind for InventoryCreative {
    const KIND: u32 = abi::events::event::INVENTORY_CREATIVE;
    type Event<'a> = CreativeSlotEvent<'a>;
}

///  Since 2.5. A player selects a trade in a merchant menu
///  (`TradeSelectEvent`); cancellable.
#[derive(Debug)]
pub enum TradeSelect {}

impl EventKind for TradeSelect {
    const KIND: u32 = abi::events::event::TRADE_SELECT;
    type Event<'a> = TradeSelectEvent<'a>;
}

///  Since 2.5. A player is about to trade with a villager or wandering trader
///  (`PlayerTradeEvent`); cancellable.
#[derive(Debug)]
pub enum PlayerTrade {}

impl EventKind for PlayerTrade {
    const KIND: u32 = abi::events::event::PLAYER_TRADE;
    type Event<'a> = PlayerTradeEvent<'a>;
}

///  Since 2.5. A merchant is about to get a new trade
///  (`TradeEvent`); cancellable.
#[derive(Debug)]
pub enum VillagerAcquireTrade {}

impl EventKind for VillagerAcquireTrade {
    const KIND: u32 = abi::events::event::VILLAGER_ACQUIRE_TRADE;
    type Event<'a> = TradeEvent<'a>;
}

///  Since 2.5. A villager is about to restock a trade
///  (`TradeEvent`); cancellable.
#[derive(Debug)]
pub enum VillagerReplenishTrade {}

impl EventKind for VillagerReplenishTrade {
    const KIND: u32 = abi::events::event::VILLAGER_REPLENISH_TRADE;
    type Event<'a> = TradeEvent<'a>;
}

///  Since 2.5. A slot of a player's inventory changed
///  (`SlotChangeEvent`).
#[derive(Debug)]
pub enum InventorySlotChange {}

impl EventKind for InventorySlotChange {
    const KIND: u32 = abi::events::event::INVENTORY_SLOT_CHANGE;
    type Event<'a> = SlotChangeEvent<'a>;
}

///  Since 2.5. A player's armour changed (`SlotChangeEvent`).
#[derive(Debug)]
pub enum ArmorChange {}

impl EventKind for ArmorChange {
    const KIND: u32 = abi::events::event::ARMOR_CHANGE;
    type Event<'a> = SlotChangeEvent<'a>;
}

///  Since 2.5. A player is about to unlock a recipe
///  (`RecipeDiscoverEvent`); cancellable.
#[derive(Debug)]
pub enum RecipeDiscover {}

impl EventKind for RecipeDiscover {
    const KIND: u32 = abi::events::event::RECIPE_DISCOVER;
    type Event<'a> = RecipeDiscoverEvent<'a>;
}

///  Since 2.5. A player selects a stonecutter recipe or a loom pattern
///  (`MenuSelectEvent`); cancellable.
#[derive(Debug)]
pub enum MenuSelect {}

impl EventKind for MenuSelect {
    const KIND: u32 = abi::events::event::MENU_SELECT;
    type Event<'a> = MenuSelectEvent<'a>;
}

///  Since 2.5. A player confirms the effects of a beacon
///  (`BeaconEffectEvent`); cancellable.
#[derive(Debug)]
pub enum BeaconEffect {}

impl EventKind for BeaconEffect {
    const KIND: u32 = abi::events::event::BEACON_EFFECT;
    type Event<'a> = BeaconEffectEvent<'a>;
}

///  Since 2.5. A player selects an item in a bundle
///  (`BundleSelectEvent`).
#[derive(Debug)]
pub enum BundleSelect {}

impl EventKind for BundleSelect {
    const KIND: u32 = abi::events::event::BUNDLE_SELECT;
    type Event<'a> = BundleSelectEvent<'a>;
}

///  Since 2.5. Using an anvil is about to damage it
///  (`AnvilDamageEvent`); cancellable.
#[derive(Debug)]
pub enum AnvilDamage {}

impl EventKind for AnvilDamage {
    const KIND: u32 = abi::events::event::ANVIL_DAMAGE;
    type Event<'a> = AnvilDamageEvent<'a>;
}

///  Since 2.5. A player is about to take the book from a lectern
///  (`LecternEvent`); cancellable.
#[derive(Debug)]
pub enum LecternTake {}

impl EventKind for LecternTake {
    const KIND: u32 = abi::events::event::LECTERN_TAKE;
    type Event<'a> = LecternEvent<'a>;
}

///  Since 2.5. A player is about to put a book on a lectern
///  (`LecternEvent`); cancellable.
#[derive(Debug)]
pub enum LecternInsert {}

impl EventKind for LecternInsert {
    const KIND: u32 = abi::events::event::LECTERN_INSERT;
    type Event<'a> = LecternEvent<'a>;
}

///  Since 2.5. A player turns a lectern's page
///  (`LecternEvent`); cancellable.
#[derive(Debug)]
pub enum LecternPage {}

impl EventKind for LecternPage {
    const KIND: u32 = abi::events::event::LECTERN_PAGE;
    type Event<'a> = LecternEvent<'a>;
}

///  A chunk was loaded (`ChunkEvent`).
#[derive(Debug)]
pub enum ChunkLoad {}

impl EventKind for ChunkLoad {
    const KIND: u32 = abi::events::event::CHUNK_LOAD;
    type Event<'a> = ChunkEvent<'a>;
}

///  A chunk is about to be unloaded (`ChunkEvent`).
#[derive(Debug)]
pub enum ChunkUnload {}

impl EventKind for ChunkUnload {
    const KIND: u32 = abi::events::event::CHUNK_UNLOAD;
    type Event<'a> = ChunkEvent<'a>;
}

///  A world is about to be saved (`WorldEvent`).
#[derive(Debug)]
pub enum WorldSave {}

impl EventKind for WorldSave {
    const KIND: u32 = abi::events::event::WORLD_SAVE;
    type Event<'a> = WorldEvent<'a>;
}

///  A world's weather is about to change (`WeatherChangeEvent`); cancellable.
#[derive(Debug)]
pub enum WeatherChange {}

impl EventKind for WeatherChange {
    const KIND: u32 = abi::events::event::WEATHER_CHANGE;
    type Event<'a> = WeatherChangeEvent<'a>;
}

///  A world's time is about to skip ahead by sleeping (`TimeSkipEvent`);
///  cancellable.
#[derive(Debug)]
pub enum TimeSkip {}

impl EventKind for TimeSkip {
    const KIND: u32 = abi::events::event::TIME_SKIP;
    type Event<'a> = TimeSkipEvent<'a>;
}

///  A nether portal is about to be created (`PortalCreateEvent`); cancellable.
#[derive(Debug)]
pub enum PortalCreate {}

impl EventKind for PortalCreate {
    const KIND: u32 = abi::events::event::PORTAL_CREATE;
    type Event<'a> = PortalCreateEvent<'a>;
}

///  A world was loaded (`WorldLoadEvent`).
#[derive(Debug)]
pub enum WorldLoad {}

impl EventKind for WorldLoad {
    const KIND: u32 = abi::events::event::WORLD_LOAD;
    type Event<'a> = WorldLoadEvent<'a>;
}

///  An extra world is about to be unloaded (`WorldLoadEvent`); cancellable: it
///  stays loaded.
#[derive(Debug)]
pub enum WorldUnload {}

impl EventKind for WorldUnload {
    const KIND: u32 = abi::events::event::WORLD_UNLOAD;
    type Event<'a> = WorldLoadEvent<'a>;
}

///  A world's overload regulator changed its level (`OverloadEvent`).
#[derive(Debug)]
pub enum WorldOverload {}

impl EventKind for WorldOverload {
    const KIND: u32 = abi::events::event::WORLD_OVERLOAD;
    type Event<'a> = OverloadEvent<'a>;
}

///  A Bedrock player answered or closed a form (`FormResponseEvent`); runs on the
///  global owner.
#[derive(Debug)]
pub enum BedrockFormResponse {}

impl EventKind for BedrockFormResponse {
    const KIND: u32 = abi::events::event::BEDROCK_FORM_RESPONSE;
    type Event<'a> = FormResponseEvent<'a>;
}
