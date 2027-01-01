//! The hand-authored origin shelf: the first pond the player ever sees.

use glam::{Vec2, Vec3};
use one_die_terrain::{bed_y, biome_at_with_basin, SpiralBasin};

use crate::entities::{
    CreatureKind, EnvProp, EnvPropKind, FloraKind, PondHabitat, RelicKind, SunkenRelic,
};
use crate::rite::Rite;
use crate::state::PondState;

impl PondState {
    /// Hydrates the hand-authored origin shelf (macro-cell `(0, 0)`) around the first basin.
    #[expect(
        clippy::too_many_lines,
        reason = "one flat, hand-authored table of the origin shelf's inhabitants, props, flora and relics"
    )]
    pub(crate) fn hydrate_origin_shelf(&mut self, cell: (i32, i32), basin: SpiralBasin) {
        struct FloraSeed {
            pos: (f32, f32),
            kelp_off: (f32, f32),
            yaw: f32,
            scale: f32,
            bloom: f32,
            flora: FloraKind,
            has_lily_pad: bool,
            has_duckweed: bool,
        }
        struct PropSeed {
            pos: (f32, f32),
            yaw: f32,
            scale: f32,
            kind: EnvPropKind,
        }

        let (_cx, _cz) = cell;
        self.shoal.spawn_native(
            &mut self.rng,
            CreatureKind::Koi,
            Vec3::new(-1.35, -0.88, 0.72),
            Vec2::new(-0.8, 0.4),
            cell,
            0.35,
            0.96,
            1.0,
        );
        self.shoal.spawn_native(
            &mut self.rng,
            CreatureKind::Koi,
            Vec3::new(1.95, -0.96, 1.35),
            Vec2::new(1.2, 0.8),
            cell,
            2.75,
            1.04,
            1.0,
        );
        self.shoal.spawn_native(
            &mut self.rng,
            CreatureKind::Koi,
            Vec3::new(4.95, -1.12, -4.45),
            Vec2::new(5.2, -4.8),
            cell,
            -0.65,
            1.02,
            1.0,
        );

        for &(mx, my, mz, mh, ms) in &[
            (1.15, -0.74, -0.82, 2.45, 1.12),
            (1.48, -0.82, -0.52, 2.65, 1.04),
            (0.88, -0.68, -1.15, 2.25, 1.16),
            (1.72, -0.78, -0.96, 2.55, 1.08),
        ] {
            self.shoal.spawn_native(
                &mut self.rng,
                CreatureKind::Minnow,
                Vec3::new(mx, my, mz),
                Vec2::new(1.2, -0.9),
                cell,
                mh,
                ms,
                1.0,
            );
        }

        self.shoal.spawn_native(
            &mut self.rng,
            CreatureKind::Turtle,
            Vec3::new(3.65, -0.92, -2.85),
            Vec2::new(4.0, -3.2),
            cell,
            -0.45,
            0.98,
            1.0,
        );
        self.shoal.spawn_native(
            &mut self.rng,
            CreatureKind::Turtle,
            Vec3::new(basin.center.x - 1.35, -1.15, basin.center.y + 1.10),
            basin.center,
            cell,
            0.85,
            1.06,
            1.0,
        );

        // Luminous Lantern fish gliding along drop-offs and deeper channels to intrigue the player.
        for &(lx, ly, lz, hx, hz, lh, ls) in &[
            (
                3.95_f32, -1.65_f32, -3.35_f32, 4.4_f32, -3.8_f32, -0.72_f32, 1.04_f32,
            ),
            (-4.45, -1.92, -2.65, -4.8, -2.9, 1.15, 0.96),
            (
                basin.center.x - 2.35,
                -2.45,
                basin.center.y + 1.95,
                basin.center.x - 1.6,
                basin.center.y + 1.4,
                0.42,
                1.08,
            ),
        ] {
            self.shoal.spawn_native(
                &mut self.rng,
                CreatureKind::Lantern,
                Vec3::new(lx, ly, lz),
                Vec2::new(hx, hz),
                cell,
                lh,
                ls,
                1.0,
            );
        }

        let deep_y = (bed_y(basin.center) + 1.45).clamp(-6.8, -3.4);
        self.shoal.spawn_native(
            &mut self.rng,
            CreatureKind::Leviathan,
            Vec3::new(basin.center.x + 0.85, deep_y, basin.center.y - 0.55),
            basin.center,
            cell,
            1.2,
            1.08,
            1.0,
        );

        // Grounded miniature-biome landmarks across cell (0, 0):
        // sunlit river cobbles, driftwood arches, terraced shale ledges, and deep lantern grotto arches.
        let initial_props = [
            // LotusShallows cove framing the starting shoal
            PropSeed {
                pos: (-2.05, 1.10),
                yaw: 0.45,
                scale: 0.95,
                kind: EnvPropKind::RiverBoulders,
            },
            PropSeed {
                pos: (2.45, -1.55),
                yaw: -0.72,
                scale: 1.02,
                kind: EnvPropKind::SunkenDriftwood,
            },
            PropSeed {
                pos: (0.85, 2.55),
                yaw: 1.85,
                scale: 0.88,
                kind: EnvPropKind::RiverBoulders,
            },
            // ReedMeadow driftwood & mossy boulder flats
            PropSeed {
                pos: (-3.55, 2.25),
                yaw: 1.15,
                scale: 1.08,
                kind: EnvPropKind::SunkenDriftwood,
            },
            PropSeed {
                pos: (3.75, 2.35),
                yaw: 2.40,
                scale: 1.05,
                kind: EnvPropKind::RiverBoulders,
            },
            // EelgrassTerrace drop-off stone ledges
            PropSeed {
                pos: (4.15, -2.65),
                yaw: -0.55,
                scale: 1.06,
                kind: EnvPropKind::SteppedStones,
            },
            PropSeed {
                pos: (6.15, -4.45),
                yaw: 0.78,
                scale: 1.16,
                kind: EnvPropKind::SteppedStones,
            },
            // LanternGrotto channel stone arches (haunts of luminous Lantern fish!)
            PropSeed {
                pos: (-4.45, -3.15),
                yaw: 0.92,
                scale: 1.08,
                kind: EnvPropKind::GrottoArch,
            },
            PropSeed {
                pos: (2.15, -6.15),
                yaw: -1.35,
                scale: 1.12,
                kind: EnvPropKind::GrottoArch,
            },
            // BasinSanctuary approach waystones framing the Spiral Basin rim
            PropSeed {
                pos: (6.85, -6.45),
                yaw: 0.32,
                scale: 1.14,
                kind: EnvPropKind::SteppedStones,
            },
            PropSeed {
                pos: (9.95, -5.65),
                yaw: 2.15,
                scale: 1.12,
                kind: EnvPropKind::GrottoArch,
            },
        ];
        for prop in initial_props {
            let p_xz = Vec2::new(prop.pos.0, prop.pos.1);
            self.flora.push_env_prop_capped(
                EnvProp {
                    pos_xz: p_xz,
                    cell,
                    kind: prop.kind,
                    biome: biome_at_with_basin(p_xz, basin),
                    yaw: prop.yaw,
                    scale: prop.scale,
                    pulse: 0.0,
                },
                Vec2::ZERO,
            );
        }

        // Thriving stratified miniature-biome flora across cell (0, 0):
        // floating lotus pads + duckweed, sunlit cattails & water-fern groundcover,
        // mid-shelf hornwort, terraced river-fans & eelgrass, and deep glowing spore-pods.
        let initial_flora = [
            // LotusShallows: Lotus Lily Pads + Kelp + Duckweed drifts
            FloraSeed {
                pos: (-1.75, -1.35),
                kelp_off: (0.42, 0.35),
                yaw: 0.65,
                scale: 0.94,
                bloom: 0.32,
                flora: FloraKind::Kelp,
                has_lily_pad: true,
                has_duckweed: true,
            },
            FloraSeed {
                pos: (2.25, 1.85),
                kelp_off: (-0.38, 0.34),
                yaw: 2.25,
                scale: 1.02,
                bloom: 0.26,
                flora: FloraKind::Kelp,
                has_lily_pad: true,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (3.85, -5.85),
                kelp_off: (0.45, -0.30),
                yaw: -0.85,
                scale: 0.96,
                bloom: 0.24,
                flora: FloraKind::Kelp,
                has_lily_pad: true,
                has_duckweed: true,
            },
            // Sunlit shoal & driftwood groundcover: low rosette WaterFerns
            FloraSeed {
                pos: (-1.58, 1.48),
                kelp_off: (0.0, 0.0),
                yaw: 0.35,
                scale: 1.05,
                bloom: 0.28,
                flora: FloraKind::WaterFern,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (1.95, -1.22),
                kelp_off: (0.0, 0.0),
                yaw: 2.10,
                scale: 0.96,
                bloom: 0.26,
                flora: FloraKind::WaterFern,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (1.32, 2.22),
                kelp_off: (0.0, 0.0),
                yaw: -0.95,
                scale: 1.02,
                bloom: 0.25,
                flora: FloraKind::WaterFern,
                has_lily_pad: false,
                has_duckweed: true,
            },
            FloraSeed {
                pos: (-3.15, 2.55),
                kelp_off: (0.0, 0.0),
                yaw: 1.45,
                scale: 1.12,
                bloom: 0.26,
                flora: FloraKind::WaterFern,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (3.42, 2.65),
                kelp_off: (0.0, 0.0),
                yaw: 0.60,
                scale: 1.08,
                bloom: 0.24,
                flora: FloraKind::WaterFern,
                has_lily_pad: false,
                has_duckweed: false,
            },
            // Sunlit shoal gravel bars: emergent Cattail / Sedge reeds
            FloraSeed {
                pos: (-2.85, 1.55),
                kelp_off: (0.0, 0.0),
                yaw: 1.10,
                scale: 1.04,
                bloom: 0.25,
                flora: FloraKind::Cattail,
                has_lily_pad: false,
                has_duckweed: true,
            },
            FloraSeed {
                pos: (1.65, -2.55),
                kelp_off: (0.0, 0.0),
                yaw: -0.45,
                scale: 0.94,
                bloom: 0.22,
                flora: FloraKind::Cattail,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (-0.95, 2.95),
                kelp_off: (0.0, 0.0),
                yaw: 2.55,
                scale: 1.08,
                bloom: 0.26,
                flora: FloraKind::Cattail,
                has_lily_pad: false,
                has_duckweed: true,
            },
            // Mid-depth ReedMeadow & shoal transitions: feathery Hornwort spires
            FloraSeed {
                pos: (-3.45, -0.55),
                kelp_off: (0.0, 0.0),
                yaw: 0.35,
                scale: 1.02,
                bloom: 0.28,
                flora: FloraKind::Hornwort,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (3.15, -0.45),
                kelp_off: (0.0, 0.0),
                yaw: 1.95,
                scale: 1.10,
                bloom: 0.24,
                flora: FloraKind::Hornwort,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (0.45, -3.95),
                kelp_off: (0.0, 0.0),
                yaw: -1.25,
                scale: 0.98,
                bloom: 0.26,
                flora: FloraKind::Hornwort,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (-2.25, -3.65),
                kelp_off: (0.0, 0.0),
                yaw: 0.88,
                scale: 1.06,
                bloom: 0.25,
                flora: FloraKind::Hornwort,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (-4.05, 1.85),
                kelp_off: (0.0, 0.0),
                yaw: 2.35,
                scale: 1.06,
                bloom: 0.26,
                flora: FloraKind::Hornwort,
                has_lily_pad: false,
                has_duckweed: true,
            },
            // EelgrassTerrace drop-off slopes: lacy RiverFan fronds swaying in currents
            FloraSeed {
                pos: (3.72, -3.35),
                kelp_off: (0.0, 0.0),
                yaw: 0.72,
                scale: 1.05,
                bloom: 0.25,
                flora: FloraKind::RiverFan,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (5.45, -3.92),
                kelp_off: (0.0, 0.0),
                yaw: -0.92,
                scale: 1.12,
                bloom: 0.24,
                flora: FloraKind::RiverFan,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (-3.75, -3.68),
                kelp_off: (0.0, 0.0),
                yaw: 1.65,
                scale: 1.04,
                bloom: 0.24,
                flora: FloraKind::RiverFan,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (7.25, -4.15),
                kelp_off: (0.0, 0.0),
                yaw: 2.48,
                scale: 1.10,
                bloom: 0.22,
                flora: FloraKind::RiverFan,
                has_lily_pad: false,
                has_duckweed: false,
            },
            // Murky drop-off terraces & basin rim: tall swaying Eelgrass rising out of indigo depth
            FloraSeed {
                pos: (4.75, -3.15),
                kelp_off: (0.0, 0.0),
                yaw: 0.42,
                scale: 1.12,
                bloom: 0.24,
                flora: FloraKind::Eelgrass,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (5.95, -5.05),
                kelp_off: (0.0, 0.0),
                yaw: 2.15,
                scale: 1.18,
                bloom: 0.22,
                flora: FloraKind::Eelgrass,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (2.45, -6.25),
                kelp_off: (0.0, 0.0),
                yaw: -0.65,
                scale: 1.14,
                bloom: 0.22,
                flora: FloraKind::Eelgrass,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (-4.85, -2.95),
                kelp_off: (0.0, 0.0),
                yaw: 1.48,
                scale: 1.16,
                bloom: 0.22,
                flora: FloraKind::Eelgrass,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (7.85, -3.45),
                kelp_off: (0.0, 0.0),
                yaw: -1.85,
                scale: 1.20,
                bloom: 0.24,
                flora: FloraKind::Eelgrass,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (10.85, -5.85),
                kelp_off: (0.0, 0.0),
                yaw: 0.95,
                scale: 1.15,
                bloom: 0.22,
                flora: FloraKind::Eelgrass,
                has_lily_pad: false,
                has_duckweed: false,
            },
            // LanternGrotto & BasinSanctuary: bioluminescent SporePod stalks glimmering in the murk
            FloraSeed {
                pos: (-4.05, -2.62),
                kelp_off: (0.0, 0.0),
                yaw: 0.55,
                scale: 1.04,
                bloom: 0.34,
                flora: FloraKind::SporePod,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (-5.05, -3.55),
                kelp_off: (0.0, 0.0),
                yaw: 2.30,
                scale: 1.10,
                bloom: 0.30,
                flora: FloraKind::SporePod,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (2.68, -5.68),
                kelp_off: (0.0, 0.0),
                yaw: -0.78,
                scale: 1.08,
                bloom: 0.32,
                flora: FloraKind::SporePod,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (7.38, -5.92),
                kelp_off: (0.0, 0.0),
                yaw: 1.15,
                scale: 1.14,
                bloom: 0.35,
                flora: FloraKind::SporePod,
                has_lily_pad: false,
                has_duckweed: false,
            },
            FloraSeed {
                pos: (10.32, -6.25),
                kelp_off: (0.0, 0.0),
                yaw: -1.95,
                scale: 1.12,
                bloom: 0.32,
                flora: FloraKind::SporePod,
                has_lily_pad: false,
                has_duckweed: false,
            },
        ];
        for seed in initial_flora {
            let pos_xz = Vec2::new(seed.pos.0, seed.pos.1);
            self.flora.push_habitat_capped(
                PondHabitat {
                    pos_xz,
                    kelp_offset_xz: Vec2::new(seed.kelp_off.0, seed.kelp_off.1),
                    cell,
                    biome: biome_at_with_basin(pos_xz, basin),
                    yaw: seed.yaw,
                    scale: seed.scale,
                    rise: 1.0,
                    age: 5.0,
                    bob: 0.0,
                    bob_vel: 0.0,
                    pulse: 0.0,
                    bloom: seed.bloom,
                    flora: seed.flora,
                    has_lily_pad: seed.has_lily_pad,
                    has_duckweed: seed.has_duckweed,
                },
                Vec2::ZERO,
            );
        }

        // Ancient Sunken Relics half-buried along shelves and channels of cell (0, 0):
        // dormant until harmonized by their attuned rite, a resonant rite, or calm vigil.
        let initial_relics = [
            (
                (-3.25_f32, -2.15_f32),
                RelicKind::SunkenObelisk,
                0.58_f32,
                1.02_f32,
                Rite::Hearth,
            ),
            (
                (4.85, -5.35),
                RelicKind::SunkenGate,
                -0.78,
                1.08,
                Rite::DeepBell,
            ),
            (
                (-0.85, 4.95),
                RelicKind::TideDial,
                1.32,
                1.04,
                Rite::Current,
            ),
        ];
        for (idx, &((rx, rz), kind, yaw, scale, attuned_rite)) in
            (0u32..).zip(initial_relics.iter())
        {
            let id = Self::relic_id(cell, idx);
            let awakened = self.reliquary.awakened_ids.contains(&id);
            self.reliquary.push_capped(
                SunkenRelic {
                    id,
                    pos_xz: Vec2::new(rx, rz),
                    cell,
                    kind,
                    yaw,
                    scale,
                    attuned_rite,
                    awakened,
                    awake_glow: if awakened { 1.0 } else { 0.0 },
                    pulse: 0.0,
                    reveal: if awakened { 1.0 } else { 0.0 },
                    stillness_charge: if awakened { 1.0 } else { 0.0 },
                },
                Vec2::ZERO,
            );
        }
    }
}
