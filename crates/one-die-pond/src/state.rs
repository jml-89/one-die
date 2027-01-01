//! The pond aggregate: its private live state, construction, and cheap field queries.

use alloc::vec::Vec;
use num_traits::Euclid;
use num_traits::Float;

use glam::Vec2;
use one_die_terrain::nearest_basin;

use crate::bubbles::Bubbles;
use crate::entities::{CreatureKind, DeepDrifter};
use crate::eye::QuietEye;
use crate::fields::RiteFields;
use crate::flora::Flora;
use crate::larder::Larder;
use crate::mood::Mood;
use crate::motes::Motes;
use crate::nudge::UnderNudge;
use crate::reliquary::Reliquary;
use crate::ripples::Ripples;
use crate::shoal::Shoal;

/// Complete autonomous mystery pond ecosystem beneath the water-skin, mediated by the Portal Die.
///
/// This is the pond's whole state as a plain value, its generator state included. Every
/// operation consumes a pond and returns the pond that results.
#[derive(Clone, Debug, PartialEq)]
pub struct PondState {
    /// Every native creature alive in the pond.
    pub shoal: Shoal,
    /// Food pellets adrift.
    pub larder: Larder,
    /// Rooted habitats and inert scenery.
    pub flora: Flora,
    /// Sunken Relics and the memory of their awakenings.
    pub reliquary: Reliquary,
    /// The vigil over the Spiral Basin nearest the floater.
    pub eye: QuietEye,
    /// The unseen Deep Drifter.
    pub drifter: DeepDrifter,
    pub bubbles: Bubbles,
    pub motes: Motes,
    pub ripples: Ripples,
    /// Pond-wide mood.
    pub mood: Mood,
    /// Lingering influences of performed rites.
    pub fields: RiteFields,
    /// The spring by which the pond pushes back on what rests above it.
    pub nudge: UnderNudge,
    /// How many rites have been performed in all.
    pub total_creations: u64,
    /// Macro-cells whose native inhabitants have been streamed in.
    pub populated_cells: Vec<(i32, i32)>,
    pub prng_state: u64,
    /// Set by a discrete event that should refresh creature decisions before the next
    /// scheduled behavior pass.
    pub behavior_dirty: bool,
}

impl PondState {
    pub(crate) const DEFAULT_PRNG_SEED: u64 = 0x51A7_9E37_4B2C_1D0F;

    /// Creates a new pond world using the canonical deterministic default seed.
    #[must_use]
    pub fn new() -> Self {
        Self::with_seed(Self::DEFAULT_PRNG_SEED)
    }

    /// Creates a new pond world seeded deterministically from `seed`, with its native ecology
    /// hydrated around the origin.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        let mut world = Self::barren(seed);
        world.sync_native_ecology(Vec2::ZERO);
        world.seed_initial_motes(Vec2::ZERO);
        world
    }

    /// Creates an empty pond seeded from `seed`: no creatures, flora, props, relics or motes.
    ///
    /// Nothing is hydrated until the first behavior pass, so this is the blank value to build
    /// a specific pond from with struct-update syntax.
    #[must_use]
    pub fn barren(seed: u64) -> Self {
        Self {
            shoal: Shoal::empty(),
            larder: Larder::empty(),
            flora: Flora::empty(),
            reliquary: Reliquary::empty(),
            eye: QuietEye::over(nearest_basin(Vec2::ZERO)),
            drifter: DeepDrifter::default(),
            bubbles: Bubbles::none(),
            motes: Motes::none(),
            ripples: Ripples::none(),
            mood: Mood::untouched(),
            fields: RiteFields::quiet(),
            nudge: UnderNudge::at_rest(),
            total_creations: 0,
            populated_cells: Vec::new(),
            prng_state: if seed == 0 {
                Self::DEFAULT_PRNG_SEED
            } else {
                seed
            },
            behavior_dirty: true,
        }
    }

    /// Invisible water calmness (`0.0` agitated .. `1.0` crystal-clear stillness).
    #[must_use]
    pub const fn calmness(&self) -> f32 {
        self.mood.calmness
    }

    /// Vertical meniscus lift imparted to the resting die by creatures brushing beneath the water-skin.
    #[must_use]
    pub const fn under_nudge_lift(&self) -> f32 {
        self.nudge.lift
    }

    /// Gentle surface-normal tilt `(nx, nz)` imparted to the resting die by creatures brushing beneath it.
    #[must_use]
    pub const fn under_nudge_tilt(&self) -> Vec2 {
        self.nudge.tilt
    }

    /// Gentle horizontal portal current velocity at `pos_xz` (from Face 2's Twin Current).
    #[must_use]
    pub fn portal_current_flow(&self, pos_xz: Vec2) -> Vec2 {
        if self.fields.current_strength < 0.01 {
            return Vec2::ZERO;
        }
        let rel = pos_xz - self.fields.current_center_xz;
        let d = rel.length();
        let falloff = (-(d * d) / (7.5 * 7.5)).exp() * self.fields.current_strength;
        if falloff < 0.005 {
            return Vec2::ZERO;
        }
        let perp = Vec2::new(-self.fields.current_dir.y, self.fields.current_dir.x);
        let side = if rel.dot(perp) >= 0.0 { 1.0 } else { -1.0 };
        let tang = if d > 0.15 {
            Vec2::new(-rel.y, rel.x) / d * side
        } else {
            Vec2::ZERO
        };
        (self.fields.current_dir * 1.15 + tang * 0.65) * falloff
    }

    /// Subtle silk-drift applied to the resting die itself when riding Face 2's Twin Current.
    #[must_use]
    pub fn floater_drift(&self, floater_xz: Vec2) -> Vec2 {
        self.portal_current_flow(floater_xz) * 0.18
    }

    /// Local current intensity around a habitat for swaying kelp reeds.
    #[must_use]
    pub fn habitat_current_boost(&self, pos_xz: Vec2) -> f32 {
        self.portal_current_flow(pos_xz).length().clamp(0.0, 1.0)
    }

    /// Smooth `0..1` rising thermal updraft strength at `pos_xz` inside Face 4's Warm Lantern Hearth.
    #[must_use]
    pub fn thermal_updraft_at(&self, pos_xz: Vec2) -> f32 {
        if self.fields.hearth_glow < 0.01 {
            return 0.0;
        }
        let d2 = pos_xz.distance_squared(self.fields.hearth_center_xz);
        (-d2 / (3.4 * 3.4)).exp() * self.fields.hearth_glow.clamp(0.0, 1.0)
    }

    /// The pond after hearing a user tap/roll cadence event at canonical `sim_time_sec`.
    #[must_use]
    pub fn on_tap(mut self, sim_time_sec: f64) -> Self {
        let since_last = (sim_time_sec - self.mood.last_tap_time_sec).max(0.0);
        self.mood.last_tap_time_sec = sim_time_sec;
        self.mood.floater_still_time = 0.0;
        let agitation = if since_last < 0.55 {
            0.24
        } else if since_last < 1.35 {
            0.12
        } else {
            0.05
        };
        self.mood.calmness = (self.mood.calmness - agitation).clamp(0.08, 1.0);
        if since_last < 0.85 {
            self.eye.charge *= 0.45;
        }
        self
    }

    /// Number of currently active uneaten food pellets in the pond.
    #[must_use]
    pub fn active_pellet_count(&self) -> usize {
        self.larder.pellets.iter().filter(|p| p.active).count()
    }

    /// Local pond life richness around `pos_xz` (`0..1`) so the camera breathes gently wider
    /// as native creatures gather around the portal.
    #[must_use]
    pub fn local_richness(&self, pos_xz: Vec2) -> f32 {
        let mut score = 0.0_f32;
        for c in &self.shoal.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
            if d < 5.8 {
                let w = match c.kind {
                    CreatureKind::Leviathan => 0.28,
                    CreatureKind::Turtle => 0.14,
                    CreatureKind::Koi => 0.12,
                    CreatureKind::Lantern => 0.11,
                    CreatureKind::Minnow => 0.06,
                };
                score += (1.0 - d / 5.8) * w;
            }
        }
        for h in &self.flora.habitats {
            let d = h.pos_xz.distance(pos_xz);
            if d < 5.5 {
                score += (1.0 - d / 5.5) * 0.065;
            }
        }
        for p in &self.flora.env_props {
            let d = p.pos_xz.distance(pos_xz);
            if d < 5.2 {
                score += (1.0 - d / 5.2) * 0.055;
            }
        }
        let pellet_bonus = (self.active_pellet_count() as f32 * 0.05).min(0.24);
        let portal_bonus =
            (self.fields.clarity_window * 0.16 + self.fields.hearth_glow * 0.12).min(0.22);
        (score + pellet_bonus + portal_bonus).clamp(0.0, 1.0)
    }

    /// Steps the damped two-way portal under-surface nudge spring at the 120 Hz physics rate.
    #[must_use]
    pub fn step_under_nudge_spring(mut self, dt: f32) -> Self {
        let lift_acc = -self.nudge.lift * 28.0 - self.nudge.lift_vel * 6.8;
        self.nudge.lift_vel += lift_acc * dt;
        self.nudge.lift = (self.nudge.lift + self.nudge.lift_vel * dt).clamp(-0.025, 0.055);

        let tilt_acc = -self.nudge.tilt * 22.0 - self.nudge.tilt_vel * 5.8;
        self.nudge.tilt_vel += tilt_acc * dt;
        self.nudge.tilt += self.nudge.tilt_vel * dt;
        if self.nudge.tilt.length() > 0.10 {
            self.nudge.tilt = self.nudge.tilt.normalize() * 0.10;
        }
        self
    }

    pub(crate) fn next_rand(&mut self) -> f32 {
        self.prng_state = self
            .prng_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.prng_state >> 40) as f32) / ((1u32 << 24) as f32)
    }

    pub(crate) fn rand_range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_rand()
    }
}

impl Default for PondState {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn wrap_angle(a: f32) -> f32 {
    Euclid::rem_euclid(&(a + core::f32::consts::PI), &core::f32::consts::TAU)
        - core::f32::consts::PI
}
