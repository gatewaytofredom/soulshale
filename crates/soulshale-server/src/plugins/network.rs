//! `soulshale.network` for plugins (ABI 2): packets and plugin messages of players.

use soulshale_abi::v2::{Uuid, network::packet_send, status};
use soulshale_plugin_host::v2::{Caller, Error, NetworkGlobal, Result};

use super::Services;

/// The longest plugin message in bytes.
const MAX_PLUGIN_MESSAGE: usize = 1 << 20;

/// Whether `flags` are [`packet_send`] flags; whether to skip the packet listeners.
fn skip_listeners(flags: u32) -> Result<bool> {
    if flags & !packet_send::SKIP_LISTENERS != 0 {
        return Err(Error::unsupported());
    }
    Ok(flags & packet_send::SKIP_LISTENERS != 0)
}

/// Whether `channel` is a resource location with a namespace, as plugin channels are.
fn valid_channel(channel: &str) -> bool {
    let part = |s: &str, slash: bool| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'_' | b'-' | b'.')
                    || (slash && b == b'/')
            })
    };
    channel.len() <= 256
        && channel
            .split_once(':')
            .is_some_and(|(ns, path)| part(ns, false) && part(path, true))
}

impl NetworkGlobal for Services {
    fn send(&self, _caller: &Caller<'_>, player: Uuid, body: &[u8], flags: u32) -> Result<()> {
        let skip = skip_listeners(flags)?;
        if !soulshale_plugin_host::v2::sendable(body) {
            return Err(Error::invalid("no clientbound play packet"));
        }
        let (sink, _) = self
            .connection(player.to_u128())
            .ok_or_else(|| Error::not_found("the player is offline"))?;
        let sent = if skip {
            sink.send_untapped(body.to_vec())
        } else {
            sink.send_body(body.to_vec())
        };
        if sent {
            Ok(())
        } else {
            Err(Error::not_found("the player is offline"))
        }
    }

    fn receive(&self, _caller: &Caller<'_>, player: Uuid, body: &[u8], flags: u32) -> Result<()> {
        let skip = skip_listeners(flags)?;
        if !soulshale_plugin_host::v2::receivable(body) {
            return Err(Error::invalid("no serverbound play packet that decodes"));
        }
        let (sink, _) = self
            .connection(player.to_u128())
            .ok_or_else(|| Error::not_found("the player is offline"))?;
        if sink.is_closed() {
            return Err(Error::not_found("the player is offline"));
        }
        if sink.inject(body.to_vec(), skip) {
            Ok(())
        } else {
            Err(Error::new(
                status::ERROR,
                "the connection takes no more packets",
            ))
        }
    }

    fn send_plugin_message(
        &self,
        _caller: &Caller<'_>,
        player: Uuid,
        channel: &str,
        data: &[u8],
    ) -> Result<()> {
        if !valid_channel(channel) {
            return Err(Error::invalid("the channel is no resource location"));
        }
        let channel = soulshale_protocol::types::Identifier::new(channel)
            .map_err(|_| Error::invalid("the channel is no resource location"))?;
        if data.len() > MAX_PLUGIN_MESSAGE {
            return Err(Error::invalid("plugin messages have at most 1 MiB"));
        }
        let (sink, _) = self
            .connection(player.to_u128())
            .ok_or_else(|| Error::not_found("the player is offline"))?;
        sink.send(
            &soulshale_protocol::packets::play::clientbound::CustomPayload {
                channel,
                data: soulshale_protocol::types::RawBytes(data.to_vec()),
            },
        );
        Ok(())
    }
}
