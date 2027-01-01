//! The multi-rate clock and the fixed-step accumulator, exercised as plain values.

use one_die_kernel::time::{
    FixedStepConfig, FixedStepDriver, SimClock, BEHAVIOR_DIVIDER, KINEMATICS_DIVIDER, PHYSICS_HZ,
};

/// Feeds `frames` equal host frames into a fresh driver and returns the total ticks planned.
fn ticks_over(frames: u32, frame_dt: f64) -> u32 {
    (0..frames)
        .fold((FixedStepDriver::default(), 0u32), |(driver, total), _| {
            let (driver, plan) = driver.consume_frame(frame_dt);
            (driver, total + plan.ticks_to_run)
        })
        .1
}

#[test]
fn multi_rate_cadences_align_cleanly_on_integer_divisors() {
    assert_eq!(PHYSICS_HZ, 120);
    assert_eq!(u64::from(PHYSICS_HZ) / KINEMATICS_DIVIDER, 60);
    assert_eq!(u64::from(PHYSICS_HZ) / BEHAVIOR_DIVIDER, 15);

    let one_second: Vec<SimClock> = (0..PHYSICS_HZ)
        .scan(SimClock::new(), |clock, _| {
            *clock = clock.advanced();
            Some(*clock)
        })
        .collect();
    let kin_hits = one_second
        .iter()
        .filter(|clock| clock.tick().runs_kinematics())
        .count();
    let beh_hits = one_second
        .iter()
        .filter(|clock| clock.tick().runs_behavior())
        .count();
    assert_eq!(kin_hits, 60);
    assert_eq!(beh_hits, 15);
    let end = one_second.last().expect("one second of ticks");
    assert!((end.elapsed_sec_f64() - 1.0).abs() < 1e-12);
}

#[test]
fn fixed_step_driver_produces_same_ticks_across_refresh_rates() {
    assert_eq!(ticks_over(30, 1.0 / 30.0), 120);
    assert_eq!(ticks_over(60, 1.0 / 60.0), 120);
    assert_eq!(ticks_over(144, 1.0 / 144.0), 120);
}

#[test]
fn fixed_step_driver_guards_against_spikes_and_bad_deltas() {
    let driver = FixedStepDriver::default();

    let (driver, bad) = driver.consume_frame(f64::NAN);
    assert_eq!(bad.ticks_to_run, 0);
    assert_eq!(bad.clamped_dt_sec, 0.0);

    let (driver, neg) = driver.consume_frame(-0.5);
    assert_eq!(neg.ticks_to_run, 0);

    let (driver, spike) = driver.consume_frame(5.0);
    assert_eq!(
        spike.ticks_to_run,
        FixedStepConfig::default().max_ticks_per_frame
    );
    assert!((0.0..=1.0).contains(&spike.alpha.value()));
    assert!(driver.reset().accumulator_sec().abs() < f64::EPSILON);
}
