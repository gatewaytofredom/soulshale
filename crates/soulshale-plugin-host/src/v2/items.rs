//! `soulshale.items`: the host side of [`soulshale_abi::v2::items`].

#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the definition's types"
)]
use soulshale_abi::v2::items::*;
#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the definition's types"
)]
use soulshale_abi::v2::{
    Aabb, BlockBox, BlockPos, BlockState, Bool, Bytes, Ctx, DataValue, Each, In, InOut, ItemStack,
    ItemsMut, Key, Location, Opt, Owner, PluginId, Ptr, Str, Text, Uuid, Value, Vec3, WorldHandle,
};

soulshale_abi::soulshale_items!(crate::v2::generate::host_interface {
    global ItemsGlobal, read ItemsRead, write ItemsWrite, host ItemsHost;
});
