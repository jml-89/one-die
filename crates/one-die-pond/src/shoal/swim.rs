//! The `60 Hz` locomotion pass: following intent, eating, and brushing against the world.

use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::bed_y;

use super::{Nudge, Shoal, Swim};
use crate::entities::{CreatureKind, CreatureMood, FoodPellet, PondHabitat};
use crate::events::PondEvent;
use crate::math::wrap_angle;
use crate::waters::{BubbleSeed, RippleSeed};

impl Shoal {
    /// **60 Hz locomotion pass.** Every creature follows its steering intent for `dt` seconds,
    /// snaps up the pellet it is locked onto (`pellets`, by slot), brushes the underside of a
    /// resting floater, and stirs the pads (`pads`) it passes under.
    #[expect(
        clippy::too_many_lines,
        reason = "60 Hz creature locomotion, pellet consumption, under-surface nudges, and ambient bubbles"
    )]
    #[must_use]
    pub fn swim(
        mut self,
        dt: f32,
        floater_xz: Vec2,
        floater_is_resting: bool,
        sim_time_sec: f32,
        pellets: &[FoodPellet],
        pads: &[PondHabitat],
    ) -> (Self, Swim) {
        let mut out = Swim::default();

        for c in &mut self.creatures {
            c.age += dt;
            c.emerge = (c.emerge + dt * 1.8).min(1.0);
            c.pulse *= (-2.5 * dt).exp();
            if c.pulse < 0.003 {
                c.pulse = 0.0;
            }
            c.startle_cooldown = (c.startle_cooldown - dt).max(0.0);
            c.nudge_cooldown = (c.nudge_cooldown - dt).max(0.0);
            c.curiosity_cooldown = (c.curiosity_cooldown - dt).max(0.0);
            c.mood_timer = (c.mood_timer - dt).max(0.0);
            if c.mood == CreatureMood::Curious {
                c.curiosity_elapsed += dt;
            } else {
                c.curiosity_elapsed = 0.0;
            }

            // Gently relax floater_affinity toward a calm native baseline over time so creatures
            // don't stay permanently glued to the die after a few rolls.
            if c.floater_affinity > 0.22 {
                let d2 = Vec2::new(c.pos.x, c.pos.z).distance_squared(floater_xz);
                let decay_rate = if d2 > 36.0 { 0.008 } else { 0.0035 };
                c.floater_affinity = (c.floater_affinity - decay_rate * dt).max(0.22);
            }

            // Follow latest 15 Hz steering intent smoothly at 60 Hz.
            let mut desired_dir = c.steering.desired_dir;
            let mut target_y = c.steering.target_y;
            let desired_speed = c.steering.desired_speed;

            // Keep feeding approach tightly locked onto the moving food pellet at 60 Hz and snap up on contact.
            if c.mood == CreatureMood::Feeding {
                if let Some(p_idx) = c.steering.target_pellet {
                    if pellets[p_idx].active && !out.eaten.contains(&p_idx) {
                        let p_pos = pellets[p_idx].pos;
                        let to_food_xz = Vec2::new(p_pos.x - c.pos.x, p_pos.z - c.pos.z);
                        if to_food_xz.length_squared() > 1e-4 {
                            desired_dir = to_food_xz.normalize();
                        }
                        target_y = p_pos.y;

                        if c.pos.distance(p_pos) <= c.eat_radius() {
                            out.eaten.push(p_idx);
                            c.meals_eaten = c.meals_eaten.saturating_add(1);
                            c.growth = (c.growth + 0.085).min(1.48);
                            c.floater_affinity = (c.floater_affinity + 0.14).min(1.0);
                            c.pulse = 1.0;
                            c.mood = CreatureMood::HappyWiggle;
                            c.mood_timer = 0.65;
                            c.steering.target_pellet = None;
                            out.refresh = true;

                            out.ripples.push(RippleSeed {
                                origin_xz: Vec2::new(p_pos.x, p_pos.z),
                                kind: 1,
                                speed: 2.1,
                                max_age: 0.85,
                                strength: 0.62,
                            });
                            out.bubbles.push(BubbleSeed {
                                pos: p_pos + Vec3::new(0.05, 0.02, 0.0),
                                radius: 0.058,
                            });
                            out.bubbles.push(BubbleSeed {
                                pos: p_pos + Vec3::new(-0.06, -0.02, 0.05),
                                radius: 0.042,
                            });

                            out.events.push(PondEvent::FoodEaten {
                                kind: c.kind,
                                meals_eaten: c.meals_eaten,
                            });
                        }
                    }
                }
            }

            let desired_heading = (-desired_dir.y).atan2(desired_dir.x);
            let angle_diff = wrap_angle(desired_heading - c.heading);
            let max_turn = c.turn_rate() * dt;
            let turn_step = angle_diff.clamp(-max_turn, max_turn);
            c.heading = wrap_angle(c.heading + turn_step);

            let target_bank = (angle_diff * 0.35).clamp(-0.32, 0.32);
            let bank_blend = 1.0 - (-6.0 * dt).exp();
            c.bank += (target_bank - c.bank) * bank_blend;

            let fwd = c.forward_xz();
            let desired_vel = Vec3::new(
                fwd.x * desired_speed,
                ((target_y - c.pos.y) * 2.4).clamp(-1.35, 1.35),
                fwd.y * desired_speed,
            );

            let vel_blend = 1.0 - (-4.6 * dt).exp();
            c.vel += (desired_vel - c.vel) * vel_blend;

            c.pos += c.vel * dt;
            let c_xz = Vec2::new(c.pos.x, c.pos.z);
            let floor_limit = (bed_y(c_xz) + 0.36).min(-0.85);
            c.pos.y = c.pos.y.clamp(floor_limit, -0.22);

            let horiz_spd = Vec2::new(c.vel.x, c.vel.z).length().max(0.25);
            let target_pitch = (c.vel.y / horiz_spd).atan().clamp(-0.42, 0.42);
            let pitch_blend = 1.0 - (-7.0 * dt).exp();
            c.pitch += (target_pitch - c.pitch) * pitch_blend;

            let speed_mag = c.vel.length();
            let phase_rate = match c.kind {
                CreatureKind::Koi => 4.2 + speed_mag * 4.8,
                CreatureKind::Minnow => 6.8 + speed_mag * 6.5,
                CreatureKind::Turtle => 2.8 + speed_mag * 5.2,
                CreatureKind::Leviathan => 2.8 + speed_mag * 3.4,
                CreatureKind::Lantern => 5.0 + speed_mag * 5.2,
            };
            let wiggle_boost = if c.mood == CreatureMood::HappyWiggle {
                2.2
            } else {
                1.0
            };
            c.swim_phase += dt * phase_rate * wiggle_boost;

            // Two-way portal touch: creatures brushing beneath the resting die gently rock it.
            if floater_is_resting && c.nudge_cooldown <= 0.0 {
                let d_now = c_xz.distance(floater_xz);
                let (nudge_r, nudge_y_min, strength) = match c.kind {
                    CreatureKind::Leviathan => (1.45, -1.12, 1.0),
                    CreatureKind::Turtle => (0.85, -0.52, 0.58),
                    CreatureKind::Koi => (0.82, -0.48, 0.52),
                    CreatureKind::Lantern => (0.76, -0.62, 0.42),
                    CreatureKind::Minnow => (0.68, -0.40, 0.28),
                };
                if d_now < nudge_r && c.pos.y > nudge_y_min {
                    c.nudge_cooldown = if c.kind == CreatureKind::Leviathan {
                        4.2
                    } else {
                        3.6
                    };
                    let off = (c_xz - floater_xz).normalize_or_zero();
                    out.nudges.push(Nudge {
                        off_dir: off,
                        strength,
                        is_leviathan: c.kind == CreatureKind::Leviathan,
                    });
                    out.ripples.push(RippleSeed {
                        origin_xz: c_xz,
                        kind: 0,
                        speed: 1.85,
                        max_age: 0.85,
                        strength: 0.48 * strength,
                    });

                    // After a curious creature gently nudges the resting die, it feels satisfied
                    // and glides back out to cruise instead of hovering underneath it.
                    if c.mood == CreatureMood::Curious {
                        let away = if off.length_squared() > 1e-4 {
                            off
                        } else {
                            -fwd
                        };
                        c.pulse = c.pulse.max(0.85);
                        c.mood = CreatureMood::Cruise;
                        c.mood_timer = 0.0;
                        c.curiosity_elapsed = 0.0;
                        c.curiosity_cooldown = c.curiosity_cooldown_duration();
                        c.vel.x += away.x * 0.35;
                        c.vel.z += away.y * 0.35;
                        out.refresh = true;
                    }
                }
            }

            let bubble_chance = if matches!(c.mood, CreatureMood::Curious | CreatureMood::Basking)
                && c.pos.y > -0.48
            {
                0.28
            } else if c.kind == CreatureKind::Turtle
                || c.kind == CreatureKind::Leviathan
                || c.kind == CreatureKind::Lantern
            {
                0.14
            } else {
                0.04
            };
            let tick_hash =
                ((sim_time_sec * 10.0 + c.wander_seed * 97.0).sin() * 43758.547).fract();
            if tick_hash.abs() < bubble_chance * dt * 2.5 {
                let mouth = c.pos + Vec3::new(fwd.x * 0.25, 0.05, fwd.y * 0.25);
                out.bubbles.push(BubbleSeed {
                    pos: mouth,
                    radius: 0.036 + (c.base_scale * 0.015),
                });
            }

            if c.pos.y > -0.68 {
                for (h_idx, h) in pads.iter().enumerate() {
                    if (h.has_lily_pad || h.has_duckweed)
                        && h.pos_xz.distance_squared(c_xz) < 0.48 * 0.48
                    {
                        out.brushed_pads.push(h_idx);
                    }
                }
            }
        }
        (self, out)
    }
}
