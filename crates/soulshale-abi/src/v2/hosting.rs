//! `soulshale.hosting`: for plugins that host other plugins (a layer for plugins of other
//! server software). Ordinary plugins have no use for it.

use super::prelude::*;

decl! {
    types {}
    consts {
        /// Limits of hosting.
        pub mod hosting_limits: u32 {
            /// The most entries one `set_hosted` call reports.
            MAX_HOSTED_PLUGINS = 4096,
        }
    }
    structs {
        /// A plugin another plugin hosts, for `/plugins`, `/version <plugin>` and Query. The host
        /// copies every string; names, versions, groups and websites are at most 256 bytes,
        /// descriptions and authors 4 KiB.
        pub struct HostedPlugin {
            /// Size of this record in bytes.
            pub size: u32,
            /// 1 when the hosted plugin is enabled.
            pub enabled: Bool,
            /// The section `/plugins` lists it under.
            pub group: Str,
            /// Its name.
            pub name: Str,
            /// Its version.
            pub version: Str,
            /// Its description; may be empty.
            pub description: Str,
            /// Its authors, separated by `, `; may be empty.
            pub authors: Str,
            /// Its website; may be empty.
            pub website: Str,
        }
    }
}

interface! {
    /// For plugins that host other plugins.
    pub interface Hosting = "soulshale.hosting" (2, 0), export soulshale_hosting {
        /// Replaces the plugins this plugin hosts (at most
        /// [`hosting_limits::MAX_HOSTED_PLUGINS`]; none clears them), from any thread. On
        /// [`status::INVALID_ARGUMENT`] (bad UTF-8, too long, too many) the previous list stays.
        fn set_hosted(plugin: PluginId, plugins: Items<HostedPlugin>) [host];
        /// The path of Mojang's server jar of this Minecraft version, checked against the
        /// pinned SHA-1; downloaded into the server's cache first when needed, which blocks
        /// (call it from `load` or a background thread, never from a tick).
        /// [`status::ERROR`] when the jar cannot be had.
        fn vanilla_server_jar(plugin: PluginId) -> Str [global];
        /// Reserves `count` (1 to 2^20) consecutive network entity ids from the server's
        /// counter and writes the first: ids for entities that exist only in packets a plugin
        /// sends, so they never collide with the server's own. From any thread.
        fn reserve_entity_ids(plugin: PluginId, count: u32) -> i32 [global];
    }
}

unit!(Hosting);
