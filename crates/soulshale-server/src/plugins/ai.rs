//! `soulshale.ai` for plugins (ABI 2).

impl soulshale_plugin_host::v2::AiRead for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::AiWrite for super::PluginWorld<'_> {}
impl soulshale_plugin_host::v2::AiRead for super::LevelView<'_> {}
impl soulshale_plugin_host::v2::AiWrite for super::LevelView<'_> {}
