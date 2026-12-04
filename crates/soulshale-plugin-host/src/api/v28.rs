//! The host functions added with ABI 1.28 for anti-cheat plugins: collision queries with the
//! server's own physics, a player's movement state, client facts, and transactions (a `ping`
//! the client answers, with its round trip).

use soulshale_abi::{self as abi, Status, status};

use super::worlds::{on_v2_world, v1_status, v1_write};
use super::{on_world, with, write, write_str};
use crate::packets::Transactions;
use crate::v2;

/// `collision_boxes` (ABI 1.28).
pub(crate) unsafe extern "C" fn collision_boxes(
    raw: *mut abi::Context,
    world: u32,
    query: abi::Aabb,
    flags: u32,
    out: *mut abi::Aabb,
    cap: usize,
    count: *mut usize,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        if count.is_null() || (out.is_null() && cap > 0) {
            return status::INVALID_ARGUMENT;
        }
        let mut found = 0;
        let listed = v2::WorldsRead::collision_boxes(w, h, query, flags, &mut |b| {
            if found < cap {
                // SAFETY: the plugin passes room for `cap` records.
                unsafe { out.add(found).write(*b) };
            }
            found += 1;
        });
        match listed {
            Ok(()) => write(count, found),
            Err(e) => v1_status(&e),
        }
    })
}

/// `box_check` (ABI 1.28).
pub(crate) unsafe extern "C" fn box_check(
    raw: *mut abi::Context,
    world: u32,
    query: abi::Aabb,
    flags: u32,
    out: *mut u32,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        v1_write(out, v2::WorldsRead::box_check(w, h, query, flags))
    })
}

/// `collide_move` (ABI 1.28).
pub(crate) unsafe extern "C" fn collide_move(
    raw: *mut abi::Context,
    world: u32,
    query: *const abi::MoveQuery,
    out: *mut abi::MoveResult,
) -> Status {
    on_v2_world(raw, world, |w, h| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(q) = (unsafe { query.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        if (q.size as usize) < size_of::<abi::MoveQuery>() {
            return status::INVALID_ARGUMENT;
        }
        let query = abi::v2::worlds::MoveQuery {
            size: v2::table_size::<abi::v2::worlds::MoveQuery>(),
            flags: q.flags,
            bounds: q.bounds,
            movement: q.movement,
            step_height: q.step_height,
        };
        let moved = v2::WorldsRead::collide_move(w, h, &query).map(|m| abi::MoveResult {
            size: abi::size_of::<abi::MoveResult>(),
            flags: m.flags,
            movement: m.movement,
        });
        v1_write(out, moved)
    })
}

/// `player_state` (ABI 1.28).
pub(crate) unsafe extern "C" fn player_state(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    out: *mut abi::PlayerState,
) -> Status {
    on_world(raw, world, |w| match w.player_state(player.to_u128()) {
        Ok(state) => write(
            out,
            abi::PlayerState {
                size: abi::size_of::<abi::PlayerState>(),
                ..state
            },
        ),
        Err(s) => s,
    })
}

/// `client_info` (ABI 1.28).
pub(crate) unsafe extern "C" fn client_info(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::ClientInfo,
    version: *mut abi::StrBuf,
    brand: *mut abi::StrBuf,
) -> Status {
    with(id, |inner, _| {
        let Some(server) = inner.server() else {
            return status::WRONG_PHASE;
        };
        let Some(facts) = server.client_info(player.to_u128()) else {
            return status::NOT_FOUND;
        };
        for (buf, text) in [(version, &facts.version), (brand, &facts.brand)] {
            if !buf.is_null() {
                let s = write_str(buf, text);
                if s != status::OK {
                    return s;
                }
            }
        }
        write(
            out,
            abi::ClientInfo {
                size: abi::size_of::<abi::ClientInfo>(),
                edition: facts.edition,
                protocol: facts.protocol,
                flags: facts.flags,
                input_mode: facts.input_mode,
                device_os: facts.device_os,
            },
        )
    })
}

/// `transaction_subscribe` (ABI 1.28).
pub(crate) unsafe extern "C" fn transaction_subscribe(
    id: abi::PluginId,
    spec: *const abi::TransactionSpec,
    out: *mut u64,
) -> Status {
    // SAFETY: the plugin passes a valid spec or null.
    let Some(spec) = (unsafe { spec.as_ref() }) else {
        return status::INVALID_ARGUMENT;
    };
    let result = if (spec.size as usize) < size_of::<abi::TransactionSpec>() || out.is_null() {
        status::INVALID_ARGUMENT
    } else {
        with(id, |inner, plugin| {
            match inner.packets.add_transactions(plugin, spec) {
                Ok(handle) => write(out, handle),
                Err(s) => s,
            }
        })
    };
    if result != status::OK
        && let Some(drop) = spec.drop
    {
        // SAFETY: the plugin's drop function for its own user data, which no handler took.
        unsafe { drop(spec.user) };
    }
    result
}

/// `transaction_unsubscribe` (ABI 1.28).
pub(crate) unsafe extern "C" fn transaction_unsubscribe(id: abi::PluginId, handle: u64) -> Status {
    with(id, |inner, plugin| {
        inner
            .packets
            .remove_transactions(plugin.local, Some(handle))
    })
}

/// `transaction_send` (ABI 1.28).
pub(crate) unsafe extern "C" fn transaction_send(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut i32,
) -> Status {
    with(id, |inner, plugin| {
        if out.is_null() {
            return status::INVALID_ARGUMENT;
        }
        let Some(server) = inner.server() else {
            return status::WRONG_PHASE;
        };
        let player = player.to_u128();
        let transactions = &inner.packets.transactions;
        let Some(tx) = transactions.open(plugin.local, player) else {
            return status::WRONG_PHASE;
        };
        if !server.send_packet(player, Transactions::body(tx), false) {
            transactions.cancel(player, tx);
            return status::NOT_FOUND;
        }
        write(out, tx)
    })
}
