//! Scene extraction tests.

use glam::{Vec2, Vec3};
use one_die_meshes::MeshKind;
use one_die_sim::RenderAlpha;
use one_die_view::DieCamera;

use crate::extract::SceneExtractor;
use crate::transforms::lerp_angle;
use one_die_sim::{SimCommand, Simulation};

#[test]
fn interpolation_endpoints_and_midpoint_are_continuous() {
    let mut sim = Simulation::with_seed(123);
    sim.enqueue(SimCommand::Roll {
        tap_world_dir: Some(Vec2::new(1.0, -0.5)),
    });
    let _ = sim.advance_ticks(12);

    let prev = sim.prev_snapshot();
    let curr = sim.curr_snapshot();
    let cam = DieCamera::new(curr.die.position);

    let f0 = SceneExtractor::new().extract(prev, curr, RenderAlpha::ZERO, &cam, 16.0 / 9.0, 1.0);
    let f_half =
        SceneExtractor::new().extract(prev, curr, RenderAlpha::new(0.5), &cam, 16.0 / 9.0, 1.0);
    let f1 = SceneExtractor::new().extract(prev, curr, RenderAlpha::ONE, &cam, 16.0 / 9.0, 1.0);

    assert!((f0.die_pos - prev.die.position).length() < 1e-5);
    assert!((f1.die_pos - curr.die.position).length() < 1e-5);
    let expected_mid = prev.die.position.lerp(curr.die.position, 0.5);
    assert!((f_half.die_pos - expected_mid).length() < 1e-5);
    assert!(f_half.sim_time_sec >= f0.sim_time_sec && f_half.sim_time_sec <= f1.sim_time_sec);
}

#[test]
fn lerp_angle_wraps_shortest_path_across_pi() {
    let a = std::f32::consts::PI - 0.1;
    let b = -std::f32::consts::PI + 0.1;
    let mid = lerp_angle(a, b, 0.5);
    // Halfway between +pi-0.1 and -pi+0.1 should be near pi (not 0.0!).
    assert!(
        mid.abs() > 3.0,
        "expected shortest-arc wrap near pi, got {mid}"
    );
}

#[test]
fn near_surface_creature_produces_visible_surface_dimple() {
    let sim = Simulation::with_seed(55);
    let mut snap = sim.curr_snapshot().clone();
    snap.pond.creatures[0].pos = Vec3::new(0.4, -0.30, -0.2);
    snap.pond.creatures[0].emerge = 1.0;

    let cam = DieCamera::new(snap.die.position);
    let frame =
        SceneExtractor::new().extract(&snap, &snap, RenderAlpha::ONE, &cam, 16.0 / 9.0, 0.0);
    assert!(
        frame.surface_dimples[0].strength > 0.35,
        "near-surface creature should produce a visible water-skin dimple: {:?}",
        frame.surface_dimples[0]
    );
}

#[test]
fn scene_extracts_luminous_lantern_lights_and_diverse_flora() {
    let sim = Simulation::with_seed(42);
    let snap = sim.curr_snapshot();
    let cam = DieCamera::new(snap.die.position);
    let frame = SceneExtractor::new().extract(snap, snap, RenderAlpha::ONE, &cam, 16.0 / 9.0, 0.5);

    assert!(
        frame.lantern_lights[0].intensity > 0.5,
        "expected at least one luminous Lantern fish light: {:?}",
        frame.lantern_lights
    );
    for expected in [
        MeshKind::Lantern,
        MeshKind::Kelp,
        MeshKind::Eelgrass,
        MeshKind::Hornwort,
        MeshKind::Cattail,
        MeshKind::WaterFern,
        MeshKind::RiverFan,
        MeshKind::SporePod,
        MeshKind::Duckweed,
        MeshKind::RiverBoulders,
        MeshKind::SunkenDriftwood,
        MeshKind::SteppedStones,
        MeshKind::GrottoArch,
        MeshKind::SunkenObelisk,
        MeshKind::SunkenGate,
        MeshKind::TideDial,
    ] {
        assert!(
            frame.underwater_draws.iter().any(|d| d.mesh == expected),
            "expected {expected:?} in underwater draw list"
        );
    }
    assert!(
        (1..=6).contains(&frame.relic_seal.attuned_face),
        "expected a nearby Sunken Relic seal to be extracted, got {:?}",
        frame.relic_seal
    );
    assert!(
        frame.mote_draws.len() >= 20,
        "expected active suspended water motes in mote_draws, found {}",
        frame.mote_draws.len()
    );
}
