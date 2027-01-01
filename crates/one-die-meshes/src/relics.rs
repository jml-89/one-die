//! Sunken Relic monuments.

use glam::Vec3;

use crate::builder::MeshBuilder;
use crate::materials::{MAT_CHARCOAL, MAT_COBALT, MAT_RELIC_CORE, MAT_STOCK};
use crate::mesh::CpuMesh;

/// Helper emitting an oriented faceted 4-sided stone beam between `a` and `b` with half-widths `(hw, hh)`.
fn add_stone_beam(
    b: &mut MeshBuilder,
    a: Vec3,
    c: Vec3,
    hw: f32,
    hh: f32,
    side_mat: f32,
    cap_mat: f32,
) {
    let dir = (c - a).normalize_or_zero();
    if dir.length_squared() < 1e-6 {
        return;
    }
    let up_ref = if dir.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
    let right = dir.cross(up_ref).normalize();
    let up = right.cross(dir).normalize();

    let ring = |p: Vec3| {
        [
            p + up * hh - right * hw,
            p + up * hh + right * hw,
            p - up * hh + right * hw,
            p - up * hh - right * hw,
        ]
    };
    let ra = ring(a);
    let rc = ring(c);

    // 4 sides (CCW outward).
    b.quad(ra[0], rc[0], rc[1], ra[1], cap_mat);
    b.quad(ra[1], rc[1], rc[2], ra[2], side_mat);
    b.quad(ra[2], rc[2], rc[3], ra[3], side_mat);
    b.quad(ra[3], rc[3], rc[0], ra[0], side_mat);
    // End caps.
    b.quad(ra[0], ra[1], ra[2], ra[3], cap_mat);
    b.quad(rc[3], rc[2], rc[1], rc[0], cap_mat);
}

/// Ancient Sunken Relic: Tilted Carved Monolithic Obelisk rooted at `y = 0` with an inset
/// dormant/awakening ember core (`MAT_RELIC_CORE`).
#[must_use]
pub(crate) fn build_sunken_obelisk_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Wide stepped octagonal plinth anchoring the obelisk deeply into sloped silt.
    b.frustum(8, -0.18, 0.62, 0.14, 0.48, 0.20, true, true, MAT_CHARCOAL);
    b.frustum(
        4,
        0.12,
        0.42,
        0.26,
        0.34,
        std::f32::consts::FRAC_PI_4,
        true,
        true,
        MAT_COBALT,
    );

    // Slightly leaning tapered monolith shaft.
    let lean = |y: f32| Vec3::new(y * 0.11, y, -y * 0.06);
    let square_ring = |y: f32, r: f32| {
        let c = lean(y);
        [
            c + Vec3::new(-r, 0.0, -r),
            c + Vec3::new(r, 0.0, -r),
            c + Vec3::new(r, 0.0, r),
            c + Vec3::new(-r, 0.0, r),
        ]
    };

    let r0 = square_ring(0.24, 0.24);
    let r1 = square_ring(0.76, 0.19);
    let r2 = square_ring(0.92, 0.16);
    let r3 = square_ring(1.26, 0.14);
    let apex = lean(1.54);

    let mats_lower = [MAT_STOCK, MAT_COBALT, MAT_STOCK, MAT_COBALT];
    let mats_band = [MAT_CHARCOAL, MAT_CHARCOAL, MAT_CHARCOAL, MAT_CHARCOAL];
    for i in 0..4 {
        let j = (i + 1) % 4;
        b.quad(r0[j], r0[i], r1[i], r1[j], mats_lower[i]);
        b.quad(r1[j], r1[i], r2[i], r2[j], mats_band[i]);
        b.quad(r2[j], r2[i], r3[i], r3[j], mats_lower[i]);
        b.tri(r3[j], r3[i], apex, MAT_STOCK);
    }

    // Inset ember crystal facets on two faces of the carved collar + crowning mystic diamond.
    let collar_c = lean(0.84);
    b.tiny_octa(collar_c + Vec3::new(0.0, 0.0, 0.17), 0.068, MAT_RELIC_CORE);
    b.tiny_octa(collar_c + Vec3::new(0.0, 0.0, -0.17), 0.068, MAT_RELIC_CORE);
    b.tiny_octa(lean(1.66), 0.092, MAT_RELIC_CORE);

    b.build()
}

/// Ancient Sunken Relic: Half-Submerged Miniature Sanctuary Gate (Drowned Torii) rooted at `y = 0`
/// with a suspended stone-ember core hanging beneath its sweeping lintel.
#[must_use]
pub(crate) fn build_sunken_gate_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Two weathered base plinths and gently inward-leaning tapered stone pillars.
    for &sx in &[-0.58_f32, 0.58_f32] {
        let base_c = Vec3::new(sx, 0.0, 0.0);
        // Plinth block around pillar foot.
        add_stone_beam(
            &mut b,
            base_c + Vec3::new(0.0, -0.18, 0.0),
            base_c + Vec3::new(0.0, 0.22, 0.0),
            0.16,
            0.16,
            MAT_CHARCOAL,
            MAT_COBALT,
        );
        // Slightly inward-canting pillar.
        add_stone_beam(
            &mut b,
            Vec3::new(sx, 0.18, 0.0),
            Vec3::new(sx * 0.90, 1.18, 0.0),
            0.095,
            0.095,
            MAT_COBALT,
            MAT_STOCK,
        );
    }

    // Lower horizontal tie-beam (nuki).
    add_stone_beam(
        &mut b,
        Vec3::new(-0.78, 0.92, 0.0),
        Vec3::new(0.78, 0.92, 0.0),
        0.072,
        0.062,
        MAT_COBALT,
        MAT_CHARCOAL,
    );

    // Sweeping upper sanctuary lintel (kasagi) with upturned wing tips.
    add_stone_beam(
        &mut b,
        Vec3::new(-0.72, 1.18, 0.0),
        Vec3::new(0.72, 1.18, 0.0),
        0.105,
        0.088,
        MAT_CHARCOAL,
        MAT_STOCK,
    );
    add_stone_beam(
        &mut b,
        Vec3::new(-0.68, 1.18, 0.0),
        Vec3::new(-0.98, 1.30, 0.0),
        0.085,
        0.072,
        MAT_CHARCOAL,
        MAT_STOCK,
    );
    add_stone_beam(
        &mut b,
        Vec3::new(0.68, 1.18, 0.0),
        Vec3::new(0.98, 1.30, 0.0),
        0.085,
        0.072,
        MAT_CHARCOAL,
        MAT_STOCK,
    );

    // Central tablet & suspended relic ember core hanging beneath the gate.
    add_stone_beam(
        &mut b,
        Vec3::new(0.0, 0.92, 0.0),
        Vec3::new(0.0, 1.16, 0.0),
        0.065,
        0.048,
        MAT_STOCK,
        MAT_CHARCOAL,
    );
    add_stone_beam(
        &mut b,
        Vec3::new(0.0, 0.72, 0.0),
        Vec3::new(0.0, 0.92, 0.0),
        0.022,
        0.022,
        MAT_CHARCOAL,
        MAT_CHARCOAL,
    );
    b.tiny_octa(Vec3::new(0.0, 0.66, 0.0), 0.125, MAT_RELIC_CORE);

    b.build()
}

/// Ancient Sunken Relic: Tilted Concentric Stone Tide-Dial / Astrolabe rooted at `y = 0`
/// with intersecting meridian rings and a suspended heart crystal (`MAT_RELIC_CORE`).
#[must_use]
pub(crate) fn build_tide_dial_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Octagonal carved stone dais embedded into the lakebed.
    b.frustum(8, -0.18, 0.88, 0.16, 0.74, 0.19, true, true, MAT_CHARCOAL);
    b.frustum(8, 0.16, 0.68, 0.24, 0.56, 0.19, false, true, MAT_COBALT);

    // Four cardinal stone way-pegs standing on the outer dais rim.
    for i in 0..4u32 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_2 + 0.19;
        let p = Vec3::new(a.cos() * 0.62, 0.20, -a.sin() * 0.62);
        add_stone_beam(
            &mut b,
            p,
            p + Vec3::new(0.0, 0.22, 0.0),
            0.055,
            0.055,
            MAT_STOCK,
            MAT_CHARCOAL,
        );
    }

    // Two tilted intersecting meridian rings rising above the dais.
    let center = Vec3::new(0.0, 0.72, 0.0);
    let ring_r = 0.48_f32;
    let segs = 12usize;
    let tilt_a = glam::Quat::from_rotation_x(0.42) * glam::Quat::from_rotation_z(0.18);
    let tilt_b = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
        * glam::Quat::from_rotation_x(-0.34);

    for (rot, side_mat, cap_mat) in [
        (tilt_a, MAT_COBALT, MAT_STOCK),
        (tilt_b, MAT_CHARCOAL, MAT_STOCK),
    ] {
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let p0 = center + rot * Vec3::new(a0.cos() * ring_r, a0.sin() * ring_r, 0.0);
            let p1 = center + rot * Vec3::new(a1.cos() * ring_r, a1.sin() * ring_r, 0.0);
            add_stone_beam(&mut b, p0, p1, 0.042, 0.042, side_mat, cap_mat);
        }
    }

    // Diagonal gnomon axis & central suspended ember heart.
    let axis = (tilt_a * Vec3::Y).normalize();
    add_stone_beam(
        &mut b,
        center - axis * 0.56,
        center + axis * 0.56,
        0.028,
        0.028,
        MAT_CHARCOAL,
        MAT_STOCK,
    );
    b.tiny_octa(center, 0.13, MAT_RELIC_CORE);

    b.build()
}
