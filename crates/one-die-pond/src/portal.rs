//! Portal rules: what each die impact and settled face transmits beneath the water-skin.

use glam::{Vec2, Vec3};
use one_die_terrain::{attractor_flow, bed_y, depth_norm};

use crate::entities::{
    CreatureKind, CreatureMood, FoodPellet, MoteKind, MAX_CURIOUS_VISITORS, MAX_PELLETS,
    POND_CALL_MAX_AGE, POND_CALL_SPEED, RAIN_DURATION,
};
use crate::events::WorldEvent;
use crate::state::WorldState;

impl WorldState {
    /// Called whenever the die bounces onto the water-skin; vibrates the pond underneath!
    #[expect(
        clippy::too_many_lines,
        reason = "dispatches water-skin impact impulses across ripples, flora, props, relics, motes, and startled creatures"
    )]
    pub fn on_die_impact(&mut self, impact_pos: Vec3, intensity: f32) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let hit_xz = Vec2::new(impact_pos.x, impact_pos.z);

        if intensity > 0.20 {
            self.die_still_time = 0.0;
        }

        if intensity > 0.24 {
            self.spawn_pond_ripple(hit_xz, 0, 2.3 + intensity * 1.1, 1.1, intensity * 0.72);
            if intensity > 0.45 {
                let r = self.rand_range(0.04, 0.065);
                self.spawn_bubble(Vec3::new(hit_xz.x, -0.35, hit_xz.y), r);
            }
        }

        for h in &mut self.habitats {
            let d = h.pos_xz.distance(hit_xz);
            if d < 3.2 {
                let falloff = 1.0 - d / 3.2;
                h.bob_vel -= falloff * intensity * 0.95;
                h.pulse = h.pulse.max(falloff * intensity * 0.65);
            }
        }
        for p in &mut self.env_props {
            let d = p.pos_xz.distance(hit_xz);
            if d < 3.4 {
                let falloff = 1.0 - d / 3.4;
                p.pulse = p.pulse.max(falloff * intensity * 0.50);
            }
        }
        for r in &mut self.relics {
            let d = r.pos_xz.distance(hit_xz);
            if d < 4.2 {
                let falloff = 1.0 - d / 4.2;
                r.pulse = r.pulse.max(falloff * intensity * 0.62);
                r.reveal = r.reveal.max(falloff * intensity * 0.48);
            }
        }
        // Gently swirl nearby suspended silt & pollen motes outward/upward like a pebble splash.
        if intensity > 0.16 {
            for m in &mut self.motes {
                if !m.active {
                    continue;
                }
                let mxz = Vec2::new(m.pos.x, m.pos.z);
                let delta = mxz - hit_xz;
                let dist = delta.length();
                if dist < 3.6 {
                    let falloff = (1.0 - dist / 3.6) * intensity;
                    let away = if dist > 1e-3 { delta / dist } else { Vec2::X };
                    let swirl = Vec2::new(-away.y, away.x) * 0.45;
                    let kick = (away * 0.78 + swirl) * (falloff * 0.95);
                    m.vel.x += kick.x;
                    m.vel.z += kick.y;
                    m.vel.y += falloff * 0.24;
                    m.pulse = m.pulse.max(falloff * 0.72);
                }
            }
        }

        let mut startled = 0u8;
        if intensity > 0.30 {
            for c in &mut self.creatures {
                if c.mood == CreatureMood::Feeding || c.mood == CreatureMood::Summoned {
                    continue;
                }
                let c_xz = Vec2::new(c.pos.x, c.pos.z);
                let delta = c_xz - hit_xz;
                let dist = delta.length();
                let startle_r = if c.kind == CreatureKind::Leviathan {
                    0.95
                } else {
                    1.65
                };
                if c.startle_cooldown <= 0.0 && dist < startle_r {
                    let away = if dist > 1e-3 { delta / dist } else { Vec2::X };
                    let burst = match c.kind {
                        CreatureKind::Minnow => 2.5,
                        CreatureKind::Koi => 1.8,
                        CreatureKind::Lantern => 1.45,
                        CreatureKind::Turtle => 0.85,
                        CreatureKind::Leviathan => 0.75,
                    };
                    c.vel.x += away.x * burst * intensity;
                    c.vel.z += away.y * burst * intensity;
                    c.vel.y -= 0.45 * intensity;
                    c.mood = CreatureMood::Startled;
                    c.mood_timer = 0.36;
                    c.startle_cooldown = 0.85;
                    c.die_affinity = (c.die_affinity - 0.08 * intensity).max(0.15);
                    c.curiosity_cooldown = c.curiosity_cooldown.max(4.5 + c.wander_seed * 3.0);
                    c.curiosity_elapsed = 0.0;
                    startled = startled.saturating_add(1);
                } else if c.mood == CreatureMood::Curious
                    && c.kind != CreatureKind::Minnow
                    && dist < 3.6
                {
                    // Cautious slower species pull back when the die bounces nearby.
                    c.mood = CreatureMood::Cruise;
                    c.mood_timer = 0.0;
                    c.curiosity_elapsed = 0.0;
                    c.curiosity_cooldown = c.curiosity_cooldown.max(3.5 + c.wander_seed * 2.5);
                    self.behavior_dirty = true;
                }
            }
        }

        if startled > 0 {
            self.behavior_dirty = true;
            if self.startle_audio_cooldown <= 0.0 {
                self.startle_audio_cooldown = 0.45;
                events.push(WorldEvent::CreatureStartled { count: startled });
            }
        }

        events
    }

    /// Invoked whenever the die finishes rolling and settles flat on `face` (`1..=6`).
    #[expect(
        clippy::too_many_lines,
        reason = "6-face portal settlement dispatcher spanning opposite-face resonance axes"
    )]
    pub fn on_die_settled(
        &mut self,
        face: u8,
        die_pos: Vec3,
        yaw: f32,
        travel_dir: Vec2,
        sim_time_sec: f32,
    ) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let pos_xz = Vec2::new(die_pos.x, die_pos.z);
        let prev_face = self.last_settled_face;
        self.last_settled_face = face;
        self.total_creations += 1;
        self.behavior_dirty = true;

        let opposite_axis: Option<u8> = if prev_face != 0 && prev_face + face == 7 {
            let low = prev_face.min(face);
            Some(low)
        } else {
            None
        };
        if let Some(axis) = opposite_axis {
            self.resonance_pulse = 1.0;
            events.push(WorldEvent::PortalResonance { axis });
        }

        let local_depth = depth_norm(pos_xz);

        let effect_count: u8 = match face {
            1 => {
                self.drop_food_cluster(pos_xz, 7, yaw, local_depth);
                self.spawn_pond_ripple(pos_xz, 1, 3.2, 2.0, 1.0);
                if opposite_axis == Some(1) {
                    self.spawn_pond_ripple(pos_xz, 1, 4.4, 2.4, 1.05);
                }
                self.feeding_excitement = 1.0;
                self.camera_awe = (self.camera_awe + 0.34).min(1.0);
                for _ in 0..5 {
                    let ox = self.rand_range(-0.45, 0.45);
                    let oz = self.rand_range(-0.45, 0.45);
                    let r = self.rand_range(0.045, 0.075);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, -0.45, pos_xz.y + oz), r);
                }
                let wake_r = if opposite_axis == Some(1) { 14.5 } else { 10.5 };
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < wake_r {
                        c.die_affinity = (c.die_affinity + 0.10).min(1.0);
                        c.pulse = c.pulse.max(0.65);
                        if c.mood == CreatureMood::Startled || c.mood == CreatureMood::Sheltering {
                            c.mood = CreatureMood::Cruise;
                            c.mood_timer = 0.0;
                        }
                    }
                }
                7
            }

            2 => {
                let diag = yaw + std::f32::consts::FRAC_PI_4;
                let diag_dir = Vec2::new(diag.cos(), -diag.sin());
                let stream_dir = if travel_dir.length_squared() > 0.04 {
                    (diag_dir * 0.62 + travel_dir.normalize() * 0.38).normalize_or(diag_dir)
                } else {
                    diag_dir
                };
                self.current_center_xz = pos_xz;
                self.current_dir = stream_dir;
                self.current_strength = if opposite_axis == Some(2) { 1.15 } else { 1.0 };

                for side in [-1.0_f32, 1.0] {
                    let off = diag_dir * (side * 0.42);
                    self.spawn_pond_ripple(pos_xz + off, 0, 2.9, 1.75, 0.92);
                }
                for i in 0..6 {
                    let a = diag + (i as f32) * (std::f32::consts::TAU / 6.0);
                    let r_off = 0.35 + (i as f32) * 0.08;
                    let r = self.rand_range(0.038, 0.068);
                    self.spawn_bubble(
                        Vec3::new(
                            pos_xz.x + a.cos() * r_off,
                            -0.68,
                            pos_xz.y - a.sin() * r_off,
                        ),
                        r,
                    );
                }
                let mut stirred = 0u8;
                for h in &mut self.habitats {
                    let d = h.pos_xz.distance(pos_xz);
                    if d < 6.5 {
                        h.bob_vel -= (1.0 - d / 6.5) * 0.72;
                        h.pulse = h.pulse.max(0.55);
                    }
                }
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < 13.0 {
                        let boost = (1.0 - d / 13.0) * 1.15;
                        c.vel.x += stream_dir.x * boost;
                        c.vel.z += stream_dir.y * boost;
                        c.pulse = c.pulse.max(0.45);
                        if d > 3.2 && c.mood == CreatureMood::Cruise {
                            c.die_affinity = (c.die_affinity + 0.04).min(1.0);
                        }
                        stirred = stirred.saturating_add(1);
                    }
                }
                stirred.max(2)
            }

            3 => {
                self.rain_center_xz = pos_xz;
                self.rain_timer = RAIN_DURATION;
                self.rain_drop_accum = 0.0;
                let diag = yaw + std::f32::consts::FRAC_PI_4;
                let diag_dir = Vec2::new(diag.cos(), -diag.sin());
                for step in [-1.0_f32, 0.0, 1.0] {
                    let drop_xz = pos_xz + diag_dir * (step * 0.62);
                    self.spawn_pond_ripple(drop_xz, 0, 2.5, 1.05, 0.78);
                    let r = self.rand_range(0.035, 0.055);
                    self.spawn_bubble(Vec3::new(drop_xz.x, -0.32, drop_xz.y), r);
                }

                let mut reacted = 0u8;
                for c in &mut self.creatures {
                    let cxz = Vec2::new(c.pos.x, c.pos.z);
                    let d = cxz.distance(pos_xz);
                    if c.mood == CreatureMood::Feeding || c.mood == CreatureMood::Summoned {
                        continue;
                    }
                    if c.kind == CreatureKind::Minnow && d < 11.0 {
                        c.mood = CreatureMood::Playful;
                        c.mood_timer = RAIN_DURATION + 0.8;
                        c.pulse = c.pulse.max(0.70);
                        reacted = reacted.saturating_add(1);
                    } else if (c.kind == CreatureKind::Koi || c.kind == CreatureKind::Turtle)
                        && d < 9.5
                    {
                        let has_shelter = self
                            .habitats
                            .iter()
                            .any(|h| h.has_lily_pad && h.pos_xz.distance(cxz) < 8.5);
                        if has_shelter {
                            c.mood = CreatureMood::Sheltering;
                            c.mood_timer = RAIN_DURATION + 1.0;
                            c.pulse = c.pulse.max(0.45);
                            reacted = reacted.saturating_add(1);
                        }
                    }
                }
                reacted.max(3)
            }

            4 => {
                self.hearth_center_xz = pos_xz;
                self.hearth_glow = 1.0;
                self.hearth_bubble_accum = 0.0;
                self.rain_timer *= 0.25;
                self.spawn_pond_ripple(pos_xz, 1, 2.5, 1.95, 0.82);

                // Warm existing native flora inside the lantern pool (never spawning new plants)
                // and spark initial photosynthetic oxygen pearling along their fronds.
                let bloom_boost = if opposite_axis == Some(3) { 0.65 } else { 0.42 };
                let mut warmed = 0u8;
                let mut pearling_spots: Vec<Vec2> = Vec::new();
                for h in &mut self.habitats {
                    let d = h.pos_xz.distance(pos_xz);
                    if d < 7.8 {
                        h.bloom = (h.bloom + bloom_boost).min(1.0);
                        h.pulse = 1.0;
                        h.bob_vel += 0.35;
                        pearling_spots.push(h.pos_xz);
                        warmed = warmed.saturating_add(1);
                    }
                }
                for p in &mut self.env_props {
                    let d = p.pos_xz.distance(pos_xz);
                    if d < 7.2 {
                        p.pulse = p.pulse.max((1.0 - d / 7.2) * 0.85);
                    }
                }
                for m in &mut self.motes {
                    if !m.active {
                        continue;
                    }
                    let d = Vec2::new(m.pos.x, m.pos.z).distance(pos_xz);
                    if d < 4.5 {
                        m.pulse = m.pulse.max((1.0 - d / 4.5) * 0.90);
                        m.vel.y += 0.16 * (1.0 - d / 4.5);
                    }
                }
                for spot in pearling_spots {
                    let pearl_y = (bed_y(spot) * 0.45).clamp(-1.60, -0.42);
                    for _ in 0..2 {
                        let ox = self.rand_range(-0.32, 0.32);
                        let oz = self.rand_range(-0.32, 0.32);
                        let r = self.rand_range(0.026, 0.044);
                        self.spawn_bubble(Vec3::new(spot.x + ox, pearl_y, spot.y + oz), r);
                    }
                }

                // Immediate rising thermal plume from the warmed bed / midwater beneath the portal,
                // giving tactile warmth even over bare shoals, steep drop-offs, and murky troughs.
                let plume_base_y = (bed_y(pos_xz) + 0.32).clamp(-3.10, -0.58);
                let plume_count = if opposite_axis == Some(3) { 6 } else { 4 };
                for i in 0..plume_count {
                    let a = yaw + (i as f32) * (std::f32::consts::TAU / plume_count as f32);
                    let rad = 0.24 + (i as f32) * 0.14;
                    let y = self.rand_range(plume_base_y, -0.45);
                    let r = self.rand_range(0.028, 0.048);
                    self.spawn_bubble(
                        Vec3::new(pos_xz.x + a.cos() * rad, y, pos_xz.y - a.sin() * rad),
                        r,
                    );
                }

                // Shallow swimmers gather to bask in the warm updraft, while deep Lantern fish are
                // drawn upward out of murky shelves toward the matching warm lantern cone.
                let lantern_reach = if opposite_axis == Some(3) { 16.0 } else { 13.5 };
                for c in &mut self.creatures {
                    if c.mood == CreatureMood::Feeding || c.mood == CreatureMood::Summoned {
                        continue;
                    }
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if c.kind == CreatureKind::Lantern && d < lantern_reach {
                        c.mood = CreatureMood::Basking;
                        c.mood_timer = if opposite_axis == Some(3) { 8.4 } else { 6.6 };
                        c.die_affinity = (c.die_affinity + 0.12).min(1.0);
                        c.pulse = 1.0;
                        warmed = warmed.saturating_add(1);
                    } else if c.kind == CreatureKind::Leviathan && d < 10.5 {
                        c.die_affinity = (c.die_affinity + 0.05).min(1.0);
                        c.pulse = c.pulse.max(0.60);
                    } else if d < 8.5 {
                        c.mood = CreatureMood::Basking;
                        c.mood_timer = if opposite_axis == Some(3) { 7.5 } else { 5.8 };
                        c.die_affinity = (c.die_affinity + 0.07).min(1.0);
                        c.pulse = c.pulse.max(0.72);
                        warmed = warmed.saturating_add(1);
                    }
                }
                let awe_boost = if opposite_axis == Some(3) { 0.35 } else { 0.16 };
                self.camera_awe = (self.camera_awe + awe_boost).min(1.0);
                warmed.max(1)
            }

            5 => {
                self.clarity_center_xz = pos_xz;
                self.clarity_window = 1.0;
                self.calmness = (self.calmness + 0.55).min(1.0);
                self.camera_awe =
                    (self.camera_awe + if opposite_axis == Some(2) { 0.52 } else { 0.30 }).min(1.0);
                self.spawn_pond_ripple(pos_xz, 0, 2.2, 2.1, 0.75);

                let attr = attractor_flow(pos_xz, sim_time_sec);
                if attr.in_eye > 0.45 {
                    self.basin_eye_charge = (self.basin_eye_charge + 0.36).min(0.96);
                }

                for i in 0..5 {
                    let a = yaw + (i as f32) * (std::f32::consts::TAU / 5.0);
                    let r = self.rand_range(0.042, 0.066);
                    self.spawn_bubble(
                        Vec3::new(pos_xz.x + a.cos() * 0.55, -0.78, pos_xz.y - a.sin() * 0.55),
                        r,
                    );
                }

                let mut revealed = 0u8;
                let mut candidates: Vec<(usize, f32)> = Vec::new();
                let mut existing_curious = 0usize;
                for (idx, c) in self.creatures.iter_mut().enumerate() {
                    if c.mood == CreatureMood::Curious {
                        existing_curious += 1;
                    }
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < 10.5 && c.mood != CreatureMood::Feeding {
                        c.die_affinity = (c.die_affinity + 0.06).min(1.0);
                        c.pulse = c.pulse.max(0.55);
                        c.curiosity_cooldown *= 0.45;
                        if c.mood == CreatureMood::Cruise || c.mood == CreatureMood::Startled {
                            candidates.push((idx, d));
                        }
                        revealed = revealed.saturating_add(1);
                    }
                }
                // Invite only the closest few observers into Curious so Mirror Window opens a
                // calm window onto the pond instead of pulling a crowd under the die.
                candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
                let slots = MAX_CURIOUS_VISITORS.saturating_sub(existing_curious);
                for (idx, _) in candidates.into_iter().take(slots) {
                    let c = &mut self.creatures[idx];
                    c.mood = CreatureMood::Curious;
                    c.mood_timer = c.curious_visit_duration();
                    c.curiosity_elapsed = 0.0;
                }
                revealed.max(1)
            }

            6 => {
                self.spawn_pond_ripple(pos_xz, 2, POND_CALL_SPEED, POND_CALL_MAX_AGE, 1.25);
                self.camera_awe = 1.0;

                let deep_y = (bed_y(pos_xz) + 0.65).clamp(-5.8, -1.65);
                for _ in 0..7 {
                    let ox = self.rand_range(-0.65, 0.65);
                    let oz = self.rand_range(-0.65, 0.65);
                    let y = self.rand_range(deep_y, -0.75);
                    let r = self.rand_range(0.052, 0.088);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, y, pos_xz.y + oz), r);
                }

                let summon_r = if opposite_axis == Some(1) { 26.0 } else { 20.0 };
                let mut summoned = 0u8;
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if c.kind == CreatureKind::Leviathan && d < summon_r {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 12.0;
                        c.die_affinity = (c.die_affinity + 0.18).min(1.0);
                        c.pulse = 1.0;
                        summoned = summoned.saturating_add(1);
                    } else if (c.kind == CreatureKind::Turtle || c.kind == CreatureKind::Lantern)
                        && d < 14.5
                        && c.mood != CreatureMood::Feeding
                    {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 7.5;
                        c.die_affinity = (c.die_affinity + 0.11).min(1.0);
                        c.pulse = 1.0;
                        summoned = summoned.saturating_add(1);
                    }
                }
                summoned.max(1)
            }

            _ => 0,
        };

        // Illuminate nearby Sunken Relics & any passing Deep Drifter under Hearth (4), Mirror Window (5), or Deep Bell (6).
        if matches!(face, 4..=6) {
            let reveal_r = if face == 6 { 12.0 } else { 8.5 };
            for r in &mut self.relics {
                let d = r.pos_xz.distance(pos_xz);
                if d < reveal_r {
                    let w = (1.0 - d / reveal_r).clamp(0.25, 1.0);
                    r.reveal = r.reveal.max(w);
                    r.pulse = r.pulse.max(w * 0.85);
                }
            }
            if self.drifter.active && self.drifter.pos_xz.distance(pos_xz) < 11.5 {
                self.drifter.reveal = self.drifter.reveal.max(0.95);
            }
        }

        // Check whether settling on a relic's attuned face (or opposite-face harmony) awakens a dormant relic.
        let mut to_awaken: Vec<usize> = Vec::new();
        for (idx, r) in self.relics.iter().enumerate() {
            if r.awakened {
                continue;
            }
            let d = r.pos_xz.distance(pos_xz);
            let face_match = face == r.attuned_face && d < 3.85;
            let harmony_match = opposite_axis.is_some() && d < 3.35;
            if face_match || harmony_match {
                to_awaken.push(idx);
            }
        }
        for idx in to_awaken {
            self.awaken_relic(idx, &mut events);
        }

        events.push(WorldEvent::FaceSettled { face, effect_count });
        events
    }

    pub(crate) fn awaken_relic(&mut self, idx: usize, events: &mut Vec<WorldEvent>) {
        let Some(relic) = self.relics.get_mut(idx) else {
            return;
        };
        if relic.awakened {
            return;
        }
        relic.awakened = true;
        relic.awake_glow = 0.35;
        relic.pulse = 1.0;
        relic.reveal = 1.0;
        relic.stillness_charge = 1.0;
        let relic_id = relic.id;
        let spot = relic.pos_xz;

        if !self.awakened_relics.contains(&relic_id) {
            if self.awakened_relics.len() >= 48 {
                self.awakened_relics.remove(0);
            }
            self.awakened_relics.push(relic_id);
        }
        self.awakened_relic_count = self.awakened_relic_count.saturating_add(1);
        self.mystery_resonance = (self.mystery_resonance + 0.34).min(1.0);
        self.camera_awe = (self.camera_awe + 0.68).min(1.0);
        self.resonance_pulse = self.resonance_pulse.max(0.85);
        self.behavior_dirty = true;

        events.push(WorldEvent::RelicAwakened {
            total_awakened: self.awakened_relic_count,
        });

        // Grand mystic double-plate wave radiating out from the awakened monument.
        self.spawn_pond_ripple(
            spot,
            2,
            POND_CALL_SPEED * 0.72,
            POND_CALL_MAX_AGE * 0.95,
            1.05,
        );

        // Helical column of fine air pearls ascending from the awakened relic.
        let base_y = (bed_y(spot) + 0.35).clamp(-5.8, -0.75);
        for k in 0..8u32 {
            let a = (k as f32 / 8.0) * std::f32::consts::TAU;
            let rad = 0.25 + (k as f32) * 0.045;
            let y = (base_y + (k as f32) * 0.16).min(-0.26);
            let r = self.rand_range(0.036, 0.062);
            self.spawn_bubble(
                Vec3::new(spot.x + a.cos() * rad, y, spot.y - a.sin() * rad),
                r,
            );
        }

        // Convert nearby drifting motes into rising luminous bio-spores.
        for m in &mut self.motes {
            if !m.active {
                continue;
            }
            let d = Vec2::new(m.pos.x, m.pos.z).distance(spot);
            if d < 4.5 {
                m.kind = MoteKind::BioSpore;
                m.pulse = 1.0;
                m.vel.y += 0.22 * (1.0 - d / 4.5);
            }
        }

        // Nearby Lantern fish, Koi, and Turtles sense the awakening and pulse in calm reverence.
        for c in &mut self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(spot);
            if d < 12.0 {
                c.pulse = 1.0;
                c.die_affinity = (c.die_affinity + 0.10).min(1.0);
            }
        }
    }

    pub(crate) fn drop_food_cluster(
        &mut self,
        center_xz: Vec2,
        count: usize,
        yaw: f32,
        local_depth: f32,
    ) {
        for i in 0..count {
            let slot = self.alloc_pellet_slot();
            let ang = yaw
                + (i as f32) * (std::f32::consts::TAU / count.max(1) as f32)
                + self.rand_range(-0.28, 0.28);
            let spread = if i == 0 {
                self.rand_range(0.05, 0.18)
            } else {
                self.rand_range(0.28, 0.88)
            };
            let dir = Vec2::new(ang.cos(), -ang.sin());
            let sink_deep = local_depth > 0.26 && i % 3 == 0;
            let target_depth = if sink_deep {
                self.rand_range(-2.35, -1.10)
            } else {
                self.rand_range(-0.38, -0.22)
            };
            let spin_seed = self.next_rand();
            let out_spd = self.rand_range(0.55, 1.35);

            self.pellets[slot] = FoodPellet {
                pos: Vec3::new(
                    center_xz.x + dir.x * (spread * 0.45),
                    -0.16,
                    center_xz.y + dir.y * (spread * 0.45),
                ),
                vel: Vec3::new(dir.x * out_spd, -1.15, dir.y * out_spd),
                target_depth,
                age: 0.0,
                max_age: 28.0,
                pulse: 1.0,
                spin_seed,
                active: true,
            };
        }
    }

    pub(crate) fn alloc_pellet_slot(&mut self) -> usize {
        for i in 0..MAX_PELLETS {
            let idx = (self.pellet_cursor + i) % MAX_PELLETS;
            if !self.pellets[idx].active {
                self.pellet_cursor = (idx + 1) % MAX_PELLETS;
                return idx;
            }
        }
        let idx = self.pellet_cursor;
        self.pellet_cursor = (idx + 1) % MAX_PELLETS;
        idx
    }
}
