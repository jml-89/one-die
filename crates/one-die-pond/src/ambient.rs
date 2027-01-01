//! Ambient pond life: suspended motes, the Deep Drifter, bubbles, and ripples.

use alloc::vec::Vec;
use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{attractor_flow, bed_y, biome_at, depth_norm, BiomeKind};

use crate::entities::{
    DeepDrifter, MoteKind, PondBubble, PondRipple, WaterMote, MAX_BUBBLES, MAX_MOTES,
    MAX_POND_RIPPLES,
};
use crate::events::PondEvent;
use crate::state::{wrap_angle, PondState};

impl PondState {
    pub(crate) fn seed_initial_motes(&mut self, center_xz: Vec2) {
        for i in 0..MAX_MOTES {
            self.respawn_mote(i, center_xz, true);
        }
    }

    pub(crate) fn respawn_mote(&mut self, slot: usize, center_xz: Vec2, stagger_age: bool) {
        let ang = self.rand_range(0.0, core::f32::consts::TAU);
        // Area-uniform radial sampling across the visible pond cylinder around the die.
        let r = self.next_rand().sqrt() * 9.8 + 0.35;
        let mxz = center_xz + Vec2::new(ang.cos(), -ang.sin()) * r;
        let floor_y = bed_y(mxz);
        let biome = biome_at(mxz);
        let near_awake_relic = self
            .reliquary
            .relics
            .iter()
            .any(|rel| rel.awakened && rel.pos_xz.distance_squared(mxz) < 3.6 * 3.6);
        let kind_roll = self.next_rand();
        let kind = if near_awake_relic && kind_roll < 0.58 {
            MoteKind::BioSpore
        } else {
            match biome {
                BiomeKind::LotusShallows => {
                    if kind_roll < 0.54 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::PollenPetal
                    }
                }
                BiomeKind::ReedMeadow => {
                    if kind_roll < 0.50 {
                        MoteKind::SiltSpeck
                    } else if kind_roll < 0.90 {
                        MoteKind::PollenPetal
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::EelgrassTerrace => {
                    if kind_roll < 0.66 {
                        MoteKind::SiltSpeck
                    } else if kind_roll < 0.84 {
                        MoteKind::PollenPetal
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::LanternGrotto => {
                    if kind_roll < 0.32 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::BasinSanctuary => {
                    if kind_roll < 0.36 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::BioSpore
                    }
                }
            }
        };

        let min_y = (floor_y + 0.24).clamp(-5.2, -0.45);
        let y = match kind {
            MoteKind::PollenPetal => self.rand_range(min_y.max(-1.35), -0.14),
            MoteKind::SiltSpeck => self.rand_range(min_y.max(-3.60), -0.18),
            MoteKind::BioSpore => self.rand_range(min_y, -0.42),
        };
        let base_scale = match kind {
            MoteKind::SiltSpeck => self.rand_range(0.017, 0.030),
            MoteKind::PollenPetal => self.rand_range(0.022, 0.038),
            MoteKind::BioSpore => self.rand_range(0.020, 0.036),
        };
        let max_age = self.rand_range(7.5, 16.0);
        let age = if stagger_age {
            self.rand_range(0.0, max_age)
        } else {
            0.0
        };
        let drift_seed = self.next_rand();

        self.motes.slots[slot] = WaterMote {
            pos: Vec3::new(mxz.x, y, mxz.y),
            vel: Vec3::ZERO,
            kind,
            base_scale,
            drift_seed,
            age,
            max_age,
            pulse: 0.0,
            active: true,
        };
    }

    pub(crate) fn step_motes(&mut self, dt: f32, floater_xz: Vec2, sim_time_sec: f32) {
        let calm = self.mood.calmness;
        let hearth_center = self.fields.hearth_center_xz;

        for i in 0..MAX_MOTES {
            if !self.motes.slots[i].active {
                self.respawn_mote(i, floater_xz, false);
                continue;
            }
            let mxz = Vec2::new(self.motes.slots[i].pos.x, self.motes.slots[i].pos.z);
            let attr_flow = attractor_flow(mxz, sim_time_sec).flow_xz;
            let cur_flow = self.portal_current_flow(mxz);
            let thermal = self.thermal_updraft_at(mxz);
            let thermal_swirl = if thermal > 0.02 {
                let rel = mxz - hearth_center;
                let r_len = rel.length();
                if r_len > 0.08 {
                    Vec2::new(-rel.y, rel.x) / r_len * (0.24 * thermal)
                } else {
                    Vec2::ZERO
                }
            } else {
                Vec2::ZERO
            };

            let m = &mut self.motes.slots[i];
            m.age += dt;
            m.pulse *= (-2.0 * dt).exp();
            if thermal > 0.15 {
                m.pulse = m.pulse.max(thermal * 0.72);
            }

            let seed = m.drift_seed;
            let meander = Vec2::new(
                (sim_time_sec * 0.68 + seed * 19.7 + m.pos.y * 1.4).sin(),
                (sim_time_sec * 0.54 + seed * 13.3 - m.pos.x * 0.9).cos(),
            ) * (0.09 + (1.0 - calm) * 0.06);

            let base_vy = match m.kind {
                MoteKind::SiltSpeck => (sim_time_sec * 0.75 + seed * 11.1).sin() * 0.032,
                MoteKind::PollenPetal => -0.012 + (sim_time_sec * 0.95 + seed * 15.7).cos() * 0.028,
                MoteKind::BioSpore => 0.048 + (sim_time_sec * 1.15 + seed * 17.3).sin() * 0.026,
            };

            let target_vel = Vec3::new(
                attr_flow.x * 0.58 + cur_flow.x * 1.55 + meander.x + thermal_swirl.x,
                base_vy + thermal * 0.34,
                attr_flow.y * 0.58 + cur_flow.y * 1.55 + meander.y + thermal_swirl.y,
            );

            let blend = 1.0 - (-2.8 * dt).exp();
            m.vel += (target_vel - m.vel) * blend;
            m.pos += m.vel * dt;

            let new_xz = Vec2::new(m.pos.x, m.pos.z);
            let floor_limit = bed_y(new_xz) + 0.16;
            if m.pos.y < floor_limit {
                m.pos.y = floor_limit;
                m.vel.y = m.vel.y.max(0.02);
            }

            let too_far = new_xz.distance_squared(floater_xz) > 10.8 * 10.8;
            let surfaced = m.pos.y > -0.07;
            if m.age >= m.max_age || too_far || surfaced {
                self.respawn_mote(i, floater_xz, false);
            }
        }
    }

    pub(crate) fn step_deep_drifter(
        &mut self,
        dt: f32,
        floater_xz: Vec2,
        floater_is_resting: bool,
        events: &mut Vec<PondEvent>,
    ) {
        if !self.drifter.active {
            let rate = 1.0 + self.mood.mystery_resonance * 0.55 + depth_norm(floater_xz) * 0.45;
            self.drifter.cooldown = (self.drifter.cooldown - dt * rate).max(0.0);
            if self.drifter.cooldown <= 0.0 && self.mood.calmness > 0.54 {
                let approach_ang = self.rand_range(0.0, core::f32::consts::TAU);
                let forward = Vec2::new(approach_ang.cos(), -approach_ang.sin());
                let side = Vec2::new(-forward.y, forward.x);
                let lateral_offset = self.rand_range(-2.35, 2.35);
                let spawn_pos = floater_xz - forward * 9.5 + side * lateral_offset;
                self.drifter = DeepDrifter {
                    active: true,
                    pos_xz: spawn_pos,
                    heading: approach_ang,
                    speed: self.rand_range(0.58, 0.80),
                    phase: self.rand_range(0.0, core::f32::consts::TAU),
                    presence: 0.0,
                    reveal: 0.0,
                    age: 0.0,
                    max_age: self.rand_range(23.0, 29.0),
                    cooldown: 0.0,
                    announced: false,
                };
            }
            return;
        }

        self.drifter.age += dt;
        self.drifter.phase += dt * 1.35;
        let drift_turn = (self.drifter.phase * 0.35).sin() * 0.045 * dt;
        self.drifter.heading = wrap_angle(self.drifter.heading + drift_turn);
        let fwd = Vec2::new(self.drifter.heading.cos(), -self.drifter.heading.sin());
        self.drifter.pos_xz += fwd * (self.drifter.speed * dt);

        // Smooth bell-shaped fade-in / fade-out across its solitary crossing; shyly dims if water is agitated.
        let life_in = (self.drifter.age / 4.2).clamp(0.0, 1.0);
        let life_out = ((self.drifter.max_age - self.drifter.age) / 4.8).clamp(0.0, 1.0);
        let calm_gate = ((self.mood.calmness - 0.28) / 0.38).clamp(0.0, 1.0);
        let target_presence = life_in * life_out * (0.20 + 0.80 * calm_gate);
        let blend = 1.0 - (-1.4 * dt).exp();
        self.drifter.presence += (target_presence - self.drifter.presence) * blend;

        // Dorsal constellation shimmer blooms under Mirror Window, Warm Hearth, or Deep Bell sonar.
        let d_clarity = if self.fields.clarity_window > 0.05 {
            let dc = self.drifter.pos_xz.distance(self.fields.clarity_center_xz);
            ((1.0 - dc / 6.5).clamp(0.0, 1.0)) * self.fields.clarity_window
        } else {
            0.0
        };
        let d_hearth = if self.fields.hearth_glow > 0.05 {
            let dh = self.drifter.pos_xz.distance(self.fields.hearth_center_xz);
            ((1.0 - dh / 6.0).clamp(0.0, 1.0)) * self.fields.hearth_glow * 0.85
        } else {
            0.0
        };
        let target_reveal = d_clarity.max(d_hearth);
        if target_reveal > self.drifter.reveal {
            self.drifter.reveal = (self.drifter.reveal + dt * 1.4).min(target_reveal);
        } else {
            self.drifter.reveal = (self.drifter.reveal - dt * 0.32).max(target_reveal);
        }

        // Hushed sub-aquatic presence cue as the shadow glides beneath a calm die.
        let dist_floater = self.drifter.pos_xz.distance(floater_xz);
        if !self.drifter.announced
            && dist_floater < 4.2
            && self.drifter.presence > 0.42
            && self.mood.calmness > 0.54
            && floater_is_resting
        {
            self.drifter.announced = true;
            self.mood.awe = (self.mood.awe + 0.22).min(1.0);
            self.mood.mystery_resonance = (self.mood.mystery_resonance + 0.08).min(1.0);
            events.push(PondEvent::DeepPresence);
        }

        if self.drifter.age >= self.drifter.max_age || dist_floater > 17.5 {
            self.drifter.active = false;
            self.drifter.presence = 0.0;
            self.drifter.reveal = 0.0;
            self.drifter.cooldown = self.rand_range(24.0, 38.0);
        }
    }

    pub(crate) fn spawn_bubble(&mut self, pos: Vec3, radius: f32) {
        let slot = self.bubbles.cursor;
        self.bubbles.cursor = (self.bubbles.cursor + 1) % MAX_BUBBLES;
        let wobble_seed = self.next_rand();
        let rise_speed = self.rand_range(0.42, 0.78);
        self.bubbles.slots[slot] = PondBubble {
            pos,
            rise_speed,
            radius,
            wobble_seed,
            age: 0.0,
            glass_cling: 0.0,
            active: true,
        };
    }

    pub(crate) const fn spawn_pond_ripple(
        &mut self,
        origin_xz: Vec2,
        kind: u8,
        speed: f32,
        max_age: f32,
        strength: f32,
    ) {
        let slot = self.ripples.cursor;
        self.ripples.cursor = (self.ripples.cursor + 1) % MAX_POND_RIPPLES;
        self.ripples.slots[slot] = PondRipple {
            origin_xz,
            age: 0.0,
            max_age,
            speed,
            strength,
            kind,
            prev_radius: 0.0,
            echo_count: 0,
            active: true,
        };
    }
}
