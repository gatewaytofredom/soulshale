//! `soulshale.blocks` for plugins (ABI 2): block states by their run-scoped numeric ids, boxes
//! of states, block entities, biomes and light.

use soulshale_abi::v2::blocks::{Light, block_limits, set_mode};
use soulshale_abi::v2::{BlockBox, BlockPos, BlockState, Key, WorldHandle, block_state, status};
use soulshale_nbt::Tag;
use soulshale_plugin_host::SetMode;
use soulshale_plugin_host::v2::{
    BlocksGlobal, BlocksRead, BlocksWrite, Caller, Error, Result, keys,
};

use super::{
    LevelView, PluginWorld, ReadWorld, Services, biomes_light, block_spawn, parse_state, state_text,
};

/// The longest SNBT text a plugin passes.
const MAX_SNBT: usize = 1 << 21;

/// A block state id from a plugin, if it is one.
pub(super) fn plugin_state(state: u32) -> Option<soulshale_data::block::BlockState> {
    let state = soulshale_data::block::BlockState(u16::try_from(state).ok()?);
    state.is_valid().then_some(state)
}

/// The `setBlock` flags of a plugin's block change.
pub(super) fn set_flags(mode: SetMode) -> u32 {
    use soulshale_game::level::update;
    match mode {
        SetMode::Update => update::ALL,
        SetMode::NoPhysics => update::CLIENTS | update::KNOWN_SHAPE,
    }
}

/// A state id a plugin passes, checked.
fn state(state: BlockState) -> Result<soulshale_data::block::BlockState> {
    plugin_state(state).ok_or_else(|| Error::invalid("unknown block state id"))
}

/// The update mode of a change.
fn mode(mode: u32) -> Result<SetMode> {
    match mode {
        set_mode::UPDATE => Ok(SetMode::Update),
        set_mode::NO_PHYSICS => Ok(SetMode::NoPhysics),
        _ => Err(Error::invalid("unknown set mode")),
    }
}

/// A box a plugin passes as the host's type, with its volume: ordered and at most
/// [`block_limits::MAX_BOX_VOLUME`] blocks.
fn checked_box(area: BlockBox) -> Result<(soulshale_plugin_host::BlockBox, usize)> {
    let (min, max) = (area.min, area.max);
    let size = |lo: i32, hi: i32| (hi >= lo).then(|| u64::from(hi.abs_diff(lo)) + 1);
    let volume = size(min.x, max.x)
        .zip(size(min.y, max.y))
        .zip(size(min.z, max.z))
        .map(|((x, y), z)| x * y * z)
        .filter(|&v| v <= u64::from(block_limits::MAX_BOX_VOLUME))
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| Error::invalid("the box is not ordered or too large"))?;
    let area = soulshale_plugin_host::BlockBox {
        min: [min.x, min.y, min.z],
        max: [max.x, max.y, max.z],
    };
    Ok((area, volume))
}

fn not_loaded() -> Error {
    Error::new(status::NOT_LOADED, "the chunk is not loaded")
}

/// A plugin's SNBT compound (empty text: an empty compound).
fn snbt(text: &str) -> Result<soulshale_nbt::Compound> {
    if text.len() > MAX_SNBT {
        return Err(Error::new(status::LIMIT, "the SNBT text is too long"));
    }
    if text.trim().is_empty() {
        return Ok(soulshale_nbt::Compound::new());
    }
    soulshale_nbt::snbt::parse_compound(text).map_err(|e| Error::invalid(format!("SNBT: {e}")))
}

impl BlocksGlobal for Services {
    fn parse_state(&self, _caller: &Caller<'_>, text: &str) -> Result<BlockState> {
        parse_state(text)
            .map(|s| u32::from(s.0))
            .ok_or_else(|| Error::invalid(format!("unknown block state {text}")))
    }

    fn state_text(&self, _caller: &Caller<'_>, state: BlockState) -> Result<String> {
        self::state(state).map(state_text)
    }

    fn state_type(&self, _caller: &Caller<'_>, state: BlockState) -> Result<Key> {
        keys::intern(self::state(state)?.block().name())
    }
}

fn get(w: &impl ReadWorld, pos: BlockPos) -> Result<BlockState> {
    w.level()?
        .loaded_block(soulshale_base::BlockPos::new(pos.x, pos.y, pos.z))
        .map(|s| u32::from(s.0))
        .ok_or_else(not_loaded)
}

fn get_box(w: &impl ReadWorld, area: BlockBox, out: &mut [BlockState]) -> Result<()> {
    let (area, volume) = checked_box(area)?;
    let out = out
        .get_mut(..volume)
        .ok_or_else(|| Error::invalid("the output has less room than the box's volume"))?;
    let level = w.level()?;
    for ([x, y, z], slot) in area.positions().zip(out) {
        *slot = level
            .loaded_block(soulshale_base::BlockPos::new(x, y, z))
            .map_or(block_state::NONE, |s| u32::from(s.0));
    }
    Ok(())
}

fn entity_nbt(w: &impl ReadWorld, pos: BlockPos) -> Result<String> {
    let nbt = block_spawn::block_entity_nbt(w, [pos.x, pos.y, pos.z])?;
    Ok(soulshale_nbt::snbt::to_string(&Tag::Compound(nbt)))
}

fn biome(w: &impl ReadWorld, pos: BlockPos) -> Result<Key> {
    keys::intern(&biomes_light::biome(w, [pos.x, pos.y, pos.z])?)
}

fn light(w: &impl ReadWorld, pos: BlockPos) -> Result<Light> {
    let (sky, block) = biomes_light::light(w, [pos.x, pos.y, pos.z])?;
    Ok(Light { sky, block })
}

macro_rules! blocks_read {
    ($ty:ty) => {
        impl BlocksRead for $ty {
            fn get(&self, _world: WorldHandle, pos: BlockPos) -> Result<BlockState> {
                get(self, pos)
            }

            fn get_box(
                &self,
                _world: WorldHandle,
                area: BlockBox,
                out: &mut [BlockState],
            ) -> Result<()> {
                get_box(self, area, out)
            }

            fn entity_nbt(&self, _world: WorldHandle, pos: BlockPos) -> Result<String> {
                entity_nbt(self, pos)
            }

            fn biome(&self, _world: WorldHandle, pos: BlockPos) -> Result<Key> {
                biome(self, pos)
            }

            fn light(&self, _world: WorldHandle, pos: BlockPos) -> Result<Light> {
                light(self, pos)
            }
        }
    };
}

blocks_read!(PluginWorld<'_>);
blocks_read!(LevelView<'_>);

impl BlocksWrite for PluginWorld<'_> {
    fn set(
        &mut self,
        _world: WorldHandle,
        pos: BlockPos,
        state: BlockState,
        mode: u32,
    ) -> Result<bool> {
        let (state, flags) = (self::state(state)?, set_flags(self::mode(mode)?));
        let pos = soulshale_base::BlockPos::new(pos.x, pos.y, pos.z);
        let level = self.0.level_mut();
        if !level.is_loaded(pos) {
            return Err(not_loaded());
        }
        Ok(level.set_block(pos, state, flags))
    }

    fn set_box(
        &mut self,
        _world: WorldHandle,
        area: BlockBox,
        states: &[BlockState],
        mode: u32,
    ) -> Result<u64> {
        let (area, volume) = checked_box(area)?;
        let flags = set_flags(self::mode(mode)?);
        if states.len() != volume {
            return Err(Error::invalid("the states do not match the box's volume"));
        }
        if states
            .iter()
            .any(|&s| s != block_state::NONE && plugin_state(s).is_none())
        {
            return Err(Error::invalid("unknown block state id"));
        }
        let level = self.0.level_mut();
        let mut changed = 0;
        for ([x, y, z], &state) in area.positions().zip(states) {
            let pos = soulshale_base::BlockPos::new(x, y, z);
            if let Some(state) = plugin_state(state)
                && level.is_loaded(pos)
                && level.set_block(pos, state, flags)
            {
                changed += 1;
            }
        }
        Ok(changed)
    }

    fn merge_entity_nbt(&mut self, _world: WorldHandle, pos: BlockPos, text: &str) -> Result<()> {
        let nbt = snbt(text)?;
        Ok(block_spawn::merge_block_entity_nbt(
            self,
            [pos.x, pos.y, pos.z],
            &nbt,
        )?)
    }

    fn set_biome(&mut self, _world: WorldHandle, area: BlockBox, biome: Key) -> Result<()> {
        let (area, _) = checked_box(area)?;
        Ok(biomes_light::set_biome(self, area, keys::require(biome)?)?)
    }
}

impl BlocksWrite for LevelView<'_> {}
