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
