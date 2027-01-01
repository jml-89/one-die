//! `60 Hz` continuous pass: portal fields, timers, habitats, ripples, bubbles.

use alloc::vec::Vec;
use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{attractor_flow, bed_y};

use crate::entities::{
    CreatureKind, CreatureMood, MAX_BUBBLES, MAX_PELLETS, POND_CALL_MAX_AGE, POND_CALL_SPEED,
};
use crate::events::PondEvent;
use crate::rite::{Floater, PassingWave};
use crate::state::PondState;

impl PondState {
    /// **60 Hz Pond Kinematics & Timers Pass:**
    /// Advances portal field decays, Ink Rain droplets, basin awakening, pellets, habitats, ripples,
    /// creature locomotion toward its steering intent, pellet eating, under-surface nudges, and bubbles.
    #[expect(
        clippy::too_many_lines,
        reason = "60 Hz fixed pond kinematics pass coordinating fields, flora, ripples, locomotion, and bubbles"
    )]
    #[must_use]
    pub fn step_kinematics(
        mut self,
        dt: f32,
        floater: Floater,
        sim_time_sec: f32,
        passing_waves: &[PassingWave],
    ) -> (Self, Vec<PondEvent>) {
        let mut events = Vec::new();
        let floater_is_resting = floater.resting;
        let floater_xz = floater.xz();

        let floater_attr = attractor_flow(floater_xz, sim_time_sec);
        self.eye.basin = floater_attr.basin;

        self.mood.awe *= (-0.95 * dt).exp();
        if self.mood.awe < 0.004 {
            self.mood.awe = 0.0;
        }
        self.mood.feeding_excitement *= (-0.08 * dt).exp();
        if self.mood.feeding_excitement < 0.004 {
            self.mood.feeding_excitement = 0.0;
        }
        self.eye.awakening_pulse *= (-0.65 * dt).exp();
        if self.eye.awakening_pulse < 0.004 {
            self.eye.awakening_pulse = 0.0;
        }
        self.fields.current_strength *= (-0.28 * dt).exp();
        if self.fields.current_strength < 0.004 {
            self.fields.current_strength = 0.0;
        }
        self.fields.hearth_glow *= (-0.15 * dt).exp();
        if self.fields.hearth_glow < 0.004 {
            self.fields.hearth_glow = 0.0;
        }
        self.fields.clarity_window *= (-0.17 * dt).exp();
        if self.fields.clarity_window < 0.004 {
            self.fields.clarity_window = 0.0;
        }
        self.fields.resonance_pulse *= (-0.55 * dt).exp();
        if self.fields.resonance_pulse < 0.004 {
            self.fields.resonance_pulse = 0.0;
        }

        // Advance Face-3 Ink Rain droplets using a bounded loop so droplets are never dropped.
        if self.fields.rain_timer > 0.0 {
            self.fields.rain_timer = (self.fields.rain_timer - dt).max(0.0);
            self.fields.rain_drop_accum += dt;
            let drop_interval = 0.19;
            for _ in 0..8 {
                if self.fields.rain_drop_accum < drop_interval {
                    break;
                }
                self.fields.rain_drop_accum -= drop_interval;
                let ang = self.rand_range(0.0, core::f32::consts::TAU);
                let rad = self.rand_range(0.45, 3.6);
                let drop_xz = self.fields.rain_center_xz + Vec2::new(ang.cos(), -ang.sin()) * rad;
                self.spawn_pond_ripple(drop_xz, 0, 2.15, 0.78, 0.56);
                let br = self.rand_range(0.030, 0.048);
                self.spawn_bubble(Vec3::new(drop_xz.x, -0.24, drop_xz.y), br);
                for h in &mut self.flora.habitats {
                    if h.pos_xz.distance(drop_xz) < 1.1 {
                        h.bob_vel -= 0.28;
                    }
                }
                let pitch_norm = self.next_rand();
                events.push(PondEvent::RainDrop { pitch_norm });
            }
        }

        // Advance Face-4 Warm Lantern Hearth sustained thermal plume & existing-flora oxygen pearling.
        if self.fields.hearth_glow > 0.14 {
            self.fields.hearth_bubble_accum += dt * self.fields.hearth_glow;
            let pearl_interval = 0.24;
            for _ in 0..4 {
                if self.fields.hearth_bubble_accum < pearl_interval {
                    break;
                }
                self.fields.hearth_bubble_accum -= pearl_interval;

                // Fine thermal bubble rising from the warmed bed / midwater beneath the lantern cone.
                let ang = self.rand_range(0.0, core::f32::consts::TAU);
                let rad = self.rand_range(0.18, 2.05);
                let thermal_xz =
                    self.fields.hearth_center_xz + Vec2::new(ang.cos(), -ang.sin()) * rad;
                let bed = bed_y(thermal_xz);
                let start_y = self.rand_range((bed + 0.30).clamp(-3.20, -0.60), -0.46);
                let tr = self.rand_range(0.024, 0.042);
                self.spawn_bubble(Vec3::new(thermal_xz.x, start_y, thermal_xz.y), tr);

                // Existing native flora within the lantern cone pearls slow oxygen bead-chains.
                let nearby_flora: Vec<Vec2> = self
                    .flora
                    .habitats
                    .iter()
                    .filter(|h| h.pos_xz.distance_squared(self.fields.hearth_center_xz) < 4.8 * 4.8)
                    .map(|h| h.pos_xz)
                    .collect();
                if !nearby_flora.is_empty() {
                    let _ = self.next_rand();
                    let pick = u16::try_from(self.prng_state >> 48).map_or(0, usize::from)
                        % nearby_flora.len();
                    let spot = nearby_flora[pick];
                    let ox = self.rand_range(-0.28, 0.28);
                    let oz = self.rand_range(-0.28, 0.28);
                    let py = (bed_y(spot) * 0.48).clamp(-1.45, -0.38);
                    let pr = self.rand_range(0.022, 0.036);
                    self.spawn_bubble(Vec3::new(spot.x + ox, py, spot.y + oz), pr);
                }
            }
        } else {
            self.fields.hearth_bubble_accum = 0.0;
        }

        let calm_rate = if floater_is_resting {
            0.14 + floater_attr.in_eye * 0.14 + self.fields.clarity_window * 0.20
        } else {
            0.035
        };
        self.mood.calmness = (self.mood.calmness + calm_rate * dt).clamp(0.08, 1.0);
        if floater_is_resting {
            self.mood.floater_still_time = (self.mood.floater_still_time + dt).min(120.0);
        } else {
            self.mood.floater_still_time = 0.0;
        }

        if floater_attr.dist_to_basin < self.eye.basin.eye_radius * 2.8 {
            self.eye.bubble_timer -= dt;
            if self.eye.bubble_timer <= 0.0 {
                let rate = if floater_attr.in_eye > 0.35 {
                    0.42
                } else {
                    0.95
                };
                self.eye.bubble_timer = rate + self.next_rand() * 0.45;
                let ang = self.next_rand() * core::f32::consts::TAU;
                let ring_r = self.eye.basin.eye_radius * (0.55 + self.next_rand() * 0.35);
                let bx = self.eye.basin.center.x + ang.cos() * ring_r;
                let bz = self.eye.basin.center.y + ang.sin() * ring_r;
                let by = bed_y(Vec2::new(bx, bz)) + 0.25;
                let br = self.rand_range(0.042, 0.072);
                self.spawn_bubble(Vec3::new(bx, by, bz), br);
            }
        }

        let basin_id = self.eye.basin.id();
        let already_awakened = self.eye.awakened_ids.contains(&basin_id);
        if floater_is_resting && floater_attr.in_eye > 0.55 && self.mood.calmness > 0.52 {
            let charge_rate = if already_awakened { 0.16 } else { 0.44 };
            let prev_charge = self.eye.charge;
            self.eye.charge = (self.eye.charge + charge_rate * dt).min(1.0);

            if !already_awakened && prev_charge < 1.0 && self.eye.charge >= 1.0 {
                if self.eye.awakened_ids.len() >= 24 {
                    self.eye.awakened_ids.remove(0);
                }
                self.eye.awakened_ids.push(basin_id);
                self.eye.awakening_pulse = 1.0;
                self.mood.awe = 1.0;
                events.push(PondEvent::BasinAwakened);

                self.spawn_pond_ripple(
                    self.eye.basin.center,
                    2,
                    POND_CALL_SPEED * 0.85,
                    POND_CALL_MAX_AGE * 1.10,
                    1.15,
                );

                let ring_y = bed_y(self.eye.basin.center) + 0.30;
                for k in 0..10 {
                    let a = (k as f32 / 10.0) * core::f32::consts::TAU;
                    let r = self.eye.basin.eye_radius * 0.72;
                    let bpos = Vec3::new(
                        self.eye.basin.center.x + a.cos() * r,
                        ring_y + (k as f32 * 0.14),
                        self.eye.basin.center.y + a.sin() * r,
                    );
                    self.spawn_bubble(bpos, 0.068);
                }

                for c in &mut self.shoal.creatures {
                    if c.kind == CreatureKind::Leviathan
                        && Vec2::new(c.pos.x, c.pos.z).distance(self.eye.basin.center) < 16.0
                    {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 15.0;
                        c.floater_affinity = (c.floater_affinity + 0.24).min(1.0);
                        c.pulse = 1.0;
                    }
                }
                self.behavior_dirty = true;
            }
        } else {
            self.eye.charge = (self.eye.charge - dt * 0.35).max(0.0);
        }

        // 1. Update floating food offerings.
        for i in 0..MAX_PELLETS {
            if !self.larder.pellets[i].active {
                continue;
            }
            let pxz = Vec2::new(self.larder.pellets[i].pos.x, self.larder.pellets[i].pos.z);
            let p_flow =
                attractor_flow(pxz, sim_time_sec).flow_xz + self.portal_current_flow(pxz) * 1.45;
            let thermal_lift = self.thermal_updraft_at(pxz) * 0.18;
            let pellet = &mut self.larder.pellets[i];
            pellet.age += dt;
            pellet.pulse *= (-2.8 * dt).exp();
            let desired_y = (pellet.target_depth + thermal_lift).min(-0.16);
            let buoy_acc = (desired_y - pellet.pos.y) * 9.5 - pellet.vel.y * 5.0;
            pellet.vel.y += buoy_acc * dt;
            pellet.vel.x += p_flow.x * 0.85 * dt;
            pellet.vel.z += p_flow.y * 0.85 * dt;
            pellet.vel.x *= (-2.6 * dt).exp();
            pellet.vel.z *= (-2.6 * dt).exp();
            pellet.pos += pellet.vel * dt;
            pellet.pos.y = pellet.pos.y.clamp(bed_y(pxz) + 0.25, -0.14);

            if pellet.age >= pellet.max_age {
                pellet.active = false;
            }
        }

        // 2. Update native habitats & benthic formations + react to water-skin tap waves.
        for h in &mut self.flora.habitats {
            h.age += dt;
            h.rise = (h.rise + dt * 1.65).min(1.0);
            h.pulse *= (-2.2 * dt).exp();
            h.bloom = (h.bloom - dt * 0.004).max(0.20);
            let spring_acc = -h.bob * 22.0 - h.bob_vel * 4.5;
            h.bob_vel += spring_acc * dt;
            h.bob = (h.bob + h.bob_vel * dt).clamp(-0.22, 0.08);
        }
        for p in &mut self.flora.env_props {
            p.pulse *= (-2.0 * dt).exp();
            if p.pulse < 0.003 {
                p.pulse = 0.0;
            }
        }
        let mut vigil_awaken: Vec<usize> = Vec::new();
        for (idx, r) in self.reliquary.relics.iter_mut().enumerate() {
            r.pulse *= (-1.65 * dt).exp();
            if r.pulse < 0.003 {
                r.pulse = 0.0;
            }
            let d_floater = r.pos_xz.distance(floater_xz);
            let clarity_boost = if self.fields.clarity_window > 0.05 {
                let dc = r.pos_xz.distance(self.fields.clarity_center_xz);
                ((1.0 - dc / 5.4).clamp(0.0, 1.0)) * self.fields.clarity_window
            } else {
                0.0
            };
            let hearth_boost = if self.fields.hearth_glow > 0.05 {
                let dh = r.pos_xz.distance(self.fields.hearth_center_xz);
                ((1.0 - dh / 5.0).clamp(0.0, 1.0)) * self.fields.hearth_glow * 0.92
            } else {
                0.0
            };
            let near_still = if floater_is_resting && d_floater < 3.4 {
                ((1.0 - d_floater / 3.4) * self.mood.calmness * 0.65).clamp(0.0, 0.65)
            } else {
                0.0
            };

            if r.awakened {
                r.awake_glow = (r.awake_glow + dt * 0.72).min(1.0);
                r.reveal = (r.reveal + dt * 1.1).min(1.0);
                r.stillness_charge = 1.0;
            } else {
                let target_reveal = clarity_boost.max(hearth_boost).max(near_still);
                if target_reveal > r.reveal {
                    r.reveal = (r.reveal + dt * 1.35).min(target_reveal);
                } else {
                    r.reveal = (r.reveal - dt * 0.28).max(target_reveal);
                }
                if floater_is_resting && d_floater < 2.25 && self.mood.calmness > 0.66 {
                    let prev_charge = r.stillness_charge;
                    let rate = 0.22 + self.fields.clarity_window * 0.16;
                    r.stillness_charge = (r.stillness_charge + dt * rate).min(1.0);
                    r.reveal = r.reveal.max(r.stillness_charge * 0.95);
                    if prev_charge < 1.0 && r.stillness_charge >= 1.0 {
                        vigil_awaken.push(idx);
                    }
                } else {
                    r.stillness_charge = (r.stillness_charge - dt * 0.22).max(0.0);
                }
            }
        }
        for idx in vigil_awaken {
            self.awaken_relic(idx, &mut events);
        }

        // Slow mystic pearl rising occasionally from awakened Sunken Relics.
        self.reliquary.bubble_timer -= dt;
        if self.reliquary.bubble_timer <= 0.0 {
            self.reliquary.bubble_timer = 0.85 + self.next_rand() * 0.65;
            let awake_spots: Vec<Vec2> = self
                .reliquary
                .relics
                .iter()
                .filter(|r| r.awakened && r.pos_xz.distance_squared(floater_xz) < 16.0 * 16.0)
                .map(|r| r.pos_xz)
                .collect();
            for spot in awake_spots {
                let ox = self.rand_range(-0.22, 0.22);
                let oz = self.rand_range(-0.22, 0.22);
                let by = (bed_y(spot) + 0.55).clamp(-5.5, -0.55);
                let br = self.rand_range(0.032, 0.052);
                self.spawn_bubble(Vec3::new(spot.x + ox, by, spot.y + oz), br);
            }
        }

        for &PassingWave {
            origin_xz,
            age,
            speed,
        } in passing_waves
        {
            let r_now = age * speed;
            let r_prev = ((age - dt).max(0.0)) * speed;
            for h in &mut self.flora.habitats {
                let d = h.pos_xz.distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    h.bob_vel -= 0.65;
                    h.pulse = h.pulse.max(0.70);
                }
            }
            for p in &mut self.flora.env_props {
                let d = p.pos_xz.distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    p.pulse = p.pulse.max(0.45);
                }
            }
            for r in &mut self.reliquary.relics {
                let d = r.pos_xz.distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    r.pulse = r.pulse.max(0.68);
                    r.reveal = r.reveal.max(0.55);
                }
            }
            for c in &mut self.shoal.creatures {
                let d = Vec2::new(c.pos.x, c.pos.z).distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    c.pulse = c.pulse.max(0.42);
                    c.floater_affinity = (c.floater_affinity + 0.02).min(1.0);
                }
            }
        }

        // 3. Advance pond ripples & Face-6 Deep Bell living sonar echoes.
        let mut sonar_replies: Vec<(Vec2, u8)> = Vec::new();
        for rip in &mut self.ripples.slots {
            if !rip.active {
                continue;
            }
            rip.age += dt;
            let cur_r = rip.age * rip.speed;
            let prev_r = rip.prev_radius;
            rip.prev_radius = cur_r;

            if rip.kind == 2 {
                for h in &mut self.flora.habitats {
                    if h.age < 0.25 {
                        continue;
                    }
                    let d = h.pos_xz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        h.pulse = 1.0;
                        h.bob_vel -= 0.55;
                        if rip.echo_count < 8 {
                            rip.echo_count += 1;
                            events.push(PondEvent::PondCallEcho {
                                step: rip.echo_count,
                            });
                        }
                    }
                }
                for p in &mut self.flora.env_props {
                    let d = p.pos_xz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        p.pulse = 1.0;
                    }
                }
                for r in &mut self.reliquary.relics {
                    let d = r.pos_xz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        r.pulse = 1.0;
                        r.reveal = 1.0;
                        sonar_replies.push((r.pos_xz, u8::from(r.awakened)));
                        events.push(PondEvent::RelicSonarReply {
                            attuned_rite: r.attuned_rite,
                        });
                    }
                }
                if self.drifter.active {
                    let d_drift = self.drifter.pos_xz.distance(rip.origin_xz);
                    if d_drift > prev_r && d_drift <= cur_r {
                        self.drifter.reveal = 1.0;
                    }
                }
                for m in &mut self.motes.slots {
                    if !m.active {
                        continue;
                    }
                    let d = Vec2::new(m.pos.x, m.pos.z).distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        m.pulse = 1.0;
                    }
                }
                for c in &mut self.shoal.creatures {
                    let cxz = Vec2::new(c.pos.x, c.pos.z);
                    let d = cxz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        c.pulse = 1.0;
                        c.floater_affinity = (c.floater_affinity + 0.10).min(1.0);
                        if d > 1.8 {
                            sonar_replies.push((cxz, 0));
                        }
                        if c.kind == CreatureKind::Leviathan {
                            c.mood = CreatureMood::Summoned;
                            c.mood_timer = 12.0;
                            self.behavior_dirty = true;
                        }
                        if rip.echo_count < 8 {
                            rip.echo_count += 1;
                            events.push(PondEvent::PondCallEcho {
                                step: rip.echo_count,
                            });
                        }
                    }
                }
            }

            if rip.age >= rip.max_age {
                rip.active = false;
            }
        }
        for (spot, kind) in sonar_replies.into_iter().take(5) {
            self.spawn_pond_ripple(spot, kind, 1.9, 0.95, 0.65);
        }

        // 4. Integrate creature locomotion, eating, under-surface nudges, and ambient bubbles.
        self.integrate_creatures(
            dt,
            floater_xz,
            floater_is_resting,
            sim_time_sec,
            &mut events,
        );

        // 5. Update rising bubbles.
        let mut pop_spots: Vec<Vec2> = Vec::new();
        for i in 0..MAX_BUBBLES {
            if !self.bubbles.slots[i].active {
                continue;
            }
            let bxz = Vec2::new(self.bubbles.slots[i].pos.x, self.bubbles.slots[i].pos.z);
            let b_flow =
                attractor_flow(bxz, sim_time_sec).flow_xz + self.portal_current_flow(bxz) * 1.25;
            let thermal = self.thermal_updraft_at(bxz);
            let thermal_swirl = if thermal > 0.02 {
                let rel = bxz - self.fields.hearth_center_xz;
                let r_len = rel.length();
                if r_len > 0.08 {
                    Vec2::new(-rel.y, rel.x) / r_len * (0.28 * thermal)
                } else {
                    Vec2::ZERO
                }
            } else {
                Vec2::ZERO
            };
            let b = &mut self.bubbles.slots[i];
            b.age += dt;
            let wobble = Vec2::new(
                (sim_time_sec * 3.4 + b.wobble_seed * 11.0).sin(),
                (sim_time_sec * 2.9 + b.wobble_seed * 7.3).cos(),
            ) * 0.14;
            if b.pos.y < -0.06 {
                b.pos.y += b.rise_speed * (1.0 + thermal * 0.38) * dt;
                b.pos.x += (wobble.x + b_flow.x * 0.55 + thermal_swirl.x) * dt;
                b.pos.z += (wobble.y + b_flow.y * 0.55 + thermal_swirl.y) * dt;
            } else {
                b.pos.y = -0.055;
                b.glass_cling += dt;
                if b.glass_cling > 0.16 {
                    b.active = false;
                    pop_spots.push(Vec2::new(b.pos.x, b.pos.z));
                }
            }
        }
        for spot in pop_spots {
            self.spawn_pond_ripple(spot, 0, 1.35, 0.55, 0.28);
        }

        // 6. Advance suspended 3D underwater motes (silt specks, pollen petals, luminous bio-spores).
        self.step_motes(dt, floater_xz, sim_time_sec);

        // 7. Advance the unseen abyssal Deep Drifter gliding slowly across the deep lakebed.
        self.step_deep_drifter(dt, floater_xz, floater_is_resting, &mut events);

        (self, events)
    }
}
