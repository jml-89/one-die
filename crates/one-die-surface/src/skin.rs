//! The live water-skin: tap waves in flight and ink ripples fading.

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

/// Everything currently happening on the water-skin.
#[derive(Clone, Debug)]
pub struct WaterSkin {
    ripples: [InkRipple; MAX_RIPPLES],
    ripple_cursor: usize,
    tap_waves: [TapWave; MAX_TAP_WAVES],
    tap_wave_cursor: usize,
    /// Fronts of the waves that travelled during the most recent [`Self::step`].
    fronts: Vec<WaveFront>,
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

    /// Launches a tap wave outward from `origin_xz`.
    pub const fn tap(&mut self, origin_xz: Vec2) {
        self.tap_waves[self.tap_wave_cursor] = TapWave {
            origin_xz,
            age: 0.0,
            strength: 1.0,
            reached_floater: false,
            active: true,
        };
        self.tap_wave_cursor = (self.tap_wave_cursor + 1) % MAX_TAP_WAVES;
    }

    /// Records the ink ripple left by `splash`.
    pub const fn splash(&mut self, splash: Splash) {
        self.ripples[self.ripple_cursor] = InkRipple {
            pos_xz: splash.pos_xz,
            age: 0.0,
            strength: splash.strength.clamp(0.15, 1.0),
            seed: splash.seed,
            active: true,
        };
        self.ripple_cursor = (self.ripple_cursor + 1) % MAX_RIPPLES;
    }

    /// Advances ripples and tap waves by `dt` seconds and returns every crest that reached
    /// `floater` during this step, in wave-slot order.
    pub fn step(&mut self, dt: f32, floater: Footprint) -> Vec<WaveArrival> {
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
        arrivals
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

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;

    #[test]
    fn tap_wave_reaches_a_distant_floater_once_after_travelling() {
        let mut skin = WaterSkin::new();
        let floater = Footprint {
            center_xz: Vec2::ZERO,
            radius: 0.42,
        };
        skin.tap(Vec2::new(-2.0, 0.0));

        // The crest needs (2.0 - 0.42) / 5.2 s, about 37 ticks, to cover the gap.
        for _ in 0..30 {
            assert_eq!(skin.step(DT, floater), []);
            assert_eq!(skin.wave_fronts().len(), 1);
        }
        let mut arrivals = Vec::new();
        for _ in 0..20 {
            arrivals.extend(skin.step(DT, floater));
        }
        assert_eq!(
            arrivals,
            [WaveArrival {
                origin_xz: Vec2::new(-2.0, 0.0),
                strength: 1.0,
            }]
        );

        // It never arrives twice, and it dies out after its lifetime.
        for _ in 0..400 {
            assert_eq!(skin.step(DT, floater), []);
        }
        assert!(skin.wave_fronts().is_empty());
        assert!(skin.snapshot().tap_waves.iter().all(|w| !w.active));
    }

    #[test]
    fn tap_beneath_the_floater_arrives_on_the_next_step() {
        let mut skin = WaterSkin::new();
        let floater = Footprint {
            center_xz: Vec2::new(1.0, 1.0),
            radius: 0.42,
        };
        skin.tap(Vec2::new(1.1, 1.0));
        assert_eq!(skin.step(DT, floater).len(), 1);
    }

    #[test]
    fn splashes_leave_clamped_ripples_that_fade_and_recycle() {
        let mut skin = WaterSkin::new();
        let floater = Footprint {
            center_xz: Vec2::ZERO,
            radius: 0.42,
        };
        for i in 0..=MAX_RIPPLES {
            skin.splash(Splash {
                pos_xz: Vec2::new(i as f32, 0.0),
                strength: 5.0,
                seed: 1.0,
            });
        }
        let snap = skin.snapshot();
        assert!(snap.ripples.iter().all(|r| r.active && r.strength <= 1.0));
        assert!(
            (snap.ripples[0].pos_xz.x - MAX_RIPPLES as f32).abs() < f32::EPSILON,
            "the oldest slot is recycled first"
        );

        for _ in 0..400 {
            skin.step(DT, floater);
        }
        assert!(skin.snapshot().ripples.iter().all(|r| !r.active));
    }
}
