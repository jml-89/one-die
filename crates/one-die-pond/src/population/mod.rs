//! Native population: streams macro-cells in as the die wanders and caps entity pools.

use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::{
    basin_in_cell, bed_y, biome_at_with_basin, cell_coords, depth_norm, region_hash, BiomeKind,
    SpiralBasin, BASIN_CELL_SIZE,
};

use crate::entities::{
    CreatureKind, EnvProp, EnvPropKind, FloraKind, PondHabitat, RelicKind, SunkenRelic,
    MAX_CREATURES, MAX_ENV_PROPS, MAX_HABITATS, MAX_RELICS,
};
use crate::rite::Rite;
use crate::state::PondState;

mod origin_shelf;

impl PondState {
    pub(crate) fn sync_native_ecology(&mut self, floater_xz: Vec2) {
        let (cell_x, cell_z) = cell_coords(floater_xz);

        for dz in -1..=1 {
            for dx in -1..=1 {
                let cell = (cell_x + dx, cell_z + dz);
                if self.populated_cells.contains(&cell) {
                    continue;
                }
                let basin = basin_in_cell(cell.0, cell.1);
                let cell_center = Vec2::new(
                    cell.0 as f32 * BASIN_CELL_SIZE,
                    cell.1 as f32 * BASIN_CELL_SIZE,
                );
                let near_cell = (dx == 0 && dz == 0)
                    || floater_xz.distance(basin.center) < 23.5
                    || floater_xz.distance(cell_center) < 24.5;
                if near_cell {
                    self.hydrate_region(cell);
                }
            }
        }

        if self.shoal.creatures.len() > MAX_CREATURES - 12 {
            self.shoal.creatures.retain(|c| {
                let d = Vec2::new(c.pos.x, c.pos.z).distance(floater_xz);
                d < 30.0 || (c.floater_affinity >= 0.85 && d < 42.0)
            });
            self.populated_cells.retain(|&cell| {
                self.shoal.creatures.iter().any(|c| c.home_cell == cell)
                    || self.flora.habitats.iter().any(|h| h.cell == cell)
                    || self.flora.env_props.iter().any(|p| p.cell == cell)
                    || self.reliquary.relics.iter().any(|r| r.cell == cell)
            });
        }
        if self.flora.habitats.len() > MAX_HABITATS - 16 {
            self.flora
                .habitats
                .retain(|h| h.pos_xz.distance(floater_xz) < 32.0 || h.bloom > 0.72);
        }
        if self.flora.env_props.len() > MAX_ENV_PROPS - 10 {
            self.flora
                .env_props
                .retain(|p| p.pos_xz.distance(floater_xz) < 32.0);
        }
        if self.reliquary.relics.len() > MAX_RELICS - 4 {
            self.reliquary
                .relics
                .retain(|r| r.pos_xz.distance(floater_xz) < 34.0 || r.awakened);
        }
    }

    /// Populates a macro-cell's native inhabitants exactly once, the first time it is visited.
    pub(crate) fn hydrate_region(&mut self, cell: (i32, i32)) {
        self.populated_cells.push(cell);
        let basin = basin_in_cell(cell.0, cell.1);
        if cell == (0, 0) {
            self.hydrate_origin_shelf(cell, basin);
        } else {
            self.hydrate_procedural_cell(cell, basin);
        }
    }

    /// Hydrates a procedural macro-cell deterministically from its coordinates.
    #[expect(
        clippy::too_many_lines,
        reason = "deterministic regional miniature-biome ecology hydration for one procedural macro-cell"
    )]
    pub(crate) fn hydrate_procedural_cell(&mut self, cell: (i32, i32), basin: SpiralBasin) {
        let (cx, cz) = cell;
        let lev_ang = region_hash(cx, cz, 11) * core::f32::consts::TAU;
        let lev_xz = basin.center + Vec2::new(lev_ang.cos(), -lev_ang.sin()) * 1.1;
        let lev_y = (bed_y(lev_xz) + 1.45).clamp(-6.8, -3.2);
        self.spawn_native_creature(
            CreatureKind::Leviathan,
            Vec3::new(lev_xz.x, lev_y, lev_xz.y),
            basin.center,
            cell,
            lev_ang + 1.4,
            0.98 + region_hash(cx, cz, 12) * 0.16,
            0.0,
        );

        let turt_ang = region_hash(cx, cz, 21) * core::f32::consts::TAU;
        let turt_r = basin.eye_radius * (1.1 + region_hash(cx, cz, 22) * 1.2);
        let turt_xz = basin.center + Vec2::new(turt_ang.cos(), -turt_ang.sin()) * turt_r;
        self.spawn_native_creature(
            CreatureKind::Turtle,
            Vec3::new(turt_xz.x, -0.95, turt_xz.y),
            basin.center,
            cell,
            turt_ang + 0.9,
            0.92 + region_hash(cx, cz, 23) * 0.16,
            0.0,
        );

        for l in 0..2u32 {
            let la = region_hash(cx, cz, 25 + l * 3) * core::f32::consts::TAU;
            let lr = basin.eye_radius * (1.9 + region_hash(cx, cz, 26 + l * 3) * 2.2);
            let l_xz = basin.center + Vec2::new(la.cos(), -la.sin()) * lr;
            let l_y = (bed_y(l_xz) * 0.52).clamp(-2.85, -1.25);
            self.spawn_native_creature(
                CreatureKind::Lantern,
                Vec3::new(l_xz.x, l_y, l_xz.y),
                l_xz,
                cell,
                la + 1.2,
                0.92 + region_hash(cx, cz, 27 + l * 3) * 0.18,
                0.0,
            );
        }

        for k in 0..2u32 {
            let a = region_hash(cx, cz, 30 + k * 3) * core::f32::consts::TAU;
            let r = basin.eye_radius * (2.6 + region_hash(cx, cz, 31 + k * 3) * 1.9);
            let k_xz = basin.center + Vec2::new(a.cos(), -a.sin()) * r;
            self.spawn_native_creature(
                CreatureKind::Koi,
                Vec3::new(k_xz.x, -0.92, k_xz.y),
                k_xz,
                cell,
                a + 1.5,
                0.90 + region_hash(cx, cz, 32 + k * 3) * 0.18,
                0.0,
            );
        }

        let shoal_ang = region_hash(cx, cz, 40) * core::f32::consts::TAU;
        let shoal_center =
            basin.center + Vec2::new(shoal_ang.cos(), -shoal_ang.sin()) * (basin.eye_radius * 3.9);
        for m in 0..3u32 {
            let ma = shoal_ang + (m as f32 - 1.0) * 0.65;
            let m_xz = shoal_center + Vec2::new(ma.cos(), -ma.sin()) * (0.45 + m as f32 * 0.25);
            self.spawn_native_creature(
                CreatureKind::Minnow,
                Vec3::new(m_xz.x, -0.74 - m as f32 * 0.05, m_xz.y),
                shoal_center,
                cell,
                ma,
                1.05 + region_hash(cx, cz, 42 + m) * 0.18,
                0.0,
            );
        }

        // Populate 6 curated miniature-biome vignettes per procedural macro-cell:
        // each vignette anchors a benthic formation surrounded by 2-3 layered biome-native flora.
        for v in 0..6u32 {
            let base_salt = 50 + v * 19;
            let va = region_hash(cx, cz, base_salt) * core::f32::consts::TAU;
            let vr = basin.eye_radius * (1.75 + region_hash(cx, cz, base_salt + 1) * 3.65);
            let anchor = basin.center + Vec2::new(va.cos(), -va.sin()) * vr;
            let dn = depth_norm(anchor);
            if dn > 0.84 {
                continue;
            }
            let biome = biome_at_with_basin(anchor, basin);
            let prop_roll = region_hash(cx, cz, base_salt + 2);
            let prop_kind = match biome {
                BiomeKind::LotusShallows => {
                    if prop_roll < 0.60 {
                        EnvPropKind::RiverBoulders
                    } else {
                        EnvPropKind::SunkenDriftwood
                    }
                }
                BiomeKind::ReedMeadow => {
                    if prop_roll < 0.58 {
                        EnvPropKind::SunkenDriftwood
                    } else {
                        EnvPropKind::RiverBoulders
                    }
                }
                BiomeKind::EelgrassTerrace => {
                    if prop_roll < 0.72 {
                        EnvPropKind::SteppedStones
                    } else {
                        EnvPropKind::RiverBoulders
                    }
                }
                BiomeKind::LanternGrotto | BiomeKind::BasinSanctuary => {
                    if prop_roll < 0.64 {
                        EnvPropKind::GrottoArch
                    } else {
                        EnvPropKind::SteppedStones
                    }
                }
            };

            self.push_env_prop_capped(
                EnvProp {
                    pos_xz: anchor,
                    cell,
                    kind: prop_kind,
                    biome,
                    yaw: region_hash(cx, cz, base_salt + 3) * core::f32::consts::TAU,
                    scale: 0.90 + region_hash(cx, cz, base_salt + 4) * 0.28,
                    pulse: 0.0,
                },
                basin.center,
            );

            // Layer 2-3 companion flora species around the landmark matching its miniature biome.
            let plant_count = if prop_roll > 0.42 { 3u32 } else { 2u32 };
            for p in 0..plant_count {
                let ps = base_salt + 5 + p * 4;
                let pa = va + (p as f32) * 2.15 + region_hash(cx, cz, ps) * 0.9;
                let pr = 0.62 + region_hash(cx, cz, ps + 1) * 0.78;
                let spot = anchor + Vec2::new(pa.cos(), -pa.sin()) * pr;
                let roll = region_hash(cx, cz, ps + 2);
                let (flora, has_lily_pad, has_duckweed) = match (biome, p) {
                    (BiomeKind::LotusShallows, 0) => (FloraKind::Kelp, true, roll > 0.35),
                    (BiomeKind::LotusShallows, 1) => (FloraKind::WaterFern, false, roll > 0.60),
                    (BiomeKind::LotusShallows, _) => (FloraKind::Cattail, false, roll > 0.45),
                    (BiomeKind::ReedMeadow, 0) => (FloraKind::Hornwort, false, roll > 0.50),
                    (BiomeKind::ReedMeadow, 1) => (FloraKind::WaterFern, false, false),
                    (BiomeKind::ReedMeadow, _) => (FloraKind::Cattail, roll < 0.35, roll > 0.40),
                    (BiomeKind::EelgrassTerrace, 0)
                    | (BiomeKind::BasinSanctuary, 1)
                    | (BiomeKind::LanternGrotto, 2..) => (FloraKind::Eelgrass, false, false),
                    (BiomeKind::EelgrassTerrace | BiomeKind::LanternGrotto, 1)
                    | (BiomeKind::BasinSanctuary, 2..) => (FloraKind::RiverFan, false, false),
                    (BiomeKind::EelgrassTerrace, _) => {
                        if roll < 0.55 {
                            (FloraKind::Hornwort, false, false)
                        } else {
                            (FloraKind::Kelp, false, false)
                        }
                    }
                    (BiomeKind::LanternGrotto | BiomeKind::BasinSanctuary, 0) => {
                        (FloraKind::SporePod, false, false)
                    }
                };

                let ka = pa + 1.4;
                let kelp_off = if has_lily_pad {
                    Vec2::new(ka.cos(), -ka.sin()) * 0.42
                } else {
                    Vec2::ZERO
                };
                self.push_habitat_capped(
                    PondHabitat {
                        pos_xz: spot,
                        kelp_offset_xz: kelp_off,
                        cell,
                        biome,
                        yaw: region_hash(cx, cz, ps + 3) * core::f32::consts::TAU,
                        scale: 0.88 + roll * 0.30,
                        rise: 1.0,
                        age: 4.0,
                        bob: 0.0,
                        bob_vel: 0.0,
                        pulse: 0.0,
                        bloom: 0.22 + roll * 0.22,
                        flora,
                        has_lily_pad,
                        has_duckweed,
                    },
                    basin.center,
                );
            }
        }

        // Place 2 deterministic ancient Sunken Relics along mid-to-deep shelves of each macro-cell.
        for r_idx in 0..2u32 {
            let salt = 210 + r_idx * 17;
            let ra = region_hash(cx, cz, salt) * core::f32::consts::TAU;
            let rr = basin.eye_radius * (2.25 + region_hash(cx, cz, salt + 1) * 3.15);
            let r_xz = basin.center + Vec2::new(ra.cos(), -ra.sin()) * rr;
            let kind_pick = (u32::from(region_hash(cx, cz, salt + 2) >= 0.34)
                + u32::from(region_hash(cx, cz, salt + 2) >= 0.67))
                % 3;
            let kind = match kind_pick {
                0 => RelicKind::SunkenObelisk,
                1 => RelicKind::SunkenGate,
                _ => RelicKind::TideDial,
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "region_hash is in [0, 1), so floor(h * 6) is strictly in 0..=5"
            )]
            let attuned_rite = Rite::ALL
                [usize::from(((region_hash(cx, cz, salt + 3) * 6.0).floor() as u8).clamp(0, 5))];
            let id = Self::relic_id(cell, r_idx);
            let awakened = self.reliquary.awakened_ids.contains(&id);
            self.push_relic_capped(
                SunkenRelic {
                    id,
                    pos_xz: r_xz,
                    cell,
                    kind,
                    yaw: region_hash(cx, cz, salt + 4) * core::f32::consts::TAU,
                    scale: 0.94 + region_hash(cx, cz, salt + 5) * 0.22,
                    attuned_rite,
                    awakened,
                    awake_glow: if awakened { 1.0 } else { 0.0 },
                    pulse: 0.0,
                    reveal: if awakened { 1.0 } else { 0.0 },
                    stillness_charge: if awakened { 1.0 } else { 0.0 },
                },
                basin.center,
            );
        }
    }

    pub(crate) fn push_habitat_capped(&mut self, hab: PondHabitat, focus_xz: Vec2) {
        if self.flora.habitats.len() >= MAX_HABITATS {
            if let Some((far_idx, _)) =
                self.flora
                    .habitats
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| {
                        a.pos_xz
                            .distance_squared(focus_xz)
                            .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                    })
            {
                self.flora.habitats.remove(far_idx);
            }
        }
        self.flora.habitats.push(hab);
    }

    pub(crate) fn push_env_prop_capped(&mut self, prop: EnvProp, focus_xz: Vec2) {
        if self.flora.env_props.len() >= MAX_ENV_PROPS {
            if let Some((far_idx, _)) =
                self.flora
                    .env_props
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| {
                        a.pos_xz
                            .distance_squared(focus_xz)
                            .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                    })
            {
                self.flora.env_props.remove(far_idx);
            }
        }
        self.flora.env_props.push(prop);
    }

    pub(crate) fn relic_id(cell: (i32, i32), local_idx: u32) -> u64 {
        let a = i64::from(cell.0)
            .cast_unsigned()
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let b = i64::from(cell.1)
            .cast_unsigned()
            .wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let c = u64::from(local_idx).wrapping_mul(0x94D0_49BB_1331_11EB);
        a ^ b.rotate_left(23) ^ c.rotate_left(41) ^ 0x71E0_C0DE_51A7_9921
    }

    pub(crate) fn push_relic_capped(&mut self, relic: SunkenRelic, focus_xz: Vec2) {
        if self
            .reliquary
            .relics
            .iter()
            .any(|existing| existing.id == relic.id)
        {
            return;
        }
        if self.reliquary.relics.len() >= MAX_RELICS {
            if let Some((far_idx, _)) = self
                .reliquary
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
                    self.reliquary
                        .relics
                        .iter()
                        .enumerate()
                        .max_by(|(_, a), (_, b)| {
                            a.pos_xz
                                .distance_squared(focus_xz)
                                .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                        })
                })
            {
                self.reliquary.relics.remove(far_idx);
            }
        }
        self.reliquary.relics.push(relic);
    }
}
