//! The live water-skin: tap waves in flight and ink ripples fading.

use alloc::vec::Vec;

use glam::Vec2;

use crate::types::{
    Footprint, InkRipple, Splash, TapWave, WaveArrival, WaveFront, INK_RIPPLE_MAX_AGE, MAX_RIPPLES,
    MAX_TAP_WAVES, TAP_WAVE_MAX_AGE, TAP_WAVE_SPEED,
};

/// Immutable water-skin state captured at a discrete simulation tick.
#[derive(Clone, Debug)]
pub struct WaterSkinSnapshot {
    pub ripples: [InkRipple; MAX_RIPPLES],
    pub tap_waves: [TapWave; MAX_TAP_WAVES],
}

/// Everything currently happening on the water-skin, as a plain value.
///
/// Every operation consumes a skin and returns the skin that results.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterSkin {
    pub ripples: [InkRipple; MAX_RIPPLES],
    /// Slot the next ink ripple overwrites.
    pub ripple_cursor: usize,
    pub tap_waves: [TapWave; MAX_TAP_WAVES],
    /// Slot the next tap wave overwrites.
    pub tap_wave_cursor: usize,
    /// Fronts of the waves that travelled during the most recent [`Self::step`].
    pub fronts: Vec<WaveFront>,
}

impl WaterSkin {
    /// Creates a still, unmarked water-skin.
    #[must_use]
    pub fn new() -> Self {
        Self {
            ripples: [InkRipple::default(); MAX_RIPPLES],
            ripple_cursor: 0,
            tap_waves: [TapWave::default(); MAX_TAP_WAVES],
            tap_wave_cursor: 0,
            fronts: Vec::with_capacity(MAX_TAP_WAVES),
        }
    }

    /// The skin with a tap wave launched outward from `origin_xz`.
    #[must_use]
    pub const fn tap(mut self, origin_xz: Vec2) -> Self {
        self.tap_waves[self.tap_wave_cursor] = TapWave {
            origin_xz,
            age: 0.0,
            strength: 1.0,
            reached_floater: false,
            active: true,
        };
        self.tap_wave_cursor = (self.tap_wave_cursor + 1) % MAX_TAP_WAVES;
        self
    }

    /// The skin marked with the ink ripple left by `splash`.
    #[must_use]
    pub const fn splash(mut self, splash: Splash) -> Self {
        self.ripples[self.ripple_cursor] = InkRipple {
            pos_xz: splash.pos_xz,
            age: 0.0,
            strength: splash.strength.clamp(0.15, 1.0),
            seed: splash.seed,
            active: true,
        };
        self.ripple_cursor = (self.ripple_cursor + 1) % MAX_RIPPLES;
        self
    }

    /// Advances ripples and tap waves by `dt` seconds, returning the resulting skin and every
    /// crest that reached `floater` during this step, in wave-slot order.
    #[must_use]
    pub fn step(mut self, dt: f32, floater: Footprint) -> (Self, Vec<WaveArrival>) {
        for r in &mut self.ripples {
            if r.active {
                r.age += dt;
                if r.age > INK_RIPPLE_MAX_AGE {
                    r.active = false;
                }
            }
        }

        let mut arrivals = Vec::new();
        self.fronts.clear();
        for w in &mut self.tap_waves {
            if !w.active {
                continue;
            }
            w.age += dt;
            self.fronts.push(WaveFront {
                origin_xz: w.origin_xz,
                age: w.age,
                speed: TAP_WAVE_SPEED,
            });
            let radius = w.age * TAP_WAVE_SPEED;
            if !w.reached_floater {
                let dist = floater.center_xz.distance(w.origin_xz);
                let trigger_r = (dist - floater.radius).max(0.0);
                if radius >= trigger_r {
                    w.reached_floater = true;
                    arrivals.push(WaveArrival {
                        origin_xz: w.origin_xz,
                        strength: w.strength,
                    });
                }
            }
            if w.age > TAP_WAVE_MAX_AGE {
                w.active = false;
            }
        }
        (self, arrivals)
    }

    /// Fronts of the tap waves that travelled during the most recent [`Self::step`].
    #[must_use]
    pub fn wave_fronts(&self) -> &[WaveFront] {
        &self.fronts
    }

    /// Captures the published, immutable view of the water-skin.
    #[must_use]
    pub const fn snapshot(&self) -> WaterSkinSnapshot {
        WaterSkinSnapshot {
            ripples: self.ripples,
            tap_waves: self.tap_waves,
        }
    }
}

impl Default for WaterSkin {
    fn default() -> Self {
        Self::new()
    }
}
