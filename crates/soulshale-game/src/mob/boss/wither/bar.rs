//! Moved out of the parent module to keep it within the file size limit.

#[allow(clippy::wildcard_imports, reason = "moved out of the parent module")]
use super::*;

/// `startSeenByPlayer` / `stopSeenByPlayer`, approximated by the players whose view holds the
/// wither's chunk within its tracking range.
pub(super) fn sync_bar(t: &mut Tick<'_, '_>) {
    let id = t.id;
    let pos = t.pos();
    let chunk = t.block_pos().chunk();
    let range = f64::from(t.core().kind().info().tracking_range) * 16.0;
    let mut wanted = Vec::new();
    for (player, p) in t.ents.players.iter() {
        let Some(e) = t.ents.store.get(player) else {
            continue;
        };
        let viewer = soulshale_world::tracking::Viewer {
            entity: player,
            view_center: p.chunk_view.center,
            view_distance: p.chunk_view.view_distance,
            sent_radius: 0,
        };
        let r = range.min(f64::from(p.chunk_view.view_distance) * 16.0);
        let d = e.pos() - pos;
        if d.x * d.x + d.z * d.z <= r * r && viewer.sees_chunk(chunk) {
            wanted.push(player);
        }
    }
    let bar_id = state(t.mob_ref()).map_or(0, |s| s.bar_id);
    let invul = invulnerable_ticks(t);
    t.cx.boss_bars.entry(id).or_insert_with(|| {
        let mut bar = new_bar(bar_id);
        if invul > 0 {
            bar.set_progress(0.0, &mut Vec::new());
        }
        bar
    });
    // `setCustomName` / `readAdditionalSaveData`: the bar shows `getDisplayName`.
    let name = crate::mob::combat::mob_name(t.mob_ref());
    #[allow(clippy::expect_used, reason = "the bar was inserted just above")]
    let bar = t.cx.boss_bars.get_mut(&id).expect("inserted above");
    bar.set_name(name, t.env.out);
    bar.sync_players(&wanted, t.env.out);
}
