//! `soulshale.hosting`: the host side of [`soulshale_abi::v2::hosting`].

#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the types of the definition"
)]
use soulshale_abi::v2::hosting::*;
#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the definition's types"
)]
use soulshale_abi::v2::{
    Aabb, BlockBox, BlockPos, BlockState, Bool, Bytes, Ctx, DataValue, Each, In, InOut, ItemStack,
    Items, ItemsMut, Key, Location, Opt, Owner, PluginId, Ptr, Str, Text, Uuid, Value, Vec3,
    WorldHandle,
};

soulshale_abi::soulshale_hosting!(crate::v2::generate::host_interface {
    global HostingGlobal, read HostingRead, write HostingWrite, host HostingHost;
});

use crate::v2::{Error, HostCall, Result};
use soulshale_abi::v2::status;

impl HostingHost for HostCall<'_> {
    fn set_hosted(&self, plugins: &[HostedPlugin]) -> Result<()> {
        if plugins.len() > hosting_limits::MAX_HOSTED_PLUGINS as usize {
            return Err(Error::invalid("too many hosted plugins"));
        }
        // SAFETY: the records are valid for the call; an ABI 2 record has the fields of its
        // ABI 1 version in the same places (`enabled` is a `Bool`, a `u32`).
        let entries = unsafe {
            crate::v1::lifecycle::copy_hosted(
                plugins.as_ptr().cast::<soulshale_abi::HostedPlugin>(),
                plugins.len(),
                size_of::<HostedPlugin>(),
            )
        }
        .ok_or_else(|| Error::invalid("a hosted plugin record is invalid"))?;
        self.inner.set_hosted(self.plugin.local, entries);
        Ok(())
    }

    fn vanilla_server_jar(&self) -> Result<String> {
        let provider = self.inner.settings.server_jar.as_ref().ok_or_else(|| {
            Error::new(
                status::UNSUPPORTED,
                "the server runs without Mojang's server jar",
            )
        })?;
        (provider.0)()
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|e| {
                log::error!("[{}] Mojang's server jar: {e}", self.plugin.id());
                Error::new(status::ERROR, e)
            })
    }

    fn add_child(&self, child: &ChildPlugin) -> Result<PluginId> {
        self.inner.add_child(self.plugin, child)
    }

    fn remove_child(&self, child: PluginId) -> Result<()> {
        self.inner.remove_child(self.plugin, child)
    }

    fn set_child_state(&self, child: PluginId, state: u32) -> Result<()> {
        self.inner.set_child_state(self.plugin, child, state)
    }
}

const _: () = assert!(
    size_of::<HostedPlugin>() == size_of::<soulshale_abi::HostedPlugin>()
        && std::mem::offset_of!(HostedPlugin, website)
            == std::mem::offset_of!(soulshale_abi::HostedPlugin, website)
);
