//! Creature locomotion integration and native spawning.

use glam::{Vec2, Vec3};
use one_die_terrain::bed_y;

use crate::entities::{CreatureKind, CreatureMood, PondCreature, SteeringIntent, MAX_CREATURES};
use crate::events::PondEvent;
use crate::state::{wrap_angle, PondState};

impl PondState {
    #[expect(
        clippy::too_many_lines,
        reason = "60 Hz creature locomotion, pellet consumption, under-surface nudges, and ambient bubbles"
    )]
    pub(crate) fn integrate_creatures(
        &mut self,
        dt: f32,
        floater_xz: Vec2,
        floater_is_resting: bool,
        sim_time_sec: f32,
        events: &mut Vec<PondEvent>,
    ) {
        let mut new_bubbles: Vec<(Vec3, f32)> = Vec::new();
        let mut new_ripples: Vec<(Vec2, u8, f32, f32, f32)> = Vec::new();
        let mut pending_nudges: Vec<(Vec2, f32, bool)> = Vec::new();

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
                    if self.pellets[p_idx].active {
                        let p_pos = self.pellets[p_idx].pos;
                        let to_food_xz = Vec2::new(p_pos.x - c.pos.x, p_pos.z - c.pos.z);
                        if to_food_xz.length_squared() > 1e-4 {
                            desired_dir = to_food_xz.normalize();
                        }
                        target_y = p_pos.y;

                        if c.pos.distance(p_pos) <= c.eat_radius() {
                            self.pellets[p_idx].active = false;
                            c.meals_eaten = c.meals_eaten.saturating_add(1);
                            c.growth = (c.growth + 0.085).min(1.48);
                            c.floater_affinity = (c.floater_affinity + 0.14).min(1.0);
                            c.pulse = 1.0;
                            c.mood = CreatureMood::HappyWiggle;
                            c.mood_timer = 0.65;
                            c.steering.target_pellet = None;
                            self.behavior_dirty = true;

                            new_ripples.push((Vec2::new(p_pos.x, p_pos.z), 1, 2.1, 0.85, 0.62));
                            new_bubbles.push((p_pos + Vec3::new(0.05, 0.02, 0.0), 0.058));
                            new_bubbles.push((p_pos + Vec3::new(-0.06, -0.02, 0.05), 0.042));

                            if self.eat_audio_cooldown <= 0.0 {
                                self.eat_audio_cooldown = 0.095;
                                events.push(PondEvent::FoodEaten {
                                    kind: c.kind,
                                    meals_eaten: c.meals_eaten,
                                });
                            }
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
                    pending_nudges.push((off, strength, c.kind == CreatureKind::Leviathan));
                    new_ripples.push((c_xz, 0, 1.85, 0.85, 0.48 * strength));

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
                        self.behavior_dirty = true;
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
                new_bubbles.push((mouth, 0.036 + (c.base_scale * 0.015)));
            }

            if c.pos.y > -0.68 {
                for h in &mut self.habitats {
                    if (h.has_lily_pad || h.has_duckweed)
                        && h.pos_xz.distance_squared(c_xz) < 0.48 * 0.48
                    {
                        h.bob_vel += 0.35 * dt;
                    }
                }
            }
        }

        for (off_dir, strength, is_leviathan) in pending_nudges {
            self.under_nudge_vel_y += 0.22 * strength;
            self.under_nudge_tilt_vel += Vec2::new(-off_dir.x, -off_dir.y) * (0.42 * strength);
            if self.under_nudge_audio_cooldown <= 0.0 {
                self.under_nudge_audio_cooldown = 1.1;
                events.push(PondEvent::UnderSurfaceNudge { is_leviathan });
            }
        }

        for (bpos, br) in new_bubbles {
            self.spawn_bubble(bpos, br);
        }
        for (origin, kind, speed, max_age, strength) in new_ripples {
            self.spawn_pond_ripple(origin, kind, speed, max_age, strength);
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal native creature constructor helper"
    )]
    pub(crate) fn spawn_native_creature(
        &mut self,
        kind: CreatureKind,
        pos: Vec3,
        home_xz: Vec2,
        home_cell: (i32, i32),
        heading: f32,
        base_scale: f32,
        emerge: f32,
    ) {
        if self.creatures.len() >= MAX_CREATURES {
            let pos_xz = Vec2::new(pos.x, pos.z);
            let victim = self
                .creatures
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    (c.kind != CreatureKind::Leviathan || kind == CreatureKind::Leviathan)
                        && c.floater_affinity < 0.72
                })
                .max_by(|(_, a), (_, b)| {
                    let da = Vec2::new(a.pos.x, a.pos.z).distance_squared(pos_xz);
                    let db = Vec2::new(b.pos.x, b.pos.z).distance_squared(pos_xz);
                    da.total_cmp(&db)
                })
                .map_or(0, |(idx, _)| idx);
            self.creatures.remove(victim);
        }

        let id = self.next_creature_id;
        self.next_creature_id += 1;
        let preferred_depth = match kind {
            CreatureKind::Koi => self.rand_range(-0.68, -1.12),
            CreatureKind::Minnow => self.rand_range(-0.52, -0.96),
            CreatureKind::Turtle => self.rand_range(-0.58, -1.04),
            CreatureKind::Lantern => self.rand_range(-1.45, -2.35),
            CreatureKind::Leviathan => self.rand_range(-2.15, -3.05),
        };
        let wander_seed = self.next_rand();
        let color_variant = self.next_rand();
        let fwd = Vec2::new(heading.cos(), -heading.sin());
        let init_spd = match kind {
            CreatureKind::Koi => 0.95,
            CreatureKind::Minnow => 1.45,
            CreatureKind::Turtle => 0.58,
            CreatureKind::Lantern => 0.86,
            CreatureKind::Leviathan => 0.70,
        };

        self.creatures.push(PondCreature {
            id,
            kind,
            mood: CreatureMood::Cruise,
            pos,
            vel: Vec3::new(fwd.x * init_spd, 0.0, fwd.y * init_spd),
            home_xz,
            home_cell,
            heading,
            pitch: 0.0,
            bank: 0.0,
            base_scale,
            growth: 1.0,
            meals_eaten: 0,
            swim_phase: wander_seed * std::f32::consts::TAU,
            age: 0.0,
            emerge,
            pulse: 0.0,
            mood_timer: 0.0,
            wander_seed,
            preferred_depth,
            floater_affinity: 0.30,
            color_variant,
            startle_cooldown: 0.6,
            nudge_cooldown: 1.8,
            curiosity_cooldown: wander_seed * 2.5,
            curiosity_elapsed: 0.0,
            steering: SteeringIntent {
                desired_dir: fwd,
                desired_speed: init_spd,
                target_y: preferred_depth,
                target_pellet: None,
            },
        });
    }
}
