use glam::Vec3;

use crate::die_mesh::{DieMesh, VERTEX_STRIDE_FLOATS};

/// Material IDs stored in `a_face_id` for 3D world props (distinct from tabletop 0.0 and die 1..6).
pub const MAT_STOCK: f32 = 10.0;
pub const MAT_VERMILION: f32 = 11.0;
pub const MAT_COBALT: f32 = 12.0;
pub const MAT_CHARCOAL: f32 = 13.0;

struct MeshBuilder {
    vertices: Vec<f32>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(1024),
            indices: Vec::with_capacity(512),
        }
    }

    /// Emits a flat-faceted CCW outward triangle. Faceted origami creases catch crisp Sobel ink lines.
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, mat_id: f32) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        if n.length_squared() < 1e-6 {
            return;
        }
        let base = (self.vertices.len() / VERTEX_STRIDE_FLOATS) as u32;
        for p in [a, b, c] {
            self.vertices
                .extend_from_slice(&[p.x, p.y, p.z, n.x, n.y, n.z, p.x, p.y, p.z, mat_id]);
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// Emits a CCW quad `(a, b, c, d)` split into two triangles.
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, mat_id: f32) {
        self.tri(a, b, c, mat_id);
        self.tri(a, c, d, mat_id);
    }

    /// Emits a vertical regular n-gon frustum from `(y0, r0)` to `(y1, r1)` with optional caps.
    #[allow(clippy::too_many_arguments)]
    fn frustum(
        &mut self,
        sides: usize,
        y0: f32,
        r0: f32,
        y1: f32,
        r1: f32,
        angle_offset: f32,
        cap_bottom: bool,
        cap_top: bool,
        mat_id: f32,
    ) {
        let step = std::f32::consts::TAU / sides as f32;
        let ring = |y: f32, r: f32, i: usize| {
            let a = angle_offset + (i as f32) * step;
            Vec3::new(a.cos() * r, y, -a.sin() * r)
        };

        for i in 0..sides {
            let next = (i + 1) % sides;
            let b0 = ring(y0, r0, i);
            let b1 = ring(y0, r0, next);
            let t0 = ring(y1, r1, i);
            let t1 = ring(y1, r1, next);
            // Outward CCW winding when looking from outside: b0 -> b1 -> t1 -> t0
            self.quad(b0, b1, t1, t0, mat_id);

            if cap_top && r1 > 1e-4 {
                self.tri(Vec3::new(0.0, y1, 0.0), t0, t1, mat_id);
            }
            if cap_bottom && r0 > 1e-4 {
                self.tri(Vec3::new(0.0, y0, 0.0), b1, b0, mat_id);
            }
        }
    }

    /// Emits a pyramid from an n-gon ring at `(y0, r0)` up to apex `(0, y_apex, 0)`.
    #[allow(clippy::too_many_arguments)]
    fn pyramid(
        &mut self,
        sides: usize,
        y0: f32,
        r0: f32,
        y_apex: f32,
        angle_offset: f32,
        cap_bottom: bool,
        mat_id: f32,
    ) {
        let step = std::f32::consts::TAU / sides as f32;
        let apex = Vec3::new(0.0, y_apex, 0.0);
        let ring = |i: usize| {
            let a = angle_offset + (i as f32) * step;
            Vec3::new(a.cos() * r0, y0, -a.sin() * r0)
        };

        for i in 0..sides {
            let next = (i + 1) % sides;
            let b0 = ring(i);
            let b1 = ring(next);
            self.tri(b0, b1, apex, mat_id);
            if cap_bottom {
                self.tri(Vec3::new(0.0, y0, 0.0), b1, b0, mat_id);
            }
        }
    }

    fn build(self) -> DieMesh {
        DieMesh {
            vertices: self.vertices,
            indices: self.indices,
        }
    }
}

/// Face 1: Sculpted origami Sun-Blossom (slender charcoal stem, cobalt leaves, 6 cupped vermilion petals).
pub fn build_blossom_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();

    // Grounded calyx disk & stem.
    b.frustum(6, 0.0, 0.14, 0.06, 0.08, 0.0, true, true, MAT_COBALT);
    b.frustum(6, 0.05, 0.042, 0.38, 0.032, 0.0, false, false, MAT_CHARCOAL);
    b.frustum(6, 0.35, 0.055, 0.42, 0.11, 0.0, false, true, MAT_COBALT);

    // Two folded cobalt origami leaves sprouting mid-stem.
    for side in [0.0_f32, std::f32::consts::PI] {
        let ca = side.cos();
        let sa = side.sin();
        let dir = Vec3::new(ca, 0.0, -sa);
        let perp = Vec3::new(sa, 0.0, ca);

        let root = Vec3::new(0.0, 0.16, 0.0) + dir * 0.03;
        let tip = Vec3::new(0.0, 0.29, 0.0) + dir * 0.26;
        let mid_l = Vec3::new(0.0, 0.24, 0.0) + dir * 0.13 + perp * 0.075;
        let mid_r = Vec3::new(0.0, 0.24, 0.0) + dir * 0.13 - perp * 0.075;
        let spine = Vec3::new(0.0, 0.21, 0.0) + dir * 0.14;

        // Upper and lower leaf facets so it stays solid from every camera angle.
        b.tri(root, mid_r, spine, MAT_COBALT);
        b.tri(root, spine, mid_l, MAT_COBALT);
        b.tri(spine, mid_r, tip, MAT_COBALT);
        b.tri(spine, tip, mid_l, MAT_COBALT);

        b.tri(root, spine, mid_r, MAT_STOCK);
        b.tri(root, mid_l, spine, MAT_STOCK);
        b.tri(spine, tip, mid_r, MAT_STOCK);
        b.tri(spine, mid_l, tip, MAT_STOCK);
    }

    // 6 cupped diamond vermilion origami petals fanning outward around the blossom crown.
    let petal_count = 6;
    for i in 0..petal_count {
        let a = (i as f32) * (std::f32::consts::TAU / petal_count as f32);
        let ca = a.cos();
        let sa = a.sin();
        let dir = Vec3::new(ca, 0.0, -sa);
        let perp = Vec3::new(sa, 0.0, ca);

        let base = Vec3::new(0.0, 0.41, 0.0) + dir * 0.06;
        let mid_center = Vec3::new(0.0, 0.47, 0.0) + dir * 0.22;
        let mid_l = Vec3::new(0.0, 0.51, 0.0) + dir * 0.20 + perp * 0.115;
        let mid_r = Vec3::new(0.0, 0.51, 0.0) + dir * 0.20 - perp * 0.115;
        let tip = Vec3::new(0.0, 0.62, 0.0) + dir * 0.35;
        let under = Vec3::new(0.0, 0.43, 0.0) + dir * 0.22;

        // Top vermilion cupped origami faces.
        b.tri(base, mid_r, mid_center, MAT_VERMILION);
        b.tri(base, mid_center, mid_l, MAT_VERMILION);
        b.tri(mid_center, mid_r, tip, MAT_VERMILION);
        b.tri(mid_center, tip, mid_l, MAT_VERMILION);

        // Warm ivory paper underside for crisp 3D thickness & cast shadows.
        b.tri(base, under, mid_r, MAT_STOCK);
        b.tri(base, mid_l, under, MAT_STOCK);
        b.tri(under, tip, mid_r, MAT_STOCK);
        b.tri(under, mid_l, tip, MAT_STOCK);
    }

    // Sculpted center stamen crown (ivory + charcoal tip).
    b.frustum(6, 0.41, 0.095, 0.50, 0.075, 0.52, false, true, MAT_STOCK);
    b.pyramid(6, 0.50, 0.075, 0.56, 0.52, false, MAT_CHARCOAL);

    b.build()
}

/// Face 2: Sculpted 6-sided Cairn Monolith with beveled capstone and vermilion charge collar.
pub fn build_cairn_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();
    let off = std::f32::consts::FRAC_PI_6;

    // Charcoal footing plinth.
    b.frustum(6, 0.0, 0.26, 0.10, 0.23, off, true, false, MAT_CHARCOAL);
    // Main faceted cobalt standing stone.
    b.frustum(6, 0.10, 0.23, 0.60, 0.165, off, false, false, MAT_COBALT);
    // Vermilion inlay band near the crown.
    b.frustum(
        6,
        0.60,
        0.172,
        0.69,
        0.160,
        off,
        false,
        false,
        MAT_VERMILION,
    );
    // Warm paper-craft beveled capstone.
    b.frustum(6, 0.69, 0.168, 0.78, 0.135, off, false, false, MAT_STOCK);
    b.pyramid(6, 0.78, 0.135, 0.86, off, false, MAT_STOCK);

    b.build()
}

/// Face 3: Origami Wind Pennant / Vane aligned along `+X` (local flow direction).
pub fn build_vane_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();

    // Small cobalt ground button & slender charcoal reed post.
    b.frustum(6, 0.0, 0.09, 0.05, 0.05, 0.0, true, true, MAT_COBALT);
    b.frustum(6, 0.04, 0.028, 0.74, 0.020, 0.0, false, true, MAT_CHARCOAL);

    // Vermilion diamond finial atop the reed pole.
    b.pyramid(
        4,
        0.74,
        0.055,
        0.84,
        std::f32::consts::FRAC_PI_4,
        false,
        MAT_VERMILION,
    );
    b.frustum(
        4,
        0.70,
        0.022,
        0.74,
        0.055,
        std::f32::consts::FRAC_PI_4,
        false,
        false,
        MAT_VERMILION,
    );

    // Sculpted 3D folded origami pennant pointing toward `+X`.
    let p_top = Vec3::new(0.02, 0.70, 0.0);
    let p_bot = Vec3::new(0.02, 0.44, 0.0);
    let p_mid_l = Vec3::new(0.22, 0.59, 0.045);
    let p_mid_r = Vec3::new(0.22, 0.59, -0.045);
    let p_tip = Vec3::new(0.46, 0.61, 0.0);

    // Left/front face (cobalt upper, stock lower) and right/back face for true 3D volume.
    b.tri(p_top, p_mid_l, p_tip, MAT_COBALT);
    b.tri(p_top, p_bot, p_mid_l, MAT_STOCK);
    b.tri(p_bot, p_tip, p_mid_l, MAT_STOCK);

    b.tri(p_top, p_tip, p_mid_r, MAT_COBALT);
    b.tri(p_top, p_mid_r, p_bot, MAT_STOCK);
    b.tri(p_bot, p_mid_r, p_tip, MAT_STOCK);

    b.build()
}

/// Face 4: Miniature Architectural Corner Lantern Bollard framing a Loom Sanctuary.
pub fn build_bollard_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();
    let off = std::f32::consts::FRAC_PI_4;

    // Stepped charcoal base foot.
    b.frustum(4, 0.0, 0.16, 0.06, 0.14, off, true, false, MAT_CHARCOAL);
    // Warm ivory pedestal shaft.
    b.frustum(4, 0.06, 0.13, 0.28, 0.11, off, false, true, MAT_STOCK);
    // Glowing vermilion lantern window core.
    b.frustum(
        4,
        0.28,
        0.095,
        0.40,
        0.095,
        off,
        false,
        false,
        MAT_VERMILION,
    );
    // Overhanging cobalt pagoda roof cap.
    b.frustum(4, 0.40, 0.155, 0.45, 0.14, off, true, false, MAT_COBALT);
    b.pyramid(4, 0.45, 0.14, 0.54, off, false, MAT_COBALT);

    b.build()
}

/// Face 5: Floating 3D Faceted Origami Star (centered at origin, unit radius ~1.0).
pub fn build_star_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();

    // 4-pointed stellated bipyramid: tall vermilion top, crisp cobalt equatorial belt, warm ivory bottom.
    let top = Vec3::new(0.0, 1.15, 0.0);
    let bot = Vec3::new(0.0, -1.05, 0.0);
    let pts = 8usize;
    let step = std::f32::consts::TAU / pts as f32;

    let mut ring = [Vec3::ZERO; 8];
    for (i, slot) in ring.iter_mut().enumerate() {
        let a = (i as f32) * step;
        let r = if i % 2 == 0 { 1.0 } else { 0.48 };
        let y = if i % 2 == 0 { 0.08 } else { -0.04 };
        *slot = Vec3::new(a.cos() * r, y, -a.sin() * r);
    }

    for i in 0..pts {
        let next = (i + 1) % pts;
        let mat_top = if i % 2 == 0 {
            MAT_VERMILION
        } else {
            MAT_COBALT
        };
        let mat_bot = if i % 2 == 0 { MAT_STOCK } else { MAT_VERMILION };
        b.tri(ring[i], ring[next], top, mat_top);
        b.tri(ring[next], ring[i], bot, mat_bot);
    }

    b.build()
}

/// Face 6: Monumental 3-Tiered Stepped Risograph Obelisk / Pagoda with Vermilion Capstone.
pub fn build_obelisk_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();
    let off = std::f32::consts::FRAC_PI_4;

    // Ground plinth (charcoal).
    b.frustum(4, 0.0, 0.40, 0.09, 0.37, off, true, true, MAT_CHARCOAL);
    // Tier 1: broad warm ivory terrace.
    b.frustum(4, 0.09, 0.34, 0.34, 0.30, off, false, true, MAT_STOCK);
    // Tier 1 shadow collar.
    b.frustum(4, 0.34, 0.25, 0.40, 0.26, off, false, false, MAT_COBALT);
    // Tier 2: architectural cobalt middle tower.
    b.frustum(4, 0.40, 0.28, 0.72, 0.23, off, false, true, MAT_COBALT);
    // Tier 2 ivory cornice lip.
    b.frustum(4, 0.72, 0.25, 0.78, 0.21, off, true, true, MAT_STOCK);
    // Tier 3: slender ivory upper shaft with charcoal shadow notch.
    b.frustum(4, 0.78, 0.18, 1.00, 0.15, off, false, true, MAT_STOCK);
    b.frustum(4, 1.00, 0.155, 1.06, 0.145, off, false, false, MAT_CHARCOAL);
    // Iconic Fluorescent Vermilion pyramidion crown.
    b.pyramid(4, 1.06, 0.16, 1.34, off, true, MAT_VERMILION);

    b.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_mesh(name: &str, mesh: &DieMesh) {
        assert!(!mesh.vertices.is_empty(), "{name} has no vertices");
        assert_eq!(mesh.vertices.len() % VERTEX_STRIDE_FLOATS, 0);
        assert!(!mesh.indices.is_empty(), "{name} has no indices");
        assert_eq!(mesh.indices.len() % 3, 0);

        let vert_count = mesh.vertices.len() / VERTEX_STRIDE_FLOATS;
        for &idx in &mesh.indices {
            assert!((idx as usize) < vert_count, "{name} index out of bounds");
        }
        for chunk in mesh.vertices.as_chunks::<VERTEX_STRIDE_FLOATS>().0 {
            let n = Vec3::new(chunk[3], chunk[4], chunk[5]);
            assert!(
                (n.length() - 1.0).abs() < 1e-3,
                "{name} normal not unit length: {}",
                n.length()
            );
            let mat = chunk[9];
            assert!(
                (9.5..=13.5).contains(&mat),
                "{name} material id out of prop range: {mat}"
            );
        }
    }

    #[test]
    fn all_world_prop_meshes_are_valid() {
        assert_valid_mesh("blossom", &build_blossom_mesh());
        assert_valid_mesh("cairn", &build_cairn_mesh());
        assert_valid_mesh("vane", &build_vane_mesh());
        assert_valid_mesh("bollard", &build_bollard_mesh());
        assert_valid_mesh("star", &build_star_mesh());
        assert_valid_mesh("obelisk", &build_obelisk_mesh());
    }
}
