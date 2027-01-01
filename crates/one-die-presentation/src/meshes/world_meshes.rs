use glam::Vec3;

use super::die_mesh::{DieMesh, VERTEX_STRIDE_FLOATS};

/// Material IDs stored in `a_face_id` for 3D underwater pond meshes (distinct from pond bed 0.0,
/// die 1..6, and glass pane 20.0).
pub const MAT_STOCK: f32 = 10.0;
pub const MAT_VERMILION: f32 = 11.0;
pub const MAT_COBALT: f32 = 12.0;
pub const MAT_CHARCOAL: f32 = 13.0;
/// Material ID for self-luminous deep-water bio-lantern accents that glow warmly through murky depth.
pub const MAT_LUMINOUS: f32 = 14.0;
/// Material ID for Sunken Relic cores that rest as dark stone when dormant and ignite when awakened.
pub const MAT_RELIC_CORE: f32 = 15.0;
/// Material ID for the translucent glass pane resting at `y ≈ 0` above the pond.
pub const MAT_GLASS: f32 = 20.0;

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
        #[expect(
            clippy::cast_possible_truncation,
            reason = "procedural origami meshes contain far fewer than u32::MAX vertices"
        )]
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

    /// Emits a thin double-sided diamond/quad fin so fins read cleanly from every 3D angle.
    fn fin_quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, mat_top: f32, mat_bot: f32) {
        self.quad(a, b, c, d, mat_top);
        self.quad(a, d, c, b, mat_bot);
    }

    /// Emits a thin double-sided triangle fin.
    fn fin_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, mat_top: f32, mat_bot: f32) {
        self.tri(a, b, c, mat_top);
        self.tri(a, c, b, mat_bot);
    }

    /// Emits a faceted 4-point cross-section loft along the X axis (`+X` nose to `-X` tail).
    /// Each ring is `[top, left(+Z), bottom, right(-Z)]`.
    fn loft_x_rings(&mut self, rings: &[[Vec3; 4]], top_mats: &[f32], bot_mats: &[f32]) {
        for seg in 0..(rings.len() - 1) {
            let f = rings[seg]; // front (+X side)
            let b = rings[seg + 1]; // back (-X side)
            let mt = top_mats[seg];
            let mb = bot_mats[seg];
            // Top-left (+Y, +Z): outward normal points (+Y, +Z).
            self.quad(f[0], b[0], b[1], f[1], mt);
            // Bottom-left (-Y, +Z): outward normal points (-Y, +Z).
            self.quad(f[1], b[1], b[2], f[2], mb);
            // Bottom-right (-Y, -Z): outward normal points (-Y, -Z).
            self.quad(f[2], b[2], b[3], f[3], mb);
            // Top-right (+Y, -Z): outward normal points (+Y, -Z).
            self.quad(f[3], b[3], b[0], f[0], mt);
        }
    }

    /// Caps a 4-point ring to a nose tip (`front = true` faces `+X`, `false` faces `-X`).
    fn cap_x_ring(&mut self, ring: [Vec3; 4], tip: Vec3, front: bool, mat_top: f32, mat_bot: f32) {
        if front {
            self.tri(tip, ring[0], ring[1], mat_top);
            self.tri(tip, ring[1], ring[2], mat_bot);
            self.tri(tip, ring[2], ring[3], mat_bot);
            self.tri(tip, ring[3], ring[0], mat_top);
        } else {
            self.tri(tip, ring[1], ring[0], mat_top);
            self.tri(tip, ring[2], ring[1], mat_bot);
            self.tri(tip, ring[3], ring[2], mat_bot);
            self.tri(tip, ring[0], ring[3], mat_top);
        }
    }

    /// Emits a small faceted cube/gem centered at `c` with half-size `r` (great for crisp eyes!).
    fn tiny_octa(&mut self, c: Vec3, r: f32, mat_id: f32) {
        let px = c + Vec3::new(r, 0.0, 0.0);
        let nx = c + Vec3::new(-r, 0.0, 0.0);
        let py = c + Vec3::new(0.0, r, 0.0);
        let ny = c + Vec3::new(0.0, -r, 0.0);
        let pz = c + Vec3::new(0.0, 0.0, r);
        let nz = c + Vec3::new(0.0, 0.0, -r);

        self.tri(py, pz, px, mat_id);
        self.tri(py, px, nz, mat_id);
        self.tri(py, nz, nx, mat_id);
        self.tri(py, nx, pz, mat_id);

        self.tri(ny, px, pz, mat_id);
        self.tri(ny, nz, px, mat_id);
        self.tri(ny, nx, nz, mat_id);
        self.tri(ny, pz, nx, mat_id);
    }

    /// Emits a vertical regular n-gon frustum from `(y0, r0)` to `(y1, r1)` with optional caps.
    #[expect(
        clippy::too_many_arguments,
        reason = "procedural frustum geometry helper parameterized by top/bottom ring dimensions and caps"
    )]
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
            self.quad(b0, b1, t1, t0, mat_id);
            if cap_top && r1 > 1e-4 {
                self.tri(Vec3::new(0.0, y1, 0.0), t0, t1, mat_id);
            }
            if cap_bottom && r0 > 1e-4 {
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

/// Builds a 4-point diamond cross-section at `x` with vertical bounds `(y_top, y_bot)` and half-width `w`.
fn x_ring(x: f32, y_top: f32, y_bot: f32, w: f32) -> [Vec3; 4] {
    let ym = f32::midpoint(y_top, y_bot);
    [
        Vec3::new(x, y_top, 0.0),
        Vec3::new(x, ym, w),
        Vec3::new(x, y_bot, 0.0),
        Vec3::new(x, ym, -w),
    ]
}

/// Builds a subdivided horizontal grid on `y = 0` centered at origin for smooth vertex displacement.
fn build_subdivided_plane(half_extent: f32, segments: usize, mat_id: f32) -> DieMesh {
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

    DieMesh { vertices, indices }
}

/// Builds the subdivided 3D pond-bed grid (`a_face_id = 0.0`) displaced by bathymetry in the vertex shader.
#[must_use]
pub fn build_pond_bed_mesh(half_extent: f32, segments: usize) -> DieMesh {
    build_subdivided_plane(half_extent, segments, 0.0)
}

/// Builds the subdivided living water-skin mesh (`a_face_id = MAT_GLASS`) that undulates softly with swells.
#[must_use]
pub fn build_water_skin_mesh(half_extent: f32, segments: usize) -> DieMesh {
    build_subdivided_plane(half_extent, segments, MAT_GLASS)
}

/// Builds the translucent surface quad (`a_face_id = MAT_GLASS`) centered at origin on `y = 0`.
#[must_use]
pub fn build_glass_mesh(half_extent: f32) -> DieMesh {
    build_subdivided_plane(half_extent, 1, MAT_GLASS)
}

/// Builds a weathered Sunken Stone Ring resting deep inside each Spiral Basin's Quiet Eye.
/// Unit ring radius `~1.0`, rooted at `y = 0` so scaling by `basin.eye_radius * 0.78` frames the eye.
#[must_use]
pub fn build_stone_ring_mesh() -> DieMesh {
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

/// Native Pond Inhabitant: Sculpted Origami Calico Koi (facing `+X`, ivory stock with bold vermilion patches & swept fins).
#[must_use]
pub fn build_koi_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();

    let rings = [
        x_ring(0.32, 0.075, -0.065, 0.115),  // head crown
        x_ring(0.14, 0.125, -0.100, 0.165),  // plump shoulders
        x_ring(-0.08, 0.115, -0.090, 0.135), // mid-saddle
        x_ring(-0.28, 0.068, -0.055, 0.068), // tail taper
        x_ring(-0.42, 0.036, -0.030, 0.028), // peduncle
    ];
    let top_mats = [MAT_VERMILION, MAT_STOCK, MAT_VERMILION, MAT_COBALT];
    let bot_mats = [MAT_STOCK, MAT_STOCK, MAT_STOCK, MAT_STOCK];

    b.loft_x_rings(&rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rings[0],
        Vec3::new(0.45, 0.01, 0.0),
        true,
        MAT_STOCK,
        MAT_STOCK,
    );
    b.cap_x_ring(
        rings[4],
        Vec3::new(-0.46, 0.0, 0.0),
        false,
        MAT_VERMILION,
        MAT_STOCK,
    );

    // Expressive charcoal eyes on both sides of the snout.
    b.tiny_octa(Vec3::new(0.33, 0.038, 0.088), 0.026, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.33, 0.038, -0.088), 0.026, MAT_CHARCOAL);

    // Graceful swept pectoral fins (left +Z and right -Z).
    for sign in [1.0_f32, -1.0] {
        let root_f = Vec3::new(0.20, -0.01, sign * 0.13);
        let root_b = Vec3::new(0.02, -0.02, sign * 0.13);
        let mid_out = Vec3::new(0.04, -0.03, sign * 0.34);
        let tip = Vec3::new(-0.15, -0.04, sign * 0.27);
        b.fin_quad(root_f, mid_out, tip, root_b, MAT_STOCK, MAT_VERMILION);
    }

    // Upright sculpted vermilion dorsal fin ridge.
    b.fin_quad(
        Vec3::new(0.14, 0.115, 0.0),
        Vec3::new(0.02, 0.225, 0.0),
        Vec3::new(-0.20, 0.185, 0.0),
        Vec3::new(-0.18, 0.085, 0.0),
        MAT_VERMILION,
        MAT_VERMILION,
    );

    // Sweeping forked origami koi tail fin!
    let t_root = Vec3::new(-0.40, 0.0, 0.0);
    let t_mid = Vec3::new(-0.52, 0.0, 0.0);
    let t_up = Vec3::new(-0.68, 0.12, 0.09);
    let t_dn = Vec3::new(-0.68, -0.06, -0.09);
    let t_up_l = Vec3::new(-0.68, 0.12, -0.09);
    let t_dn_l = Vec3::new(-0.68, -0.06, 0.09);
    b.fin_tri(t_root, t_up, t_mid, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(t_root, t_up_l, t_mid, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(t_root, t_mid, t_dn, MAT_STOCK, MAT_VERMILION);
    b.fin_tri(t_root, t_mid, t_dn_l, MAT_STOCK, MAT_VERMILION);

    b.build()
}

/// Native Pond Inhabitant: Zippy Schooling Minnow / Tadpole (facing `+X`, deep cobalt back, ivory belly, vermilion tail flick).
#[must_use]
pub fn build_minnow_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();

    let rings = [
        x_ring(0.16, 0.055, -0.048, 0.082),
        x_ring(0.04, 0.068, -0.056, 0.090),
        x_ring(-0.10, 0.045, -0.038, 0.048),
        x_ring(-0.22, 0.022, -0.018, 0.018),
    ];
    let top_mats = [MAT_COBALT, MAT_COBALT, MAT_CHARCOAL];
    let bot_mats = [MAT_STOCK, MAT_STOCK, MAT_COBALT];

    b.loft_x_rings(&rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rings[0],
        Vec3::new(0.25, 0.005, 0.0),
        true,
        MAT_COBALT,
        MAT_STOCK,
    );
    b.cap_x_ring(
        rings[3],
        Vec3::new(-0.25, 0.0, 0.0),
        false,
        MAT_CHARCOAL,
        MAT_COBALT,
    );

    // Cute bright eyes on plump tadpole-minnow head.
    b.tiny_octa(Vec3::new(0.16, 0.026, 0.068), 0.020, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.16, 0.026, -0.068), 0.020, MAT_CHARCOAL);

    // Tiny darting side fins.
    for sign in [1.0_f32, -1.0] {
        b.fin_tri(
            Vec3::new(0.07, -0.01, sign * 0.08),
            Vec3::new(-0.04, -0.02, sign * 0.19),
            Vec3::new(-0.06, -0.01, sign * 0.06),
            MAT_STOCK,
            MAT_COBALT,
        );
    }

    // Lively vermilion-tipped darting tail fin.
    b.fin_tri(
        Vec3::new(-0.21, 0.0, 0.0),
        Vec3::new(-0.38, 0.065, 0.0),
        Vec3::new(-0.35, -0.055, 0.0),
        MAT_VERMILION,
        MAT_COBALT,
    );

    b.build()
}

/// Native Pond Inhabitant: Charming Domed-Shell Pond Turtle (facing `+X`, 4 paddling flippers animated in Mode 2).
#[must_use]
pub fn build_turtle_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();

    // Domed hexagonal carapace: ivory underside rim, cobalt faceted plates, vermilion dorsal crest!
    let sides = 6usize;
    let step = std::f32::consts::TAU / sides as f32;
    let shell_pt = |i: usize, rx: f32, rz: f32, y: f32| {
        let a = (i as f32) * step;
        Vec3::new(a.cos() * rx, y, -a.sin() * rz)
    };
    let top_center = Vec3::new(0.0, 0.185, 0.0);
    let bot_center = Vec3::new(0.0, -0.075, 0.0);

    for i in 0..sides {
        let next = (i + 1) % sides;
        let rim0 = shell_pt(i, 0.29, 0.24, 0.0);
        let rim1 = shell_pt(next, 0.29, 0.24, 0.0);
        let mid0 = shell_pt(i, 0.20, 0.165, 0.115);
        let mid1 = shell_pt(next, 0.20, 0.165, 0.115);
        let low0 = shell_pt(i, 0.23, 0.19, -0.05);
        let low1 = shell_pt(next, 0.23, 0.19, -0.05);

        // Upper carapace facets (cobalt sides + vermilion crown plates along front/back ridge).
        let crown_mat = if i == 0 || i == 2 || i == 3 || i == 5 {
            MAT_VERMILION
        } else {
            MAT_COBALT
        };
        b.quad(rim0, rim1, mid1, mid0, MAT_COBALT);
        b.tri(mid0, mid1, top_center, crown_mat);

        // Warm ivory plastron belly & rim lip.
        b.quad(low0, low1, rim1, rim0, MAT_STOCK);
        b.tri(bot_center, low1, low0, MAT_STOCK);
    }

    // Cute poking-out faceted turtle head at `+X`.
    let head_rings = [
        x_ring(0.44, 0.055, -0.025, 0.068),
        x_ring(0.35, 0.062, -0.032, 0.075),
        x_ring(0.24, 0.048, -0.030, 0.055),
    ];
    b.loft_x_rings(
        &head_rings,
        &[MAT_STOCK, MAT_STOCK],
        &[MAT_STOCK, MAT_STOCK],
    );
    b.cap_x_ring(
        head_rings[0],
        Vec3::new(0.50, 0.015, 0.0),
        true,
        MAT_STOCK,
        MAT_STOCK,
    );
    b.tiny_octa(Vec3::new(0.43, 0.038, 0.058), 0.022, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.43, 0.038, -0.058), 0.022, MAT_CHARCOAL);

    // Little pointed tail at `-X`.
    let tail_base = x_ring(-0.26, 0.018, -0.022, 0.032);
    b.cap_x_ring(
        tail_base,
        Vec3::new(-0.39, -0.01, 0.0),
        false,
        MAT_CHARCOAL,
        MAT_STOCK,
    );

    // 4 broad diamond paddling flippers extending out to |z| = 0.44 (animated by Mode 2!).
    for sign in [1.0_f32, -1.0] {
        // Front flipper
        let f_in_f = Vec3::new(0.20, -0.01, sign * 0.16);
        let f_in_b = Vec3::new(0.05, -0.02, sign * 0.16);
        let f_mid = Vec3::new(0.22, -0.015, sign * 0.34);
        let f_tip = Vec3::new(0.07, -0.03, sign * 0.45);
        b.fin_quad(f_in_f, f_mid, f_tip, f_in_b, MAT_STOCK, MAT_COBALT);

        // Rear flipper
        let r_in_f = Vec3::new(-0.10, -0.015, sign * 0.15);
        let r_in_b = Vec3::new(-0.23, -0.02, sign * 0.14);
        let r_mid = Vec3::new(-0.18, -0.025, sign * 0.32);
        let r_tip = Vec3::new(-0.32, -0.035, sign * 0.36);
        b.fin_quad(r_in_f, r_mid, r_tip, r_in_b, MAT_COBALT, MAT_STOCK);
    }

    b.build()
}

/// Native Deep Basin Inhabitant: Giant Whiskered Mystery Carp / Royal Pond Leviathan (facing `+X`).
#[must_use]
pub fn build_leviathan_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();

    let rings = [
        x_ring(0.56, 0.115, -0.095, 0.185),  // broad noble snout
        x_ring(0.28, 0.185, -0.145, 0.255),  // massive shoulders
        x_ring(-0.04, 0.175, -0.135, 0.220), // royal mid-body
        x_ring(-0.34, 0.125, -0.095, 0.145), // rear taper
        x_ring(-0.58, 0.068, -0.055, 0.068), // tail base
        x_ring(-0.74, 0.042, -0.036, 0.035), // peduncle
    ];
    let top_mats = [
        MAT_VERMILION,
        MAT_STOCK,
        MAT_VERMILION,
        MAT_STOCK,
        MAT_VERMILION,
    ];
    let bot_mats = [MAT_STOCK, MAT_STOCK, MAT_STOCK, MAT_COBALT, MAT_STOCK];

    b.loft_x_rings(&rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rings[0],
        Vec3::new(0.74, 0.01, 0.0),
        true,
        MAT_VERMILION,
        MAT_STOCK,
    );
    b.cap_x_ring(
        rings[5],
        Vec3::new(-0.80, 0.0, 0.0),
        false,
        MAT_VERMILION,
        MAT_STOCK,
    );

    // Bold eyes & royal cobalt forehead diamond.
    b.tiny_octa(Vec3::new(0.54, 0.065, 0.145), 0.038, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.54, 0.065, -0.145), 0.038, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.46, 0.135, 0.0), 0.048, MAT_COBALT);

    // Sweeping twin catfish/carp whisker barbels curving gracefully back from the snout!
    for sign in [1.0_f32, -1.0] {
        let w0 = Vec3::new(0.64, 0.00, sign * 0.12);
        let w1 = Vec3::new(0.56, 0.02, sign * 0.34);
        let w2 = Vec3::new(0.32, 0.01, sign * 0.46);
        let w0b = Vec3::new(0.58, -0.02, sign * 0.12);
        let w1b = Vec3::new(0.50, -0.01, sign * 0.30);
        b.fin_quad(w0, w1, w1b, w0b, MAT_CHARCOAL, MAT_CHARCOAL);
        b.fin_tri(w1, w2, w1b, MAT_VERMILION, MAT_CHARCOAL);
    }

    // Wide flowing wing-like pectoral fins.
    for sign in [1.0_f32, -1.0] {
        let r0 = Vec3::new(0.34, -0.02, sign * 0.21);
        let r1 = Vec3::new(0.06, -0.03, sign * 0.20);
        let m0 = Vec3::new(0.14, -0.04, sign * 0.54);
        let tip = Vec3::new(-0.22, -0.05, sign * 0.46);
        b.fin_quad(r0, m0, tip, r1, MAT_VERMILION, MAT_STOCK);
    }

    // Tall royal cobalt-and-vermilion dorsal ridge.
    b.fin_quad(
        Vec3::new(0.28, 0.175, 0.0),
        Vec3::new(0.08, 0.345, 0.0),
        Vec3::new(-0.34, 0.285, 0.0),
        Vec3::new(-0.30, 0.120, 0.0),
        MAT_COBALT,
        MAT_VERMILION,
    );

    // Grand sweeping double-lobed ribbon tail!
    let t_root = Vec3::new(-0.72, 0.0, 0.0);
    let t_mid = Vec3::new(-0.92, 0.0, 0.0);
    let upper_left = Vec3::new(-1.18, 0.18, 0.15);
    let upper_right = Vec3::new(-1.18, 0.18, -0.15);
    let lower_left = Vec3::new(-1.14, -0.10, 0.14);
    let lower_right = Vec3::new(-1.14, -0.10, -0.14);
    b.fin_tri(t_root, upper_left, t_mid, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(t_root, upper_right, t_mid, MAT_VERMILION, MAT_STOCK);
    b.fin_tri(t_root, t_mid, lower_left, MAT_STOCK, MAT_VERMILION);
    b.fin_tri(t_root, t_mid, lower_right, MAT_STOCK, MAT_VERMILION);

    b.build()
}

/// Native Floating Sanctuary: Notched Origami Lily Pad with a Cupped Vermilion Lotus Blossom.
#[must_use]
pub fn build_lily_pad_mesh() -> DieMesh {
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
pub fn build_kelp_mesh() -> DieMesh {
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

/// Face 1 (Vermilion Offering): Plump Faceted Vermilion Food Pellet (unit radius ~1.0, scaled by pellet).
#[must_use]
pub fn build_pellet_mesh() -> DieMesh {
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
pub fn build_bubble_mesh() -> DieMesh {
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

/// Native Deep-Water Inhabitant: Luminous Lantern Fish (facing `+X`, delicate veil fins & glowing bio-lantern lure).
#[must_use]
pub fn build_lantern_mesh() -> DieMesh {
    let mut b = MeshBuilder::new();

    let rings = [
        x_ring(0.24, 0.072, -0.068, 0.095),
        x_ring(0.08, 0.118, -0.105, 0.125),
        x_ring(-0.10, 0.095, -0.088, 0.092),
        x_ring(-0.26, 0.048, -0.044, 0.042),
        x_ring(-0.38, 0.025, -0.022, 0.020),
    ];
    let top_mats = [MAT_COBALT, MAT_STOCK, MAT_LUMINOUS, MAT_COBALT];
    let bot_mats = [MAT_LUMINOUS, MAT_LUMINOUS, MAT_STOCK, MAT_STOCK];

    b.loft_x_rings(&rings, &top_mats, &bot_mats);
    b.cap_x_ring(
        rings[0],
        Vec3::new(0.35, 0.008, 0.0),
        true,
        MAT_STOCK,
        MAT_LUMINOUS,
    );
    b.cap_x_ring(
        rings[4],
        Vec3::new(-0.42, 0.0, 0.0),
        false,
        MAT_LUMINOUS,
        MAT_STOCK,
    );

    // Expressive dark eyes + glowing lateral flank ember gems.
    b.tiny_octa(Vec3::new(0.25, 0.036, 0.078), 0.024, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.25, 0.036, -0.078), 0.024, MAT_CHARCOAL);
    b.tiny_octa(Vec3::new(0.06, -0.015, 0.118), 0.028, MAT_LUMINOUS);
    b.tiny_octa(Vec3::new(0.06, -0.015, -0.118), 0.028, MAT_LUMINOUS);

    // Graceful arching forehead filament & suspended glowing lantern orb ahead of the snout!
    let f0 = Vec3::new(0.22, 0.082, 0.0);
    let f1 = Vec3::new(0.34, 0.175, 0.0);
    let f2 = Vec3::new(0.47, 0.125, 0.0);
    b.fin_tri(
        f0,
        f1,
        f0 + Vec3::new(0.04, -0.015, 0.0),
        MAT_CHARCOAL,
        MAT_CHARCOAL,
    );
    b.fin_tri(
        f1,
        f2,
        f1 + Vec3::new(0.02, -0.022, 0.0),
        MAT_CHARCOAL,
        MAT_CHARCOAL,
    );
    b.tiny_octa(Vec3::new(0.48, 0.105, 0.0), 0.056, MAT_LUMINOUS);

    // Flowing translucent pectoral veil fins.
    for sign in [1.0_f32, -1.0] {
        let root_f = Vec3::new(0.14, -0.015, sign * 0.10);
        let root_b = Vec3::new(-0.04, -0.025, sign * 0.09);
        let mid_out = Vec3::new(-0.02, -0.04, sign * 0.30);
        let tip = Vec3::new(-0.24, -0.05, sign * 0.25);
        b.fin_quad(root_f, mid_out, tip, root_b, MAT_STOCK, MAT_LUMINOUS);
    }

    // Tall sweeping lantern-tipped dorsal ribbon fin.
    b.fin_quad(
        Vec3::new(0.10, 0.112, 0.0),
        Vec3::new(-0.04, 0.255, 0.0),
        Vec3::new(-0.30, 0.215, 0.0),
        Vec3::new(-0.20, 0.068, 0.0),
        MAT_LUMINOUS,
        MAT_STOCK,
    );

    // Long, ethereal forked veil tail fin catching light in the dark water.
    let t_root = Vec3::new(-0.36, 0.0, 0.0);
    let t_mid = Vec3::new(-0.50, 0.0, 0.0);
    let t_up = Vec3::new(-0.76, 0.16, 0.06);
    let t_up_r = Vec3::new(-0.76, 0.16, -0.06);
    let t_dn = Vec3::new(-0.74, -0.14, -0.06);
    let t_dn_r = Vec3::new(-0.74, -0.14, 0.06);
    b.fin_tri(t_root, t_up, t_mid, MAT_LUMINOUS, MAT_STOCK);
    b.fin_tri(t_root, t_up_r, t_mid, MAT_LUMINOUS, MAT_STOCK);
    b.fin_tri(t_root, t_mid, t_dn, MAT_STOCK, MAT_LUMINOUS);
    b.fin_tri(t_root, t_mid, t_dn_r, MAT_STOCK, MAT_LUMINOUS);

    b.build()
}

/// Freshwater Drop-Off Flora: Tall Sinuous Ribbon Eelgrass (`Vallisneria`, rooted at `y = 0`).
/// Long tapering blades rise out of murky shelves so sunlit upper tips sway into the visible cone.
#[must_use]
pub fn build_eelgrass_mesh() -> DieMesh {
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
pub fn build_hornwort_mesh() -> DieMesh {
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
pub fn build_cattail_mesh() -> DieMesh {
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
pub fn build_duckweed_mesh() -> DieMesh {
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
pub fn build_water_fern_mesh() -> DieMesh {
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
pub fn build_river_fan_mesh() -> DieMesh {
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
pub fn build_spore_pod_mesh() -> DieMesh {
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

/// Benthic Landmark: Clustered Smooth River Boulders & Moss Cushions (`y = 0` at pond bed).
#[must_use]
pub fn build_river_boulders_mesh() -> DieMesh {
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
pub fn build_sunken_driftwood_mesh() -> DieMesh {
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
pub fn build_stepped_stones_mesh() -> DieMesh {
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
pub fn build_grotto_arch_mesh() -> DieMesh {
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

/// Suspended Water Mote: Tiny Faceted Silt / Plankton Speck (unit radius ~1.0, scaled very small).
#[must_use]
pub fn build_mote_speck_mesh() -> DieMesh {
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
pub fn build_mote_petal_mesh() -> DieMesh {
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
pub fn build_mote_spore_mesh() -> DieMesh {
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
pub fn build_sunken_obelisk_mesh() -> DieMesh {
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
pub fn build_sunken_gate_mesh() -> DieMesh {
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
pub fn build_tide_dial_mesh() -> DieMesh {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_mesh(name: &str, mesh: &DieMesh, allow_glass: bool) {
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
            let valid = (9.5..=15.5).contains(&mat)
                || (allow_glass && ((mat - MAT_GLASS).abs() < 0.1 || mat.abs() < 0.1));
            assert!(valid, "{name} material id out of valid range: {mat}");
        }
    }

    #[test]
    fn all_pond_meshes_are_valid() {
        assert_valid_mesh("pond_bed", &build_pond_bed_mesh(24.0, 24), true);
        assert_valid_mesh("water_skin", &build_water_skin_mesh(18.0, 20), true);
        assert_valid_mesh("glass", &build_glass_mesh(34.0), true);
        assert_valid_mesh("stone_ring", &build_stone_ring_mesh(), false);
        assert_valid_mesh("koi", &build_koi_mesh(), false);
        assert_valid_mesh("minnow", &build_minnow_mesh(), false);
        assert_valid_mesh("turtle", &build_turtle_mesh(), false);
        assert_valid_mesh("leviathan", &build_leviathan_mesh(), false);
        assert_valid_mesh("lantern", &build_lantern_mesh(), false);
        assert_valid_mesh("lily_pad", &build_lily_pad_mesh(), false);
        assert_valid_mesh("kelp", &build_kelp_mesh(), false);
        assert_valid_mesh("eelgrass", &build_eelgrass_mesh(), false);
        assert_valid_mesh("hornwort", &build_hornwort_mesh(), false);
        assert_valid_mesh("cattail", &build_cattail_mesh(), false);
        assert_valid_mesh("water_fern", &build_water_fern_mesh(), false);
        assert_valid_mesh("river_fan", &build_river_fan_mesh(), false);
        assert_valid_mesh("spore_pod", &build_spore_pod_mesh(), false);
        assert_valid_mesh("duckweed", &build_duckweed_mesh(), false);
        assert_valid_mesh("river_boulders", &build_river_boulders_mesh(), false);
        assert_valid_mesh("sunken_driftwood", &build_sunken_driftwood_mesh(), false);
        assert_valid_mesh("stepped_stones", &build_stepped_stones_mesh(), false);
        assert_valid_mesh("grotto_arch", &build_grotto_arch_mesh(), false);
        assert_valid_mesh("sunken_obelisk", &build_sunken_obelisk_mesh(), false);
        assert_valid_mesh("sunken_gate", &build_sunken_gate_mesh(), false);
        assert_valid_mesh("tide_dial", &build_tide_dial_mesh(), false);
        assert_valid_mesh("pellet", &build_pellet_mesh(), false);
        assert_valid_mesh("bubble", &build_bubble_mesh(), false);
        assert_valid_mesh("mote_speck", &build_mote_speck_mesh(), false);
        assert_valid_mesh("mote_petal", &build_mote_petal_mesh(), false);
        assert_valid_mesh("mote_spore", &build_mote_spore_mesh(), false);
    }
}
