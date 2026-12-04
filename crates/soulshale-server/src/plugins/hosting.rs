//! `soulshale.hosting` for plugins (ABI 2), the `[global]` part: what plugin hosts such as the
//! Bukkit layer need from the server.

use soulshale_abi::v2::status;
use soulshale_plugin_host::v2::{Caller, Error, HostingGlobal, Result};

use std::sync::Arc;

use super::Services;

/// Most ids one `reserve_entity_ids` call reserves.
const MAX_RESERVED_IDS: u32 = 1 << 20;

impl HostingGlobal for Services {
    fn vanilla_server_jar(&self, caller: &Caller<'_>) -> Result<String> {
        let provider = self.server_jar.as_ref().ok_or_else(|| {
            Error::new(
                status::UNSUPPORTED,
                "the server runs without Mojang's server jar",
            )
        })?;
        (provider.0)()
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|e| {
                log::error!("[{}] Mojang's server jar: {e}", caller.id());
                Error::new(status::ERROR, e)
            })
    }

    fn reserve_entity_ids(&self, _caller: &Caller<'_>, count: u32) -> Result<i32> {
        if count == 0 || count > MAX_RESERVED_IDS {
            return Err(Error::invalid("reserve 1 to 2^20 ids"));
        }
        let count = i32::try_from(count).map_err(|_| Error::invalid("too many ids"))?;
        Ok(self.live()?.network_ids.next_block(count).0)
    }
}

/// Provides Mojang's server jar to plugins (`vanilla_server_jar`): the local copy the server
/// was started with, or one kept in `<server dir>/cache`.
pub(super) fn server_jar(
    dir: &std::path::Path,
    pack: &crate::net::VanillaPack,
) -> Option<soulshale_plugin_host::ServerJar> {
    let local = match pack {
        crate::net::VanillaPack::None => return None,
        crate::net::VanillaPack::Jar(jar) => Some(jar.clone()),
        crate::net::VanillaPack::Download => None,
    };
    let cache = dir.join("cache");
    Some(soulshale_plugin_host::ServerJar(Arc::new(move || {
        soulshale_datapack::vanilla::ensure_server_jar(&cache, local.as_deref())
            .map_err(|e| e.to_string())
    })))
}

impl Services {
    /// These services with Mojang's server jar of the server started with `pack`.
    pub(crate) fn with_server_jar(
        mut self,
        dir: &std::path::Path,
        pack: &crate::net::VanillaPack,
    ) -> Services {
        self.server_jar = server_jar(dir, pack);
        self
    }
}
