//! ABI 1.x, frozen at 1.30: the flat [`HostApi`] table and the records and constants of plugins
//! built before ABI 2.
//!
//! Nothing here changes any more (the test `v1_frozen` compares it with `abi-v1.snapshot`). The
//! host keeps loading such plugins through an adapter on top of its ABI 2 implementation; new
//! functions, events and records go into the interfaces of [`crate::v2`]. The basic records
//! ([`Str`], [`Bytes`], [`StrBuf`], [`Uuid`], [`BlockPos`], [`Vec3`], [`Aabb`], [`BlockBox`],
//! [`ByteSink`]), [`Status`] and [`Context`] are shared with ABI 2.
//!
//! # Versioning
//!
//! A plugin built against `1.2` runs on a `1.30` host; tables and records start with a `size`
//! field, so each side reads only what the other knows.
//!
//! # Entry point
//!
//! A plugin library exports `soulshale_plugin_abi` ([`ENTRY_SYMBOL`], type [`EntryFn`]). It
//! returns a [`PluginInfo`] with `abi_major` 1; the host validates it (ABI version, panic
//! strategy, target) and only then calls [`PluginInfo::load`] with the [`HostApi`] table.
//!
//! # Threads and contexts
//!
//! Host functions whose first parameter is a [`PluginId`] are thread-safe and may be called
//! from any thread after `load`. Functions whose first parameter is a `*mut` [`Context`] touch
//! state of one owner (a world) and are only valid during the callback that received the
//! context; they fail with [`status::WRONG_OWNER`] when the context does not own the data.
//! A context of the global owner (`enable`, global tasks) owns every loaded world: no world
//! ticks while it runs.

use core::ffi::c_void;

use crate::macros::decl;

mod consts;
mod flags;
mod host;
mod records;

pub use consts::*;
pub use flags::*;
pub use host::*;
pub use records::*;

/// Major version of ABI 1.
pub const ABI_MAJOR: u16 = 1;
/// The last minor version of ABI 1.
pub const ABI_MINOR: u16 = 30;
/// The symbol every plugin library exports (type [`EntryFn`]); ABI 2 plugins export the same
/// symbol and tell their major version in the first fields of their info record.
pub const ENTRY_SYMBOL: &str = "soulshale_plugin_abi";
/// The entry symbol of plugins built before the project was renamed (#480): same type, still
/// loaded when a library does not export [`ENTRY_SYMBOL`].
pub const LEGACY_ENTRY_SYMBOL: &str = "vanillite_plugin_abi";

/// An opaque per-call context the host passes to callbacks. It is only valid during the call.
#[repr(C)]
#[derive(Debug)]
pub struct Context {
    _opaque: [u8; 0],
}

/// The declarations of ABI 1 as data.
pub(crate) mod declared {
    use crate::layout::{self, ConstLayout, GroupLayout, StructLayout, TypeLayout, concat};

    const fn parts<T: Copy>(a: &[T], b: &[T], c: &[T], d: &[T]) -> usize {
        a.len() + b.len() + c.len() + d.len()
    }

    macro_rules! joined {
        ($ty:ty, $field:ident) => {{
            const N: usize = parts(
                super::consts::declared::$field,
                super::flags::declared::$field,
                super::records::declared::$field,
                super::host::declared::$field,
            );
            const ALL: [$ty; N] = concat(&[
                super::consts::declared::$field,
                super::flags::declared::$field,
                super::records::declared::$field,
                super::host::declared::$field,
            ]);
            &ALL
        }};
    }

    pub(crate) const TYPES: &[TypeLayout] = joined!(TypeLayout, TYPES);
    pub(crate) const GROUPS: &[GroupLayout] = joined!(GroupLayout, GROUPS);
    pub(crate) const CONSTS: &[ConstLayout] = joined!(ConstLayout, CONSTS);
    pub(crate) const STRUCTS: &[StructLayout] = joined!(StructLayout, STRUCTS);

    /// ABI 1 as data.
    pub(crate) const ABI: layout::Abi = layout::Abi {
        major: super::ABI_MAJOR,
        minor: super::ABI_MINOR,
        types: TYPES,
        groups: GROUPS,
        consts: CONSTS,
        structs: STRUCTS,
        interfaces: &[],
    };
}

/// ABI 1 as data, for the compatibility check and the bindings of other languages.
pub const LAYOUT: crate::layout::Abi = declared::ABI;

impl Str {
    /// A string borrowed from `s`.
    pub const fn new(s: &str) -> Str {
        Str {
            ptr: s.as_ptr(),
            len: s.len(),
        }
    }

    /// The empty string.
    pub const EMPTY: Str = Str::new("");
}

impl Bytes {
    /// Bytes borrowed from `b`.
    pub const fn new(b: &[u8]) -> Bytes {
        Bytes {
            ptr: b.as_ptr(),
            len: b.len(),
        }
    }

    /// No bytes.
    pub const EMPTY: Bytes = Bytes::new(&[]);
}

impl Uuid {
    /// No UUID (all zero).
    pub const NIL: Uuid = Uuid { hi: 0, lo: 0 };

    /// From a 128-bit value.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the halves of a 128-bit value"
    )]
    pub const fn from_u128(v: u128) -> Uuid {
        Uuid {
            hi: (v >> 64) as u64,
            lo: v as u64,
        }
    }

    /// As a 128-bit value.
    pub const fn to_u128(self) -> u128 {
        ((self.hi as u128) << 64) | self.lo as u128
    }

    /// Whether this is [`Uuid::NIL`].
    pub const fn is_nil(self) -> bool {
        self.hi == 0 && self.lo == 0
    }
}
