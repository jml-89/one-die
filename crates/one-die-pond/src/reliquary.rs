//! The reliquary: Sunken Relics, and the memory of which have been awakened.

use alloc::vec::Vec;
use num_traits::Float;

use glam::Vec2;

use crate::chance::Lcg;
use crate::entities::{SunkenRelic, MAX_RELICS};
use crate::rite::Rite;
use crate::waters::{Glow, Sweep};

/// The pond's Sunken Relics.
#[derive(Clone, Debug, PartialEq)]
pub struct Reliquary {
    pub relics: Vec<SunkenRelic>,
    /// Identifiers of relics awakened so far (bounded; the oldest are forgotten first), so a
    /// relic streamed out and back in returns awake.
    pub awakened_ids: Vec<u64>,
    /// How many awakenings have happened in all.
    pub awakened_count: u8,
    /// Seconds until awakened relics next release a pearl.
    pub bubble_timer: f32,
}

impl Reliquary {
    /// A pond with no relics in it.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            relics: Vec::with_capacity(MAX_RELICS),
            awakened_ids: Vec::new(),
            awakened_count: 0,
            bubble_timer: 0.0,
        }
    }
}

/// A relic's answer to a Deep Bell call wave passing over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SonarReply {
    pub pos_xz: Vec2,
    pub awakened: bool,
    pub attuned_rite: Rite,
}

impl Reliquary {
    /// Keeps every relic's vigil for `dt` seconds. Light standing in the water (`glow`) and a
    /// floater resting calmly nearby reveal dormant relics; a long enough vigil right beside
    /// one completes its charge. Returns the indices of relics whose charge completed in this
    /// step, which are now due to awaken.
    #[must_use]
    pub fn keep_vigil(
        mut self,
        dt: f32,
        floater_xz: Vec2,
        floater_resting: bool,
        calmness: f32,
        glow: Glow,
    ) -> (Self, Vec<usize>) {
        let mut vigil_awaken: Vec<usize> = Vec::new();
        for (idx, r) in self.relics.iter_mut().enumerate() {
            r.pulse *= (-1.65 * dt).exp();
            if r.pulse < 0.003 {
                r.pulse = 0.0;
            }
            let d_floater = r.pos_xz.distance(floater_xz);
            let clarity_boost = if glow.clarity > 0.05 {
                let dc = r.pos_xz.distance(glow.clarity_center_xz);
                ((1.0 - dc / 5.4).clamp(0.0, 1.0)) * glow.clarity
            } else {
                0.0
            };
            let hearth_boost = if glow.warmth > 0.05 {
                let dh = r.pos_xz.distance(glow.warmth_center_xz);
                ((1.0 - dh / 5.0).clamp(0.0, 1.0)) * glow.warmth * 0.92
            } else {
                0.0
            };
            let near_still = if floater_resting && d_floater < 3.4 {
                ((1.0 - d_floater / 3.4) * calmness * 0.65).clamp(0.0, 0.65)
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
                if floater_resting && d_floater < 2.25 && calmness > 0.66 {
                    let prev_charge = r.stillness_charge;
                    let rate = 0.22 + glow.clarity * 0.16;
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
        (self, vigil_awaken)
    }

    /// Awakens the dormant relic at `idx`, remembering it, and says where it stands. Nothing
    /// changes, and `None` is returned, if there is no such relic or it is already awake.
    pub(crate) fn awaken(&mut self, idx: usize) -> Option<Vec2> {
        let relic = self.relics.get_mut(idx)?;
        if relic.awakened {
            return None;
        }
        relic.awakened = true;
        relic.awake_glow = 0.35;
        relic.pulse = 1.0;
        relic.reveal = 1.0;
        relic.stillness_charge = 1.0;
        let relic_id = relic.id;
        let spot = relic.pos_xz;

        if !self.awakened_ids.contains(&relic_id) {
            if self.awakened_ids.len() >= 48 {
                self.awakened_ids.remove(0);
            }
            self.awakened_ids.push(relic_id);
        }
        self.awakened_count = self.awakened_count.saturating_add(1);
        Some(spot)
    }

    /// The reliquary after awakening the relic at `idx`, and where that relic stands (`None`,
    /// and no change, if there is no such relic or it is already awake).
    #[must_use]
    pub fn with_awakened(mut self, idx: usize) -> (Self, Option<Vec2>) {
        let spot = self.awaken(idx);
        (self, spot)
    }

    /// Counts `dt` seconds toward the next pearl that awakened relics release. When it is
    /// due, draws the next interval from `rng` and returns where the awakened relics within
    /// sight of `floater_xz` stand.
    #[must_use]
    pub fn pearl_tick(mut self, rng: Lcg, dt: f32, floater_xz: Vec2) -> (Self, Lcg, Vec<Vec2>) {
        let mut rng = rng;
        let mut awake_spots = Vec::new();
        self.bubble_timer -= dt;
        if self.bubble_timer <= 0.0 {
            self.bubble_timer = 0.85 + rng.next_f32() * 0.65;
            awake_spots = self
                .relics
                .iter()
                .filter(|r| r.awakened && r.pos_xz.distance_squared(floater_xz) < 16.0 * 16.0)
                .map(|r| r.pos_xz)
                .collect();
        }
        (self, rng, awake_spots)
    }

    /// The reliquary after something strikes the water-skin above `hit_xz`.
    #[must_use]
    pub fn shaken(mut self, hit_xz: Vec2, intensity: f32) -> Self {
        for r in &mut self.relics {
            let d = r.pos_xz.distance(hit_xz);
            if d < 4.2 {
                let falloff = 1.0 - d / 4.2;
                r.pulse = r.pulse.max(falloff * intensity * 0.62);
                r.reveal = r.reveal.max(falloff * intensity * 0.48);
            }
        }
        self
    }

    /// The reliquary after the crest of a wave on the water-skin passes over it.
    #[must_use]
    pub fn swept_by_wave(mut self, sweep: Sweep) -> Self {
        for r in &mut self.relics {
            let d = r.pos_xz.distance(sweep.origin_xz);
            if d >= sweep.from_radius && d <= sweep.to_radius {
                r.pulse = r.pulse.max(0.68);
                r.reveal = r.reveal.max(0.55);
            }
        }
        self
    }

    /// The reliquary after a Deep Bell call wave passes through it, and the reply of each
    /// relic it sounded out, in order.
    #[must_use]
    pub fn rung_by_call(mut self, sweep: Sweep) -> (Self, Vec<SonarReply>) {
        let mut replies = Vec::new();
        for r in &mut self.relics {
            let d = r.pos_xz.distance(sweep.origin_xz);
            if d > sweep.from_radius && d <= sweep.to_radius {
                r.pulse = 1.0;
                r.reveal = 1.0;
                replies.push(SonarReply {
                    pos_xz: r.pos_xz,
                    awakened: r.awakened,
                    attuned_rite: r.attuned_rite,
                });
            }
        }
        (self, replies)
    }

    /// The reliquary after a revealing rite lights up everything within `reveal_r` of `pos_xz`.
    #[must_use]
    pub fn illuminated(mut self, pos_xz: Vec2, reveal_r: f32) -> Self {
        for r in &mut self.relics {
            let d = r.pos_xz.distance(pos_xz);
            if d < reveal_r {
                let w = (1.0 - d / reveal_r).clamp(0.25, 1.0);
                r.reveal = r.reveal.max(w);
                r.pulse = r.pulse.max(w * 0.85);
            }
        }
        self
    }

    /// Indices of the dormant relics that `rite`, performed at `pos_xz`, calls awake: those
    /// attuned to it close by, or any at all still closer when the rite is `resonant`.
    #[must_use]
    pub fn called_by(&self, rite: Rite, resonant: bool, pos_xz: Vec2) -> Vec<usize> {
        let mut to_awaken: Vec<usize> = Vec::new();
        for (idx, r) in self.relics.iter().enumerate() {
            if r.awakened {
                continue;
            }
            let d = r.pos_xz.distance(pos_xz);
            let rite_match = rite == r.attuned_rite && d < 3.85;
            let harmony_match = resonant && d < 3.35;
            if rite_match || harmony_match {
                to_awaken.push(idx);
            }
        }
        to_awaken
    }

    /// Whether an awakened relic stands within `radius` of `pos_xz`.
    #[must_use]
    pub fn awake_within(&self, pos_xz: Vec2, radius: f32) -> bool {
        self.relics
            .iter()
            .any(|rel| rel.awakened && rel.pos_xz.distance_squared(pos_xz) < radius * radius)
    }

    /// Sets down `relic` unless it already stands here, first lifting out the dormant relic
    /// farthest from `focus_xz` (or, failing that, simply the farthest) if there is no room.
    pub(crate) fn push_capped(&mut self, relic: SunkenRelic, focus_xz: Vec2) {
        if self.relics.iter().any(|existing| existing.id == relic.id) {
            return;
        }
        if self.relics.len() >= MAX_RELICS {
            if let Some((far_idx, _)) = self
                .relics
                .iter()
                .enumerate()
                .filter(|(_, r)| !r.awakened)
                .max_by(|(_, a), (_, b)| {
                    a.pos_xz
                        .distance_squared(focus_xz)
                        .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                })
                .or_else(|| {
                    self.relics.iter().enumerate().max_by(|(_, a), (_, b)| {
                        a.pos_xz
                            .distance_squared(focus_xz)
                            .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                    })
                })
            {
                self.relics.remove(far_idx);
            }
        }
        self.relics.push(relic);
    }
}
