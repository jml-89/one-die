//! Deterministic multi-rate simulation clock and real-time fixed-timestep accumulator.
//!
//! The simulation advances in discrete integer ticks at [`PHYSICS_HZ`] (120 Hz):
//! - **Physics & water-skin (120 Hz):** Every tick runs rigid-body die physics with fixed
//!   [`PHYSICS_SUBSTEPS`] (`360 Hz` internal solver) and the under-surface nudge spring.
//! - **Pond kinematics & timers (60 Hz):** Every [`KINEMATICS_DIVIDER`]nd tick integrates creature
//!   locomotion, pellets, bubbles, ripples, decays, and timers.
//! - **Ecology & AI decisions (15 Hz):** Every [`BEHAVIOR_DIVIDER`]th tick runs mood transitions,
//!   boids/schooling steering intent, drop-off cliff sensing, and macro-cell region streaming.
//!
//! Headless tests can step or fast-forward [`SimClock`] directly without any wall clock or
//! presentation involvement; interactive hosts drive the simulation through [`FixedStepDriver`].

/// Base simulation tick rate in Hertz (rigid-body die physics and water-skin contact).
pub const PHYSICS_HZ: u32 = 120;

/// Fixed rigid-body physics timestep in seconds (`f64`).
pub const PHYSICS_DT_F64: f64 = 1.0 / (PHYSICS_HZ as f64);

/// Fixed rigid-body physics timestep in seconds (`f32`).
pub const PHYSICS_DT: f32 = 1.0 / (PHYSICS_HZ as f32);

/// Deterministic internal contact substeps per physics tick (`120 * 3 = 360 Hz` solver).
pub const PHYSICS_SUBSTEPS: usize = 3;

/// Number of base physics ticks per pond kinematics step (`120 / 2 = 60 Hz`).
pub const KINEMATICS_DIVIDER: u64 = 2;

/// Fixed pond kinematics timestep in seconds (`1 / 60 s`).
pub const KINEMATICS_DT: f32 = (KINEMATICS_DIVIDER as f32) * PHYSICS_DT;

/// Number of base physics ticks per creature AI / ecology decision step (`120 / 8 = 15 Hz`).
pub const BEHAVIOR_DIVIDER: u64 = 8;

/// Fixed creature AI / ecology decision timestep in seconds (`1 / 15 s`).
pub const BEHAVIOR_DT: f32 = (BEHAVIOR_DIVIDER as f32) * PHYSICS_DT;

/// Monotonic discrete simulation tick index at [`PHYSICS_HZ`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SimTick(pub u64);

impl SimTick {
    /// Returns the exact elapsed simulation time in seconds as `f64`.
    #[must_use]
    pub const fn elapsed_sec_f64(self) -> f64 {
        (self.0 as f64) * PHYSICS_DT_F64
    }

    /// Returns the elapsed simulation time narrowed to `f32` for local trig evaluations.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "f64 -> f32 narrowing for shader/wave trig evaluation is intentional at the call boundary"
    )]
    pub const fn elapsed_sec_f32(self) -> f32 {
        self.elapsed_sec_f64() as f32
    }

    /// Returns the next tick index.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    /// Whether the 60 Hz pond kinematics cadence fires on this tick.
    #[must_use]
    pub const fn runs_kinematics(self) -> bool {
        self.0.is_multiple_of(KINEMATICS_DIVIDER)
    }

    /// Whether the 15 Hz ecology & creature AI behavior cadence fires on this tick.
    #[must_use]
    pub const fn runs_behavior(self) -> bool {
        self.0.is_multiple_of(BEHAVIOR_DIVIDER)
    }
}

/// Clamped `[0.0, 1.0]` interpolation factor between the previous and current simulation snapshots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderAlpha(f32);

impl RenderAlpha {
    /// Start of the interpolation interval (matches `prev_snapshot`).
    pub const ZERO: Self = Self(0.0);
    /// End of the interpolation interval (matches `curr_snapshot`).
    pub const ONE: Self = Self(1.0);

    /// Constructs a clamped `[0.0, 1.0]` interpolation factor, defaulting non-finite inputs to `1.0`.
    #[must_use]
    pub const fn new(value: f32) -> Self {
        if value.is_finite() {
            Self(value.clamp(0.0, 1.0))
        } else {
            Self::ONE
        }
    }

    /// Returns the inner `f32` in `[0.0, 1.0]`.
    #[must_use]
    pub const fn value(self) -> f32 {
        self.0
    }
}

impl Default for RenderAlpha {
    fn default() -> Self {
        Self::ONE
    }
}

/// Pure discrete clock owned by the simulation domain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SimClock {
    tick: SimTick,
}

impl SimClock {
    /// Creates a new simulation clock starting at tick 0.
    #[must_use]
    pub const fn new() -> Self {
        Self { tick: SimTick(0) }
    }

    /// Current discrete tick index.
    #[must_use]
    pub const fn tick(self) -> SimTick {
        self.tick
    }

    /// Exact elapsed simulation seconds as `f64`.
    #[must_use]
    pub const fn elapsed_sec_f64(self) -> f64 {
        self.tick.elapsed_sec_f64()
    }

    /// Advances the clock by one base physics tick and returns the new [`SimTick`].
    pub const fn advance_tick(&mut self) -> SimTick {
        self.tick = self.tick.next();
        self.tick
    }

    /// Converts a duration in seconds to the nearest non-negative number of base ticks.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "seconds is validated to be finite and non-negative, clamped below u64::MAX ticks"
    )]
    pub fn ticks_for_seconds(seconds: f64) -> u64 {
        if !seconds.is_finite() || seconds <= 0.0 {
            return 0;
        }
        let max_seconds = (u64::MAX as f64) * PHYSICS_DT_F64 * 0.5;
        let clamped = seconds.min(max_seconds);
        (clamped * f64::from(PHYSICS_HZ)).round() as u64
    }
}

/// Configuration for the real-time fixed-timestep accumulator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixedStepConfig {
    /// Maximum host frame delta accepted per frame before clamping (spiral-of-death guard).
    pub max_frame_dt_sec: f64,
    /// Hard cap on fixed physics ticks executed during a single render frame.
    pub max_ticks_per_frame: u32,
}

impl Default for FixedStepConfig {
    fn default() -> Self {
        Self {
            // 100 ms max frame delta protects against tab backgrounding or GC pauses.
            max_frame_dt_sec: 0.1,
            // Up to 8 ticks at 120 Hz (~66.7 ms) per frame keeps low-FPS recovery responsive
            // without spiraling on slow software WebGL.
            max_ticks_per_frame: 8,
        }
    }
}

/// Result of feeding a host render-frame delta into [`FixedStepDriver`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStepPlan {
    /// Sanitized host delta (in seconds) that was actually accepted.
    pub clamped_dt_sec: f64,
    /// Number of discrete fixed simulation ticks to execute this frame.
    pub ticks_to_run: u32,
    /// Remainder interpolation factor in `[0.0, 1.0]` for rendering between `prev` and `curr`.
    pub alpha: RenderAlpha,
}

/// Fixed-timestep accumulator ("Fix Your Timestep") that converts variable display frame deltas
/// into deterministic [`PHYSICS_HZ`] simulation ticks plus a [`RenderAlpha`] remainder.
#[derive(Clone, Copy, Debug)]
pub struct FixedStepDriver {
    config: FixedStepConfig,
    accumulator_sec: f64,
}

impl FixedStepDriver {
    /// Creates a new fixed-step accumulator with the given guard configuration.
    #[must_use]
    pub const fn new(config: FixedStepConfig) -> Self {
        Self {
            config,
            accumulator_sec: 0.0,
        }
    }

    /// Consumes a raw host frame delta (in seconds) and computes how many fixed ticks to run
    /// along with the post-step interpolation alpha.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "accumulator remainder divided by PHYSICS_DT_F64 is bounded to [0.0, 1.0]"
    )]
    pub fn consume_frame(&mut self, raw_dt_sec: f64) -> FrameStepPlan {
        let clamped_dt_sec = if raw_dt_sec.is_finite() && raw_dt_sec > 0.0 {
            raw_dt_sec.min(self.config.max_frame_dt_sec.max(0.0))
        } else {
            0.0
        };

        self.accumulator_sec += clamped_dt_sec;

        let mut ticks_to_run = 0u32;
        while self.accumulator_sec + 1e-12 >= PHYSICS_DT_F64
            && ticks_to_run < self.config.max_ticks_per_frame
        {
            self.accumulator_sec = (self.accumulator_sec - PHYSICS_DT_F64).max(0.0);
            ticks_to_run += 1;
        }

        // If we hit the per-frame tick cap, drop excess backlog rather than spiraling.
        if ticks_to_run == self.config.max_ticks_per_frame && self.accumulator_sec > PHYSICS_DT_F64
        {
            self.accumulator_sec = PHYSICS_DT_F64;
        }

        let alpha = RenderAlpha::new((self.accumulator_sec / PHYSICS_DT_F64) as f32);
        FrameStepPlan {
            clamped_dt_sec,
            ticks_to_run,
            alpha,
        }
    }

    /// Current unconsumed remainder in seconds.
    #[must_use]
    pub const fn accumulator_sec(&self) -> f64 {
        self.accumulator_sec
    }

    /// Resets any accumulated remainder (for example, after an explicit pause/resume).
    pub const fn reset(&mut self) {
        self.accumulator_sec = 0.0;
    }
}

impl Default for FixedStepDriver {
    fn default() -> Self {
        Self::new(FixedStepConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_rate_cadences_align_cleanly_on_integer_divisors() {
        assert_eq!(PHYSICS_HZ, 120);
        assert_eq!(u64::from(PHYSICS_HZ) / KINEMATICS_DIVIDER, 60);
        assert_eq!(u64::from(PHYSICS_HZ) / BEHAVIOR_DIVIDER, 15);

        let mut kin_hits = 0u32;
        let mut beh_hits = 0u32;
        let mut clock = SimClock::new();
        for _ in 0..PHYSICS_HZ {
            let tick = clock.advance_tick();
            if tick.runs_kinematics() {
                kin_hits += 1;
            }
            if tick.runs_behavior() {
                beh_hits += 1;
            }
        }
        assert_eq!(kin_hits, 60);
        assert_eq!(beh_hits, 15);
        assert!((clock.elapsed_sec_f64() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn fixed_step_driver_produces_same_ticks_across_refresh_rates() {
        let mut d30 = FixedStepDriver::default();
        let mut d60 = FixedStepDriver::default();
        let mut d144 = FixedStepDriver::default();

        let mut t30 = 0u32;
        for _ in 0..30 {
            t30 += d30.consume_frame(1.0 / 30.0).ticks_to_run;
        }
        let mut t60 = 0u32;
        for _ in 0..60 {
            t60 += d60.consume_frame(1.0 / 60.0).ticks_to_run;
        }
        let mut t144 = 0u32;
        for _ in 0..144 {
            t144 += d144.consume_frame(1.0 / 144.0).ticks_to_run;
        }

        assert_eq!(t30, 120);
        assert_eq!(t60, 120);
        assert_eq!(t144, 120);
    }

    #[test]
    fn fixed_step_driver_guards_against_spikes_and_bad_deltas() {
        let mut driver = FixedStepDriver::default();

        let bad = driver.consume_frame(f64::NAN);
        assert_eq!(bad.ticks_to_run, 0);
        assert_eq!(bad.clamped_dt_sec, 0.0);

        let neg = driver.consume_frame(-0.5);
        assert_eq!(neg.ticks_to_run, 0);

        let spike = driver.consume_frame(5.0);
        assert_eq!(
            spike.ticks_to_run,
            FixedStepConfig::default().max_ticks_per_frame
        );
        assert!((0.0..=1.0).contains(&spike.alpha.value()));
    }
}
