//! The entity store: core columns in partitions, a locator from id to partition and row, the
//! tick order, the section index and the UUID index.
//!
//! **Partitions.** The rows of the entities live in partitions ([`CorePart`]). A world without
//! the tile mode's entity rule has exactly one partition, and everything behaves as one dense
//! store. The locator ([`Loc`]) names each entity's partition and row; ids stay stable when an
//! entity moves between partitions.

use soulshale_base::hash::{FxHashMap, FxHashSet};
use soulshale_base::{Aabb, SlotMap, Vec3};

use super::sections::Subset;
use super::tick_order::{self, TickCursor, TickOrder};
use super::{
    CoreColumns, Dimensions, EntityFlags, EntityId, EntityMut, EntityRef, NO_SEQ, NewEntity, Pose,
    Removed, SectionIndex, class_of, section_of,
};
use crate::entity::KindSet;
use soulshale_data::entity::EntityTypeId;

/// Where an entity's data is: its partition, its row there, and its kind with its row in
/// the kind store (copies of the core columns, so a lookup by id needs no column read).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Loc {
    /// The partition.
    pub part: u32,
    /// The row in the partition's columns.
    pub row: u32,
    /// The row in the kind store (as [`CoreColumns::kind_row`]).
    pub kind_row: u32,
    /// The kind.
    pub kind: EntityTypeId,
}

/// One partition of the store: the core columns of its entities and their tick order.
#[derive(Debug, Default)]
pub struct CorePart {
    pub(super) core: CoreColumns,
    /// Slot in the tick order per row, [`tick_order::NONE`] while not ticking.
    pub(super) order_slot: Vec<u32>,
    pub(super) tick_order: TickOrder,
}

impl CorePart {
    /// The core columns of the partition, for sweeps. Change entities through
    /// [`EntityStore::get_mut`].
    #[inline]
    pub fn columns(&self) -> &CoreColumns {
        &self.core
    }

    fn shrink_to_fit(&mut self) {
        self.core.shrink_to_fit();
        self.order_slot.shrink_to_fit();
        self.tick_order.shrink_to_fit();
    }
}

/// All entities as one run of rows, for sweeps that index rows (the tracker): the columns of
/// a world with one partition, or a copy of all partitions' columns one after the other.
#[derive(Clone, Copy, Debug)]
pub struct FlatRows<'a> {
    /// The columns.
    pub core: &'a CoreColumns,
    /// The first flat row of each partition.
    offsets: &'a [u32],
    store: &'a EntityStore,
}

impl FlatRows<'_> {
    /// The flat row of `id`.
    #[inline]
    pub fn row(&self, id: EntityId) -> Option<usize> {
        let loc = self.store.loc(id)?;
        let offset = *self.offsets.get(loc.part as usize)?;
        Some(offset as usize + loc.row as usize)
    }

    /// The store the rows are of.
    #[inline]
    pub fn store(&self) -> &EntityStore {
        self.store
    }
}

/// Room for [`EntityStore::flat_rows`] of a world with several partitions.
#[derive(Debug, Default)]
pub struct FlatScratch {
    core: CoreColumns,
    offsets: Vec<u32>,
}

/// The entities of one world.
#[derive(Debug)]
pub struct EntityStore {
    pub(super) rows: SlotMap<EntityId, Loc>,
    /// Never empty: partition 0 always exists.
    pub(super) parts: Vec<CorePart>,
    pub(super) sections: SectionIndex,
    removed: Vec<Removed>,
    /// Chunks whose entities tick (Vanilla's `Visibility.TICKING`), set by the world: only
    /// entities in these chunks are in the tick order.
    pub(super) ticking_chunks: FxHashSet<(i32, i32)>,
    /// UUID → entity (`EntityLookup.byUuid`). With duplicate UUIDs it names one of them.
    by_uuid: FxHashMap<u128, EntityId>,
    /// Entities whose UUID another live entity had when they were added (not in `by_uuid`).
    duplicate_uuids: usize,
    /// The next `tick_seq`.
    next_seq: u64,
}

impl Default for EntityStore {
    fn default() -> Self {
        EntityStore {
            rows: SlotMap::new(),
            parts: vec![CorePart::default()],
            sections: SectionIndex::default(),
            removed: Vec::new(),
            ticking_chunks: FxHashSet::default(),
            by_uuid: FxHashMap::default(),
            duplicate_uuids: 0,
            next_seq: 0,
        }
    }
}

impl EntityStore {
    /// An empty store.
    pub fn new() -> EntityStore {
        EntityStore::default()
    }

    /// Gives back the room of removed entities (for a world nobody plays in).
    pub fn shrink_to_fit(&mut self) {
        for part in &mut self.parts {
            part.shrink_to_fit();
        }
        self.sections.shrink_to_fit();
        self.removed.shrink_to_fit();
        self.ticking_chunks.shrink_to_fit();
        self.by_uuid.shrink_to_fit();
    }

    /// Number of entities.
    #[inline]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the store is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Whether `id` refers to a live entity.
    #[inline]
    pub fn contains(&self, id: EntityId) -> bool {
        self.rows.contains(id)
    }

    /// Where `id` lives.
    #[inline]
    pub fn loc(&self, id: EntityId) -> Option<Loc> {
        self.rows.get(id).copied()
    }

    /// The partitions; [`Loc::part`] indexes them.
    #[inline]
    pub fn parts(&self) -> &[CorePart] {
        &self.parts
    }

    /// The core columns of a world with one partition, for sweeps (`None` with several).
    /// Change entities through [`Self::get_mut`].
    #[inline]
    pub fn single_part(&self) -> Option<&CoreColumns> {
        match self.parts.as_slice() {
            [part] => Some(&part.core),
            _ => None,
        }
    }

    /// All entities as one run of rows ([`FlatRows`]); with several partitions their columns
    /// are copied into `scratch` one after the other.
    pub fn flat_rows<'a>(&'a self, scratch: &'a mut FlatScratch) -> FlatRows<'a> {
        if let [part] = self.parts.as_slice() {
            return FlatRows {
                core: &part.core,
                offsets: &[0],
                store: self,
            };
        }
        let FlatScratch { core, offsets } = scratch;
        core.clear();
        offsets.clear();
        for part in &self.parts {
            offsets.push(u32::try_from(core.len()).unwrap_or(u32::MAX));
            core.extend_from(&part.core);
        }
        FlatRows {
            core,
            offsets,
            store: self,
        }
    }

    /// The ids of all entities, partition by partition in row order (one partition: the order
    /// the rows were added in, a removal moving the last row into its place).
    pub fn ids(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.parts.iter().flat_map(|p| p.core.id.iter().copied())
    }

    /// The entity added last that is still in its row (the last row of the last partition).
    pub fn last_row(&self) -> Option<EntityId> {
        self.parts
            .iter()
            .rev()
            .find_map(|p| p.core.id.last().copied())
    }

    /// The entity with `uuid` added last (of several with the same UUID, the newest row).
    pub fn last_with_uuid(&self, uuid: u128) -> Option<EntityId> {
        self.parts.iter().rev().find_map(|p| {
            let row = p.core.uuid.iter().rposition(|&u| u == uuid)?;
            p.core.id.get(row).copied()
        })
    }

    /// The entity with a UUID (`getEntity(UUID)`), through the index.
    #[inline]
    pub fn by_uuid(&self, uuid: u128) -> Option<EntityId> {
        self.by_uuid.get(&uuid).copied()
    }

    /// The section index.
    #[inline]
    pub fn sections(&self) -> &SectionIndex {
        &self.sections
    }

    /// Read access to one entity.
    #[inline]
    pub fn get(&self, id: EntityId) -> Option<EntityRef<'_>> {
        let loc = self.loc(id)?;
        Some(EntityRef {
            core: &self.parts.get(loc.part as usize)?.core,
            row: loc.row as usize,
        })
    }

    /// Read access to one entity, with where it lives.
    #[inline]
    pub fn get_at(&self, id: EntityId) -> Option<(EntityRef<'_>, Loc)> {
        let loc = self.loc(id)?;
        Some((
            EntityRef {
                core: &self.parts.get(loc.part as usize)?.core,
                row: loc.row as usize,
            },
            loc,
        ))
    }

    /// Write access to one entity.
    #[inline]
    pub fn get_mut(&mut self, id: EntityId) -> Option<EntityMut<'_>> {
        let loc = self.loc(id)?;
        Some(EntityMut {
            store: self,
            part: loc.part as usize,
            row: loc.row as usize,
        })
    }

    /// Adds an entity and appends it to the tick order. `kind_row` gets the new id and returns
    /// the entity's row in its kind store (e.g. `|id| players.push(id, data)`). It goes into
    /// partition 0.
    pub fn spawn(&mut self, new: NewEntity, kind_row: impl FnOnce(EntityId) -> u32) -> EntityId {
        let part = &self.parts[0];
        #[allow(
            clippy::expect_used,
            reason = "u32 rows: four billion live entries exceed any memory first"
        )]
        let row = u32::try_from(part.core.len()).expect("entity store full");
        let id = self.rows.insert(Loc {
            part: 0,
            row,
            kind_row: 0,
            kind: new.kind,
        });
        let dims = Dimensions::of(new.kind);
        let section = section_of(new.pos);
        let aabb = dims.bounding_box(new.pos);
        // `addEntity`: it starts ticking if its section ticks.
        let ticking = self.ticking_chunks.contains(&(section.x, section.z));
        let seq = if ticking { self.take_seq() } else { NO_SEQ };
        let part = &mut self.parts[0];
        let core = &mut part.core;
        core.id.push(id);
        core.network_id.push(new.network_id);
        core.uuid.push(new.uuid);
        core.kind.push(new.kind);
        let kind_row = kind_row(id);
        core.kind_row.push(kind_row);
        if let Some(loc) = self.rows.get_mut(id) {
            loc.kind_row = kind_row;
        }
        core.pos.push(new.pos);
        core.old_pos.push(new.pos);
        core.velocity.push(new.velocity);
        core.rot.push(new.rot);
        core.dims.push(dims);
        core.aabb.push(aabb);
        core.flags.push(new.flags);
        core.pose.push(Pose::Standing);
        core.section.push(section);
        core.tick_seq.push(seq);
        let slot = if ticking {
            part.tick_order.push(id)
        } else {
            tick_order::NONE
        };
        part.order_slot.push(slot);
        self.sections
            .insert(section, class_of(new.kind), new.kind, id, aabb);
        match self.by_uuid.entry(new.uuid) {
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(id);
            }
            std::collections::hash_map::Entry::Occupied(_) => self.duplicate_uuids += 1,
        }
        id
    }

    /// The next `tick_seq`.
    #[inline]
    fn take_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        seq
    }

    /// Gives `id` another UUID (`Entity.setUUID` while loading a summoned entity's data).
    pub fn set_uuid(&mut self, id: EntityId, uuid: u128) {
        let Some(loc) = self.loc(id) else {
            return;
        };
        let core = &mut self.parts[loc.part as usize].core;
        let old = core.uuid[loc.row as usize];
        if old == uuid {
            return;
        }
        self.unindex_uuid(id, old);
        self.parts[loc.part as usize].core.uuid[loc.row as usize] = uuid;
        match self.by_uuid.entry(uuid) {
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(id);
            }
            std::collections::hash_map::Entry::Occupied(_) => self.duplicate_uuids += 1,
        }
    }

    /// Removes an entity. The caller removes the returned kind row from its kind store and
    /// reports the entity that moved into that row with [`Self::set_kind_row`]. The removal is
    /// also logged for the tracker until [`Self::clear_removed`].
    pub fn despawn(&mut self, id: EntityId) -> Option<Removed> {
        let loc = self.rows.remove(id)?;
        let row = loc.row as usize;
        let uuid = self.parts[loc.part as usize].core.uuid[row];
        self.unindex_uuid(id, uuid);
        let part = &mut self.parts[loc.part as usize];
        let core = &mut part.core;
        let removed = Removed {
            id,
            network_id: core.network_id[row],
            kind: core.kind[row],
            kind_row: core.kind_row[row],
        };
        self.sections
            .remove(core.section[row], class_of(removed.kind), id);
        part.tick_order.remove(part.order_slot[row]);
        core.swap_remove(row);
        part.order_slot.swap_remove(row);
        if let Some(&moved) = core.id.get(row)
            && let Some(moved_loc) = self.rows.get_mut(moved)
        {
            moved_loc.row = loc.row;
        }
        self.removed.push(removed);
        Some(removed)
    }

    /// Removes `id` from the UUID index once it left the columns; another entity with the
    /// same UUID takes its place.
    fn unindex_uuid(&mut self, id: EntityId, uuid: u128) {
        if self.by_uuid.get(&uuid) != Some(&id) {
            self.duplicate_uuids = self.duplicate_uuids.saturating_sub(1);
            return;
        }
        self.by_uuid.remove(&uuid);
        if self.duplicate_uuids > 0 {
            self.index_duplicate(id, uuid);
        }
    }

    /// Indexes another live entity with `uuid` than `id`, if there is one (rare: duplicates).
    #[cold]
    fn index_duplicate(&mut self, id: EntityId, uuid: u128) {
        let other = self.parts.iter().find_map(|p| {
            let core = &p.core;
            (0..core.len())
                .find(|&r| core.uuid[r] == uuid && core.id[r] != id)
                .map(|r| core.id[r])
        });
        if let Some(other) = other {
            self.by_uuid.insert(uuid, other);
            self.duplicate_uuids -= 1;
        }
    }

    /// Records that the kind store moved `id` to `kind_row`.
    pub fn set_kind_row(&mut self, id: EntityId, kind_row: u32) {
        if let Some(loc) = self.rows.get_mut(id) {
            loc.kind_row = kind_row;
            self.parts[loc.part as usize].core.kind_row[loc.row as usize] = kind_row;
        }
    }

    /// Entities removed since the last [`Self::clear_removed`], in removal order.
    #[inline]
    pub fn removed(&self) -> &[Removed] {
        &self.removed
    }

    /// Clears the removal log; called after the tracker ran.
    pub fn clear_removed(&mut self) {
        self.removed.clear();
    }

    /// Clears the per-tick sync flags (`hasImpulse`, `hurtMarked`, dirty data, position sync) of
    /// all entities;
    /// called after the tracker ran and the updates were encoded.
    pub fn clear_sync_flags(&mut self) {
        let sync = EntityFlags::HAS_IMPULSE
            | EntityFlags::HURT_MARKED
            | EntityFlags::DATA_DIRTY
            | EntityFlags::POSITION_SYNC;
        for part in &mut self.parts {
            for flags in &mut part.core.flags {
                flags.set(sync, false);
            }
        }
    }

    /// Whether an entity is in the tick order.
    pub fn is_ticking(&self, id: EntityId) -> bool {
        self.loc(id).is_some_and(|loc| {
            self.parts[loc.part as usize].order_slot[loc.row as usize] != tick_order::NONE
        })
    }

    /// Whether the entities of a chunk tick.
    pub fn is_chunk_ticking(&self, x: i32, z: i32) -> bool {
        self.ticking_chunks.contains(&(x, z))
    }

    /// Sets whether the entities of a chunk tick (`updateChunkStatus`): its entities start
    /// ticking at the end of the tick order, section by section from the bottom, or stop.
    pub fn set_chunk_ticking(&mut self, x: i32, z: i32, ticking: bool) {
        let changed = if ticking {
            self.ticking_chunks.insert((x, z))
        } else {
            self.ticking_chunks.remove(&(x, z))
        };
        if !changed {
            return;
        }
        let ids: Vec<EntityId> = self.sections.in_chunk(x, z).collect();
        for id in ids {
            if ticking {
                self.start_ticking(id);
            } else {
                self.stop_ticking(id);
            }
        }
    }

    /// Adds an entity back to the end of the tick order (e.g. when its chunk starts ticking).
    pub fn start_ticking(&mut self, id: EntityId) {
        let Some(loc) = self.loc(id) else {
            return;
        };
        let row = loc.row as usize;
        if self.parts[loc.part as usize].order_slot[row] != tick_order::NONE {
            return;
        }
        let seq = self.take_seq();
        let part = &mut self.parts[loc.part as usize];
        part.order_slot[row] = part.tick_order.push(id);
        part.core.tick_seq[row] = seq;
    }

    /// Takes an entity out of the tick order. The others keep their order.
    pub fn stop_ticking(&mut self, id: EntityId) {
        if let Some(loc) = self.loc(id) {
            let part = &mut self.parts[loc.part as usize];
            let row = loc.row as usize;
            let slot = std::mem::replace(&mut part.order_slot[row], tick_order::NONE);
            part.tick_order.remove(slot);
            part.core.tick_seq[row] = NO_SEQ;
        }
    }

    /// Starts a walk over the tick order (Vanilla's `entityTickList.forEach`): entities added
    /// during the walk are not visited, removed ones are skipped. One walk at a time.
    pub fn tick_cursor(&mut self) -> TickCursor {
        debug_assert_eq!(self.parts.len(), 1, "one partition walks");
        let rows = &self.rows;
        let part = &mut self.parts[0];
        let order_slot = &mut part.order_slot;
        part.tick_order.compact(|id, slot| {
            if let Some(loc) = rows.get(id) {
                order_slot[loc.row as usize] = slot;
            }
        });
        TickCursor::new(part.tick_order.len())
    }

    /// The next entity of a walk started with [`Self::tick_cursor`].
    #[inline]
    pub fn next_to_tick(&self, cursor: &mut TickCursor) -> Option<EntityId> {
        cursor.next(&self.parts[0].tick_order)
    }

    /// Calls `f` for every entity (or only every player) whose bounding box intersects `aabb`,
    /// in Vanilla's order (`EntitySectionStorage.getEntities`).
    pub fn for_each_in(&self, aabb: &Aabb, players_only: bool, f: impl FnMut(EntityId)) {
        let subset = if players_only {
            Subset::Players
        } else {
            Subset::All
        };
        self.for_each_in_subset(aabb, subset, f);
    }

    /// Whether the store holds any entity of a type in `kinds` (a few bit tests).
    #[inline]
    pub fn has_any_of(&self, kinds: &KindSet) -> bool {
        self.sections.any_of(kinds)
    }

    /// Like [`Self::for_each_in`] for the entities of the types in `kinds` (players too when
    /// the set has them): the order of [`Self::for_each_in`] without the other entities.
    pub fn for_each_of_kinds_in(&self, aabb: &Aabb, kinds: &KindSet, f: impl FnMut(EntityId)) {
        self.sections.for_each_intersecting_of(aabb, kinds, f);
    }

    /// Like [`Self::for_each_in`] for every entity that is not a player: queries for other
    /// kinds (items a player picks up) skip the players of crowded sections.
    pub fn for_each_non_player_in(&self, aabb: &Aabb, f: impl FnMut(EntityId)) {
        self.for_each_in_subset(aabb, Subset::Others, f);
    }

    /// Calls `f` for every player whose position is within `range` blocks of `pos` on the X
    /// and Z axes, and for some farther ones (the caller measures), in no particular order,
    /// until `f` returns `true`. For questions about positions without an order, like the
    /// distance to the nearest player; not for bounding boxes, which reach past a position.
    pub fn players_around(&self, pos: Vec3, range: f64, f: impl FnMut(EntityId) -> bool) {
        self.sections.players_around(pos.x, pos.z, range, f);
    }

    fn for_each_in_subset(&self, aabb: &Aabb, subset: Subset, mut f: impl FnMut(EntityId)) {
        if subset == Subset::All {
            self.sections.for_each_intersecting(aabb, f);
            return;
        }
        self.sections.for_each_near(aabb, subset, |id| {
            if let Some(e) = self.get(id)
                && e.aabb().intersects(aabb)
            {
                f(id);
            }
        });
    }
}
