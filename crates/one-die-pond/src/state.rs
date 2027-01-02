//! The pond aggregate: its private live state, construction, and cheap field queries.

use alloc::vec::Vec;

use glam::Vec2;
use one_die_terrain::nearest_basin;

use crate::bubbles::Bubbles;
use crate::chance::Lcg;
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
    /// The pond's single stream of chance.
    pub rng: Lcg,
    /// Set by a discrete event that should refresh creature decisions before the next
    /// scheduled behavior pass.
    pub behavior_dirty: bool,
}

impl PondState {
    /// Creates a new pond world using the canonical deterministic default seed.
    #[must_use]
    pub fn new() -> Self {
        Self::with_seed(Lcg::DEFAULT_SEED)
    }

    /// Creates a new pond world seeded deterministically from `seed`, with its native ecology
    /// hydrated around the origin.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        let mut world = Self::barren(seed);
        world.sync_native_ecology(Vec2::ZERO);
        let reliquary = &world.reliquary;
        let (motes, rng) = world
            .motes
            .seeded(world.rng, Vec2::ZERO, |xz| reliquary.awake_within(xz, 3.6));
        world.motes = motes;
        world.rng = rng;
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
            rng: Lcg::from_seed(seed),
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

    /// Horizontal flow of the open portal current at `pos_xz`.
    #[must_use]
    pub fn portal_current_flow(&self, pos_xz: Vec2) -> Vec2 {
        self.fields.current_flow(pos_xz)
    }

    /// Horizontal drift the open portal current imparts to a floater resting at `floater_xz`.
    #[must_use]
    pub fn floater_drift(&self, floater_xz: Vec2) -> Vec2 {
        self.portal_current_flow(floater_xz) * 0.18
    }

    /// How strongly the open portal current bends flora rooted at `pos_xz` (`0..1`).
    #[must_use]
    pub fn habitat_current_boost(&self, pos_xz: Vec2) -> f32 {
        self.portal_current_flow(pos_xz).length().clamp(0.0, 1.0)
    }

    /// Strength of the hearth's warm updraft at `pos_xz` (`0..1`).
    #[must_use]
    pub fn thermal_updraft_at(&self, pos_xz: Vec2) -> f32 {
        self.fields.updraft_at(pos_xz)
    }

    /// The pond after hearing a user tap/roll cadence event at canonical `sim_time_sec`.
    #[must_use]
    pub fn on_tap(mut self, sim_time_sec: f64) -> Self {
        let (mood, since_last) = self.mood.on_tap(sim_time_sec);
        self.mood = mood;
        if since_last < 0.85 {
            self.eye = self.eye.disturbed();
        }
        self
    }

    /// Number of currently active uneaten food pellets in the pond.
    #[must_use]
    pub fn active_pellet_count(&self) -> usize {
        self.larder.active_count()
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
        self.nudge = self.nudge.step(dt);
        self
    }
}

impl Default for PondState {
    fn default() -> Self {
        Self::new()
    }
}
