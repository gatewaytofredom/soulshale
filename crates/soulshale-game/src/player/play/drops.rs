//! Dropping block resources and thrown items into the level.

use super::{Actor, PlayContext};
use crate::inventory::Drop;
use crate::item::ItemStack;
use crate::loot::BlockLootContext;
use crate::player::world::PlayLevel;
use soulshale_base::math::{cos, floor, sin};
use soulshale_base::{BlockPos, Vec3};
use soulshale_data::block::BlockState;

/// The world's random source as the enchantment effects draw from it.
impl crate::enchant::FloatRandom for LevelRandom<'_> {
    fn next_float(&mut self) -> f32 {
        self.0.random_float()
    }
    fn next_gaussian(&mut self) -> f64 {
        self.0.random_gaussian()
    }
}

/// `Block.dropResources` + `popResource`: loot table drops as item entities.
pub(super) fn drop_resources(
    ctx: &mut PlayContext<'_>,
    state: BlockState,
    pos: BlockPos,
    tool: &ItemStack,
    entity: Option<&crate::level::BlockEntity>,
    kept: Option<&soulshale_nbt::Compound>,
) {
    let mut stacks = Vec::new();
    {
        let data = ctx.data;
        let enchantment_level = |name: &str| data.enchantment_level(tool, name);
        let item_in_tag = |item: u16, tag: &str| data.item_in_tag(item, tag);
        let components = |id: u16| {
            entity.and_then(|e| crate::level::block_entity::collect_component_with(e, kept, id))
        };
        let block_entity_nbt =
            || entity.map(|e| crate::level::block_entity::save_full(e, kept, state, pos));
        let breaker = ctx.actor.entity;
        let loot = BlockLootContext {
            state,
            tool,
            enchantment_level: &enchantment_level,
            item_in_tag: &item_in_tag,
            explosion_radius: None,
            this_present: true,
            entity: None,
            block_entity: Some(&components),
            this_entity: breaker,
            origin: Some(soulshale_base::Vec3::new(
                f64::from(pos.x) + 0.5,
                f64::from(pos.y) + 0.5,
                f64::from(pos.z) + 0.5,
            )),
            block_entity_nbt: Some(&block_entity_nbt),
            world: None,
        };
        // `LootContext.Builder.create`: the table's random sequence, else the level random;
        // with the level, `location_check` sees the blocks around.
        if let Some(level) = ctx.level.level_mut() {
            let mut random = level.lend_random();
            {
                let world = crate::loot::LevelLootWorld::of(level, &level.entities, breaker);
                let loot = BlockLootContext {
                    world: world.as_ref().map(crate::loot::LevelLootWorld::as_dyn),
                    ..loot
                };
                data.loot
                    .roll_block(level, pos, &loot, &mut random, &mut stacks);
            }
            level.restore_random(random);
        } else {
            match (
                data.loot.block_sequence(state),
                ctx.level.random_sequences(),
            ) {
                (Some(key), Some(sequences)) => {
                    let mut sequences = sequences
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    data.loot
                        .block_drops(&loot, sequences.get(key), &mut stacks);
                }
                _ => {
                    let mut rng = LevelRandom(&mut *ctx.level);
                    data.loot.block_drops(&loot, &mut rng, &mut stacks);
                }
            }
        }
    }
    if ctx.hooks.wants(soulshale_abi::event::BLOCK_DROP) {
        let xp = ctx.level.level_mut().map_or(0, |level| {
            crate::block::break_hooks::break_experience(level, state, tool)
        });
        let Some(xp) = crate::block::drops::block_drop_event(
            ctx.hooks,
            ctx.actor.uuid,
            pos,
            state,
            &mut stacks,
            xp,
        ) else {
            return;
        };
        for stack in stacks {
            pop_resource(ctx.level, pos, stack);
        }
        if let Some(level) = ctx.level.level_mut() {
            crate::block::break_hooks::spawn_after_break_with(level, state, pos, tool, xp);
        }
        return;
    }
    for stack in stacks {
        pop_resource(ctx.level, pos, stack);
    }
    if let Some(level) = ctx.level.level_mut() {
        crate::block::break_hooks::spawn_after_break(level, state, pos, tool, true);
    }
}

/// The world's random source for loot rolls.
pub(super) struct LevelRandom<'a>(pub(super) &'a mut dyn PlayLevel);

impl crate::loot::LootRandom for LevelRandom<'_> {
    fn next_int(&mut self, bound: i32) -> i32 {
        self.0.random_int(bound.max(1))
    }

    fn next_float(&mut self) -> f32 {
        self.0.random_float()
    }
}

/// `Block.popResource`.
pub fn pop_resource(level: &mut dyn PlayLevel, pos: BlockPos, stack: ItemStack) {
    if let Some(level) = level.level_mut() {
        crate::block::drops::pop_resource(level, pos, stack);
        return;
    }
    if stack.is_empty() {
        return;
    }
    let half_height = 0.125;
    let offset = |level: &mut dyn PlayLevel| level.random_double() * 0.5 - 0.25;
    let x = f64::from(pos.x) + 0.5 + offset(level);
    let y = f64::from(pos.y) + 0.5 + offset(level) - half_height;
    let z = f64::from(pos.z) + 0.5 + offset(level);
    let velocity = Vec3::new(
        level.random_double() * 0.2 - 0.1,
        0.2,
        level.random_double() * 0.2 - 0.1,
    );
    level.spawn_item(Vec3::new(x, y, z), stack, velocity, 10, None);
}

/// `LivingEntity.createItemStackToDrop(stack, false, thrown)`: a stack thrown from the eye
/// position in look direction.
///
/// `own_random` is the player's own random (`Survival::own_random`).
pub fn throw_item(level: &mut dyn PlayLevel, actor: &Actor, drop: Drop, own_random: &mut i64) {
    if drop.stack.is_empty() {
        return;
    }
    let (from, velocity) = throw_motion(
        actor.pos,
        actor.eye_height,
        actor.y_rot,
        actor.x_rot,
        own_random,
    );
    let thrower = drop.thrown.then_some(actor.uuid);
    level.spawn_item(from, drop.stack, velocity, 40, thrower);
}

/// `createItemStackToDrop(stack, false, _)`'s start position and motion for a player at `pos`
/// with eye height `eye_height` looking at `y_rot`/`x_rot`; draws from `own_random`.
pub fn throw_motion(
    pos: Vec3,
    eye_height: f64,
    y_rot: f32,
    x_rot: f32,
    own_random: &mut i64,
) -> (Vec3, Vec3) {
    let y = pos.y + eye_height - f64::from(0.3_f32);
    let deg = std::f64::consts::PI / 180.0;
    let sin_x = sin(f64::from(x_rot) * deg);
    let cos_x = cos(f64::from(x_rot) * deg);
    let sin_y = sin(f64::from(y_rot) * deg);
    let cos_y = cos(f64::from(y_rot) * deg);
    // The player's own random, not the level's.
    let mut r = soulshale_base::random::LegacyRandom::from_state(*own_random);
    let (dir, pow2, spread) = {
        use soulshale_base::RandomSource;
        let dir = r.next_float() * std::f32::consts::TAU;
        let pow2 = 0.02 * r.next_float();
        let spread = r.next_float() - r.next_float();
        (dir, pow2, spread)
    };
    *own_random = r.state();
    let velocity = Vec3::new(
        f64::from(-sin_y * cos_x * 0.3) + f64::from(dir).cos() * f64::from(pow2),
        f64::from(-sin_x * 0.3 + 0.1 + spread * 0.1),
        f64::from(cos_y * cos_x * 0.3) + f64::from(dir).sin() * f64::from(pow2),
    );
    (Vec3::new(pos.x, y, pos.z), velocity)
}

/// `floor` of a position.
pub fn block_pos_of(v: Vec3) -> BlockPos {
    BlockPos::new(floor(v.x), floor(v.y), floor(v.z))
}
