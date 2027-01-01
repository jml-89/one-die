//! The pond's mood: the few pond-wide feelings everything beneath the water-skin shares.

use num_traits::Float;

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

impl Mood {
    /// The mood after hearing a tap at `sim_time_sec`, and the seconds since the tap before it:
    /// taps in quick succession agitate the water more.
    #[must_use]
    pub fn on_tap(mut self, sim_time_sec: f64) -> (Self, f64) {
        let since_last = (sim_time_sec - self.last_tap_time_sec).max(0.0);
        self.last_tap_time_sec = sim_time_sec;
        self.floater_still_time = 0.0;
        let agitation = if since_last < 0.55 {
            0.24
        } else if since_last < 1.35 {
            0.12
        } else {
            0.05
        };
        self.calmness = (self.calmness - agitation).clamp(0.08, 1.0);
        (self, since_last)
    }

    /// Lets wonder and feeding eagerness fade over `dt` seconds.
    #[must_use]
    pub fn fade(mut self, dt: f32) -> Self {
        self.awe *= (-0.95 * dt).exp();
        if self.awe < 0.004 {
            self.awe = 0.0;
        }
        self.feeding_excitement *= (-0.08 * dt).exp();
        if self.feeding_excitement < 0.004 {
            self.feeding_excitement = 0.0;
        }
        self
    }

    /// Lets the water settle over `dt` seconds. A resting floater calms it quickly, more so
    /// inside a still eye (`in_eye`, `0..1`) or under an open clear window (`clarity`, `0..1`).
    #[must_use]
    pub fn settle(mut self, dt: f32, floater_resting: bool, in_eye: f32, clarity: f32) -> Self {
        let calm_rate = if floater_resting {
            0.14 + in_eye * 0.14 + clarity * 0.20
        } else {
            0.035
        };
        self.calmness = (self.calmness + calm_rate * dt).clamp(0.08, 1.0);
        if floater_resting {
            self.floater_still_time = (self.floater_still_time + dt).min(120.0);
        } else {
            self.floater_still_time = 0.0;
        }
        self
    }

    /// The mood with `amount` more wonder in it (capped at `1.0`).
    #[must_use]
    pub const fn awed(mut self, amount: f32) -> Self {
        self.awe = (self.awe + amount).min(1.0);
        self
    }

    /// The mood with `amount` more mystery in it (capped at `1.0`).
    #[must_use]
    pub const fn deepened(mut self, amount: f32) -> Self {
        self.mystery_resonance = (self.mystery_resonance + amount).min(1.0);
        self
    }
}
