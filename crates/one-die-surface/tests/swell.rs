//! The skin's shape as a function: a point, an instant and the nearest still eye in, a height out.

use glam::{Vec2, Vec3};
use one_die_surface::{swell_height, swell_normal, StillEye};

const EYE: StillEye = StillEye {
    center: Vec2::new(10.0, 0.0),
    radius: 2.0,
};

#[test]
fn the_swell_is_gentle_and_flattens_inside_a_still_eye() {
    let mut max_open = 0.0_f32;
    let mut max_eye = 0.0_f32;
    for k in 0..40 {
        let t = k as f32 * 0.25;
        max_open = max_open.max(swell_height(Vec2::new(-4.0, 3.0), EYE, t, 0.7).abs());
        max_eye = max_eye.max(swell_height(EYE.center, EYE, t, 0.7).abs());
    }
    assert!(
        max_open > 0.008 && max_open < 0.055,
        "open swell={max_open}"
    );
    assert!(
        max_eye < max_open * 0.5,
        "eye should be much calmer: eye={max_eye}, open={max_open}"
    );
}

#[test]
fn agitated_water_swells_higher_than_calm_water() {
    let peak = |calmness: f32| {
        (0..80)
            .map(|k| swell_height(Vec2::new(-4.0, 3.0), EYE, k as f32 * 0.125, calmness).abs())
            .fold(0.0_f32, f32::max)
    };
    assert!(peak(0.1) > peak(1.0));
}

#[test]
fn the_normal_is_a_unit_vector_that_stays_close_to_upright() {
    for k in 0..40 {
        let n = swell_normal(Vec2::new(1.5, -1.2), k as f32 * 0.25, 0.4, |_| EYE);
        assert!((n.length() - 1.0).abs() < 1e-4);
        assert!(n.dot(Vec3::Y) > 0.98, "tilt stays subtle: {n:?}");
    }
}
