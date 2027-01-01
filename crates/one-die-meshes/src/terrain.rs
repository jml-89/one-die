//! Pond bed, water-skin, glass pane, and the origin stone ring.

use glam::Vec3;

use crate::builder::MeshBuilder;
use crate::materials::{MAT_CHARCOAL, MAT_COBALT, MAT_GLASS, MAT_STOCK, MAT_VERMILION};
use crate::mesh::{CpuMesh, VERTEX_STRIDE_FLOATS};

/// Builds a subdivided horizontal grid on `y = 0` centered at origin for smooth vertex displacement.
fn build_subdivided_plane(half_extent: f32, segments: usize, mat_id: f32) -> CpuMesh {
    let segs = segments.max(1);
    let stride = segs + 1;
    let mut vertices = Vec::with_capacity(stride * stride * VERTEX_STRIDE_FLOATS);
    let mut indices = Vec::with_capacity(segs * segs * 6);
    let full = half_extent * 2.0;

    for iz in 0..=segs {
        let vz = -half_extent + (iz as f32 / segs as f32) * full;
        for ix in 0..=segs {
            let vx = -half_extent + (ix as f32 / segs as f32) * full;
            vertices.extend_from_slice(&[vx, 0.0, vz, 0.0, 1.0, 0.0, vx, 0.0, vz, mat_id]);
        }
    }

    for iz in 0..segs {
        for ix in 0..segs {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "subdivided pond planes have at most a few thousand vertices"
            )]
            let i00 = (iz * stride + ix) as u32;
            let i10 = i00 + 1;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "subdivided pond planes have at most a few thousand vertices"
            )]
            let i01 = ((iz + 1) * stride + ix) as u32;
            let i11 = i01 + 1;
            // CCW upward-facing triangles (+Y normal).
            indices.extend_from_slice(&[i00, i01, i11, i00, i11, i10]);
        }
    }

    CpuMesh { vertices, indices }
}

/// Builds the subdivided 3D pond-bed grid (`a_face_id = 0.0`) displaced by bathymetry in the vertex shader.
#[must_use]
pub(crate) fn build_pond_bed_mesh(half_extent: f32, segments: usize) -> CpuMesh {
    build_subdivided_plane(half_extent, segments, 0.0)
}

/// Builds the subdivided living water-skin mesh (`a_face_id = MAT_GLASS`) that undulates softly with swells.
#[must_use]
pub(crate) fn build_water_skin_mesh(half_extent: f32, segments: usize) -> CpuMesh {
    build_subdivided_plane(half_extent, segments, MAT_GLASS)
}

/// Builds the translucent surface quad (`a_face_id = MAT_GLASS`) centered at origin on `y = 0`.
#[must_use]
pub fn build_glass_mesh(half_extent: f32) -> CpuMesh {
    build_subdivided_plane(half_extent, 1, MAT_GLASS)
}

/// Builds a weathered Sunken Stone Ring resting deep inside each Spiral Basin's Quiet Eye.
/// Unit ring radius `~1.0`, rooted at `y = 0` so scaling by `basin.eye_radius * 0.78` frames the eye.
#[must_use]
pub(crate) fn build_stone_ring_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();
    let stone_count = 9usize;

    for i in 0..stone_count {
        // Leave a poetic broken opening on one arc so the ring feels ancient and discovered.
        if i == 2 {
            continue;
        }
        let frac = i as f32 / stone_count as f32;
        let ang = frac * std::f32::consts::TAU + 0.18;
        let r = 0.96 + ((i as f32 * 2.3).sin() * 0.06);
        let cx = ang.cos() * r;
        let cz = -ang.sin() * r;
        let radial = Vec3::new(ang.cos(), 0.0, -ang.sin());
        let tangent = Vec3::new(ang.sin(), 0.0, ang.cos());

        let half_w = 0.14 + ((i as f32 * 1.7).cos() * 0.03);
        let half_d = 0.095 + ((i as f32 * 3.1).sin() * 0.02);
        let height = 0.34 + ((i as f32 * 2.9).sin() * 0.12) + if i % 3 == 0 { 0.14 } else { 0.0 };
        let lean = ((i as f32 * 4.1).sin()) * 0.06;

        let base_c = Vec3::new(cx, -0.10, cz);
        let top_c = Vec3::new(cx, height, cz) + radial * lean;

        let b0 = base_c - tangent * half_w - radial * half_d;
        let b1 = base_c + tangent * half_w - radial * half_d;
        let b2 = base_c + tangent * half_w + radial * half_d;
        let b3 = base_c - tangent * half_w + radial * half_d;

        let tw = half_w * 0.78;
        let td = half_d * 0.72;
        let t0 = top_c - tangent * tw - radial * td;
        let t1 = top_c + tangent * tw - radial * td;
        let t2 = top_c + tangent * tw + radial * td;
        let t3 = top_c - tangent * tw + radial * td;

        let side_mat = if i % 2 == 0 { MAT_COBALT } else { MAT_CHARCOAL };
        let cap_mat = if i == 0 || i == 5 {
            MAT_VERMILION
        } else {
            MAT_STOCK
        };

        // Four tapered monolith walls + faceted stone cap.
        b.quad(b0, b1, t1, t0, side_mat);
        b.quad(b1, b2, t2, t1, MAT_COBALT);
        b.quad(b2, b3, t3, t2, side_mat);
        b.quad(b3, b0, t0, t3, MAT_COBALT);
        b.quad(t0, t1, t2, t3, cap_mat);
    }

    // Low central threshold hearth stone sitting gently in the eye center.
    b.frustum(6, -0.08, 0.28, 0.11, 0.19, 0.0, false, true, MAT_COBALT);
    b.frustum(6, 0.11, 0.14, 0.16, 0.08, 0.3, false, true, MAT_VERMILION);

    b.build()
}
