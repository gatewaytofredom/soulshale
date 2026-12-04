//! The batch block functions of ABI 1.26: whole chunk sections read and written as palette
//! and indices, on the world's owner, from its callbacks at once or queued from plugin threads.

use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;

use soulshale_abi::{self as abi, Status, status};

use super::{guard, with_owned, write_sink};
use crate::{Inner, SendPtr, v2};

/// Blocks of a section.
const VOLUME: usize = 4096;
/// Biome cells of a section.
const BIOMES: usize = 64;
/// The most sections one call covers (a world is at most 4064 blocks high).
const MAX_SECTIONS: u32 = 254;

/// `chunk_read` (ABI 1.26).
pub(crate) unsafe extern "C" fn chunk_read(
    id: abi::PluginId,
    raw: *mut abi::Context,
    world: u32,
    data: *mut abi::ChunkData,
) -> Status {
    guard(|| {
        // SAFETY: the plugin passes a valid record or null, valid for the call.
        let Some(sink) = (unsafe { header(data) }).map(|d| d.block_entities_out) else {
            return status::INVALID_ARGUMENT;
        };
        let data = SendPtr(data.cast());
        let (s, bytes) = run(id, raw, world, move |w| {
            let data = data;
            // SAFETY: checked by `header`; the calling thread waits until this returns.
            read(w, unsafe { &mut *data.0.cast::<abi::ChunkData>() })
        });
        match bytes {
            Some(bytes) if s == status::OK && !sink.is_null() => write_sink(sink, &bytes),
            _ => s,
        }
    })
}

/// `chunk_write` (ABI 1.26).
pub(crate) unsafe extern "C" fn chunk_write(
    id: abi::PluginId,
    raw: *mut abi::Context,
    world: u32,
    data: *mut abi::ChunkData,
) -> Status {
    guard(|| {
        // SAFETY: as in `chunk_read`.
        if unsafe { header(data) }.is_none() {
            return status::INVALID_ARGUMENT;
        }
        let data = SendPtr(data.cast());
        run(id, raw, world, move |w| {
            let data = data;
            // SAFETY: as in `chunk_read`.
            (
                write(w, unsafe { &mut *data.0.cast::<abi::ChunkData>() }),
                None,
            )
        })
        .0
    })
}

/// The record behind `data` if its header is valid.
///
/// # Safety
///
/// `data` must be null or point to a record the plugin keeps valid for the call.
unsafe fn header<'a>(data: *mut abi::ChunkData) -> Option<&'a mut abi::ChunkData> {
    // SAFETY: guaranteed by the caller.
    let data = unsafe { data.as_mut() }?;
    let stride = data.section_stride as usize;
    let valid = data.size as usize >= size_of::<abi::ChunkData>()
        && stride >= size_of::<abi::ChunkSection>()
        && stride.is_multiple_of(align_of::<abi::ChunkSection>())
        && data.section_count <= MAX_SECTIONS
        && (data.section_count == 0 || !data.sections.is_null())
        && data.flags & !(abi::batch_flag::LOAD | abi::batch_flag::UPDATE) == 0;
    valid.then_some(data)
}

/// Runs a v1 batch call on the world's owner ([`run_on_owner`]).
fn run(
    id: abi::PluginId,
    raw: *mut abi::Context,
    world: u32,
    f: impl FnOnce(&mut dyn crate::v2::World) -> (Status, Option<Vec<u8>>) + Send + 'static,
) -> (Status, Option<Vec<u8>>) {
    run_on_owner(id, raw, world, move |w| Ok(f(w))).unwrap_or_else(|e| (e.code, None))
}

/// Runs `f` on the world's owner: at once with a context that owns the world, else queued
/// from a thread outside plugin callbacks, waiting for it.
pub(crate) fn run_on_owner<R: Send + 'static>(
    id: abi::PluginId,
    raw: *mut abi::Context,
    world: u32,
    f: impl FnOnce(&mut dyn crate::v2::World) -> v2::Result<R> + Send + 'static,
) -> v2::Result<R> {
    let Some((inner, _plugin)) = Inner::resolve(id) else {
        return Err(v2::Error::invalid("unknown plugin id"));
    };
    if !raw.is_null() {
        let mut out = Err(v2::Error::code(status::ERROR));
        let s = with_owned(raw, world, |w| {
            out = f(w);
            status::OK
        });
        return if s == status::OK {
            out
        } else {
            Err(v2::Error::code(s))
        };
    }
    // Waiting inside a callback could deadlock: its thread may own a world or a plugin's lock
    // the target world's owner needs.
    if crate::crash::in_plugin_call() {
        return Err(v2::Error::new(
            status::WRONG_OWNER,
            "a queued batch call cannot wait inside a plugin callback",
        ));
    }
    let server = inner.server().ok_or_else(v2::Error::wrong_phase)?;
    let (tx, rx) = mpsc::sync_channel(1);
    let task = Box::new(move |w: &mut dyn crate::v2::World| {
        let result = panic::catch_unwind(AssertUnwindSafe(|| f(w))).unwrap_or_else(|_| {
            log::error!("A batch block call panicked on the world's owner; it failed");
            Err(v2::Error::code(status::ERROR))
        });
        let _ = tx.send(result);
    });
    if !server.run_on_world(world, task) {
        return Err(v2::Error::not_found("the world is not loaded"));
    }
    // The task holds the sender: it answers, or it is dropped unrun (the world unloaded).
    rx.recv()
        .unwrap_or_else(|_| Err(v2::Error::not_found("the world was unloaded")))
}

/// The section records of `data`.
fn sections(data: &mut abi::ChunkData) -> impl Iterator<Item = &mut abi::ChunkSection> {
    let (base, stride) = (data.sections.cast::<u8>(), data.section_stride as usize);
    (0..data.section_count as usize).map(move |i| {
        // SAFETY: checked by `header`: `section_count` records of `stride` bytes, aligned.
        unsafe { &mut *base.add(i * stride).cast::<abi::ChunkSection>() }
    })
}

/// Collects bytes into the `Vec<u8>` behind `state`.
unsafe extern "C" fn collect(state: *mut std::ffi::c_void, bytes: abi::Bytes) {
    // SAFETY: `state` is the vector of the running call; the bytes are valid for the call.
    unsafe {
        let out = &mut *state.cast::<Vec<u8>>();
        if bytes.len > 0 && !bytes.ptr.is_null() {
            out.extend_from_slice(std::slice::from_raw_parts(bytes.ptr, bytes.len));
        }
    }
}

/// `n` entries at `ptr`, none for a null pointer.
fn items<T>(ptr: *mut T, n: usize) -> abi::v2::ItemsMut<T> {
    abi::v2::ItemsMut {
        ptr,
        len: if ptr.is_null() { 0 } else { n },
    }
}

/// The ABI 2 record of a v1 batch: the same sections (palettes of 4096 entries in reads,
/// `palette_len` entries in writes) and the block entities into `collected`.
fn v2_record(
    data: &mut abi::ChunkData,
    reading: bool,
    sink: *const abi::ByteSink,
) -> Result<
    (
        abi::v2::chunks::ChunkData,
        Vec<abi::v2::chunks::ChunkSection>,
    ),
    Status,
> {
    let mut list = Vec::with_capacity(data.section_count as usize);
    for section in sections(data) {
        let len = if reading {
            VOLUME
        } else {
            section.palette_len as usize
        };
        if (reading && section.indices.is_null())
            || len > VOLUME
            || (len > 0 && section.palette.is_null())
        {
            return Err(status::INVALID_ARGUMENT);
        }
        list.push(abi::v2::chunks::ChunkSection {
            size: v2::table_size::<abi::v2::chunks::ChunkSection>(),
            y: section.y,
            palette: items(section.palette, len),
            palette_len: 0,
            indices: items(section.indices, VOLUME),
            biomes: items(section.biomes, BIOMES),
        });
    }
    let record = abi::v2::chunks::ChunkData {
        size: v2::table_size::<abi::v2::chunks::ChunkData>(),
        x: data.x,
        z: data.z,
        flags: data.flags,
        sections: abi::v2::ItemsMut {
            ptr: list.as_mut_ptr(),
            len: list.len(),
        },
        block_entities_out: sink,
        block_entities_in: data.block_entities_in,
        changed: 0,
    };
    Ok((record, list))
}

fn read(w: &mut dyn crate::v2::World, data: &mut abi::ChunkData) -> (Status, Option<Vec<u8>>) {
    let mut collected = Vec::new();
    let sink = abi::ByteSink {
        size: abi::size_of::<abi::ByteSink>(),
        state: std::ptr::from_mut(&mut collected).cast(),
        write: collect,
    };
    let wanted = !data.block_entities_out.is_null();
    let sink_ptr = if wanted {
        std::ptr::from_ref(&sink)
    } else {
        std::ptr::null()
    };
    let (mut record, mut list) = match v2_record(data, true, sink_ptr) {
        Ok(r) => r,
        Err(s) => return (s, None),
    };
    let world = w;
    let handle = world.handle();
    if let Err(e) = v2::ChunksWrite::read(world, handle, &mut record) {
        return (super::worlds::v1_status(&e), None);
    }
    list.truncate(record.sections.len);
    for (section, written) in sections(data).zip(&list) {
        section.palette_len = written.palette_len;
    }
    (status::OK, wanted.then_some(collected))
}

fn write(w: &mut dyn crate::v2::World, data: &mut abi::ChunkData) -> Status {
    let (mut record, _list) = match v2_record(data, false, std::ptr::null()) {
        Ok(r) => r,
        Err(s) => return s,
    };
    let world = w;
    let handle = world.handle();
    match v2::ChunksWrite::write(world, handle, &mut record) {
        Ok(()) => {
            data.changed = record.changed;
            status::OK
        }
        Err(e) => super::worlds::v1_status(&e),
    }
}
