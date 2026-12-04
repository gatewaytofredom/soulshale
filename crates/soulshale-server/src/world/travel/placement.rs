//! Where a traveller can be placed: free spots in a column and valid plugin destinations.

#![allow(
    clippy::cast_possible_truncation,
    reason = "Vanilla's numeric casts: `as` truncates, saturates and rounds like Java's primitive conversions"
)]

use soulshale_base::{Aabb, BlockPos, Vec3};

/// Width and height of a box.
pub(super) fn size(aabb: &Aabb) -> (f32, f32) {
    (
        (aabb.max_x - aabb.min_x) as f32,
        (aabb.max_y - aabb.min_y) as f32,
    )
}

/// `PortalShape.findCollisionFreePosition`: the lowest spot at most one block above `pos`
/// where a box of `width` × `height` does not collide with blocks, `pos` if there is none.
/// Vanilla searches the closest free centre in that column of the box's footprint; arrivals
/// in a portal's air are free at once.
pub(super) fn free_position(
    level: &soulshale_game::level::Level,
    pos: Vec3,
    width: f32,
    height: f32,
) -> Vec3 {
    if width > 4.0 || height > 4.0 {
        return pos;
    }
    let (half, height) = (f64::from(width) / 2.0, f64::from(height));
    let mut scratch = Vec::new();
    let free = |y: f64, scratch: &mut Vec<Aabb>| {
        let b = Aabb::new(
            pos.x - half,
            y,
            pos.z - half,
            pos.x + half,
            y + height,
            pos.z + half,
        );
        !soulshale_game::item_entity::collides(&b, level, scratch)
    };
    if free(pos.y, &mut scratch) {
        return pos;
    }
    // Block tops come in sixteenths (slabs, snow, carpets).
    let base = pos.y.floor();
    (1..=32)
        .map(|step| base + f64::from(step) / 16.0)
        .filter(|&y| y > pos.y && y <= pos.y + 1.0)
        .find(|&y| free(y, &mut scratch))
        .map_or(pos, |y| Vec3::new(pos.x, y, pos.z))
}

/// `BlockPos.containing(pos)`.
pub(super) fn containing(pos: Vec3) -> BlockPos {
    BlockPos::containing(pos.x, pos.y, pos.z)
}

/// Whether a plugin's destination is a place an entity can be (finite, inside the world's
/// coordinate limits).
pub(super) fn valid_destination(pos: Vec3) -> bool {
    [pos.x, pos.y, pos.z].iter().all(|v| v.is_finite())
        && pos.x.abs() < 30_000_000.0
        && pos.z.abs() < 30_000_000.0
        && pos.y.abs() < 20_000_000.0
}
