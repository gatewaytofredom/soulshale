//! `soulshale.server` for plugins (ABI 2): tick statistics, the server list's message, messages
//! to everyone and the access lists, as `/op`, `/whitelist`, `/ban` and `/ban-ip` change them.

use soulshale_abi::v2::server::{AccessEntry, ServerStats, access_list};
use soulshale_abi::v2::{Uuid as AbiUuid, status};
use soulshale_plugin_host::Text;
use soulshale_plugin_host::v2::{Caller, Error, Result, ServerGlobal, record_str};
use soulshale_protocol::text::Component;

use super::{Services, component};
use crate::access::{Ban, IpBan, UserBan};
use crate::global::Global;
use crate::player_list::Uuid;

/// Whether a player (or address) is on an access list.
pub(super) fn access_get(global: &Global, list: u32, player: u128, name: &str) -> Result<bool> {
    let access = &global.access;
    match list {
        access_list::OPERATOR => Ok(access.op_level(player).is_some()),
        access_list::WHITELIST => Ok(access.is_whitelisted(player)),
        access_list::BAN => Ok(access.is_banned(player)),
        access_list::IP_BAN => Ok(access.is_ip_banned(name)),
        access_list::WHITELIST_ON => Ok(access.whitelist_enabled()),
        _ => Err(Error::invalid("unknown access list")),
    }
}

/// Adds an entry to an access list or removes it; whether the list changed.
pub(super) fn access_set(
    global: &Global,
    list: u32,
    player: u128,
    name: &str,
    add: bool,
    reason: &str,
) -> Result<bool> {
    let access = &global.access;
    let reason = (!reason.is_empty()).then(|| reason.to_owned());
    let changed = match (list, add) {
        (access_list::OPERATOR, true) => access.op(player, name),
        (access_list::OPERATOR, false) => access.deop(player),
        (access_list::WHITELIST, true) => access.whitelist_add(player, name),
        (access_list::WHITELIST, false) => access.whitelist_remove(player),
        (access_list::BAN, true) => {
            access.ban(UserBan {
                uuid: Uuid(player),
                name: name.to_owned(),
                ban: Ban::now("Server", reason),
            });
            if let Some((sink, _)) = global.players.connection(Uuid(player)) {
                sink.kick(Component::translatable(
                    "multiplayer.disconnect.banned",
                    vec![],
                ));
            }
            true
        }
        (access_list::BAN, false) => access.pardon(player),
        (access_list::IP_BAN, true) => {
            if name.parse::<std::net::IpAddr>().is_err() {
                return Err(Error::invalid("not an IP address"));
            }
            access.ban_ip(IpBan {
                ip: name.to_owned(),
                ban: Ban::now("Server", reason),
            });
            for p in global.players.snapshot().iter().filter(|p| p.ip == name) {
                p.sink.kick(Component::translatable(
                    "multiplayer.disconnect.ip_banned",
                    vec![],
                ));
            }
            true
        }
        (access_list::IP_BAN, false) => access.pardon_ip(name),
        (access_list::WHITELIST_ON, on) => {
            let changed = access.whitelist_enabled() != on;
            access.set_whitelist_enabled(on);
            changed
        }
        _ => return Err(Error::invalid("unknown access list")),
    };
    if list == access_list::OPERATOR && changed {
        crate::commands::permissions_changed(global, player);
    }
    let unlisted = if add {
        access_list::WHITELIST_ON
    } else {
        access_list::WHITELIST
    };
    if list == unlisted {
        crate::commands::exec::kick_unlisted(global);
    }
    Ok(changed)
}

impl ServerGlobal for Services {
    fn stats(&self, _caller: &Caller<'_>) -> Result<ServerStats> {
        let global = self.live()?;
        let (tick, nanos) = {
            let times = global
                .tick_times
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (times.ticks(), times.average_nanos())
        };
        let tick_rate = f64::from(global.tick_rate().tick_rate());
        #[allow(
            clippy::cast_precision_loss,
            reason = "nanoseconds per tick fit a double"
        )]
        let mspt = nanos as f64 / 1e6;
        let tps = if mspt > 0.0 {
            (1000.0 / mspt).min(tick_rate)
        } else {
            tick_rate
        };
        Ok(ServerStats {
            size: soulshale_abi::size_of::<ServerStats>(),
            tick,
            mspt,
            tps,
            tick_rate,
            online: u32::try_from(global.players.count()).unwrap_or(u32::MAX),
            max_players: u32::try_from(global.players.max_players()).unwrap_or(u32::MAX),
        })
    }

    fn set_motd(&self, _caller: &Caller<'_>, motd: Text<'_>) -> Result<()> {
        *self
            .live()?
            .motd
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(component(motd));
        Ok(())
    }

    fn broadcast(&self, _caller: &Caller<'_>, message: Text<'_>) -> Result<()> {
        let global = self.live()?;
        let content = component(message);
        log::info!("{}", global.console_text(&content));
        global.players.broadcast_system(content, false, None);
        Ok(())
    }

    fn access_set(&self, _caller: &Caller<'_>, entry: &AccessEntry, add: bool) -> Result<()> {
        // SAFETY: the plugin's record is valid for the call.
        let (name, reason) = unsafe { (record_str(entry.name)?, record_str(entry.reason)?) };
        access_set(
            &*self.live()?,
            entry.list,
            entry.player.to_u128(),
            name,
            add,
            reason,
        )
        .map(drop)
    }

    fn access_get(
        &self,
        _caller: &Caller<'_>,
        list: u32,
        player: AbiUuid,
        name: &str,
    ) -> Result<bool> {
        access_get(&*self.live()?, list, player.to_u128(), name)
    }

    fn access_list(
        &self,
        _caller: &Caller<'_>,
        list: u32,
        out: &mut dyn FnMut(&AbiUuid),
    ) -> Result<()> {
        let global = self.live()?;
        let access = &global.access;
        let players: Vec<u128> = match list {
            access_list::OPERATOR => access.ops().iter().map(|o| o.uuid.0).collect(),
            access_list::WHITELIST => access.whitelisted(),
            access_list::BAN => access.bans().iter().map(|b| b.uuid.0).collect(),
            _ => {
                return Err(Error::new(
                    status::INVALID_ARGUMENT,
                    "the list has no players",
                ));
            }
        };
        for player in players {
            out(&AbiUuid::from_u128(player));
        }
        Ok(())
    }
}
