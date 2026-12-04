//! `soulshale.server`: the server as a whole: its tick statistics, the server list, the access
//! lists and messages to everyone.

use super::prelude::*;

decl! {
    types {}
    consts {
        /// The server's access lists (`access_set`, `access_get`).
        pub mod access_list: u32 {
            /// Operators (`ops.json`, level 4 on add).
            OPERATOR = 0,
            /// The whitelist.
            WHITELIST = 1,
            /// Banned players.
            BAN = 2,
            /// Banned IP addresses (the address in `name`).
            IP_BAN = 3,
            /// Whether the whitelist is on (`add` switches it on, otherwise off).
            WHITELIST_ON = 4,
        }
    }
    structs {
        /// What `stats` reports.
        pub struct ServerStats {
            /// Size of this record in bytes.
            pub size: u32,
            /// The server's tick count.
            pub tick: u64,
            /// Average milliseconds per tick over the last 100 ticks.
            pub mspt: f64,
            /// Ticks per second over the last 100 ticks (at most the tick rate).
            pub tps: f64,
            /// The tick rate (20 unless changed with `/tick rate`).
            pub tick_rate: f64,
            /// Online players.
            pub online: u32,
            /// The player limit.
            pub max_players: u32,
        }
        /// An entry of an access list (`access_set`).
        pub struct AccessEntry {
            /// Size of this record in bytes.
            pub size: u32,
            /// One of [`access_list`].
            pub list: u32,
            /// The player ([`Uuid::NIL`] for `IP_BAN`).
            pub player: Uuid,
            /// The player's name, or the IP address for `IP_BAN`.
            pub name: Str,
            /// The reason of a ban; empty for none.
            pub reason: Str,
        }
    }
}

output_by_pointer!(ServerStats);

interface! {
    /// The server as a whole.
    pub interface Server = "soulshale.server" (2, 0), export soulshale_server {
        /// Tick statistics and player counts.
        fn stats(plugin: PluginId) -> ServerStats [global];
        /// Replaces the server list's message of the day.
        fn set_motd(plugin: PluginId, motd: Text) [global];
        /// Sends a system message to every player and the log.
        fn broadcast(plugin: PluginId, message: Text) [global];
        /// Adds an entry to an access list (non-zero `add`) or removes it.
        fn access_set(plugin: PluginId, entry: In<AccessEntry>, add: Bool) [global];
        /// Whether a player (or address) is on an access list (0 or 1).
        fn access_get(plugin: PluginId, list: u32, player: Uuid, name: Str) -> Bool [global];
        /// The players on an access list (not `IP_BAN` and `WHITELIST_ON`).
        fn access_list(plugin: PluginId, list: u32) -> Each<Uuid> [global];
    }
}

unit!(Server);
