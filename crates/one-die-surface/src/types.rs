//! Value types and limits published by the water-skin context.

use glam::Vec2;

/// Maximum number of ink ripples alive at once; the oldest is overwritten.
pub const MAX_RIPPLES: usize = 8;
/// Maximum number of tap waves travelling at once; the oldest is overwritten.
pub const MAX_TAP_WAVES: usize = 4;

/// Propagation speed of a tap wave in world units per second.
pub const TAP_WAVE_SPEED: f32 = 5.2;
/// Lifetime of a tap wave in seconds.
pub const TAP_WAVE_MAX_AGE: f32 = 2.6;
/// Lifetime of an ink ripple in seconds.
pub const INK_RIPPLE_MAX_AGE: f32 = 3.2;

/// Something striking or leaving the water-skin hard enough to mark it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    /// Where on the skin it landed.
    pub pos_xz: Vec2,
    /// How hard, nominally `0.15..=1.0` (clamped when recorded).
    pub strength: f32,
    /// Per-splash variation seed supplied by whoever made the splash.
    pub seed: f32,
}

/// A fading ink ring left on the skin by a [`Splash`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InkRipple {
    pub pos_xz: Vec2,
    pub age: f32,
    pub strength: f32,
    pub seed: f32,
    pub active: bool,
}

/// An expanding wave launched by tapping the water-skin.
///
/// Its crest travels outward at [`TAP_WAVE_SPEED`] for [`TAP_WAVE_MAX_AGE`] seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TapWave {
    pub origin_xz: Vec2,
    pub age: f32,
    pub strength: f32,
    /// Whether the crest has already reached the floater (each wave arrives at most once).
    pub reached_floater: bool,
    pub active: bool,
}

/// The patch of water-skin occupied by whatever floats on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    /// Horizontal center of the floater.
    pub center_xz: Vec2,
    /// Horizontal distance from its center at which an approaching crest first touches it.
    pub radius: f32,
}

/// A tap-wave crest reaching the floater's [`Footprint`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveArrival {
    /// Where the wave was launched from.
    pub origin_xz: Vec2,
    /// Strength the wave was launched with.
    pub strength: f32,
}

/// Where one travelling tap wave stood after the most recent step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveFront {
    /// Where the wave was launched from.
    pub origin_xz: Vec2,
    /// Seconds since launch; the crest radius is `age * speed`.
    pub age: f32,
    /// Crest speed in world units per second.
    pub speed: f32,
}
