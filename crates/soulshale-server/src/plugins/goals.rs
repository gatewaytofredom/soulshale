//! Mob targets, navigation and plugin goals of the world a plugin call runs on.

#![allow(
    clippy::cast_possible_truncation,
    reason = "Vanilla's numeric casts: `as` truncates, saturates and rounds like Java's primitive conversions"
)]

use super::ReadWorld;
use soulshale_abi::{self as abi, event, status};
use soulshale_game::entities::Entities;
use soulshale_game::hooks::{GoalAction, GoalMob, PluginGoal as GamePluginGoal};
use soulshale_game::mob::goals::plugin;
use soulshale_game::mob::{Family, Kind, Tick};
use soulshale_plugin_host::PluginGoal;
use soulshale_world::entity::EntityId;

use super::PluginWorld;
use super::player_props::{any_entity, position};
use crate::survival::WorldSurvival;

type Result<T> = std::result::Result<T, i32>;

/// The longest custom name (its network NBT) a plugin may set: what a name reads back with.

fn mob_id(entities: &Entities, uuid: u128) -> Result<EntityId> {
    let id = any_entity(entities, uuid)?;
    if entities.mob(id).is_some() {
        Ok(id)
    } else {
        Err(status::INVALID_ARGUMENT)
    }
}

/// `Mob.getTarget` (the attack target memory of brain mobs).
pub(super) fn mob_target(w: &impl ReadWorld, mob: u128) -> Result<Option<u128>> {
    let entities = w.entities()?;
    let id = mob_id(entities, mob)?;
    Ok(plugin::target_of(entities.mob(id))
        .and_then(|t| entities.store.get(t))
        .map(|e| e.uuid()))
}

/// `Mob.setTarget` with the target event (reason `PLUGIN`): `INVALID_ARGUMENT` for a target
/// it cannot attack (`asValidTarget`), `ERROR` when a plugin cancelled it.
pub(super) fn set_mob_target(
    w: &mut PluginWorld<'_>,
    mob: u128,
    target: Option<u128>,
) -> Result<()> {
    let level = w.0.level_mut();
    let id = mob_id(&level.entities, mob)?;
    let target = match target {
        None => None,
        Some(uuid) => {
            let t = any_entity(&level.entities, uuid)?;
            if !plugin::valid_target(&level.entities, id, t) {
                return Err(status::INVALID_ARGUMENT);
            }
            Some(t)
        }
    };
    if plugin::target_of(level.entities.mob(id)) == target {
        return Ok(());
    }
    let hooks = level.hooks_for(event::ENTITY_TARGET);
    if plugin::change_target(
        hooks.as_deref(),
        &mut level.entities,
        id,
        target,
        abi::target_reason::PLUGIN,
    ) {
        Ok(())
    } else {
        Err(status::ERROR)
    }
}

/// `PathNavigation.moveTo(x, y, z, speed)` of the mob's own navigation; a speed of 0 or less
/// stops it (`navigation.stop()`). `NOT_FOUND` when it finds no path.
pub(super) fn navigate(w: &mut PluginWorld<'_>, mob: u128, to: [f64; 3], speed: f64) -> Result<()> {
    let pos = position(to)?;
    let id = mob_id(w.0.entities(), mob)?;
    if speed <= 0.0 {
        if let Some(m) = w.0.entities_mut().mob_mut(id) {
            m.nav.stop();
        }
        return Ok(());
    }
    let dimension = w.0.dimension().to_owned();
    let found =
        WorldSurvival::with_entities(w.0.level_mut(), w.1, &dimension, |level, ents, env, cx| {
            // A plugin's `moveTo` finds its path at once: no per-tick node budget applies.
            cx.path_budget = u64::MAX;
            let mut t = Tick {
                level,
                ents,
                env,
                cx,
                id,
            };
            t.exists() && soulshale_game::mob::nav::move_to_pos(&mut t, pos, speed)
        });
    if found {
        Ok(())
    } else {
        Err(status::NOT_FOUND)
    }
}

/// A plugin's goal as the game's goal selector runs it, with the world it belongs to.
#[derive(Debug)]
struct GoalAdapter {
    goal: PluginGoal,
    world: soulshale_abi::v2::WorldHandle,
}

impl GoalAdapter {
    fn view(&self, m: &GoalMob) -> soulshale_abi::v2::ai::GoalMob {
        let vec = |p: [f64; 3]| abi::Vec3 {
            x: p[0],
            y: p[1],
            z: p[2],
        };
        soulshale_abi::v2::ai::GoalMob {
            size: abi::size_of::<soulshale_abi::v2::ai::GoalMob>(),
            mob: abi::Uuid::from_u128(m.mob),
            world: self.world,
            pos: vec(m.pos),
            yaw: m.yaw,
            pitch: m.pitch,
            health: m.health,
            on_ground: u32::from(m.on_ground),
            navigating: u32::from(m.navigating),
            target: abi::Uuid::from_u128(m.target),
            target_pos: vec(m.target_pos),
            game_time: m.game_time,
        }
    }
}

impl GamePluginGoal for GoalAdapter {
    fn priority(&self) -> i32 {
        self.goal.priority()
    }

    fn flags(&self) -> u32 {
        self.goal.flags()
    }

    fn is_target(&self) -> bool {
        self.goal.is_target()
    }

    fn can_use(&self, mob: &GoalMob) -> bool {
        self.goal.can_use(&self.view(mob))
    }

    fn can_continue(&self, mob: &GoalMob) -> bool {
        self.goal.can_continue(&self.view(mob))
    }

    fn start(&self, mob: &GoalMob) {
        self.goal.start(&self.view(mob));
    }

    fn stop(&self, mob: &GoalMob) {
        self.goal.stop(&self.view(mob));
    }

    fn tick(&self, mob: &GoalMob) -> GoalAction {
        let a = self.goal.tick(&self.view(mob));
        GoalAction {
            actions: a.actions,
            move_to: [a.move_to.x, a.move_to.y, a.move_to.z],
            speed: a.speed,
            look_at: [a.look_at.x, a.look_at.y, a.look_at.z],
            target: a.target.to_u128(),
        }
    }
}

/// Mobs whose AI runs no goal selector: armor stands and mannequins, the ender dragon.
fn runs_goals(kind: Kind) -> bool {
    kind.family() != Family::Decor && kind != Kind::EnderDragon
}

/// `GoalSelector.addGoal` of a plugin goal (after the mob's Vanilla goals): `UNSUPPORTED` for
/// a mob without a goal selector, `ERROR` when its selector is full.
pub(super) fn add_goal(w: &mut PluginWorld<'_>, mob: u128, goal: PluginGoal) -> Result<u64> {
    let world = soulshale_plugin_host::v2::Owned::handle(w);
    let entities = w.0.entities_mut();
    let id = mob_id(entities, mob)?;
    if !entities.mob(id).is_some_and(|m| runs_goals(m.kind)) {
        return Err(status::UNSUPPORTED);
    }
    plugin::add(entities, id, Box::new(GoalAdapter { goal, world })).ok_or(status::ERROR)
}

/// `GoalSelector.removeGoal` of a plugin goal: `NOT_FOUND` when the mob does not have it.
pub(super) fn remove_goal(w: &mut PluginWorld<'_>, mob: u128, goal: u64) -> Result<()> {
    let game_time = w.1.level.game_time();
    let level = w.0.level_mut();
    let id = mob_id(&level.entities, mob)?;
    if plugin::remove(level, id, goal, game_time) {
        Ok(())
    } else {
        Err(status::NOT_FOUND)
    }
}

/// `GoalSelector.removeAllGoals` of the mob's Vanilla goals (`goal_clear` bits), done with its
/// next AI tick. Brain mobs (villagers, piglins, ...) act through their brain, not goals:
/// `UNSUPPORTED`.
pub(super) fn clear_goals(w: &mut PluginWorld<'_>, mob: u128, which: u32) -> Result<()> {
    let entities = w.0.entities_mut();
    let id = mob_id(entities, mob)?;
    let m = entities.mob(id).ok_or(status::NOT_FOUND)?;
    if m.brain.is_some() || !runs_goals(m.kind) {
        return Err(status::UNSUPPORTED);
    }
    if plugin::request_clear(entities, id, which) {
        Ok(())
    } else {
        Err(status::NOT_FOUND)
    }
}
