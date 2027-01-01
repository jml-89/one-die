//! The Quiet Eye: the Spiral Basin the floater is nearest, and the vigil that awakens it.

use alloc::vec::Vec;
use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{bed_y, SpiralBasin};

use crate::chance::Lcg;
use crate::waters::BubbleSeed;

/// The vigil kept over the basin nearest the floater.
#[derive(Clone, Debug, PartialEq)]
pub struct QuietEye {
    /// The Spiral Basin nearest the floater.
    pub basin: SpiralBasin,
    /// `0..1` charge built by resting calmly inside the eye.
    pub charge: f32,
    /// Decaying `0..1` pulse set the moment a basin awakens.
    pub awakening_pulse: f32,
    /// Identifiers of basins awakened so far (bounded; the oldest are forgotten first).
    pub awakened_ids: Vec<u64>,
    /// Seconds until the basin rim next releases a bubble.
    pub bubble_timer: f32,
}

impl QuietEye {
    /// An uncharged vigil over `basin`.
    #[must_use]
    pub const fn over(basin: SpiralBasin) -> Self {
        Self {
            basin,
            charge: 0.0,
            awakening_pulse: 0.0,
            awakened_ids: Vec::new(),
            bubble_timer: 0.0,
        }
    }
}

impl QuietEye {
    /// The vigil now kept over `basin`, the one nearest the floater.
    #[must_use]
    pub const fn watching(mut self, basin: SpiralBasin) -> Self {
        self.basin = basin;
        self
    }

    /// Lets the awakening pulse fade over `dt` seconds.
    #[must_use]
    pub fn fade(mut self, dt: f32) -> Self {
        self.awakening_pulse *= (-0.65 * dt).exp();
        if self.awakening_pulse < 0.004 {
            self.awakening_pulse = 0.0;
        }
        self
    }

    /// The vigil after an impatient tap: most of its charge is lost.
    #[must_use]
    pub fn disturbed(mut self) -> Self {
        self.charge *= 0.45;
        self
    }

    /// The vigil after a clear window opens inside the eye: its charge jumps, but never quite
    /// to the point of awakening.
    #[must_use]
    pub const fn quickened(mut self) -> Self {
        self.charge = (self.charge + 0.36).min(0.96);
        self
    }

    /// Whether the basin being watched has already awakened.
    #[must_use]
    pub fn already_awakened(&self) -> bool {
        self.awakened_ids.contains(&self.basin.id())
    }

    /// Advances the rim's bubbling by `dt` seconds while the floater is within reach of the
    /// basin (`dist_to_basin`; `in_eye` is its `0..1` membership of the eye), and says where a
    /// bubble leaves the rim, if one does.
    #[must_use]
    pub fn rim_bubble(
        mut self,
        rng: Lcg,
        dt: f32,
        dist_to_basin: f32,
        in_eye: f32,
    ) -> (Self, Lcg, Option<BubbleSeed>) {
        let mut rng = rng;
        let mut seed = None;
        if dist_to_basin < self.basin.eye_radius * 2.8 {
            self.bubble_timer -= dt;
            if self.bubble_timer <= 0.0 {
                let rate = if in_eye > 0.35 { 0.42 } else { 0.95 };
                self.bubble_timer = rate + rng.next_f32() * 0.45;
                let ang = rng.next_f32() * core::f32::consts::TAU;
                let ring_r = self.basin.eye_radius * (0.55 + rng.next_f32() * 0.35);
                let bx = self.basin.center.x + ang.cos() * ring_r;
                let bz = self.basin.center.y + ang.sin() * ring_r;
                let by = bed_y(Vec2::new(bx, bz)) + 0.25;
                let radius = rng.range(0.042, 0.072);
                seed = Some(BubbleSeed {
                    pos: Vec3::new(bx, by, bz),
                    radius,
                });
            }
        }
        (self, rng, seed)
    }

    /// Keeps the vigil for `dt` seconds. Resting calmly inside the eye charges it; anything
    /// else lets the charge drain. Returns whether the basin awakened in this step.
    #[must_use]
    pub fn keep_vigil(
        mut self,
        dt: f32,
        floater_resting: bool,
        in_eye: f32,
        calmness: f32,
    ) -> (Self, bool) {
        let basin_id = self.basin.id();
        let already_awakened = self.awakened_ids.contains(&basin_id);
        let mut awakened_now = false;
        if floater_resting && in_eye > 0.55 && calmness > 0.52 {
            let charge_rate = if already_awakened { 0.16 } else { 0.44 };
            let prev_charge = self.charge;
            self.charge = (self.charge + charge_rate * dt).min(1.0);

            if !already_awakened && prev_charge < 1.0 && self.charge >= 1.0 {
                if self.awakened_ids.len() >= 24 {
                    self.awakened_ids.remove(0);
                }
                self.awakened_ids.push(basin_id);
                self.awakening_pulse = 1.0;
                awakened_now = true;
            }
        } else {
            self.charge = (self.charge - dt * 0.35).max(0.0);
        }
        (self, awakened_now)
    }
}
