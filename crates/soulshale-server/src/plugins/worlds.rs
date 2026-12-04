//! `soulshale.worlds` for plugins (ABI 2).

impl soulshale_plugin_host::v2::WorldsGlobal for super::Services {}
impl soulshale_plugin_host::v2::WorldsRead for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::WorldsWrite for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::WorldsRead for super::LevelView<'_> {}
impl soulshale_plugin_host::v2::WorldsWrite for super::LevelView<'_> {}
