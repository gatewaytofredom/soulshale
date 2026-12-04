//! `soulshale.chunks`: the host side of [`soulshale_abi::v2::chunks`].

#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the types of the definition"
)]
use soulshale_abi::v2::chunks::*;
#[allow(unused_imports, reason = "the definition names some of them")]
use soulshale_abi::v2::{
    Aabb, BlockBox, BlockPos, BlockState, Bool, Bytes, Ctx, DataValue, Each, In, InOut, ItemStack,
    Items, ItemsMut, Key, Location, Opt, Owner, PluginId, Ptr, Str, Text, Uuid, Value, Vec3,
    WorldHandle,
};

soulshale_abi::soulshale_chunks!(crate::v2::generate::host_interface {
    global ChunksGlobal, read ChunksRead, write ChunksWrite, host ChunksHost;
});

impl ChunksHost for crate::v2::HostCall<'_> {
    fn read_queued(&self, world: WorldHandle, data: &mut ChunkData) -> crate::v2::Result<()> {
        queued(self, world, data, |w, world, data| {
            crate::v2::ChunksWrite::read(w, world, data)
        })
    }

    fn write_queued(&self, world: WorldHandle, data: &mut ChunkData) -> crate::v2::Result<()> {
        queued(self, world, data, |w, world, data| {
            crate::v2::ChunksWrite::write(w, world, data)
        })
    }
}

/// Runs a batch call on the world's owner from a plugin thread, waiting for it.
fn queued(
    call: &crate::v2::HostCall<'_>,
    world: WorldHandle,
    data: &mut ChunkData,
    f: fn(&mut dyn crate::v2::World, WorldHandle, &mut ChunkData) -> crate::v2::Result<()>,
) -> crate::v2::Result<()> {
    let data = crate::SendPtr(std::ptr::from_mut(data).cast());
    crate::api::batch::run_on_owner(
        call.plugin.abi_id,
        std::ptr::null_mut(),
        world.index,
        move |w| {
            let data = data;
            let w = w.v2();
            if !w.owns(&crate::v2::Subject::World(world)) {
                return Err(crate::v2::Error::not_found("the world handle is stale"));
            }
            // SAFETY: the plugin's record is valid for its call, whose thread waits until this
            // returns.
            f(w, world, unsafe { &mut *data.0.cast::<ChunkData>() })
        },
    )
}

/// Block states and indices of a section; biomes of a section.
const VOLUME: usize = 4096;
const BIOMES: usize = 64;
/// The most sections a batch covers.
const MAX_SECTIONS: usize = 254;
/// The most block entity bytes a batch write takes.
const MAX_BLOCK_ENTITY_BYTES: usize = 1 << 26;
const BLOCK_ENTITIES: &str = "block_entities";

/// The sections of a batch record, checked.
///
/// # Safety
/// `data` comes from a plugin call: its pointers are valid for the call.
unsafe fn sections<'a>(data: &ChunkData) -> crate::v2::Result<&'a mut [ChunkSection]> {
    use crate::v2::Error;
    let known = batch_flag::LOAD | batch_flag::UPDATE;
    if (data.size as usize) < size_of::<ChunkData>()
        || data.flags & !known != 0
        || data.sections.len > MAX_SECTIONS
    {
        return Err(Error::invalid("invalid chunk batch record"));
    }
    // SAFETY: guaranteed by the caller.
    let sections = unsafe { crate::v2::generate::items_mut_arg(data.sections) };
    if sections
        .iter()
        .any(|s| (s.size as usize) < size_of::<ChunkSection>())
    {
        return Err(Error::invalid("invalid chunk section record"));
    }
    Ok(sections)
}

/// A slice of `len` entries a plugin passes, `None` when it passes none; refused when it has
/// another length.
///
/// # Safety
/// As [`sections`].
unsafe fn exact<'a, T>(
    items: ItemsMut<T>,
    len: usize,
    what: &'static str,
) -> crate::v2::Result<Option<&'a mut [T]>> {
    // SAFETY: guaranteed by the caller.
    let slice = unsafe { crate::v2::generate::items_mut_arg(items) };
    match slice.len() {
        0 => Ok(None),
        n if n == len => Ok(Some(slice)),
        _ => Err(crate::v2::Error::invalid(what)),
    }
}

/// `chunks.read`: turns a plugin's record into a [`crate::ChunkRead`], lets `read` fill it and
/// writes back the palette lengths and the block entities.
///
/// # Safety
/// `data` comes from a plugin call: its pointers are valid for the call.
pub unsafe fn read_batch(
    data: &mut ChunkData,
    read: impl FnOnce(&mut crate::ChunkRead<'_>) -> crate::v2::Result<()>,
) -> crate::v2::Result<()> {
    use crate::v2::Error;
    // SAFETY: guaranteed by the caller.
    let sections = unsafe { sections(data) }?;
    let mut batch = crate::ChunkRead {
        x: data.x,
        z: data.z,
        load: data.flags & batch_flag::LOAD != 0,
        sections: Vec::with_capacity(sections.len()),
        block_entities: (!data.block_entities_out.is_null()).then(Vec::new),
    };
    let mut lens = Vec::with_capacity(sections.len());
    for section in sections.iter() {
        // SAFETY: guaranteed by the caller; every section's arrays are its own.
        let palette = unsafe { crate::v2::generate::items_mut_arg(section.palette) };
        // SAFETY: as above.
        let (indices, biomes) = unsafe {
            (
                exact(section.indices, VOLUME, "a section needs 4096 indices")?,
                exact(section.biomes, BIOMES, "a section has 64 biomes")?,
            )
        };
        let (Some(indices), true) = (indices, palette.len() >= VOLUME) else {
            return Err(Error::invalid(
                "a read needs room for 4096 palette entries and 4096 indices",
            ));
        };
        batch.sections.push(crate::SectionRead {
            y: section.y,
            palette,
            palette_len: 0,
            indices,
            biomes,
        });
    }
    read(&mut batch)?;
    lens.extend(batch.sections.iter().map(|s| s.palette_len));
    for (section, len) in sections.iter_mut().zip(lens) {
        section.palette_len = len;
    }
    let Some(list) = batch.block_entities else {
        return Ok(());
    };
    let mut root = soulshale_nbt::Compound::new();
    root.insert(
        BLOCK_ENTITIES,
        soulshale_nbt::Tag::List(soulshale_nbt::List(
            list.into_iter().map(soulshale_nbt::Tag::Compound).collect(),
        )),
    );
    let mut out = Vec::new();
    soulshale_nbt::write::write_named("", &root, &mut out).map_err(|_| {
        Error::new(
            soulshale_abi::v2::status::ERROR,
            "cannot write block entity NBT",
        )
    })?;
    crate::v2::generate::Deliver::deliver(out, data.block_entities_out)
}

/// `chunks.write`: turns a plugin's record into a [`crate::ChunkWrite`], lets `write` apply it
/// and writes back the number of changed blocks.
///
/// # Safety
/// As [`read_batch`].
pub unsafe fn write_batch(
    data: &mut ChunkData,
    write: impl FnOnce(&crate::ChunkWrite<'_>) -> crate::v2::Result<u32>,
) -> crate::v2::Result<()> {
    use crate::v2::Error;
    // SAFETY: guaranteed by the caller.
    let sections = unsafe { sections(data) }?;
    let mut batch = crate::ChunkWrite {
        x: data.x,
        z: data.z,
        load: data.flags & batch_flag::LOAD != 0,
        update: data.flags & batch_flag::UPDATE != 0,
        sections: Vec::with_capacity(sections.len()),
        block_entities: Vec::new(),
    };
    for section in sections.iter() {
        // SAFETY: guaranteed by the caller.
        let palette: &[u32] = unsafe { crate::v2::generate::items_mut_arg(section.palette) };
        // SAFETY: as above.
        let (indices, biomes) = unsafe {
            (
                exact(section.indices, VOLUME, "a section has 4096 indices")?,
                exact(section.biomes, BIOMES, "a section has 64 biomes")?,
            )
        };
        if palette.len() > VOLUME
            || indices
                .as_deref()
                .is_some_and(|i| i.iter().any(|&i| usize::from(i) >= palette.len()))
        {
            return Err(Error::invalid("an index is outside the palette"));
        }
        batch.sections.push(crate::SectionWrite {
            y: section.y,
            palette,
            indices: indices.map(|i| &*i),
            biomes: biomes.map(|b| &*b),
        });
    }
    // SAFETY: guaranteed by the caller.
    let bytes = unsafe { crate::v2::generate::bytes_arg(data.block_entities_in) };
    if bytes.len() > MAX_BLOCK_ENTITY_BYTES {
        return Err(Error::new(
            soulshale_abi::v2::status::LIMIT,
            "too many block entity bytes",
        ));
    }
    if !bytes.is_empty() {
        let mut input = bytes;
        let mut budget = soulshale_nbt::Budget::file();
        let mut root = soulshale_nbt::read::read_named(&mut input, &mut budget)
            .map_err(|_| Error::invalid("the block entities are no NBT"))?;
        match root.remove(BLOCK_ENTITIES) {
            Some(soulshale_nbt::Tag::List(list)) => {
                for tag in list.0 {
                    let soulshale_nbt::Tag::Compound(c) = tag else {
                        return Err(Error::invalid("a block entity is no compound"));
                    };
                    batch.block_entities.push(c);
                }
            }
            None => {}
            Some(_) => return Err(Error::invalid("block_entities is no list")),
        }
    }
    data.changed = write(&batch)?;
    Ok(())
}

/// Captures plugins may hold at once: a plugin that never completes its captures cannot grow
/// the host's memory without bound.
const MAX_CAPTURES: usize = 1 << 16;

/// Chunks captured on their world's owner (`chunks.capture`) until a plugin thread completes
/// them (`chunks.capture_nbt`), by handle.
static CAPTURES: std::sync::Mutex<Option<Captures>> = std::sync::Mutex::new(None);

/// The open captures and the last handle given out.
type Captures = (
    u64,
    std::collections::HashMap<u64, Box<dyn crate::ChunkCaptured>>,
);

/// Keeps a capture for its completion; its handle.
pub fn add_capture(capture: Box<dyn crate::ChunkCaptured>) -> crate::v2::Result<u64> {
    let mut captures = CAPTURES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (next, map) = captures.get_or_insert_with(Default::default);
    if map.len() >= MAX_CAPTURES {
        return Err(crate::v2::Error::new(
            soulshale_abi::v2::status::LIMIT,
            "too many open chunk captures",
        ));
    }
    *next = next.wrapping_add(1).max(1);
    map.insert(*next, capture);
    Ok(*next)
}

/// Takes a capture by its handle.
pub fn take_capture(handle: u64) -> Option<Box<dyn crate::ChunkCaptured>> {
    CAPTURES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_mut()
        .and_then(|(_, map)| map.remove(&handle))
}
