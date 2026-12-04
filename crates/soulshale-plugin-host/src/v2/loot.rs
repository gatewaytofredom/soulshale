//! `soulshale.loot`: the host side of [`soulshale_abi::v2::loot`].

#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the definition's types"
)]
use soulshale_abi::v2::loot::*;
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

soulshale_abi::soulshale_loot!(crate::v2::generate::host_interface {
    global LootGlobal, read LootRead, write LootWrite, host LootHost;
});
