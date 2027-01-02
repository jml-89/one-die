//! The water-skin fitted over the terrain: a basin's Quiet Eye is a still eye of the skin.

use glam::Vec2;
use one_die_sim_core::surface_height;
use one_die_terrain::basin_in_cell;

#[test]
fn surface_swell_is_gentle_and_flattens_in_eye() {
    let b0 = basin_in_cell(0, 0);
    let mut max_open = 0.0_f32;
    let mut max_eye = 0.0_f32;
    for k in 0..40 {
        let t = k as f32 * 0.25;
        max_open = max_open.max(surface_height(Vec2::new(1.5, -1.2), t, 0.7).abs());
        max_eye = max_eye.max(surface_height(b0.center, t, 0.7).abs());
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
