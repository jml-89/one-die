//! Rising bubbles, in a fixed ring of slots.

use alloc::vec::Vec;
use num_traits::Float;

use glam::Vec2;
use one_die_terrain::attractor_flow;

use crate::chance::Lcg;
use crate::entities::{PondBubble, MAX_BUBBLES};
use crate::waters::{BubbleSeed, Stir};

/// The pond's bubbles.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubbles {
    pub slots: [PondBubble; MAX_BUBBLES],
    /// Slot the next bubble is written to; the oldest is overwritten.
    pub cursor: usize,
}

impl Bubbles {
    /// No bubbles.
    #[must_use]
    pub fn none() -> Self {
        Self {
            slots: [PondBubble::default(); MAX_BUBBLES],
            cursor: 0,
        }
    }
}

impl Bubbles {
    /// Releases a bubble into the next slot, drawing its wobble and rise speed from `rng`.
    pub(crate) const fn spawn(&mut self, rng: &mut Lcg, seed: BubbleSeed) {
        let slot = self.cursor;
        self.cursor = (self.cursor + 1) % MAX_BUBBLES;
        let wobble_seed = rng.next_f32();
        let rise_speed = rng.range(0.42, 0.78);
        self.slots[slot] = PondBubble {
            pos: seed.pos,
            rise_speed,
            radius: seed.radius,
            wobble_seed,
            age: 0.0,
            glass_cling: 0.0,
            active: true,
        };
    }

    /// The bubbles after releasing one more, and the generator that follows.
    #[must_use]
    pub const fn with_bubble(mut self, rng: Lcg, seed: BubbleSeed) -> (Self, Lcg) {
        let mut rng = rng;
        self.spawn(&mut rng, seed);
        (self, rng)
    }

    /// Lets every bubble rise for `dt` seconds, carried by the basin flow and by however the
    /// water is stirred where it is (`stir_at`). Returns where bubbles burst against the
    /// underside of the water-skin.
    #[must_use]
    pub fn rise(
        mut self,
        dt: f32,
        sim_time_sec: f32,
        stir_at: impl Fn(Vec2) -> Stir,
    ) -> (Self, Vec<Vec2>) {
        let mut pop_spots: Vec<Vec2> = Vec::new();
        for b in &mut self.slots {
            if !b.active {
                continue;
            }
            let bxz = Vec2::new(b.pos.x, b.pos.z);
            let stir = stir_at(bxz);
            let b_flow = attractor_flow(bxz, sim_time_sec).flow_xz + stir.current * 1.25;
            let thermal = stir.updraft;
            let thermal_swirl = if thermal > 0.02 {
                let rel = bxz - stir.updraft_center_xz;
                let r_len = rel.length();
                if r_len > 0.08 {
                    Vec2::new(-rel.y, rel.x) / r_len * (0.28 * thermal)
                } else {
                    Vec2::ZERO
                }
            } else {
                Vec2::ZERO
            };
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
        (self, pop_spots)
    }
}
