//! The water-skin as a value: taps and splashes in, arrivals and fading marks out.

use glam::Vec2;
use one_die_surface::{
    Footprint, Splash, TapWave, WaterSkin, WaveArrival, MAX_RIPPLES, TAP_WAVE_MAX_AGE,
};

const DT: f32 = 1.0 / 120.0;

const fn floater_at(center_xz: Vec2) -> Footprint {
    Footprint {
        center_xz,
        radius: 0.42,
    }
}

/// Steps `skin` `steps` times beneath `floater`, collecting every arrival.
fn run(skin: WaterSkin, steps: usize, floater: Footprint) -> (WaterSkin, Vec<WaveArrival>) {
    (0..steps).fold((skin, Vec::new()), |(skin, mut all), _| {
        let (skin, arrivals) = skin.step(DT, floater);
        all.extend(arrivals);
        (skin, all)
    })
}

#[test]
fn tap_wave_reaches_a_distant_floater_once_after_travelling() {
    let floater = floater_at(Vec2::ZERO);
    let skin = WaterSkin::new().tap(Vec2::new(-2.0, 0.0));

    // The crest needs (2.0 - 0.42) / 5.2 s, about 37 ticks, to cover the gap.
    let (skin, early) = run(skin, 30, floater);
    assert_eq!(early, []);
    assert_eq!(skin.wave_fronts().len(), 1);

    let (skin, arrivals) = run(skin, 20, floater);
    assert_eq!(
        arrivals,
        [WaveArrival {
            origin_xz: Vec2::new(-2.0, 0.0),
            strength: 1.0,
        }]
    );

    // It never arrives twice, and it dies out after its lifetime.
    let (skin, late) = run(skin, 400, floater);
    assert_eq!(late, []);
    assert_eq!(skin.wave_fronts(), []);
    assert!(skin.snapshot().tap_waves.iter().all(|w| !w.active));
}

#[test]
fn tap_beneath_the_floater_arrives_on_the_next_step() {
    let skin = WaterSkin::new().tap(Vec2::new(1.1, 1.0));
    let (_, arrivals) = skin.step(DT, floater_at(Vec2::new(1.0, 1.0)));
    assert_eq!(arrivals.len(), 1);
}

#[test]
fn splashes_leave_clamped_ripples_that_fade_and_recycle() {
    let skin = (0..=MAX_RIPPLES).fold(WaterSkin::new(), |skin, i| {
        skin.splash(Splash {
            pos_xz: Vec2::new(i as f32, 0.0),
            strength: 5.0,
            seed: 1.0,
        })
    });
    assert!(skin.ripples.iter().all(|r| r.active && r.strength <= 1.0));
    assert!(
        (skin.ripples[0].pos_xz.x - MAX_RIPPLES as f32).abs() < f32::EPSILON,
        "the oldest slot is recycled first"
    );

    let (skin, _) = run(skin, 400, floater_at(Vec2::ZERO));
    assert!(skin.ripples.iter().all(|r| !r.active));
}

#[test]
fn stepping_leaves_the_original_skin_untouched() {
    let before = WaterSkin::new().tap(Vec2::new(3.0, 0.0));
    let (after, _) = before.clone().step(DT, floater_at(Vec2::ZERO));
    assert_ne!(before, after);
    assert_eq!(before, WaterSkin::new().tap(Vec2::new(3.0, 0.0)));
}

#[test]
fn a_wave_about_to_expire_can_be_written_as_a_literal() {
    // The state a test wants is just data: no need to step for 2.6 s to get there.
    let mut skin = WaterSkin::new();
    skin.tap_waves[0] = TapWave {
        origin_xz: Vec2::new(50.0, 0.0),
        age: TAP_WAVE_MAX_AGE,
        strength: 1.0,
        reached_floater: false,
        active: true,
    };
    let (skin, arrivals) = skin.step(DT, floater_at(Vec2::ZERO));
    assert_eq!(arrivals, [], "it died before covering 50 units");
    assert!(!skin.tap_waves[0].active);
    assert_eq!(
        skin.wave_fronts().len(),
        1,
        "its last front is still reported"
    );
}
