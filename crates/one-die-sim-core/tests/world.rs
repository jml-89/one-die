//! The world as a value: one pure step, folded.

use glam::Vec2;
use one_die_sim_core::{Rite, SimCommand, SimEvent, SimTick, World};

/// Folds `ticks` command-free steps over `world`, collecting every event.
fn run(world: World, ticks: u64) -> (World, Vec<SimEvent>) {
    (0..ticks).fold((world, Vec::new()), |(world, mut all), _| {
        let (world, events) = world.step(&[]);
        all.extend(events);
        (world, all)
    })
}

#[test]
fn stepping_the_same_world_with_the_same_commands_gives_the_same_world() {
    let world = World::with_seed(77);
    let roll = [SimCommand::Roll {
        tap_world_dir: Some(Vec2::new(0.3, 0.9)),
    }];
    let (a, events_a) = world.clone().step(&roll);
    let (b, events_b) = world.step(&roll);
    assert_eq!(a, b);
    assert_eq!(events_a, events_b);

    let (later_a, _) = run(a, 240);
    let (later_b, _) = run(b, 240);
    assert_eq!(later_a, later_b);
}

#[test]
fn a_step_advances_exactly_one_tick_and_applies_commands_in_order() {
    let world = World::with_seed(5);
    assert_eq!(world.tick, SimTick(0));
    let (world, events) = world.step(&[
        SimCommand::TapWaterSkin {
            world_xz: Vec2::new(4.0, 0.0),
        },
        SimCommand::Roll {
            tap_world_dir: None,
        },
    ]);
    assert_eq!(world.tick, SimTick(1));
    assert!(matches!(
        events[..],
        [SimEvent::WaterSkinTap { .. }, SimEvent::Toss(_), ..]
    ));
    assert!(!world.die.is_resting);
    assert_eq!(world.snapshot().tick, SimTick(1));
}

#[test]
fn a_settle_crosses_the_portal_as_a_rite_the_pond_performs() {
    let (world, _) = World::with_seed(2024).step(&[SimCommand::Roll {
        tap_world_dir: None,
    }]);
    let (world, events) = run(world, 1440);

    let face = events
        .iter()
        .find_map(|event| match event {
            SimEvent::Settled(settled) => Some(settled.face),
            _ => None,
        })
        .expect("the roll settles within twelve seconds");
    let rite = one_die_sim_core::rite_of_face(face).expect("a settled face is 1..=6");
    assert_eq!(world.portal.last_rite, Some(rite));
    assert!(events.iter().any(|event| matches!(
        event,
        SimEvent::Pond(one_die_sim_core::PondEvent::RitePerformed { rite: performed, .. })
            if *performed == rite
    )));
    assert_eq!(world.pond.total_creations, 1);
}

#[test]
fn resonance_needs_no_first_roll_when_the_portal_is_written_down() {
    // Prime the portal as if Offering (face 1) had just been performed, then let the die,
    // placed flat with six up, settle. Opposite faces back to back resonate.
    let world = World::with_seed(11);
    let primed = World {
        portal: one_die_sim_core::Portal {
            last_rite: Some(Rite::Offering),
        },
        ..world
    };
    let (rolled, _) = primed.step(&[SimCommand::Roll {
        tap_world_dir: None,
    }]);
    let (_, events) = run(rolled, 1440);
    let settled_on_six = events
        .iter()
        .any(|event| matches!(event, SimEvent::Settled(settled) if settled.face == 6));
    let resonated = events
        .iter()
        .any(|event| matches!(event, SimEvent::Resonance(_)));
    assert_eq!(
        resonated, settled_on_six,
        "with Offering remembered, the settle resonates exactly when it lands on six"
    );
}
