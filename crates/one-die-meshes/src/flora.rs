//! Pond flora.

use glam::Vec3;

use crate::builder::MeshBuilder;
use crate::materials::{MAT_CHARCOAL, MAT_COBALT, MAT_LUMINOUS, MAT_STOCK, MAT_VERMILION};
use crate::mesh::CpuMesh;

/// Native Floating Sanctuary: Notched Origami Lily Pad with a Cupped Vermilion Lotus Blossom.
#[must_use]
pub(crate) fn build_lily_pad_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // 11-sector notched floating lily pad (1 missing V-slice = unmistakable lily pad silhouette!).
    let sectors = 12usize;
    let step = std::f32::consts::TAU / sectors as f32;
    let r_outer = 0.56;
    let r_mid = 0.30;
    let top_c = Vec3::new(0.0, 0.005, 0.0);
    let bot_c = Vec3::new(0.0, -0.042, 0.0);

    for i in 1..sectors {
        // Skip sector 0..1 to carve the signature lily-pad notch!
        let a0 = (i as f32) * step;
        let a1 = ((i + 1) as f32) * step;
        let mid0 = Vec3::new(a0.cos() * r_mid, 0.014, -a0.sin() * r_mid);
        let mid1 = Vec3::new(a1.cos() * r_mid, 0.014, -a1.sin() * r_mid);
        let out0 = Vec3::new(a0.cos() * r_outer, 0.032, -a0.sin() * r_outer);
        let out1 = Vec3::new(a1.cos() * r_outer, 0.032, -a1.sin() * r_outer);
        let und0 = Vec3::new(
            a0.cos() * (r_outer * 0.96),
            -0.018,
            -a0.sin() * (r_outer * 0.96),
        );
        let und1 = Vec3::new(
            a1.cos() * (r_outer * 0.96),
            -0.018,
            -a1.sin() * (r_outer * 0.96),
        );

        // Top faceted pad surface (deep cobalt with subtle organic pleats).
        b.tri(top_c, mid0, mid1, MAT_COBALT);
        b.quad(mid0, out0, out1, mid1, MAT_COBALT);
        // Rim thickness & warm ivory underside.
        b.quad(out0, und0, und1, out1, MAT_STOCK);
        b.tri(bot_c, und1, und0, MAT_STOCK);
    }

    // Cupped 6-petal vermilion origami lotus bud resting slightly off-center on the pad!
    let center_off = Vec3::new(-0.08, 0.025, 0.04);
    let petals = 6usize;
    for i in 0..petals {
        let a = (i as f32) * (std::f32::consts::TAU / petals as f32) + 0.25;
        let dir = Vec3::new(a.cos(), 0.0, -a.sin());
        let perp = Vec3::new(a.sin(), 0.0, a.cos());

        let base = center_off + dir * 0.03;
        let mid = center_off + Vec3::new(0.0, 0.05, 0.0) + dir * 0.11;
        let left = center_off + Vec3::new(0.0, 0.075, 0.0) + dir * 0.10 + perp * 0.062;
        let right = center_off + Vec3::new(0.0, 0.075, 0.0) + dir * 0.10 - perp * 0.062;
        let tip = center_off + Vec3::new(0.0, 0.145, 0.0) + dir * 0.17;

        b.fin_tri(base, right, mid, MAT_VERMILION, MAT_STOCK);
        b.fin_tri(base, mid, left, MAT_VERMILION, MAT_STOCK);
        b.fin_tri(mid, right, tip, MAT_VERMILION, MAT_STOCK);
        b.fin_tri(mid, tip, left, MAT_VERMILION, MAT_STOCK);
    }
    b.tiny_octa(center_off + Vec3::new(0.0, 0.07, 0.0), 0.042, MAT_STOCK);

    b.build()
}

/// Native Pond Bed Flora: Swaying Aquatic Kelp & Reeds anchored in smooth river stones (y = 0 at pond bed).
#[must_use]
pub(crate) fn build_kelp_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Grounded faceted pond stones at base (y = 0).
    b.frustum(6, 0.0, 0.30, 0.12, 0.20, 0.2, true, true, MAT_CHARCOAL);
    b.frustum(5, 0.0, 0.18, 0.09, 0.11, 1.1, true, true, MAT_STOCK);

    // 4 curving, multi-segment kelp/reed ribbons rising up into the pond (swayed by Mode 3!).
    let stalks = [
        (0.0_f32, 0.08_f32, 1.65_f32, 0.085_f32, MAT_COBALT),
        (1.65, 0.12, 1.38, 0.075, MAT_COBALT),
        (3.15, 0.10, 1.52, 0.080, MAT_CHARCOAL),
        (4.70, 0.11, 1.18, 0.070, MAT_COBALT),
    ];

    for &(ang, r_base, height, width, mat) in &stalks {
        let dir = Vec3::new(ang.cos(), 0.0, -ang.sin());
        let perp = Vec3::new(ang.sin(), 0.0, ang.cos());
        let segs = 6usize;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let y0 = 0.06 + t0 * height;
            let y1 = 0.06 + t1 * height;
            let w0 = width * (1.0 - t0 * 0.72);
            let w1 = width * (1.0 - t1 * 0.78);
            let lean0 = dir * (r_base + (t0 * 2.4).sin() * 0.10 + t0 * 0.12);
            let lean1 = dir * (r_base + (t1 * 2.4).sin() * 0.10 + t1 * 0.12);

            let p0l = lean0 + Vec3::new(0.0, y0, 0.0) + perp * w0;
            let p0r = lean0 + Vec3::new(0.0, y0, 0.0) - perp * w0;
            let p1l = lean1 + Vec3::new(0.0, y1, 0.0) + perp * w1;
            let p1r = lean1 + Vec3::new(0.0, y1, 0.0) - perp * w1;

            let seg_mat = if s == segs - 1 { MAT_VERMILION } else { mat };
            b.fin_quad(p0l, p0r, p1r, p1l, seg_mat, MAT_STOCK);
        }
    }

    b.build()
}

/// Freshwater Drop-Off Flora: Tall Sinuous Ribbon Eelgrass (`Vallisneria`, rooted at `y = 0`).
/// Long tapering blades rise out of murky shelves so sunlit upper tips sway into the visible cone.
#[must_use]
pub(crate) fn build_eelgrass_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Nestled river-silt base cobbles anchoring the meadow cluster.
    b.frustum(6, 0.0, 0.34, 0.10, 0.24, 0.15, true, true, MAT_CHARCOAL);
    b.frustum(5, 0.0, 0.20, 0.08, 0.13, 1.45, true, true, MAT_COBALT);

    // 7 tall, gracefully curling eelgrass ribbons of staggered heights.
    let blades = [
        (0.15_f32, 0.06_f32, 3.10_f32, 0.068_f32, 0.22_f32),
        (1.05, 0.14, 2.55, 0.062, -0.18),
        (1.92, 0.10, 2.85, 0.064, 0.16),
        (2.84, 0.15, 2.25, 0.058, -0.20),
        (3.75, 0.09, 2.95, 0.066, 0.19),
        (4.62, 0.16, 2.40, 0.056, -0.15),
        (5.52, 0.12, 2.68, 0.060, 0.14),
    ];

    for &(ang, r_base, height, width, curl) in &blades {
        let dir = Vec3::new(ang.cos(), 0.0, -ang.sin());
        let perp = Vec3::new(ang.sin(), 0.0, ang.cos());
        let segs = 7usize;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let y0 = 0.05 + t0 * height;
            let y1 = 0.05 + t1 * height;
            let w0 = width * (1.0 - t0 * 0.80);
            let w1 = width * (1.0 - t1 * 0.86);
            let c0 = dir * (r_base + (t0 * 3.1).sin() * 0.14 + t0 * t0 * 0.22)
                + perp * ((t0 * 2.2).cos() * curl * t0);
            let c1 = dir * (r_base + (t1 * 3.1).sin() * 0.14 + t1 * t1 * 0.22)
                + perp * ((t1 * 2.2).cos() * curl * t1);

            let p0l = c0 + Vec3::new(0.0, y0, 0.0) + perp * w0;
            let p0r = c0 + Vec3::new(0.0, y0, 0.0) - perp * w0;
            let p1l = c1 + Vec3::new(0.0, y1, 0.0) + perp * w1;
            let p1r = c1 + Vec3::new(0.0, y1, 0.0) - perp * w1;

            let (mat_a, mat_b) = if s >= segs - 2 {
                (MAT_STOCK, MAT_VERMILION)
            } else if s >= segs - 4 {
                (MAT_COBALT, MAT_STOCK)
            } else {
                (MAT_COBALT, MAT_CHARCOAL)
            };
            b.fin_quad(p0l, p0r, p1r, p1l, mat_a, mat_b);
        }
    }

    b.build()
}

/// Freshwater Aquaculture Flora: Feathery Whorled Hornwort / Water Milfoil Spires (`y = 0` at bed).
#[must_use]
pub(crate) fn build_hornwort_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Mossy gravel anchor stone.
    b.frustum(6, 0.0, 0.26, 0.11, 0.18, 0.4, true, true, MAT_CHARCOAL);

    // 3 gracefully leaning feathery bottle-brush stems with tiered starburst leaf whorls.
    let stems = [
        (0.35_f32, 0.06_f32, 1.82_f32, 6usize),
        (2.45, 0.12, 1.48, 5usize),
        (4.55, 0.10, 1.28, 4usize),
    ];

    for &(ang, r_base, height, whorls) in &stems {
        let dir = Vec3::new(ang.cos(), 0.0, -ang.sin());
        let perp = Vec3::new(ang.sin(), 0.0, ang.cos());

        // Slender central stem segments.
        let segs = 5usize;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let p0 = dir * (r_base + t0 * 0.16) + Vec3::new(0.0, 0.06 + t0 * height, 0.0);
            let p1 = dir * (r_base + t1 * 0.16) + Vec3::new(0.0, 0.06 + t1 * height, 0.0);
            b.fin_quad(
                p0 + perp * 0.024,
                p0 - perp * 0.024,
                p1 - perp * 0.018,
                p1 + perp * 0.018,
                MAT_CHARCOAL,
                MAT_COBALT,
            );
        }

        // Stacked starburst whorls of delicate needle fronds along each spire.
        for w in 0..whorls {
            let frac = (w as f32 + 1.0) / (whorls as f32 + 0.35);
            let center = dir * (r_base + frac * 0.16) + Vec3::new(0.0, 0.10 + frac * height, 0.0);
            let frond_len = 0.24 * (1.0 - (frac - 0.45).abs() * 0.55);
            let fronds = 5usize;
            for f in 0..fronds {
                let fa =
                    ang + (w as f32 * 0.62) + (f as f32) * (std::f32::consts::TAU / fronds as f32);
                let fd = Vec3::new(fa.cos(), 0.0, -fa.sin());
                let fp = Vec3::new(fa.sin(), 0.0, fa.cos());
                let tip = center + fd * frond_len + Vec3::new(0.0, 0.09, 0.0);
                let l_pt =
                    center + fd * (frond_len * 0.38) + fp * 0.042 + Vec3::new(0.0, 0.04, 0.0);
                let r_pt =
                    center + fd * (frond_len * 0.38) - fp * 0.042 + Vec3::new(0.0, 0.04, 0.0);
                let (m_top, m_bot) = if w + 1 == whorls {
                    (MAT_VERMILION, MAT_STOCK)
                } else if w + 2 == whorls {
                    (MAT_STOCK, MAT_COBALT)
                } else {
                    (MAT_COBALT, MAT_STOCK)
                };
                b.fin_tri(center, r_pt, tip, m_top, m_bot);
                b.fin_tri(center, tip, l_pt, m_top, m_bot);
            }
        }
    }

    b.build()
}

/// Sunlit Shallow-Shoal Flora: Sword-Blade Sedge Reeds & Plump Cattail Flower Spikes (`y = 0` at bed).
#[must_use]
pub(crate) fn build_cattail_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Sunlit shallow gravel bar stones at base.
    b.frustum(6, 0.0, 0.32, 0.11, 0.22, 0.3, true, true, MAT_STOCK);
    b.frustum(5, 0.0, 0.22, 0.09, 0.14, 1.2, true, true, MAT_CHARCOAL);

    // 6 crisp sword-like sedge blades fanning gracefully outward.
    let blades = [
        (0.20_f32, 0.08_f32, 1.62_f32, 0.065_f32, 0.22_f32),
        (1.25, 0.11, 1.48, 0.060, 0.26),
        (2.35, 0.09, 1.72, 0.062, 0.19),
        (3.40, 0.12, 1.42, 0.058, 0.28),
        (4.45, 0.10, 1.56, 0.060, 0.24),
        (5.45, 0.11, 1.38, 0.055, 0.25),
    ];

    for &(ang, r_base, height, width, flare) in &blades {
        let dir = Vec3::new(ang.cos(), 0.0, -ang.sin());
        let perp = Vec3::new(ang.sin(), 0.0, ang.cos());
        let segs = 5usize;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let y0 = 0.06 + t0 * height;
            let y1 = 0.06 + t1 * height;
            let w0 = width * (1.0 - t0 * 0.85);
            let w1 = width * (1.0 - t1 * 0.92);
            let c0 = dir * (r_base + t0 * t0 * flare);
            let c1 = dir * (r_base + t1 * t1 * flare);
            b.fin_quad(
                c0 + Vec3::new(0.0, y0, 0.0) + perp * w0,
                c0 + Vec3::new(0.0, y0, 0.0) - perp * w0,
                c1 + Vec3::new(0.0, y1, 0.0) - perp * w1,
                c1 + Vec3::new(0.0, y1, 0.0) + perp * w1,
                if s >= 3 { MAT_STOCK } else { MAT_COBALT },
                MAT_COBALT,
            );
        }
    }

    // 2 signature plump cattail stalks crowned with faceted vermilion-and-charcoal cylindrical spikes!
    for &(ang, r_off, stalk_h, head_len) in &[
        (0.85_f32, 0.07_f32, 1.72_f32, 0.34_f32),
        (3.95, 0.09, 1.54, 0.30),
    ] {
        let dir = Vec3::new(ang.cos(), 0.0, -ang.sin());
        let perp = Vec3::new(ang.sin(), 0.0, ang.cos());
        let base = dir * r_off + Vec3::new(0.0, 0.06, 0.0);
        let head_y0 = stalk_h - head_len - 0.12;
        let head_y1 = stalk_h - 0.12;
        let spike_bot = dir * (r_off + 0.06) + Vec3::new(0.0, head_y0, 0.0);
        let spike_top = dir * (r_off + 0.08) + Vec3::new(0.0, head_y1, 0.0);
        let tip = dir * (r_off + 0.09) + Vec3::new(0.0, stalk_h + 0.04, 0.0);

        // Slender rigid reed stalk.
        b.fin_quad(
            base + perp * 0.022,
            base - perp * 0.022,
            spike_bot - perp * 0.018,
            spike_bot + perp * 0.018,
            MAT_CHARCOAL,
            MAT_COBALT,
        );

        // Faceted 6-sided cattail flower head.
        let sides = 6usize;
        let step = std::f32::consts::TAU / sides as f32;
        let r_head = 0.056;
        for i in 0..sides {
            let next = (i + 1) % sides;
            let a0 = (i as f32) * step;
            let a1 = (next as f32) * step;
            let o0 = Vec3::new(a0.cos() * r_head, 0.0, -a0.sin() * r_head);
            let o1 = Vec3::new(a1.cos() * r_head, 0.0, -a1.sin() * r_head);
            let mat = if i % 2 == 0 {
                MAT_VERMILION
            } else {
                MAT_CHARCOAL
            };
            b.quad(
                spike_bot + o0,
                spike_bot + o1,
                spike_top + o1,
                spike_top + o0,
                mat,
            );
            b.tri(spike_top + o0, spike_top + o1, tip, MAT_STOCK);
        }
    }

    b.build()
}

/// Floating Surface Aquaculture Flora: Clustered Duckweed & Water-Clover Drift (`y = 0` at waterline).
#[must_use]
pub(crate) fn build_duckweed_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Organic constellation of 11 tiny faceted floating micro-pads casting dainty shadows below.
    let pads: &[(f32, f32, f32, f32, f32)] = &[
        (0.00, 0.00, 0.135, 0.2, MAT_COBALT),
        (0.18, 0.11, 0.110, 1.1, MAT_COBALT),
        (-0.17, 0.14, 0.120, 2.3, MAT_STOCK),
        (0.24, -0.14, 0.095, 0.8, MAT_COBALT),
        (-0.22, -0.13, 0.105, 3.1, MAT_COBALT),
        (0.04, 0.26, 0.088, 1.7, MAT_VERMILION),
        (-0.08, -0.27, 0.092, 4.2, MAT_COBALT),
        (0.36, 0.02, 0.082, 2.9, MAT_STOCK),
        (-0.35, 0.04, 0.085, 0.5, MAT_COBALT),
        (0.15, -0.32, 0.075, 5.1, MAT_COBALT),
        (-0.28, 0.27, 0.078, 3.8, MAT_VERMILION),
    ];

    let sides = 6usize;
    let step = std::f32::consts::TAU / sides as f32;
    for &(px, pz, r, rot, top_mat) in pads {
        let top_c = Vec3::new(px, 0.016, pz);
        let bot_c = Vec3::new(px, -0.018, pz);
        for i in 0..sides {
            let next = (i + 1) % sides;
            let a0 = rot + (i as f32) * step;
            let a1 = rot + (next as f32) * step;
            let p0 = Vec3::new(px + a0.cos() * r, 0.010, pz - a0.sin() * r);
            let p1 = Vec3::new(px + a1.cos() * r, 0.010, pz - a1.sin() * r);
            b.tri(top_c, p0, p1, top_mat);
            b.tri(bot_c, p1, p0, MAT_STOCK);
        }
    }

    b.build()
}

/// Miniature Biome Groundcover: Pleated Rosette Water Fern (`Anubias` / Java Fern) hugging river stones (`y = 0`).
#[must_use]
pub(crate) fn build_water_fern_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Grounded cobble anchor stones.
    b.frustum(6, -0.06, 0.28, 0.09, 0.19, 0.3, true, true, MAT_CHARCOAL);
    b.frustum(5, -0.05, 0.18, 0.07, 0.11, 1.4, true, true, MAT_STOCK);

    // Outer ring of 7 broad, pleated diamond origami fern leaves fanning low over the bed.
    let outer_leaves = 7usize;
    for i in 0..outer_leaves {
        let a = (i as f32) * (std::f32::consts::TAU / outer_leaves as f32) + 0.18;
        let dir = Vec3::new(a.cos(), 0.0, -a.sin());
        let perp = Vec3::new(a.sin(), 0.0, a.cos());
        let len = 0.48 + ((i as f32 * 2.1).sin() * 0.07);
        let rise = 0.26 + ((i as f32 * 1.7).cos() * 0.05);
        let w = 0.125;

        let base = dir * 0.07 + Vec3::new(0.0, 0.08, 0.0);
        let mid_c = dir * (len * 0.56) + Vec3::new(0.0, rise + 0.04, 0.0);
        let mid_l = dir * (len * 0.52) + perp * w + Vec3::new(0.0, rise - 0.01, 0.0);
        let mid_r = dir * (len * 0.52) - perp * w + Vec3::new(0.0, rise - 0.01, 0.0);
        let tip = dir * len + Vec3::new(0.0, rise * 0.72, 0.0);

        let top_mat = if i % 3 == 0 { MAT_STOCK } else { MAT_COBALT };
        b.fin_tri(base, mid_r, mid_c, top_mat, MAT_STOCK);
        b.fin_tri(base, mid_c, mid_l, top_mat, MAT_STOCK);
        b.fin_tri(mid_c, mid_r, tip, MAT_COBALT, MAT_STOCK);
        b.fin_tri(mid_c, tip, mid_l, MAT_COBALT, MAT_STOCK);
    }

    // 3 upright young inner shoots accented with warm vermilion tips.
    for i in 0..3usize {
        let a = (i as f32) * (std::f32::consts::TAU / 3.0) + 0.65;
        let dir = Vec3::new(a.cos(), 0.0, -a.sin());
        let perp = Vec3::new(a.sin(), 0.0, a.cos());
        let base = dir * 0.03 + Vec3::new(0.0, 0.09, 0.0);
        let mid_l = dir * 0.16 + perp * 0.068 + Vec3::new(0.0, 0.30, 0.0);
        let mid_r = dir * 0.16 - perp * 0.068 + Vec3::new(0.0, 0.30, 0.0);
        let tip = dir * 0.25 + Vec3::new(0.0, 0.44, 0.0);
        let mat = if i == 0 { MAT_VERMILION } else { MAT_STOCK };
        b.fin_quad(base, mid_r, tip, mid_l, mat, MAT_COBALT);
    }

    b.build()
}

/// Drop-Off Terrace Flora: Lacy Branching Aquatic River-Fan (`Cabomba` / gorgonian lattice, rooted at `y = 0`).
#[must_use]
pub(crate) fn build_river_fan_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Dark shelf cobble anchor.
    b.frustum(6, -0.06, 0.26, 0.10, 0.18, 0.25, true, true, MAT_CHARCOAL);

    // Two crossed delicate fan planes (rotated ~70 deg) so the lacy silhouette reads richly from all angles.
    for &(plane_yaw, height_mul) in &[(0.0_f32, 1.0_f32), (1.18, 0.84)] {
        let right = Vec3::new(plane_yaw.cos(), 0.0, -plane_yaw.sin());
        let fwd = Vec3::new(plane_yaw.sin(), 0.0, plane_yaw.cos());

        // Primary trunk rising from the anchor stone.
        let root = Vec3::new(0.0, 0.08, 0.0);
        let fork0 = Vec3::new(0.0, 0.44 * height_mul, 0.0);
        b.fin_quad(
            root + right * 0.032,
            root - right * 0.032,
            fork0 - right * 0.024,
            fork0 + right * 0.024,
            MAT_CHARCOAL,
            MAT_COBALT,
        );

        // 5 dichotomous fan ribs spreading outward like folded Japanese fan lace.
        let ribs: &[(f32, f32, f32)] = &[
            (-0.72, 1.15, 0.048),
            (-0.36, 1.48, 0.052),
            (0.00, 1.62, 0.054),
            (0.36, 1.45, 0.052),
            (0.72, 1.12, 0.048),
        ];

        for &(spread, h_raw, w) in ribs {
            let h = h_raw * height_mul;
            let p1 = fork0 + right * (spread * 0.48) + Vec3::new(0.0, (h - 0.44) * 0.48, 0.0);
            let p2 = fork0
                + right * (spread * 0.92)
                + fwd * (spread.abs() * 0.08)
                + Vec3::new(0.0, h - 0.44, 0.0);

            // Lower branch segment
            b.fin_quad(
                fork0 + right * 0.020,
                fork0 - right * 0.020,
                p1 - right * 0.018,
                p1 + right * 0.018,
                MAT_COBALT,
                MAT_CHARCOAL,
            );
            // Upper feathered lattice frond diamond
            let mid = p1.lerp(p2, 0.52);
            let ml = mid + right * w + fwd * 0.025;
            let mr = mid - right * w - fwd * 0.025;
            let top_mat = if spread.abs() < 0.4 {
                MAT_STOCK
            } else {
                MAT_COBALT
            };
            b.fin_tri(p1, mr, p2, top_mat, MAT_COBALT);
            b.fin_tri(p1, p2, ml, top_mat, MAT_COBALT);

            // Delicate vermilion tip floret on upper crown
            let tip = p2 + right * (spread * 0.14) + Vec3::new(0.0, 0.14 * height_mul, 0.0);
            b.fin_tri(
                p2 + right * 0.028,
                p2 - right * 0.028,
                tip,
                MAT_VERMILION,
                MAT_STOCK,
            );
        }
    }

    b.build()
}

/// Deep `LanternGrotto` & `BasinSanctuary` Flora: Arching Stalked Bio-Luminous Spore Pods (`y = 0` at bed).
#[must_use]
pub(crate) fn build_spore_pod_mesh() -> CpuMesh {
    let mut b = MeshBuilder::new();

    // Dark mossy silt base stone + small basal rosette blades.
    b.frustum(6, -0.08, 0.28, 0.10, 0.19, 0.15, true, true, MAT_CHARCOAL);
    for i in 0..4usize {
        let a = (i as f32) * std::f32::consts::FRAC_PI_2 + 0.42;
        let dir = Vec3::new(a.cos(), 0.0, -a.sin());
        let perp = Vec3::new(a.sin(), 0.0, a.cos());
        let base = dir * 0.08 + Vec3::new(0.0, 0.08, 0.0);
        let tip = dir * 0.36 + Vec3::new(0.0, 0.24, 0.0);
        b.fin_tri(
            base + perp * 0.055,
            base - perp * 0.055,
            tip,
            MAT_COBALT,
            MAT_CHARCOAL,
        );
    }

    // 4 gracefully arching lantern-stalks crowned with faceted MAT_LUMINOUS glowing spore orbs!
    let stalks: &[(f32, f32, f32, f32)] = &[
        (0.25, 1.52, 0.28, 0.072),
        (1.85, 1.18, 0.24, 0.062),
        (3.40, 1.36, 0.26, 0.068),
        (4.95, 0.96, 0.22, 0.056),
    ];

    for &(ang, height, arch, orb_r) in stalks {
        let dir = Vec3::new(ang.cos(), 0.0, -ang.sin());
        let perp = Vec3::new(ang.sin(), 0.0, ang.cos());

        let segs = 5usize;
        let mut prev = dir * 0.05 + Vec3::new(0.0, 0.07, 0.0);
        for s in 1..=segs {
            let t = s as f32 / segs as f32;
            let curve = (t * std::f32::consts::FRAC_PI_2).sin() * arch;
            let cur = dir * (0.05 + curve) + Vec3::new(0.0, 0.07 + t * height, 0.0);
            let w0 = 0.026 * (1.0 - (t - 0.2).max(0.0) * 0.45);
            let w1 = 0.022 * (1.0 - t * 0.45);
            b.fin_quad(
                prev + perp * w0,
                prev - perp * w0,
                cur - perp * w1,
                cur + perp * w1,
                MAT_CHARCOAL,
                MAT_COBALT,
            );
            prev = cur;
        }

        // Cupped origami calyx cradling the glowing bio-spore orb.
        let calyx_c = prev;
        for petal in 0..4usize {
            let pa = ang + (petal as f32) * std::f32::consts::FRAC_PI_2 + 0.35;
            let pd = Vec3::new(pa.cos(), 0.0, -pa.sin());
            let pp = Vec3::new(pa.sin(), 0.0, pa.cos());
            let p_tip = calyx_c + pd * (orb_r * 1.45) + Vec3::new(0.0, orb_r * 0.55, 0.0);
            b.fin_tri(
                calyx_c + pp * (orb_r * 0.45),
                calyx_c - pp * (orb_r * 0.45),
                p_tip,
                MAT_STOCK,
                MAT_COBALT,
            );
        }
        b.tiny_octa(
            calyx_c + Vec3::new(0.0, orb_r * 0.95, 0.0),
            orb_r,
            MAT_LUMINOUS,
        );
    }

    b.build()
}
