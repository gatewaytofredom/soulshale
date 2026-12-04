//! Event records of survival gameplay since 2.3: exhaustion, item durability, experience
//! levels, toggles, item entities and spawning.

use crate::v2::prelude::*;

decl! {
    types {}
    consts {
        /// Since 2.3. What makes a player exhausted ([`ExhaustionEvent::reason`]).
        pub mod exhaustion_reason: u32 {
            /// Anything else.
            UNKNOWN = 0,
            /// Mining a block.
            BLOCK_MINED = 1,
            /// The hunger effect.
            HUNGER_EFFECT = 2,
            /// Taking damage.
            DAMAGED = 3,
            /// Attacking.
            ATTACK = 4,
            /// A sprinting jump.
            JUMP_SPRINT = 5,
            /// A jump.
            JUMP = 6,
            /// Swimming.
            SWIM = 7,
            /// Walking under water.
            WALK_UNDERWATER = 8,
            /// Walking on water.
            WALK_ON_WATER = 9,
            /// Sneaking.
            CROUCH = 10,
            /// Walking.
            WALK = 11,
            /// Natural regeneration.
            REGEN = 12,
            /// Sprinting.
            SPRINT = 13,
        }
        /// Since 2.3. What [`EntityToggleEvent::toggle`] toggles.
        pub mod toggle_kind: u32 {
            /// Gliding with an elytra.
            GLIDE = 0,
            /// Swimming.
            SWIM = 1,
            /// Sitting (cats, wolves, parrots, foxes, pandas, camels).
            SIT = 2,
        }
    }
    structs {
        /// `ENTITY_EXHAUSTION`. Since 2.3.
        pub struct ExhaustionEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// One of [`exhaustion_reason`].
            pub reason: u32,
            /// The exhaustion; changeable.
            pub amount: f32,
        }
        /// `ITEM_DAMAGE`. Since 2.3.
        pub struct ItemDamageEvent {
            /// Header; cancellable: the item keeps its durability.
            pub header: EventHeader,
            /// The entity holding or wearing it.
            pub entity: Uuid,
            /// Its type.
            pub kind: Key,
            /// The item.
            pub item: ItemStack,
            /// The damage after Unbreaking; changeable.
            pub damage: i32,
            /// The damage before Unbreaking.
            pub original: i32,
        }
        /// `ITEM_BREAK`. Since 2.3.
        pub struct EntityItemEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The entity.
            pub entity: Uuid,
            /// Its type.
            pub kind: Key,
            /// The item (before it broke).
            pub item: ItemStack,
        }
        /// `PLAYER_ITEM_MEND`. Since 2.3.
        pub struct ItemMendEvent {
            /// Header; cancellable: the experience goes to the player instead.
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The item.
            pub item: ItemStack,
            /// The equipment slot, one of `players::equipment_slot`.
            pub slot: u32,
            /// The orb.
            pub orb: Uuid,
            /// The durability it repairs; changeable.
            pub repair: i32,
            /// The experience it uses for that.
            pub experience: i32,
        }
        /// `PLAYER_LEVEL_CHANGE`. Since 2.3.
        pub struct LevelChangeEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player.
            pub player: Uuid,
            /// The level before.
            pub old_level: i32,
            /// The level now.
            pub new_level: i32,
        }
        /// `ENTITY_TOGGLE`. Since 2.3.
        pub struct EntityToggleEvent {
            /// Header; cancellable: nothing changes.
            pub header: EventHeader,
            /// The entity.
            pub entity: Uuid,
            /// Its type.
            pub kind: Key,
            /// One of [`toggle_kind`].
            pub toggle: u32,
            /// Whether it starts.
            pub on: Bool,
        }
        /// `ENTITY_MERGE`. Since 2.3.
        pub struct MergeEvent {
            /// Header; cancellable: both stay.
            pub header: EventHeader,
            /// The item or orb that merges into the other and goes.
            pub entity: Uuid,
            /// Its type.
            pub kind: Key,
            /// The one that stays.
            pub target: Uuid,
        }
        /// `PRE_CREATURE_SPAWN`. Since 2.3.
        pub struct PreSpawnEvent {
            /// Header; cancellable: no mob is made.
            pub header: EventHeader,
            /// The mob's type.
            pub kind: Key,
            /// Where.
            pub at: Location,
            /// One of [`spawn_reason`](crate::v2::events::spawn_reason).
            pub reason: u32,
            /// The spawner (`spawn_reason::SPAWNER` only).
            pub spawner: BlockPos,
            /// When cancelled: whether the spawner or the spawn cycle stops trying this tick;
            /// changeable.
            pub abort: Bool,
        }
    }
}
