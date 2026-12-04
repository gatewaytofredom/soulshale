//! `soulshale.ai` for plugins (ABI 2): mobs' targets, navigation, attacks and plugin goals,
//! and NPCs. The logic lives in [`super::entity_api`] and [`super::npc_api`].

use soulshale_abi::v2::ai::{GoalSpec, NpcSpec, goal_clear};
use soulshale_abi::v2::{Uuid, Vec3, WorldHandle};
use soulshale_plugin_host::v2::{AiRead, AiWrite, Error, Result, keys};
use soulshale_plugin_host::{NpcSpawn, PluginGoal};

use super::entities::{str_of, valid_pos, vec3};
use super::{LevelView, PluginWorld, entity_api, npc_api};

/// The highest speed modifier of `navigate` and `move_to`.
const MAX_SPEED: f64 = 100.0;

/// The longest properties JSON of a player NPC (a skin's texture is about 1 KiB).
const MAX_PROPERTIES: usize = 1 << 16;

fn err(code: i32) -> Error {
    Error::code(code)
}

/// A player NPC's profile name: 1 to 16 characters without control characters.
fn check_profile_name(name: &str) -> Result<()> {
    if (1..=16).contains(&name.chars().count()) && !name.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(Error::invalid("a profile name has 1 to 16 characters"))
    }
}

fn check_properties(properties: &str) -> Result<()> {
    if properties.len() > MAX_PROPERTIES {
        return Err(Error::invalid("the profile properties are too long"));
    }
    Ok(())
}

fn check_move(to: Vec3, speed: f64) -> Result<[f64; 3]> {
    let to = vec3(to);
    if !valid_pos(to) || !speed.is_finite() || speed > MAX_SPEED {
        return Err(Error::invalid("the position or speed is out of range"));
    }
    Ok(to)
}

impl AiRead for PluginWorld<'_> {
    fn target(&self, mob: Uuid) -> Result<Uuid> {
        target(self, mob)
    }
}

impl AiRead for LevelView<'_> {
    fn target(&self, mob: Uuid) -> Result<Uuid> {
        target(self, mob)
    }
}

fn target(w: &impl super::ReadWorld, mob: Uuid) -> Result<Uuid> {
    entity_api::mob_target(w, mob.to_u128())
        .map_err(err)?
        .map(Uuid::from_u128)
        .ok_or_else(|| Error::not_found("the mob has no target"))
}

impl AiWrite for PluginWorld<'_> {
    fn set_target(&mut self, mob: Uuid, target: Uuid) -> Result<()> {
        let target = (target.to_u128() != 0).then(|| target.to_u128());
        entity_api::set_mob_target(self, mob.to_u128(), target).map_err(err)
    }

    fn navigate(&mut self, mob: Uuid, to: Vec3, speed: f64) -> Result<()> {
        let to = check_move(to, speed)?;
        entity_api::navigate(self, mob.to_u128(), to, speed).map_err(err)
    }

    fn move_to(&mut self, mob: Uuid, to: Vec3, speed: f64) -> Result<()> {
        let to = check_move(to, speed)?;
        if speed < 0.0 {
            return Err(Error::invalid("the speed is negative"));
        }
        npc_api::move_to(self, mob.to_u128(), to, speed).map_err(err)
    }

    fn attack(&mut self, mob: Uuid, target: Uuid) -> Result<bool> {
        if mob.to_u128() == target.to_u128() {
            return Err(Error::invalid("a mob cannot attack itself"));
        }
        npc_api::attack(self, mob.to_u128(), target.to_u128()).map_err(err)
    }

    fn add_goal(&mut self, mob: Uuid, goal: &GoalSpec) -> Result<u64> {
        let goal = PluginGoal::of_caller(goal)?;
        entity_api::add_goal(self, mob.to_u128(), goal).map_err(err)
    }

    fn remove_goal(&mut self, mob: Uuid, goal: u64) -> Result<()> {
        entity_api::remove_goal(self, mob.to_u128(), goal).map_err(err)
    }

    fn clear_goals(&mut self, mob: Uuid, which: u32) -> Result<()> {
        if which & !(goal_clear::GOALS | goal_clear::TARGETS) != 0 {
            return Err(Error::invalid("unknown goal_clear bits"));
        }
        entity_api::clear_goals(self, mob.to_u128(), which).map_err(err)
    }

    fn spawn_npc(&mut self, _world: WorldHandle, spec: &NpcSpec) -> Result<Uuid> {
        if (spec.size as usize) < size_of::<NpcSpec>() {
            return Err(Error::invalid("the NPC spec is too small"));
        }
        let kind = keys::require(spec.kind)?;
        // SAFETY: the plugin's strings are valid for the call.
        let (name, properties) = unsafe { (str_of(spec.name)?, str_of(spec.properties)?) };
        check_properties(properties)?;
        let pos = vec3(spec.pos);
        if !valid_pos(pos) || !spec.yaw.is_finite() || !spec.pitch.is_finite() {
            return Err(Error::invalid("the position or rotation is out of range"));
        }
        if kind == "minecraft:player" {
            check_profile_name(name)?;
        }
        let uuid = spec.uuid.to_u128();
        let npc = NpcSpawn {
            kind,
            pos,
            yaw: spec.yaw,
            pitch: spec.pitch,
            uuid: (uuid != 0).then_some(uuid),
            name,
            properties,
            flags: spec.flags,
        };
        npc_api::spawn_npc(self, &npc)
            .map(Uuid::from_u128)
            .map_err(err)
    }

    fn set_npc_profile(&mut self, npc: Uuid, name: &str, properties: &str) -> Result<()> {
        check_properties(properties)?;
        check_profile_name(name)?;
        npc_api::set_profile(self, npc.to_u128(), name, properties).map_err(err)
    }
}

/// A read-only view changes no AI.
impl AiWrite for LevelView<'_> {}
