//! The network connection as the game's packet sink, with the gate that holds back packets
//! until the play `login` is queued.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

use soulshale_game::player::PacketSink;
use soulshale_net::{Injector, Latency, Outbound};
use soulshale_protocol::SharedPacket;
use soulshale_protocol::packets::play::clientbound::Disconnect;
use soulshale_protocol::tap::{BatchMark, packet_id};

/// A network connection as the game's packet sink.
pub(crate) struct NetSink {
    out: Outbound,
    latency: Latency,
    injector: Injector,
    /// The play `login` packet is queued. The player is in the player list before its world
    /// sends `login` (the world may run on another thread), so broadcasts and plugins can reach
    /// the connection first: those packets are dropped, like Vanilla, which lists a player only
    /// after `login`. The client would fail on them without a level (#199).
    playing: AtomicBool,
}

impl NetSink {
    pub(crate) fn new(out: Outbound, latency: Latency, injector: Injector) -> NetSink {
        NetSink {
            out,
            latency,
            injector,
            playing: AtomicBool::new(false),
        }
    }

    /// Whether a packet may go out now.
    fn passes(&self, body: &[u8]) -> bool {
        passes_gate(self.playing.load(AtomicOrdering::Acquire), body)
    }
}

/// Whether a packet body may go to a client: all once `login` is queued, before it only
/// `disconnect`.
fn passes_gate(playing: bool, body: &[u8]) -> bool {
    playing || packet_id(body) == Some(<Disconnect as soulshale_protocol::Packet>::ID)
}

impl PacketSink for NetSink {
    fn send_body(&self, body: Vec<u8>) -> bool {
        if !self.passes(&body) {
            return !self.out.is_closed();
        }
        self.out.send_body(body)
    }

    fn send_shared(&self, packet: &Arc<SharedPacket>) -> bool {
        if !self.playing.load(AtomicOrdering::Acquire) {
            return !self.out.is_closed();
        }
        self.out.send_shared(packet)
    }

    fn send_batch(&self, frames: Vec<u8>, threshold: Option<usize>, mark: BatchMark) -> bool {
        if !self.playing.load(AtomicOrdering::Acquire) {
            return !self.out.is_closed();
        }
        self.out.send_batch(frames, threshold, mark)
    }

    fn send_untapped(&self, body: Vec<u8>) -> bool {
        if !self.passes(&body) {
            return !self.out.is_closed();
        }
        self.out.send_untapped(body)
    }

    fn send_login(&self, body: Vec<u8>) -> bool {
        // Queued before the flag flips: whoever sees `playing` queues behind `login`.
        let open = self.out.send_body(body);
        self.playing.store(true, AtomicOrdering::Release);
        open
    }

    fn inject(&self, body: Vec<u8>, skip_listeners: bool) -> bool {
        self.injector.inject(body, skip_listeners)
    }

    fn frame_threshold(&self) -> Option<usize> {
        self.out.threshold()
    }

    fn flush(&self) {
        self.out.flush();
    }

    fn close(&self) {
        self.out.close();
    }

    fn is_closed(&self) -> bool {
        self.out.is_closed()
    }

    fn latency_ms(&self) -> u32 {
        self.latency.millis()
    }
}

#[cfg(test)]
mod tests {
    use soulshale_protocol::frame::encode_body;
    use soulshale_protocol::packets::play::clientbound::Disconnect;
    use soulshale_protocol::text::Component;

    /// #199: before `login` a client has no level; a broadcast `set_time` that reached it there
    /// ended in "Network Protocol Error". Only a kick passes the gate before `login`.
    #[test]
    fn only_disconnect_reaches_a_client_before_login() {
        let kick = encode_body(&Disconnect {
            reason: Component::text("bye"),
        });
        let chat = encode_body(
            &soulshale_protocol::packets::play::clientbound::SystemChat {
                content: Component::text("hi"),
                overlay: false,
            },
        );
        assert!(super::passes_gate(false, &kick));
        assert!(!super::passes_gate(false, &chat));
        assert!(super::passes_gate(true, &chat));
        assert!(super::passes_gate(true, &kick));
    }
}
