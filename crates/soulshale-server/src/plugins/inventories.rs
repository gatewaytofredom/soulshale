//! `soulshale.inventories` for plugins (ABI 2).

impl soulshale_plugin_host::v2::InventoriesRead for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::InventoriesWrite for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::InventoriesRead for super::LevelView<'_> {}
impl soulshale_plugin_host::v2::InventoriesWrite for super::LevelView<'_> {}
