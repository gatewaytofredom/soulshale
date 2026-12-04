//! `soulshale.chunks` for plugins (ABI 2).

impl soulshale_plugin_host::v2::ChunksGlobal for super::Services {}
impl soulshale_plugin_host::v2::ChunksRead for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::ChunksWrite for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::ChunksRead for super::LevelView<'_> {}
impl soulshale_plugin_host::v2::ChunksWrite for super::LevelView<'_> {}
