//! Value types, limits, and events published by the die context.

use alloc::vec::Vec;

use glam::{Vec2, Vec3};

/// Horizontal radius from the die's center at which an approaching wave crest first touches it.
pub const DIE_FOOTPRINT_RADIUS: f32 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpactEvent {
    pub position: Vec3,
    pub intensity: f32,
    /// Normalized local pond depth beneath the impact (`0.0` shallow shelf .. `1.0` deep basin).
    pub depth_norm: f32,
}

/// Emitted the instant the die comes cleanly to rest on a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettleEvent {
    pub face: u8,
    pub position: Vec3,
    pub yaw: f32,
    pub travel_dir: Vec2,
}

/// Tactile feedback metrics emitted when the die is launched by a direct tap or arriving tap wave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TossFeedback {
    /// Launch energy normalized to ~0.25..1.0.
    pub intensity: f32,
    /// 0.0 (centered pop) .. 1.0 (snappy corner/edge torque flick).
    pub spininess: f32,
}

/// What the die needs to know about whatever it rests on and tumbles over.
///
/// The die states this need and nothing more: it does not know that a pond, a water-skin or a
/// basin exists. Whoever steps the die supplies something that can answer these four questions
/// for the step being taken.
pub trait Footing {
    /// Height of the supporting surface at `xz`.
    fn height(&self, xz: Vec2) -> f32;
    /// Upward unit normal of the supporting surface at `xz`.
    fn normal(&self, xz: Vec2) -> Vec3;
    /// How much the footing gives at `xz` (`0.0` firm .. `1.0` soft): softer footing returns less
    /// bounce and grips less.
    fn softness(&self, xz: Vec2) -> f32;
    /// The current carrying the die at `xz`.
    fn current(&self, xz: Vec2) -> Current;
}

/// The horizontal current acting on the die at one point of its [`Footing`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Current {
    /// Carrying flow in world units per second.
    pub flow_xz: Vec2,
    /// Center of the whirl this point belongs to.
    pub whirl_center: Vec2,
    /// Chirality of that whirl (`+1.0` or `-1.0`).
    pub whirl_spin: f32,
    /// How strongly the whirl's rim deflects a die rushing inward (`0..1`).
    pub rim_push: f32,
    /// How far inside the whirl's still center this point lies (`0..1`).
    pub in_eye: f32,
}

/// Scalar couplings from the world around the die for a single physics step.
#[derive(Clone, Copy, Debug)]
pub struct WaterSkinEnv {
    /// Water stillness (`0.0` agitated .. `1.0` crystal calm).
    pub calmness: f32,
    /// Additional horizontal resting drift imparted by active portal currents (e.g. Face 2).
    pub portal_drift_xz: Vec2,
    /// Vertical meniscus lift imparted by creatures brushing underneath the resting die.
    pub under_nudge_lift: f32,
    /// Gentle surface-normal tilt `(nx, nz)` imparted by creatures brushing underneath the resting die.
    pub under_nudge_tilt: Vec2,
}

impl Default for WaterSkinEnv {
    fn default() -> Self {
        Self {
            calmness: 0.65,
            portal_drift_xz: Vec2::ZERO,
            under_nudge_lift: 0.0,
            under_nudge_tilt: Vec2::ZERO,
        }
    }
}

/// The crest of a wave travelling across the water-skin, striking the die this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveStrike {
    /// Where on the water-skin the wave was launched from.
    pub origin_xz: Vec2,
    /// Strength the wave was launched with (`1.0` for an ordinary tap).
    pub strength: f32,
}

/// A mark the die leaves on the water-skin when it is launched from it or lands on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    /// Where on the water-skin the die struck or left it.
    pub pos_xz: Vec2,
    /// How hard (unclamped; nominally `0.15..=1.0`).
    pub strength: f32,
    /// Per-splash variation drawn from the die's own deterministic RNG.
    pub seed: f32,
}

/// Result of launching the die directly (a roll or a tap on the die itself).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch {
    /// Tactile feedback metrics for the launch.
    pub feedback: TossFeedback,
    /// The mark the launch leaves on the water-skin.
    pub splash: Splash,
}

/// Everything one fixed rigid-body physics step produced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DieStepOutcome {
    pub impacts: Vec<ImpactEvent>,
    /// One entry per [`WaveStrike`] applied this step, in the order given.
    pub wave_tosses: Vec<TossFeedback>,
    pub settled: Option<SettleEvent>,
    /// Marks left on the water-skin this step, in the order they were made.
    pub splashes: Vec<Splash>,
}
