//! The pond's shape as stateless functions of position and time.

use glam::Vec2;
use one_die_terrain::*;

#[test]
fn origin_is_welcoming_sunlit_shallows() {
    let y0 = bed_y(Vec2::ZERO);
    assert!(
        (-2.55..=-1.75).contains(&y0),
        "origin should be shallow sunlit shelf, got {y0}"
    );
    assert!(
        depth_norm(Vec2::ZERO) < 0.20,
        "origin depth_norm should be shallow, got {}",
        depth_norm(Vec2::ZERO)
    );
}

#[test]
fn first_spiral_basin_is_deep_and_reachable() {
    let b0 = nearest_basin(Vec2::ZERO);
    assert_eq!(b0.cell, (0, 0));
    let dist = b0.center.length();
    assert!(
        (9.0..=15.0).contains(&dist),
        "first basin should be a rewarding wander away, got {dist}"
    );
    let center_y = bed_y(b0.center);
    assert!(
        center_y < -5.0,
        "spiral basin eye should drop into deep indigo water, got {center_y}"
    );
    assert!(
        depth_norm(b0.center) > 0.80,
        "spiral basin center should register as deep, got {}",
        depth_norm(b0.center)
    );
}

#[test]
fn basin_weird_attractor_pulls_outer_orbits_rim_and_calms_eye() {
    let b0 = basin_in_cell(0, 0);

    let outer_pos = b0.center + Vec2::new(b0.eye_radius * 3.1, 0.0);
    let outer = attractor_flow(outer_pos, 1.0);
    assert!(
        outer.outer_pull > 0.25,
        "outer ring should pull gently inward: {outer:?}"
    );
    assert!(outer.in_eye < 0.05);

    let rim_pos = b0.center + Vec2::new(b0.eye_radius * 1.42, 0.0);
    let rim = attractor_flow(rim_pos, 1.0);
    assert!(
        rim.rim_push > 0.80,
        "inner rim should provide soft orbital push: {rim:?}"
    );
    assert!(
        rim.flow_xz.y.abs() > rim.flow_xz.x.abs(),
        "rim flow should be predominantly tangential swirl: {:?}",
        rim.flow_xz
    );

    let eye = attractor_flow(b0.center, 1.0);
    assert!(eye.in_eye > 0.95);
    assert!(
        eye.flow_xz.length() < 0.05,
        "quiet eye flow should be calm, got {}",
        eye.flow_xz.length()
    );
}

#[test]
fn drop_off_slope_is_detectable_by_creatures() {
    let b0 = basin_in_cell(0, 0);
    let dir = b0.center.normalize();
    let mut max_grad = 0.0_f32;
    for step in 1..40 {
        let p = dir * (step as f32 * 0.35);
        max_grad = max_grad.max(bed_gradient(p).length());
    }
    assert!(
        max_grad > 0.35,
        "should have a clear underwater drop-off gradient along approach, max={max_grad}"
    );
}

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

#[test]
fn abyssal_basin_and_carved_channels_span_wide_depth_range() {
    let b0 = basin_in_cell(0, 0);
    let eye_y = bed_y(b0.center);
    assert!(
        eye_y < -6.8,
        "spiral basin should plunge deep into murky extinction, got {eye_y}"
    );

    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for iz in -12..=12 {
        for ix in -12..=12 {
            let p = Vec2::new(ix as f32 * 1.4, iz as f32 * 1.4);
            let y = bed_y(p);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    assert!(
        max_y > -2.1 && min_y < -6.0,
        "lakebed should span sunlit shallows to deep murky cuts: [{min_y}, {max_y}]"
    );
}

#[test]
fn miniature_biomes_span_all_five_habitats_within_initial_region() {
    assert_eq!(biome_at(Vec2::ZERO), BiomeKind::LotusShallows);
    let b0 = basin_in_cell(0, 0);
    assert_eq!(biome_at(b0.center), BiomeKind::BasinSanctuary);

    let mut saw_lotus = false;
    let mut saw_meadow = false;
    let mut saw_terrace = false;
    let mut saw_grotto = false;
    let mut saw_sanctuary = false;

    for iz in -10..=10 {
        for ix in -10..=10 {
            let p = Vec2::new(ix as f32 * 1.4, iz as f32 * 1.4);
            match biome_at(p) {
                BiomeKind::LotusShallows => saw_lotus = true,
                BiomeKind::ReedMeadow => saw_meadow = true,
                BiomeKind::EelgrassTerrace => saw_terrace = true,
                BiomeKind::LanternGrotto => saw_grotto = true,
                BiomeKind::BasinSanctuary => saw_sanctuary = true,
            }
        }
    }
    assert!(
        saw_lotus && saw_meadow && saw_terrace && saw_grotto && saw_sanctuary,
        "expected all 5 miniature biomes in initial region: lotus={saw_lotus}, meadow={saw_meadow}, terrace={saw_terrace}, grotto={saw_grotto}, sanctuary={saw_sanctuary}"
    );
}
