//! The pond aggregate: its private live state, construction, and cheap field queries.

use glam::Vec2;
use one_die_terrain::{nearest_basin, SpiralBasin};

use crate::entities::{
    CreatureKind, DeepDrifter, EnvProp, FoodPellet, PondBubble, PondCreature, PondHabitat,
    PondRipple, SunkenRelic, WaterMote, MAX_BUBBLES, MAX_CREATURES, MAX_ENV_PROPS, MAX_HABITATS,
    MAX_MOTES, MAX_PELLETS, MAX_POND_RIPPLES, MAX_RELICS,
};

/// Complete autonomous mystery pond ecosystem beneath the water-skin, mediated by the Portal Die.
#[derive(Clone, Debug)]
pub struct WorldState {
    pub(crate) creatures: Vec<PondCreature>,
    pub(crate) pellets: [FoodPellet; MAX_PELLETS],
    pub(crate) pellet_cursor: usize,
    pub(crate) habitats: Vec<PondHabitat>,
    pub(crate) env_props: Vec<EnvProp>,
    pub(crate) relics: Vec<SunkenRelic>,
    pub(crate) drifter: DeepDrifter,
    pub(crate) bubbles: [PondBubble; MAX_BUBBLES],
    pub(crate) bubble_cursor: usize,
    pub(crate) motes: [WaterMote; MAX_MOTES],
    pub(crate) pond_ripples: [PondRipple; MAX_POND_RIPPLES],
    pub(crate) ripple_cursor: usize,
    /// Last settled face (`1..=6`, or `0` before first roll) used to detect opposite-face harmony.
    pub(crate) last_settled_face: u8,
    /// Decaying 0..1 celebratory camera breath when Deep Bell rings, Mirror Window opens, or a Basin awakens.
    pub(crate) camera_awe: f32,
    /// Decaying 0..1 excitement across the pond right after food is offered.
    pub(crate) feeding_excitement: f32,
    /// Invisible water calmness (`0.0` agitated by frantic tapping .. `1.0` crystal-clear stillness).
    pub(crate) calmness: f32,
    /// Continuous seconds the die has rested calmly without taps or bounces, coaxing slow
    /// cautious species (`Turtle`, `Koi`, `Lantern`, `Leviathan`) to gradually approach and nudge it.
    pub(crate) die_still_time: f32,
    /// Nearest Spiral Basin weird attractor to the die.
    pub(crate) active_basin: SpiralBasin,
    /// Smooth `0..1` stillness accumulation while the die rests inside `active_basin`'s Quiet Eye.
    pub(crate) basin_eye_charge: f32,
    /// Decaying `0..1` luminous bloom emitted when a Spiral Basin awakens.
    pub(crate) basin_awakening_pulse: f32,
    /// Cumulative `0..1` pond mystery resonance deepened by awakening relics and encountering the unseen.
    pub(crate) mystery_resonance: f32,
    /// Total distinct Sunken Relics awakened during this session.
    pub(crate) awakened_relic_count: u8,

    // === PORTAL FIELD STATES (TRANSMITTED ACROSS THE WATER-SKIN BY FACES 2..5 & OPPOSITE HARMONY) ===
    pub(crate) current_center_xz: Vec2,
    pub(crate) current_dir: Vec2,
    pub(crate) current_strength: f32,
    pub(crate) rain_center_xz: Vec2,
    pub(crate) rain_timer: f32,
    pub(crate) rain_drop_accum: f32,
    pub(crate) hearth_center_xz: Vec2,
    pub(crate) hearth_glow: f32,
    pub(crate) hearth_bubble_accum: f32,
    pub(crate) clarity_center_xz: Vec2,
    pub(crate) clarity_window: f32,
    pub(crate) resonance_pulse: f32,

    // === TWO-WAY PORTAL PUSHBACK (CREATURES BRUSHING THE UNDERSIDE OF THE RESTING DIE) ===
    pub(crate) under_nudge_y: f32,
    pub(crate) under_nudge_vel_y: f32,
    pub(crate) under_nudge_tilt: Vec2,
    pub(crate) under_nudge_tilt_vel: Vec2,
    pub(crate) under_nudge_audio_cooldown: f32,

    /// Total settled rolls that have resonated through the portal.
    pub(crate) total_creations: u64,
    pub(crate) next_creature_id: u64,
    pub(crate) last_tap_time_sec: f64,
    pub(crate) basin_bubble_timer: f32,
    pub(crate) relic_bubble_timer: f32,
    pub(crate) awakened_basins: Vec<u64>,
    pub(crate) awakened_relics: Vec<u64>,
    pub(crate) populated_cells: Vec<(i32, i32)>,
    pub(crate) prng_state: u64,
    pub(crate) eat_audio_cooldown: f32,
    pub(crate) startle_audio_cooldown: f32,
    /// Marks that an immediate discrete event (impact/settle) mutated creature moods and merits
    /// a fresh steering evaluation on the next tick.
    pub(crate) behavior_dirty: bool,
}

impl WorldState {
    pub(crate) const DEFAULT_PRNG_SEED: u64 = 0x51A7_9E37_4B2C_1D0F;

    /// Creates a new pond world using the canonical deterministic default seed.
    #[must_use]
    pub fn new() -> Self {
        Self::with_seed(Self::DEFAULT_PRNG_SEED)
    }

    /// Creates a new pond world seeded deterministically from `seed`.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        let mut world = Self {
            creatures: Vec::with_capacity(MAX_CREATURES),
            pellets: [FoodPellet::default(); MAX_PELLETS],
            pellet_cursor: 0,
            habitats: Vec::with_capacity(MAX_HABITATS),
            env_props: Vec::with_capacity(MAX_ENV_PROPS),
            relics: Vec::with_capacity(MAX_RELICS),
            drifter: DeepDrifter::default(),
            bubbles: [PondBubble::default(); MAX_BUBBLES],
            bubble_cursor: 0,
            motes: [WaterMote::default(); MAX_MOTES],
            pond_ripples: [PondRipple::default(); MAX_POND_RIPPLES],
            ripple_cursor: 0,
            last_settled_face: 0,
            camera_awe: 0.0,
            feeding_excitement: 0.0,
            calmness: 0.68,
            die_still_time: 0.0,
            active_basin: nearest_basin(Vec2::ZERO),
            basin_eye_charge: 0.0,
            basin_awakening_pulse: 0.0,
            mystery_resonance: 0.0,
            awakened_relic_count: 0,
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
            under_nudge_y: 0.0,
            under_nudge_vel_y: 0.0,
            under_nudge_tilt: Vec2::ZERO,
            under_nudge_tilt_vel: Vec2::ZERO,
            under_nudge_audio_cooldown: 0.0,
            total_creations: 0,
            next_creature_id: 1,
            last_tap_time_sec: -10.0,
            basin_bubble_timer: 0.0,
            relic_bubble_timer: 0.0,
            awakened_basins: Vec::new(),
            awakened_relics: Vec::new(),
            populated_cells: Vec::new(),
            prng_state: if seed == 0 {
                Self::DEFAULT_PRNG_SEED
            } else {
                seed
            },
            eat_audio_cooldown: 0.0,
            startle_audio_cooldown: 0.0,
            behavior_dirty: true,
        };
        world.sync_native_ecology(Vec2::ZERO);
        world.seed_initial_motes(Vec2::ZERO);
        world
    }

    /// Consumes and clears the event-triggered behavior refresh flag.
    pub const fn take_behavior_dirty(&mut self) -> bool {
        let dirty = self.behavior_dirty;
        self.behavior_dirty = false;
        dirty
    }

    /// Invisible water calmness (`0.0` agitated .. `1.0` crystal-clear stillness).
    #[must_use]
    pub const fn calmness(&self) -> f32 {
        self.calmness
    }

    /// Vertical meniscus lift imparted to the resting die by creatures brushing beneath the water-skin.
    #[must_use]
    pub const fn under_nudge_lift(&self) -> f32 {
        self.under_nudge_y
    }

    /// Gentle surface-normal tilt `(nx, nz)` imparted to the resting die by creatures brushing beneath it.
    #[must_use]
    pub const fn under_nudge_tilt(&self) -> Vec2 {
        self.under_nudge_tilt
    }

    /// Gentle horizontal portal current velocity at `pos_xz` (from Face 2's Twin Current).
    #[must_use]
    pub fn portal_current_flow(&self, pos_xz: Vec2) -> Vec2 {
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

    /// Subtle silk-drift applied to the resting die itself when riding Face 2's Twin Current.
    #[must_use]
    pub fn portal_die_drift(&self, die_xz: Vec2) -> Vec2 {
        self.portal_current_flow(die_xz) * 0.18
    }

    /// Local current intensity around a habitat for swaying kelp reeds.
    #[must_use]
    pub fn habitat_current_boost(&self, pos_xz: Vec2) -> f32 {
        self.portal_current_flow(pos_xz).length().clamp(0.0, 1.0)
    }

    /// Smooth `0..1` rising thermal updraft strength at `pos_xz` inside Face 4's Warm Lantern Hearth.
    #[must_use]
    pub fn thermal_updraft_at(&self, pos_xz: Vec2) -> f32 {
        if self.hearth_glow < 0.01 {
            return 0.0;
        }
        let d2 = pos_xz.distance_squared(self.hearth_center_xz);
        (-d2 / (3.4 * 3.4)).exp() * self.hearth_glow.clamp(0.0, 1.0)
    }

    /// Records a user tap/roll cadence event at canonical `sim_time_sec`.
    pub fn on_user_tap(&mut self, sim_time_sec: f64) {
        let since_last = (sim_time_sec - self.last_tap_time_sec).max(0.0);
        self.last_tap_time_sec = sim_time_sec;
        self.die_still_time = 0.0;
        let agitation = if since_last < 0.55 {
            0.24
        } else if since_last < 1.35 {
            0.12
        } else {
            0.05
        };
        self.calmness = (self.calmness - agitation).clamp(0.08, 1.0);
        if since_last < 0.85 {
            self.basin_eye_charge *= 0.45;
        }
    }

    /// Number of currently active uneaten food pellets in the pond.
    #[must_use]
    pub fn active_pellet_count(&self) -> usize {
        self.pellets.iter().filter(|p| p.active).count()
    }

    /// Local pond life richness around `pos_xz` (`0..1`) so the camera breathes gently wider
    /// as native creatures gather around the portal.
    #[must_use]
    pub fn local_richness(&self, pos_xz: Vec2) -> f32 {
        let mut score = 0.0_f32;
        for c in &self.creatures {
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
        for h in &self.habitats {
            let d = h.pos_xz.distance(pos_xz);
            if d < 5.5 {
                score += (1.0 - d / 5.5) * 0.065;
            }
        }
        for p in &self.env_props {
            let d = p.pos_xz.distance(pos_xz);
            if d < 5.2 {
                score += (1.0 - d / 5.2) * 0.055;
            }
        }
        let pellet_bonus = (self.active_pellet_count() as f32 * 0.05).min(0.24);
        let portal_bonus = (self.clarity_window * 0.16 + self.hearth_glow * 0.12).min(0.22);
        (score + pellet_bonus + portal_bonus).clamp(0.0, 1.0)
    }

    /// Steps the damped two-way portal under-surface nudge spring at the 120 Hz physics rate.
    pub fn step_under_nudge_spring(&mut self, dt: f32) {
        let lift_acc = -self.under_nudge_y * 28.0 - self.under_nudge_vel_y * 6.8;
        self.under_nudge_vel_y += lift_acc * dt;
        self.under_nudge_y =
            (self.under_nudge_y + self.under_nudge_vel_y * dt).clamp(-0.025, 0.055);

        let tilt_acc = -self.under_nudge_tilt * 22.0 - self.under_nudge_tilt_vel * 5.8;
        self.under_nudge_tilt_vel += tilt_acc * dt;
        self.under_nudge_tilt += self.under_nudge_tilt_vel * dt;
        if self.under_nudge_tilt.length() > 0.10 {
            self.under_nudge_tilt = self.under_nudge_tilt.normalize() * 0.10;
        }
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

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn wrap_angle(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
