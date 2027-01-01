//! Food pellets, bubbles, and suspended motes.

use glam::Vec3;

use crate::builder::MeshBuilder;
use crate::materials::{MAT_COBALT, MAT_LUMINOUS, MAT_STOCK, MAT_VERMILION};
use crate::mesh::CpuMesh;

/// Face 1 (Vermilion Offering): Plump Faceted Vermilion Food Pellet (unit radius ~1.0, scaled by pellet).
#[must_use]
pub(crate) fn build_pellet_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();
    let sides = 6usize;
    let step = std::f32::consts::TAU / sides as f32;
    let top = Vec3::new(0.0, 0.92, 0.0);
    let bot = Vec3::new(0.0, -0.82, 0.0);

    let ring = |i: usize, r: f32, y: f32| {
        let a = (i as f32) * step;
        Vec3::new(a.cos() * r, y, -a.sin() * r)
    };

    for i in 0..sides {
        let next = (i + 1) % sides;
        let u0 = ring(i, 0.85, 0.25);
        let u1 = ring(next, 0.85, 0.25);
        let l0 = ring(i, 0.88, -0.25);
        let l1 = ring(next, 0.88, -0.25);

        let crown_mat = if i % 2 == 0 { MAT_VERMILION } else { MAT_STOCK };
        b.tri(u0, u1, top, crown_mat);
        b.quad(l0, l1, u1, u0, MAT_VERMILION);
        b.tri(bot, l1, l0, MAT_VERMILION);
    }

    b.build()
}

/// Rising Underwater Air Bubble (unit radius ~1.0, scaled small).
#[must_use]
pub(crate) fn build_bubble_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();
    let sides = 6usize;
    let step = std::f32::consts::TAU / sides as f32;
    let top = Vec3::new(0.0, 0.95, 0.0);
    let bot = Vec3::new(0.0, -0.95, 0.0);
    let ring = |i: usize| {
        let a = (i as f32) * step;
        Vec3::new(a.cos(), 0.0, -a.sin())
    };
    for i in 0..sides {
        let next = (i + 1) % sides;
        let r0 = ring(i);
        let r1 = ring(next);
        b.tri(r0, r1, top, MAT_STOCK);
        b.tri(bot, r1, r0, MAT_COBALT);
    }
    b.build()
}

/// Suspended Water Mote: Tiny Faceted Silt / Plankton Speck (unit radius ~1.0, scaled very small).
#[must_use]
pub(crate) fn build_mote_speck_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();
    let top = Vec3::new(0.0, 0.82, 0.0);
    let bot = Vec3::new(0.0, -0.82, 0.0);
    let r0 = Vec3::new(1.0, 0.0, 0.0);
    let r1 = Vec3::new(0.0, 0.0, -1.0);
    let r2 = Vec3::new(-1.0, 0.0, 0.0);
    let r3 = Vec3::new(0.0, 0.0, 1.0);

    b.tri(r0, r1, top, MAT_STOCK);
    b.tri(r1, r2, top, MAT_STOCK);
    b.tri(r2, r3, top, MAT_STOCK);
    b.tri(r3, r0, top, MAT_STOCK);

    b.tri(bot, r1, r0, MAT_COBALT);
    b.tri(bot, r2, r1, MAT_COBALT);
    b.tri(bot, r3, r2, MAT_COBALT);
    b.tri(bot, r0, r3, MAT_COBALT);

    b.build()
}

/// Suspended Water Mote: Delicate Cupped Drifting Blossom Petal / Pollen Fleck (unit radius ~1.0).
#[must_use]
pub(crate) fn build_mote_petal_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();
    let p_front = Vec3::new(1.15, 0.16, 0.0);
    let p_back = Vec3::new(-0.95, 0.10, 0.0);
    let p_left = Vec3::new(0.05, -0.14, 0.72);
    let p_right = Vec3::new(0.05, -0.14, -0.72);
    let p_mid = Vec3::new(0.05, 0.18, 0.0);

    b.fin_tri(p_mid, p_right, p_front, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(p_mid, p_front, p_left, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(p_mid, p_back, p_right, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(p_mid, p_left, p_back, MAT_VERMILION, MAT_STOCK);

    b.build()
}

/// Suspended Water Mote: Softly Glowing Bioluminescent Micro-Spore Diamond (unit radius ~1.0).
#[must_use]
pub(crate) fn build_mote_spore_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();
    let top = Vec3::new(0.0, 1.15, 0.0);
    let bot = Vec3::new(0.0, -1.15, 0.0);
    let r0 = Vec3::new(0.85, 0.0, 0.0);
    let r1 = Vec3::new(0.0, 0.0, -0.85);
    let r2 = Vec3::new(-0.85, 0.0, 0.0);
    let r3 = Vec3::new(0.0, 0.0, 0.85);

    b.tri(r0, r1, top, MAT_LUMINOUS);
    b.tri(r1, r2, top, MAT_LUMINOUS);
    b.tri(r2, r3, top, MAT_LUMINOUS);
    b.tri(r3, r0, top, MAT_LUMINOUS);

    b.tri(bot, r1, r0, MAT_LUMINOUS);
    b.tri(bot, r2, r1, MAT_LUMINOUS);
    b.tri(bot, r3, r2, MAT_LUMINOUS);
    b.tri(bot, r0, r3, MAT_LUMINOUS);

    b.build()
}
