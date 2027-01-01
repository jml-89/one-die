//! The under-nudge: the damped spring by which creatures brushing the underside of the resting
//! floater push back up through the water-skin.

use glam::Vec2;

/// Lift and tilt the pond is currently imparting to whatever rests on its water-skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnderNudge {
    /// Vertical lift.
    pub lift: f32,
    pub lift_vel: f32,
    /// Surface-normal tilt `(nx, nz)`.
    pub tilt: Vec2,
    pub tilt_vel: Vec2,
}

impl UnderNudge {
    /// Nothing is pushing.
    #[must_use]
    pub const fn at_rest() -> Self {
        Self {
            lift: 0.0,
            lift_vel: 0.0,
            tilt: Vec2::ZERO,
            tilt_vel: Vec2::ZERO,
        }
    }
}
