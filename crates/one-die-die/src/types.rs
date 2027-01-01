//! Value types, limits, and events published by the die context.

use glam::{Vec2, Vec3};

pub const MAX_RIPPLES: usize = 8;
pub const MAX_TABLE_WAVES: usize = 4;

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

/// Tactile feedback metrics emitted when the die is launched by a direct tap or arriving table wave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TossFeedback {
    /// Launch energy normalized to ~0.25..1.0.
    pub intensity: f32,
    /// 0.0 (centered pop) .. 1.0 (snappy corner/edge torque flick).
    pub spininess: f32,
}

/// Environment couplings sampled from the pond below for a single physics step.
#[derive(Clone, Copy, Debug)]
pub struct WaterSkinEnv {
    /// Canonical simulation clock in seconds (`f32` narrowed from `SimTick`).
    pub sim_time_sec: f32,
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
            sim_time_sec: 0.0,
            calmness: 0.65,
            portal_drift_xz: Vec2::ZERO,
            under_nudge_lift: 0.0,
            under_nudge_tilt: Vec2::ZERO,
        }
    }
}

/// Events and active wave snapshot produced by one fixed rigid-body physics step.
#[derive(Clone, Debug, Default)]
pub struct DieStepOutcome {
    pub impacts: Vec<ImpactEvent>,
    pub wave_tosses: Vec<TossFeedback>,
    pub settled: Option<SettleEvent>,
    pub active_waves: [(Vec2, f32, bool); MAX_TABLE_WAVES],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InkRipple {
    pub pos_xz: Vec2,
    pub age: f32,
    pub strength: f32,
    pub seed: f32,
    pub active: bool,
}

/// An expanding risograph ripple launched by tapping the water-skin.
/// Travels outward at [`one_die_terrain::TABLE_WAVE_SPEED`] and rolls the die when the crest reaches it.
#[derive(Clone, Copy, Debug, Default)]
pub struct TableWave {
    pub origin_xz: Vec2,
    pub age: f32,
    pub strength: f32,
    pub hit_die: bool,
    pub active: bool,
}
