//! Helpers shared by the pond's behavioral tests.

use glam::{Vec2, Vec3};
use one_die_kernel::time::{SimTick, PHYSICS_DT};
use one_die_pond::{Floater, PondEvent, PondState, Rite, RiteCall};

/// Advances `pond` through the two `120 Hz` base ticks that end on kinematics step `step_idx`,
/// using the pond's own schedule, and returns the events of those ticks.
pub(crate) fn step_world_60hz(
    pond: PondState,
    step_idx: u64,
    floater_pos: Vec3,
    floater_is_resting: bool,
    floater_speed: f32,
) -> (PondState, Vec<PondEvent>) {
    let floater = Floater {
        position: floater_pos,
        resting: floater_is_resting,
        speed: floater_speed,
    };
    let (pond, mut events) = pond.step_under_nudge_spring(PHYSICS_DT).step_passes(
        SimTick(step_idx * 2 + 1),
        floater,
        &[],
    );
    let (pond, more) = pond.step_under_nudge_spring(PHYSICS_DT).step_passes(
        SimTick(step_idx * 2 + 2),
        floater,
        &[],
    );
    events.extend(more);
    (pond, events)
}

/// Performs a non-resonant `rite` through a floater at `at` heading along `+X`.
pub(crate) fn perform(
    pond: PondState,
    rite: Rite,
    at: Vec3,
    yaw: f32,
    sim_t: f32,
) -> (PondState, Vec<PondEvent>) {
    pond.perform_rite(
        RiteCall {
            rite,
            resonant: false,
            at,
            yaw,
            heading: Vec2::X,
        },
        sim_t,
    )
}
