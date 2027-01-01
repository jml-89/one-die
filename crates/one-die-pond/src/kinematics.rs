//! `60 Hz` continuous pass: portal fields, timers, habitats, ripples, bubbles.

use alloc::vec::Vec;
use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{attractor_flow, bed_y};

use crate::drifter;
use crate::entities::{POND_CALL_MAX_AGE, POND_CALL_SPEED};
use crate::events::PondEvent;
use crate::rite::{Floater, PassingWave};
use crate::state::PondState;
use crate::waters::{BubbleSeed, RippleSeed, Sweep};

impl PondState {
    /// **60 Hz Pond Kinematics & Timers Pass:**
    /// Advances each part of the pond in turn and carries what one part produces to the parts
    /// it concerns: rite fields and their rain and pearls, the Quiet Eye's vigil, food, flora,
    /// relics, ripples and call waves, creature locomotion, bubbles, motes and the Deep Drifter.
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
        self.eye = self.eye.watching(floater_attr.basin);

        self.mood = self.mood.fade(dt);
        self.eye = self.eye.fade(dt);
        self.fields = self.fields.fade(dt);

        // Face-3 Ink Rain: each droplet rings the skin, releases a bubble and dips the pads.
        let (fields, drops) = self.fields.rain_tick(dt);
        self.fields = fields;
        for _ in 0..drops {
            let ang = self.rng.range(0.0, core::f32::consts::TAU);
            let rad = self.rng.range(0.45, 3.6);
            let drop_xz = self.fields.rain_center_xz + Vec2::new(ang.cos(), -ang.sin()) * rad;
            self.ripples
                .spawn(RippleSeed::new(drop_xz, 0, 2.15, 0.78, 0.56));
            let br = self.rng.range(0.030, 0.048);
            self.bubbles.spawn(
                &mut self.rng,
                BubbleSeed::new(Vec3::new(drop_xz.x, -0.24, drop_xz.y), br),
            );
            self.flora = self.flora.rained_on(drop_xz);
            let pitch_norm = self.rng.next_f32();
            events.push(PondEvent::RainDrop { pitch_norm });
        }

        // Face-4 Warm Lantern Hearth: a sustained thermal plume, and oxygen pearling on the
        // flora already standing in its light.
        let (fields, pearls) = self.fields.hearth_tick(dt);
        self.fields = fields;
        for _ in 0..pearls {
            // Fine thermal bubble rising from the warmed bed / midwater beneath the lantern cone.
            let ang = self.rng.range(0.0, core::f32::consts::TAU);
            let rad = self.rng.range(0.18, 2.05);
            let thermal_xz = self.fields.hearth_center_xz + Vec2::new(ang.cos(), -ang.sin()) * rad;
            let bed = bed_y(thermal_xz);
            let start_y = self.rng.range((bed + 0.30).clamp(-3.20, -0.60), -0.46);
            let tr = self.rng.range(0.024, 0.042);
            self.bubbles.spawn(
                &mut self.rng,
                BubbleSeed::new(Vec3::new(thermal_xz.x, start_y, thermal_xz.y), tr),
            );

            // Existing native flora within the lantern cone pearls slow oxygen bead-chains.
            let nearby_flora = self.flora.spots_within(self.fields.hearth_center_xz, 4.8);
            if !nearby_flora.is_empty() {
                let _ = self.rng.next_f32();
                let pick =
                    u16::try_from(self.rng.state >> 48).map_or(0, usize::from) % nearby_flora.len();
                let spot = nearby_flora[pick];
                let ox = self.rng.range(-0.28, 0.28);
                let oz = self.rng.range(-0.28, 0.28);
                let py = (bed_y(spot) * 0.48).clamp(-1.45, -0.38);
                let pr = self.rng.range(0.022, 0.036);
                self.bubbles.spawn(
                    &mut self.rng,
                    BubbleSeed::new(Vec3::new(spot.x + ox, py, spot.y + oz), pr),
                );
            }
        }

        self.mood = self.mood.settle(
            dt,
            floater_is_resting,
            floater_attr.in_eye,
            self.fields.clarity_window,
        );

        // The Quiet Eye: its rim bubbles while the floater is near, and a calm vigil inside it
        // awakens the basin.
        let (eye, rng, rim_bubble) = self.eye.rim_bubble(
            self.rng,
            dt,
            floater_attr.dist_to_basin,
            floater_attr.in_eye,
        );
        self.eye = eye;
        self.rng = rng;
        if let Some(seed) = rim_bubble {
            self.bubbles.spawn(&mut self.rng, seed);
        }

        let (eye, basin_awakened) = self.eye.keep_vigil(
            dt,
            floater_is_resting,
            floater_attr.in_eye,
            self.mood.calmness,
        );
        self.eye = eye;
        if basin_awakened {
            let basin = self.eye.basin;
            self.mood.awe = 1.0;
            events.push(PondEvent::BasinAwakened);

            self.ripples.spawn(RippleSeed::new(
                basin.center,
                2,
                POND_CALL_SPEED * 0.85,
                POND_CALL_MAX_AGE * 1.10,
                1.15,
            ));

            let ring_y = bed_y(basin.center) + 0.30;
            for k in 0..10 {
                let a = (k as f32 / 10.0) * core::f32::consts::TAU;
                let r = basin.eye_radius * 0.72;
                let bpos = Vec3::new(
                    basin.center.x + a.cos() * r,
                    ring_y + (k as f32 * 0.14),
                    basin.center.y + a.sin() * r,
                );
                self.bubbles
                    .spawn(&mut self.rng, BubbleSeed::new(bpos, 0.068));
            }

            self.shoal = self.shoal.stirred_by_basin(basin.center);
            self.behavior_dirty = true;
        }

        // Food drifts, flora sways, and relics keep their vigil.
        let fields = self.fields;
        self.larder = self.larder.drift(dt, sim_time_sec, |xz| fields.stir_at(xz));
        self.flora = self.flora.grow(dt);
        let (reliquary, vigil_awaken) = self.reliquary.keep_vigil(
            dt,
            floater_xz,
            floater_is_resting,
            self.mood.calmness,
            self.fields.glow(),
        );
        self.reliquary = reliquary;
        for idx in vigil_awaken {
            let (pond, awakened) = self.with_relic_awakened(idx);
            self = pond;
            events.extend(awakened);
        }

        // Slow mystic pearl rising occasionally from awakened Sunken Relics.
        let (reliquary, rng, awake_spots) = self.reliquary.pearl_tick(self.rng, dt, floater_xz);
        self.reliquary = reliquary;
        self.rng = rng;
        for spot in awake_spots {
            let ox = self.rng.range(-0.22, 0.22);
            let oz = self.rng.range(-0.22, 0.22);
            let by = (bed_y(spot) + 0.55).clamp(-5.5, -0.55);
            let br = self.rng.range(0.032, 0.052);
            self.bubbles.spawn(
                &mut self.rng,
                BubbleSeed::new(Vec3::new(spot.x + ox, by, spot.y + oz), br),
            );
        }

        // Waves crossing the water-skin overhead stir whatever their crest passes over.
        for &PassingWave {
            origin_xz,
            age,
            speed,
        } in passing_waves
        {
            let r_now = age * speed;
            let r_prev = ((age - dt).max(0.0)) * speed;
            let sweep = Sweep {
                origin_xz,
                from_radius: r_prev,
                to_radius: r_now,
            };
            self.flora = self.flora.swept_by_wave(sweep);
            self.reliquary = self.reliquary.swept_by_wave(sweep);
            self.shoal = self.shoal.swept_by_wave(sweep);
        }

        // Ripples spread; a Face-6 Deep Bell call wave is answered by everything it passes.
        let (ripples, fronts) = self.ripples.spread(dt);
        self.ripples = ripples;
        let mut sonar_replies: Vec<(Vec2, u8)> = Vec::new();
        for front in fronts {
            if front.kind != 2 {
                continue;
            }
            let (flora, rang) = self.flora.rung_by_call(front.sweep);
            self.flora = flora;
            for _ in 0..rang {
                let (ripples, echo) = self.ripples.echoed(front.slot);
                self.ripples = ripples;
                events.extend(echo.map(|step| PondEvent::PondCallEcho { step }));
            }

            let (reliquary, replies) = self.reliquary.rung_by_call(front.sweep);
            self.reliquary = reliquary;
            for reply in replies {
                sonar_replies.push((reply.pos_xz, u8::from(reply.awakened)));
                events.push(PondEvent::RelicSonarReply {
                    attuned_rite: reply.attuned_rite,
                });
            }

            self.drifter = drifter::rung_by_call(self.drifter, front.sweep);
            self.motes = self.motes.rung_by_call(front.sweep);

            let (shoal, answer) = self.shoal.rung_by_call(front.sweep);
            self.shoal = shoal;
            sonar_replies.extend(answer.echo_spots.iter().map(|&spot| (spot, 0)));
            if answer.leviathan_summoned {
                self.behavior_dirty = true;
            }
            for _ in 0..answer.touched {
                let (ripples, echo) = self.ripples.echoed(front.slot);
                self.ripples = ripples;
                events.extend(echo.map(|step| PondEvent::PondCallEcho { step }));
            }
        }
        for (spot, kind) in sonar_replies.into_iter().take(5) {
            self.ripples
                .spawn(RippleSeed::new(spot, kind, 1.9, 0.95, 0.65));
        }

        // Creatures swim, eat, brush the underside of the floater and stir the pads.
        let (shoal, swim) = self.shoal.swim(
            dt,
            floater_xz,
            floater_is_resting,
            sim_time_sec,
            &self.larder.pellets,
            &self.flora.habitats,
        );
        self.shoal = shoal;
        self.larder = self.larder.without(&swim.eaten);
        self.flora = self.flora.brushed(&swim.brushed_pads, dt);
        if swim.refresh {
            self.behavior_dirty = true;
        }
        events.extend(swim.events);
        for nudge in swim.nudges {
            self.nudge = self.nudge.pushed(nudge.off_dir, nudge.strength);
            events.push(PondEvent::UnderSurfaceNudge {
                is_leviathan: nudge.is_leviathan,
            });
        }
        for seed in swim.bubbles {
            self.bubbles.spawn(&mut self.rng, seed);
        }
        for seed in swim.ripples {
            self.ripples.spawn(seed);
        }

        // Bubbles rise and burst against the underside of the water-skin.
        let fields = self.fields;
        let (bubbles, pop_spots) = self.bubbles.rise(dt, sim_time_sec, |xz| fields.stir_at(xz));
        self.bubbles = bubbles;
        for spot in pop_spots {
            self.ripples
                .spawn(RippleSeed::new(spot, 0, 1.35, 0.55, 0.28));
        }

        // Suspended motes drift on whatever moves the water.
        let reliquary = &self.reliquary;
        let (motes, rng) = self.motes.drift(
            self.rng,
            dt,
            floater_xz,
            sim_time_sec,
            self.mood.calmness,
            |xz| fields.stir_at(xz),
            |xz| reliquary.awake_within(xz, 3.6),
        );
        self.motes = motes;
        self.rng = rng;

        // The unseen Deep Drifter glides across the deep bed.
        let (drifter, rng, announced) = drifter::glide(
            self.drifter,
            self.rng,
            dt,
            floater_xz,
            floater_is_resting,
            self.mood.calmness,
            self.mood.mystery_resonance,
            self.fields.glow(),
        );
        self.drifter = drifter;
        self.rng = rng;
        if announced {
            self.mood = self.mood.awed(0.22).deepened(0.08);
            events.push(PondEvent::DeepPresence);
        }

        (self, events)
    }
}
