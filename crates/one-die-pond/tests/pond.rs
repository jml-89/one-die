//! Behavioral tests for the pond context, written against its public API alone.
//!
//! A pond is a plain value: each test builds one (often by editing public fields), folds pure
//! operations over it, and reads the result.

use glam::{Vec2, Vec3};
use one_die_kernel::time::{SimTick, KINEMATICS_DT, PHYSICS_DT};
use one_die_pond::{
    CreatureKind, CreatureMood, EnvPropKind, Floater, FloraKind, Mood, MoteKind, PondEvent,
    PondState, RelicKind, Rite, RiteCall, RiteFields, MAX_CURIOUS_VISITORS,
};
use one_die_terrain::{basin_in_cell, BASIN_CELL_SIZE};

/// Advances `pond` through the two `120 Hz` base ticks that end on kinematics step `step_idx`,
/// using the pond's own schedule, and returns the events of those ticks.
fn step_world_60hz(
    pond: PondState,
    step_idx: u64,
    floater_pos: Vec3,
    floater_is_resting: bool,
    floater_speed: f32,
) -> (PondState, Vec<PondEvent>) {
    let floater = Floater {
        position: floater_pos,
        resting: floater_is_resting,
        speed: floater_speed,
    };
    let (pond, mut events) = pond.step_under_nudge_spring(PHYSICS_DT).step_passes(
        SimTick(step_idx * 2 + 1),
        floater,
        &[],
    );
    let (pond, more) = pond.step_under_nudge_spring(PHYSICS_DT).step_passes(
        SimTick(step_idx * 2 + 2),
        floater,
        &[],
    );
    events.extend(more);
    (pond, events)
}

/// Performs a non-resonant `rite` through a floater at `at` heading along `+X`.
fn perform(
    pond: PondState,
    rite: Rite,
    at: Vec3,
    yaw: f32,
    sim_t: f32,
) -> (PondState, Vec<PondEvent>) {
    pond.perform_rite(
        RiteCall {
            rite,
            resonant: false,
            at,
            yaw,
            heading: Vec2::X,
        },
        sim_t,
    )
}

#[test]
fn native_pond_is_autonomously_inhabited_across_depths() {
    let pond = PondState::new();
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.kind == CreatureKind::Koi));
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.kind == CreatureKind::Minnow));
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.kind == CreatureKind::Turtle));
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.kind == CreatureKind::Lantern));
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.kind == CreatureKind::Leviathan));
    assert!(pond.shoal.creatures.iter().all(|c| c.pos.y < -0.2));
    assert!(pond
        .flora
        .habitats
        .iter()
        .any(|h| h.flora == FloraKind::Kelp));
    assert!(pond
        .flora
        .habitats
        .iter()
        .any(|h| h.flora == FloraKind::Eelgrass));
    assert!(pond
        .flora
        .habitats
        .iter()
        .any(|h| h.flora == FloraKind::Hornwort));
    assert!(pond
        .flora
        .habitats
        .iter()
        .any(|h| h.flora == FloraKind::Cattail));
    assert!(pond.flora.habitats.iter().any(|h| h.has_duckweed));
}

#[test]
fn portal_die_never_spawns_creatures_on_any_face() {
    let mut pond = PondState::new();
    let initial_ids: Vec<u64> = pond.shoal.creatures.iter().map(|c| c.id).collect();
    for rite in Rite::ALL {
        pond = perform(pond, rite, Vec3::new(0.0, 0.5, 0.0), 0.3, 0.0).0;
    }
    let after_ids: Vec<u64> = pond.shoal.creatures.iter().map(|c| c.id).collect();
    assert_eq!(initial_ids, after_ids);
}

#[test]
fn portal_die_never_spawns_flora_on_any_face() {
    let mut pond = PondState::new();
    // Verify both populated shallows and an explicitly bare shallow patch never conjure flora.
    let initial_spots: Vec<Vec2> = pond.flora.habitats.iter().map(|h| h.pos_xz).collect();
    for rite in Rite::ALL {
        pond = perform(pond, rite, Vec3::new(0.0, 0.5, 0.0), 0.3, 0.0).0;
    }
    let after_origin: Vec<Vec2> = pond.flora.habitats.iter().map(|h| h.pos_xz).collect();
    assert_eq!(initial_spots, after_origin);

    pond.flora.habitats.clear();
    for rite in Rite::ALL {
        pond = perform(pond, rite, Vec3::new(0.0, 0.5, 0.0), 0.7, 0.0).0;
    }
    assert_eq!(pond.flora.habitats.len(), 0);
}

#[test]
fn face_four_warm_lantern_hearth_pearls_and_draws_lantern_fish() {
    let mut pond = PondState::new();
    let lantern_idx = pond
        .shoal
        .creatures
        .iter()
        .position(|c| c.kind == CreatureKind::Lantern)
        .expect("initial cell should contain a native Lantern fish");
    pond.shoal.creatures[lantern_idx].pos = Vec3::new(4.2, -2.05, -2.4);
    let start_y = pond.shoal.creatures[lantern_idx].pos.y;

    pond = perform(pond, Rite::Hearth, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;
    assert!(pond.thermal_updraft_at(Vec2::ZERO) > 0.95);
    assert!(pond.thermal_updraft_at(Vec2::new(12.0, 0.0)) < 0.05);
    assert_eq!(
        pond.shoal.creatures[lantern_idx].mood,
        CreatureMood::Basking
    );

    // Clear initial bubbles and step 1.5s to verify sustained pearling/thermal bubble emission
    // and upward Lantern fish ascent into the warm lantern cone.
    for b in &mut pond.bubbles.slots {
        b.active = false;
    }
    for step in 0..90u64 {
        pond = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0).0;
    }
    let active_bubbles = pond.bubbles.slots.iter().filter(|b| b.active).count();
    assert!(
        active_bubbles >= 3,
        "expected sustained thermal/pearling bubbles, got {active_bubbles}"
    );
    assert!(
        pond.shoal.creatures[lantern_idx].pos.y > start_y + 0.35,
        "expected Lantern fish to ascend toward the warm lantern cone"
    );
}

#[test]
fn all_six_portal_faces_activate_distinct_transmissions() {
    let mut pond = PondState::new();

    pond = perform(pond, Rite::Offering, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;
    assert_eq!(pond.active_pellet_count(), 7);

    pond = perform(pond, Rite::Current, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;
    assert!(pond.fields.current_strength >= 0.95);
    assert!(pond.portal_current_flow(Vec2::ZERO).length() > 0.5);

    pond = perform(pond, Rite::Rain, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;
    assert!(pond.fields.rain_timer > 2.5);
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.mood == CreatureMood::Playful));
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.mood == CreatureMood::Sheltering));

    let prev_bloom: f32 = pond.flora.habitats.iter().map(|h| h.bloom).sum();
    // The mediator judges this Hearth resonant with the Rain before it; the pond just obeys.
    pond = pond
        .perform_rite(
            RiteCall {
                rite: Rite::Hearth,
                resonant: true,
                at: Vec3::new(0.0, 0.5, 0.0),
                yaw: 0.0,
                heading: Vec2::X,
            },
            0.0,
        )
        .0;
    assert!(pond.fields.hearth_glow >= 0.99);
    assert!(pond.flora.habitats.iter().map(|h| h.bloom).sum::<f32>() > prev_bloom + 0.5);
    assert!(pond.fields.resonance_pulse >= 0.99);

    pond.mood.calmness = 0.25;
    pond = perform(pond, Rite::Window, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;
    assert!(pond.fields.clarity_window >= 0.99);
    assert!(pond.mood.calmness >= 0.75);

    pond = perform(pond, Rite::DeepBell, Vec3::new(2.0, 0.5, -2.0), 0.0, 0.0).0;
    assert!(pond.ripples.slots.iter().any(|r| r.active && r.kind == 2));
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.kind == CreatureKind::Leviathan && c.mood == CreatureMood::Summoned));
}

#[test]
fn fish_swarm_to_dropped_food_and_grow_plumper() {
    let mut pond = PondState::new();
    pond = perform(pond, Rite::Offering, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;
    assert_eq!(pond.active_pellet_count(), 7);

    let mut eaten_events = 0usize;
    for step in 0..360 {
        let (next, evs) = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        pond = next;
        for ev in evs {
            if matches!(ev, PondEvent::FoodEaten { .. }) {
                eaten_events += 1;
            }
        }
    }

    assert!(pond.active_pellet_count() < 7);
    assert!(eaten_events > 0);
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.meals_eaten > 0 && c.growth > 1.05));
}

#[test]
fn wandering_to_distant_cell_hydrates_new_native_inhabitants() {
    let mut pond = PondState::new();
    let initial_cells = pond.populated_cells.len();
    let far_floater = Vec3::new(BASIN_CELL_SIZE, 0.5, 0.0);
    pond = pond.step_behavior(
        Floater {
            position: far_floater,
            resting: true,
            speed: 0.0,
        },
        0.0,
    );
    assert!(pond.populated_cells.len() > initial_cells);
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.home_cell == (1, 0) && c.kind == CreatureKind::Leviathan));
}

#[test]
fn face_six_deep_bell_echoes_across_existing_pond_life() {
    let mut pond = PondState::new();
    pond = perform(pond, Rite::DeepBell, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;

    let mut echoes = 0usize;
    for step in 0..160 {
        let (next, evs) = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        pond = next;
        for ev in evs {
            if matches!(ev, PondEvent::PondCallEcho { .. }) {
                echoes += 1;
            }
        }
    }
    assert!(echoes >= 3, "expected >= 3 echoes, got {echoes}");
}

#[test]
fn creature_brushing_under_resting_die_nudges_surface_back() {
    let mut pond = PondState::new();
    pond.shoal.creatures[0].pos = Vec3::new(0.12, -0.32, 0.08);
    pond.shoal.creatures[0].nudge_cooldown = 0.0;

    let mut saw_nudge = false;
    for step in 0..15 {
        let (next, evs) = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        pond = next;
        if evs
            .iter()
            .any(|e| matches!(e, PondEvent::UnderSurfaceNudge { .. }))
        {
            saw_nudge = true;
        }
    }
    assert!(saw_nudge && pond.under_nudge_lift().abs() > 0.001);
}

#[test]
fn rapid_taps_agitate_water_and_stillness_restores_calmness() {
    let mut pond = PondState::new();
    let start = pond.mood.calmness;
    for i in 0..4u64 {
        pond = pond.on_tap((i as f64) * 0.10);
        for sub in 0..6u64 {
            pond = step_world_60hz(pond, i * 6 + sub, Vec3::new(0.0, 0.5, 0.0), false, 2.0).0;
        }
    }
    let agitated = pond.mood.calmness;
    assert!(agitated < start - 0.30);

    for step in 0..240u64 {
        pond = step_world_60hz(pond, 24 + step, Vec3::new(0.0, 0.5, 0.0), true, 0.0).0;
    }
    assert!(pond.mood.calmness > agitated + 0.35);
}

#[test]
fn resting_calmly_in_spiral_basin_eye_awakens_deep_presence_without_spawning() {
    let mut pond = PondState::new();
    let basin = basin_in_cell(0, 0);
    let eye_floater = Vec3::new(basin.center.x, 0.5, basin.center.y);
    pond.mood.calmness = 0.85;

    pond = step_world_60hz(pond, 0, eye_floater, true, 0.0).0;
    let count_on_arrival = pond.shoal.creatures.len();
    let basin_leviathan_id = pond
        .shoal
        .creatures
        .iter()
        .find(|c| c.home_cell == (0, 0) && c.kind == CreatureKind::Leviathan)
        .expect("cell (0, 0) should already have its native Leviathan")
        .id;

    let mut awakened = false;
    let mut saw_reverence = false;
    for step in 1..220u64 {
        let (next, evs) = step_world_60hz(pond, step, eye_floater, true, 0.0);
        pond = next;
        if evs.iter().any(|e| matches!(e, PondEvent::BasinAwakened)) {
            awakened = true;
        }
        if pond
            .shoal
            .creatures
            .iter()
            .any(|c| c.kind == CreatureKind::Turtle && c.mood == CreatureMood::Reverence)
        {
            saw_reverence = true;
        }
    }

    assert!(awakened);
    assert!(saw_reverence);
    assert_eq!(pond.shoal.creatures.len(), count_on_arrival);
    assert!(pond
        .shoal
        .creatures
        .iter()
        .any(|c| c.id == basin_leviathan_id && c.mood == CreatureMood::Summoned));
}

#[test]
fn fast_minnows_get_curious_and_bored_quickly() {
    let mut pond = PondState::new();
    let minnow_idx = pond
        .shoal
        .creatures
        .iter()
        .position(|c| c.kind == CreatureKind::Minnow)
        .expect("initial cell should have a native Minnow");

    // Place a single minnow nearby with zero cooldown and push others away to isolate its cadence.
    for (idx, c) in pond.shoal.creatures.iter_mut().enumerate() {
        if idx == minnow_idx {
            c.pos = Vec3::new(2.2, -0.55, 0.0);
            c.home_xz = Vec2::new(2.2, 0.0);
            c.curiosity_cooldown = 0.0;
            c.wander_seed = 0.2;
        } else {
            c.pos = Vec3::new(15.0, -1.2, 15.0);
            c.home_xz = Vec2::new(15.0, 15.0);
        }
    }

    let mut entered_curious_sec: Option<f32> = None;
    let mut left_curious_sec: Option<f32> = None;
    let mut cooldown_after_bored = 0.0_f32;

    for step in 0..480u64 {
        pond = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0).0;
        let t = (step as f32) * KINEMATICS_DT;
        let m = &pond.shoal.creatures[minnow_idx];
        if entered_curious_sec.is_none() && m.mood == CreatureMood::Curious {
            entered_curious_sec = Some(t);
        } else if entered_curious_sec.is_some()
            && left_curious_sec.is_none()
            && m.mood == CreatureMood::Cruise
        {
            left_curious_sec = Some(t);
            cooldown_after_bored = m.curiosity_cooldown;
            break;
        }
    }

    let enter_t = entered_curious_sec.expect("minnow should become curious quickly");
    let leave_t = left_curious_sec.expect("minnow should get bored and return to Cruise");
    assert!(
        enter_t < 3.0,
        "fast minnow should become curious quickly, took {enter_t:.2}s"
    );
    assert!(
        leave_t - enter_t < 3.0,
        "fast minnow should get bored quickly, lingered {:.2}s",
        leave_t - enter_t
    );
    assert!(
        cooldown_after_bored > 8.0,
        "bored minnow should have a substantial curiosity cooldown, got {cooldown_after_bored:.2}s"
    );
}

#[test]
fn cautious_turtle_waits_for_stillness_then_creeps_in_to_nudge_die() {
    let mut pond = PondState::new();
    let turtle_idx = pond
        .shoal
        .creatures
        .iter()
        .position(|c| c.kind == CreatureKind::Turtle)
        .expect("initial cell should have a native Turtle");

    for (idx, c) in pond.shoal.creatures.iter_mut().enumerate() {
        if idx == turtle_idx {
            c.pos = Vec3::new(3.1, -0.78, 0.0);
            c.home_xz = Vec2::new(2.8, 0.0);
            c.heading = std::f32::consts::PI;
            c.curiosity_cooldown = 0.0;
            c.nudge_cooldown = 0.0;
            c.wander_seed = 0.25;
        } else {
            c.pos = Vec3::new(16.0, -1.2, 16.0);
            c.home_xz = Vec2::new(16.0, 16.0);
        }
    }
    pond.mood.calmness = 0.85;

    // First 3 seconds of resting is still too brief for a cautious Turtle.
    for step in 0..180u64 {
        pond = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0).0;
    }
    assert_eq!(
        pond.shoal.creatures[turtle_idx].mood,
        CreatureMood::Cruise,
        "cautious turtle should stay in Cruise during early stillness"
    );

    // Let the die stay motionless; turtle should grow curious, spiral closer, nudge the die,
    // and then glide back to Cruise on cooldown.
    let mut saw_curious = false;
    let mut saw_nudge = false;
    let mut min_dist = f32::INFINITY;
    for step in 180..1200u64 {
        let (next, evs) = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        pond = next;
        let t = &pond.shoal.creatures[turtle_idx];
        if t.mood == CreatureMood::Curious {
            saw_curious = true;
        }
        let d = Vec2::new(t.pos.x, t.pos.z).length();
        min_dist = min_dist.min(d);
        if evs.iter().any(|e| {
            matches!(
                e,
                PondEvent::UnderSurfaceNudge {
                    is_leviathan: false
                }
            )
        }) {
            saw_nudge = true;
            break;
        }
    }

    assert!(
        saw_curious,
        "turtle should grow curious about a motionless die"
    );
    assert!(
        saw_nudge,
        "curious turtle should creep close enough to nudge a motionless die (min_dist={min_dist:.2})"
    );
    assert_eq!(
        pond.shoal.creatures[turtle_idx].mood,
        CreatureMood::Cruise,
        "turtle should return calmly to Cruise after delivering a curious nudge"
    );
    assert!(
        pond.shoal.creatures[turtle_idx].curiosity_cooldown > 15.0,
        "turtle should wait on cooldown before nudging again"
    );
}

#[test]
fn curious_visitors_stay_capped_and_do_not_crowd_resting_die() {
    let mut pond = PondState::new();
    // Trigger Mirror Window and a calm rest period that previously pulled everyone into Curious.
    pond = perform(pond, Rite::Window, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;

    let mut max_curious_seen = 0usize;
    for step in 0..900u64 {
        pond = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0).0;
        let curious_now = pond
            .shoal
            .creatures
            .iter()
            .filter(|c| c.mood == CreatureMood::Curious)
            .count();
        max_curious_seen = max_curious_seen.max(curious_now);
    }

    assert!(
        max_curious_seen <= MAX_CURIOUS_VISITORS + 1,
        "simultaneous Curious visitors should stay capped, saw {max_curious_seen}"
    );
    let close_crowd = pond
        .shoal
        .creatures
        .iter()
        .filter(|c| Vec2::new(c.pos.x, c.pos.z).length() < 1.8)
        .count();
    assert!(
        close_crowd <= 4,
        "creatures should not pile up directly under the resting die, found {close_crowd} within 1.8u"
    );
}

#[test]
fn die_affinity_decays_gently_and_drops_when_startled() {
    let mut pond = PondState::new();
    pond.shoal.creatures[0].floater_affinity = 0.90;
    pond.shoal.creatures[0].pos = Vec3::new(8.0, -0.8, 0.0);
    pond.shoal.creatures[0].home_xz = Vec2::new(8.0, 0.0);

    for step in 0..600u64 {
        pond = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0).0;
    }
    let after_decay = pond.shoal.creatures[0].floater_affinity;
    assert!(
        after_decay < 0.85,
        "floater_affinity should gently decay over time instead of staying locked at 0.90, got {after_decay:.3}"
    );

    // Startling a creature near impact should lower affinity and set a curiosity cooldown.
    pond.shoal.creatures[0].pos = Vec3::new(0.5, -0.5, 0.0);
    pond.shoal.creatures[0].startle_cooldown = 0.0;
    pond.shoal.creatures[0].curiosity_cooldown = 0.0;
    let pre_startle = pond.shoal.creatures[0].floater_affinity;
    pond = pond.on_surface_impact(Vec3::new(0.0, 0.5, 0.0), 0.9).0;
    assert!(pond.shoal.creatures[0].floater_affinity < pre_startle);
    assert!(pond.shoal.creatures[0].curiosity_cooldown >= 4.5);
}

#[test]
fn miniature_biomes_populate_diverse_flora_and_benthic_landmarks() {
    let pond = PondState::new();
    for flora in [
        FloraKind::Kelp,
        FloraKind::Eelgrass,
        FloraKind::Hornwort,
        FloraKind::Cattail,
        FloraKind::WaterFern,
        FloraKind::RiverFan,
        FloraKind::SporePod,
    ] {
        assert!(
            pond.flora.habitats.iter().any(|h| h.flora == flora),
            "expected native {flora:?} in cell (0, 0)"
        );
    }
    for prop in [
        EnvPropKind::RiverBoulders,
        EnvPropKind::SunkenDriftwood,
        EnvPropKind::SteppedStones,
        EnvPropKind::GrottoArch,
    ] {
        assert!(
            pond.flora.env_props.iter().any(|p| p.kind == prop),
            "expected native benthic landmark {prop:?} in cell (0, 0)"
        );
    }
    // Portal die never spawns benthic formations either.
    let mut pond = pond;
    let initial_props: Vec<Vec2> = pond.flora.env_props.iter().map(|p| p.pos_xz).collect();
    for rite in Rite::ALL {
        pond = perform(pond, rite, Vec3::new(0.0, 0.5, 0.0), 0.4, 0.0).0;
    }
    let after_props: Vec<Vec2> = pond.flora.env_props.iter().map(|p| p.pos_xz).collect();
    assert_eq!(initial_props, after_props);
}

#[test]
fn water_motes_drift_with_currents_thermals_and_recenter_on_wander() {
    let mut pond = PondState::new();
    assert!(pond.motes.slots.iter().all(|m| m.active));
    assert!(pond
        .motes
        .slots
        .iter()
        .any(|m| m.kind == MoteKind::SiltSpeck));
    assert!(pond
        .motes
        .slots
        .iter()
        .any(|m| m.kind == MoteKind::PollenPetal));
    assert!(pond
        .motes
        .slots
        .iter()
        .any(|m| m.kind == MoteKind::BioSpore));

    // Face 2 Twin Current should sweep nearby motes along the stream direction.
    pond = perform(pond, Rite::Current, Vec3::new(0.0, 0.5, 0.0), 0.0, 0.0).0;
    let dir = pond.fields.current_dir;
    for step in 0..30u64 {
        pond = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0).0;
    }
    let aligned_count = pond
        .motes
        .slots
        .iter()
        .filter(|m| {
            let d = Vec2::new(m.pos.x, m.pos.z).length();
            d < 4.5 && Vec2::new(m.vel.x, m.vel.z).dot(dir) > 0.15
        })
        .count();
    assert!(
        aligned_count >= 5,
        "expected motes near Face 2 current to drift with stream, found {aligned_count}"
    );

    // Wandering far away should smoothly recenter motes into the new active pond cylinder.
    let far_floater = Vec3::new(BASIN_CELL_SIZE, 0.5, 0.0);
    for step in 30..120u64 {
        pond = step_world_60hz(pond, step, far_floater, true, 0.0).0;
    }
    assert!(
        pond.motes.slots.iter().all(|m| {
            let d = Vec2::new(m.pos.x - far_floater.x, m.pos.z - far_floater.z).length();
            m.active && d <= 11.2 && m.pos.y < -0.05
        }),
        "all water motes should stay submerged and recentered around the wandering die"
    );
    assert!(
        pond.flora.env_props.iter().any(|p| p.cell == (1, 0)),
        "wandering into cell (1, 0) should hydrate its procedural biome landmarks"
    );
}

#[test]
fn sunken_relics_exist_natively_answer_deep_bell_and_awaken_on_attuned_face() {
    let mut pond = PondState::new();
    assert!(pond
        .reliquary
        .relics
        .iter()
        .any(|r| r.kind == RelicKind::SunkenObelisk));
    assert!(pond
        .reliquary
        .relics
        .iter()
        .any(|r| r.kind == RelicKind::SunkenGate));
    assert!(pond
        .reliquary
        .relics
        .iter()
        .any(|r| r.kind == RelicKind::TideDial));
    let initial_ids: Vec<u64> = pond.reliquary.relics.iter().map(|r| r.id).collect();

    // Face-6 Deep Bell sonar sweeps across nearby relics and elicits a RelicSonarReply.
    let target_relic = pond.reliquary.relics[0];
    let near_pos = Vec3::new(target_relic.pos_xz.x + 1.2, 0.5, target_relic.pos_xz.y);
    pond = perform(pond, Rite::DeepBell, near_pos, 0.0, 0.0).0;
    let mut saw_sonar_reply = false;
    for step in 0..120u64 {
        let (next, evs) = step_world_60hz(pond, step, near_pos, true, 0.0);
        pond = next;
        if evs.iter().any(|e| {
            matches!(
                e,
                PondEvent::RelicSonarReply { attuned_rite }
                if *attuned_rite == target_relic.attuned_rite
            )
        }) {
            saw_sonar_reply = true;
            break;
        }
    }
    assert!(
        saw_sonar_reply,
        "expected Face-6 Deep Bell to trigger RelicSonarReply for nearby relic"
    );

    // Rolling the relic's attuned face nearby awakens it permanently and lifts mystery_resonance.
    let (next, awaken_evs) = perform(pond, target_relic.attuned_rite, near_pos, 0.0, 2.0);
    pond = next;
    assert!(
        awaken_evs
            .iter()
            .any(|e| matches!(e, PondEvent::RelicAwakened { total_awakened: 1 })),
        "expected RelicAwakened event on attuned face settle: {awaken_evs:?}"
    );
    assert!(pond.reliquary.relics[0].awakened);
    assert!(pond.mood.mystery_resonance >= 0.30);
    assert_eq!(pond.reliquary.awakened_count, 1);

    // Portal rolls never conjure new relics out of thin air.
    let after_ids: Vec<u64> = pond.reliquary.relics.iter().map(|r| r.id).collect();
    assert_eq!(initial_ids, after_ids);
}

#[test]
fn calm_vigil_over_dormant_relic_awakens_it_and_far_cells_hydrate_procedural_relics() {
    let mut pond = PondState::new();
    let relic_pos = pond.reliquary.relics[2].pos_xz;
    let floater_over = Vec3::new(relic_pos.x, 0.5, relic_pos.y);
    pond.mood.calmness = 0.88;

    let mut awakened = false;
    for step in 0..360u64 {
        let (next, evs) = step_world_60hz(pond, step, floater_over, true, 0.0);
        pond = next;
        if evs
            .iter()
            .any(|e| matches!(e, PondEvent::RelicAwakened { .. }))
        {
            awakened = true;
            break;
        }
    }
    assert!(awakened, "calm vigil over a dormant relic should awaken it");
    assert!(pond.reliquary.relics[2].awakened);

    let far_floater = Vec3::new(BASIN_CELL_SIZE, 0.5, 0.0);
    pond = pond.step_behavior(
        Floater {
            position: far_floater,
            resting: true,
            speed: 0.0,
        },
        6.0,
    );
    assert!(
        pond.reliquary.relics.iter().any(|r| r.cell == (1, 0)),
        "wandering into cell (1, 0) should hydrate its procedural Sunken Relics"
    );
}

#[test]
fn deep_drifter_glides_beneath_calm_die_emits_presence_and_reveals_under_window() {
    let mut pond = PondState::new();
    pond.mood.calmness = 0.86;
    pond.drifter.cooldown = 0.1;

    let mut saw_active = false;
    let mut saw_presence = false;
    for step in 0..1200u64 {
        let (next, evs) = step_world_60hz(pond, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        pond = next;
        if pond.drifter.active {
            saw_active = true;
        }
        if evs.iter().any(|e| matches!(e, PondEvent::DeepPresence)) {
            saw_presence = true;
            // Opening Face-5 Mirror Window while the Deep Drifter glides under should unveil it.
            pond = perform(pond, Rite::Window, Vec3::new(0.0, 0.5, 0.0), 0.0, 10.0).0;
            break;
        }
    }
    assert!(
        saw_active,
        "DeepDrifter should spawn once cooldown elapses in calm water"
    );
    assert!(
        saw_presence,
        "DeepDrifter should emit DeepPresence when gliding under calm die"
    );
    assert!(
        pond.drifter.reveal > 0.5,
        "Mirror Window should reveal the Deep Drifter's dorsal markings"
    );
}

#[test]
fn a_barren_pond_is_a_blank_value_to_build_any_pond_from() {
    // No stepping is needed to reach a state: write it down.
    let pond = PondState {
        mood: Mood {
            calmness: 0.2,
            ..Mood::untouched()
        },
        fields: RiteFields {
            hearth_glow: 1.0,
            hearth_center_xz: Vec2::new(3.0, 0.0),
            ..RiteFields::quiet()
        },
        ..PondState::barren(1)
    };
    assert_eq!(pond.shoal.creatures.len(), 0);
    assert!(pond.thermal_updraft_at(Vec2::new(3.0, 0.0)) > 0.95);

    // The first behavior pass hydrates the native ecology around the floater.
    let floater = Floater {
        position: Vec3::new(0.0, 0.5, 0.0),
        resting: true,
        speed: 0.0,
    };
    let hydrated = pond.clone().step_behavior(floater, 0.0);
    assert!(hydrated.shoal.creatures.len() > 3);
    assert_eq!(hydrated, pond.step_behavior(floater, 0.0));
}
