//! Durability of the items in players' hands used on animals.

#[allow(clippy::wildcard_imports, reason = "moved out of the parent module")]
use super::*;

/// `hurtAndBreak(amount, player, hand)` of the stack in a hand: the `item_damage` effects
/// (Unbreaking) from the level random, and the break event of the hand when it breaks.
pub fn hurt_held(
    ents: &mut Entities,
    env: &mut Env<'_>,
    player: EntityId,
    hand: Hand,
    amount: i32,
) {
    let owner = crate::gameplay_events::ItemOwner::of(ents, env.hooks, env.hook_world, player);
    let n = crate::durability::change_by(
        &held(ents, player, hand),
        amount,
        infinite(ents, player),
        env.random,
        owner,
    );
    if n == 0 {
        return;
    }
    let i = hand_index(ents, player, hand);
    let Some(p) = ents.player_mut(player) else {
        return;
    };
    let crate::player::PlayerData {
        inventory,
        advancements,
        stats,
        ..
    } = p;
    let Some(s) = inventory.get_mut(i) else {
        return;
    };
    let d = item::damage(s) + n;
    let broke = crate::gameplay_events::apply_damage(owner, s, |s| {
        crate::advancements::view::apply_damage(Some(advancements), Some(stats), s, d)
    });
    if broke {
        let slot = match hand {
            Hand::MainHand => item::EquipmentSlot::MainHand,
            Hand::OffHand => item::EquipmentSlot::OffHand,
        };
        crate::durability::broken_in_env(ents, env, player, slot);
    }
}
