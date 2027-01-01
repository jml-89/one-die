//! Each part of the pond tested alone: the value goes in, the value comes out, and no other
//! part of the pond needs to exist. What a part needs from the rest arrives as plain values.

use glam::Vec2;
use one_die_pond::{
    CreatureMood, Larder, Lcg, Mood, PondCreature, PondState, QuietEye, RippleSeed, Ripples, Shoal,
};
use one_die_terrain::basin_in_cell;

#[test]
fn a_ripple_spreads_ring_by_ring_and_then_retires() {
    let seed = RippleSeed::new(Vec2::new(2.0, -1.0), 0, 2.0, 0.5, 1.0);
    let ripples = Ripples::none().with_ripple(seed);

    let (ripples, first) = ripples.spread(0.25);
    assert_eq!(first.len(), 1);
    assert!((first[0].sweep.from_radius - 0.0).abs() < 1e-6);
    assert!((first[0].sweep.to_radius - 0.5).abs() < 1e-6);

    // The next ring starts exactly where the last one ended.
    let (ripples, second) = ripples.spread(0.25);
    assert!((second[0].sweep.from_radius - 0.5).abs() < 1e-6);
    assert!((second[0].sweep.to_radius - 1.0).abs() < 1e-6);

    let (_, after) = ripples.spread(0.25);
    assert!(after.is_empty(), "a ripple past its max age is gone");
}

#[test]
fn a_call_wave_is_echoed_at_most_eight_times() {
    let mut ripples = Ripples::none().with_ripple(RippleSeed::new(Vec2::ZERO, 2, 1.0, 9.0, 1.0));
    let mut echoes = 0;
    for _ in 0..20 {
        let (next, echo) = ripples.echoed(0);
        ripples = next;
        echoes += usize::from(echo.is_some());
    }
    assert_eq!(echoes, 8);
}

#[test]
fn quick_taps_agitate_the_mood_more_than_slow_ones() {
    let calm = Mood {
        calmness: 0.9,
        last_tap_time_sec: 10.0,
        ..Mood::untouched()
    };
    let (quick, since_quick) = calm.on_tap(10.2);
    let (slow, since_slow) = calm.on_tap(14.0);

    assert!(since_quick < since_slow);
    assert!(quick.calmness < slow.calmness);
    assert!(slow.calmness < calm.calmness);
    assert!(calm.awed(5.0).awe <= 1.0);
}

#[test]
fn food_is_offered_in_clusters_and_eaten_by_slot() {
    let rng = Lcg::from_seed(7);
    let (larder, after) = Larder::empty().with_cluster(rng, Vec2::new(1.0, 1.0), 5, 0.0, 0.6);
    assert_eq!(larder.active_count(), 5);
    assert_ne!(after, rng, "scattering a cluster draws on chance");

    // The same chance scatters the same cluster.
    let (again, _) = Larder::empty().with_cluster(rng, Vec2::new(1.0, 1.0), 5, 0.0, 0.6);
    assert_eq!(again, larder);

    let eaten: Vec<usize> = larder
        .pellets
        .iter()
        .enumerate()
        .filter_map(|(slot, p)| p.active.then_some(slot))
        .take(2)
        .collect();
    assert_eq!(larder.without(&eaten).active_count(), 3);
}

#[test]
fn a_calm_vigil_awakens_the_quiet_eye_once() {
    let mut eye = QuietEye::over(basin_in_cell(0, 0));
    let mut awakenings = 0;
    for _ in 0..(60 * 20) {
        let (next, awakened) = eye.keep_vigil(1.0 / 60.0, true, 1.0, 0.9);
        eye = next;
        awakenings += usize::from(awakened);
    }
    assert_eq!(awakenings, 1);
    assert!(eye.already_awakened());

    // A restless floater lets the charge drain away again.
    let (drained, _) = eye.clone().keep_vigil(1.0, false, 1.0, 0.9);
    assert!(drained.charge < eye.charge);
}

#[test]
fn a_strike_overhead_startles_only_the_creatures_beneath_it() {
    // Borrow one native creature; the shoal under test holds nothing else.
    let native = PondCreature {
        mood: CreatureMood::Cruise,
        startle_cooldown: 0.0,
        ..PondState::with_seed(3).shoal.creatures[0]
    };
    let shoal = Shoal {
        creatures: vec![native],
        next_id: native.id + 1,
    };
    let above = Vec2::new(native.pos.x, native.pos.z);

    let (unmoved, count, refresh) = shoal.clone().startled(above, 0.1);
    assert_eq!(
        (count, refresh),
        (0, false),
        "a faint touch startles no one"
    );
    assert_eq!(unmoved, shoal);

    let (far, count, _) = shoal.clone().startled(above + Vec2::new(40.0, 0.0), 1.0);
    assert_eq!(count, 0);
    assert_eq!(far, shoal);

    let (bolted, count, refresh) = shoal.startled(above, 1.0);
    assert_eq!((count, refresh), (1, true));
    assert_eq!(bolted.creatures[0].mood, CreatureMood::Startled);
}
