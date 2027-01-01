//! `15 Hz` ecology and creature decision pass: moods, steering intent, region streaming.

use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{attractor_flow, bed_gradient, bed_y};

use crate::entities::{
    CreatureKind, CreatureMood, SteeringIntent, MAX_CREATURES, MAX_CURIOUS_VISITORS,
};
use crate::rite::Floater;
use crate::state::PondState;

impl PondState {
    /// **15 Hz Ecology & AI Behavior Pass:**
    /// Hydrates/retires regional ecology, evaluates creature mood transitions, nearest-pellet targets,
    /// `O(N^2)` separation/boids/Leviathan-parting, drop-off cliff sensing, and writes each creature's
    /// per-creature steering intent to be followed smoothly by [`Self::step_kinematics`].
    #[expect(
        clippy::too_many_lines,
        reason = "creature AI mood state machine, neighbor boids, and terrain-sensing pass"
    )]
    #[must_use]
    pub fn step_behavior(mut self, floater: Floater, sim_time_sec: f32) -> Self {
        let floater_is_resting = floater.resting;
        let floater_speed = floater.speed;
        let floater_xz = floater.xz();
        self.sync_native_ecology(floater_xz);

        let floater_attr = attractor_flow(floater_xz, sim_time_sec);
        self.eye.basin = floater_attr.basin;

        let count = self.shoal.creatures.len();
        if count == 0 {
            return self;
        }

        let mut snap_pos = [Vec3::ZERO; MAX_CREATURES];
        let mut snap_vel = [Vec3::ZERO; MAX_CREATURES];
        let mut snap_kind = [CreatureKind::Koi; MAX_CREATURES];
        let mut snap_rad = [0.5_f32; MAX_CREATURES];
        let n = count.min(MAX_CREATURES);
        for i in 0..n {
            snap_pos[i] = self.shoal.creatures[i].pos;
            snap_vel[i] = self.shoal.creatures[i].vel;
            snap_kind[i] = self.shoal.creatures[i].kind;
            snap_rad[i] = self.shoal.creatures[i].personal_radius();
        }

        let elapsed = sim_time_sec;
        let excitement = self.mood.feeding_excitement;
        let calmness = self.mood.calmness;
        let floater_still = self.mood.floater_still_time;
        let clarity = self.fields.clarity_window;
        let hearth_glow = self.fields.hearth_glow;
        let hearth_center = self.fields.hearth_center_xz;
        let rain_active = self.fields.rain_timer > 0.0;
        let rain_center = self.fields.rain_center_xz;
        let current_center = self.fields.current_center_xz;
        let current_dir = self.fields.current_dir;
        let current_strength = self.fields.current_strength;
        let basin = self.eye.basin;
        let dist_floater_to_basin = floater_xz.distance(basin.center);
        let calm_depth_shift = (calmness - 0.55) * 0.58 + clarity * 0.24;
        let max_curious = if clarity > 0.25 {
            MAX_CURIOUS_VISITORS + 1
        } else {
            MAX_CURIOUS_VISITORS
        };
        let mut curious_count = self
            .shoal
            .creatures
            .iter()
            .take(n)
            .filter(|c| c.mood == CreatureMood::Curious)
            .count();

        for i in 0..n {
            let c = &mut self.shoal.creatures[i];

            let detect_r = match c.kind {
                CreatureKind::Leviathan => 12.5,
                CreatureKind::Lantern => 11.2,
                CreatureKind::Turtle => 10.5,
                CreatureKind::Koi | CreatureKind::Minnow => 9.8,
            };
            let mut best_pellet: Option<(usize, f32)> = None;
            for (p_idx, p) in self.larder.pellets.iter().enumerate() {
                if !p.active || p.age < 0.08 {
                    continue;
                }
                let d = c.pos.distance(p.pos);
                let score = d + ((p_idx as f32 * 1.73 + c.wander_seed * 9.0).sin() * 0.16);
                if d < detect_r && best_pellet.is_none_or(|(_, bd)| score < bd) {
                    best_pellet = Some((p_idx, score));
                }
            }

            if c.mood_timer <= 0.0 {
                match c.mood {
                    CreatureMood::Startled
                    | CreatureMood::Scouting
                    | CreatureMood::Sheltering
                    | CreatureMood::Playful => {
                        c.mood = CreatureMood::Cruise;
                    }
                    CreatureMood::Basking | CreatureMood::Summoned => {
                        c.mood = CreatureMood::Cruise;
                        c.curiosity_cooldown = c.curiosity_cooldown.max(6.0 + c.wander_seed * 4.5);
                    }
                    CreatureMood::Curious => {
                        c.mood = CreatureMood::Cruise;
                        c.curiosity_elapsed = 0.0;
                        c.curiosity_cooldown = c.curiosity_cooldown_duration();
                        curious_count = curious_count.saturating_sub(1);
                    }
                    CreatureMood::HappyWiggle => {
                        // Fast feeders zip away quickly after a bite; slower fish may briefly
                        // linger in Curious only if there is room and the die is resting.
                        if c.kind != CreatureKind::Minnow
                            && floater_is_resting
                            && curious_count < max_curious
                            && c.curiosity_cooldown <= 0.0
                        {
                            c.mood = CreatureMood::Curious;
                            c.mood_timer = c.curious_visit_duration() * 0.65;
                            c.curiosity_elapsed = 0.0;
                            curious_count += 1;
                        } else {
                            c.mood = CreatureMood::Cruise;
                            c.curiosity_cooldown =
                                c.curiosity_cooldown.max(if c.kind == CreatureKind::Minnow {
                                    7.0 + c.wander_seed * 5.0
                                } else {
                                    4.5 + c.wander_seed * 3.0
                                });
                        }
                    }
                    _ => {}
                }
            }

            if best_pellet.is_some()
                && c.mood != CreatureMood::Startled
                && c.mood != CreatureMood::HappyWiggle
            {
                if c.mood == CreatureMood::Curious {
                    curious_count = curious_count.saturating_sub(1);
                    c.curiosity_elapsed = 0.0;
                }
                c.mood = CreatureMood::Feeding;
            } else if best_pellet.is_none() && c.mood == CreatureMood::Feeding {
                c.mood = CreatureMood::Cruise;
                if c.kind == CreatureKind::Minnow {
                    // Fast feeders get bored quickly once pellets are gone.
                    c.curiosity_cooldown = c.curiosity_cooldown.max(6.5 + c.wander_seed * 4.0);
                }
            }

            let mut steer_xz = Vec2::ZERO;
            let mut target_y = c.preferred_depth + calm_depth_shift;
            let mut desired_speed = c.base_cruise_speed();

            let c_xz = Vec2::new(c.pos.x, c.pos.z);
            let local_bed = bed_y(c_xz);
            let to_floater_xz = floater_xz - c_xz;
            let dist_to_floater = to_floater_xz.length();
            let to_basin_xz = basin.center - c_xz;
            let dist_to_basin = to_basin_xz.length();

            let near_eye = dist_to_basin < basin.eye_radius * 1.45 && dist_to_floater < 5.8;
            if near_eye
                && best_pellet.is_none()
                && !matches!(
                    c.mood,
                    CreatureMood::Startled
                        | CreatureMood::HappyWiggle
                        | CreatureMood::Sheltering
                        | CreatureMood::Summoned
                )
                && (c.kind == CreatureKind::Turtle
                    || c.kind == CreatureKind::Lantern
                    || (c.kind == CreatureKind::Koi && calmness > 0.58))
            {
                if c.mood == CreatureMood::Curious {
                    curious_count = curious_count.saturating_sub(1);
                    c.curiosity_elapsed = 0.0;
                }
                c.mood = CreatureMood::Reverence;
                c.mood_timer = 1.4;
            } else if c.mood == CreatureMood::Reverence && (!near_eye || c.mood_timer <= 0.0) {
                c.mood = CreatureMood::Cruise;
            }

            let mut target_pellet = None;

            match c.mood {
                CreatureMood::Feeding => {
                    if let Some((p_idx, _)) = best_pellet {
                        target_pellet = Some(p_idx);
                        let p_pos = self.larder.pellets[p_idx].pos;
                        let to_food_xz = Vec2::new(p_pos.x - c.pos.x, p_pos.z - c.pos.z);
                        let food_dir = to_food_xz.normalize_or_zero();
                        steer_xz += food_dir * 2.6;
                        target_y = p_pos.y;
                        desired_speed *= match c.kind {
                            CreatureKind::Koi => 1.85,
                            CreatureKind::Minnow => 1.80,
                            CreatureKind::Turtle => 1.75,
                            CreatureKind::Lantern => 1.70,
                            CreatureKind::Leviathan => 1.55,
                        };
                    }
                }
                CreatureMood::Startled => {
                    let fwd = c.forward_xz();
                    steer_xz += fwd * 1.4;
                    target_y = (c.preferred_depth - 0.55).max(local_bed + 0.42);
                    desired_speed *= 1.65;
                }
                CreatureMood::HappyWiggle => {
                    let fwd = c.forward_xz();
                    let perp = Vec2::new(-fwd.y, fwd.x);
                    steer_xz += fwd * 0.9 + perp * 1.3;
                    target_y = if c.kind == CreatureKind::Lantern {
                        -0.68
                    } else {
                        -0.32
                    };
                    desired_speed *= 1.15;
                }
                CreatureMood::Sheltering => {
                    if let Some(h) = self
                        .flora
                        .habitats
                        .iter()
                        .filter(|h| h.has_lily_pad)
                        .min_by(|a, b| {
                            a.pos_xz
                                .distance_squared(c_xz)
                                .total_cmp(&b.pos_xz.distance_squared(c_xz))
                        })
                    {
                        let to_pad = h.pos_xz - c_xz;
                        let dp = to_pad.length();
                        if dp > 0.48 {
                            steer_xz += (to_pad / dp) * 2.1;
                            desired_speed *= 1.25;
                        } else {
                            let tang = if dp > 0.05 {
                                Vec2::new(-to_pad.y, to_pad.x) / dp
                            } else {
                                c.forward_xz()
                            };
                            steer_xz += tang * 0.95 + to_pad * 0.8;
                            desired_speed *= 0.48;
                        }
                        target_y = -0.62;
                    } else {
                        c.mood = CreatureMood::Cruise;
                    }
                    if !rain_active && c.mood_timer > 0.9 {
                        c.mood_timer = 0.9;
                    }
                }
                CreatureMood::Playful => {
                    let dart_a = elapsed * 2.4 + c.wander_seed * 19.0;
                    let target_spot = rain_center
                        + Vec2::new(dart_a.cos(), dart_a.sin())
                            * (1.1 + (dart_a * 0.7).sin().abs() * 1.6);
                    let to_t = target_spot - c_xz;
                    if to_t.length_squared() > 0.04 {
                        steer_xz += to_t.normalize() * 2.2;
                    }
                    target_y = -0.28;
                    desired_speed *= 1.48;
                }
                CreatureMood::Basking => {
                    let to_hearth = hearth_center - c_xz;
                    let dh = to_hearth.length();
                    let base_orbit = match c.kind {
                        CreatureKind::Leviathan => 2.15,
                        CreatureKind::Lantern => 1.55,
                        CreatureKind::Koi => 1.48,
                        CreatureKind::Turtle => 1.35,
                        CreatureKind::Minnow => 1.25,
                    };
                    let orbit_r = base_orbit + c.wander_seed * 0.55;
                    let sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if dh > 0.05 {
                        let rad = to_hearth / dh;
                        let tang = Vec2::new(-rad.y, rad.x) * sign;
                        let pull = ((dh - orbit_r) * 0.85).clamp(-1.2, 1.8);
                        steer_xz += tang * 1.05 + rad * pull;
                    }
                    let thermal_lift = hearth_glow * 0.09;
                    target_y = match c.kind {
                        CreatureKind::Leviathan => -0.88 + thermal_lift,
                        // Deep Lantern fish ascend out of murky channels into the warm lantern beam.
                        CreatureKind::Lantern => -0.82 + hearth_glow * 0.16,
                        CreatureKind::Turtle => -0.34 + thermal_lift,
                        CreatureKind::Koi => -0.36 + thermal_lift,
                        CreatureKind::Minnow => -0.30 + thermal_lift * 0.7,
                    };
                    desired_speed *= if c.kind == CreatureKind::Lantern && dh > 3.2 {
                        1.15
                    } else {
                        0.76
                    };
                    if hearth_glow < 0.08 && c.mood_timer > 0.8 {
                        c.mood_timer = 0.8;
                    }
                }
                CreatureMood::Summoned => {
                    let base_orbit = match c.kind {
                        CreatureKind::Leviathan => 1.75,
                        CreatureKind::Lantern => 1.55,
                        _ => 1.38,
                    };
                    let orbit_r = base_orbit + c.wander_seed * 0.45;
                    let sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if dist_to_floater > 0.08 {
                        let rad = to_floater_xz / dist_to_floater;
                        let tang = Vec2::new(-rad.y, rad.x) * sign;
                        let approach = ((dist_to_floater - orbit_r) * 0.82).clamp(-0.9, 2.2);
                        steer_xz += rad * approach + tang * 1.15;
                    }
                    target_y = match c.kind {
                        CreatureKind::Leviathan => {
                            let near = (1.0 - (dist_to_floater / 6.5).clamp(0.0, 1.0)).powi(2);
                            -1.85 + near * 0.96
                        }
                        CreatureKind::Lantern => -0.95,
                        _ => -0.38,
                    };
                    desired_speed *= if dist_to_floater > 5.0 { 1.55 } else { 1.05 };
                }
                CreatureMood::Scouting => {
                    let basin_dir = (basin.center - floater_xz).normalize_or_zero();
                    let scout_dist = if c.kind == CreatureKind::Lantern {
                        4.25
                    } else {
                        3.35
                    };
                    let scout_target = if c.mood_timer > 1.35 {
                        floater_xz + basin_dir * scout_dist
                    } else {
                        floater_xz + basin_dir * 0.95
                    };
                    let to_scout = scout_target - c_xz;
                    let sd = to_scout.length();
                    if sd > 0.2 {
                        steer_xz += (to_scout / sd) * 2.1;
                    } else {
                        let perp = Vec2::new(-basin_dir.y, basin_dir.x);
                        steer_xz += perp * (elapsed * 3.0 + c.wander_seed * 6.0).sin() * 1.2;
                    }
                    target_y = if c.kind == CreatureKind::Lantern {
                        (-1.35 + calm_depth_shift * 0.4).clamp(-2.2, -0.78)
                    } else {
                        (-0.42 + calm_depth_shift * 0.5).clamp(-0.75, -0.26)
                    };
                    desired_speed *= if c.mood_timer > 1.35 { 1.42 } else { 1.05 };
                }
                CreatureMood::Reverence => {
                    let anchor = if dist_floater_to_basin < basin.eye_radius * 1.35 {
                        basin.center.lerp(floater_xz, 0.35)
                    } else {
                        basin.center
                    };
                    let to_a = anchor - c_xz;
                    let da = to_a.length().max(0.05);
                    let radial = to_a / da;
                    let tangent = Vec2::new(-radial.y, radial.x) * basin.spin;
                    let ring_r = match c.kind {
                        CreatureKind::Turtle => 1.05,
                        CreatureKind::Koi => 1.45,
                        CreatureKind::Lantern => 1.65,
                        _ => 1.25,
                    } + c.wander_seed * 0.35;
                    let pull = ((da - ring_r) * 1.1).clamp(-1.0, 1.5);
                    steer_xz += tangent * 1.25 + radial * pull;
                    target_y = match c.kind {
                        CreatureKind::Turtle => -0.44,
                        CreatureKind::Lantern => -1.35,
                        _ => -0.58,
                    };
                    desired_speed *= 0.58;
                }
                CreatureMood::Curious => {
                    if !floater_is_resting && c.kind != CreatureKind::Minnow {
                        // Slower cautious fish break off their inspection if the die starts rolling.
                        c.mood = CreatureMood::Cruise;
                        c.mood_timer = 0.0;
                        c.curiosity_elapsed = 0.0;
                        c.curiosity_cooldown = c.curiosity_cooldown.max(3.5 + c.wander_seed * 2.5);
                        curious_count = curious_count.saturating_sub(1);
                        let away = if dist_to_floater > 0.05 {
                            -to_floater_xz / dist_to_floater
                        } else {
                            c.forward_xz()
                        };
                        steer_xz += away * 1.4;
                    } else {
                        let visit_dur = c.curious_visit_duration().max(1.0);
                        let visit_t = (c.curiosity_elapsed / visit_dur).clamp(0.0, 1.0);
                        let still_trust =
                            ((floater_still - c.min_stillness_for_curiosity()).max(0.0) / 5.5
                                + clarity * 0.35
                                + c.floater_affinity * 0.30)
                                .clamp(0.0, 1.0);
                        let close_in = (visit_t * 0.78 + still_trust * 0.42).clamp(0.0, 1.0);

                        let (orbit_r, tang_w, curious_y, speed_mul) = match c.kind {
                            // Fast feeders dart in for a brief glance, then peel wider as boredom sets in.
                            CreatureKind::Minnow => {
                                let peel = ((visit_t - 0.55) / 0.45).clamp(0.0, 1.0);
                                let r = 1.30 + c.wander_seed * 0.35 + peel * 1.35;
                                (r, 1.15, -0.34 + clarity * 0.06, 1.10)
                            }
                            // Moderate explorers start cautiously and spiral in to inspect & gently boop.
                            CreatureKind::Koi => {
                                let r = (2.05 + c.wander_seed * 0.38) * (1.0 - close_in)
                                    + 0.48 * close_in;
                                let y = -0.58 + close_in * 0.25 + clarity * 0.04;
                                (r, 0.95 - close_in * 0.65, y, 0.92 - close_in * 0.16)
                            }
                            CreatureKind::Lantern => {
                                let r = (2.25 + c.wander_seed * 0.42) * (1.0 - close_in)
                                    + 0.55 * close_in;
                                let y = -1.16 + close_in * 0.64 + clarity * 0.08;
                                (r, 0.95 - close_in * 0.60, y, 0.88 - close_in * 0.14)
                            }
                            // Slow cautious Turtles wait for stillness, then creep right up to nudge the die.
                            CreatureKind::Turtle => {
                                let r = (2.25 + c.wander_seed * 0.35) * (1.0 - close_in)
                                    + 0.28 * close_in;
                                let y = -0.62 + close_in * 0.32 + clarity * 0.04;
                                (r, 0.85 - close_in * 0.65, y, 1.05 - close_in * 0.18)
                            }
                            // Solitary Leviathans rise slowly toward a long-motionless die for a solemn nudge.
                            CreatureKind::Leviathan => {
                                let r = (2.85 + c.wander_seed * 0.40) * (1.0 - close_in)
                                    + 0.75 * close_in;
                                let y = -1.65 + close_in * 0.85 + clarity * 0.12;
                                (r, 0.85 - close_in * 0.60, y, 0.96 - close_in * 0.16)
                            }
                        };

                        let orbit_sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                        if dist_to_floater > 0.05 {
                            let radial = to_floater_xz / dist_to_floater;
                            let tangent = Vec2::new(-radial.y, radial.x) * orbit_sign;
                            let eff_tang = if dist_to_floater > orbit_r + 0.40 {
                                tang_w * 0.45
                            } else {
                                tang_w
                            };
                            let pull = ((dist_to_floater - orbit_r) * 1.15).clamp(-1.35, 2.0);
                            steer_xz += tangent * eff_tang + radial * pull;
                        }
                        target_y = curious_y;
                        desired_speed *= speed_mul;
                    }
                }
                CreatureMood::Cruise => {
                    let t = elapsed * 0.42 + c.wander_seed * 17.3;
                    let wander_angle =
                        c.wander_seed * core::f32::consts::TAU + (t * 0.7).sin() * 1.6 + t * 0.28;
                    steer_xz += Vec2::new(wander_angle.cos(), wander_angle.sin()) * 0.95;

                    let local_flow = attractor_flow(c_xz, elapsed);
                    steer_xz += local_flow.flow_xz * 0.55;

                    // Keep native creatures territorially rooted in their own shoals, shelves, and
                    // Spiral Basins—trust nudges their home range gently without pulling an entourage across cells.
                    let bond = ((c.floater_affinity - 0.48) / 0.52).clamp(0.0, 1.0);
                    let shift = ((floater_xz - c.home_xz) * (bond * c.home_leash_weight()))
                        .clamp_length_max(5.5);
                    let home_anchor = c.home_xz + shift;
                    let to_anchor = home_anchor - c_xz;
                    let dist_anchor = to_anchor.length();
                    let home_radius = match c.kind {
                        CreatureKind::Leviathan => 4.4,
                        CreatureKind::Lantern => 5.6,
                        CreatureKind::Turtle => 5.0,
                        CreatureKind::Koi => 5.4,
                        CreatureKind::Minnow => 4.8,
                    };
                    if dist_anchor > home_radius {
                        let pull = ((dist_anchor - home_radius) * 0.34).clamp(0.0, 1.8);
                        steer_xz += (to_anchor / dist_anchor) * pull;
                    }

                    let comfort_r = (c.cruise_comfort_radius() - bond * 0.85 - excitement * 0.55)
                        .clamp(2.2, 5.6);
                    let notice_r = if c.kind == CreatureKind::Leviathan {
                        6.5 + bond * 3.5
                    } else {
                        5.8 + bond * 3.8
                    };
                    if c.curiosity_cooldown <= 0.0
                        && dist_to_floater < notice_r
                        && dist_to_floater > comfort_r
                    {
                        let pull_strength =
                            ((dist_to_floater - comfort_r) * 0.16 * (0.35 + c.floater_affinity))
                                .clamp(0.0, 0.58);
                        steer_xz += (to_floater_xz / dist_to_floater) * pull_strength;
                    }

                    // Soft breathing-room deflection so cruising or bored fish glide smoothly past
                    // the die instead of hovering underneath it.
                    let keepout_r = if !floater_is_resting {
                        2.75
                    } else if c.curiosity_cooldown > 0.0 {
                        2.55
                    } else {
                        1.85
                    };
                    if dist_to_floater < keepout_r && dist_to_floater > 0.01 {
                        let away = -to_floater_xz / dist_to_floater;
                        let orbit_sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                        let tang = Vec2::new(-away.y, away.x) * orbit_sign;
                        let deflect = (keepout_r - dist_to_floater) / keepout_r;
                        steer_xz += away * (deflect * 1.35) + tang * (deflect * 0.85);
                    }

                    // Species-paced curiosity entry: fast feeders peek quickly and tire quickly,
                    // while slower fish wait cautiously for a motionless die before creeping close.
                    let req_still =
                        c.min_stillness_for_curiosity() * if clarity > 0.35 { 0.50 } else { 1.0 };
                    let curious_r = match c.kind {
                        CreatureKind::Minnow => 4.6,
                        CreatureKind::Koi => 5.2,
                        CreatureKind::Turtle => 6.2,
                        CreatureKind::Lantern => 6.4,
                        CreatureKind::Leviathan => 7.6,
                    };
                    let calm_ready = match c.kind {
                        CreatureKind::Minnow => true,
                        CreatureKind::Koi => calmness > 0.52,
                        CreatureKind::Lantern => calmness > 0.58 || clarity > 0.25,
                        CreatureKind::Turtle => calmness > 0.65,
                        CreatureKind::Leviathan => calmness > 0.76 || clarity > 0.35,
                    };
                    let turn_cadence = if c.kind == CreatureKind::Minnow {
                        (elapsed * 1.8 + c.wander_seed * 13.0).sin() > 0.15
                            || clarity > 0.35
                            || floater_still > req_still + 1.0
                    } else {
                        (elapsed * 0.72 + c.wander_seed * 13.0).sin() > 0.35
                            || clarity > 0.35
                            || floater_still > req_still + 2.0
                    };
                    if curious_count < max_curious
                        && c.curiosity_cooldown <= 0.0
                        && floater_is_resting
                        && dist_to_floater < curious_r
                        && floater_still >= req_still
                        && calm_ready
                        && turn_cadence
                    {
                        c.mood = CreatureMood::Curious;
                        c.mood_timer = c.curious_visit_duration();
                        c.curiosity_elapsed = 0.0;
                        curious_count += 1;
                    }

                    if (c.kind == CreatureKind::Minnow || c.kind == CreatureKind::Lantern)
                        && (3.2..=18.0).contains(&dist_floater_to_basin)
                        && dist_to_floater < 5.6
                        && (c.kind == CreatureKind::Lantern || c.id.is_multiple_of(2))
                        && (elapsed * 0.42 + c.wander_seed * 19.0).sin() > 0.82
                    {
                        c.mood = CreatureMood::Scouting;
                        c.mood_timer = if c.kind == CreatureKind::Lantern {
                            3.8
                        } else {
                            3.2
                        };
                    }

                    if c.kind == CreatureKind::Koi {
                        let grad = bed_gradient(c_xz);
                        let grad_mag = grad.length();
                        if grad_mag > 0.28 {
                            let shallow_dir = grad / grad_mag;
                            let heading_deeper = -c.forward_xz().dot(shallow_dir);
                            if heading_deeper > 0.15 {
                                let seam_tangent = Vec2::new(-shallow_dir.y, shallow_dir.x)
                                    * if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                                let caution = ((grad_mag - 0.28) * 2.2).clamp(0.0, 1.0)
                                    * (1.0 - c.floater_affinity * 0.35);
                                steer_xz += (seam_tangent * 1.15 + shallow_dir * 0.45) * caution;
                                desired_speed *= 1.0 - caution * 0.32;
                            }
                        }
                    } else if c.kind == CreatureKind::Lantern {
                        // Luminous Lantern fish love tracing steep underwater drop-offs & murky channels!
                        let grad = bed_gradient(c_xz);
                        let grad_mag = grad.length();
                        if grad_mag > 0.22 {
                            let shallow_dir = grad / grad_mag;
                            let shelf_tangent = Vec2::new(-shallow_dir.y, shallow_dir.x)
                                * if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                            steer_xz += shelf_tangent * 0.92;
                        } else if local_bed > -2.5 {
                            // Drift gently out of bright shallow shoals toward deeper murky channels.
                            steer_xz += to_basin_xz.normalize_or_zero() * 0.55;
                        }
                    }

                    if let Some(h) = self.flora.habitats.iter().min_by(|a, b| {
                        a.pos_xz
                            .distance_squared(c_xz)
                            .total_cmp(&b.pos_xz.distance_squared(c_xz))
                    }) {
                        let to_h = h.pos_xz - c_xz;
                        let dh = to_h.length();
                        if dh > 0.65 && dh < 3.4 && dist_to_floater < 5.5 {
                            let tang = Vec2::new(-to_h.y, to_h.x) / dh;
                            steer_xz += tang * 0.32 + (to_h / dh) * 0.16;
                        }
                    }

                    if let Some(r) =
                        self.reliquary
                            .relics
                            .iter()
                            .filter(|r| r.awakened)
                            .min_by(|a, b| {
                                a.pos_xz
                                    .distance_squared(c_xz)
                                    .total_cmp(&b.pos_xz.distance_squared(c_xz))
                            })
                    {
                        let to_r = r.pos_xz - c_xz;
                        let dr = to_r.length();
                        if dr > 0.75
                            && dr < 4.6
                            && matches!(
                                c.kind,
                                CreatureKind::Lantern | CreatureKind::Koi | CreatureKind::Turtle
                            )
                        {
                            let orbit_sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                            let tang = Vec2::new(-to_r.y, to_r.x) / dr * orbit_sign;
                            let pull = ((dr - 1.55) * 0.45).clamp(-0.6, 0.75);
                            let w = if c.kind == CreatureKind::Lantern {
                                0.65
                            } else {
                                0.35
                            };
                            steer_xz += (tang * 0.85 + (to_r / dr) * pull) * w;
                        }
                    }

                    if self.drifter.active
                        && self.drifter.presence > 0.25
                        && c.kind != CreatureKind::Leviathan
                    {
                        let from_drifter = c_xz - self.drifter.pos_xz;
                        let dd = from_drifter.length();
                        if dd > 0.05 && dd < 3.6 {
                            let awe = ((3.6 - dd) / 3.6) * self.drifter.presence;
                            steer_xz += (from_drifter / dd) * (awe * 1.15);
                            desired_speed *= 1.0 - awe * 0.22;
                        }
                    }

                    if !floater_is_resting && floater_speed > 1.2 && dist_to_floater < 4.5 {
                        target_y = (c.preferred_depth + 0.18 + calm_depth_shift * 0.4).min(-0.34);
                    } else {
                        target_y = c.preferred_depth
                            + calm_depth_shift
                            + (elapsed * 0.8 + c.wander_seed * 9.0).sin() * 0.14;
                    }
                    if c.kind == CreatureKind::Leviathan && local_bed < -3.6 {
                        let deep_bias = ((-local_bed - 3.6) * 0.62).min(2.65);
                        target_y -= deep_bias * (1.0 - clarity * 0.45);
                    } else if c.kind == CreatureKind::Lantern && local_bed < -2.8 {
                        let deep_bias = ((-local_bed - 2.8) * 0.42).min(1.45);
                        target_y -= deep_bias * (1.0 - clarity * 0.35);
                    }
                }
            }

            if current_strength > 0.02 {
                let rel = c_xz - current_center;
                let d_cur = rel.length();
                let cur_w = (-(d_cur * d_cur) / (7.5 * 7.5)).exp() * current_strength;
                if cur_w > 0.02 {
                    let perp = Vec2::new(-current_dir.y, current_dir.x);
                    let side = if rel.dot(perp) >= 0.0 { 1.0 } else { -1.0 };
                    let tang = if d_cur > 0.15 {
                        Vec2::new(-rel.y, rel.x) / d_cur * side
                    } else {
                        Vec2::ZERO
                    };
                    steer_xz += (current_dir * 1.15 + tang * 0.72) * (cur_w * 1.35);
                    desired_speed *= 1.0 + cur_w * 0.32;
                }
            }

            let mut sep = Vec2::ZERO;
            let mut align = Vec2::ZERO;
            let mut coh_sum = Vec2::ZERO;
            let mut school_neighbors = 0usize;
            let mut parted_by_deep = false;

            for j in 0..n {
                if i == j {
                    continue;
                }
                let diff = c_xz - Vec2::new(snap_pos[j].x, snap_pos[j].z);
                let dist_sq = diff.length_squared();
                let min_sep = (snap_rad[i] + snap_rad[j]) * 1.15;
                if dist_sq > 1e-5 && dist_sq < min_sep * min_sep {
                    let dist = dist_sq.sqrt();
                    sep += (diff / dist) * ((min_sep - dist) / min_sep) * 2.8;
                }

                if c.kind != CreatureKind::Leviathan
                    && snap_kind[j] == CreatureKind::Leviathan
                    && dist_sq > 1e-4
                    && dist_sq < 3.1 * 3.1
                {
                    let dist = dist_sq.sqrt();
                    let away = diff / dist;
                    let part_w = ((3.1 - dist) / 3.1).powi(2);
                    sep += away * (part_w * 2.6);
                    parted_by_deep = true;
                }

                if c.kind == CreatureKind::Minnow
                    && snap_kind[j] == CreatureKind::Minnow
                    && dist_sq < 2.6 * 2.6
                {
                    align += Vec2::new(snap_vel[j].x, snap_vel[j].z);
                    coh_sum += Vec2::new(snap_pos[j].x, snap_pos[j].z);
                    school_neighbors += 1;
                }
            }

            if parted_by_deep && c.mood != CreatureMood::Feeding {
                target_y -= 0.28;
            }

            steer_xz += sep;
            if school_neighbors > 0
                && c.mood != CreatureMood::Feeding
                && c.mood != CreatureMood::Scouting
            {
                let inv = 1.0 / school_neighbors as f32;
                let align_dir = (align * inv).normalize_or_zero();
                let coh_dir = ((coh_sum * inv) - c_xz).normalize_or_zero();
                steer_xz += align_dir * 0.65 + coh_dir * 0.48;
            }

            let desired_dir = if steer_xz.length_squared() > 1e-4 {
                steer_xz.normalize()
            } else {
                c.forward_xz()
            };

            c.steering = SteeringIntent {
                desired_dir,
                desired_speed,
                target_y,
                target_pellet,
            };
        }
        self
    }
}
