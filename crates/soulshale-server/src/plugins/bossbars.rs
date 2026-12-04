//! `soulshale.bossbars` for plugins (ABI 2): custom boss bars, as `/bossbar` changes them,
//! saved with the world.

use soulshale_abi::v2::bossbars::{BossBarInfo, BossBarState, bossbar_color, bossbar_style};
use soulshale_abi::v2::{Items, Str, Uuid as AbiUuid};
use soulshale_plugin_host::Text;
use soulshale_plugin_host::v2::{BossBarsGlobal, Caller, Error, Result};
use soulshale_protocol::text::Component;

use super::{Services, component};
use crate::bossbars::{CustomBossEvent, Outbox};
use crate::global::Global;
use crate::player_list::Uuid;

/// The longest boss bar key.
const MAX_KEY: usize = 256;

/// A boss bar key of a plugin: `namespace:path`, without a namespace the plugin's id.
pub(super) fn plugin_key(caller: Caller<'_>, key: &str) -> Result<String> {
    let (namespace, path) = key.split_once(':').unwrap_or((caller.id(), key));
    let valid = |s: &str, slash: bool| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'_' | b'-' | b'.')
                    || (slash && b == b'/')
            })
    };
    let full = format!("{namespace}:{path}");
    if valid(namespace, false) && valid(path, true) && full.len() <= MAX_KEY {
        Ok(full)
    } else {
        Err(Error::invalid("the key is no resource location"))
    }
}

/// A random version 4 UUID for a plugin's boss bar.
fn new_uuid() -> u128 {
    let hi = u64::from_le_bytes(soulshale_net::rand_bytes());
    let lo = u64::from_le_bytes(soulshale_net::rand_bytes());
    let v = (u128::from(hi) << 64) | u128::from(lo);
    // Version 4 in bits 76..80, variant `10` in bits 62..64.
    let v = (v & !(0xf << 76)) | (0x4 << 76);
    (v & !(0x3 << 62)) | (0x2 << 62)
}

/// `/bossbar add <key> <name>`.
pub(super) fn create(global: &Global, key: &str, name: Component) -> Result<()> {
    let mut bars = global.systems.bossbars();
    if bars.get(key).is_some() {
        return Err(Error::invalid("a boss bar with that key exists"));
    }
    bars.create(new_uuid(), key.to_owned(), name);
    Ok(())
}

/// `/bossbar remove <key>`.
pub(super) fn remove(global: &Global, key: &str) -> Result<()> {
    let mut out = Vec::new();
    {
        let mut bars = global.systems.bossbars();
        if bars.get(key).is_none() {
            return Err(Error::not_found("no such boss bar"));
        }
        bars.remove(key, &mut out);
    }
    crate::bossbars::send(global, out);
    Ok(())
}

/// Changes a boss bar with `f` and sends the change.
pub(super) fn update(
    global: &Global,
    key: &str,
    f: impl FnOnce(&mut CustomBossEvent, &mut Outbox) -> Result<()>,
) -> Result<()> {
    let mut out = Vec::new();
    let result = global
        .systems
        .bossbars()
        .get_mut(key)
        .ok_or_else(|| Error::not_found("no such boss bar"))
        .and_then(|bar| f(bar, &mut out));
    crate::bossbars::send(global, out);
    result
}

/// `/bossbar set <key> players`, one player.
pub(super) fn show(global: &Global, key: &str, player: u128, shown: bool) -> Result<()> {
    if shown && !global.players.contains(Uuid(player)) {
        return Err(Error::not_found("the player is not online"));
    }
    update(global, key, |bar, out| {
        bar.set_player(player, shown, out);
        Ok(())
    })
}

/// The command-order id of a colour or overlay as `u32`.
fn id(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(0)
}

/// A bar's state.
fn state(bar: &CustomBossEvent) -> BossBarState {
    BossBarState {
        size: soulshale_abi::size_of::<BossBarState>(),
        value: bar.value(),
        max: bar.max(),
        color: id(crate::bossbars::color_id(bar.color())),
        style: id(crate::bossbars::overlay_id(bar.overlay())),
        visible: u32::from(bar.visible()),
    }
}

impl BossBarsGlobal for Services {
    fn create(&self, caller: &Caller<'_>, key: &str, name: Text<'_>) -> Result<()> {
        create(&*self.live()?, &plugin_key(*caller, key)?, component(name))
    }

    fn remove(&self, caller: &Caller<'_>, key: &str) -> Result<()> {
        remove(&*self.live()?, &plugin_key(*caller, key)?)
    }

    fn get(&self, caller: &Caller<'_>, key: &str) -> Result<BossBarState> {
        let global = self.live()?;
        let key = plugin_key(*caller, key)?;
        let bars = global.systems.bossbars();
        bars.get(&key)
            .map(state)
            .ok_or_else(|| Error::not_found("no such boss bar"))
    }

    fn set(&self, caller: &Caller<'_>, key: &str, new: &BossBarState) -> Result<()> {
        let color = u8::try_from(new.color)
            .ok()
            .filter(|&c| u32::from(c) <= bossbar_color::WHITE);
        let style = u8::try_from(new.style)
            .ok()
            .filter(|&s| u32::from(s) <= bossbar_style::NOTCHED_20);
        let (Some(color), Some(style)) = (color, style) else {
            return Err(Error::invalid("unknown colour or style"));
        };
        if new.value < 0 || new.max < 1 {
            return Err(Error::invalid(
                "the value is negative or the maximum below 1",
            ));
        }
        update(&*self.live()?, &plugin_key(*caller, key)?, |bar, out| {
            let old = state(bar);
            if old.max != new.max {
                bar.set_max(new.max, out);
            }
            if old.value != new.value {
                bar.set_value(new.value, out);
            }
            if old.color != new.color {
                bar.set_color(crate::bossbars::color_of(color), out);
            }
            if old.style != new.style {
                bar.set_overlay(crate::bossbars::overlay_of(style), out);
            }
            if old.visible != u32::from(new.visible != 0) {
                bar.set_visible(new.visible != 0, out);
            }
            Ok(())
        })
    }

    fn set_name(&self, caller: &Caller<'_>, key: &str, name: Text<'_>) -> Result<()> {
        update(&*self.live()?, &plugin_key(*caller, key)?, |bar, out| {
            bar.set_name(component(name), out);
            Ok(())
        })
    }

    fn show(&self, caller: &Caller<'_>, key: &str, player: AbiUuid, shown: bool) -> Result<()> {
        show(
            &*self.live()?,
            &plugin_key(*caller, key)?,
            player.to_u128(),
            shown,
        )
    }

    fn list(&self, _caller: &Caller<'_>, out: &mut dyn FnMut(&Str)) -> Result<()> {
        let global = self.live()?;
        let bars = global.systems.bossbars();
        for bar in bars.events() {
            out(&Str::new(&bar.custom_id));
        }
        Ok(())
    }

    fn info(
        &self,
        caller: &Caller<'_>,
        key: &str,
        out: &mut dyn FnMut(&BossBarInfo),
    ) -> Result<()> {
        let global = self.live()?;
        let key = plugin_key(*caller, key)?;
        let bars = global.systems.bossbars();
        let bar = bars
            .get(&key)
            .ok_or_else(|| Error::not_found("no such boss bar"))?;
        let name = bar.name().to_json().to_string();
        let players: Vec<AbiUuid> = bar.shown().iter().map(|&p| AbiUuid::from_u128(p)).collect();
        out(&BossBarInfo {
            size: soulshale_abi::size_of::<BossBarInfo>(),
            key: Str::new(&bar.custom_id),
            name: Str::new(&name),
            state: state(bar),
            players: Items::new(&players),
        });
        Ok(())
    }
}
