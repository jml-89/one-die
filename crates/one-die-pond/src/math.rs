//! Small stateless helpers shared by the pond's parts.

/// Wraps an angle into `-PI..PI`.
pub(crate) fn wrap_angle(a: f32) -> f32 {
    num_traits::Euclid::rem_euclid(&(a + core::f32::consts::PI), &core::f32::consts::TAU)
        - core::f32::consts::PI
}
