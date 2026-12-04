//! `soulshale.events`: the host side of [`soulshale_abi::v2::events`].

#[allow(unused_imports, reason = "the definition names some of them")]
use soulshale_abi::v2::events::*;
#[allow(unused_imports, reason = "the definition names some of them")]
use soulshale_abi::v2::{
    Aabb, BlockBox, BlockPos, BlockState, Bool, Bytes, Ctx, DataValue, Each, In, InOut, ItemStack,
    Items, ItemsMut, Key, Location, Opt, Owner, PluginId, Ptr, Str, Text, Uuid, Value, Vec3,
    WorldHandle,
};

soulshale_abi::soulshale_events!(crate::v2::generate::host_interface {
    global EventsGlobal, read EventsRead, write EventsWrite, host EventsHost;
});

impl EventsHost for crate::v2::HostCall<'_> {}
