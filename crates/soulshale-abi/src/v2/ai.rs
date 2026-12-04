//! `soulshale.ai`: mobs' targets, navigation, attacks and goals, and NPCs: entities a plugin
//! controls.

use super::prelude::*;

decl! {
    types {
        /// Asks a plugin goal whether it should run (non-zero: yes).
        pub type GoalCheckFn = unsafe extern "C" fn(user: *mut c_void, mob: *const GoalMob) -> Bool;
        /// Starts or stops a plugin goal.
        pub type GoalFn = unsafe extern "C" fn(user: *mut c_void, mob: *const GoalMob);
        /// Ticks a plugin goal: it writes what the mob does to `action`.
        pub type GoalTickFn =
            unsafe extern "C" fn(user: *mut c_void, mob: *const GoalMob, action: *mut GoalAction);
    }
    consts {
        /// What a plugin goal controls ([`GoalSpec::flags`]), Vanilla's `Goal.Flag`.
        pub mod goal_flag: u32 {
            /// Movement.
            MOVE = 1,
            /// Looking.
            LOOK = 2,
            /// Jumping.
            JUMP = 4,
            /// The target (target selector goals).
            TARGET = 8,
        }
        /// What a plugin goal's tick does ([`GoalAction::actions`]).
        pub mod goal_action: u32 {
            /// Walk to `move_to` at `speed` (the navigation's path finding).
            MOVE = 1,
            /// Look at `look_at`.
            LOOK = 2,
            /// Jump.
            JUMP = 4,
            /// Target `target` ([`Uuid::NIL`] forgets the target).
            TARGET = 8,
            /// Stop moving.
            STOP = 16,
        }
        /// Which Vanilla goals `clear_goals` removes.
        pub mod goal_clear: u32 {
            /// The goal selector's goals.
            GOALS = 1,
            /// The target selector's goals.
            TARGETS = 2,
        }
        /// What an NPC starts with ([`NpcSpec::flags`]).
        pub mod npc_flag: u32 {
            /// A player NPC is shown in the tab list.
            LISTED = 1,
            /// The NPC's Vanilla AI runs (goals, target selection); without it only its
            /// navigation and movement do.
            AI = 2,
        }
    }
    structs {
        /// What a plugin goal sees of its mob.
        pub struct GoalMob {
            /// Size of this record in bytes.
            pub size: u32,
            /// The mob.
            pub mob: Uuid,
            /// The world.
            pub world: WorldHandle,
            /// Its position.
            pub pos: Vec3,
            /// Its yaw.
            pub yaw: f32,
            /// Its pitch.
            pub pitch: f32,
            /// Its health.
            pub health: f32,
            /// On the ground.
            pub on_ground: Bool,
            /// Its navigation follows a path.
            pub navigating: Bool,
            /// Its target ([`Uuid::NIL`] for none).
            pub target: Uuid,
            /// The target's position.
            pub target_pos: Vec3,
            /// The world's game time.
            pub game_time: i64,
        }
        /// What a plugin goal's tick makes its mob do.
        pub struct GoalAction {
            /// Size of this record in bytes.
            pub size: u32,
            /// Bits of [`goal_action`].
            pub actions: u32,
            /// Where to walk (`MOVE`).
            pub move_to: Vec3,
            /// Speed modifier of the walk (1 is the mob's normal speed).
            pub speed: f64,
            /// Where to look (`LOOK`).
            pub look_at: Vec3,
            /// The new target (`TARGET`).
            pub target: Uuid,
        }
        /// A goal a plugin adds to one mob (`add_goal`). Its functions run on the mob's owner
        /// during its AI tick, without a context.
        pub struct GoalSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// Priority as Vanilla's goals have it: lower runs first and may interrupt higher.
            pub priority: i32,
            /// Bits of [`goal_flag`] the goal controls.
            pub flags: u32,
            /// Non-zero for the target selector, zero for the goal selector.
            pub target: Bool,
            /// Whether it should start.
            pub can_use: GoalCheckFn,
            /// Whether it should go on (none: `can_use`).
            pub can_continue: Option<GoalCheckFn>,
            /// Called when it starts.
            pub start: Option<GoalFn>,
            /// Called when it stops.
            pub stop: Option<GoalFn>,
            /// Called every tick while it runs.
            pub tick: GoalTickFn,
            /// Frees `user` when the goal or the mob is gone.
            pub drop: Option<DropFn>,
            /// Passed to the functions.
            pub user: *mut c_void,
        }
        /// An NPC to spawn (`spawn_npc`): an entity a plugin controls, which is never saved and
        /// never despawns.
        pub struct NpcSpec {
            /// Size of this record in bytes.
            pub size: u32,
            /// The entity type: `minecraft:player` for a player NPC (clients see a player with
            /// the profile below; the server keeps a mannequin), else a living entity's type.
            pub kind: Key,
            /// Where it spawns.
            pub pos: Vec3,
            /// Yaw (also of its head and body) in degrees.
            pub yaw: f32,
            /// Pitch in degrees.
            pub pitch: f32,
            /// Its UUID; [`Uuid::NIL`] for a random one.
            pub uuid: Uuid,
            /// A player NPC's profile name (1 to 16 characters).
            pub name: Str,
            /// A player NPC's profile properties as a JSON array of `{"name", "value",
            /// "signature"}` (`textures` carries the skin); empty for none.
            pub properties: Str,
            /// Bits of [`npc_flag`].
            pub flags: u32,
        }
    }
}

interface! {
    /// Mobs' AI and NPCs.
    pub interface Ai = "soulshale.ai" (2, 0), export soulshale_ai {
        /// The mob's target; [`status::NOT_FOUND`] for none.
        fn target(ctx: Ctx, mob: Uuid) -> Uuid [read(mob)];
        /// Sets the mob's target ([`Uuid::NIL`] forgets it), with the target event.
        fn set_target(ctx: Ctx, mob: Uuid, target: Uuid) [write(mob)];
        /// Lets the mob walk to a position with a speed modifier (1 normal) by its own path
        /// finding; a speed of 0 or less stops it. [`status::NOT_FOUND`] when no path is found.
        fn navigate(ctx: Ctx, mob: Uuid, to: Vec3, speed: f64) [write(mob)];
        /// Makes the mob walk straight towards a point at a speed modifier, for one AI tick,
        /// without path finding; a plugin that finds its own paths calls it every tick.
        fn move_to(ctx: Ctx, mob: Uuid, to: Vec3, speed: f64) [write(mob)];
        /// The mob's melee attack on an entity (`Mob.doHurtTarget`: its attack damage with its
        /// weapon, knockback and enchantments, the attack event), with the swing of its arm;
        /// writes whether it hit.
        fn attack(ctx: Ctx, mob: Uuid, target: Uuid) -> Bool [write(mob)];
        /// Adds a plugin goal to the mob; writes its id. Mobs without plugin goals keep
        /// Vanilla's goals and random sequence unchanged.
        fn add_goal(ctx: Ctx, mob: Uuid, goal: In<GoalSpec>) -> u64 [write(mob)];
        /// Removes a plugin goal; its `drop` runs.
        fn remove_goal(ctx: Ctx, mob: Uuid, goal: u64) [write(mob)];
        /// Removes the mob's Vanilla goals ([`goal_clear`] bits).
        fn clear_goals(ctx: Ctx, mob: Uuid, which: u32) [write(mob)];
        /// Spawns an NPC and writes its UUID: a mob, or a player NPC that clients see as a
        /// player with the spec's profile and tab list entry. It moves with the server's
        /// physics; `navigate`, `move_to`, `attack` and entity properties control it. It is
        /// never saved and never despawns. [`status::INVALID_ARGUMENT`] for an unknown or
        /// non-living type, a bad name or properties, a UUID in use.
        fn spawn_npc(ctx: Ctx, world: WorldHandle, spec: In<NpcSpec>) -> Uuid [write(world)];
        /// Changes a player NPC's profile (name and properties as in [`NpcSpec`]); its viewers
        /// get the player again.
        fn set_npc_profile(ctx: Ctx, npc: Uuid, name: Str, properties: Str) [write(npc)];
    }
}

unit!(Ai);
