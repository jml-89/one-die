//! Flora and scenery: rooted habitats and the inert props scattered between them.

use alloc::vec::Vec;
use num_traits::Float;

use glam::Vec2;

use crate::entities::{EnvProp, PondHabitat, MAX_ENV_PROPS, MAX_HABITATS};
use crate::waters::Sweep;

/// Everything rooted to the pond bed that is not a relic.
#[derive(Clone, Debug, PartialEq)]
pub struct Flora {
    pub habitats: Vec<PondHabitat>,
    pub env_props: Vec<EnvProp>,
}

impl Flora {
    /// A bare bed.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            habitats: Vec::with_capacity(MAX_HABITATS),
            env_props: Vec::with_capacity(MAX_ENV_PROPS),
        }
    }
}

impl Flora {
    /// Lets the flora live for `dt` seconds: habitats rise, age and bob on their stems, and
    /// the glow of props fades.
    #[must_use]
    pub fn grow(mut self, dt: f32) -> Self {
        for h in &mut self.habitats {
            h.age += dt;
            h.rise = (h.rise + dt * 1.65).min(1.0);
            h.pulse *= (-2.2 * dt).exp();
            h.bloom = (h.bloom - dt * 0.004).max(0.20);
            let spring_acc = -h.bob * 22.0 - h.bob_vel * 4.5;
            h.bob_vel += spring_acc * dt;
            h.bob = (h.bob + h.bob_vel * dt).clamp(-0.22, 0.08);
        }
        for p in &mut self.env_props {
            p.pulse *= (-2.0 * dt).exp();
            if p.pulse < 0.003 {
                p.pulse = 0.0;
            }
        }
        self
    }

    /// The flora after something strikes the water-skin above `hit_xz`.
    #[must_use]
    pub fn shaken(mut self, hit_xz: Vec2, intensity: f32) -> Self {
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
        self
    }

    /// The flora after a raindrop lands on the skin above `drop_xz`.
    #[must_use]
    pub fn rained_on(mut self, drop_xz: Vec2) -> Self {
        for h in &mut self.habitats {
            if h.pos_xz.distance(drop_xz) < 1.1 {
                h.bob_vel -= 0.28;
            }
        }
        self
    }

    /// The flora after the crest of a wave on the water-skin passes over it.
    #[must_use]
    pub fn swept_by_wave(mut self, sweep: Sweep) -> Self {
        for h in &mut self.habitats {
            let d = h.pos_xz.distance(sweep.origin_xz);
            if d >= sweep.from_radius && d <= sweep.to_radius {
                h.bob_vel -= 0.65;
                h.pulse = h.pulse.max(0.70);
            }
        }
        for p in &mut self.env_props {
            let d = p.pos_xz.distance(sweep.origin_xz);
            if d >= sweep.from_radius && d <= sweep.to_radius {
                p.pulse = p.pulse.max(0.45);
            }
        }
        self
    }

    /// The flora after a Deep Bell call wave passes through it, and how many habitats rang
    /// back (seedlings younger than a quarter second stay silent).
    #[must_use]
    pub fn rung_by_call(mut self, sweep: Sweep) -> (Self, usize) {
        let mut rang = 0;
        for h in &mut self.habitats {
            if h.age < 0.25 {
                continue;
            }
            let d = h.pos_xz.distance(sweep.origin_xz);
            if d > sweep.from_radius && d <= sweep.to_radius {
                h.pulse = 1.0;
                h.bob_vel -= 0.55;
                rang += 1;
            }
        }
        for p in &mut self.env_props {
            let d = p.pos_xz.distance(sweep.origin_xz);
            if d > sweep.from_radius && d <= sweep.to_radius {
                p.pulse = 1.0;
            }
        }
        (self, rang)
    }

    /// The flora after a current opens at `pos_xz` and tugs at it.
    #[must_use]
    pub fn tugged_by_current(mut self, pos_xz: Vec2) -> Self {
        for h in &mut self.habitats {
            let d = h.pos_xz.distance(pos_xz);
            if d < 6.5 {
                h.bob_vel -= (1.0 - d / 6.5) * 0.72;
                h.pulse = h.pulse.max(0.55);
            }
        }
        self
    }

    /// The flora after a hearth is lit at `pos_xz`: habitats within its pool bloom by
    /// `bloom_boost` and props glow. Returns where the warmed habitats stand, in order.
    #[must_use]
    pub fn warmed(mut self, pos_xz: Vec2, bloom_boost: f32) -> (Self, Vec<Vec2>) {
        let mut warmed_spots: Vec<Vec2> = Vec::new();
        for h in &mut self.habitats {
            let d = h.pos_xz.distance(pos_xz);
            if d < 7.8 {
                h.bloom = (h.bloom + bloom_boost).min(1.0);
                h.pulse = 1.0;
                h.bob_vel += 0.35;
                warmed_spots.push(h.pos_xz);
            }
        }
        for p in &mut self.env_props {
            let d = p.pos_xz.distance(pos_xz);
            if d < 7.2 {
                p.pulse = p.pulse.max((1.0 - d / 7.2) * 0.85);
            }
        }
        (self, warmed_spots)
    }

    /// The flora after swimmers brush the floating pads of the habitats at `brushed` (indices
    /// into [`Self::habitats`], one entry per brush) during a step of `dt` seconds.
    #[must_use]
    pub fn brushed(mut self, brushed: &[usize], dt: f32) -> Self {
        for &idx in brushed {
            self.habitats[idx].bob_vel += 0.35 * dt;
        }
        self
    }

    /// Where the habitats within `radius` of `center_xz` stand, in order.
    #[must_use]
    pub fn spots_within(&self, center_xz: Vec2, radius: f32) -> Vec<Vec2> {
        self.habitats
            .iter()
            .filter(|h| h.pos_xz.distance_squared(center_xz) < radius * radius)
            .map(|h| h.pos_xz)
            .collect()
    }

    /// Whether a lily pad floats within `radius` of `pos_xz`.
    #[must_use]
    pub fn has_lily_pad_near(&self, pos_xz: Vec2, radius: f32) -> bool {
        self.habitats
            .iter()
            .any(|h| h.has_lily_pad && h.pos_xz.distance(pos_xz) < radius)
    }

    /// Plants `hab`, first uprooting the habitat farthest from `focus_xz` if the bed is full.
    pub(crate) fn push_habitat_capped(&mut self, hab: PondHabitat, focus_xz: Vec2) {
        if self.habitats.len() >= MAX_HABITATS {
            if let Some((far_idx, _)) = self.habitats.iter().enumerate().max_by(|(_, a), (_, b)| {
                a.pos_xz
                    .distance_squared(focus_xz)
                    .total_cmp(&b.pos_xz.distance_squared(focus_xz))
            }) {
                self.habitats.remove(far_idx);
            }
        }
        self.habitats.push(hab);
    }

    /// Places `prop`, first removing the prop farthest from `focus_xz` if there is no room.
    pub(crate) fn push_env_prop_capped(&mut self, prop: EnvProp, focus_xz: Vec2) {
        if self.env_props.len() >= MAX_ENV_PROPS {
            if let Some((far_idx, _)) =
                self.env_props.iter().enumerate().max_by(|(_, a), (_, b)| {
                    a.pos_xz
                        .distance_squared(focus_xz)
                        .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                })
            {
                self.env_props.remove(far_idx);
            }
        }
        self.env_props.push(prop);
    }
}
