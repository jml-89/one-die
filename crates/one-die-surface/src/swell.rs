//! The shape of the living water-skin: its swell height and normal at a point and an instant.
//!
//! The skin knows nothing of what lies beneath it. It only asks where the nearest [`StillEye`]
//! is, because the swell flattens to a mirror inside one and ridges in a ring around it.

use num_traits::Float;

use glam::{Vec2, Vec3};

/// A spot over which the water-skin lies still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StillEye {
    /// Horizontal center of the still spot.
    pub center: Vec2,
    /// Radius within which the skin is calm.
    pub radius: f32,
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Living water-skin vertical swell height `y` around `0.0` at `pos_xz`, given the still `eye`
/// nearest to that point.
///
/// Gentle and organic so whatever rests on the skin visibly breathes on surface tension;
/// flattens to mirror-calm inside the eye and grows slightly choppier when rushed.
#[must_use]
pub fn swell_height(pos_xz: Vec2, eye: StillEye, time: f32, calmness: f32) -> f32 {
    let bd = pos_xz.distance(eye.center);
    let in_eye = 1.0 - smoothstep(eye.radius * 0.45, eye.radius * 1.15, bd);
    let agitation = 1.0 - calmness.clamp(0.0, 1.0);

    // Slow primary aqueous breath + cross-swell weft.
    let swell1 = (pos_xz.x * 0.48 + pos_xz.y * 0.31 + time * 1.15).sin();
    let swell2 = (pos_xz.x * -0.34 + pos_xz.y * 0.56 - time * 0.88).cos();
    let chop = (pos_xz.x * 1.35 - pos_xz.y * 1.18 + time * 2.9).sin() * agitation * 0.45;

    // Subtle concentric spiral ridge along the eye's rim.
    let rim_ring = (-(bd - eye.radius * 1.55).powi(2) / (eye.radius * 1.1).powi(2)).exp()
        * (bd * 2.4 - time * 1.55).sin()
        * 0.35;

    let amp = (0.022 + agitation * 0.016) * (1.0 - in_eye * 0.78);
    (swell1 * 0.52 + swell2 * 0.38 + chop + rim_ring) * amp
}

/// Approximate upward unit normal of the living water-skin at `(pos_xz, time)`.
///
/// `eye_near` answers which [`StillEye`] is nearest to a point; it is asked once for each of
/// the four points the slope is measured between.
#[must_use]
pub fn swell_normal(
    pos_xz: Vec2,
    time: f32,
    calmness: f32,
    eye_near: impl Fn(Vec2) -> StillEye,
) -> Vec3 {
    let eps = 0.18;
    let height = |at: Vec2| swell_height(at, eye_near(at), time, calmness);
    let hx =
        (height(pos_xz + Vec2::new(eps, 0.0)) - height(pos_xz - Vec2::new(eps, 0.0))) / (2.0 * eps);
    let hz =
        (height(pos_xz + Vec2::new(0.0, eps)) - height(pos_xz - Vec2::new(0.0, eps))) / (2.0 * eps);
    // Keep surface tilt subtle so the die never looks jittery, just gently cradled on swells.
    Vec3::new(-hx * 1.4, 1.0, -hz * 1.4).normalize()
}
