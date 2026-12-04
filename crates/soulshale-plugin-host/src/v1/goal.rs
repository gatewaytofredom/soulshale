//! ABI 1 goals ([`abi::GoalSpec`]) on ABI 2's goals: an ABI 2 goal record whose functions
//! call the plugin's ABI 1 functions with the ABI 1 records.

use std::ffi::c_void;

use soulshale_abi::v2::{self, ai};
use soulshale_abi::{self as abi};

/// The ABI 1 goal behind an ABI 2 goal record.
struct Goal(abi::GoalSpec);

/// The ABI 2 goal record of an ABI 1 goal; it owns the goal (its `drop` frees the plugin's
/// data).
pub(crate) fn spec(goal: abi::GoalSpec) -> ai::GoalSpec {
    ai::GoalSpec {
        size: crate::v2::table_size::<ai::GoalSpec>(),
        priority: goal.priority,
        flags: goal.flags,
        target: goal.target,
        can_use,
        can_continue: Some(can_continue),
        start: Some(start),
        stop: Some(stop),
        tick,
        drop: Some(drop_goal),
        user: Box::into_raw(Box::new(Goal(goal))).cast(),
    }
}

/// The ABI 1 record of a mob.
fn mob(m: &ai::GoalMob) -> abi::GoalMob {
    abi::GoalMob {
        size: abi::size_of::<abi::GoalMob>(),
        mob: m.mob,
        world: m.world.index,
        pos: m.pos,
        yaw: m.yaw,
        pitch: m.pitch,
        health: m.health,
        on_ground: m.on_ground,
        navigating: m.navigating,
        target: m.target,
        target_pos: m.target_pos,
        game_time: m.game_time,
    }
}

/// The ABI 1 goal of a record's user data.
///
/// # Safety
/// `user` comes from [`spec`] and was not dropped.
unsafe fn goal<'a>(user: *mut c_void) -> &'a abi::GoalSpec {
    // SAFETY: guaranteed by the caller.
    unsafe { &(*user.cast::<Goal>()).0 }
}

unsafe extern "C" fn can_use(user: *mut c_void, m: *const ai::GoalMob) -> v2::Bool {
    // SAFETY: the host calls with the record's user data and a valid mob.
    unsafe {
        let g = goal(user);
        (g.can_use)(g.user, &mob(&*m))
    }
}

unsafe extern "C" fn can_continue(user: *mut c_void, m: *const ai::GoalMob) -> v2::Bool {
    // SAFETY: as in `can_use`.
    unsafe {
        let g = goal(user);
        (g.can_continue.unwrap_or(g.can_use))(g.user, &mob(&*m))
    }
}

unsafe extern "C" fn start(user: *mut c_void, m: *const ai::GoalMob) {
    // SAFETY: as in `can_use`.
    unsafe {
        let g = goal(user);
        if let Some(f) = g.start {
            f(g.user, &mob(&*m));
        }
    }
}

unsafe extern "C" fn stop(user: *mut c_void, m: *const ai::GoalMob) {
    // SAFETY: as in `can_use`.
    unsafe {
        let g = goal(user);
        if let Some(f) = g.stop {
            f(g.user, &mob(&*m));
        }
    }
}

unsafe extern "C" fn tick(user: *mut c_void, m: *const ai::GoalMob, action: *mut ai::GoalAction) {
    // SAFETY: as in `can_use`; the action record is valid for the call.
    unsafe {
        let g = goal(user);
        let a = &mut *action;
        let mut v1 = abi::GoalAction {
            size: abi::size_of::<abi::GoalAction>(),
            actions: a.actions,
            move_to: a.move_to,
            speed: a.speed,
            look_at: a.look_at,
            target: a.target,
        };
        (g.tick)(g.user, &mob(&*m), &raw mut v1);
        a.actions = v1.actions;
        a.move_to = v1.move_to;
        a.speed = v1.speed;
        a.look_at = v1.look_at;
        a.target = v1.target;
    }
}

unsafe extern "C" fn drop_goal(user: *mut c_void) {
    // SAFETY: the host drops a goal once; `user` comes from `spec`.
    let g = unsafe { Box::from_raw(user.cast::<Goal>()) };
    if let Some(drop) = g.0.drop {
        // SAFETY: the plugin's drop function for its own user data, called once.
        unsafe { drop(g.0.user) };
    }
}
