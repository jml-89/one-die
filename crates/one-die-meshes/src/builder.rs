//! Flat-shaded mesh construction primitives shared by every builder.

use glam::Vec3;

use crate::mesh::{CpuMesh, VERTEX_STRIDE_FLOATS};

pub(crate) struct MeshBuilder {
    vertices: Vec<f32>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    pub(crate) fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(1024),
            indices: Vec::with_capacity(512),
        }
    }

    /// Emits a flat-faceted CCW outward triangle. Faceted origami creases catch crisp Sobel ink lines.
    pub(crate) fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, mat_id: f32) {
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
    pub(crate) fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, mat_id: f32) {
        self.tri(a, b, c, mat_id);
        self.tri(a, c, d, mat_id);
    }

    /// Emits a thin double-sided diamond/quad fin so fins read cleanly from every 3D angle.
    pub(crate) fn fin_quad(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        mat_top: f32,
        mat_bot: f32,
    ) {
        self.quad(a, b, c, d, mat_top);
        self.quad(a, d, c, b, mat_bot);
    }

    /// Emits a thin double-sided triangle fin.
    pub(crate) fn fin_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, mat_top: f32, mat_bot: f32) {
        self.tri(a, b, c, mat_top);
        self.tri(a, c, b, mat_bot);
    }

    /// Emits a faceted 4-point cross-section loft along the X axis (`+X` nose to `-X` tail).
    /// Each ring is `[top, left(+Z), bottom, right(-Z)]`.
    pub(crate) fn loft_x_rings(&mut self, rings: &[[Vec3; 4]], top_mats: &[f32], bot_mats: &[f32]) {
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
    pub(crate) fn cap_x_ring(
        &mut self,
        ring: [Vec3; 4],
        tip: Vec3,
        front: bool,
        mat_top: f32,
        mat_bot: f32,
    ) {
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
    pub(crate) fn tiny_octa(&mut self, c: Vec3, r: f32, mat_id: f32) {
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
    pub(crate) fn frustum(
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

    pub(crate) fn build(self) -> CpuMesh {
        CpuMesh {
            vertices: self.vertices,
            indices: self.indices,
        }
    }
}

/// Builds a 4-point diamond cross-section at `x` with vertical bounds `(y_top, y_bot)` and half-width `w`.
pub(crate) fn x_ring(x: f32, y_top: f32, y_bot: f32, w: f32) -> [Vec3; 4] {
    let ym = f32::midpoint(y_top, y_bot);
    [
        Vec3::new(x, y_top, 0.0),
        Vec3::new(x, ym, w),
        Vec3::new(x, y_bot, 0.0),
        Vec3::new(x, ym, -w),
    ]
}
