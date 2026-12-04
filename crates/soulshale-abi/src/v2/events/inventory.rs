//! Event records of menus, crafting and containers.

use crate::v2::prelude::*;

decl! {
    types {}
    consts {
        /// Click types of menus ([`ClickEvent::click`]), Vanilla's ids.
        pub mod click: u32 {
            /// Picks up or puts down (left or right click).
            PICKUP = 0,
            /// Shift click.
            QUICK_MOVE = 1,
            /// A number key or the off-hand key (`button` the hotbar slot, 40 the off hand).
            SWAP = 2,
            /// Middle click (creative).
            CLONE = 3,
            /// Drops (Q, with control the stack).
            THROW = 4,
            /// A drag step.
            QUICK_CRAFT = 5,
            /// Double click: collects the stack.
            PICKUP_ALL = 6,
        }
        /// Drag types ([`DragEvent::drag`]).
        pub mod drag_type: u32 {
            /// The stack is split evenly.
            SPLIT = 0,
            /// One item each.
            ONE_EACH = 1,
            /// A full stack each (creative).
            CLONE = 2,
        }
        /// Flags of menu events.
        pub mod menu_flag: u32 {
            /// The menu was opened by a plugin (`inventories.open_menu`).
            PLUGIN = 1,
        }
        /// Special slots.
        pub mod slot: i32 {
            /// A click outside the menu.
            OUTSIDE = -999,
        }
    }
    structs {
        /// `INVENTORY_OPEN` and `INVENTORY_CLOSE`.
        pub struct MenuEvent {
            /// Header; cancellable for opening.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The menu type, e.g. `minecraft:generic_9x3`.
            pub menu_type: Str,
            /// The container id.
            pub container: u32,
            /// The title as a JSON text component.
            pub title: Str,
            /// The block that opened it.
            pub pos: BlockPos,
            /// Whether a block opened it.
            pub has_pos: Bool,
            /// Bits of [`menu_flag`].
            pub flags: u32,
        }
        /// `INVENTORY_CLICK`.
        pub struct ClickEvent {
            /// Header; cancellable: nothing changes and the client is corrected.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The menu type (`minecraft:inventory` for its own).
            pub menu_type: Str,
            /// The slot ([`slot::OUTSIDE`] outside).
            pub slot: i32,
            /// The button.
            pub button: i32,
            /// One of [`click`].
            pub click: u32,
            /// The slot's stack.
            pub item: ItemStack,
            /// The cursor's stack.
            pub cursor: ItemStack,
            /// Bits of [`menu_flag`].
            pub flags: u32,
        }
        /// `INVENTORY_DRAG`.
        pub struct DragEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The menu type.
            pub menu_type: Str,
            /// The slots.
            pub slots: Items<i32>,
            /// One of [`drag_type`].
            pub drag: u32,
            /// The cursor's stack.
            pub cursor: ItemStack,
            /// Bits of [`menu_flag`].
            pub flags: u32,
        }
        /// `CRAFT_PREPARE`.
        pub struct CraftPrepareEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The recipe, empty for none.
            pub recipe: Str,
            /// The result; changeable (write another stack, which the host copies, or change
            /// this one).
            pub result: ItemStack,
        }
        /// `CRAFT_ITEM`.
        pub struct CraftEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The recipe.
            pub recipe: Str,
            /// The result.
            pub result: ItemStack,
            /// The click that takes it.
            pub click: u32,
            /// The click's button.
            pub button: i32,
        }
        /// `ANVIL_PREPARE`.
        pub struct AnvilPrepareEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The result; changeable.
            pub result: ItemStack,
            /// The level cost; changeable.
            pub cost: i32,
            /// The new name.
            pub name: Str,
        }
        /// `FURNACE_SMELT`.
        pub struct SmeltEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// The furnace.
            pub pos: BlockPos,
            /// Its state.
            pub state: BlockState,
            /// The input.
            pub input: ItemStack,
            /// The result; changeable.
            pub result: ItemStack,
        }
        /// `FURNACE_BURN`.
        pub struct FuelBurnEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// The furnace.
            pub pos: BlockPos,
            /// Its state.
            pub state: BlockState,
            /// The fuel.
            pub fuel: ItemStack,
            /// The burn time in ticks; changeable.
            pub burn_ticks: i32,
        }
        /// `FURNACE_EXTRACT`.
        pub struct FurnaceExtractEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The furnace.
            pub pos: BlockPos,
            /// The stack taken.
            pub item: ItemStack,
            /// The experience; changeable.
            pub experience: i32,
        }
        /// `INVENTORY_MOVE_ITEM`.
        pub struct ItemMoveEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// The source container's centre.
            pub from: Vec3,
            /// The target container's centre.
            pub to: Vec3,
            /// The hopper minecart ([`Uuid::NIL`] for a hopper).
            pub minecart: Uuid,
            /// The stack moved.
            pub item: ItemStack,
        }
        /// `ENCHANT_ITEM`.
        pub struct EnchantEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The enchanting table.
            pub pos: BlockPos,
            /// The item.
            pub item: ItemStack,
            /// The level cost.
            pub cost: i32,
            /// The enchantments as SNBT.
            pub enchantments: Str,
        }
        /// `BREW`.
        pub struct BrewEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// The brewing stand.
            pub pos: BlockPos,
            /// The results.
            pub results: Items<ItemStack>,
            /// Replaces the results.
            pub results_out: *const ItemsOut,
        }
    }
}
