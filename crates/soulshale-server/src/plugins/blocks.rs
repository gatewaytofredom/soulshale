//! `soulshale.blocks` for plugins (ABI 2).

impl soulshale_plugin_host::v2::BlocksGlobal for super::Services {}
impl soulshale_plugin_host::v2::BlocksRead for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::BlocksWrite for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::BlocksRead for super::LevelView<'_> {}
impl soulshale_plugin_host::v2::BlocksWrite for super::LevelView<'_> {}
