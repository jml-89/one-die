//! Where the water-skin meets the pond bed: the skin's swell fitted over the terrain's basins.
//!
//! The water-skin only asks where its still eyes are, and the terrain only knows where its
//! Spiral Basins lie. This module is the one place that says a basin's Quiet Eye *is* a still
//! eye of the skin, and it publishes the composed surface for presentation to sample.

use glam::{Vec2, Vec3};
use one_die_surface::{swell_height, swell_normal, StillEye};
use one_die_terrain::{nearest_basin, SpiralBasin};

/// The still eye the skin sees over `basin`.
const fn eye_over(basin: SpiralBasin) -> StillEye {
    StillEye {
        center: basin.center,
        radius: basin.eye_radius,
    }
}

/// Living water-skin vertical swell height `y` around `0.0` at `pos_xz`.
#[must_use]
pub fn surface_height(pos_xz: Vec2, time: f32, calmness: f32) -> f32 {
    surface_height_with_basin(pos_xz, nearest_basin(pos_xz), time, calmness)
}

/// [`surface_height`] given the Spiral Basin nearest to `pos_xz`, for callers that sample many
/// times at a fixed point and can look the basin up once.
#[must_use]
pub fn surface_height_with_basin(
    pos_xz: Vec2,
    basin: SpiralBasin,
    time: f32,
    calmness: f32,
) -> f32 {
    swell_height(pos_xz, eye_over(basin), time, calmness)
}

/// Approximate upward unit normal of the living water-skin at `(pos_xz, time)`.
#[must_use]
pub fn surface_normal(pos_xz: Vec2, time: f32, calmness: f32) -> Vec3 {
    swell_normal(pos_xz, time, calmness, |at| eye_over(nearest_basin(at)))
}
