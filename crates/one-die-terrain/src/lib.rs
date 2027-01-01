//! Continuous analytical bathymetry, Spiral Basin weird attractors, and living water-skin swells.
//!
//! **Published Language note:** `bed_y_with_basin` and `surface_height` are mirrored in
//! `one-die-render-webgl`'s `scene.vert.glsl` so GPU terrain/surface displacement stays
//! geometrically locked to the simulation's contact and ecology fields.

use glam::{Vec2, Vec3};

/// Propagation speed of a water-skin tap wave in world units per second.
/// Must match `TABLE_WAVE_SPEED` in `shaders/scene.frag.glsl`.
pub const TABLE_WAVE_SPEED: f32 = 5.2;
/// Lifetime of a water-skin tap wave in seconds.
pub const TABLE_WAVE_MAX_AGE: f32 = 2.6;

/// Nominal shallow floor depth near the starting sunlit shoal.
pub const SHALLOW_BED_Y: f32 = -1.85;
/// Deepest abyssal floor depth inside a Spiral Basin eye (beyond passive optical visibility).
pub const DEEP_BASIN_BED_Y: f32 = -8.60;
/// World cell spacing for infinite deterministic Spiral Basins.
pub const BASIN_CELL_SIZE: f32 = 28.0;

/// A procedural deep Spiral Basin weird attractor resting beneath the water-skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpiralBasin {
    /// Deterministic cell coordinate `(cx, cz)` uniquely identifying this basin.
    pub cell: (i32, i32),
    /// World-space horizontal center of the basin's Quiet Eye.
    pub center: Vec2,
    /// Radius of the calm Quiet Eye (`~1.9..2.3` world units).
    pub eye_radius: f32,
    /// Chirality of the spiral swirl (`+1.0` or `-1.0`).
    pub spin: f32,
}

impl SpiralBasin {
    /// Unique stable identifier for tracking basin awakenings across an infinite pond.
    #[must_use]
    pub fn id(&self) -> u64 {
        let a = i64::from(self.cell.0)
            .cast_unsigned()
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let b = i64::from(self.cell.1)
            .cast_unsigned()
            .wrapping_mul(0xBF58_476D_1CE4_E5B9);
        a ^ b.rotate_left(27) ^ 0xA5A5_5A5A_1234_5678
    }
}

/// Sampled push-and-pull weird attractor field at a horizontal point on or beneath the water-skin.
#[derive(Clone, Copy, Debug)]
pub struct AttractorSample {
    /// Nearest Spiral Basin influencing this location.
    pub basin: SpiralBasin,
    /// Horizontal distance from `pos_xz` to `basin.center`.
    pub dist_to_basin: f32,
    /// Smooth ambient + orbital current vector in XZ world units / sec.
    /// Pulls gently inward in the outer ring, swirls tangentially along the rim, and calms inside the eye.
    pub flow_xz: Vec2,
    /// Soft outward radial push along the inner rim that deflects fast, impatient motion into orbits (`0..1`).
    pub rim_push: f32,
    /// Soft inward pull strength in the outer approach ring (`0..1`).
    pub outer_pull: f32,
    /// `0..1` smooth membership inside the basin's Quiet Eye.
    pub in_eye: f32,
}

/// Distinct miniature freshwater biomes emerging organically across depth bands and regional shifts.
///
/// **Published Language note:** `biome_climate` is mirrored in `one-die-render-webgl`'s
/// `scene.frag.glsl` so lakebed ground textures, pebble bars, mossy flats, and grotto lichen match
/// the simulation's ecological biomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiomeKind {
    /// Sunlit warm pebble & lotus-pad shallows with cattails, water ferns, and basking river stones.
    LotusShallows,
    /// Lush mid-shallow driftwood flats & mossy meadows carpeted with hornwort, water ferns, and reeds.
    ReedMeadow,
    /// Current-swept terraced drop-off banks draped in tall eelgrass ribbons, kelp, and lacy river fans.
    EelgrassTerrace,
    /// Sheltered murky channels & stone overhangs softly lit by bioluminescent spore-pods and Lantern fish.
    LanternGrotto,
    /// Deep sacred Spiral Basin collar & Quiet Eye ringed by ancient stones, spore-reeds, and orbiting dust.
    BasinSanctuary,
}

fn hash21(x: f32, z: f32) -> f32 {
    let mut px = (x * 123.34).fract();
    let mut pz = (z * 456.21).fract();
    if px < 0.0 {
        px += 1.0;
    }
    if pz < 0.0 {
        pz += 1.0;
    }
    let d = px * (px + 45.32) + pz * (pz + 45.32);
    px += d;
    pz += d;
    let v = (px * pz).fract();
    if v < 0.0 {
        v + 1.0
    } else {
        v
    }
}

fn value_noise(pos: Vec2) -> f32 {
    let cell = pos.floor();
    let frac = pos - cell;
    let smooth = frac * frac * (Vec2::splat(3.0) - frac * 2.0);
    let c00 = hash21(cell.x, cell.y);
    let c10 = hash21(cell.x + 1.0, cell.y);
    let c01 = hash21(cell.x, cell.y + 1.0);
    let c11 = hash21(cell.x + 1.0, cell.y + 1.0);
    let bottom = c00 + (c10 - c00) * smooth.x;
    let top = c01 + (c11 - c01) * smooth.x;
    bottom + (top - bottom) * smooth.y
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Deterministic basin inside macro-cell `(cx, cz)`.
///
/// Cell `(0, 0)` always places the first Spiral Basin ~11.6 units away from the starting sunlit
/// shallows so a wandering player discovers a drop-off and basin within ~10-15 natural rolls.
#[must_use]
pub fn basin_in_cell(cx: i32, cz: i32) -> SpiralBasin {
    if cx == 0 && cz == 0 {
        return SpiralBasin {
            cell: (0, 0),
            center: Vec2::new(8.6, -7.8),
            eye_radius: 2.15,
            spin: 1.0,
        };
    }

    let fx = cx as f32;
    let fz = cz as f32;
    let jx = (hash21(fx * 3.17 + 1.9, fz * 5.41 + 2.3) - 0.5) * (BASIN_CELL_SIZE * 0.44);
    let jz = (hash21(fx * 7.13 + 9.1, fz * 2.71 + 4.7) - 0.5) * (BASIN_CELL_SIZE * 0.44);
    let center = Vec2::new(fx * BASIN_CELL_SIZE + jx, fz * BASIN_CELL_SIZE + jz);
    let eye_radius = 1.95 + hash21(fx * 11.3 + 0.7, fz * 6.9 + 5.1) * 0.40;
    let spin = if hash21(fx * 4.7 + 8.3, fz * 9.2 + 1.1) > 0.5 {
        1.0
    } else {
        -1.0
    };

    SpiralBasin {
        cell: (cx, cz),
        center,
        eye_radius,
        spin,
    }
}

/// Finds the nearest Spiral Basin to `pos_xz` across the infinite pond.
#[must_use]
pub fn nearest_basin(pos_xz: Vec2) -> SpiralBasin {
    let (cell_x, cell_z) = cell_coords(pos_xz);

    let mut best = basin_in_cell(cell_x, cell_z);
    let mut best_d2 = pos_xz.distance_squared(best.center);

    for dz in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dz == 0 {
                continue;
            }
            let cand = basin_in_cell(cell_x + dx, cell_z + dz);
            let d2 = pos_xz.distance_squared(cand.center);
            if d2 < best_d2 {
                best = cand;
                best_d2 = d2;
            }
        }
    }

    best
}

/// Continuous analytical lakebed elevation `y` (negative below the `y = 0` water-skin).
/// Matches the vertex & per-fragment bathymetry formula in `scene.vert.glsl` and `scene.frag.glsl`!
///
/// - Sunlit gravel/sand shoals (`-1.50` to `-2.35`): starting shelf and braided bars.
/// - Stepped terraced drop-offs (`-2.35` to `-5.40`): dramatic cut shelves & meandering channels.
/// - Murky abyssal sumps & Spiral Basins (`-5.40` to `-8.60`): plunging beyond passive optical reach.
#[must_use]
pub fn bed_y_with_basin(pos_xz: Vec2, basin: SpiralBasin) -> f32 {
    // Domain-warp horizontal coordinates so shoals and shelves meander like a natural lake/moat bed.
    let warp_x = (pos_xz.y * 0.125 + 0.6).sin() * 1.85 + (pos_xz.x * 0.082 - 1.3).cos() * 1.15;
    let warp_z = (pos_xz.x * 0.118 - 0.9).cos() * 1.85 + (pos_xz.y * 0.091 + 0.7).sin() * 1.15;
    let wp = Vec2::new(pos_xz.x + warp_x, pos_xz.y + warp_z);

    // Broad organic macro-bathymetry across shoal plateaus and sunken flats.
    let w1 = (wp.x * 0.135 + wp.y * 0.075 + 0.4).sin() * (wp.y * 0.125 - wp.x * 0.068 + 1.1).cos();
    let w2 = (wp.x * 0.25 - wp.y * 0.21 + 2.3).sin() * 0.55
        + (wp.x * 0.105 + wp.y * 0.28 - 0.8).cos() * 0.45;
    let raw = 0.5 + 0.36 * w1 + 0.20 * w2;

    // Sculpt into crisp 3-tier terraced drop-off shelves instead of smooth sine hills.
    let shelf = smoothstep(0.24, 0.78, raw);
    let st = shelf * 3.0;
    let si = st.floor();
    let sf = st - si;
    let terraced = (si + smoothstep(0.20, 0.80, sf)) / 3.0;
    let mut y = -1.78 - terraced * 3.10;

    // Carve winding submerged lake channels / moat trenches with distinct steep banks.
    let ch_phase = (pos_xz.x * 0.102 - pos_xz.y * 0.086 + 0.55)
        + (pos_xz.y * 0.074 + pos_xz.x * 0.042 + 0.9).sin() * 1.35
        + (pos_xz.x * 0.185 + pos_xz.y * 0.155 - 1.2).cos() * 0.38;
    let ch_ridge = ch_phase.sin().abs();
    let channel_cut = 1.0 - smoothstep(0.06, 0.38, ch_ridge);
    // Subtle raised natural levee / gravel lip flanking the deep channel cut.
    let channel_bank = (-(ch_ridge - 0.44).powi(2) / (0.16 * 0.16)).exp() * 0.24;
    y += channel_bank;
    y -= channel_cut * 2.25;

    // Guarantee a welcoming sunlit shallow gravel shoal around the starting origin (radius ~4.5),
    // dropping cleanly into darker shelf water just a few rolls away.
    let origin_d = pos_xz.length();
    let start_shoal = 1.0 - smoothstep(2.9, 6.8, origin_d);
    y = y + (-1.92 - y) * start_shoal * 0.90;

    // Carve the deep Spiral Basin abyss with a dramatic terraced rim collar and steep inner plunge.
    let bd = pos_xz.distance(basin.center);
    let outer_bowl = 1.0 - smoothstep(basin.eye_radius * 1.45, basin.eye_radius * 4.35, bd);
    let inner_pit = 1.0 - smoothstep(basin.eye_radius * 0.42, basin.eye_radius * 1.85, bd);
    let rim_bump =
        (-(bd - basin.eye_radius * 3.20).powi(2) / (basin.eye_radius * 1.05).powi(2)).exp() * 0.46;
    y += rim_bump;
    y -= outer_bowl * 2.55 + inner_pit * 2.15;

    // Multi-scale silt mounds & river-bar irregularity so the bed never feels mathematically sterile.
    let mound = (wp.x * 0.54 + 0.4).sin() * (wp.y * 0.49 - 0.8).cos() * 0.14;
    let ripple = (pos_xz.x * 1.15 + pos_xz.y * 0.62 + 0.7).sin()
        * (pos_xz.y * 1.02 - pos_xz.x * 0.58 - 1.2).cos()
        * 0.065;
    (y + mound + ripple).clamp(DEEP_BASIN_BED_Y, -1.45)
}

/// Convenience wrapper sampling `bed_y` using the nearest Spiral Basin.
#[must_use]
pub fn bed_y(pos_xz: Vec2) -> f32 {
    let basin = nearest_basin(pos_xz);
    bed_y_with_basin(pos_xz, basin)
}

/// Normalized depth metric at `pos_xz`: `0.0` = sunlit shallows (`y >= -1.85`), `1.0` = abyssal basin (`y <= -8.1`).
#[must_use]
pub fn depth_norm(pos_xz: Vec2) -> f32 {
    let y = bed_y(pos_xz);
    ((-y - 1.85) / 6.25).clamp(0.0, 1.0)
}

/// Smooth organic `[0.0, 1.0]` miniature-biome variation field (mirrored in `scene.frag.glsl`).
#[must_use]
pub fn biome_climate(pos_xz: Vec2) -> f32 {
    let wx = pos_xz.x + (pos_xz.y * 0.14 + 0.8).sin() * 1.65;
    let wz = pos_xz.y + (pos_xz.x * 0.13 - 0.5).cos() * 1.65;
    let s1 = (wx * 0.165 + wz * 0.115 + 0.35).sin();
    let s2 = (wx * 0.095 - wz * 0.185 + 1.45).cos();
    (0.5 + 0.30 * s1 + 0.22 * s2).clamp(0.0, 1.0)
}

/// Evaluates the miniature underwater biome at `pos_xz` given its nearest [`SpiralBasin`].
#[must_use]
pub fn biome_at_with_basin(pos_xz: Vec2, basin: SpiralBasin) -> BiomeKind {
    let bd = pos_xz.distance(basin.center);
    if bd < basin.eye_radius * 2.55 {
        return BiomeKind::BasinSanctuary;
    }

    let y = bed_y_with_basin(pos_xz, basin);
    let dn = ((-y - 1.85) / 6.25).clamp(0.0, 1.0);
    let climate = biome_climate(pos_xz);

    if dn < 0.22 {
        if pos_xz.length() < 3.6 || climate < 0.50 {
            BiomeKind::LotusShallows
        } else {
            BiomeKind::ReedMeadow
        }
    } else if dn < 0.46 {
        if climate < 0.36 {
            BiomeKind::ReedMeadow
        } else if climate < 0.72 {
            BiomeKind::EelgrassTerrace
        } else {
            BiomeKind::LanternGrotto
        }
    } else if climate < 0.42 {
        BiomeKind::EelgrassTerrace
    } else {
        BiomeKind::LanternGrotto
    }
}

/// Convenience wrapper sampling [`BiomeKind`] using the nearest [`SpiralBasin`].
#[must_use]
pub fn biome_at(pos_xz: Vec2) -> BiomeKind {
    let basin = nearest_basin(pos_xz);
    biome_at_with_basin(pos_xz, basin)
}

/// Spatial gradient `∇bed_y(x, z)` pointing toward *shallower* water.
/// Its magnitude spikes sharply along submerged drop-offs so koi can sense and pace along shelves!
#[must_use]
pub fn bed_gradient(pos_xz: Vec2) -> Vec2 {
    let eps = 0.35;
    let basin = nearest_basin(pos_xz);
    let gx = (bed_y_with_basin(pos_xz + Vec2::new(eps, 0.0), basin)
        - bed_y_with_basin(pos_xz - Vec2::new(eps, 0.0), basin))
        / (2.0 * eps);
    let gz = (bed_y_with_basin(pos_xz + Vec2::new(0.0, eps), basin)
        - bed_y_with_basin(pos_xz - Vec2::new(0.0, eps), basin))
        / (2.0 * eps);
    Vec2::new(gx, gz)
}

/// Evaluates the weird-attractor push-and-pull flow field at `pos_xz`.
#[must_use]
pub fn attractor_flow(pos_xz: Vec2, time: f32) -> AttractorSample {
    let basin = nearest_basin(pos_xz);
    let to_center = basin.center - pos_xz;
    let dist = to_center.length();
    let inward = if dist > 1e-4 {
        to_center / dist
    } else {
        Vec2::X
    };
    let tangent = Vec2::new(-inward.y, inward.x) * basin.spin;

    // Gentle meandering ambient silk-drift across the whole pond.
    let drift_angle = (pos_xz.x * 0.09 + time * 0.06).sin() * 1.4
        + (pos_xz.y * 0.08 - time * 0.045).cos() * 1.2
        + 0.45;
    let ambient = Vec2::new(drift_angle.cos(), drift_angle.sin()) * 0.12;

    // Outer approach ring: soft inward-curling spiral pull (dist ~ 4.2..13.5).
    let outer_enter = smoothstep(basin.eye_radius * 1.35, basin.eye_radius * 2.55, dist);
    let outer_fade = 1.0 - smoothstep(basin.eye_radius * 3.8, basin.eye_radius * 6.5, dist);
    let outer_pull = outer_enter * outer_fade;

    // Inner orbital rim: tangential swirl + soft radial push against fast entry (dist ~ 1.7..4.6).
    let rim_peak =
        (-(dist - basin.eye_radius * 1.42).powi(2) / (basin.eye_radius * 0.72).powi(2)).exp();

    // Quiet Eye: dead calm mirror center (dist < eye_radius).
    let in_eye = 1.0 - smoothstep(basin.eye_radius * 0.55, basin.eye_radius * 1.12, dist);

    // Combine into a graceful non-linear weird-attractor orbit vector.
    let spiral_in = inward * (outer_pull * 0.56) + tangent * (outer_pull * 0.42 + rim_peak * 0.78);
    // Gentle counter-push on the inner rim when not yet settled into the eye.
    let rim_out = -inward * (rim_peak * 0.24);
    let flow_xz = (ambient * (1.0 - in_eye * 0.85) + spiral_in + rim_out) * (1.0 - in_eye * 0.88);

    AttractorSample {
        basin,
        dist_to_basin: dist,
        flow_xz,
        rim_push: rim_peak,
        outer_pull,
        in_eye,
    }
}

/// Living water-skin vertical swell height `y` around `0.0`.
///
/// Gentle and organic so the resting die visibly breathes on surface tension; flattens to
/// mirror-calm inside a Spiral Basin's Quiet Eye and grows slightly choppier when rushed.
#[must_use]
pub fn surface_height(pos_xz: Vec2, time: f32, calmness: f32) -> f32 {
    let basin = nearest_basin(pos_xz);
    let bd = pos_xz.distance(basin.center);
    let in_eye = 1.0 - smoothstep(basin.eye_radius * 0.45, basin.eye_radius * 1.15, bd);
    let agitation = 1.0 - calmness.clamp(0.0, 1.0);

    // Slow primary aqueous breath + cross-swell weft.
    let swell1 = (pos_xz.x * 0.48 + pos_xz.y * 0.31 + time * 1.15).sin();
    let swell2 = (pos_xz.x * -0.34 + pos_xz.y * 0.56 - time * 0.88).cos();
    let chop = (pos_xz.x * 1.35 - pos_xz.y * 1.18 + time * 2.9).sin() * agitation * 0.45;

    // Subtle concentric spiral ridge along the basin rim.
    let rim_ring = (-(bd - basin.eye_radius * 1.55).powi(2) / (basin.eye_radius * 1.1).powi(2))
        .exp()
        * (bd * 2.4 - time * 1.55).sin()
        * 0.35;

    let amp = (0.022 + agitation * 0.016) * (1.0 - in_eye * 0.78);
    (swell1 * 0.52 + swell2 * 0.38 + chop + rim_ring) * amp
}

/// Approximate upward unit normal of the living water-skin at `(pos_xz, time)`.
#[must_use]
pub fn surface_normal(pos_xz: Vec2, time: f32, calmness: f32) -> Vec3 {
    let eps = 0.18;
    let hx = (surface_height(pos_xz + Vec2::new(eps, 0.0), time, calmness)
        - surface_height(pos_xz - Vec2::new(eps, 0.0), time, calmness))
        / (2.0 * eps);
    let hz = (surface_height(pos_xz + Vec2::new(0.0, eps), time, calmness)
        - surface_height(pos_xz - Vec2::new(0.0, eps), time, calmness))
        / (2.0 * eps);
    // Keep surface tilt subtle so the die never looks jittery, just gently cradled on swells.
    Vec3::new(-hx * 1.4, 1.0, -hz * 1.4).normalize()
}

/// Subtle organic noise helper exported for world-space micro-variations.
#[must_use]
pub fn organic_field_noise(pos_xz: Vec2) -> f32 {
    let n1 = value_noise(pos_xz * 0.35);
    let n2 = value_noise(pos_xz * 0.85 + Vec2::new(7.3, 13.1));
    n1 * 0.65 + n2 * 0.35
}

/// Macro-region cell coordinates containing `pos_xz` (aligned with `BASIN_CELL_SIZE`).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "world XZ positions stay well within i32 macro-cell bounds"
)]
pub fn cell_coords(pos_xz: Vec2) -> (i32, i32) {
    (
        (pos_xz.x / BASIN_CELL_SIZE).round() as i32,
        (pos_xz.y / BASIN_CELL_SIZE).round() as i32,
    )
}

/// Deterministic uniform `[0.0, 1.0)` value for placing native pond life in macro-cell `(cx, cz)`.
#[must_use]
pub fn region_hash(cx: i32, cz: i32, salt: u32) -> f32 {
    let mut z = i64::from(cx)
        .cast_unsigned()
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(
            i64::from(cz)
                .cast_unsigned()
                .wrapping_mul(0xBF58_476D_1CE4_E5B9),
        )
        .wrapping_add(u64::from(salt).wrapping_mul(0x94D0_49BB_1331_11EB))
        ^ 0x51A7_C0DE_1234_5678;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f32) / ((1u32 << 24) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_is_welcoming_sunlit_shallows() {
        let y0 = bed_y(Vec2::ZERO);
        assert!(
            (-2.55..=-1.75).contains(&y0),
            "origin should be shallow sunlit shelf, got {y0}"
        );
        assert!(
            depth_norm(Vec2::ZERO) < 0.20,
            "origin depth_norm should be shallow, got {}",
            depth_norm(Vec2::ZERO)
        );
    }

    #[test]
    fn first_spiral_basin_is_deep_and_reachable() {
        let b0 = nearest_basin(Vec2::ZERO);
        assert_eq!(b0.cell, (0, 0));
        let dist = b0.center.length();
        assert!(
            (9.0..=15.0).contains(&dist),
            "first basin should be a rewarding wander away, got {dist}"
        );
        let center_y = bed_y(b0.center);
        assert!(
            center_y < -5.0,
            "spiral basin eye should drop into deep indigo water, got {center_y}"
        );
        assert!(
            depth_norm(b0.center) > 0.80,
            "spiral basin center should register as deep, got {}",
            depth_norm(b0.center)
        );
    }

    #[test]
    fn basin_weird_attractor_pulls_outer_orbits_rim_and_calms_eye() {
        let b0 = basin_in_cell(0, 0);

        let outer_pos = b0.center + Vec2::new(b0.eye_radius * 3.1, 0.0);
        let outer = attractor_flow(outer_pos, 1.0);
        assert!(
            outer.outer_pull > 0.25,
            "outer ring should pull gently inward: {outer:?}"
        );
        assert!(outer.in_eye < 0.05);

        let rim_pos = b0.center + Vec2::new(b0.eye_radius * 1.42, 0.0);
        let rim = attractor_flow(rim_pos, 1.0);
        assert!(
            rim.rim_push > 0.80,
            "inner rim should provide soft orbital push: {rim:?}"
        );
        assert!(
            rim.flow_xz.y.abs() > rim.flow_xz.x.abs(),
            "rim flow should be predominantly tangential swirl: {:?}",
            rim.flow_xz
        );

        let eye = attractor_flow(b0.center, 1.0);
        assert!(eye.in_eye > 0.95);
        assert!(
            eye.flow_xz.length() < 0.05,
            "quiet eye flow should be calm, got {}",
            eye.flow_xz.length()
        );
    }

    #[test]
    fn drop_off_slope_is_detectable_by_creatures() {
        let b0 = basin_in_cell(0, 0);
        let dir = b0.center.normalize();
        let mut max_grad = 0.0_f32;
        for step in 1..40 {
            let p = dir * (step as f32 * 0.35);
            max_grad = max_grad.max(bed_gradient(p).length());
        }
        assert!(
            max_grad > 0.35,
            "should have a clear underwater drop-off gradient along approach, max={max_grad}"
        );
    }

    #[test]
    fn surface_swell_is_gentle_and_flattens_in_eye() {
        let b0 = basin_in_cell(0, 0);
        let mut max_open = 0.0_f32;
        let mut max_eye = 0.0_f32;
        for k in 0..40 {
            let t = k as f32 * 0.25;
            max_open = max_open.max(surface_height(Vec2::new(1.5, -1.2), t, 0.7).abs());
            max_eye = max_eye.max(surface_height(b0.center, t, 0.7).abs());
        }
        assert!(
            max_open > 0.008 && max_open < 0.055,
            "open swell={max_open}"
        );
        assert!(
            max_eye < max_open * 0.5,
            "eye should be much calmer: eye={max_eye}, open={max_open}"
        );
    }

    #[test]
    fn abyssal_basin_and_carved_channels_span_wide_depth_range() {
        let b0 = basin_in_cell(0, 0);
        let eye_y = bed_y(b0.center);
        assert!(
            eye_y < -6.8,
            "spiral basin should plunge deep into murky extinction, got {eye_y}"
        );

        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for iz in -12..=12 {
            for ix in -12..=12 {
                let p = Vec2::new(ix as f32 * 1.4, iz as f32 * 1.4);
                let y = bed_y(p);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        assert!(
            max_y > -2.1 && min_y < -6.0,
            "lakebed should span sunlit shallows to deep murky cuts: [{min_y}, {max_y}]"
        );
    }

    #[test]
    fn miniature_biomes_span_all_five_habitats_within_initial_region() {
        assert_eq!(biome_at(Vec2::ZERO), BiomeKind::LotusShallows);
        let b0 = basin_in_cell(0, 0);
        assert_eq!(biome_at(b0.center), BiomeKind::BasinSanctuary);

        let mut saw_lotus = false;
        let mut saw_meadow = false;
        let mut saw_terrace = false;
        let mut saw_grotto = false;
        let mut saw_sanctuary = false;

        for iz in -10..=10 {
            for ix in -10..=10 {
                let p = Vec2::new(ix as f32 * 1.4, iz as f32 * 1.4);
                match biome_at(p) {
                    BiomeKind::LotusShallows => saw_lotus = true,
                    BiomeKind::ReedMeadow => saw_meadow = true,
                    BiomeKind::EelgrassTerrace => saw_terrace = true,
                    BiomeKind::LanternGrotto => saw_grotto = true,
                    BiomeKind::BasinSanctuary => saw_sanctuary = true,
                }
            }
        }
        assert!(
            saw_lotus && saw_meadow && saw_terrace && saw_grotto && saw_sanctuary,
            "expected all 5 miniature biomes in initial region: lotus={saw_lotus}, meadow={saw_meadow}, terrace={saw_terrace}, grotto={saw_grotto}, sanctuary={saw_sanctuary}"
        );
    }
}
