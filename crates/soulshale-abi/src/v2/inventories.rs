//! `soulshale.inventories`: the items of entities and players and the menus plugins open.

use super::prelude::*;

decl! {
    types {}
    consts {}
    structs {
        /// A stack in a slot of a menu.
        pub struct SlotItem {
            /// The slot.
            pub slot: u32,
            /// The stack (the host copies it).
            pub stack: ItemStack,
        }
        /// A menu a plugin opens for a player (`open_menu`).
        pub struct MenuSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The menu type: `minecraft:generic_9x1` to `generic_9x6`, `generic_3x3`,
            /// `crafter_3x3`, `hopper`, `shulker_box`.
            pub menu_type: Str,
            /// The title.
            pub title: Text,
            /// The items.
            pub items: Items<SlotItem>,
        }
    }
}

interface! {
    /// Items of entities and menus. Slots of entities are named as `/item` names them
    /// (`container.0`, `weapon.mainhand`, `armor.head`, `enderchest.3`, ...); slots of menus
    /// are numbered as click events report them.
    pub interface Inventories = "soulshale.inventories" (2, 0), export soulshale_inventories {
        /// A copy of the stack in a slot of an entity (the empty stack for an empty slot).
        fn slot(ctx: Ctx, holder: Uuid, slot: Str) -> ItemStack [read(holder)];
        /// Puts a copy of a stack into a slot of an entity ([`item_stack::EMPTY`] clears it).
        fn set_slot(ctx: Ctx, holder: Uuid, slot: Str, stack: ItemStack) [write(holder)];
        /// Gives a player a copy of a stack as `/give` does (what does not fit drops).
        fn give(ctx: Ctx, player: Uuid, stack: ItemStack) [write(player)];
        /// Opens a plugin menu for a player (its old menu closes) and writes the container id.
        /// Clicks fire `INVENTORY_CLICK` marked as a plugin menu; uncancelled clicks move items
        /// as in a chest.
        fn open_menu(ctx: Ctx, player: Uuid, spec: In<MenuSpec>) -> u32 [write(player)];
        /// A copy of the stack in a slot of the player's open menu (any menu).
        fn menu_slot(ctx: Ctx, player: Uuid, slot: u32) -> ItemStack [read(player)];
        /// Puts a copy of a stack into a slot of the player's open menu.
        fn set_menu_slot(ctx: Ctx, player: Uuid, slot: u32, stack: ItemStack) [write(player)];
        /// Closes the player's open menu.
        fn close_menu(ctx: Ctx, player: Uuid) [write(player)];
    }
}

unit!(Inventories);
