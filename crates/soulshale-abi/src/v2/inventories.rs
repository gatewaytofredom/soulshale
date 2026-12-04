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
            /// The items (ignored with a `container`).
            pub items: Items<SlotItem>,
            /// Since 2.1. A container of `create_container` whose slots the menu shows and
            /// changes, shared with every other menu over it; 0: the menu's own `items`.
            pub container: u64,
        }
    }
}

interface! {
    /// Items of entities and menus. Slots of entities are named as `/item` names them
    /// (`container.0`, `weapon.mainhand`, `armor.head`, `enderchest.3`, ...); slots of menus
    /// are numbered as click events report them.
    pub interface Inventories = "soulshale.inventories" (2, 1), export soulshale_inventories {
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
        /// Since 2.1. Creates a container of `size` empty slots (at most 54) that plugin menus
        /// show (`MenuSpec::container`): every viewer's menu shows and changes the same slots,
        /// and they stay when the menus close. Returns its handle; it lives until released.
        fn create_container(plugin: PluginId, size: u32) -> u64 [global];
        /// Since 2.1. Releases a container: menus open over it keep it until they close.
        fn release_container(plugin: PluginId, container: u64) [global];
        /// Since 2.1. A copy of the stack in a slot of a container.
        fn container_slot(plugin: PluginId, container: u64, slot: u32) -> ItemStack [global];
        /// Since 2.1. Puts a copy of a stack into a slot of a container; the menus over it show
        /// it with their next tick. Callable from any thread and inside events.
        fn set_container_slot(plugin: PluginId, container: u64, slot: u32, stack: ItemStack) [global];
        /// Since 2.1. The version of a container's slots: it changes with every change, by
        /// plugins or by clicks.
        fn container_version(plugin: PluginId, container: u64) -> u64 [global];
        /// Since 2.1. Changes the title of the player's open menu (`InventoryView.setTitle`):
        /// the screen opens again with it and keeps its slots and cursor.
        fn set_menu_title(ctx: Ctx, player: Uuid, title: Text) [write(player)];
        /// Since 2.1. A copy of the stack on the player's cursor (in its open menu or its own
        /// inventory).
        fn menu_cursor(ctx: Ctx, player: Uuid) -> ItemStack [read(player)];
        /// Since 2.1. Puts a copy of a stack on the player's cursor and sends it.
        fn set_menu_cursor(ctx: Ctx, player: Uuid, stack: ItemStack) [write(player)];
    }
}

unit!(Inventories);
