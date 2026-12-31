//! Pure die geometry specification, deterministic PRNG, and fixed-step rigid-body physics.

use glam::{Quat, Vec2, Vec3};

use crate::pond_field::{attractor_flow, depth_norm, surface_height, surface_normal};
use crate::time::PHYSICS_SUBSTEPS;

/// Half-extent of the unit die (full side length = 1.0).
pub const DIE_HALF_SIZE: f32 = 0.5;
/// Corner/edge rounding radius of the die.
pub const DIE_BEVEL_RADIUS: f32 = 0.115;

/// Standard right-handed die face descriptors.
/// Opposite faces sum to 7; 1-2-3 runs counter-clockwise around the `(+X, +Y, +Z)` vertex.
#[derive(Clone, Copy, Debug)]
pub struct FaceSpec {
    pub value: u8,
    pub normal: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// Canonical 6-face orientation table shared by rigid-body face detection and mesh builders.
pub const FACES: [FaceSpec; 6] = [
    // +Y = 1 (vermilion ace)
    FaceSpec {
        value: 1,
        normal: Vec3::Y,
        right: Vec3::X,
        up: Vec3::NEG_Z,
    },
    // +Z = 2
    FaceSpec {
        value: 2,
        normal: Vec3::Z,
        right: Vec3::X,
        up: Vec3::Y,
    },
    // +X = 3
    FaceSpec {
        value: 3,
        normal: Vec3::X,
        right: Vec3::NEG_Z,
        up: Vec3::Y,
    },
    // -X = 4
    FaceSpec {
        value: 4,
        normal: Vec3::NEG_X,
        right: Vec3::Z,
        up: Vec3::Y,
    },
    // -Z = 5
    FaceSpec {
        value: 5,
        normal: Vec3::NEG_Z,
        right: Vec3::NEG_X,
        up: Vec3::Y,
    },
    // -Y = 6
    FaceSpec {
        value: 6,
        normal: Vec3::NEG_Y,
        right: Vec3::X,
        up: Vec3::Z,
    },
];

pub const MAX_RIPPLES: usize = 8;
pub const MAX_TABLE_WAVES: usize = 4;
/// Propagation speed of a tabletop tap wave in world units per second.
/// Must match `TABLE_WAVE_SPEED` in `shaders/scene.frag.glsl`.
pub const TABLE_WAVE_SPEED: f32 = 5.2;
pub const TABLE_WAVE_MAX_AGE: f32 = 2.6;

/// Horizontal radius from the die's center where an approaching table wave first strikes the edge.
const DIE_FOOTPRINT_RADIUS: f32 = 0.42;

const GRAVITY: f32 = -24.0;
const INV_MASS: f32 = 1.0;
/// Solid unit cube inertia I = (1/6) m L^2 => `inv_inertia` = 6.0.
const INV_INERTIA: f32 = 6.0;
const FRICTION_MU: f32 = 0.54;
const AIR_LINEAR_DAMP: f32 = 0.12;
const AIR_ANGULAR_DAMP: f32 = 0.18;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpactEvent {
    pub position: Vec3,
    pub intensity: f32,
    /// Normalized local pond depth beneath the impact (`0.0` shallow shelf .. `1.0` deep basin).
    pub depth_norm: f32,
}

/// Emitted the instant the die comes cleanly to rest on a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettleEvent {
    pub face: u8,
    pub position: Vec3,
    pub yaw: f32,
    pub travel_dir: Vec2,
}

/// Tactile feedback metrics emitted when the die is launched by a direct tap or arriving table wave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TossFeedback {
    /// Launch energy normalized to ~0.25..1.0.
    pub intensity: f32,
    /// 0.0 (centered pop) .. 1.0 (snappy corner/edge torque flick).
    pub spininess: f32,
}

/// Environment couplings sampled from the pond below for a single physics step.
#[derive(Clone, Copy, Debug)]
pub struct WaterSkinEnv {
    /// Canonical simulation clock in seconds (`f32` narrowed from `SimTick`).
    pub sim_time_sec: f32,
    /// Water stillness (`0.0` agitated .. `1.0` crystal calm).
    pub calmness: f32,
    /// Additional horizontal resting drift imparted by active portal currents (e.g. Face 2).
    pub portal_drift_xz: Vec2,
    /// Vertical meniscus lift imparted by creatures brushing underneath the resting die.
    pub under_nudge_lift: f32,
    /// Gentle surface-normal tilt `(nx, nz)` imparted by creatures brushing underneath the resting die.
    pub under_nudge_tilt: Vec2,
}

impl Default for WaterSkinEnv {
    fn default() -> Self {
        Self {
            sim_time_sec: 0.0,
            calmness: 0.65,
            portal_drift_xz: Vec2::ZERO,
            under_nudge_lift: 0.0,
            under_nudge_tilt: Vec2::ZERO,
        }
    }
}

/// Events and active wave snapshot produced by one fixed rigid-body physics step.
#[derive(Clone, Debug, Default)]
pub struct DieStepOutcome {
    pub impacts: Vec<ImpactEvent>,
    pub wave_tosses: Vec<TossFeedback>,
    pub settled: Option<SettleEvent>,
    pub active_waves: [(Vec2, f32, bool); MAX_TABLE_WAVES],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InkRipple {
    pub pos_xz: Vec2,
    pub age: f32,
    pub strength: f32,
    pub seed: f32,
    pub active: bool,
}

/// An expanding risograph ripple launched by tapping the water-skin.
/// Travels outward at `TABLE_WAVE_SPEED` and rolls the die when the crest reaches it.
#[derive(Clone, Copy, Debug, Default)]
pub struct TableWave {
    pub origin_xz: Vec2,
    pub age: f32,
    pub strength: f32,
    pub hit_die: bool,
    pub active: bool,
}

/// Deterministic `SplitMix64` PRNG seeded explicitly by the caller (never pulls host entropy).
#[derive(Clone, Copy, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Creates a deterministic PRNG from a caller-provided 64-bit seed.
    #[must_use]
    pub const fn from_seed(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    pub const fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in `[0.0, 1.0)`.
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    /// Uniform float in `[min, max)`.
    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}

/// Rigid-body 3D die resting on and tumbling over the living water-skin.
#[derive(Clone, Debug)]
pub struct DiePhysics {
    pub position: Vec3,
    pub velocity: Vec3,
    pub orientation: Quat,
    /// Flat settled orientation before living water-skin swell tilt is layered on top.
    rest_base_orientation: Quat,
    pub angular_velocity: Vec3,
    pub is_resting: bool,
    pub rest_timer: f32,
    pub roll_count: u64,
    /// Decaying 0..1 impact energy consumed by presentation (ink misregistration & camera tremor).
    pub impact_jolt: f32,
    /// Decaying 0..1 settle glow right after a roll finishes.
    pub settle_pulse: f32,
    /// Last significant horizontal heading of the die, used to orient directional pond effects.
    pub last_travel_dir: Vec2,
    pub ripples: [InkRipple; MAX_RIPPLES],
    ripple_cursor: usize,
    pub table_waves: [TableWave; MAX_TABLE_WAVES],
    table_wave_cursor: usize,
    rng: Rng,
}

impl DiePhysics {
    /// Creates a new die seeded deterministically from `seed`.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        Self::with_rng(Rng::from_seed(seed))
    }

    /// Creates a new die using an explicit deterministic [`Rng`].
    #[must_use]
    pub fn with_rng(rng: Rng) -> Self {
        // Start resting heroically with Face 1 (vermilion ace) up, rotated slightly so 1, 2, 3 all show.
        let initial_yaw = Quat::from_rotation_y(-0.22);
        Self {
            position: Vec3::new(0.0, DIE_HALF_SIZE, 0.0),
            velocity: Vec3::ZERO,
            orientation: initial_yaw,
            rest_base_orientation: initial_yaw,
            angular_velocity: Vec3::ZERO,
            is_resting: true,
            rest_timer: 1.0,
            roll_count: 0,
            impact_jolt: 0.0,
            settle_pulse: 0.0,
            last_travel_dir: Vec2::new(1.0, 0.0),
            ripples: [InkRipple::default(); MAX_RIPPLES],
            ripple_cursor: 0,
            table_waves: [TableWave::default(); MAX_TABLE_WAVES],
            table_wave_cursor: 0,
            rng,
        }
    }

    /// Launches the die with an energetic, unpredictable 3D tumble (used for keyboard Space/Enter).
    /// `tap_world_dir` optionally nudges the horizontal throw direction away from where the user tapped.
    pub fn roll(&mut self, tap_world_dir: Option<Vec2>) -> TossFeedback {
        self.roll_count += 1;
        self.is_resting = false;
        self.rest_timer = 0.0;
        self.settle_pulse = 0.0;

        self.spawn_ripple(Vec2::new(self.position.x, self.position.z), 0.45);
        self.impact_jolt = (self.impact_jolt + 0.35).min(1.0);

        let vy = self.rng.range(7.4, 9.6);
        let rand_dir = self.random_unit_xz();
        let dir = match tap_world_dir {
            Some(d) if d.length_squared() > 0.02 => {
                (d.normalize() * 0.65 + rand_dir * 0.35).normalize_or_zero()
            }
            _ => rand_dir,
        };
        let horiz_speed = self.rng.range(2.1, 4.3);

        self.velocity = Vec3::new(dir.x * horiz_speed, vy, dir.y * horiz_speed);

        if self.position.y < DIE_HALF_SIZE + 0.02 {
            self.position.y = DIE_HALF_SIZE + 0.02;
        }

        let spin_axis = self.random_spin_axis();
        let spin_speed = self.rng.range(12.5, 20.5);
        self.angular_velocity = spin_axis * spin_speed;

        TossFeedback {
            intensity: 0.72,
            spininess: 0.5,
        }
    }

    /// Applies a physical, hit-point-sensitive impulse directly to the 3D die.
    #[expect(
        clippy::too_many_lines,
        reason = "hit-zone impulse decomposition across top-face and side-face branches"
    )]
    pub fn tap_die(&mut self, world_point: Vec3, world_normal: Vec3) -> TossFeedback {
        let was_resting = self.is_resting;
        self.roll_count += 1;
        self.is_resting = false;
        self.rest_timer = 0.0;
        self.settle_pulse = 0.0;

        let n = world_normal.normalize_or(Vec3::Y);
        let r = world_point - self.position;
        let r_tan = r - n * r.dot(n);
        let eccentricity =
            (r_tan.length() / (DIE_HALF_SIZE * std::f32::consts::SQRT_2)).clamp(0.0, 1.0);

        let rand_xz = self.random_unit_xz();
        let rand_3d = Vec3::new(
            self.rng.range(-1.0, 1.0),
            self.rng.range(-0.7, 0.7),
            self.rng.range(-1.0, 1.0),
        )
        .normalize_or(Vec3::new(0.6, 0.3, 0.7).normalize());

        let (new_vel, new_ang, intensity, spininess) = if n.y > 0.55 {
            let r_xz = Vec2::new(r.x, r.z);
            let away_xz = if r_xz.length_squared() > 0.0025 {
                (-r_xz).normalize()
            } else {
                rand_xz
            };

            let user_weight = 0.25 + 0.65 * eccentricity;
            let horiz_dir =
                (away_xz * user_weight + rand_xz * (1.0 - user_weight)).normalize_or(rand_xz);
            let horiz_speed = (1.1 + 3.6 * eccentricity) * self.rng.range(0.90, 1.12);
            let vy = (9.4 - 2.1 * eccentricity) * self.rng.range(0.94, 1.07);

            let roll_axis = Vec3::Y
                .cross(Vec3::new(horiz_dir.x, 0.0, horiz_dir.y))
                .normalize_or(Vec3::X);
            let corner_twist = r.cross(Vec3::Y);
            let spin_dir = (roll_axis * (0.45 + 1.15 * eccentricity)
                + corner_twist * (0.55 * eccentricity)
                + rand_3d * (0.75 - 0.45 * eccentricity))
                .normalize_or(roll_axis);

            let spin_speed = (11.5 + 10.5 * eccentricity) * self.rng.range(0.92, 1.08);
            let vel = Vec3::new(horiz_dir.x * horiz_speed, vy, horiz_dir.y * horiz_speed);
            let ang = spin_dir * spin_speed;
            let intensity = (0.68 + 0.24 * (1.0 - eccentricity * 0.4)).clamp(0.4, 1.0);
            let spininess = (0.18 + 0.80 * eccentricity).clamp(0.0, 1.0);
            (vel, ang, intensity, spininess)
        } else {
            let inward_xz = Vec2::new(-n.x, -n.z);
            let push_xz = if inward_xz.length_squared() > 1e-4 {
                inward_xz.normalize()
            } else {
                rand_xz
            };
            let horiz_dir = (push_xz * 0.86 + rand_xz * 0.14).normalize_or(push_xz);
            let horiz_speed = (4.1 + 1.8 * eccentricity) * self.rng.range(0.92, 1.10);

            let low_scoop = (-r.y / DIE_HALF_SIZE).clamp(-1.0, 1.0) * 0.5 + 0.5;
            let vy = (5.8 + 2.7 * low_scoop) * self.rng.range(0.93, 1.07);

            let impulse_dir = Vec3::new(horiz_dir.x, 0.30, horiz_dir.y).normalize();
            let lever_torque = r.cross(impulse_dir);
            let roll_axis = Vec3::Y
                .cross(Vec3::new(horiz_dir.x, 0.0, horiz_dir.y))
                .normalize_or(Vec3::X);

            let spin_dir =
                (lever_torque * 1.95 + roll_axis * 0.55 + rand_3d * 0.24).normalize_or(roll_axis);
            let spin_speed = (14.5 + 9.0 * eccentricity) * self.rng.range(0.92, 1.08);

            let vel = Vec3::new(horiz_dir.x * horiz_speed, vy, horiz_dir.y * horiz_speed);
            let ang = spin_dir * spin_speed;
            let intensity = (0.76 + 0.20 * eccentricity).clamp(0.45, 1.0);
            let spininess = (0.48 + 0.50 * eccentricity).clamp(0.0, 1.0);
            (vel, ang, intensity, spininess)
        };

        if was_resting {
            self.velocity = new_vel;
            self.angular_velocity = new_ang;
        } else {
            let combined_vel = Vec3::new(
                self.velocity.x * 0.32 + new_vel.x,
                self.velocity.y.max(0.0) * 0.28 + new_vel.y * 0.88,
                self.velocity.z * 0.32 + new_vel.z,
            );
            let vel_len = combined_vel.length();
            self.velocity = if vel_len > 14.0 {
                combined_vel * (14.0 / vel_len)
            } else {
                combined_vel
            };

            let combined_ang = self.angular_velocity * 0.28 + new_ang;
            let ang_len = combined_ang.length();
            self.angular_velocity = if ang_len > 28.0 {
                combined_ang * (28.0 / ang_len)
            } else {
                combined_ang
            };
        }

        if self.position.y < DIE_HALF_SIZE + 0.02 {
            self.position.y = DIE_HALF_SIZE + 0.02;
        }

        let stamp_xz = Vec2::new(self.position.x + r.x * 0.35, self.position.z + r.z * 0.35);
        self.spawn_ripple(stamp_xz, 0.38 + intensity * 0.35);
        self.impact_jolt = (self.impact_jolt + 0.28 + intensity * 0.24).min(1.0);

        TossFeedback {
            intensity,
            spininess,
        }
    }

    /// Spawns an expanding ink wave on the water-skin at `world_xz`.
    /// The wave propagates outward at `TABLE_WAVE_SPEED` and rolls the die upon arrival.
    pub fn tap_table(&mut self, world_xz: Vec2) {
        self.table_waves[self.table_wave_cursor] = TableWave {
            origin_xz: world_xz,
            age: 0.0,
            strength: 1.0,
            hit_die: false,
            active: true,
        };
        self.table_wave_cursor = (self.table_wave_cursor + 1) % MAX_TABLE_WAVES;
        self.impact_jolt = (self.impact_jolt + 0.06).min(1.0);
    }

    /// Adds a momentary impact jolt (for example when a settled portal face resonates).
    pub fn add_impact_jolt(&mut self, amount: f32) {
        self.impact_jolt = (self.impact_jolt + amount).min(1.0);
    }

    /// Applies the physical crest of an arriving tabletop wave to the die.
    fn apply_table_wave(&mut self, origin_xz: Vec2, strength: f32) -> TossFeedback {
        let was_resting = self.is_resting;
        self.roll_count += 1;
        self.is_resting = false;
        self.rest_timer = 0.0;
        self.settle_pulse = 0.0;

        let die_xz = Vec2::new(self.position.x, self.position.z);
        let to_die = die_xz - origin_xz;
        let dist = to_die.length();
        let rand_xz = self.random_unit_xz();
        let away = if dist > 1e-3 { to_die / dist } else { rand_xz };

        let dist_factor = (1.16 / (1.0 + (dist - 0.5).max(0.0) * 0.24)).clamp(0.64, 1.15);
        let height_above = (self.position.y - DIE_HALF_SIZE).max(0.0);
        let height_factor = (-height_above * 0.55).exp().clamp(0.28, 1.0);
        let power = (dist_factor * height_factor * strength).clamp(0.32, 1.18);

        let dir = (away * 0.86 + rand_xz * 0.14).normalize_or(away);
        let horiz_speed = (2.5 + 2.5 * power) * self.rng.range(0.92, 1.08);
        let vy = (5.4 + 3.6 * power) * self.rng.range(0.93, 1.07);

        let roll_axis = Vec3::Y
            .cross(Vec3::new(dir.x, 0.0, dir.y))
            .normalize_or(Vec3::X);
        let jitter = Vec3::new(
            self.rng.range(-0.42, 0.42),
            self.rng.range(-0.55, 0.55),
            self.rng.range(-0.42, 0.42),
        );
        let spin_axis = (roll_axis * 1.18 + jitter).normalize_or(roll_axis);
        let spin_speed = (10.5 + 8.2 * power) * self.rng.range(0.92, 1.08);

        let wave_vel = Vec3::new(dir.x * horiz_speed, vy, dir.y * horiz_speed);
        let wave_ang = spin_axis * spin_speed;

        if was_resting {
            self.velocity = wave_vel;
            self.angular_velocity = wave_ang;
        } else {
            let combined_vel = Vec3::new(
                self.velocity.x * 0.45 + wave_vel.x * 0.82,
                self.velocity.y.max(0.0) * 0.35 + wave_vel.y * 0.78,
                self.velocity.z * 0.45 + wave_vel.z * 0.82,
            );
            let vel_len = combined_vel.length();
            self.velocity = if vel_len > 14.0 {
                combined_vel * (14.0 / vel_len)
            } else {
                combined_vel
            };

            let combined_ang = self.angular_velocity * 0.40 + wave_ang * 0.80;
            let ang_len = combined_ang.length();
            self.angular_velocity = if ang_len > 28.0 {
                combined_ang * (28.0 / ang_len)
            } else {
                combined_ang
            };
        }

        if self.position.y < DIE_HALF_SIZE + 0.02 {
            self.position.y = DIE_HALF_SIZE + 0.02;
        }

        let strike_xz = die_xz - away * 0.30;
        self.spawn_ripple(strike_xz, (0.35 + power * 0.45).clamp(0.25, 0.95));
        self.impact_jolt = (self.impact_jolt + 0.22 + power * 0.30).min(1.0);

        TossFeedback {
            intensity: (power * 0.82).clamp(0.30, 1.0),
            spininess: (0.30 + power * 0.28).clamp(0.2, 0.85),
        }
    }

    /// Advances rigid-body physics by one deterministic fixed timestep `dt` (typically [`crate::time::PHYSICS_DT`])
    /// using fixed [`PHYSICS_SUBSTEPS`] (`360 Hz` internal solver) against `env`.
    #[expect(
        clippy::too_many_lines,
        reason = "fixed-substep Minkowski rounded-cube contact solver and settling step"
    )]
    pub fn step_fixed(&mut self, dt: f32, env: WaterSkinEnv) -> DieStepOutcome {
        let mut outcome = DieStepOutcome::default();

        // Age existing surface impact ink ripples.
        for r in &mut self.ripples {
            if r.active {
                r.age += dt;
                if r.age > 3.2 {
                    r.active = false;
                }
            }
        }

        // Advance traveling surface tap-waves and trigger wave-roll the instant a crest reaches the die.
        let mut arrived_waves: [(Vec2, f32); MAX_TABLE_WAVES] =
            [(Vec2::ZERO, 0.0); MAX_TABLE_WAVES];
        let mut arrived_count = 0usize;
        let die_xz = Vec2::new(self.position.x, self.position.z);
        let mut wave_snapshot = [(Vec2::ZERO, -1.0_f32, false); MAX_TABLE_WAVES];

        for (i, w) in self.table_waves.iter_mut().enumerate() {
            if !w.active {
                continue;
            }
            w.age += dt;
            wave_snapshot[i] = (w.origin_xz, w.age, true);
            let radius = w.age * TABLE_WAVE_SPEED;
            if !w.hit_die {
                let dist = die_xz.distance(w.origin_xz);
                let trigger_r = (dist - DIE_FOOTPRINT_RADIUS).max(0.0);
                if radius >= trigger_r {
                    w.hit_die = true;
                    arrived_waves[arrived_count] = (w.origin_xz, w.strength);
                    arrived_count += 1;
                }
            }
            if w.age > TABLE_WAVE_MAX_AGE {
                w.active = false;
            }
        }
        outcome.active_waves = wave_snapshot;

        for &(origin_xz, strength) in &arrived_waves[..arrived_count] {
            let feedback = self.apply_table_wave(origin_xz, strength);
            outcome.wave_tosses.push(feedback);
        }

        // Decay visual jolt & settle pulse.
        self.impact_jolt *= (-9.5 * dt).exp();
        if self.impact_jolt < 0.002 {
            self.impact_jolt = 0.0;
        }
        self.settle_pulse *= (-2.6 * dt).exp();
        if self.settle_pulse < 0.002 {
            self.settle_pulse = 0.0;
        }

        if self.is_resting {
            let cur_xz = Vec2::new(self.position.x, self.position.z);
            let attr = attractor_flow(cur_xz, env.sim_time_sec);
            let drift = attr.flow_xz * (0.048 * (0.45 + env.calmness * 0.55)) + env.portal_drift_xz;
            self.position.x += drift.x * dt;
            self.position.z += drift.y * dt;

            let new_xz = Vec2::new(self.position.x, self.position.z);
            let swell_y =
                surface_height(new_xz, env.sim_time_sec, env.calmness) + env.under_nudge_lift;
            let base_n = surface_normal(new_xz, env.sim_time_sec, env.calmness);
            let swell_n = Vec3::new(
                base_n.x + env.under_nudge_tilt.x,
                base_n.y,
                base_n.z + env.under_nudge_tilt.y,
            )
            .normalize();

            let target_y = DIE_HALF_SIZE + swell_y;
            let pos_blend = 1.0 - (-8.5 * dt).exp();
            self.position.y += (target_y - self.position.y) * pos_blend;

            let tilt_q = Quat::from_rotation_arc(Vec3::Y, swell_n);
            let target_orient = (tilt_q * self.rest_base_orientation).normalize();
            let rot_blend = 1.0 - (-7.0 * dt).exp();
            self.orientation = self.orientation.slerp(target_orient, rot_blend);
            return outcome;
        }

        // Fixed deterministic substeps: 3 substeps per 120 Hz tick = exact 360 Hz contact solver.
        let sub_dt = dt / (PHYSICS_SUBSTEPS as f32);
        let inner = DIE_HALF_SIZE - DIE_BEVEL_RADIUS;
        let mut strongest_impact: Option<ImpactEvent> = None;

        let frame_xz = Vec2::new(self.position.x, self.position.z);
        let local_depth = depth_norm(frame_xz);
        let attr = attractor_flow(frame_xz, env.sim_time_sec);
        let local_surface_y = surface_height(frame_xz, env.sim_time_sec, env.calmness);
        let base_restitution = 0.45 - local_depth * 0.10;

        for _ in 0..PHYSICS_SUBSTEPS {
            self.velocity.y += GRAVITY * sub_dt;

            let h_vel = Vec2::new(self.velocity.x, self.velocity.z);
            let h_speed = h_vel.length();
            let mut flow_accel = attr.flow_xz * (0.95 + env.calmness * 0.65);
            if attr.rim_push > 0.05 {
                let to_center = (attr.basin.center - Vec2::new(self.position.x, self.position.z))
                    .normalize_or_zero();
                let inward_speed = h_vel.dot(to_center).max(0.0);
                let impatience = (1.0 - env.calmness * 0.65) * (inward_speed / 3.2).clamp(0.0, 1.3);
                let tangent = Vec2::new(-to_center.y, to_center.x) * attr.basin.spin;
                flow_accel += (-to_center * 1.45 + tangent * 1.15) * (attr.rim_push * impatience);
            }
            if attr.in_eye > 0.25 && h_speed < 2.2 {
                let eye_damp = (-attr.in_eye * 0.75 * sub_dt).exp();
                self.velocity.x *= eye_damp;
                self.velocity.z *= eye_damp;
            }
            self.velocity.x += flow_accel.x * sub_dt;
            self.velocity.z += flow_accel.y * sub_dt;

            let lin_damp = (-AIR_LINEAR_DAMP * sub_dt).exp();
            let ang_damp = (-AIR_ANGULAR_DAMP * sub_dt).exp();
            self.velocity *= lin_damp;
            self.angular_velocity *= ang_damp;

            self.position += self.velocity * sub_dt;
            let ang_speed = self.angular_velocity.length();
            if ang_speed > 1e-6 {
                let dq =
                    Quat::from_axis_angle(self.angular_velocity / ang_speed, ang_speed * sub_dt);
                self.orientation = (dq * self.orientation).normalize();
            }

            let horiz_v = Vec2::new(self.velocity.x, self.velocity.z);
            if horiz_v.length_squared() > 0.25 {
                self.last_travel_dir = horiz_v.normalize();
            }

            let mut max_penetration = 0.0_f32;
            let mut contact_count = 0usize;
            let mut contact_points = [Vec3::ZERO; 8];

            for sx in [-1.0_f32, 1.0] {
                for sy in [-1.0_f32, 1.0] {
                    for sz in [-1.0_f32, 1.0] {
                        let local_inner = Vec3::new(sx * inner, sy * inner, sz * inner);
                        let world_inner = self.position + self.orientation * local_inner;
                        let world_contact = world_inner - Vec3::Y * DIE_BEVEL_RADIUS;
                        if world_contact.y < local_surface_y {
                            max_penetration =
                                max_penetration.max(local_surface_y - world_contact.y);
                            contact_points[contact_count] = world_contact;
                            contact_count += 1;
                        }
                    }
                }
            }

            if contact_count > 0 {
                self.position.y += max_penetration;

                let inv_count = 1.0 / contact_count as f32;
                let normal = Vec3::Y;
                let mut max_substep_impact = 0.0_f32;

                for &cp in &contact_points[..contact_count] {
                    let contact_world = Vec3::new(cp.x, local_surface_y, cp.z);
                    let r = contact_world - self.position;
                    let v_point = self.velocity + self.angular_velocity.cross(r);
                    let v_n = v_point.dot(normal);

                    if v_n < 0.0 {
                        let impact_speed = -v_n;
                        max_substep_impact = max_substep_impact.max(impact_speed);
                        let restitution = if impact_speed > 1.15 {
                            base_restitution
                        } else if impact_speed > 0.35 {
                            base_restitution * ((impact_speed - 0.35) / 0.80)
                        } else {
                            0.0
                        };

                        let r_cross_n = r.cross(normal);
                        let denom_n = INV_MASS + r_cross_n.length_squared() * INV_INERTIA;
                        let j_n = (-(1.0 + restitution) * v_n / denom_n) * inv_count;

                        let impulse_n = normal * j_n;
                        self.velocity += impulse_n * INV_MASS;
                        self.angular_velocity += r.cross(impulse_n) * INV_INERTIA;

                        let mu = FRICTION_MU - local_depth * 0.06;
                        let v_point_after = self.velocity + self.angular_velocity.cross(r);
                        let v_t = v_point_after - normal * v_point_after.dot(normal);
                        let vt_len = v_t.length();
                        if vt_len > 1e-5 {
                            let tangent = v_t / vt_len;
                            let r_cross_t = r.cross(tangent);
                            let denom_t = INV_MASS + r_cross_t.length_squared() * INV_INERTIA;
                            let j_t_unclamped = (-vt_len / denom_t) * inv_count;
                            let max_friction = j_n * mu;
                            let j_t = j_t_unclamped.clamp(-max_friction, max_friction);

                            let impulse_t = tangent * j_t;
                            self.velocity += impulse_t * INV_MASS;
                            self.angular_velocity += r.cross(impulse_t) * INV_INERTIA;
                        }

                        if impact_speed > 0.75 {
                            let intensity = ((impact_speed - 0.5) / 9.5).clamp(0.08, 1.0);
                            if strongest_impact.is_none_or(|prev| intensity > prev.intensity) {
                                strongest_impact = Some(ImpactEvent {
                                    position: contact_world,
                                    intensity,
                                    depth_norm: local_depth,
                                });
                            }
                        }
                    }
                }

                if contact_count >= 3 && max_substep_impact <= 0.45 && self.velocity.y < 0.0 {
                    self.velocity.y = 0.0;
                }

                let ground_damp = (-(2.45 - local_depth * 0.35) * sub_dt).exp();
                self.velocity.x *= ground_damp;
                self.velocity.z *= ground_damp;
                self.angular_velocity *= (-1.8 * sub_dt).exp();
            }
        }

        if let Some(ev) = strongest_impact {
            self.impact_jolt = (self.impact_jolt + ev.intensity * 0.85).min(1.0);
            self.spawn_ripple(Vec2::new(ev.position.x, ev.position.z), ev.intensity);
            outcome.impacts.push(ev);
        }

        let horiz_speed = Vec2::new(self.velocity.x, self.velocity.z).length();
        let lin_speed = self.velocity.length();
        let ang_speed = self.angular_velocity.length();
        let top_alignment = self.top_face_alignment();
        let rest_y = DIE_HALF_SIZE + local_surface_y;

        if self.position.y > rest_y + 0.03 && lin_speed < 0.08 && ang_speed < 0.15 {
            self.angular_velocity +=
                Vec3::new(self.rng.range(-0.9, 0.9), 0.0, self.rng.range(-0.9, 0.9));
        }

        if self.position.y <= rest_y + 0.032
            && horiz_speed < 0.18
            && self.velocity.y.abs() < 0.24
            && ang_speed < 0.42
            && top_alignment > 0.982
        {
            self.rest_timer += dt;
            let target = self.nearest_flat_orientation();
            self.orientation = self.orientation.slerp(target, (12.0 * dt).min(1.0));
            self.position.y = self.position.y + (rest_y - self.position.y) * (14.0 * dt).min(1.0);

            if self.rest_timer > 0.18 {
                self.rest_base_orientation = target;
                self.orientation = target;
                self.position.y = rest_y;
                self.velocity = Vec3::ZERO;
                self.angular_velocity = Vec3::ZERO;
                self.is_resting = true;
                self.settle_pulse = 1.0;

                let face = self.top_face();
                let yaw = self.top_face_yaw();
                outcome.settled = Some(SettleEvent {
                    face,
                    position: self.position,
                    yaw,
                    travel_dir: self.last_travel_dir,
                });
            }
        } else {
            self.rest_timer = 0.0;
        }

        outcome
    }

    fn random_unit_xz(&mut self) -> Vec2 {
        let angle = self.rng.range(0.0, std::f32::consts::TAU);
        Vec2::new(angle.cos(), angle.sin())
    }

    fn random_spin_axis(&mut self) -> Vec3 {
        let axis = Vec3::new(
            self.rng.range(-1.0, 1.0),
            self.rng.range(-0.65, 0.65),
            self.rng.range(-1.0, 1.0),
        )
        .normalize_or_zero();
        if axis.length_squared() < 1e-4 {
            Vec3::new(1.0, 0.3, 0.5).normalize()
        } else {
            axis
        }
    }

    fn spawn_ripple(&mut self, pos_xz: Vec2, strength: f32) {
        let seed = self.rng.next_f32() * 100.0;
        self.ripples[self.ripple_cursor] = InkRipple {
            pos_xz,
            age: 0.0,
            strength: strength.clamp(0.15, 1.0),
            seed,
            active: true,
        };
        self.ripple_cursor = (self.ripple_cursor + 1) % MAX_RIPPLES;
    }

    /// Returns the face value (`1..=6`) currently pointing most upward.
    #[must_use]
    pub fn top_face(&self) -> u8 {
        let mut best_val = 1;
        let mut best_dot = -2.0_f32;
        for face in &FACES {
            let world_n = self.orientation * face.normal;
            if world_n.y > best_dot {
                best_dot = world_n.y;
                best_val = face.value;
            }
        }
        best_val
    }

    /// Returns the top face's in-plane yaw angle (radians around +Y, matching `Quat::from_rotation_y`).
    #[must_use]
    pub fn top_face_yaw(&self) -> f32 {
        let mut best_right = Vec3::X;
        let mut best_dot = -2.0_f32;
        for face in &FACES {
            let world_n = self.orientation * face.normal;
            if world_n.y > best_dot {
                best_dot = world_n.y;
                best_right = self.orientation * face.right;
            }
        }
        (-best_right.z).atan2(best_right.x)
    }

    fn top_face_alignment(&self) -> f32 {
        FACES
            .iter()
            .map(|f| (self.orientation * f.normal).y)
            .fold(-2.0_f32, f32::max)
    }

    /// Computes the exact orientation with the winning face flat against +Y, preserving current yaw.
    fn nearest_flat_orientation(&self) -> Quat {
        let mut best_n = Vec3::Y;
        let mut best_dot = -2.0_f32;
        for face in &FACES {
            let world_n = self.orientation * face.normal;
            if world_n.y > best_dot {
                best_dot = world_n.y;
                best_n = world_n;
            }
        }
        let correction = Quat::from_rotation_arc(best_n.normalize(), Vec3::Y);
        (correction * self.orientation).normalize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::PHYSICS_DT;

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
}
