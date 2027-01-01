//! The Deep Drifter: an unseen colossal shape that now and then glides across the deep bed
//! beneath a calm floater.

use num_traits::Float;

use glam::Vec2;
use one_die_terrain::depth_norm;

use crate::chance::Lcg;
use crate::entities::DeepDrifter;
use crate::math::wrap_angle;
use crate::waters::{Glow, Sweep};

impl DeepDrifter {
    /// Advances the Deep Drifter by `dt` seconds.
    ///
    /// While away it waits out a cooldown, shortened by the pond's sense of mystery
    /// (`mystery_resonance`) and by deep water under the floater, and then sets out on a crossing
    /// if the water is calm. While crossing it fades in and out, dims in agitated water, and shows
    /// its markings where light stands in the water (`glow`). Returns `true` the one time per
    /// crossing that it passes closely beneath a calm, resting floater.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "everything the drifter senses of the pond above it arrives as plain values, so it needs to see no other part"
    )]
    pub fn glide(
        self,
        rng: Lcg,
        dt: f32,
        floater_xz: Vec2,
        floater_is_resting: bool,
        calmness: f32,
        mystery_resonance: f32,
        glow: Glow,
    ) -> (Self, Lcg, bool) {
        let mut drifter = self;
        let mut rng = rng;
        let mut announced = false;
        if !drifter.active {
            let rate = 1.0 + mystery_resonance * 0.55 + depth_norm(floater_xz) * 0.45;
            drifter.cooldown = (drifter.cooldown - dt * rate).max(0.0);
            if drifter.cooldown <= 0.0 && calmness > 0.54 {
                let approach_ang = rng.range(0.0, core::f32::consts::TAU);
                let forward = Vec2::new(approach_ang.cos(), -approach_ang.sin());
                let side = Vec2::new(-forward.y, forward.x);
                let lateral_offset = rng.range(-2.35, 2.35);
                let spawn_pos = floater_xz - forward * 9.5 + side * lateral_offset;
                drifter = Self {
                    active: true,
                    pos_xz: spawn_pos,
                    heading: approach_ang,
                    speed: rng.range(0.58, 0.80),
                    phase: rng.range(0.0, core::f32::consts::TAU),
                    presence: 0.0,
                    reveal: 0.0,
                    age: 0.0,
                    max_age: rng.range(23.0, 29.0),
                    cooldown: 0.0,
                    announced: false,
                };
            }
            return (drifter, rng, false);
        }

        drifter.age += dt;
        drifter.phase += dt * 1.35;
        let drift_turn = (drifter.phase * 0.35).sin() * 0.045 * dt;
        drifter.heading = wrap_angle(drifter.heading + drift_turn);
        let fwd = Vec2::new(drifter.heading.cos(), -drifter.heading.sin());
        drifter.pos_xz += fwd * (drifter.speed * dt);

        // Smooth bell-shaped fade-in / fade-out across its solitary crossing; shyly dims if water is agitated.
        let life_in = (drifter.age / 4.2).clamp(0.0, 1.0);
        let life_out = ((drifter.max_age - drifter.age) / 4.8).clamp(0.0, 1.0);
        let calm_gate = ((calmness - 0.28) / 0.38).clamp(0.0, 1.0);
        let target_presence = life_in * life_out * (0.20 + 0.80 * calm_gate);
        let blend = 1.0 - (-1.4 * dt).exp();
        drifter.presence += (target_presence - drifter.presence) * blend;

        // Dorsal constellation shimmer blooms under Mirror Window, Warm Hearth, or Deep Bell sonar.
        let d_clarity = if glow.clarity > 0.05 {
            let dc = drifter.pos_xz.distance(glow.clarity_center_xz);
            ((1.0 - dc / 6.5).clamp(0.0, 1.0)) * glow.clarity
        } else {
            0.0
        };
        let d_hearth = if glow.warmth > 0.05 {
            let dh = drifter.pos_xz.distance(glow.warmth_center_xz);
            ((1.0 - dh / 6.0).clamp(0.0, 1.0)) * glow.warmth * 0.85
        } else {
            0.0
        };
        let target_reveal = d_clarity.max(d_hearth);
        if target_reveal > drifter.reveal {
            drifter.reveal = (drifter.reveal + dt * 1.4).min(target_reveal);
        } else {
            drifter.reveal = (drifter.reveal - dt * 0.32).max(target_reveal);
        }

        // Hushed sub-aquatic presence cue as the shadow glides beneath a calm die.
        let dist_floater = drifter.pos_xz.distance(floater_xz);
        if !drifter.announced
            && dist_floater < 4.2
            && drifter.presence > 0.42
            && calmness > 0.54
            && floater_is_resting
        {
            drifter.announced = true;
            announced = true;
        }

        if drifter.age >= drifter.max_age || dist_floater > 17.5 {
            drifter.active = false;
            drifter.presence = 0.0;
            drifter.reveal = 0.0;
            drifter.cooldown = rng.range(24.0, 38.0);
        }

        (drifter, rng, announced)
    }

    /// The drifter after a Deep Bell call wave passes over it: its shape is sounded out in full.
    #[must_use]
    pub fn rung_by_call(self, sweep: Sweep) -> Self {
        let mut drifter = self;
        if drifter.active {
            let d_drift = drifter.pos_xz.distance(sweep.origin_xz);
            if d_drift > sweep.from_radius && d_drift <= sweep.to_radius {
                drifter.reveal = 1.0;
            }
        }
        drifter
    }

    /// The drifter after a revealing rite is performed at `pos_xz`: close by, its markings show.
    #[must_use]
    pub fn illuminated(self, pos_xz: Vec2) -> Self {
        let mut drifter = self;
        if drifter.active && drifter.pos_xz.distance(pos_xz) < 11.5 {
            drifter.reveal = drifter.reveal.max(0.95);
        }
        drifter
    }
}
