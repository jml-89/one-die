//! The seeded generator is a value: the same generator always yields the same draw.

use one_die_kernel::Rng;

#[test]
fn a_generator_is_a_value_and_draws_never_disturb_it() {
    let rng = Rng::from_seed(42);
    let (first, next) = rng.next_u64();
    assert_eq!(
        rng.next_u64(),
        (first, next),
        "drawing twice from one value agrees"
    );
    assert_ne!(next.next_u64().0, first, "the returned generator moves on");
    assert_eq!(Rng::from_seed(0), Rng::from_seed(0x9E37_79B9_7F4A_7C15));
}

#[test]
fn floats_stay_inside_their_half_open_ranges() {
    let mut rng = Rng::from_seed(7);
    for _ in 0..10_000 {
        let (unit, after_unit) = rng.next_f32();
        assert!((0.0..1.0).contains(&unit));
        let (ranged, after_range) = after_unit.range(-2.5, 4.0);
        assert!((-2.5..4.0).contains(&ranged));
        rng = after_range;
    }
}
