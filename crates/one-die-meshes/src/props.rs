//! Benthic landmark formations.

use glam::Vec3;

use crate::builder::MeshBuilder;
use crate::materials::{MAT_CHARCOAL, MAT_COBALT, MAT_LUMINOUS, MAT_STOCK, MAT_VERMILION};
use crate::mesh::CpuMesh;

/// Benthic Landmark: Clustered Smooth River Boulders & Moss Cushions (`y = 0` at pond bed).
#[must_use]
pub(crate) fn build_river_boulders_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Helper closure for a grounded multi-tier faceted river boulder at `(ox, oz)`.
    let mut add_boulder = |ox: f32, oz: f32, rx: f32, rz: f32, h: f32, yaw: f32, cap_mat: f32| {
        let sides = 6usize;
        let step = std::f32::consts::TAU / sides as f32;
        let c = Vec3::new(ox, 0.0, oz);
        let ring = |i: usize, sx: f32, sz: f32, y: f32| {
            let a = yaw + (i as f32) * step;
            let lx = a.cos() * sx;
            let lz = -a.sin() * sz;
            c + Vec3::new(lx, y, lz)
        };
        let top_c = c + Vec3::new(0.0, h, 0.0);
        for i in 0..sides {
            let next = (i + 1) % sides;
            let b0 = ring(i, rx, rz, -0.14);
            let b1 = ring(next, rx, rz, -0.14);
            let m0 = ring(i, rx * 0.88, rz * 0.88, h * 0.56);
            let m1 = ring(next, rx * 0.88, rz * 0.88, h * 0.56);
            let t0 = ring(i, rx * 0.54, rz * 0.54, h * 0.92);
            let t1 = ring(next, rx * 0.54, rz * 0.54, h * 0.92);
            let side_mat = if i % 2 == 0 { MAT_COBALT } else { MAT_CHARCOAL };
            b.quad(b0, b1, m1, m0, side_mat);
            b.quad(m0, m1, t1, t0, MAT_COBALT);
            b.tri(t0, t1, top_c, cap_mat);
        }
    };

    // Main basking river stone + nested companion cobbles.
    add_boulder(0.00, 0.00, 0.56, 0.44, 0.34, 0.25, MAT_STOCK);
    add_boulder(0.46, 0.26, 0.32, 0.26, 0.22, 1.30, MAT_COBALT);
    add_boulder(-0.42, 0.22, 0.28, 0.24, 0.19, 2.40, MAT_STOCK);
    add_boulder(-0.18, -0.38, 0.24, 0.20, 0.14, 0.90, MAT_CHARCOAL);

    // Delicate faceted river-moss tufts nestled in the warm stone crevices.
    b.tiny_octa(Vec3::new(0.24, 0.24, 0.14), 0.075, MAT_VERMILION);
    b.tiny_octa(Vec3::new(-0.22, 0.22, 0.12), 0.062, MAT_COBALT);

    b.build()
}

/// Benthic Landmark: Gnarled Arching Sunken Driftwood Branch (`y = 0` at pond bed).
#[must_use]
pub(crate) fn build_sunken_driftwood_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Anchor river stones at both ends of the arching driftwood bough.
    b.frustum(6, -0.14, 0.28, 0.10, 0.19, 0.4, false, true, MAT_CHARCOAL);

    // 6-ring arching weathered trunk creating a graceful miniature underwater tunnel!
    let spine: &[(Vec3, f32, f32)] = &[
        (Vec3::new(-0.82, -0.08, -0.16), 0.135, 0.120),
        (Vec3::new(-0.48, 0.16, -0.05), 0.125, 0.112),
        (Vec3::new(-0.10, 0.34, 0.06), 0.112, 0.102),
        (Vec3::new(0.28, 0.30, 0.12), 0.098, 0.088),
        (Vec3::new(0.60, 0.10, 0.04), 0.082, 0.074),
        (Vec3::new(0.86, -0.08, -0.06), 0.058, 0.052),
    ];

    let mut rings: Vec<[Vec3; 4]> = Vec::with_capacity(spine.len());
    for &(c, ry, rz) in spine {
        rings.push([
            c + Vec3::new(0.0, ry, 0.0),
            c + Vec3::new(0.0, 0.0, rz),
            c + Vec3::new(0.0, -ry, 0.0),
            c + Vec3::new(0.0, 0.0, -rz),
        ]);
    }
    let top_mats = [MAT_STOCK, MAT_COBALT, MAT_STOCK, MAT_CHARCOAL, MAT_COBALT];
    let bot_mats = [
        MAT_CHARCOAL,
        MAT_CHARCOAL,
        MAT_COBALT,
        MAT_CHARCOAL,
        MAT_CHARCOAL,
    ];
    // Loft from +X to -X order so outward normals face outward (`loft_x_rings` expects front=+X -> back=-X).
    let rev_rings: Vec<[Vec3; 4]> = rings.into_iter().rev().collect();
    b.loft_x_rings(&rev_rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rev_rings[0],
        Vec3::new(0.95, -0.10, -0.08),
        true,
        MAT_CHARCOAL,
        MAT_CHARCOAL,
    );
    b.cap_x_ring(
        rev_rings[rev_rings.len() - 1],
        Vec3::new(-0.92, -0.12, -0.20),
        false,
        MAT_CHARCOAL,
        MAT_CHARCOAL,
    );

    // Forked upward broken snag branch for distinctive organic silhouette.
    let snag_base = Vec3::new(-0.18, 0.34, 0.04);
    let snag_tip = Vec3::new(-0.34, 0.64, 0.28);
    let s_off = Vec3::new(0.045, 0.0, -0.035);
    b.fin_tri(
        snag_base + s_off,
        snag_base - s_off,
        snag_tip,
        MAT_STOCK,
        MAT_CHARCOAL,
    );

    // Tiny shelf-lichen & aquatic moss accents clinging to the sunlit upper bark.
    b.tiny_octa(Vec3::new(0.06, 0.44, 0.09), 0.056, MAT_VERMILION);
    b.tiny_octa(Vec3::new(0.24, 0.39, 0.14), 0.046, MAT_STOCK);
    b.tiny_octa(Vec3::new(-0.28, 0.28, -0.02), 0.052, MAT_VERMILION);

    b.build()
}

/// Benthic Landmark: Terraced Flat Shale / Limestone Ledges (`y = 0` at pond bed).
#[must_use]
pub(crate) fn build_stepped_stones_mesh() -> CpuMesh {
    struct Slab {
        ox: f32,
        oz: f32,
        y0: f32,
        y1: f32,
        rx: f32,
        rz: f32,
        yaw: f32,
        top_mat: f32,
    }

    let mut b = MeshBuilder::new();

    // 3 overlapping flat hexagonal stone ledges stepped upward like natural river-cut strata.
    let slabs = [
        Slab {
            ox: 0.00,
            oz: 0.00,
            y0: -0.16,
            y1: 0.14,
            rx: 0.66,
            rz: 0.50,
            yaw: 0.15,
            top_mat: MAT_COBALT,
        },
        Slab {
            ox: -0.20,
            oz: -0.14,
            y0: 0.10,
            y1: 0.32,
            rx: 0.48,
            rz: 0.38,
            yaw: 0.85,
            top_mat: MAT_STOCK,
        },
        Slab {
            ox: 0.18,
            oz: -0.18,
            y0: 0.28,
            y1: 0.48,
            rx: 0.32,
            rz: 0.26,
            yaw: 1.65,
            top_mat: MAT_STOCK,
        },
    ];

    for slab in slabs {
        let sides = 6usize;
        let step = std::f32::consts::TAU / sides as f32;
        let ring = |i: usize, sx: f32, sz: f32, y: f32| {
            let a = slab.yaw + (i as f32) * step;
            Vec3::new(slab.ox + a.cos() * sx, y, slab.oz - a.sin() * sz)
        };
        let top_c = Vec3::new(slab.ox, slab.y1 + 0.02, slab.oz);
        for i in 0..sides {
            let next = (i + 1) % sides;
            let b0 = ring(i, slab.rx * 1.04, slab.rz * 1.04, slab.y0);
            let b1 = ring(next, slab.rx * 1.04, slab.rz * 1.04, slab.y0);
            let t0 = ring(i, slab.rx * 0.92, slab.rz * 0.92, slab.y1);
            let t1 = ring(next, slab.rx * 0.92, slab.rz * 0.92, slab.y1);
            let wall_mat = if i % 2 == 0 { MAT_CHARCOAL } else { MAT_COBALT };
            b.quad(b0, b1, t1, t0, wall_mat);
            b.tri(t0, t1, top_c, slab.top_mat);
        }
    }

    // Small vermilion river-lichen accent resting on the upper ledge.
    b.tiny_octa(Vec3::new(0.16, 0.52, -0.14), 0.055, MAT_VERMILION);

    b.build()
}

/// Benthic Landmark: Mossy Sunken Grotto Stone Arch with Luminous Spore-Lichen (`y = 0` at pond bed).
#[must_use]
pub(crate) fn build_grotto_arch_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Helper for a tapered 4-sided stone monolith pillar.
    let mut add_pillar = |cx: f32, cz: f32, lean_x: f32, h: f32, hw: f32, hd: f32| {
        let b0 = Vec3::new(cx - hw, -0.20, cz - hd);
        let b1 = Vec3::new(cx + hw, -0.20, cz - hd);
        let b2 = Vec3::new(cx + hw, -0.20, cz + hd);
        let b3 = Vec3::new(cx - hw, -0.20, cz + hd);

        let tw = hw * 0.78;
        let td = hd * 0.80;
        let tx = cx + lean_x;
        let t0 = Vec3::new(tx - tw, h, cz - td);
        let t1 = Vec3::new(tx + tw, h, cz - td);
        let t2 = Vec3::new(tx + tw, h, cz + td);
        let t3 = Vec3::new(tx - tw, h, cz + td);

        b.quad(b0, b1, t1, t0, MAT_CHARCOAL);
        b.quad(b1, b2, t2, t1, MAT_COBALT);
        b.quad(b2, b3, t3, t2, MAT_CHARCOAL);
        b.quad(b3, b0, t0, t3, MAT_COBALT);
        b.quad(t0, t1, t2, t3, MAT_STOCK);
    };

    // Twin weathered stone pillars leaning gently inward.
    add_pillar(-0.50, 0.02, 0.09, 0.66, 0.21, 0.20);
    add_pillar(0.50, -0.02, -0.08, 0.62, 0.20, 0.19);

    // Broad faceted stone lintel bridging the two pillars.
    let lintel_bot = [
        Vec3::new(-0.74, 0.58, -0.22),
        Vec3::new(0.74, 0.55, -0.21),
        Vec3::new(0.74, 0.55, 0.21),
        Vec3::new(-0.74, 0.58, 0.22),
    ];
    let lintel_top = [
        Vec3::new(-0.62, 0.82, -0.17),
        Vec3::new(0.64, 0.78, -0.16),
        Vec3::new(0.64, 0.78, 0.16),
        Vec3::new(-0.62, 0.82, 0.17),
    ];

    b.quad(
        lintel_bot[0],
        lintel_bot[1],
        lintel_top[1],
        lintel_top[0],
        MAT_COBALT,
    );
    b.quad(
        lintel_bot[1],
        lintel_bot[2],
        lintel_top[2],
        lintel_top[1],
        MAT_CHARCOAL,
    );
    b.quad(
        lintel_bot[2],
        lintel_bot[3],
        lintel_top[3],
        lintel_top[2],
        MAT_COBALT,
    );
    b.quad(
        lintel_bot[3],
        lintel_bot[0],
        lintel_top[0],
        lintel_top[3],
        MAT_CHARCOAL,
    );
    b.quad(
        lintel_top[0],
        lintel_top[1],
        lintel_top[2],
        lintel_top[3],
        MAT_STOCK,
    );
    b.quad(
        lintel_bot[3],
        lintel_bot[2],
        lintel_bot[1],
        lintel_bot[0],
        MAT_CHARCOAL,
    );

    // Glowing bio-luminous spore-lichen clusters tucked under the arch & atop the weathered crown.
    b.tiny_octa(Vec3::new(-0.22, 0.55, 0.08), 0.058, MAT_LUMINOUS);
    b.tiny_octa(Vec3::new(0.18, 0.53, -0.06), 0.052, MAT_LUMINOUS);
    b.tiny_octa(Vec3::new(-0.04, 0.84, 0.02), 0.064, MAT_LUMINOUS);

    b.build()
}
