//! The stateful shell driven end to end: queue commands, step, read snapshots.

use glam::Vec2;
use one_die_sim::{
    FixedStepDriver, SimCommand, SimEvent, SimSnapshot, SimTick, Simulation, DIE_HALF_SIZE,
};

#[test]
fn mock_clock_time_zooming_runs_ten_minutes_deterministically() {
    let mut sim = Simulation::with_seed(4242);
    sim.enqueue(SimCommand::Roll {
        tap_world_dir: Some(Vec2::new(0.8, -0.6)),
    });

    // Fast-forward 10 full simulated minutes (72,000 physics ticks) with zero presentation involved!
    let events = sim.advance_seconds(600.0);

    assert_eq!(sim.tick(), SimTick(72_000));
    assert!((sim.sim_time_sec() - 600.0).abs() < 1e-9);
    assert!(sim.curr_snapshot().die.is_resting);
    assert!(sim.curr_snapshot().die.position.is_finite());
    assert!(sim.curr_snapshot().die.position.y >= DIE_HALF_SIZE - 0.06);
    assert!(events.iter().any(|e| matches!(e, SimEvent::Settled(_))));
    assert!(sim
        .curr_snapshot()
        .pond
        .creatures
        .iter()
        .all(|c| c.pos.is_finite()));
}

#[test]
fn refresh_rate_determinism_matches_at_30hz_60hz_and_144hz() {
    fn run_at_hz(hz: u32) -> SimSnapshot {
        let mut sim = Simulation::with_seed(9001);
        let mut driver = FixedStepDriver::default();
        sim.enqueue(SimCommand::Roll {
            tap_world_dir: Some(Vec2::new(1.0, 0.3)),
        });
        let dt = 1.0 / f64::from(hz);
        // Simulate exactly 3.0 seconds of host frames (exact integer frames at 30, 60, 144 Hz).
        for _ in 0..(hz * 3) {
            let _ = sim.step_realtime(&mut driver, dt);
        }
        sim.curr_snapshot().clone()
    }

    let s30 = run_at_hz(30);
    let s60 = run_at_hz(60);
    let s144 = run_at_hz(144);

    assert_eq!(s30.tick, SimTick(360));
    assert_eq!(s60.tick, SimTick(360));
    assert_eq!(s144.tick, SimTick(360));

    assert_eq!(s30.die.position, s60.die.position);
    assert_eq!(s60.die.position, s144.die.position);
    assert_eq!(s30.die.orientation, s60.die.orientation);
    assert_eq!(s60.die.orientation, s144.die.orientation);
    assert_eq!(s30.pond.total_creations, s60.pond.total_creations);
    assert_eq!(s60.pond.total_creations, s144.pond.total_creations);
    assert_eq!(s30.pond.calmness, s144.pond.calmness);
}

#[test]
fn rolls_enrich_world_and_always_settle_cleanly() {
    let mut sim = Simulation::with_seed(9001);

    for i in 0..20 {
        let dir = Vec2::new(((i as f32) * 1.1).cos(), ((i as f32) * 1.1).sin());
        sim.enqueue(SimCommand::Roll {
            tap_world_dir: Some(dir),
        });

        let mut settled_this_roll = false;
        for _ in 0..1440 {
            let evs = sim.step_tick();
            assert!(
                sim.curr_snapshot().die.position.y >= DIE_HALF_SIZE - 0.06,
                "die tunneled on roll {i}: y={}",
                sim.curr_snapshot().die.position.y
            );
            assert!(sim.curr_snapshot().die.position.is_finite());
            if evs.iter().any(|e| matches!(e, SimEvent::Settled(_))) {
                settled_this_roll = true;
                break;
            }
        }
        assert!(
            settled_this_roll && sim.curr_snapshot().die.is_resting,
            "roll {i} failed to settle"
        );
    }

    assert_eq!(sim.curr_snapshot().pond.total_creations, 20);
    assert!(sim.curr_snapshot().pond.creatures.len() > 3);
}

#[test]
fn low_framerate_20fps_recovers_and_settles_cleanly() {
    let mut sim = Simulation::with_seed(4242);
    let mut driver = FixedStepDriver::default();

    for i in 0..6 {
        sim.enqueue(SimCommand::Roll {
            tap_world_dir: None,
        });
        let mut settled = false;
        for _ in 0..200 {
            let step = sim.step_realtime(&mut driver, 0.05);
            if step
                .events
                .iter()
                .any(|e| matches!(e, SimEvent::Settled(_)))
            {
                settled = true;
                break;
            }
        }
        assert!(
            settled && sim.curr_snapshot().die.is_resting,
            "roll {i} failed to settle at 20fps"
        );
    }
    assert_eq!(sim.curr_snapshot().pond.total_creations, 6);
}
