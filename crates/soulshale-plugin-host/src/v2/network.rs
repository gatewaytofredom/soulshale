//! `soulshale.network`: the host side of [`soulshale_abi::v2::network`].

#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the types of the definition"
)]
use soulshale_abi::v2::network::*;
#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the definition's types"
)]
use soulshale_abi::v2::{
    Aabb, BlockBox, BlockPos, BlockState, Bool, Bytes, Ctx, DataValue, Each, In, InOut, ItemStack,
    Items, ItemsMut, Key, Location, Opt, Owner, PluginId, Ptr, Str, Text, Uuid, Value, Vec3,
    WorldHandle,
};

soulshale_abi::soulshale_network!(crate::v2::generate::host_interface {
    global NetworkGlobal, read NetworkRead, write NetworkWrite, host NetworkHost;
});

use std::mem::offset_of;
use std::sync::PoisonError;

use soulshale_abi::{self as v1, v2::status};

use crate::packets::Transactions;
use crate::v2::{Error, HostCall, Result};
use crate::{Inner, Plugin};

// The packet and transaction records of ABI 2 have the layout of their ABI 1 versions: the host
// fills one record type for listeners of both.
macro_rules! same_layout {
    ($a:ty, $b:ty, $($field:ident),+) => {
        const _: () = {
            assert!(size_of::<$a>() == size_of::<$b>() && align_of::<$a>() == align_of::<$b>());
            $( assert!(offset_of!($a, $field) == offset_of!($b, $field)); )+
        };
    };
}

same_layout!(
    PacketSpec,
    v1::PacketSpec,
    size,
    direction,
    state,
    id,
    priority,
    flags,
    run,
    drop,
    user
);
same_layout!(
    PacketEvent,
    v1::PacketEvent,
    size,
    direction,
    state,
    id,
    cancelled,
    flags,
    protocol,
    connection,
    player,
    body,
    out,
    address
);
same_layout!(
    PacketOut,
    v1::PacketOut,
    size,
    state,
    set,
    insert,
    transaction
);
same_layout!(TransactionSpec, v1::TransactionSpec, size, run, drop, user);
same_layout!(
    TransactionEvent,
    v1::TransactionEvent,
    size,
    id,
    connection,
    player,
    round_trip
);

/// The ABI 1 record of a listener spec (same layout, checked above).
fn packet_spec(spec: &PacketSpec) -> v1::PacketSpec {
    v1::PacketSpec {
        size: v1::size_of::<v1::PacketSpec>(),
        direction: spec.direction,
        state: spec.state,
        id: spec.id,
        priority: spec.priority,
        flags: spec.flags,
        // SAFETY: the functions differ only in the record types they point to, whose layouts
        // are the same (checked above).
        run: unsafe { std::mem::transmute::<PacketFn, v1::PacketFn>(spec.run) },
        drop: spec.drop,
        user: spec.user,
    }
}

/// The ABI 1 record of a transaction handler spec (same layout, checked above).
fn transaction_spec(spec: &TransactionSpec) -> v1::TransactionSpec {
    v1::TransactionSpec {
        size: v1::size_of::<v1::TransactionSpec>(),
        // SAFETY: as in `packet_spec`.
        run: unsafe { std::mem::transmute::<TransactionFn, v1::TransactionFn>(spec.run) },
        drop: spec.drop,
        user: spec.user,
    }
}

/// Frees a spec's user data the host did not take.
fn drop_user(drop: Option<soulshale_abi::v2::DropFn>, user: *mut std::ffi::c_void) {
    if let Some(drop) = drop {
        // SAFETY: the plugin's drop function for its own user data, which nobody took.
        unsafe { drop(user) };
    }
}

/// Whether `channel` is a valid plugin channel (`namespace:path`).
pub(crate) fn valid_channel(channel: &str) -> bool {
    let valid = |s: &str, extra: &[u8]| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"_-.".contains(&b)
                    || extra.contains(&b)
            })
    };
    channel.len() <= 256
        && channel
            .split_once(':')
            .is_some_and(|(ns, path)| valid(ns, b"") && valid(path, b"/"))
}

impl Inner {
    /// Registers a plugin channel of `plugin` (any phase).
    pub(crate) fn register_channel(&self, plugin: &Plugin, channel: &str) -> Result<()> {
        if !valid_channel(channel) {
            return Err(Error::invalid(format!("{channel:?} is no channel name")));
        }
        let mut channels = self
            .channels
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let mine = channels.iter().filter(|(p, _)| *p == plugin.local).count();
        if mine >= network_limits::MAX_CHANNELS as usize {
            return Err(Error::new(status::INVALID_ARGUMENT, "too many channels"));
        }
        if !channels
            .iter()
            .any(|(p, c)| *p == plugin.local && c == channel)
        {
            channels.push((plugin.local, channel.to_owned()));
        }
        Ok(())
    }

    /// Opens a transaction of `plugin` with a player and sends its ping; its id.
    pub(crate) fn send_transaction(&self, plugin: &Plugin, player: u128) -> Result<i32> {
        let server = self.server().ok_or_else(Error::wrong_phase)?;
        let transactions = &self.packets.transactions;
        let tx = transactions
            .open(plugin.local, player)
            .ok_or_else(|| Error::new(status::WRONG_PHASE, "no open transactions here"))?;
        let sent = <dyn crate::v2::Server as NetworkGlobal>::send(
            server.api(),
            &crate::v2::Caller::new(plugin),
            Uuid::from_u128(player),
            &Transactions::body(tx),
            0,
        );
        if let Err(e) = sent {
            transactions.cancel(player, tx);
            return Err(e);
        }
        Ok(tx)
    }
}

impl NetworkHost for HostCall<'_> {
    fn subscribe(&self, spec: &PacketSpec) -> Result<u64> {
        let added = if (spec.size as usize) < size_of::<PacketSpec>() {
            Err(Error::invalid("the packet spec is too small"))
        } else {
            self.inner
                .packets
                .add(self.plugin, &packet_spec(spec))
                .map_err(Error::from)
        };
        if added.is_err() {
            drop_user(spec.drop, spec.user);
        }
        added
    }

    fn unsubscribe(&self, listener: u64) -> Result<()> {
        match self.inner.packets.remove(self.plugin.local, Some(listener)) {
            status::OK => Ok(()),
            s => Err(Error::code(s)),
        }
    }

    fn packet_id(&self, state: u32, direction: u32, name: &str) -> Result<i32> {
        crate::packets::id_of(direction, state, name).map_err(Error::from)
    }

    fn packet_name(&self, state: u32, direction: u32, id: i32) -> Result<String> {
        crate::packets::name_of(direction, state, id)
            .map(str::to_owned)
            .map_err(Error::from)
    }

    fn protocol_version(&self) -> Result<i32> {
        Ok(soulshale_protocol::PROTOCOL_VERSION)
    }

    fn register_channel(&self, channel: &str) -> Result<()> {
        self.inner.register_channel(self.plugin, channel)
    }

    fn subscribe_transactions(&self, spec: &TransactionSpec) -> Result<u64> {
        let added = if (spec.size as usize) < size_of::<TransactionSpec>() {
            Err(Error::invalid("the transaction spec is too small"))
        } else {
            self.inner
                .packets
                .add_transactions(self.plugin, &transaction_spec(spec))
                .map_err(Error::from)
        };
        if added.is_err() {
            drop_user(spec.drop, spec.user);
        }
        added
    }

    fn unsubscribe_transactions(&self, handler: u64) -> Result<()> {
        match self
            .inner
            .packets
            .remove_transactions(self.plugin.local, Some(handler))
        {
            status::OK => Ok(()),
            s => Err(Error::code(s)),
        }
    }

    fn send_transaction(&self, player: Uuid) -> Result<i32> {
        self.inner.send_transaction(self.plugin, player.to_u128())
    }
}
