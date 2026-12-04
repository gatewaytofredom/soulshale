//! `soulshale.inventories` for plugins (ABI 2): slots of entities (as `/item` names them),
//! `/give` and plugin menus.

use soulshale_abi::v2::inventories::{MenuSpec, SlotItem};
use soulshale_abi::v2::{ItemStack as Handle, Uuid, status};
use soulshale_game::entities::Entities;
use soulshale_game::item::ItemStack;
use soulshale_game::level::Level;
use soulshale_game::menu::container;
use soulshale_plugin_host::v2::{Error, InventoriesRead, InventoriesWrite, Result, generate};
use soulshale_protocol::packets::play::clientbound::ContainerSetSlot;
use soulshale_world::entity::EntityId;

use super::items::Stacks;
use super::{LevelView, PluginWorld, ReadWorld};
use crate::commands::items::{self, EntitySlot};

/// The longest menu title in bytes.
const MAX_TITLE: usize = 32 * 1024;

/// A player or another entity of a world by UUID.
fn entity(entities: &Entities, uuid: u128) -> Result<EntityId> {
    entities
        .store
        .by_uuid(uuid)
        .ok_or_else(|| Error::not_found("no such entity in this world"))
}

/// A player of a world by UUID.
fn player(entities: &Entities, uuid: u128) -> Result<EntityId> {
    entities
        .player_by_uuid(uuid)
        .ok_or_else(|| Error::not_found("no such player in this world"))
}

/// The slot of an entity named as `/item` names it (`SlotArgument`: one slot only).
fn entity_slot(entities: &Entities, id: EntityId, name: &str) -> Result<EntitySlot> {
    match soulshale_command::slot_range(name).as_deref() {
        Some(&[index]) => items::entity_slot(entities, id, index)
            .ok_or_else(|| Error::invalid(format!("the entity has no slot {name}"))),
        _ => Err(Error::invalid(format!("{name} is no single slot"))),
    }
}

/// The stack in a slot of an entity (the empty stack for an empty slot).
pub(super) fn slot_stack(w: &impl ReadWorld, holder: u128, slot: &str) -> Result<ItemStack> {
    let entities = w.entities()?;
    let id = entity(entities, holder)?;
    let slot = entity_slot(entities, id, slot)?;
    Ok(items::slot_get(entities, id, slot))
}

/// `/item replace entity`: [`status::INVALID_ARGUMENT`] when the slot does not take the stack
/// (armour of another kind).
pub(super) fn set_slot_stack(
    w: &mut PluginWorld<'_>,
    holder: u128,
    slot: &str,
    stack: ItemStack,
) -> Result<()> {
    let id = entity(w.0.entities(), holder)?;
    let slot = entity_slot(w.0.entities(), id, slot)?;
    let entities = w.0.entities_mut();
    if !items::slot_set(entities, id, slot, stack) {
        return Err(Error::invalid("the slot does not take the stack"));
    }
    items::sync_inventory(entities, id);
    Ok(())
}

/// `/give`: the count may go up to a hundred stacks; what does not fit drops for the player.
pub(super) fn give_stack(w: &mut PluginWorld<'_>, uuid: u128, stack: &ItemStack) -> Result<()> {
    if stack.is_empty() {
        return Err(Error::invalid("the empty stack cannot be given"));
    }
    let prototype = stack.with_count(1);
    let max = soulshale_game::item::max_stack_size(&prototype);
    if stack.count < 1 || stack.count > max.saturating_mul(100) {
        return Err(Error::invalid("the count is more than a hundred stacks"));
    }
    let level = w.0.level_mut();
    let id = player(&level.entities, uuid)?;
    items::give_to(level, id, &prototype, stack.count, max);
    Ok(())
}

/// Opens a plugin menu like `ServerPlayer.openMenu`; returns the container id. `items` holds
/// the stacks by slot.
pub(super) fn open_menu(
    w: &mut PluginWorld<'_>,
    uuid: u128,
    menu_type: &str,
    title: soulshale_plugin_host::Text<'_>,
    items: impl IntoIterator<Item = (usize, ItemStack)>,
) -> Result<u32> {
    if title.as_str().len() > MAX_TITLE {
        return Err(Error::invalid("the title is too long"));
    }
    let name = if menu_type.contains(':') {
        menu_type.to_owned()
    } else {
        format!("minecraft:{menu_type}")
    };
    let kind = container::plugin_kind(&name)
        .ok_or_else(|| Error::invalid(format!("{menu_type} is no plugin menu type")))?;
    let mut stacks = vec![ItemStack::EMPTY; kind.container_slots()];
    for (slot, stack) in items {
        *stacks
            .get_mut(slot)
            .ok_or_else(|| Error::invalid("a slot is outside the menu"))? = stack;
    }
    let id = player(w.0.entities(), uuid)?;
    let title = super::component(title);
    let container = container::open_plugin(w.0.level_mut(), id, kind, title, stacks)
        .ok_or_else(|| Error::not_found("the player cannot open a menu now"))?;
    u32::try_from(container).map_err(|_| Error::code(status::ERROR))
}

/// The stack in a slot of a player's open menu.
pub(super) fn menu_stack(level: &Level, uuid: u128, slot: u32) -> Result<ItemStack> {
    let id = player(&level.entities, uuid)?;
    let slot = usize::try_from(slot).map_err(|_| Error::invalid("slot out of range"))?;
    container::open_menu_item(level, id, slot)
        .ok_or_else(|| Error::invalid("the open menu has no such slot"))
}

/// Puts a stack into a slot of a player's open menu (`Slot.set`) and sends the slot.
pub(super) fn set_menu_stack(
    w: &mut PluginWorld<'_>,
    uuid: u128,
    slot: u32,
    stack: ItemStack,
) -> Result<()> {
    let id = player(w.0.entities(), uuid)?;
    let slot = usize::try_from(slot).map_err(|_| Error::invalid("slot out of range"))?;
    let set = container::with_open_menu(w.0.level_mut(), id, |slots, sink| {
        if slot >= slots.slot_count() {
            return false;
        }
        slots.set_item(slot, stack);
        slots.set_changed(slot);
        let current = slots.item(slot).clone();
        let state = slots.state();
        state.set_remote(slot, &current);
        let state_id = state.next_state_id();
        sink.send(&ContainerSetSlot {
            container_id: state.container_id,
            state_id,
            slot: i16::try_from(slot).unwrap_or(0),
            item: current,
        });
        true
    })
    .ok_or_else(|| Error::not_found("the player has no open menu"))?;
    if set {
        Ok(())
    } else {
        Err(Error::invalid("the open menu has no such slot"))
    }
}

/// `ServerPlayer.closeContainer` of a player's open container menu.
pub(super) fn close_menu(w: &mut PluginWorld<'_>, uuid: u128) -> Result<()> {
    let id = player(w.0.entities(), uuid)?;
    if container::close_for(w.0.level_mut(), id) {
        Ok(())
    } else {
        Err(Error::not_found("the player has no open menu"))
    }
}

/// A slot of an entity as a new handle.
fn slot_handle(stacks: &Stacks, w: &impl ReadWorld, holder: Uuid, slot: &str) -> Result<Handle> {
    stacks.insert(slot_stack(w, holder.to_u128(), slot)?)
}

/// A slot of a player's open menu as a new handle.
fn menu_handle(stacks: &Stacks, w: &impl ReadWorld, player: Uuid, slot: u32) -> Result<Handle> {
    stacks.insert(menu_stack(w.level()?, player.to_u128(), slot)?)
}

impl InventoriesRead for PluginWorld<'_> {
    fn slot(&self, holder: Uuid, slot: &str) -> Result<Handle> {
        slot_handle(&self.1.item_stacks, self, holder, slot)
    }

    fn menu_slot(&self, player: Uuid, slot: u32) -> Result<Handle> {
        menu_handle(&self.1.item_stacks, self, player, slot)
    }
}

impl InventoriesWrite for PluginWorld<'_> {
    fn set_slot(&mut self, holder: Uuid, slot: &str, stack: Handle) -> Result<()> {
        let stack = self.1.item_stacks.get(stack)?;
        set_slot_stack(self, holder.to_u128(), slot, stack)
    }

    fn give(&mut self, player: Uuid, stack: Handle) -> Result<()> {
        let stack = self.1.item_stacks.get(stack)?;
        give_stack(self, player.to_u128(), &stack)
    }

    fn open_menu(&mut self, player: Uuid, spec: &MenuSpec) -> Result<u32> {
        if (spec.size as usize) < size_of::<MenuSpec>() {
            return Err(Error::invalid("the menu record is too small"));
        }
        // SAFETY: the plugin's strings and items are valid for the call.
        let (menu_type, title, items) = unsafe {
            (
                generate::str_arg(spec.menu_type)?,
                generate::text_arg(spec.title)?,
                generate::items_arg(spec.items),
            )
        };
        let stacks = &self.1.item_stacks;
        let items = items
            .iter()
            .map(|&SlotItem { slot, stack }| {
                let slot =
                    usize::try_from(slot).map_err(|_| Error::invalid("slot out of range"))?;
                Ok((slot, stacks.get(stack)?))
            })
            .collect::<Result<Vec<_>>>()?;
        open_menu(self, player.to_u128(), menu_type, title, items)
    }

    fn set_menu_slot(&mut self, player: Uuid, slot: u32, stack: Handle) -> Result<()> {
        let stack = self.1.item_stacks.get(stack)?;
        set_menu_stack(self, player.to_u128(), slot, stack)
    }

    fn close_menu(&mut self, player: Uuid) -> Result<()> {
        close_menu(self, player.to_u128())
    }
}

impl InventoriesRead for LevelView<'_> {
    fn slot(&self, holder: Uuid, slot: &str) -> Result<Handle> {
        slot_handle(self.stacks, self, holder, slot)
    }

    fn menu_slot(&self, player: Uuid, slot: u32) -> Result<Handle> {
        menu_handle(self.stacks, self, player, slot)
    }
}

impl InventoriesWrite for LevelView<'_> {}
