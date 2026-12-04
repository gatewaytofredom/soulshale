//! `soulshale.players` for plugins (ABI 2).

impl soulshale_plugin_host::v2::PlayersGlobal for super::Services {}
impl soulshale_plugin_host::v2::PlayersRead for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::PlayersWrite for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::PlayersRead for super::LevelView<'_> {}
impl soulshale_plugin_host::v2::PlayersWrite for super::LevelView<'_> {}
