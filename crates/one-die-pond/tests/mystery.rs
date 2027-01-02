//! Behavioral tests for the pond's slow mysteries: the Quiet Eye, sunken relics and the Deep
//! Drifter. Written against the public API alone.

use glam::Vec3;
use one_die_pond::{CreatureKind, CreatureMood, Floater, PondEvent, PondState, RelicKind, Rite};
use one_die_terrain::{basin_in_cell, BASIN_CELL_SIZE};

mod common;
use common::{perform, step_world_60hz};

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
