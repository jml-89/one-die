//! Suspended motes: silt specks, pollen petals and luminous bio-spores adrift around the floater.

use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{attractor_flow, bed_y, biome_at, BiomeKind};

use crate::chance::Lcg;
use crate::entities::{MoteKind, WaterMote, MAX_MOTES};
use crate::waters::{Stir, Sweep};

/// The pond's suspended motes.
#[derive(Clone, Debug, PartialEq)]
pub struct Motes {
    pub slots: [WaterMote; MAX_MOTES],
}

impl Motes {
    /// Clear water.
    #[must_use]
    pub fn none() -> Self {
        Self {
            slots: [WaterMote::default(); MAX_MOTES],
        }
    }
}

impl Motes {
    /// Fills every slot with a mote around `center_xz`, at staggered ages so they do not all
    /// expire together.
    #[must_use]
    pub fn seeded(
        mut self,
        rng: Lcg,
        center_xz: Vec2,
        glowing: impl Fn(Vec2) -> bool,
    ) -> (Self, Lcg) {
        let mut rng = rng;
        for i in 0..MAX_MOTES {
            self.respawn(&mut rng, i, center_xz, true, &glowing);
        }
        (self, rng)
    }

    /// Replaces the mote in `slot` with a fresh one somewhere around `center_xz`. Its kind
    /// follows the biome it appears in, except that motes appearing where `glowing` says an
    /// awakened relic shines are mostly luminous bio-spores.
    pub(crate) fn respawn(
        &mut self,
        rng: &mut Lcg,
        slot: usize,
        center_xz: Vec2,
        stagger_age: bool,
        glowing: &impl Fn(Vec2) -> bool,
    ) {
        let ang = rng.range(0.0, core::f32::consts::TAU);
        // Area-uniform radial sampling across the visible pond cylinder around the die.
        let r = rng.next_f32().sqrt() * 9.8 + 0.35;
        let mxz = center_xz + Vec2::new(ang.cos(), -ang.sin()) * r;
        let floor_y = bed_y(mxz);
        let biome = biome_at(mxz);
        let near_awake_relic = glowing(mxz);
        let kind_roll = rng.next_f32();
        let kind = if near_awake_relic && kind_roll < 0.58 {
            MoteKind::BioSpore
        } else {
            match biome {
                BiomeKind::LotusShallows => {
                    if kind_roll < 0.54 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::PollenPetal
                    }
                }
                BiomeKind::ReedMeadow => {
                    if kind_roll < 0.50 {
                        MoteKind::SiltSpeck
                    } else if kind_roll < 0.90 {
                        MoteKind::PollenPetal
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::EelgrassTerrace => {
                    if kind_roll < 0.66 {
                        MoteKind::SiltSpeck
                    } else if kind_roll < 0.84 {
                        MoteKind::PollenPetal
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::LanternGrotto => {
                    if kind_roll < 0.32 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::BasinSanctuary => {
                    if kind_roll < 0.36 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::BioSpore
                    }
                }
            }
        };

        let min_y = (floor_y + 0.24).clamp(-5.2, -0.45);
        let y = match kind {
            MoteKind::PollenPetal => rng.range(min_y.max(-1.35), -0.14),
            MoteKind::SiltSpeck => rng.range(min_y.max(-3.60), -0.18),
            MoteKind::BioSpore => rng.range(min_y, -0.42),
        };
        let base_scale = match kind {
            MoteKind::SiltSpeck => rng.range(0.017, 0.030),
            MoteKind::PollenPetal => rng.range(0.022, 0.038),
            MoteKind::BioSpore => rng.range(0.020, 0.036),
        };
        let max_age = rng.range(7.5, 16.0);
        let age = if stagger_age {
            rng.range(0.0, max_age)
        } else {
            0.0
        };
        let drift_seed = rng.next_f32();

        self.slots[slot] = WaterMote {
            pos: Vec3::new(mxz.x, y, mxz.y),
            vel: Vec3::ZERO,
            kind,
            base_scale,
            drift_seed,
            age,
            max_age,
            pulse: 0.0,
            active: true,
        };
    }

    /// Lets every mote drift for `dt` seconds on the basin flow and however the water is
    /// stirred where it is (`stir_at`), meandering more in agitated water (`calm`, `0..1`).
    /// Motes that age out, surface, or fall behind the floater reappear around it.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "everything that moves a mote arrives as plain values and closures, so motes need to see no other part"
    )]
    pub fn drift(
        mut self,
        rng: Lcg,
        dt: f32,
        floater_xz: Vec2,
        sim_time_sec: f32,
        calm: f32,
        stir_at: impl Fn(Vec2) -> Stir,
        glowing: impl Fn(Vec2) -> bool,
    ) -> (Self, Lcg) {
        let mut rng = rng;

        for i in 0..MAX_MOTES {
            if !self.slots[i].active {
                self.respawn(&mut rng, i, floater_xz, false, &glowing);
                continue;
            }
            let mxz = Vec2::new(self.slots[i].pos.x, self.slots[i].pos.z);
            let attr_flow = attractor_flow(mxz, sim_time_sec).flow_xz;
            let stir = stir_at(mxz);
            let cur_flow = stir.current;
            let thermal = stir.updraft;
            let thermal_swirl = if thermal > 0.02 {
                let rel = mxz - stir.updraft_center_xz;
                let r_len = rel.length();
                if r_len > 0.08 {
                    Vec2::new(-rel.y, rel.x) / r_len * (0.24 * thermal)
                } else {
                    Vec2::ZERO
                }
            } else {
                Vec2::ZERO
            };

            let m = &mut self.slots[i];
            m.age += dt;
            m.pulse *= (-2.0 * dt).exp();
            if thermal > 0.15 {
                m.pulse = m.pulse.max(thermal * 0.72);
            }

            let seed = m.drift_seed;
            let meander = Vec2::new(
                (sim_time_sec * 0.68 + seed * 19.7 + m.pos.y * 1.4).sin(),
                (sim_time_sec * 0.54 + seed * 13.3 - m.pos.x * 0.9).cos(),
            ) * (0.09 + (1.0 - calm) * 0.06);

            let base_vy = match m.kind {
                MoteKind::SiltSpeck => (sim_time_sec * 0.75 + seed * 11.1).sin() * 0.032,
                MoteKind::PollenPetal => -0.012 + (sim_time_sec * 0.95 + seed * 15.7).cos() * 0.028,
                MoteKind::BioSpore => 0.048 + (sim_time_sec * 1.15 + seed * 17.3).sin() * 0.026,
            };

            let target_vel = Vec3::new(
                attr_flow.x * 0.58 + cur_flow.x * 1.55 + meander.x + thermal_swirl.x,
                base_vy + thermal * 0.34,
                attr_flow.y * 0.58 + cur_flow.y * 1.55 + meander.y + thermal_swirl.y,
            );

            let blend = 1.0 - (-2.8 * dt).exp();
            m.vel += (target_vel - m.vel) * blend;
            m.pos += m.vel * dt;

            let new_xz = Vec2::new(m.pos.x, m.pos.z);
            let floor_limit = bed_y(new_xz) + 0.16;
            if m.pos.y < floor_limit {
                m.pos.y = floor_limit;
                m.vel.y = m.vel.y.max(0.02);
            }

            let too_far = new_xz.distance_squared(floater_xz) > 10.8 * 10.8;
            let surfaced = m.pos.y > -0.07;
            if m.age >= m.max_age || too_far || surfaced {
                self.respawn(&mut rng, i, floater_xz, false, &glowing);
            }
        }
        (self, rng)
    }

    /// The motes after something strikes the water-skin above `hit_xz`: those nearby swirl
    /// outward and upward like silt around a dropped pebble.
    #[must_use]
    pub fn splashed(mut self, hit_xz: Vec2, intensity: f32) -> Self {
        for m in &mut self.slots {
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
        self
    }

    /// The motes after a Deep Bell call wave passes through them.
    #[must_use]
    pub fn rung_by_call(mut self, sweep: Sweep) -> Self {
        for m in &mut self.slots {
            if !m.active {
                continue;
            }
            let d = Vec2::new(m.pos.x, m.pos.z).distance(sweep.origin_xz);
            if d > sweep.from_radius && d <= sweep.to_radius {
                m.pulse = 1.0;
            }
        }
        self
    }

    /// The motes after a hearth is lit at `pos_xz`: those nearby glow and lift.
    #[must_use]
    pub fn warmed(mut self, pos_xz: Vec2) -> Self {
        for m in &mut self.slots {
            if !m.active {
                continue;
            }
            let d = Vec2::new(m.pos.x, m.pos.z).distance(pos_xz);
            if d < 4.5 {
                m.pulse = m.pulse.max((1.0 - d / 4.5) * 0.90);
                m.vel.y += 0.16 * (1.0 - d / 4.5);
            }
        }
        self
    }

    /// The motes after a relic awakens at `spot`: those nearby turn into rising bio-spores.
    #[must_use]
    pub fn kindled(mut self, spot: Vec2) -> Self {
        for m in &mut self.slots {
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
        self
    }
}
