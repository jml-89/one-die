//! What reaches the pond from above: a surface impact, and each performed rite, carried to
//! every part of the pond it concerns.

use alloc::vec::Vec;
use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{attractor_flow, bed_y, depth_norm};

use crate::drifter;
use crate::entities::{POND_CALL_MAX_AGE, POND_CALL_SPEED, RAIN_DURATION};
use crate::events::PondEvent;
use crate::rite::{Rite, RiteCall};
use crate::state::PondState;
use crate::waters::{BubbleSeed, RippleSeed};

impl PondState {
    /// Called whenever something strikes the water-skin from above; vibrates the pond underneath!
    #[expect(
        clippy::too_many_lines,
        reason = "dispatches water-skin impact impulses across ripples, flora, props, relics, motes, and startled creatures"
    )]
    #[must_use]
    pub fn on_surface_impact(mut self, impact_pos: Vec3, intensity: f32) -> (Self, Vec<PondEvent>) {
        let mut events = Vec::new();
        let hit_xz = Vec2::new(impact_pos.x, impact_pos.z);

        if intensity > 0.20 {
            self.mood.floater_still_time = 0.0;
        }

        if intensity > 0.24 {
            self.ripples.spawn(RippleSeed::new(
                hit_xz,
                0,
                2.3 + intensity * 1.1,
                1.1,
                intensity * 0.72,
            ));
            if intensity > 0.45 {
                let r = self.rng.range(0.04, 0.065);
                self.bubbles.spawn(
                    &mut self.rng,
                    BubbleSeed::new(Vec3::new(hit_xz.x, -0.35, hit_xz.y), r),
                );
            }
        }

        self.flora = self.flora.shaken(hit_xz, intensity);
        self.reliquary = self.reliquary.shaken(hit_xz, intensity);
        // Gently swirl nearby suspended silt & pollen motes outward/upward like a pebble splash.
        if intensity > 0.16 {
            self.motes = self.motes.splashed(hit_xz, intensity);
        }

        let (shoal, startled, refresh) = self.shoal.startled(hit_xz, intensity);
        self.shoal = shoal;
        if refresh {
            self.behavior_dirty = true;
        }
        if startled > 0 {
            events.push(PondEvent::CreatureStartled { count: startled });
        }

        (self, events)
    }

    /// Performs `call.rite` through the floater resting at `call.at`.
    #[expect(
        clippy::too_many_lines,
        reason = "six-rite dispatcher, each with a resonant variant"
    )]
    #[must_use]
    pub fn perform_rite(mut self, call: RiteCall, sim_time_sec: f32) -> (Self, Vec<PondEvent>) {
        let RiteCall {
            rite,
            resonant,
            at,
            yaw,
            heading: travel_dir,
        } = call;
        let mut events = Vec::new();
        let pos_xz = Vec2::new(at.x, at.z);
        self.total_creations += 1;
        self.behavior_dirty = true;

        if resonant {
            self.fields.resonance_pulse = 1.0;
        }

        let local_depth = depth_norm(pos_xz);

        let effect_count: u8 = match rite {
            Rite::Offering => {
                let (larder, rng) = self
                    .larder
                    .with_cluster(self.rng, pos_xz, 7, yaw, local_depth);
                self.larder = larder;
                self.rng = rng;
                self.ripples
                    .spawn(RippleSeed::new(pos_xz, 1, 3.2, 2.0, 1.0));
                if resonant {
                    self.ripples
                        .spawn(RippleSeed::new(pos_xz, 1, 4.4, 2.4, 1.05));
                }
                self.mood.feeding_excitement = 1.0;
                self.mood = self.mood.awed(0.34);
                for _ in 0..5 {
                    let ox = self.rng.range(-0.45, 0.45);
                    let oz = self.rng.range(-0.45, 0.45);
                    let r = self.rng.range(0.045, 0.075);
                    self.bubbles.spawn(
                        &mut self.rng,
                        BubbleSeed::new(Vec3::new(pos_xz.x + ox, -0.45, pos_xz.y + oz), r),
                    );
                }
                let wake_r = if resonant { 14.5 } else { 10.5 };
                self.shoal = self.shoal.woken_by_offering(pos_xz, wake_r);
                7
            }

            Rite::Current => {
                let diag = yaw + core::f32::consts::FRAC_PI_4;
                let diag_dir = Vec2::new(diag.cos(), -diag.sin());
                let stream_dir = if travel_dir.length_squared() > 0.04 {
                    (diag_dir * 0.62 + travel_dir.normalize() * 0.38).normalize_or(diag_dir)
                } else {
                    diag_dir
                };
                self.fields =
                    self.fields
                        .with_current(pos_xz, stream_dir, if resonant { 1.15 } else { 1.0 });

                for side in [-1.0_f32, 1.0] {
                    let off = diag_dir * (side * 0.42);
                    self.ripples
                        .spawn(RippleSeed::new(pos_xz + off, 0, 2.9, 1.75, 0.92));
                }
                for i in 0..6 {
                    let a = diag + (i as f32) * (core::f32::consts::TAU / 6.0);
                    let r_off = 0.35 + (i as f32) * 0.08;
                    let r = self.rng.range(0.038, 0.068);
                    self.bubbles.spawn(
                        &mut self.rng,
                        BubbleSeed::new(
                            Vec3::new(
                                pos_xz.x + a.cos() * r_off,
                                -0.68,
                                pos_xz.y - a.sin() * r_off,
                            ),
                            r,
                        ),
                    );
                }
                self.flora = self.flora.tugged_by_current(pos_xz);
                let (shoal, stirred) = self.shoal.carried_by_current(pos_xz, stream_dir);
                self.shoal = shoal;
                stirred.max(2)
            }

            Rite::Rain => {
                self.fields = self.fields.with_rain(pos_xz, RAIN_DURATION);
                let diag = yaw + core::f32::consts::FRAC_PI_4;
                let diag_dir = Vec2::new(diag.cos(), -diag.sin());
                for step in [-1.0_f32, 0.0, 1.0] {
                    let drop_xz = pos_xz + diag_dir * (step * 0.62);
                    self.ripples
                        .spawn(RippleSeed::new(drop_xz, 0, 2.5, 1.05, 0.78));
                    let r = self.rng.range(0.035, 0.055);
                    self.bubbles.spawn(
                        &mut self.rng,
                        BubbleSeed::new(Vec3::new(drop_xz.x, -0.32, drop_xz.y), r),
                    );
                }

                let flora = &self.flora;
                let (shoal, reacted) = self
                    .shoal
                    .rained_on(pos_xz, RAIN_DURATION, |xz| flora.has_lily_pad_near(xz, 8.5));
                self.shoal = shoal;
                reacted.max(3)
            }

            Rite::Hearth => {
                self.fields = self.fields.with_hearth(pos_xz);
                self.ripples
                    .spawn(RippleSeed::new(pos_xz, 1, 2.5, 1.95, 0.82));

                // Warm existing native flora inside the lantern pool (never spawning new plants)
                // and spark initial photosynthetic oxygen pearling along their fronds.
                let bloom_boost = if resonant { 0.65 } else { 0.42 };
                let (flora, pearling_spots) = self.flora.warmed(pos_xz, bloom_boost);
                self.flora = flora;
                let mut warmed = u8::try_from(pearling_spots.len()).unwrap_or(u8::MAX);
                self.motes = self.motes.warmed(pos_xz);
                for spot in pearling_spots {
                    let pearl_y = (bed_y(spot) * 0.45).clamp(-1.60, -0.42);
                    for _ in 0..2 {
                        let ox = self.rng.range(-0.32, 0.32);
                        let oz = self.rng.range(-0.32, 0.32);
                        let r = self.rng.range(0.026, 0.044);
                        self.bubbles.spawn(
                            &mut self.rng,
                            BubbleSeed::new(Vec3::new(spot.x + ox, pearl_y, spot.y + oz), r),
                        );
                    }
                }

                // Immediate rising thermal plume from the warmed bed / midwater beneath the portal,
                // giving tactile warmth even over bare shoals, steep drop-offs, and murky troughs.
                let plume_base_y = (bed_y(pos_xz) + 0.32).clamp(-3.10, -0.58);
                let plume_count = if resonant { 6 } else { 4 };
                for i in 0..plume_count {
                    let a = yaw + (i as f32) * (core::f32::consts::TAU / plume_count as f32);
                    let rad = 0.24 + (i as f32) * 0.14;
                    let y = self.rng.range(plume_base_y, -0.45);
                    let r = self.rng.range(0.028, 0.048);
                    self.bubbles.spawn(
                        &mut self.rng,
                        BubbleSeed::new(
                            Vec3::new(pos_xz.x + a.cos() * rad, y, pos_xz.y - a.sin() * rad),
                            r,
                        ),
                    );
                }

                // Shallow swimmers gather to bask in the warm updraft, while deep Lantern fish are
                // drawn upward out of murky shelves toward the matching warm lantern cone.
                let (shoal, basking) = self.shoal.warmed(pos_xz, resonant);
                self.shoal = shoal;
                warmed = warmed.saturating_add(basking);
                let awe_boost = if resonant { 0.35 } else { 0.16 };
                self.mood = self.mood.awed(awe_boost);
                warmed.max(1)
            }

            Rite::Window => {
                self.fields = self.fields.with_window(pos_xz);
                self.mood.calmness = (self.mood.calmness + 0.55).min(1.0);
                self.mood = self.mood.awed(if resonant { 0.52 } else { 0.30 });
                self.ripples
                    .spawn(RippleSeed::new(pos_xz, 0, 2.2, 2.1, 0.75));

                let attr = attractor_flow(pos_xz, sim_time_sec);
                if attr.in_eye > 0.45 {
                    self.eye = self.eye.quickened();
                }

                for i in 0..5 {
                    let a = yaw + (i as f32) * (core::f32::consts::TAU / 5.0);
                    let r = self.rng.range(0.042, 0.066);
                    self.bubbles.spawn(
                        &mut self.rng,
                        BubbleSeed::new(
                            Vec3::new(pos_xz.x + a.cos() * 0.55, -0.78, pos_xz.y - a.sin() * 0.55),
                            r,
                        ),
                    );
                }

                let (shoal, revealed) = self.shoal.invited_to_window(pos_xz);
                self.shoal = shoal;
                revealed.max(1)
            }

            Rite::DeepBell => {
                self.ripples.spawn(RippleSeed::new(
                    pos_xz,
                    2,
                    POND_CALL_SPEED,
                    POND_CALL_MAX_AGE,
                    1.25,
                ));
                self.mood.awe = 1.0;

                let deep_y = (bed_y(pos_xz) + 0.65).clamp(-5.8, -1.65);
                for _ in 0..7 {
                    let ox = self.rng.range(-0.65, 0.65);
                    let oz = self.rng.range(-0.65, 0.65);
                    let y = self.rng.range(deep_y, -0.75);
                    let r = self.rng.range(0.052, 0.088);
                    self.bubbles.spawn(
                        &mut self.rng,
                        BubbleSeed::new(Vec3::new(pos_xz.x + ox, y, pos_xz.y + oz), r),
                    );
                }

                let summon_r = if resonant { 26.0 } else { 20.0 };
                let (shoal, summoned) = self.shoal.summoned_by_bell(pos_xz, summon_r);
                self.shoal = shoal;
                summoned.max(1)
            }
        };

        // Illuminate nearby Sunken Relics & any passing Deep Drifter under Hearth (4), Mirror Window (5), or Deep Bell (6).
        if matches!(rite, Rite::Hearth | Rite::Window | Rite::DeepBell) {
            let reveal_r = if rite == Rite::DeepBell { 12.0 } else { 8.5 };
            self.reliquary = self.reliquary.illuminated(pos_xz, reveal_r);
            self.drifter = drifter::illuminated(self.drifter, pos_xz);
        }

        // Performing a relic's attuned rite nearby (or any resonant rite) awakens a dormant relic.
        for idx in self.reliquary.called_by(rite, resonant, pos_xz) {
            let (pond, awakened) = self.with_relic_awakened(idx);
            self = pond;
            events.extend(awakened);
        }

        events.push(PondEvent::RitePerformed { rite, effect_count });
        (self, events)
    }

    /// Awakens the dormant relic at `idx` and lets the whole pond feel it: mood, a call
    /// wave, a column of pearls, kindled motes and a hushed shoal. Returns the pond and the
    /// event announcing it, or the pond unchanged and `None` if there is no such relic or it
    /// is already awake.
    #[must_use]
    pub fn with_relic_awakened(mut self, idx: usize) -> (Self, Option<PondEvent>) {
        let Some(spot) = self.reliquary.awaken(idx) else {
            return (self, None);
        };
        self.mood = self.mood.deepened(0.34).awed(0.68);
        self.fields.resonance_pulse = self.fields.resonance_pulse.max(0.85);
        self.behavior_dirty = true;

        let event = PondEvent::RelicAwakened {
            total_awakened: self.reliquary.awakened_count,
        };

        // Grand mystic double-plate wave radiating out from the awakened monument.
        self.ripples.spawn(RippleSeed::new(
            spot,
            2,
            POND_CALL_SPEED * 0.72,
            POND_CALL_MAX_AGE * 0.95,
            1.05,
        ));

        // Helical column of fine air pearls ascending from the awakened relic.
        let base_y = (bed_y(spot) + 0.35).clamp(-5.8, -0.75);
        for k in 0..8u32 {
            let a = (k as f32 / 8.0) * core::f32::consts::TAU;
            let rad = 0.25 + (k as f32) * 0.045;
            let y = (base_y + (k as f32) * 0.16).min(-0.26);
            let r = self.rng.range(0.036, 0.062);
            self.bubbles.spawn(
                &mut self.rng,
                BubbleSeed::new(
                    Vec3::new(spot.x + a.cos() * rad, y, spot.y - a.sin() * rad),
                    r,
                ),
            );
        }

        // Nearby drifting motes turn into rising luminous bio-spores, and nearby Lantern
        // fish, Koi, and Turtles sense the awakening and pulse in calm reverence.
        self.motes = self.motes.kindled(spot);
        self.shoal = self.shoal.hushed_by_relic(spot);

        (self, Some(event))
    }
}
