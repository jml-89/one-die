//! What the water carries from one part of the pond to another.
//!
//! These are the values the pond's parts exchange without knowing one another: whoever has a
//! rite's lingering influence to offer produces them, and whoever drifts, rises or glows in
//! that influence consumes them. `PondState` passes them across.

use glam::{Vec2, Vec3};

/// How the water is being stirred at one point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stir {
    /// Horizontal flow of an open current at this point.
    pub current: Vec2,
    /// Strength of the warm updraft at this point (`0..1`).
    pub updraft: f32,
    /// Where that updraft rises from, for whatever swirls around it.
    pub updraft_center_xz: Vec2,
}

/// The light standing in the water that can reveal what is hidden in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    /// Center of the clear window.
    pub clarity_center_xz: Vec2,
    /// How open the clear window is (`0..1`).
    pub clarity: f32,
    /// Center of the warm light.
    pub warmth_center_xz: Vec2,
    /// How bright the warm light is (`0..1`).
    pub warmth: f32,
}

/// A ring sweeping outward through the water during one step: everything whose distance from
/// `origin_xz` lies between the two radii is touched by it now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub origin_xz: Vec2,
    /// Radius of the ring before this step.
    pub from_radius: f32,
    /// Radius of the ring after this step.
    pub to_radius: f32,
}

/// A bubble asked for by some part of the pond: where it starts and how big it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleSeed {
    pub pos: Vec3,
    pub radius: f32,
}

impl BubbleSeed {
    /// A bubble of `radius` starting at `pos`.
    #[must_use]
    pub const fn new(pos: Vec3, radius: f32) -> Self {
        Self { pos, radius }
    }
}

/// A ripple asked for by some part of the pond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleSeed {
    pub origin_xz: Vec2,
    /// `0` plain ring, `1` feeding ring, `2` Deep Bell call wave.
    pub kind: u8,
    pub speed: f32,
    pub max_age: f32,
    pub strength: f32,
}

impl RippleSeed {
    /// A ripple of `kind` spreading from `origin_xz` at `speed` for `max_age` seconds.
    #[must_use]
    pub const fn new(origin_xz: Vec2, kind: u8, speed: f32, max_age: f32, strength: f32) -> Self {
        Self {
            origin_xz,
            kind,
            speed,
            max_age,
            strength,
        }
    }
}
