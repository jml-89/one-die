//! Rite fields: the lingering influences a performed rite leaves in the water.

use glam::Vec2;

/// The fields left behind by the Current, Rain, Hearth and Window rites, and the pulse of a
/// resonant one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiteFields {
    pub current_center_xz: Vec2,
    pub current_dir: Vec2,
    pub current_strength: f32,
    pub rain_center_xz: Vec2,
    pub rain_timer: f32,
    pub rain_drop_accum: f32,
    pub hearth_center_xz: Vec2,
    pub hearth_glow: f32,
    pub hearth_bubble_accum: f32,
    pub clarity_center_xz: Vec2,
    pub clarity_window: f32,
    pub resonance_pulse: f32,
}

impl RiteFields {
    /// No rite has left a trace.
    #[must_use]
    pub const fn quiet() -> Self {
        Self {
            current_center_xz: Vec2::ZERO,
            current_dir: Vec2::X,
            current_strength: 0.0,
            rain_center_xz: Vec2::ZERO,
            rain_timer: 0.0,
            rain_drop_accum: 0.0,
            hearth_center_xz: Vec2::ZERO,
            hearth_glow: 0.0,
            hearth_bubble_accum: 0.0,
            clarity_center_xz: Vec2::ZERO,
            clarity_window: 0.0,
            resonance_pulse: 0.0,
        }
    }
}
