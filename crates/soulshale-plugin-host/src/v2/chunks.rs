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

use soulshale_abi as v1;
use soulshale_abi::v2::status;

use crate::v2::generate::items_mut_arg;
use crate::v2::{Error, HostCall, Result};

/// Blocks of a section.
const VOLUME: usize = 4096;
/// Biome cells of a section.
const BIOMES: usize = 64;

/// The ABI 1 records of `data`'s sections, checked for a read or a write.
fn v1_sections(data: &ChunkData, read: bool) -> Result<Vec<v1::ChunkSection>> {
    // SAFETY: the plugin passes sections valid for the call.
    let sections = unsafe { items_mut_arg(data.sections) };
    sections
        .iter_mut()
        .map(|section| {
            let ok = section.size as usize >= size_of::<ChunkSection>()
                && (section.biomes.len == 0 || section.biomes.len >= BIOMES)
                && if read {
                    section.palette.len >= VOLUME && section.indices.len >= VOLUME
                } else {
                    (1..=VOLUME).contains(&section.palette.len)
                        && (section.indices.len == 0 || section.indices.len >= VOLUME)
                };
            if !ok {
                return Err(Error::invalid("a section's arrays are too small"));
            }
            let ptr_or_null =
                |len: usize, ptr: *mut u32| if len == 0 { std::ptr::null_mut() } else { ptr };
            Ok(v1::ChunkSection {
                y: section.y,
                palette_len: u32::try_from(section.palette.len).unwrap_or(u32::MAX),
                palette: section.palette.ptr,
                indices: if section.indices.len == 0 {
                    std::ptr::null_mut()
                } else {
                    section.indices.ptr
                },
                biomes: ptr_or_null(section.biomes.len, section.biomes.ptr),
            })
        })
        .collect()
}

/// Runs an ABI 1 batch call (`chunk_read` or `chunk_write`) for an ABI 2 record, queued to the
/// world's owner; copies back what it wrote.
fn queued(
    call: &HostCall<'_>,
    world: WorldHandle,
    data: &mut ChunkData,
    read: bool,
    f: unsafe extern "C" fn(PluginId, *mut v1::Context, u32, *mut v1::ChunkData) -> v1::Status,
) -> Result<()> {
    if (data.size as usize) < size_of::<ChunkData>() {
        return Err(Error::invalid("the chunk data record is too small"));
    }
    let mut sections = v1_sections(data, read)?;
    let mut record = v1::ChunkData {
        size: v1::size_of::<v1::ChunkData>(),
        x: data.x,
        z: data.z,
        flags: data.flags,
        sections: sections.as_mut_ptr(),
        section_count: u32::try_from(sections.len())
            .map_err(|_| Error::invalid("too many sections"))?,
        section_stride: v1::size_of::<v1::ChunkSection>(),
        block_entities_out: data.block_entities_out,
        block_entities_in: data.block_entities_in,
        changed: 0,
    };
    // SAFETY: the record and its arrays are valid for the call; no context: queued.
    let s = unsafe {
        f(
            call.plugin.abi_id,
            std::ptr::null_mut(),
            world.index,
            &raw mut record,
        )
    };
    if s != status::OK {
        return Err(Error::code(s));
    }
    data.changed = record.changed;
    if read {
        // SAFETY: as in `v1_sections`.
        let out = unsafe { items_mut_arg(data.sections) };
        for (section, read) in out.iter_mut().zip(&sections) {
            section.palette_len = read.palette_len;
        }
    }
    Ok(())
}

impl ChunksHost for HostCall<'_> {
    fn read_queued(&self, world: WorldHandle, data: &mut ChunkData) -> Result<()> {
        queued(self, world, data, true, crate::api::batch::chunk_read)
    }

    fn write_queued(&self, world: WorldHandle, data: &mut ChunkData) -> Result<()> {
        queued(self, world, data, false, crate::api::batch::chunk_write)
    }
}
