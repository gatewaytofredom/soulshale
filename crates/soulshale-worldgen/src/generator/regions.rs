//! The `WorldGenRegion`s a generator hands to features and structure pieces.

use super::TerrainGenerator;
use crate::feature::WorldGenRegion;
use crate::proto::ProtoChunk;

impl TerrainGenerator {
    /// The `WorldGenRegion` of the features stage over `chunks` (3×3, row-major, `dz` outer),
    /// set up for this dimension.
    pub fn feature_region<'a>(&self, chunks: Vec<&'a mut ProtoChunk>) -> WorldGenRegion<'a> {
        self.region(chunks, 1)
    }

    /// A `WorldGenRegion` over `chunks` (`2 * radius + 1` square, row-major, `dz` outer) that
    /// may write anywhere in it, set up for this dimension.
    pub fn region<'a>(&self, chunks: Vec<&'a mut ProtoChunk>, radius: i32) -> WorldGenRegion<'a> {
        let mut region = WorldGenRegion::new(
            chunks,
            radius,
            radius,
            &self.random_state,
            self.settings.sea_level,
        );
        region.set_generation_context(self.features.env.context);
        region.set_has_sky_light(self.has_sky_light);
        region
    }
}
