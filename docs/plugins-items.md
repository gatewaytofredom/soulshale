# Items and inventories

[Plugin development](plugins.md) › Items and inventories

## Item stacks

An `ItemStack` is a handle to a stack the server keeps for the plugin; dropping the handle
releases it. Changes go to that stack only: put it into an inventory or menu to show it.

```rust
let coin = ItemStack::of("minecraft:gold_nugget", 5)?
    .with_name(&text!("<yellow>Coin"))?;
coin.set_component("minecraft:enchantment_glint_override", "true")?;
```

- `kind`, `count`, `set_count`, `same` (same item and components, counts aside).
- Data components by name as SNBT: `component("minecraft:custom_name")`, `set_component`.
- Persistent data under the plugin's own keys: `data`, `set_data`, `remove_data`, `data_keys`.
- `to_snbt`, `from_snbt`, `to_nbt`, `from_nbt` for import and export (files, databases).

Events lend their stacks for the call (`ItemRef`): read them, or keep a copy with `to_owned()`.

## Inventories

On the owner of a player or entity (`ctx.player(uuid)`, `ctx.entity(uuid)`):

- `slot("weapon.mainhand")`, `set_slot(..)` with the slot names of `/item`
  (`armor.head`, `container.5`, `enderchest.0`, ...).
- `give(&stack)` gives a copy (dropped when the inventory is full).

## Menus

```rust
let menu = Menu::new("minecraft:generic_9x3", text!("<dark_green>Shop"))
    .set(13, ItemStack::of("minecraft:diamond", 1)?);
ctx.player(uuid).open(&menu)?;
```

Clicks arrive as `event::InventoryClick` (cancel to keep the menu as it is), closing as
`event::InventoryClose`. `menu_slot`, `set_menu_slot` and `close_menu` change an open menu.
The example `shop-menu` shows a complete shop.

Since `soulshale.inventories` 2.1:

- `create_container(size)` makes a container of up to 54 slots that lives outside any world
  until `release_container`. A menu opened over it (`MenuSpec::container`) shows its slots;
  all players looking at it share them, as on Paper with one inventory opened for several
  players, and what players put in stays when they close the menu. `container_slot` and
  `set_container_slot` read and change it from any thread, also inside events;
  `container_version` changes with every change, so a plugin can tell when to read again.
- `set_menu_title` changes the title of an open menu (`InventoryView.setTitle`).
- `menu_cursor` and `set_menu_cursor` read and set the stack on the player's cursor.

Since `soulshale.inventories` 2.2:

- `open_menu` also opens the workstations `anvil`, `crafting`, `grindstone`, `stonecutter`,
  `smithing`, `loom` and `cartography_table` without their block: they work as at the block
  and give their inputs back when they close (they take no `container`).
- `menu_data` and `set_menu_data` read and change the data slots of any open menu
  (`ContainerData`: a furnace's burn and cook times, an anvil's level cost, an enchanting table's
  costs, seed and offers, a beacon's levels and powers, a lectern's page, ...). Menus of a block
  change the block itself. `anvil_text` is the name typed into an open anvil; `anvil` and
  `set_anvil` read and change its repair item count, the level cost from which it gives no result
  (40 by default) and whether combined enchantments may exceed their maximum level.
