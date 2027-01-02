//! Rite fields: the lingering influences a performed rite leaves in the water.

use num_traits::Float;

use glam::Vec2;

use crate::waters::{Glow, Stir};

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

impl RiteFields {
    /// Lets every field fade over `dt` seconds.
    #[must_use]
    pub fn fade(mut self, dt: f32) -> Self {
        self.current_strength *= (-0.28 * dt).exp();
        if self.current_strength < 0.004 {
            self.current_strength = 0.0;
        }
        self.hearth_glow *= (-0.15 * dt).exp();
        if self.hearth_glow < 0.004 {
            self.hearth_glow = 0.0;
        }
        self.clarity_window *= (-0.17 * dt).exp();
        if self.clarity_window < 0.004 {
            self.clarity_window = 0.0;
        }
        self.resonance_pulse *= (-0.55 * dt).exp();
        if self.resonance_pulse < 0.004 {
            self.resonance_pulse = 0.0;
        }
        self
    }

    /// Advances the rain shower by `dt` seconds and says how many droplets fall in that time
    /// (at most eight, so a long step never floods the skin).
    #[must_use]
    pub fn rain_tick(mut self, dt: f32) -> (Self, usize) {
        let mut drops = 0;
        if self.rain_timer > 0.0 {
            self.rain_timer = (self.rain_timer - dt).max(0.0);
            self.rain_drop_accum += dt;
            let drop_interval = 0.19;
            for _ in 0..8 {
                if self.rain_drop_accum < drop_interval {
                    break;
                }
                self.rain_drop_accum -= drop_interval;
                drops += 1;
            }
        }
        (self, drops)
    }

    /// Advances the hearth's thermal plume by `dt` seconds and says how many pearls of warm
    /// air it releases in that time (at most four).
    #[must_use]
    pub fn hearth_tick(mut self, dt: f32) -> (Self, usize) {
        let mut pearls = 0;
        if self.hearth_glow > 0.14 {
            self.hearth_bubble_accum += dt * self.hearth_glow;
            let pearl_interval = 0.24;
            for _ in 0..4 {
                if self.hearth_bubble_accum < pearl_interval {
                    break;
                }
                self.hearth_bubble_accum -= pearl_interval;
                pearls += 1;
            }
        } else {
            self.hearth_bubble_accum = 0.0;
        }
        (self, pearls)
    }

    /// Horizontal flow of the open current at `pos_xz`: a stream along its heading that curls
    /// away to either side.
    #[must_use]
    pub fn current_flow(&self, pos_xz: Vec2) -> Vec2 {
        if self.current_strength < 0.01 {
            return Vec2::ZERO;
        }
        let rel = pos_xz - self.current_center_xz;
        let d = rel.length();
        let falloff = (-(d * d) / (7.5 * 7.5)).exp() * self.current_strength;
        if falloff < 0.005 {
            return Vec2::ZERO;
        }
        let perp = Vec2::new(-self.current_dir.y, self.current_dir.x);
        let side = if rel.dot(perp) >= 0.0 { 1.0 } else { -1.0 };
        let tang = if d > 0.15 {
            Vec2::new(-rel.y, rel.x) / d * side
        } else {
            Vec2::ZERO
        };
        (self.current_dir * 1.15 + tang * 0.65) * falloff
    }

    /// Strength of the hearth's warm updraft at `pos_xz` (`0..1`).
    #[must_use]
    pub fn updraft_at(&self, pos_xz: Vec2) -> f32 {
        if self.hearth_glow < 0.01 {
            return 0.0;
        }
        let d2 = pos_xz.distance_squared(self.hearth_center_xz);
        (-d2 / (3.4 * 3.4)).exp() * self.hearth_glow.clamp(0.0, 1.0)
    }

    /// How these fields stir the water at `pos_xz`.
    #[must_use]
    pub fn stir_at(&self, pos_xz: Vec2) -> Stir {
        Stir {
            current: self.current_flow(pos_xz),
            updraft: self.updraft_at(pos_xz),
            updraft_center_xz: self.hearth_center_xz,
        }
    }

    /// The revealing light these fields leave standing in the water.
    #[must_use]
    pub const fn glow(&self) -> Glow {
        Glow {
            clarity_center_xz: self.clarity_center_xz,
            clarity: self.clarity_window,
            warmth_center_xz: self.hearth_center_xz,
            warmth: self.hearth_glow,
        }
    }

    /// Opens a current at `center_xz` flowing along `dir`.
    #[must_use]
    pub const fn with_current(mut self, center_xz: Vec2, dir: Vec2, strength: f32) -> Self {
        self.current_center_xz = center_xz;
        self.current_dir = dir;
        self.current_strength = strength;
        self
    }

    /// Begins a rain shower of `duration` seconds over `center_xz`.
    #[must_use]
    pub const fn with_rain(mut self, center_xz: Vec2, duration: f32) -> Self {
        self.rain_center_xz = center_xz;
        self.rain_timer = duration;
        self.rain_drop_accum = 0.0;
        self
    }

    /// Lights the hearth at `center_xz`; its warmth thins out any rain still falling.
    #[must_use]
    pub fn with_hearth(mut self, center_xz: Vec2) -> Self {
        self.hearth_center_xz = center_xz;
        self.hearth_glow = 1.0;
        self.hearth_bubble_accum = 0.0;
        self.rain_timer *= 0.25;
        self
    }

    /// Opens the clear window at `center_xz`.
    #[must_use]
    pub const fn with_window(mut self, center_xz: Vec2) -> Self {
        self.clarity_center_xz = center_xz;
        self.clarity_window = 1.0;
        self
    }
}
