//! The pond's mood: the few pond-wide feelings everything beneath the water-skin shares.

/// Pond-wide mood scalars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    /// Decaying `0..1` wonder raised by rites, awakenings and the Deep Drifter.
    pub awe: f32,
    /// Decaying `0..1` eagerness after food is offered.
    pub feeding_excitement: f32,
    /// Water stillness (`0.08` agitated .. `1.0` crystal calm).
    pub calmness: f32,
    /// Seconds the floater has rested undisturbed (capped).
    pub floater_still_time: f32,
    /// `0..1` sense of mystery that builds as relics awaken and the Deep Drifter passes.
    pub mystery_resonance: f32,
    /// Simulation time of the most recent tap, in seconds.
    pub last_tap_time_sec: f64,
}

impl Mood {
    /// The mood of a pond nobody has touched yet.
    #[must_use]
    pub const fn untouched() -> Self {
        Self {
            awe: 0.0,
            feeding_excitement: 0.0,
            calmness: 0.68,
            floater_still_time: 0.0,
            mystery_resonance: 0.0,
            last_tap_time_sec: -10.0,
        }
    }
}
