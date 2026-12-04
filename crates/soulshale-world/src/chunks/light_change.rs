//! The light sections of full chunks that changed, for the light update packets.

use soulshale_base::ChunkPos;
use soulshale_base::hash::FxHashMap;
use soulshale_chunk::light::{ChunkLight, LightNibbles};
use soulshale_chunk::packet::SectionMask;

/// The light sections of a chunk that changed: bit `i` is light section `i` (one below the
/// lowest block section first).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LightChange {
    /// Changed sky light sections.
    pub sky: SectionMask,
    /// Changed block light sections.
    pub block: SectionMask,
    /// Which light write of the world changed the chunk last (increasing from 1; 0 = none):
    /// a client that got the chunk encoded at this stamp has this light already.
    pub stamp: u64,
}

impl LightChange {
    /// Every section changed.
    pub const ALL: LightChange = LightChange {
        sky: SectionMask([u64::MAX; 4]),
        block: SectionMask([u64::MAX; 4]),
        stamp: 0,
    };

    /// The sections that differ between two light states of a chunk.
    pub fn between(old: &ChunkLight, new: &ChunkLight) -> LightChange {
        let diff = |a: &[LightNibbles], b: &[LightNibbles]| {
            let mut mask = SectionMask::default();
            for index in 0..a.len().max(b.len()).min(256) {
                if a.get(index) != b.get(index) {
                    mask.set(index);
                }
            }
            mask
        };
        LightChange {
            sky: diff(old.sky(), new.sky()),
            block: diff(old.block(), new.block()),
            stamp: 0,
        }
    }

    /// No section changed.
    pub fn is_empty(&self) -> bool {
        self.sky.is_empty() && self.block.is_empty()
    }

    /// Adds the sections of `other` (and its later stamp).
    pub fn add(&mut self, other: &LightChange) {
        for i in 0..4 {
            self.sky.0[i] |= other.sky.0[i];
            self.block.0[i] |= other.block.0[i];
        }
        self.stamp = self.stamp.max(other.stamp);
    }
}

/// Adds a light change of a full chunk for the light update packets, stamped as the world's
/// next light write.
pub(super) fn note_light(
    changes: &mut FxHashMap<ChunkPos, LightChange>,
    stamp: &mut u64,
    pos: ChunkPos,
    change: &LightChange,
) {
    *stamp += 1;
    let entry = changes.entry(pos).or_default();
    entry.add(change);
    entry.stamp = *stamp;
}
