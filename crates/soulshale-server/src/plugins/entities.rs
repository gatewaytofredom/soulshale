//! `soulshale.entities` for plugins (ABI 2).

impl soulshale_plugin_host::v2::EntitiesRead for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::EntitiesWrite for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::EntitiesRead for super::LevelView<'_> {}
impl soulshale_plugin_host::v2::EntitiesWrite for super::LevelView<'_> {}
