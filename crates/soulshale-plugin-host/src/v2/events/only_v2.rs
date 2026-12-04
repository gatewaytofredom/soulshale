//! The typed records of the built-in events of ABI 2 only that the server fires as a
//! [`GameEvent`] named by its ABI 2 kind: which field of the generic record goes where, and
//! which changes of the handlers go back.

use std::fmt::Write as _;

use soulshale_abi::v2::events::{self as e2, event};
use soulshale_abi::v2::{BlockPos, Items, ItemsMut, Uuid};

use super::convert::Conv;
use crate::events::bus::{Handlers, record};
use crate::events::{GameEvent, NewText, TextSlot};

fn u(id: u128) -> Uuid {
    Uuid::from_u128(id)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "health, seconds and forces are f32 in Vanilla"
)]
fn f32_of(v: f64) -> f32 {
    v as f32
}

fn block_pos([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos { x, y, z }
}

/// Builds the ABI 2 record of `e.kind` (an event of ABI 2 only), runs `h` on it and takes back
/// the handlers' changes.
pub(crate) fn fire(
    e: &mut GameEvent<'_>,
    text: &mut TextSlot,
    c: &mut bool,
    conv: &mut Conv,
    h: Handlers<'_>,
) {
    let entity = u(e.entity);
    match e.kind {
        event::PLAYER_FOOD_LEVEL_CHANGE => {
            let item = conv.item(e.item);
            let r = record!(
                h,
                c,
                event::PLAYER_FOOD_LEVEL_CHANGE,
                e2::FoodLevelEvent {
                    player: entity,
                    food_level: i32::try_from(e.value).unwrap_or(0),
                    item
                }
            );
            e.value = i64::from(r.food_level);
        }
        event::ENTITY_REGAIN_HEALTH => {
            let r = record!(
                h,
                c,
                event::ENTITY_REGAIN_HEALTH,
                e2::RegainHealthEvent {
                    entity,
                    kind: Conv::key(e.entity_type),
                    amount: f32_of(e.amount),
                    reason: e.cause
                }
            );
            e.amount = f64::from(r.amount);
        }
        event::ENTITY_COMBUST => {
            let r = record!(
                h,
                c,
                event::ENTITY_COMBUST,
                e2::CombustEvent {
                    entity,
                    kind: Conv::key(e.entity_type),
                    seconds: f32_of(e.amount),
                    cause: e.cause,
                    combuster: u(e.other),
                    pos: block_pos(e.pos)
                }
            );
            e.amount = f64::from(r.seconds);
        }
        event::ENTITY_SHOOT_BOW => {
            let (bow, consumable) = (conv.item(e.item), conv.item(e.other_item));
            record!(
                h,
                c,
                event::ENTITY_SHOOT_BOW,
                e2::ShootBowEvent {
                    shooter: entity,
                    kind: Conv::key(e.entity_type),
                    bow,
                    consumable,
                    projectile: u(e.other),
                    projectile_kind: Conv::key(e.other_type),
                    hand: e.cause,
                    force: f32_of(e.amount)
                }
            );
        }
        event::ENTITY_CHANGE_BLOCK => {
            let (world, state) = (conv.world(e.world), conv.state(e.state));
            record!(
                h,
                c,
                event::ENTITY_CHANGE_BLOCK,
                e2::ChangeBlockEvent {
                    world,
                    entity,
                    kind: Conv::key(e.entity_type),
                    pos: block_pos(e.pos),
                    state
                }
            );
        }
        event::POTION_SPLASH => potion_splash(e, text, c, h),
        _ => {}
    }
}

/// `POTION_SPLASH`: the entities in reach and their intensities from `uuid=intensity;...`
/// (UUIDs as 32 hex digits); changed intensities go back in the same form.
fn potion_splash(e: &GameEvent<'_>, text: &mut TextSlot, c: &mut bool, h: Handlers<'_>) {
    let (entities, mut intensities) = affected(e.text);
    let before = intensities.clone();
    record!(
        h,
        c,
        event::POTION_SPLASH,
        e2::PotionSplashEvent {
            potion: u(e.entity),
            shooter: u(e.other),
            entities: Items::new(&entities),
            intensities: ItemsMut {
                ptr: intensities.as_mut_ptr(),
                len: intensities.len()
            },
        }
    );
    if intensities != before {
        let mut out = String::new();
        for (id, i) in entities.iter().zip(&intensities) {
            if !out.is_empty() {
                out.push(';');
            }
            let _ = write!(out, "{:032x}={i}", id.to_u128());
        }
        text.set(NewText::Plain(out));
    }
}

/// The entities and intensities of `uuid=intensity;...`; malformed entries are skipped.
fn affected(text: &str) -> (Vec<Uuid>, Vec<f64>) {
    text.split(';')
        .filter_map(|entry| {
            let (id, intensity) = entry.split_once('=')?;
            let id = u128::from_str_radix(id.trim(), 16).ok()?;
            Some((u(id), intensity.trim().parse::<f64>().ok()?))
        })
        .unzip()
}
