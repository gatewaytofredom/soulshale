//! The generator of the host side of every ABI 2 interface.
//!
//! `soulshale_abi::soulshale_<area>!` hands the definition of an interface to
//! [`host_interface!`], which generates from it:
//!
//! - up to four Rust traits, one per owner annotation: `<Area>Global` (`[global]`, answered by
//!   the server through [`super::Server`]), `<Area>Read` and `<Area>Write` (`[read(x)]` and
//!   `[write(x)]`, answered by the world that owns `x` through [`super::WorldRead`] and
//!   [`super::World`]) and `<Area>Host` (`[host]`, answered by the plugin host itself);
//! - one C function per definition: it catches panics, resolves the calling plugin or checks
//!   the context and the owner of the subject, converts the parameters to Rust types, calls the
//!   trait and hands the result over, recording the error message for `last_error`;
//! - the interface's static table (`TABLE`).
//!
//! Parameter types become Rust types: `Str` a `&str` (refused unless UTF-8), `Bytes` a `&[u8]`,
//! `Text` a [`crate::Text`], `Bool` a `bool`, `In<T>` a `&T`, `Opt<T>` an `Option<&T>`,
//! `InOut<T>` a `&mut T`, `Items<T>` a `&[T]`, `ItemsMut<T>` a `&mut [T]`; every other type is
//! passed as it is. Results: `Str` a `String`, `Bytes` a `Vec<u8>`, `Each<T>` a last parameter
//! `out: &mut dyn FnMut(&T)` that receives one element after another, any other `T` itself.

use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};

use soulshale_abi::v2::{self as abi, ListSink, Status, status};

use super::{Error, Result};

thread_local! {
    /// The message of this thread's last failed host call ([`abi::HostRoot::last_error`]).
    pub(crate) static LAST_ERROR: RefCell<(Status, String)> = const { RefCell::new((0, String::new())) };
}

/// Runs a host function: catches a panic and records the error of a failure.
pub(crate) fn run(f: impl FnOnce() -> Result<()>) -> Status {
    let result = panic::catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        log::error!("A host function panicked; the call failed");
        Err(Error::new(status::ERROR, "the host function panicked"))
    });
    match result {
        Ok(()) => status::OK,
        Err(e) => {
            LAST_ERROR.with_borrow_mut(|last| {
                last.0 = e.code;
                last.1.clear();
                last.1.push_str(e.message());
            });
            e.code
        }
    }
}

/// A `Str` parameter.
///
/// # Safety
/// `s` points to `len` readable bytes or `len` is 0.
pub unsafe fn str_arg<'a>(s: abi::Str) -> Result<&'a str> {
    // SAFETY: guaranteed by the caller.
    unsafe { crate::context::str_checked(s) }.ok_or_else(|| Error::invalid("a string is not UTF-8"))
}

/// A `Bytes` parameter.
///
/// # Safety
/// `b` points to `len` readable bytes or `len` is 0.
pub unsafe fn bytes_arg<'a>(b: abi::Bytes) -> &'a [u8] {
    if b.len == 0 || b.ptr.is_null() {
        return &[];
    }
    // SAFETY: guaranteed by the caller.
    unsafe { std::slice::from_raw_parts(b.ptr, b.len) }
}

/// A `Text` parameter.
///
/// # Safety
/// As [`str_arg`].
pub unsafe fn text_arg<'a>(t: abi::Text) -> Result<crate::Text<'a>> {
    // SAFETY: guaranteed by the caller.
    let s = unsafe { str_arg(t.text) }?;
    match t.format {
        abi::text_format::PLAIN => Ok(crate::Text::Plain(s)),
        abi::text_format::JSON => Ok(crate::Text::Json(s)),
        _ => Err(Error::invalid("unknown text format")),
    }
}

/// An `In<T>` parameter.
///
/// # Safety
/// `p` is null or points to a valid `T`.
pub(crate) unsafe fn in_arg<'a, T>(p: *const T) -> Result<&'a T> {
    // SAFETY: guaranteed by the caller.
    unsafe { p.as_ref() }.ok_or_else(|| Error::invalid("a record pointer is null"))
}

/// An `InOut<T>` parameter.
///
/// # Safety
/// `p` is null or points to a valid `T` nobody else uses during the call.
pub(crate) unsafe fn in_out_arg<'a, T>(p: *mut T) -> Result<&'a mut T> {
    // SAFETY: guaranteed by the caller.
    unsafe { p.as_mut() }.ok_or_else(|| Error::invalid("a record pointer is null"))
}

/// An `Items<T>` parameter.
///
/// # Safety
/// `items` holds `len` valid elements or `len` is 0.
pub unsafe fn items_arg<'a, T>(items: abi::Items<T>) -> &'a [T] {
    if items.len == 0 || items.ptr.is_null() {
        return &[];
    }
    // SAFETY: guaranteed by the caller.
    unsafe { std::slice::from_raw_parts(items.ptr, items.len) }
}

/// An `ItemsMut<T>` parameter.
///
/// # Safety
/// `items` has room for `len` elements nobody else uses during the call, or `len` is 0.
pub(crate) unsafe fn items_mut_arg<'a, T>(items: abi::ItemsMut<T>) -> &'a mut [T] {
    if items.len == 0 || items.ptr.is_null() {
        return &mut [];
    }
    // SAFETY: guaranteed by the caller.
    unsafe { std::slice::from_raw_parts_mut(items.ptr, items.len) }
}

/// Hands a result to the caller's `out` parameter of type `P`.
pub(crate) trait Deliver<P> {
    /// Writes `self` to `out`.
    fn deliver(self, out: P) -> Result<()>;
}

impl Deliver<*mut abi::StrBuf> for String {
    fn deliver(self, out: *mut abi::StrBuf) -> Result<()> {
        // SAFETY: the plugin passes a valid buffer record or null.
        let out = unsafe { out.as_mut() }.ok_or_else(|| Error::invalid("the output is null"))?;
        out.len = self.len();
        if self.len() > out.cap {
            return Err(Error::new(
                status::BUFFER_TOO_SMALL,
                "the buffer is too small; its len holds the needed size",
            ));
        }
        if !self.is_empty() && !out.ptr.is_null() {
            // SAFETY: the buffer has `cap` writable bytes.
            unsafe { std::ptr::copy_nonoverlapping(self.as_ptr(), out.ptr, self.len()) };
        }
        Ok(())
    }
}

impl Deliver<*const abi::ByteSink> for Vec<u8> {
    fn deliver(self, out: *const abi::ByteSink) -> Result<()> {
        // SAFETY: the plugin passes a valid sink record or null.
        let sink = unsafe { out.as_ref() }.ok_or_else(|| Error::invalid("the output is null"))?;
        // SAFETY: the sink's function takes its own state and the bytes for the call.
        unsafe {
            (sink.write)(
                sink.state,
                abi::Bytes {
                    ptr: self.as_ptr(),
                    len: self.len(),
                },
            );
        };
        Ok(())
    }
}

impl Deliver<*mut abi::Bool> for bool {
    fn deliver(self, out: *mut abi::Bool) -> Result<()> {
        abi::Bool::from(self).deliver(out)
    }
}

impl<T> Deliver<*mut T> for T {
    fn deliver(self, out: *mut T) -> Result<()> {
        if out.is_null() {
            return Err(Error::invalid("the output is null"));
        }
        // SAFETY: non-null; the plugin passes a valid output for the call.
        unsafe { out.write(self) };
        Ok(())
    }
}

/// Runs `f` with a function that pushes elements into the caller's list sink.
pub(crate) fn each<T>(
    out: *const ListSink<T>,
    f: impl FnOnce(&mut dyn FnMut(&T)) -> Result<()>,
) -> Result<()> {
    // SAFETY: the plugin passes a valid sink record or null.
    let sink = unsafe { out.as_ref() }.ok_or_else(|| Error::invalid("the output is null"))?;
    f(&mut |item: &T| {
        // SAFETY: the sink's function takes its own state and an element for the call.
        unsafe { (sink.push)(sink.state, std::ptr::from_ref(item)) };
    })
}

/// The Rust type of a parameter type of a definition.
#[doc(hidden)]
#[macro_export]
macro_rules! __v2_rust_ty {
    (Str) => { &str };
    (Bytes) => { &[u8] };
    (Text) => { $crate::Text<'_> };
    (Bool) => { bool };
    (In<$t:ident>) => { &$t };
    (Opt<$t:ident>) => { Option<&$t> };
    (InOut<$t:ident>) => { &mut $t };
    (Items<$t:ident>) => { &[$t] };
    (ItemsMut<$t:ident>) => { &mut [$t] };
    ($t:ident) => { $t };
    ($t:ident<$a:ident>) => { $t<$a> };
}

/// The Rust type of a result type of a definition.
#[doc(hidden)]
#[macro_export]
macro_rules! __v2_rust_ret {
    (Str) => { String };
    (Bytes) => { Vec<u8> };
    (Bool) => { bool };
    ($t:ident) => { $t };
    ($t:ident<$a:ident>) => { $t<$a> };
}

/// Converts a C parameter to its Rust type (an expression of type `Result<_>`).
macro_rules! conv {
    (Str, $p:ident) => {
        // SAFETY: the plugin's arguments are valid for the call (the contract of the ABI).
        unsafe { $crate::v2::generate::str_arg($p) }
    };
    (Bytes, $p:ident) => {{
        // SAFETY: the plugin's arguments are valid for the call (the contract of the ABI).
        let value = unsafe { $crate::v2::generate::bytes_arg($p) };
        Ok::<_, $crate::v2::Error>(value)
    }};
    (Text, $p:ident) => {
        // SAFETY: the plugin's arguments are valid for the call (the contract of the ABI).
        unsafe { $crate::v2::generate::text_arg($p) }
    };
    (Bool, $p:ident) => {
        Ok::<_, $crate::v2::Error>($p != 0)
    };
    (In<$t:ident>, $p:ident) => {
        // SAFETY: the plugin's arguments are valid for the call (the contract of the ABI).
        unsafe { $crate::v2::generate::in_arg($p) }
    };
    (Opt<$t:ident>, $p:ident) => {{
        // SAFETY: the plugin's arguments are valid for the call (the contract of the ABI).
        let value = unsafe { $p.as_ref() };
        Ok::<_, $crate::v2::Error>(value)
    }};
    (InOut<$t:ident>, $p:ident) => {
        // SAFETY: the plugin's arguments are valid for the call (the contract of the ABI).
        unsafe { $crate::v2::generate::in_out_arg($p) }
    };
    (Items<$t:ident>, $p:ident) => {{
        // SAFETY: the plugin's arguments are valid for the call (the contract of the ABI).
        let value = unsafe { $crate::v2::generate::items_arg($p) };
        Ok::<_, $crate::v2::Error>(value)
    }};
    (ItemsMut<$t:ident>, $p:ident) => {{
        // SAFETY: the plugin's arguments are valid for the call (the contract of the ABI).
        let value = unsafe { $crate::v2::generate::items_mut_arg($p) };
        Ok::<_, $crate::v2::Error>(value)
    }};
    ($t:ident, $p:ident) => {
        Ok::<_, $crate::v2::Error>($p)
    };
    ($t:ident<$a:ident>, $p:ident) => {
        Ok::<_, $crate::v2::Error>($p)
    };
}

/// Generates the host side of an interface (see the module documentation). Invoked as
/// `soulshale_abi::soulshale_<area>!(crate::v2::generate::host_interface { names })`.
macro_rules! host_interface {
    (
        global $g:ident, read $r:ident, write $w:ident, host $h:ident;
        interface $table:ident {
            $(
                $(#[doc = $fdoc:literal])*
                fn $fname:ident ( $first:ident : $fty:ident $(, $pname:ident : $pty:ident $(< $parg:ident >)? )* )
                    $( -> $rty:ident $(< $rarg:ident >)? )?
                    [ $($owner:tt)* ];
            )*
        }
    ) => {
        $crate::v2::generate::split! {
            [$g $r $w $h] [] [] [] []
            $( { $(#[doc = $fdoc])* fn $fname [$first] ( $( $pname : $pty $(< $parg >)? ),* ) $( -> $rty $(< $rarg >)? )? [ $($owner)* ] } )*
        }

        $(
            $crate::v2::generate::shim! {
                [$g $r $w $h] $fname [$($owner)*] ( $first $(, $pname : $pty $(< $parg >)? )* ) $( -> $rty $(< $rarg >)? )?
            }
        )*

        /// The interface's table.
        pub(crate) static TABLE: $table = $table {
            size: $crate::v2::table_size::<$table>(),
            major: $table::MAJOR,
            minor: $table::MINOR,
            $( $fname, )*
        };
    };
}

/// Sorts the functions of an interface by owner into its traits.
macro_rules! split {
    (
        $names:tt [$($g:tt)*] [$($r:tt)*] [$($w:tt)*] [$($h:tt)*]
        { $(#[$m:meta])* fn $f:ident $first:tt $args:tt $(-> $rty:ident $(< $rarg:ident >)?)? [global] }
        $($rest:tt)*
    ) => {
        $crate::v2::generate::split! { $names [$($g)* { $(#[$m])* fn $f $args $(-> $rty $(< $rarg >)?)? }] [$($r)*] [$($w)*] [$($h)*] $($rest)* }
    };
    (
        $names:tt [$($g:tt)*] [$($r:tt)*] [$($w:tt)*] [$($h:tt)*]
        { $(#[$m:meta])* fn $f:ident $first:tt $args:tt $(-> $rty:ident $(< $rarg:ident >)?)? [read $($s:tt)*] }
        $($rest:tt)*
    ) => {
        $crate::v2::generate::split! { $names [$($g)*] [$($r)* { $(#[$m])* fn $f $args $(-> $rty $(< $rarg >)?)? }] [$($w)*] [$($h)*] $($rest)* }
    };
    (
        $names:tt [$($g:tt)*] [$($r:tt)*] [$($w:tt)*] [$($h:tt)*]
        { $(#[$m:meta])* fn $f:ident $first:tt $args:tt $(-> $rty:ident $(< $rarg:ident >)?)? [write $($s:tt)*] }
        $($rest:tt)*
    ) => {
        $crate::v2::generate::split! { $names [$($g)*] [$($r)*] [$($w)* { $(#[$m])* fn $f $args $(-> $rty $(< $rarg >)?)? }] [$($h)*] $($rest)* }
    };
    (
        $names:tt [$($g:tt)*] [$($r:tt)*] [$($w:tt)*] [$($h:tt)*]
        { $(#[$m:meta])* fn $f:ident [$first:ident] $args:tt $(-> $rty:ident $(< $rarg:ident >)?)? [host] }
        $($rest:tt)*
    ) => {
        $crate::v2::generate::split! { $names [$($g)*] [$($r)*] [$($w)*] [$($h)* { $(#[$m])* fn $f $first $args $(-> $rty $(< $rarg >)?)? }] $($rest)* }
    };
    ([$g:ident $r:ident $w:ident $h:ident] $gf:tt $rf:tt $wf:tt $hf:tt) => {
        $crate::v2::generate::traits! {
            /// The functions of this interface the server answers (`[global]`).
            pub $g decl (&self, caller: &$crate::v2::Caller<'_>) $gf
        }
        $crate::v2::generate::traits! {
            /// The functions of this interface the owner of their subject answers read-only
            /// (`[read]`).
            pub $r decl (&self) $rf
        }
        $crate::v2::generate::traits! {
            /// The functions of this interface the owner of their subject answers (`[write]`).
            /// A view that cannot write (the read-only view events get while a world ticks)
            /// keeps the default bodies, which answer `WRONG_OWNER`.
            pub $w wrong_owner (&mut self) $wf
        }
        $crate::v2::generate::traits! {
            /// The functions of this interface the plugin host answers itself (`[host]`).
            host $h $hf
        }
    };
}

/// A trait of an interface, none without functions.
macro_rules! traits {
    ($(#[$m:meta])* pub $name:ident $mode:ident $recv:tt []) => {};
    ($(#[$m:meta])* host $name:ident []) => {};
    ($(#[$m:meta])* pub $name:ident $mode:ident $recv:tt [$($f:tt)+]) => {
        $(#[$m])*
        #[allow(clippy::wrong_self_convention, reason = "the function names come from the definition")]
        pub trait $name {
            $( $crate::v2::generate::method! { $mode $recv $f } )+
        }
    };
    ($(#[$m:meta])* host $name:ident [$($f:tt)+]) => {
        $(#[$m])*
        #[allow(clippy::wrong_self_convention, reason = "the function names come from the definition")]
        pub(crate) trait $name {
            $( $crate::v2::generate::host_method! { $f } )+
        }
    };
}

/// A trait method of a definition: `decl` without a body, `wrong_owner` with a default body
/// that answers `WRONG_OWNER`.
macro_rules! method {
    (decl ($($recv:tt)*) { $(#[$m:meta])* fn $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) -> Each<$et:ident> }) => {
        $(#[$m])*
        fn $f($($recv)*, $($p: $crate::__v2_rust_ty!($pt $(< $pa >)?),)* out: &mut dyn FnMut(&$et)) -> $crate::v2::Result<()>;
    };
    (decl ($($recv:tt)*) { $(#[$m:meta])* fn $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) $(-> $rty:ident $(< $rarg:ident >)?)? }) => {
        $(#[$m])*
        fn $f($($recv)*, $($p: $crate::__v2_rust_ty!($pt $(< $pa >)?),)*) -> $crate::v2::Result<$crate::__v2_ret_or_unit!($($rty $(< $rarg >)?)?)>;
    };
    (wrong_owner ($($recv:tt)*) { $(#[$m:meta])* fn $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) -> Each<$et:ident> }) => {
        $(#[$m])*
        fn $f($($recv)*, $($p: $crate::__v2_rust_ty!($pt $(< $pa >)?),)* out: &mut dyn FnMut(&$et)) -> $crate::v2::Result<()> {
            let _ = ($($p,)* out);
            Err($crate::v2::Error::wrong_owner())
        }
    };
    (wrong_owner ($($recv:tt)*) { $(#[$m:meta])* fn $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) $(-> $rty:ident $(< $rarg:ident >)?)? }) => {
        $(#[$m])*
        fn $f($($recv)*, $($p: $crate::__v2_rust_ty!($pt $(< $pa >)?),)*) -> $crate::v2::Result<$crate::__v2_ret_or_unit!($($rty $(< $rarg >)?)?)> {
            let _ = ($($p,)*);
            Err($crate::v2::Error::wrong_owner())
        }
    };
}

/// A method of a host trait: the receiver is the call ([`crate::v2::HostCall`]); a function
/// whose first parameter is a context gets it as `ctx`.
macro_rules! host_method {
    ({ $(#[$m:meta])* fn $f:ident plugin $($rest:tt)* }) => {
        $crate::v2::generate::method! { decl (&self) { $(#[$m])* fn $f $($rest)* } }
    };
    ({ $(#[$m:meta])* fn $f:ident ctx $($rest:tt)* }) => {
        $crate::v2::generate::method! { decl (&self, ctx: &mut $crate::context::CallCtx<'_, '_>) { $(#[$m])* fn $f $($rest)* } }
    };
}

/// The Rust result type, `()` for none.
#[doc(hidden)]
#[macro_export]
macro_rules! __v2_ret_or_unit {
    () => { () };
    ($($t:tt)+) => { $crate::__v2_rust_ret!($($t)+) };
}

/// The C function of a definition.
macro_rules! shim {
    (
        [$g:ident $r:ident $w:ident $h:ident] $f:ident [$($owner:tt)*]
        ( $first:ident $(, $p:ident : $pt:ident $(< $pa:ident >)? )* ) $(-> $rty:ident $(< $rarg:ident >)?)?
    ) => {
        #[allow(clippy::too_many_arguments, reason = "the C signature of the definition")]
        unsafe extern "C" fn $f(
            $first: $crate::v2::generate::first_ty!([$($owner)*] $first),
            $($p: $pt $(< $pa >)?,)*
            $(out: soulshale_abi::v2::OutParam<$rty $(< $rarg >)?>,)?
        ) -> soulshale_abi::v2::Status {
            $crate::v2::generate::run(|| {
                $(
                    #[allow(unused_unsafe, reason = "only some conversions read pointers")]
                    // SAFETY: the plugin's arguments are valid for the call.
                    let $p = $crate::v2::generate::conv!($pt $(< $pa >)?, $p)?;
                )*
                $crate::v2::generate::shim!(@owner [$g $r $w $h] [$($owner)*] $first out $f ($($p),*) [$($rty $(< $rarg >)?)?])
            })
        }
    };

    (@owner [$g:ident $r:ident $w:ident $h:ident] [global] $first:ident $out:ident $f:ident $args:tt $ret:tt) => {
        $crate::v2::global($first, |server, caller| {
            $crate::v2::generate::shim!(@call [<dyn $crate::v2::Server as $g>::$f] (server, caller) $out $args $ret)
        })
    };
    (@owner [$g:ident $r:ident $w:ident $h:ident] [read ($($s:ident),+)] $first:ident $out:ident $f:ident $args:tt $ret:tt) => {
        $crate::v2::read($first, $crate::v2::Subject::from(($($s),+)), |world| {
            $crate::v2::generate::shim!(@call [<dyn $crate::v2::WorldRead as $r>::$f] (world) $out $args $ret)
        })
    };
    (@owner [$g:ident $r:ident $w:ident $h:ident] [write ($($s:ident),+)] $first:ident $out:ident $f:ident $args:tt $ret:tt) => {
        $crate::v2::write($first, $crate::v2::Subject::from(($($s),+)), |world| {
            $crate::v2::generate::shim!(@call [<dyn $crate::v2::World as $w>::$f] (world) $out $args $ret)
        })
    };
    (@owner [$g:ident $r:ident $w:ident $h:ident] [host] $first:ident $out:ident $f:ident $args:tt $ret:tt) => {
        $crate::v2::generate::shim!(@host $h $first $first $out $f $args $ret)
    };
    (@host $h:ident plugin $first:ident $out:ident $f:ident $args:tt $ret:tt) => {
        $crate::v2::host($first, |call| {
            $crate::v2::generate::shim!(@call [<$crate::v2::HostCall<'_> as $h>::$f] (call) $out $args $ret)
        })
    };
    (@host $h:ident ctx $first:ident $out:ident $f:ident $args:tt $ret:tt) => {
        $crate::v2::host_ctx($first, |call, ctx| {
            $crate::v2::generate::shim!(@call [<$crate::v2::HostCall<'_> as $h>::$f] (call, ctx) $out $args $ret)
        })
    };

    (@call [$($callee:tt)*] ($($pre:ident),*) $out:ident ($($p:ident),*) []) => {
        $($callee)*($($pre,)* $($p,)*)
    };
    (@call [$($callee:tt)*] ($($pre:ident),*) $out:ident ($($p:ident),*) [Each<$et:ident>]) => {
        $crate::v2::generate::each($out, |sink| $($callee)*($($pre,)* $($p,)* sink))
    };
    (@call [$($callee:tt)*] ($($pre:ident),*) $out:ident ($($p:ident),*) [$($rty:tt)+]) => {
        $($callee)*($($pre,)* $($p,)*).and_then(|value| $crate::v2::generate::Deliver::deliver(value, $out))
    };
}

/// The C type of the first parameter: the calling plugin or the callback's context.
macro_rules! first_ty {
    ([global] $first:ident) => {
        soulshale_abi::v2::PluginId
    };
    ([host] plugin) => {
        soulshale_abi::v2::PluginId
    };
    ([host] ctx) => {
        soulshale_abi::v2::Ctx
    };
    ([$($owner:tt)*] $first:ident) => {
        soulshale_abi::v2::Ctx
    };
}

pub(crate) use {conv, first_ty, host_interface, host_method, method, shim, split, traits};

/// Implements a trait of an interface for a type with every function answering
/// `UNSUPPORTED`: for test fakes and hosts that offer only part of the API.
///
/// ```ignore
/// soulshale_plugin_host::unsupported!(
///     soulshale_abi::soulshale_bossbars, soulshale_abi::v2::bossbars,
///     global, v2::BossBarsGlobal, FakeServer
/// );
/// ```
#[macro_export]
macro_rules! unsupported {
    ($definition:path, $module:path, $owner:ident, $tr:path, $ty:ty) => {
        const _: () = {
            #[allow(
                unused_imports,
                clippy::wildcard_imports,
                reason = "the generated code names the definition's types"
            )]
            use soulshale_abi::v2::*;
            #[allow(
                unused_imports,
                clippy::wildcard_imports,
                reason = "the generated code names the definition's types"
            )]
            use $module::*;
    $definition!($crate::__v2_unsupported { $owner [$tr] [$ty] [] });
        };
    };
}

/// The callback of [`unsupported!`]: collects the functions of one owner, then implements them.
#[doc(hidden)]
#[macro_export]
macro_rules! __v2_unsupported {
    ($owner:ident $tr:tt $ty:tt [$($acc:tt)*] interface $table:ident { $($fns:tt)* }) => {
        $crate::__v2_unsupported! { @munch $owner $tr $ty [$($acc)*] $($fns)* }
    };
    (@munch $owner:ident $tr:tt $ty:tt [$($acc:tt)*]
        $(#[doc = $d:literal])* fn $f:ident ( $first:ident : $fty:ident $(, $p:ident : $pt:ident $(< $pa:ident >)? )* ) $(-> $rty:ident $(< $rarg:ident >)?)? [ $kind:ident $($s:tt)* ];
        $($rest:tt)*
    ) => {
        $crate::__v2_unsupported! { @pick $owner $kind $tr $ty [$($acc)*] { fn $f ( $($p : $pt $(< $pa >)?),* ) $(-> $rty $(< $rarg >)?)? } $($rest)* }
    };
    (@munch $owner:ident [$($tr:tt)*] [$($ty:tt)*] [$($acc:tt)*]) => {
        impl $($tr)* for $($ty)* {
            $( $crate::__v2_unsupported! { @method $owner $acc } )*
        }
    };
    (@pick global global $tr:tt $ty:tt [$($acc:tt)*] $f:tt $($rest:tt)*) => {
        $crate::__v2_unsupported! { @munch global $tr $ty [$($acc)* $f] $($rest)* }
    };
    (@pick read read $tr:tt $ty:tt [$($acc:tt)*] $f:tt $($rest:tt)*) => {
        $crate::__v2_unsupported! { @munch read $tr $ty [$($acc)* $f] $($rest)* }
    };
    (@pick write write $tr:tt $ty:tt [$($acc:tt)*] $f:tt $($rest:tt)*) => {
        $crate::__v2_unsupported! { @munch write $tr $ty [$($acc)* $f] $($rest)* }
    };
    (@pick $owner:ident $other:ident $tr:tt $ty:tt [$($acc:tt)*] $f:tt $($rest:tt)*) => {
        $crate::__v2_unsupported! { @munch $owner $tr $ty [$($acc)*] $($rest)* }
    };
    (@method global { fn $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) $(-> $($ret:tt)+)? }) => {
        $crate::__v2_unsupported! { @body (&self, _: &$crate::v2::Caller<'_>) $f ( $($p : $pt $(< $pa >)?),* ) $(-> $($ret)+)? }
    };
    (@method read { fn $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) $(-> $($ret:tt)+)? }) => {
        $crate::__v2_unsupported! { @body (&self) $f ( $($p : $pt $(< $pa >)?),* ) $(-> $($ret)+)? }
    };
    (@method write { fn $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) $(-> $($ret:tt)+)? }) => {
        $crate::__v2_unsupported! { @body (&mut self) $f ( $($p : $pt $(< $pa >)?),* ) $(-> $($ret)+)? }
    };
    (@body ($($recv:tt)*) $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) -> Each<$et:ident>) => {
        fn $f($($recv)*, $(_: $crate::__v2_rust_ty!($pt $(< $pa >)?),)* _: &mut dyn FnMut(&$et)) -> $crate::v2::Result<()> {
            Err($crate::v2::Error::unsupported())
        }
    };
    (@body ($($recv:tt)*) $f:ident ( $($p:ident : $pt:ident $(< $pa:ident >)?),* ) $(-> $rty:ident $(< $rarg:ident >)?)?) => {
        fn $f($($recv)*, $(_: $crate::__v2_rust_ty!($pt $(< $pa >)?),)*) -> $crate::v2::Result<$crate::__v2_ret_or_unit!($($rty $(< $rarg >)?)?)> {
            Err($crate::v2::Error::unsupported())
        }
    };
}
