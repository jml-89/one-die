//! The larder: food pellets adrift in the pond, in a fixed ring of slots.

use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{attractor_flow, bed_y};

use crate::chance::Lcg;
use crate::entities::{FoodPellet, MAX_PELLETS};
use crate::waters::Stir;

/// The pond's floating food.
#[derive(Clone, Debug, PartialEq)]
pub struct Larder {
    pub pellets: [FoodPellet; MAX_PELLETS],
    /// Slot the next dropped pellet is tried in first.
    pub cursor: usize,
}

impl Larder {
    /// A larder with no food in it.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            pellets: [FoodPellet::default(); MAX_PELLETS],
            cursor: 0,
        }
    }
}

impl Larder {
    /// Number of uneaten pellets.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.pellets.iter().filter(|p| p.active).count()
    }

    /// The slot a new pellet goes in: the first free one from the cursor on, or the cursor's
    /// own if the larder is full. Returns the slot and the cursor that follows.
    const fn free_slot(&self) -> (usize, usize) {
        let mut i = 0;
        while i < MAX_PELLETS {
            let idx = (self.cursor + i) % MAX_PELLETS;
            if !self.pellets[idx].active {
                return (idx, (idx + 1) % MAX_PELLETS);
            }
            i += 1;
        }
        (self.cursor, (self.cursor + 1) % MAX_PELLETS)
    }

    /// Scatters `count` pellets around `center_xz`, fanned out from `yaw`. Where the water is
    /// deep (`local_depth` above `0.26`) every third pellet sinks far down.
    #[must_use]
    pub fn with_cluster(
        mut self,
        rng: Lcg,
        center_xz: Vec2,
        count: usize,
        yaw: f32,
        local_depth: f32,
    ) -> (Self, Lcg) {
        let mut rng = rng;
        for i in 0..count {
            let (slot, cursor) = self.free_slot();
            self.cursor = cursor;
            let ang = yaw
                + (i as f32) * (core::f32::consts::TAU / count.max(1) as f32)
                + rng.range(-0.28, 0.28);
            let spread = if i == 0 {
                rng.range(0.05, 0.18)
            } else {
                rng.range(0.28, 0.88)
            };
            let dir = Vec2::new(ang.cos(), -ang.sin());
            let sink_deep = local_depth > 0.26 && i % 3 == 0;
            let target_depth = if sink_deep {
                rng.range(-2.35, -1.10)
            } else {
                rng.range(-0.38, -0.22)
            };
            let spin_seed = rng.next_f32();
            let out_spd = rng.range(0.55, 1.35);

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
        (self, rng)
    }

    /// Lets every pellet drift for `dt` seconds: sinking to its depth, carried by the basin
    /// flow and by however the water is stirred where it is (`stir_at`), and spoiling with age.
    #[must_use]
    pub fn drift(mut self, dt: f32, sim_time_sec: f32, stir_at: impl Fn(Vec2) -> Stir) -> Self {
        for pellet in &mut self.pellets {
            if !pellet.active {
                continue;
            }
            let pxz = Vec2::new(pellet.pos.x, pellet.pos.z);
            let stir = stir_at(pxz);
            let p_flow = attractor_flow(pxz, sim_time_sec).flow_xz + stir.current * 1.45;
            let thermal_lift = stir.updraft * 0.18;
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
        self
    }

    /// The larder with the pellets in the given `slots` eaten.
    #[must_use]
    pub fn without(mut self, slots: &[usize]) -> Self {
        for &slot in slots {
            self.pellets[slot].active = false;
        }
        self
    }
}
