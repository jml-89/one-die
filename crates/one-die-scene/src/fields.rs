//! Terrain fields: the shape of the pond sampled onto grids for a rendering backend.
//!
//! A backend must draw the bed and the water-skin exactly where the simulation believes they
//! are, but it must not know *how* the simulation shapes them: a second copy of that math in a
//! shader silently drifts and has to be rewritten whenever world generation changes. So the
//! domain's terrain functions are sampled here, and the backend receives only samples:
//!
//! - the **bed field** carries, per texel, the bed height and the biome climate. It is static,
//!   so only texels that newly entered the window are re-sampled as the camera travels;
//! - the **skin field** carries the water-skin height, which moves every frame and is therefore
//!   re-sampled under the whole skin mesh each frame.
//!
//! Both are *toroidal*: the sample at integer grid index `(gx, gz)`, whose world position is
//! `(gx, gz) * texel_size`, is stored at texel `(gx mod N, gz mod N)`. A backend reconstructs
//! the field at any world position inside the window by bilinear interpolation of the four
//! surrounding texels, with wrap-around indexing, and never needs to know where the window is.

use core::fmt;

use glam::Vec2;
use one_die_meshes::{WATER_SKIN_HALF_EXTENT, WATER_SKIN_SEGMENTS};
use one_die_sim::{bed_y, biome_climate, nearest_basin, surface_height_with_basin, SpiralBasin};

/// Texels along each side of the bed field.
pub const BED_FIELD_RESOLUTION: u32 = 512;
/// World-space distance between neighboring bed field texels: a quarter of the bed mesh's
/// vertex step, fine enough for per-pixel shading of terrace edges and channel banks.
pub const BED_FIELD_TEXEL_SIZE: f32 = 0.125;
/// Channels per bed field texel: `[bed height, biome climate]`.
pub const BED_FIELD_CHANNELS: u32 = 2;

/// Texels along each side of the skin field.
pub const SKIN_FIELD_RESOLUTION: u32 = 128;
/// World-space distance between neighboring skin field texels: half the skin mesh's vertex
/// step, so every vertex lands exactly on a sample and has neighbors close enough for a slope.
pub const SKIN_FIELD_TEXEL_SIZE: f32 = WATER_SKIN_HALF_EXTENT / WATER_SKIN_SEGMENTS as f32;
/// Channels per skin field texel: `[water-skin height]`.
pub const SKIN_FIELD_CHANNELS: u32 = 1;

/// Texels from the center of the skin mesh to its rim, plus two so slopes can be taken there.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "a mesh segment count is a small constant"
)]
const SKIN_MESH_REACH_TEXELS: i32 = WATER_SKIN_SEGMENTS as i32 + 2;

/// How far below the physical `y = 0` water-skin datum the skin is drawn, so the resting die's
/// underside never z-fights with it.
const SKIN_DRAW_OFFSET_Y: f32 = -0.002;

/// Layout of one toroidal field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldGrid {
    /// World-space distance between neighboring texels.
    pub texel_size: f32,
    /// Texels along each side; always a power of two, so wrap-around is a bit mask.
    pub resolution: u32,
    /// Floats per texel.
    pub channels: u32,
}

/// Fresh samples for one rectangle of a field's texels.
#[derive(Clone, PartialEq)]
pub struct FieldPatch {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Row-major samples, `width * height * channels` floats.
    pub texels: Vec<f32>,
}

impl fmt::Debug for FieldPatch {
    /// Prints a digest of the samples rather than tens of thousands of floats, so traces stay
    /// readable and cheap while still changing whenever any sample does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut digest = 0xcbf2_9ce4_8422_2325_u64;
        for sample in &self.texels {
            digest = (digest ^ u64::from(sample.to_bits())).wrapping_mul(0x0000_0100_0000_01b3);
        }
        f.debug_struct("FieldPatch")
            .field("x", &self.x)
            .field("y", &self.y)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("samples", &self.texels.len())
            .field("digest", &digest)
            .finish()
    }
}

/// One frame's updates to a toroidal field.
///
/// Patches are a stream: a backend keeps the field between frames and must apply every frame's
/// patches, in order. See [`crate::SceneExtractor::resend_fields`] for starting over.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldFrame {
    pub grid: FieldGrid,
    pub patches: Vec<FieldPatch>,
}

/// A rectangle of texels, in texture coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TexelRect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// The square of integer grid indices a toroidal field currently holds.
#[derive(Clone, Copy, Debug)]
struct Window {
    resolution: i32,
    /// Lowest grid index covered along each axis, or `None` before the first placement.
    origin: Option<(i32, i32)>,
}

impl Window {
    const fn new(resolution: u32) -> Self {
        Self {
            resolution: resolution.cast_signed(),
            origin: None,
        }
    }

    /// Centers the window on `center` (a grid index pair) and returns the texel rectangles whose
    /// grid indices were not covered before and so need fresh samples.
    fn center_on(&mut self, center: (i32, i32)) -> Vec<TexelRect> {
        let n = self.resolution;
        let new = (center.0 - n / 2, center.1 - n / 2);
        let old = self.origin.replace(new);
        let whole = TexelRect {
            x: 0,
            y: 0,
            width: n,
            height: n,
        };
        let Some(old) = old else {
            return vec![whole];
        };
        let (dx, dz) = (new.0 - old.0, new.1 - old.1);
        if dx.abs() >= n || dz.abs() >= n {
            return vec![whole];
        }

        let mut dirty = Vec::new();
        for gx in entered(old.0, new.0, n) {
            dirty.push(TexelRect {
                x: gx.rem_euclid(n),
                y: 0,
                width: 1,
                height: n,
            });
        }
        for gz in entered(old.1, new.1, n) {
            dirty.push(TexelRect {
                x: 0,
                y: gz.rem_euclid(n),
                width: n,
                height: 1,
            });
        }
        dirty
    }

    /// The grid index pair currently stored at texel `(tx, ty)`.
    fn grid_index(&self, tx: i32, ty: i32) -> (i32, i32) {
        let n = self.resolution;
        let (ox, oz) = self.origin.unwrap_or((0, 0));
        (ox + (tx - ox).rem_euclid(n), oz + (ty - oz).rem_euclid(n))
    }

    /// World-space position of the sample stored at texel `(tx, ty)`.
    fn world_xz(&self, tx: i32, ty: i32, texel_size: f32) -> Vec2 {
        let (gx, gz) = self.grid_index(tx, ty);
        Vec2::new(gx as f32, gz as f32) * texel_size
    }
}

/// Grid indices along one axis that a window of `n` indices covers at origin `new` but did not
/// at origin `old` (for a shift of fewer than `n` indices).
const fn entered(old: i32, new: i32, n: i32) -> core::ops::Range<i32> {
    if new > old {
        (old + n)..(new + n)
    } else {
        new..old
    }
}

/// Splits the run of `len` grid indices starting at `lo` into the (at most two) runs of
/// texels `(start, len)` it occupies on a torus of `n` texels.
fn wrapped_spans(lo: i32, len: i32, n: i32) -> impl Iterator<Item = (i32, i32)> {
    let start = lo.rem_euclid(n);
    let first = len.min(n - start);
    [(start, first), (0, len - first)]
        .into_iter()
        .filter(|&(_, span)| span > 0)
}

/// Nearest grid index to world coordinate `world` on a grid of `texel_size`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "world coordinates divided by a texel size stay far inside the i32 range"
)]
fn nearest_index(world: f32, texel_size: f32) -> i32 {
    (world / texel_size).round() as i32
}

const fn texel_count(rect: TexelRect) -> usize {
    (rect.width.cast_unsigned() as usize) * (rect.height.cast_unsigned() as usize)
}

const fn patch(rect: TexelRect, texels: Vec<f32>) -> FieldPatch {
    FieldPatch {
        x: rect.x.cast_unsigned(),
        y: rect.y.cast_unsigned(),
        width: rect.width.cast_unsigned(),
        height: rect.height.cast_unsigned(),
        texels,
    }
}

/// Samples the domain's terrain into the fields a backend draws from.
#[derive(Clone, Debug)]
pub(crate) struct FieldBaker {
    bed: Window,
    skin: Window,
    /// The Spiral Basin nearest to each skin texel, so the per-frame skin bake does not repeat
    /// that search; refreshed only for texels that enter the window.
    skin_basins: Vec<SpiralBasin>,
}

impl FieldBaker {
    pub(crate) fn new() -> Self {
        let skin_texels = (SKIN_FIELD_RESOLUTION * SKIN_FIELD_RESOLUTION) as usize;
        Self {
            bed: Window::new(BED_FIELD_RESOLUTION),
            skin: Window::new(SKIN_FIELD_RESOLUTION),
            skin_basins: vec![nearest_basin(Vec2::ZERO); skin_texels],
        }
    }

    /// Forgets what has been sent, so the next frame carries both fields whole.
    pub(crate) const fn reset(&mut self) {
        self.bed.origin = None;
        self.skin.origin = None;
    }

    /// Re-centers the bed field on `center_xz` and samples the texels that entered it.
    pub(crate) fn bake_bed(&mut self, center_xz: Vec2) -> FieldFrame {
        let center = (
            nearest_index(center_xz.x, BED_FIELD_TEXEL_SIZE),
            nearest_index(center_xz.y, BED_FIELD_TEXEL_SIZE),
        );
        let dirty = self.bed.center_on(center);
        let patches = dirty
            .into_iter()
            .map(|rect| {
                let mut texels =
                    Vec::with_capacity(texel_count(rect) * BED_FIELD_CHANNELS as usize);
                for ty in rect.y..rect.y + rect.height {
                    for tx in rect.x..rect.x + rect.width {
                        let pos = self.bed.world_xz(tx, ty, BED_FIELD_TEXEL_SIZE);
                        texels.push(bed_y(pos));
                        texels.push(biome_climate(pos));
                    }
                }
                patch(rect, texels)
            })
            .collect();
        FieldFrame {
            grid: FieldGrid {
                texel_size: BED_FIELD_TEXEL_SIZE,
                resolution: BED_FIELD_RESOLUTION,
                channels: BED_FIELD_CHANNELS,
            },
            patches,
        }
    }

    /// Re-centers the skin field on `center_xz` (the center of the skin mesh) and samples the
    /// part under the mesh at `sim_time_sec`.
    pub(crate) fn bake_skin(
        &mut self,
        center_xz: Vec2,
        sim_time_sec: f32,
        calmness: f32,
    ) -> FieldFrame {
        let n = SKIN_FIELD_RESOLUTION.cast_signed();
        let center = (
            nearest_index(center_xz.x, SKIN_FIELD_TEXEL_SIZE),
            nearest_index(center_xz.y, SKIN_FIELD_TEXEL_SIZE),
        );
        for rect in self.skin.center_on(center) {
            for ty in rect.y..rect.y + rect.height {
                for tx in rect.x..rect.x + rect.width {
                    let pos = self.skin.world_xz(tx, ty, SKIN_FIELD_TEXEL_SIZE);
                    self.skin_basins[(ty * n + tx).cast_unsigned() as usize] = nearest_basin(pos);
                }
            }
        }

        // Only the texels under the skin mesh (plus a margin for slopes at its rim) are ever
        // read, so only those are sampled; on the torus they form up to four rectangles.
        let reach = SKIN_MESH_REACH_TEXELS;
        let side = reach * 2 + 1;
        let mut patches = Vec::with_capacity(4);
        for (y, height) in wrapped_spans(center.1 - reach, side, n) {
            for (x, width) in wrapped_spans(center.0 - reach, side, n) {
                let rect = TexelRect {
                    x,
                    y,
                    width,
                    height,
                };
                let mut texels = Vec::with_capacity(texel_count(rect));
                for ty in y..y + height {
                    for tx in x..x + width {
                        let pos = self.skin.world_xz(tx, ty, SKIN_FIELD_TEXEL_SIZE);
                        let basin = self.skin_basins[(ty * n + tx).cast_unsigned() as usize];
                        texels.push(
                            SKIN_DRAW_OFFSET_Y
                                + surface_height_with_basin(pos, basin, sim_time_sec, calmness),
                        );
                    }
                }
                patches.push(patch(rect, texels));
            }
        }
        FieldFrame {
            grid: FieldGrid {
                texel_size: SKIN_FIELD_TEXEL_SIZE,
                resolution: SKIN_FIELD_RESOLUTION,
                channels: SKIN_FIELD_CHANNELS,
            },
            patches,
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    reason = "test grids are small and their indices are exact in every numeric type used"
)]
mod tests {
    use one_die_sim::surface_height;

    use super::*;

    /// A backend's copy of a field: applies patches and reconstructs values the way a shader does.
    struct Receiver {
        grid: FieldGrid,
        texels: Vec<f32>,
    }

    impl Receiver {
        fn new(grid: FieldGrid) -> Self {
            let len = (grid.resolution * grid.resolution * grid.channels) as usize;
            Self {
                grid,
                texels: vec![f32::NAN; len],
            }
        }

        fn apply(&mut self, frame: &FieldFrame) {
            assert_eq!(frame.grid, self.grid);
            let (n, c) = (self.grid.resolution as usize, self.grid.channels as usize);
            for p in &frame.patches {
                let (w, h) = (p.width as usize, p.height as usize);
                assert_eq!(p.texels.len(), w * h * c);
                for row in 0..h {
                    for col in 0..w {
                        let dst = ((p.y as usize + row) * n + p.x as usize + col) * c;
                        let src = (row * w + col) * c;
                        self.texels[dst..dst + c].copy_from_slice(&p.texels[src..src + c]);
                    }
                }
            }
        }

        fn texel(&self, gx: i32, gz: i32, channel: usize) -> f32 {
            let n = self.grid.resolution.cast_signed();
            let (tx, ty) = (gx.rem_euclid(n) as usize, gz.rem_euclid(n) as usize);
            self.texels
                [(ty * self.grid.resolution as usize + tx) * self.grid.channels as usize + channel]
        }

        /// Wrap-around bilinear reconstruction, exactly as the shaders do it.
        fn sample(&self, pos: Vec2, channel: usize) -> f32 {
            let grid_pos = pos / self.grid.texel_size;
            let base = grid_pos.floor();
            let frac = grid_pos - base;
            let (gx, gz) = (base.x as i32, base.y as i32);
            let near = self.texel(gx, gz, channel)
                + (self.texel(gx + 1, gz, channel) - self.texel(gx, gz, channel)) * frac.x;
            let far = self.texel(gx, gz + 1, channel)
                + (self.texel(gx + 1, gz + 1, channel) - self.texel(gx, gz + 1, channel)) * frac.x;
            near + (far - near) * frac.y
        }
    }

    fn bed_grid() -> FieldGrid {
        FieldGrid {
            texel_size: BED_FIELD_TEXEL_SIZE,
            resolution: BED_FIELD_RESOLUTION,
            channels: BED_FIELD_CHANNELS,
        }
    }

    #[test]
    fn bed_field_is_the_terrain_at_every_texel_and_close_between_them() {
        let mut baker = FieldBaker::new();
        let mut rx = Receiver::new(bed_grid());
        let center = Vec2::new(3.5, -2.0);
        rx.apply(&baker.bake_bed(center));

        let mut worst = 0.0_f32;
        for i in -192..=192 {
            for j in -192..=192 {
                // On a texel: the reconstruction is the terrain function itself, bit for bit.
                let node = center + Vec2::new(i as f32, j as f32) * BED_FIELD_TEXEL_SIZE;
                assert_eq!(rx.sample(node, 0).to_bits(), bed_y(node).to_bits());
                assert_eq!(rx.sample(node, 1).to_bits(), biome_climate(node).to_bits());
                // Between texels: bilinear interpolation stays within a stated error, even across
                // the steepest channel banks. (The bed mesh it displaces is twice as coarse.)
                let mid = node + Vec2::new(0.11, 0.07);
                worst = worst.max((rx.sample(mid, 0) - bed_y(mid)).abs());
            }
        }
        assert!(
            worst < 0.25,
            "bilinear bed reconstruction drifted {worst} from the terrain"
        );
    }

    #[test]
    fn travelling_resamples_only_what_entered_and_matches_a_fresh_bake() {
        let mut baker = FieldBaker::new();
        let mut rx = Receiver::new(bed_grid());
        let whole = baker.bake_bed(Vec2::ZERO);
        let whole_len = whole.patches.iter().map(|p| p.texels.len()).sum::<usize>();
        rx.apply(&whole);

        // Standing still sends nothing.
        assert_eq!(baker.bake_bed(Vec2::ZERO).patches, []);

        // A walk with steps in every direction, including back across the origin.
        let mut pos = Vec2::ZERO;
        for step in [
            Vec2::new(0.5, 0.0),
            Vec2::new(1.5, -0.5),
            Vec2::new(-4.0, 2.5),
            Vec2::new(0.0, -7.0),
            Vec2::new(-9.5, 9.5),
        ] {
            pos += step;
            let frame = baker.bake_bed(pos);
            let sent = frame.patches.iter().map(|p| p.texels.len()).sum::<usize>();
            assert!(
                sent > 0 && sent < whole_len / 2,
                "sent {sent} of {whole_len}"
            );
            rx.apply(&frame);
        }

        let mut fresh = Receiver::new(bed_grid());
        fresh.apply(&FieldBaker::new().bake_bed(pos));
        assert!(
            rx.texels
                .iter()
                .zip(&fresh.texels)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "incremental updates diverged from a fresh bake at the same place"
        );

        // A jump farther than the window is wide, and an explicit reset, both resend everything.
        let jumped = baker.bake_bed(pos + Vec2::splat(500.0));
        assert_eq!(jumped.patches.len(), 1);
        assert_eq!(jumped.patches[0].texels.len(), whole_len);
        baker.reset();
        assert_eq!(
            baker.bake_bed(pos + Vec2::splat(500.0)).patches[0]
                .texels
                .len(),
            whole_len
        );
    }

    /// The shaders this replaces were handed a single Spiral Basin (the one nearest the die) and
    /// carved only that one into the bed, so a second basin in view was drawn as flat shelf up
    /// to 4.7 units above where the simulation stood its flora and relics. Sampling the terrain
    /// instead of re-deriving it makes that class of disagreement impossible.
    #[test]
    fn bed_field_carves_every_basin_in_view_not_just_the_nearest_to_the_die() {
        let die = Vec2::new(17.5, -5.0);
        let far_point = Vec2::new(27.5, -5.0);
        assert_ne!(
            nearest_basin(die),
            nearest_basin(far_point),
            "the probe point must belong to a different basin than the die"
        );

        let mut baker = FieldBaker::new();
        let mut rx = Receiver::new(bed_grid());
        rx.apply(&baker.bake_bed(die));
        assert!((rx.sample(far_point, 0) - bed_y(far_point)).abs() < 0.06);
    }

    #[test]
    fn skin_field_is_the_water_skin_under_every_mesh_vertex_each_frame() {
        let mut baker = FieldBaker::new();
        let grid = FieldGrid {
            texel_size: SKIN_FIELD_TEXEL_SIZE,
            resolution: SKIN_FIELD_RESOLUTION,
            channels: SKIN_FIELD_CHANNELS,
        };
        let mut rx = Receiver::new(grid);

        // Travel past a Spiral Basin so cached basins have to follow the window.
        for (frame_idx, center) in [
            Vec2::ZERO,
            Vec2::new(4.5, -3.6),
            Vec2::new(8.1, -7.2),
            Vec2::new(8.1, -7.2),
        ]
        .into_iter()
        .enumerate()
        {
            let (time, calmness) = (frame_idx as f32 * 0.37, 0.3 + frame_idx as f32 * 0.2);
            let frame = baker.bake_skin(center, time, calmness);
            let sampled = frame.patches.iter().map(|p| p.texels.len()).sum::<usize>();
            assert_eq!(sampled, (SKIN_MESH_REACH_TEXELS as usize * 2 + 1).pow(2));
            rx.apply(&frame);
            let half = WATER_SKIN_SEGMENTS as i32 / 2;
            for i in -half..=half {
                for j in -half..=half {
                    // Mesh vertices sit on every second texel.
                    let gx = nearest_index(center.x, SKIN_FIELD_TEXEL_SIZE * 2.0) * 2 + i * 2;
                    let gz = nearest_index(center.y, SKIN_FIELD_TEXEL_SIZE * 2.0) * 2 + j * 2;
                    let vertex = Vec2::new(gx as f32, gz as f32) * SKIN_FIELD_TEXEL_SIZE;
                    let expected = SKIN_DRAW_OFFSET_Y + surface_height(vertex, time, calmness);
                    assert_eq!(rx.texel(gx, gz, 0).to_bits(), expected.to_bits());
                }
            }
        }
    }
}
