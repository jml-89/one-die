//! Unit tests for the die context.

use glam::{Vec2, Vec3};
use one_die_kernel::time::PHYSICS_DT;
use one_die_kernel::DIE_HALF_SIZE;

use crate::*;

#[test]
fn initial_state_rests_with_ace_up() {
    let die = DiePhysics::with_seed(42);
    assert!(die.is_resting);
    assert_eq!(die.top_face(), 1);
    assert!((die.position.y - DIE_HALF_SIZE).abs() < 1e-5);
}

#[test]
fn roll_settles_cleanly_on_valid_face_and_never_tunnels() {
    let mut die = DiePhysics::with_seed(1337);
    let mut seen_faces = [false; 6];
    let mut tick = 0u64;

    for i in 0..18 {
        let nudge = if i % 2 == 0 {
            Some(Vec2::new(0.4, -0.3))
        } else {
            None
        };
        die.roll(nudge);
        assert!(!die.is_resting);

        let mut total_impacts = 0;
        for _ in 0..1200 {
            tick += 1;
            let env = WaterSkinEnv {
                sim_time_sec: (tick as f32) * PHYSICS_DT,
                ..WaterSkinEnv::default()
            };
            let outcome = die.step_fixed(PHYSICS_DT, env);
            total_impacts += outcome.impacts.len();
            assert!(
                die.position.y >= DIE_HALF_SIZE - 0.05,
                "die tunneled below water-skin: y={}",
                die.position.y
            );
            if die.is_resting {
                break;
            }
        }

        assert!(die.is_resting, "roll {i} failed to settle within 10s");
        assert!(
            total_impacts >= 1,
            "roll {i} should register at least one impact"
        );
        let face = die.top_face();
        assert!((1..=6).contains(&face));
        seen_faces[(face - 1) as usize] = true;
    }

    let unique_count = seen_faces.iter().filter(|&&b| b).count();
    assert!(
        unique_count >= 4,
        "expected varied roll outcomes, got {unique_count} unique faces"
    );
}

#[test]
fn direct_die_taps_vary_by_hit_zone() {
    let mut center_die = DiePhysics::with_seed(101);
    let center_fb = center_die.tap_die(
        center_die.position + Vec3::new(0.0, DIE_HALF_SIZE, 0.0),
        Vec3::Y,
    );

    let mut corner_die = DiePhysics::with_seed(101);
    let corner_fb = corner_die.tap_die(
        corner_die.position + Vec3::new(0.45, DIE_HALF_SIZE, 0.45),
        Vec3::Y,
    );

    let mut side_die = DiePhysics::with_seed(101);
    let side_fb = side_die.tap_die(
        side_die.position + Vec3::new(DIE_HALF_SIZE, 0.0, 0.38),
        Vec3::X,
    );

    let center_horiz = Vec2::new(center_die.velocity.x, center_die.velocity.z).length();
    let corner_horiz = Vec2::new(corner_die.velocity.x, corner_die.velocity.z).length();
    assert!(center_die.velocity.y > corner_die.velocity.y);
    assert!(corner_horiz > center_horiz * 1.8);
    assert!(corner_die.angular_velocity.length() > center_die.angular_velocity.length());
    assert!(corner_fb.spininess > center_fb.spininess);
    assert!(corner_die.velocity.x < 0.0 && corner_die.velocity.z < 0.0);
    assert!(side_die.velocity.x < -3.0);
    assert!(side_fb.spininess > 0.5);
}

#[test]
fn table_tap_wave_travels_then_rolls_die_away() {
    let mut die = DiePhysics::with_seed(2026);
    let tap_origin = Vec2::new(-2.0, 0.0);
    die.tap_table(tap_origin);
    assert!(die.is_resting);

    let mut tick = 0u64;
    for _ in 0..10 {
        tick += 1;
        let ev = die.step_fixed(
            PHYSICS_DT,
            WaterSkinEnv {
                sim_time_sec: (tick as f32) * PHYSICS_DT,
                ..WaterSkinEnv::default()
            },
        );
        assert_eq!(ev.wave_tosses, []);
        assert!(die.is_resting);
    }

    let mut wave_hit = false;
    for _ in 0..80 {
        tick += 1;
        let ev = die.step_fixed(
            PHYSICS_DT,
            WaterSkinEnv {
                sim_time_sec: (tick as f32) * PHYSICS_DT,
                ..WaterSkinEnv::default()
            },
        );
        if !ev.wave_tosses.is_empty() {
            wave_hit = true;
            break;
        }
    }
    assert!(wave_hit, "table wave should arrive and launch the die");
    assert!(!die.is_resting);
    assert!(die.velocity.x > 1.5);

    for _ in 0..1200 {
        tick += 1;
        die.step_fixed(
            PHYSICS_DT,
            WaterSkinEnv {
                sim_time_sec: (tick as f32) * PHYSICS_DT,
                ..WaterSkinEnv::default()
            },
        );
        if die.is_resting {
            break;
        }
    }
    assert!(die.is_resting, "wave-launched die should settle cleanly");
    assert!((1..=6).contains(&die.top_face()));
}
