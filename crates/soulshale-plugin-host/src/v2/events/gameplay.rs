//! The typed records of the gameplay events of ABI 2 only (`soulshale.events` 2.3) that the
//! server fires as a [`GameEvent`] named by its ABI 2 kind. The fields:
//! - `ENTITY_EXHAUSTION`: `entity` the player, `cause` the reason, `amount` the exhaustion (in
//!   and out).
//! - `ITEM_DAMAGE`: `entity`, `item`, `value` the damage (in and out), `extra` the damage
//!   before Unbreaking.
//! - `ITEM_BREAK`: `entity`, `item`.
//! - `PLAYER_ITEM_MEND`: `entity` the player, `item`, `cause` the equipment slot, `other` the
//!   orb, `value` the repair (in and out), `extra` the experience.
//! - `PLAYER_LEVEL_CHANGE`: `entity` the player, `value` the old level, `extra` the new one.
//! - `ENTITY_TOGGLE`: `entity`, `cause` the toggle, `flags` 1 when it starts.
//! - `ITEM_DESPAWN`: `entity`.
//! - `ENTITY_MERGE`: `entity` the one that goes, `other` the one that stays.
//! - `PRE_CREATURE_SPAWN`: `entity_type` the mob's type, `to` where, `cause` the spawn reason,
//!   `pos` the spawner, `flags` abort (in and out).

use soulshale_abi::v2::events::{self as e2, event};
use soulshale_abi::v2::{BlockPos, Uuid};

use super::convert::Conv;
use crate::events::GameEvent;
use crate::events::bus::{Handlers, record};

fn u(id: u128) -> Uuid {
    Uuid::from_u128(id)
}

fn int(v: i64) -> i32 {
    i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX })
}

/// Builds the record of a gameplay event of ABI 2 only, runs `h` on it and takes back the
/// handlers' changes.
pub(crate) fn fire(e: &mut GameEvent<'_>, c: &mut bool, conv: &mut Conv, h: Handlers<'_>) {
    let (entity, kind) = (u(e.entity), Conv::key(e.entity_type));
    match e.kind {
        event::ENTITY_EXHAUSTION => {
            #[allow(clippy::cast_possible_truncation, reason = "exhaustion is f32")]
            let amount = e.amount as f32;
            let r = record!(
                h,
                c,
                event::ENTITY_EXHAUSTION,
                e2::ExhaustionEvent {
                    player: entity,
                    reason: e.cause,
                    amount
                }
            );
            e.amount = f64::from(r.amount);
        }
        event::ITEM_DAMAGE => {
            let item = conv.item(e.item);
            let r = record!(
                h,
                c,
                event::ITEM_DAMAGE,
                e2::ItemDamageEvent {
                    entity,
                    kind,
                    item,
                    damage: int(e.value),
                    original: int(e.extra)
                }
            );
            e.value = i64::from(r.damage);
        }
        event::ITEM_BREAK => {
            let item = conv.item(e.item);
            record!(
                h,
                c,
                event::ITEM_BREAK,
                e2::EntityItemEvent { entity, kind, item }
            );
        }
        event::PLAYER_ITEM_MEND => {
            let item = conv.item(e.item);
            let r = record!(
                h,
                c,
                event::PLAYER_ITEM_MEND,
                e2::ItemMendEvent {
                    player: entity,
                    item,
                    slot: e.cause,
                    orb: u(e.other),
                    repair: int(e.value),
                    experience: int(e.extra)
                }
            );
            e.value = i64::from(r.repair);
        }
        event::PLAYER_LEVEL_CHANGE => {
            record!(
                h,
                c,
                event::PLAYER_LEVEL_CHANGE,
                e2::LevelChangeEvent {
                    player: entity,
                    old_level: int(e.value),
                    new_level: int(e.extra)
                }
            );
        }
        _ => more(e, c, conv, h),
    }
}

fn more(e: &mut GameEvent<'_>, c: &mut bool, conv: &mut Conv, h: Handlers<'_>) {
    let (entity, kind) = (u(e.entity), Conv::key(e.entity_type));
    match e.kind {
        event::ENTITY_TOGGLE => {
            record!(
                h,
                c,
                event::ENTITY_TOGGLE,
                e2::EntityToggleEvent {
                    entity,
                    kind,
                    toggle: e.cause,
                    on: e.flags & 1
                }
            );
        }
        event::ITEM_DESPAWN => {
            record!(h, c, event::ITEM_DESPAWN, e2::EntityEvent { entity, kind });
        }
        event::ENTITY_MERGE => {
            record!(
                h,
                c,
                event::ENTITY_MERGE,
                e2::MergeEvent {
                    entity,
                    kind,
                    target: u(e.other)
                }
            );
        }
        event::PRE_CREATURE_SPAWN => {
            let at = conv.location(e.to);
            let spawner = BlockPos {
                x: e.pos[0],
                y: e.pos[1],
                z: e.pos[2],
            };
            let r = record!(
                h,
                c,
                event::PRE_CREATURE_SPAWN,
                e2::PreSpawnEvent {
                    kind,
                    at,
                    reason: e.cause,
                    spawner,
                    abort: e.flags & 1
                }
            );
            e.flags = r.abort & 1;
        }
        _ => {}
    }
}
