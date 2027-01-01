//! The die as a value: every test builds a die, applies pure operations, and reads the result.

use glam::{Vec2, Vec3};
use one_die_die::{Current, DiePhysics, DieStepOutcome, Footing, WaterSkinEnv, WaveStrike};
use one_die_kernel::time::PHYSICS_DT;
use one_die_kernel::DIE_HALF_SIZE;

/// The simplest thing a die can stand on: a firm, level, currentless table at height zero.
///
/// The die asks only for a [`Footing`], so its physics is tested here without a pond.
struct Table;

impl Footing for Table {
    fn height(&self, _xz: Vec2) -> f32 {
        0.0
    }

    fn normal(&self, _xz: Vec2) -> Vec3 {
        Vec3::Y
    }

    fn softness(&self, _xz: Vec2) -> f32 {
        0.0
    }

    fn current(&self, _xz: Vec2) -> Current {
        Current {
            flow_xz: Vec2::ZERO,
            whirl_center: Vec2::ZERO,
            whirl_spin: 1.0,
            rim_push: 0.0,
            in_eye: 0.0,
        }
    }
}

/// Steps `die` once on the [`Table`] with the calm default couplings.
fn step_on_table(die: DiePhysics, strikes: &[WaveStrike]) -> (DiePhysics, DieStepOutcome) {
    die.step_fixed(PHYSICS_DT, WaterSkinEnv::default(), &Table, strikes)
}

/// Steps `die` from `first_tick` until it rests (or `max_ticks` pass), checking `each` step.
fn run_until_rest(
    die: DiePhysics,
    first_tick: u64,
    max_ticks: u64,
    mut each: impl FnMut(&DiePhysics, &DieStepOutcome),
) -> (DiePhysics, u64) {
    let mut die = die;
    let mut tick = first_tick;
    while tick < first_tick + max_ticks {
        let (next, outcome) = step_on_table(die, &[]);
        each(&next, &outcome);
        die = next;
        tick += 1;
        if die.is_resting {
            break;
        }
    }
    (die, tick)
}

#[test]
fn initial_state_rests_with_ace_up() {
    let die = DiePhysics::with_seed(42);
    assert!(die.is_resting);
    assert_eq!(die.top_face(), 1);
    assert!((die.position.y - DIE_HALF_SIZE).abs() < 1e-5);
}

#[test]
fn the_same_die_and_inputs_always_give_the_same_result() {
    let die = DiePhysics::with_seed(9);
    let (rolled_a, launch_a) = die.clone().roll(Some(Vec2::X));
    let (rolled_b, launch_b) = die.roll(Some(Vec2::X));
    assert_eq!(rolled_a, rolled_b);
    assert_eq!(launch_a, launch_b);

    let (stepped_a, _) = step_on_table(rolled_a, &[]);
    let (stepped_b, _) = step_on_table(rolled_b, &[]);
    assert_eq!(stepped_a, stepped_b);
}

#[test]
fn roll_settles_cleanly_on_valid_face_and_never_tunnels() {
    let mut die = DiePhysics::with_seed(1337);
    let mut seen_faces = [false; 6];
    let mut tick = 1u64;

    for i in 0..18 {
        let nudge = (i % 2 == 0).then_some(Vec2::new(0.4, -0.3));
        let (rolled, _) = die.roll(nudge);
        assert!(!rolled.is_resting);

        let mut total_impacts = 0;
        let (settled, next_tick) = run_until_rest(rolled, tick, 1200, |die, outcome| {
            total_impacts += outcome.impacts.len();
            assert!(
                die.position.y >= DIE_HALF_SIZE - 0.05,
                "die tunneled below water-skin: y={}",
                die.position.y
            );
        });
        die = settled;
        tick = next_tick;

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
    let die = DiePhysics::with_seed(101);
    let top = die.position + Vec3::new(0.0, DIE_HALF_SIZE, 0.0);
    let (center_die, center) = die.clone().tap_die(top, Vec3::Y);
    let (corner_die, corner) = die
        .clone()
        .tap_die(top + Vec3::new(0.45, 0.0, 0.45), Vec3::Y);
    let (side_die, side) = die
        .clone()
        .tap_die(die.position + Vec3::new(DIE_HALF_SIZE, 0.0, 0.38), Vec3::X);

    let center_horiz = Vec2::new(center_die.velocity.x, center_die.velocity.z).length();
    let corner_horiz = Vec2::new(corner_die.velocity.x, corner_die.velocity.z).length();
    assert!(center_die.velocity.y > corner_die.velocity.y);
    assert!(corner_horiz > center_horiz * 1.8);
    assert!(corner_die.angular_velocity.length() > center_die.angular_velocity.length());
    assert!(corner.feedback.spininess > center.feedback.spininess);
    assert!(corner_die.velocity.x < 0.0 && corner_die.velocity.z < 0.0);
    assert!(side_die.velocity.x < -3.0);
    assert!(side.feedback.spininess > 0.5);
}

#[test]
fn wave_strike_rolls_resting_die_away_from_its_origin() {
    let die = DiePhysics::with_seed(2026);
    assert!(die.is_resting);

    let strike = WaveStrike {
        origin_xz: Vec2::new(-2.0, 0.0),
        strength: 1.0,
    };
    let (die, outcome) = step_on_table(die, &[strike]);
    assert_eq!(
        outcome.wave_tosses.len(),
        1,
        "each strike launches the die once"
    );
    assert_eq!(outcome.splashes.len(), 1, "the launch marks the water-skin");
    assert!(
        outcome.splashes[0].pos_xz.x < 0.0,
        "marked on the side the wave came from"
    );
    assert!(!die.is_resting);
    assert!(die.velocity.x > 1.5);

    let (die, _) = run_until_rest(die, 2, 1200, |_, _| {});
    assert!(die.is_resting, "wave-launched die should settle cleanly");
    assert!((1..=6).contains(&die.top_face()));
}

#[test]
fn a_die_can_be_written_down_as_a_literal() {
    // No constructor or private hook is needed to put the die in a chosen state.
    let airborne = DiePhysics {
        position: Vec3::new(0.0, 3.0, 0.0),
        is_resting: false,
        ..DiePhysics::with_seed(1)
    };
    let (fallen, outcome) = step_on_table(airborne, &[]);
    assert!(
        fallen.velocity.y < 0.0,
        "gravity acts on a die left in the air"
    );
    assert!(fallen.position.y < 3.0);
    assert_eq!(outcome.impacts, []);
}
