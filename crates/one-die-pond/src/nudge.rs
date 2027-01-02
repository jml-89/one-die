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

impl UnderNudge {
    /// Advances the damped spring by `dt` seconds.
    #[must_use]
    pub fn step(mut self, dt: f32) -> Self {
        let lift_acc = -self.lift * 28.0 - self.lift_vel * 6.8;
        self.lift_vel += lift_acc * dt;
        self.lift = (self.lift + self.lift_vel * dt).clamp(-0.025, 0.055);

        let tilt_acc = -self.tilt * 22.0 - self.tilt_vel * 5.8;
        self.tilt_vel += tilt_acc * dt;
        self.tilt += self.tilt_vel * dt;
        if self.tilt.length() > 0.10 {
            self.tilt = self.tilt.normalize() * 0.10;
        }
        self
    }

    /// The spring after something brushes the underside at horizontal offset direction
    /// `off_dir` from the floater's center with the given `strength` (`0..1`).
    #[must_use]
    pub fn pushed(mut self, off_dir: Vec2, strength: f32) -> Self {
        self.lift_vel += 0.22 * strength;
        self.tilt_vel += Vec2::new(-off_dir.x, -off_dir.y) * (0.42 * strength);
        self
    }
}
