//! How the shoal reacts to what reaches it: impacts on the water-skin, waves passing overhead,
//! and each of the rites.

use alloc::vec::Vec;

use glam::Vec2;

use super::Shoal;
use crate::entities::{CreatureKind, CreatureMood, MAX_CURIOUS_VISITORS};
use crate::waters::Sweep;

/// How the shoal answered a Deep Bell call wave passing through it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallAnswer {
    /// How many creatures the wave touched.
    pub touched: usize,
    /// Where the touched creatures far enough from the wave's origin to echo it swim, in order.
    pub echo_spots: Vec<Vec2>,
    /// Whether a Leviathan heard the call and turned toward it.
    pub leviathan_summoned: bool,
}

impl Shoal {
    /// The shoal after something strikes the water-skin above `hit_xz`. Creatures right
    /// beneath bolt; cautious ones inspecting the floater back away. Returns how many were
    /// startled and whether any creature changed its mind.
    #[must_use]
    pub fn startled(mut self, hit_xz: Vec2, intensity: f32) -> (Self, u8, bool) {
        let mut startled = 0u8;
        let mut refresh = false;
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
                    c.floater_affinity = (c.floater_affinity - 0.08 * intensity).max(0.15);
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
                    refresh = true;
                }
            }
        }
        if startled > 0 {
            refresh = true;
        }
        (self, startled, refresh)
    }

    /// The shoal after the crest of a wave on the water-skin passes over it.
    #[must_use]
    pub fn swept_by_wave(mut self, sweep: Sweep) -> Self {
        for c in &mut self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(sweep.origin_xz);
            if d >= sweep.from_radius && d <= sweep.to_radius {
                c.pulse = c.pulse.max(0.42);
                c.floater_affinity = (c.floater_affinity + 0.02).min(1.0);
            }
        }
        self
    }

    /// The shoal after a Deep Bell call wave passes through it, and how it answered.
    #[must_use]
    pub fn rung_by_call(mut self, sweep: Sweep) -> (Self, CallAnswer) {
        let mut answer = CallAnswer::default();
        for c in &mut self.creatures {
            let cxz = Vec2::new(c.pos.x, c.pos.z);
            let d = cxz.distance(sweep.origin_xz);
            if d > sweep.from_radius && d <= sweep.to_radius {
                c.pulse = 1.0;
                c.floater_affinity = (c.floater_affinity + 0.10).min(1.0);
                if d > 1.8 {
                    answer.echo_spots.push(cxz);
                }
                if c.kind == CreatureKind::Leviathan {
                    c.mood = CreatureMood::Summoned;
                    c.mood_timer = 12.0;
                    answer.leviathan_summoned = true;
                }
                answer.touched += 1;
            }
        }
        (self, answer)
    }

    /// The shoal after food is offered at `pos_xz`: creatures within `wake_r` take notice
    /// and shake off fright or shelter.
    #[must_use]
    pub fn woken_by_offering(mut self, pos_xz: Vec2, wake_r: f32) -> Self {
        for c in &mut self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
            if d < wake_r {
                c.floater_affinity = (c.floater_affinity + 0.10).min(1.0);
                c.pulse = c.pulse.max(0.65);
                if c.mood == CreatureMood::Startled || c.mood == CreatureMood::Sheltering {
                    c.mood = CreatureMood::Cruise;
                    c.mood_timer = 0.0;
                }
            }
        }
        self
    }

    /// The shoal after a current opens at `pos_xz` flowing along `stream_dir`, and how many
    /// creatures it carried along.
    #[must_use]
    pub fn carried_by_current(mut self, pos_xz: Vec2, stream_dir: Vec2) -> (Self, u8) {
        let mut stirred = 0u8;
        for c in &mut self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
            if d < 13.0 {
                let boost = (1.0 - d / 13.0) * 1.15;
                c.vel.x += stream_dir.x * boost;
                c.vel.z += stream_dir.y * boost;
                c.pulse = c.pulse.max(0.45);
                if d > 3.2 && c.mood == CreatureMood::Cruise {
                    c.floater_affinity = (c.floater_affinity + 0.04).min(1.0);
                }
                stirred = stirred.saturating_add(1);
            }
        }
        (self, stirred)
    }

    /// The shoal after rain begins over `pos_xz` for `duration` seconds: minnows play in it,
    /// and koi and turtles make for shelter if `sheltered` says there is some near them.
    /// Returns how many creatures reacted.
    #[must_use]
    pub fn rained_on(
        mut self,
        pos_xz: Vec2,
        duration: f32,
        sheltered: impl Fn(Vec2) -> bool,
    ) -> (Self, u8) {
        let mut reacted = 0u8;
        for c in &mut self.creatures {
            let cxz = Vec2::new(c.pos.x, c.pos.z);
            let d = cxz.distance(pos_xz);
            if c.mood == CreatureMood::Feeding || c.mood == CreatureMood::Summoned {
                continue;
            }
            if c.kind == CreatureKind::Minnow && d < 11.0 {
                c.mood = CreatureMood::Playful;
                c.mood_timer = duration + 0.8;
                c.pulse = c.pulse.max(0.70);
                reacted = reacted.saturating_add(1);
            } else if (c.kind == CreatureKind::Koi || c.kind == CreatureKind::Turtle) && d < 9.5 {
                let has_shelter = sheltered(cxz);
                if has_shelter {
                    c.mood = CreatureMood::Sheltering;
                    c.mood_timer = duration + 1.0;
                    c.pulse = c.pulse.max(0.45);
                    reacted = reacted.saturating_add(1);
                }
            }
        }
        (self, reacted)
    }

    /// The shoal after a hearth is lit at `pos_xz`: shallow swimmers gather to bask and deep
    /// Lantern fish rise toward the light, from farther off and for longer when the rite is
    /// `resonant`. Returns how many creatures came to bask.
    #[must_use]
    pub fn warmed(mut self, pos_xz: Vec2, resonant: bool) -> (Self, u8) {
        let mut warmed = 0u8;
        let lantern_reach = if resonant { 16.0 } else { 13.5 };
        for c in &mut self.creatures {
            if c.mood == CreatureMood::Feeding || c.mood == CreatureMood::Summoned {
                continue;
            }
            let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
            if c.kind == CreatureKind::Lantern && d < lantern_reach {
                c.mood = CreatureMood::Basking;
                c.mood_timer = if resonant { 8.4 } else { 6.6 };
                c.floater_affinity = (c.floater_affinity + 0.12).min(1.0);
                c.pulse = 1.0;
                warmed = warmed.saturating_add(1);
            } else if c.kind == CreatureKind::Leviathan && d < 10.5 {
                c.floater_affinity = (c.floater_affinity + 0.05).min(1.0);
                c.pulse = c.pulse.max(0.60);
            } else if d < 8.5 {
                c.mood = CreatureMood::Basking;
                c.mood_timer = if resonant { 7.5 } else { 5.8 };
                c.floater_affinity = (c.floater_affinity + 0.07).min(1.0);
                c.pulse = c.pulse.max(0.72);
                warmed = warmed.saturating_add(1);
            }
        }
        (self, warmed)
    }

    /// The shoal after a clear window opens at `pos_xz`: everyone nearby grows bolder, and
    /// the closest few are invited to come and look. Returns how many creatures it revealed.
    #[must_use]
    pub fn invited_to_window(mut self, pos_xz: Vec2) -> (Self, u8) {
        let mut revealed = 0u8;
        let mut candidates: Vec<(usize, f32)> = Vec::new();
        let mut existing_curious = 0usize;
        for (idx, c) in self.creatures.iter_mut().enumerate() {
            if c.mood == CreatureMood::Curious {
                existing_curious += 1;
            }
            let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
            if d < 10.5 && c.mood != CreatureMood::Feeding {
                c.floater_affinity = (c.floater_affinity + 0.06).min(1.0);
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
        (self, revealed)
    }

    /// The shoal after the Deep Bell rings at `pos_xz`: Leviathans within `summon_r`, and
    /// turtles and Lantern fish closer in, turn toward it. Returns how many were summoned.
    #[must_use]
    pub fn summoned_by_bell(mut self, pos_xz: Vec2, summon_r: f32) -> (Self, u8) {
        let mut summoned = 0u8;
        for c in &mut self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
            if c.kind == CreatureKind::Leviathan && d < summon_r {
                c.mood = CreatureMood::Summoned;
                c.mood_timer = 12.0;
                c.floater_affinity = (c.floater_affinity + 0.18).min(1.0);
                c.pulse = 1.0;
                summoned = summoned.saturating_add(1);
            } else if (c.kind == CreatureKind::Turtle || c.kind == CreatureKind::Lantern)
                && d < 14.5
                && c.mood != CreatureMood::Feeding
            {
                c.mood = CreatureMood::Summoned;
                c.mood_timer = 7.5;
                c.floater_affinity = (c.floater_affinity + 0.11).min(1.0);
                c.pulse = 1.0;
                summoned = summoned.saturating_add(1);
            }
        }
        (self, summoned)
    }

    /// The shoal after a Spiral Basin awakens around `center_xz`: Leviathans within earshot
    /// rise toward the floater.
    #[must_use]
    pub fn stirred_by_basin(mut self, center_xz: Vec2) -> Self {
        for c in &mut self.creatures {
            if c.kind == CreatureKind::Leviathan
                && Vec2::new(c.pos.x, c.pos.z).distance(center_xz) < 16.0
            {
                c.mood = CreatureMood::Summoned;
                c.mood_timer = 15.0;
                c.floater_affinity = (c.floater_affinity + 0.24).min(1.0);
                c.pulse = 1.0;
            }
        }
        self
    }

    /// The shoal after a relic awakens at `spot`: creatures nearby pulse in calm reverence.
    #[must_use]
    pub fn hushed_by_relic(mut self, spot: Vec2) -> Self {
        for c in &mut self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(spot);
            if d < 12.0 {
                c.pulse = 1.0;
                c.floater_affinity = (c.floater_affinity + 0.10).min(1.0);
            }
        }
        self
    }
}
