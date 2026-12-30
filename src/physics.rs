use glam::{Quat, Vec2, Vec3};

use crate::die_mesh::{DIE_BEVEL_RADIUS, DIE_HALF_SIZE, FACES};

pub const MAX_RIPPLES: usize = 8;

const GRAVITY: f32 = -24.0;
const INV_MASS: f32 = 1.0;
/// Solid unit cube inertia I = (1/6) m L^2 => inv_inertia = 6.0.
const INV_INERTIA: f32 = 6.0;
const FRICTION_MU: f32 = 0.54;
const AIR_LINEAR_DAMP: f32 = 0.12;
const AIR_ANGULAR_DAMP: f32 = 0.18;
const SUBSTEPS: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct ImpactEvent {
    pub position: Vec3,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InkRipple {
    pub pos_xz: Vec2,
    pub age: f32,
    pub strength: f32,
    pub seed: f32,
    pub active: bool,
}

/// Simple deterministic PRNG seeded from OS / browser crypto randomness via `getrandom`.
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn from_entropy() -> Self {
        let mut bytes = [0u8; 8];
        if getrandom::getrandom(&mut bytes).is_ok() {
            let s = u64::from_le_bytes(bytes);
            Self {
                state: if s == 0 { 0x9E37_79B9_7F4A_7C15 } else { s },
            }
        } else {
            Self {
                state: 0xD1B5_4A32_D192_ED03,
            }
        }
    }

    pub fn from_seed(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        // SplitMix64
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in [0.0, 1.0).
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    /// Uniform float in [min, max).
    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}

pub struct DiePhysics {
    pub position: Vec3,
    pub velocity: Vec3,
    pub orientation: Quat,
    pub angular_velocity: Vec3,
    pub is_resting: bool,
    pub rest_timer: f32,
    pub roll_count: u64,
    /// Decaying 0..1 energy used by the renderer for momentary ink-plate misregistration & camera shake.
    pub impact_jolt: f32,
    /// Decaying 0..1 settle glow right after a roll finishes.
    pub settle_pulse: f32,
    pub ripples: [InkRipple; MAX_RIPPLES],
    ripple_cursor: usize,
    rng: Rng,
}

impl DiePhysics {
    pub fn new() -> Self {
        Self::with_rng(Rng::from_entropy())
    }

    pub fn with_rng(rng: Rng) -> Self {
        // Start resting heroically with Face 1 (vermilion ace) up, rotated slightly so 1, 2, 3 all show.
        let initial_yaw = Quat::from_rotation_y(-0.22);
        Self {
            position: Vec3::new(0.0, DIE_HALF_SIZE, 0.0),
            velocity: Vec3::ZERO,
            orientation: initial_yaw,
            angular_velocity: Vec3::ZERO,
            is_resting: true,
            rest_timer: 1.0,
            roll_count: 0,
            impact_jolt: 0.0,
            settle_pulse: 0.0,
            ripples: [InkRipple::default(); MAX_RIPPLES],
            ripple_cursor: 0,
            rng,
        }
    }

    /// Launches the die with an energetic, unpredictable 3D tumble.
    /// `tap_world_dir` optionally nudges the horizontal throw direction away from where the user tapped.
    pub fn roll(&mut self, tap_world_dir: Option<Vec2>) {
        self.roll_count += 1;
        self.is_resting = false;
        self.rest_timer = 0.0;
        self.settle_pulse = 0.0;

        // Slight launch ink stamp under the die.
        self.spawn_ripple(Vec2::new(self.position.x, self.position.z), 0.45);
        self.impact_jolt = (self.impact_jolt + 0.35).min(1.0);

        // Upward pop velocity.
        let vy = self.rng.range(7.4, 9.6);

        // Horizontal throw velocity: gently influenced by tap direction if provided, plus natural variance.
        let random_angle = self.rng.range(0.0, std::f32::consts::TAU);
        let rand_dir = Vec2::new(random_angle.cos(), random_angle.sin());
        let dir = match tap_world_dir {
            Some(d) if d.length_squared() > 0.02 => {
                (d.normalize() * 0.65 + rand_dir * 0.35).normalize_or_zero()
            }
            _ => rand_dir,
        };
        let horiz_speed = self.rng.range(2.1, 4.3);

        self.velocity = Vec3::new(dir.x * horiz_speed, vy, dir.y * horiz_speed);

        // Ensure die clears the ground cleanly even if tapped mid-bounce.
        if self.position.y < DIE_HALF_SIZE + 0.02 {
            self.position.y = DIE_HALF_SIZE + 0.02;
        }

        // Vigorous 3D tumble around a well-mixed axis so all 6 faces get fair probability.
        let spin_axis = Vec3::new(
            self.rng.range(-1.0, 1.0),
            self.rng.range(-0.65, 0.65),
            self.rng.range(-1.0, 1.0),
        )
        .normalize_or_zero();
        let spin_axis = if spin_axis.length_squared() < 1e-4 {
            Vec3::new(1.0, 0.3, 0.5).normalize()
        } else {
            spin_axis
        };
        let spin_speed = self.rng.range(12.5, 20.5);
        self.angular_velocity = spin_axis * spin_speed;
    }

    /// Advances simulation by `dt` seconds and returns any audible/visible ground impacts from this frame.
    pub fn step(&mut self, dt: f32) -> Vec<ImpactEvent> {
        let dt = dt.clamp(0.0, 0.05);
        let mut impacts = Vec::new();

        // Age existing tabletop ink ripples.
        for r in &mut self.ripples {
            if r.active {
                r.age += dt;
                if r.age > 3.2 {
                    r.active = false;
                }
            }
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
            return impacts;
        }

        let sub_dt = dt / SUBSTEPS as f32;
        let inner = DIE_HALF_SIZE - DIE_BEVEL_RADIUS;
        let mut strongest_impact: Option<ImpactEvent> = None;

        for _ in 0..SUBSTEPS {
            // 1. Integrate gravity & air drag.
            self.velocity.y += GRAVITY * sub_dt;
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

            // 2. Exact Minkowski-sum rounded-cube collision against plane y = 0.
            // Every corner of the inner box [-inner, inner]^3 shifted straight down by DIE_BEVEL_RADIUS
            // defines the exact contact geometry of the beveled die.
            let mut max_penetration = 0.0_f32;
            let mut contact_count = 0usize;
            let mut contact_points = [Vec3::ZERO; 8];

            for sx in [-1.0_f32, 1.0] {
                for sy in [-1.0_f32, 1.0] {
                    for sz in [-1.0_f32, 1.0] {
                        let local_inner = Vec3::new(sx * inner, sy * inner, sz * inner);
                        let world_inner = self.position + self.orientation * local_inner;
                        let world_contact = world_inner - Vec3::Y * DIE_BEVEL_RADIUS;
                        if world_contact.y < 0.0 {
                            max_penetration = max_penetration.max(-world_contact.y);
                            contact_points[contact_count] = world_contact;
                            contact_count += 1;
                        }
                    }
                }
            }

            if contact_count > 0 {
                // Push out of ground cleanly.
                self.position.y += max_penetration;

                // Resolve impulse across all penetrating contacts (split equally so flat landings
                // don't over-bounce compared to single-corner strikes).
                let inv_count = 1.0 / contact_count as f32;
                let normal = Vec3::Y;

                for &cp in &contact_points[..contact_count] {
                    // Use corrected contact height at y = 0.
                    let contact_world = Vec3::new(cp.x, 0.0, cp.z);
                    let r = contact_world - self.position;
                    let v_point = self.velocity + self.angular_velocity.cross(r);
                    let v_n = v_point.dot(normal);

                    if v_n < 0.0 {
                        // Velocity-dependent restitution so hard hits bounce crisply and tiny tremors settle.
                        let impact_speed = -v_n;
                        let restitution = if impact_speed > 1.15 {
                            0.43
                        } else if impact_speed > 0.35 {
                            0.43 * ((impact_speed - 0.35) / 0.80)
                        } else {
                            0.0
                        };

                        let r_cross_n = r.cross(normal);
                        let denom_n = INV_MASS + r_cross_n.length_squared() * INV_INERTIA;
                        let j_n = (-(1.0 + restitution) * v_n / denom_n) * inv_count;

                        let impulse_n = normal * j_n;
                        self.velocity += impulse_n * INV_MASS;
                        self.angular_velocity += r.cross(impulse_n) * INV_INERTIA;

                        // Coulomb tangential friction.
                        let v_point_after = self.velocity + self.angular_velocity.cross(r);
                        let v_t = v_point_after - normal * v_point_after.dot(normal);
                        let vt_len = v_t.length();
                        if vt_len > 1e-5 {
                            let tangent = v_t / vt_len;
                            let r_cross_t = r.cross(tangent);
                            let denom_t = INV_MASS + r_cross_t.length_squared() * INV_INERTIA;
                            let j_t_unclamped = (-vt_len / denom_t) * inv_count;
                            let max_friction = j_n * FRICTION_MU;
                            let j_t = j_t_unclamped.clamp(-max_friction, max_friction);

                            let impulse_t = tangent * j_t;
                            self.velocity += impulse_t * INV_MASS;
                            self.angular_velocity += r.cross(impulse_t) * INV_INERTIA;
                        }

                        // Record strongest impact of this frame for audio & ink ripple.
                        if impact_speed > 0.75 {
                            let intensity = ((impact_speed - 0.5) / 9.5).clamp(0.08, 1.0);
                            if strongest_impact
                                .map(|prev| intensity > prev.intensity)
                                .unwrap_or(true)
                            {
                                strongest_impact = Some(ImpactEvent {
                                    position: contact_world,
                                    intensity,
                                });
                            }
                        }
                    }
                }

                // Rolling resistance on heavy cotton paper when in contact.
                let ground_damp = (-2.4 * sub_dt).exp();
                self.velocity.x *= ground_damp;
                self.velocity.z *= ground_damp;
                self.angular_velocity *= (-1.8 * sub_dt).exp();
            }
        }

        if let Some(ev) = strongest_impact {
            self.impact_jolt = (self.impact_jolt + ev.intensity * 0.85).min(1.0);
            self.spawn_ripple(Vec2::new(ev.position.x, ev.position.z), ev.intensity);
            impacts.push(ev);
        }

        // Check settling condition: close to resting height and low kinetic energy.
        let lin_speed = self.velocity.length();
        let ang_speed = self.angular_velocity.length();
        let top_alignment = self.top_face_alignment();

        // If balanced precariously on a corner/edge with nearly zero velocity, give a tiny physical nudge
        // so the die never impossibly balances on an edge forever.
        if self.position.y > DIE_HALF_SIZE + 0.03 && lin_speed < 0.08 && ang_speed < 0.15 {
            self.angular_velocity +=
                Vec3::new(self.rng.range(-0.9, 0.9), 0.0, self.rng.range(-0.9, 0.9));
        }

        if self.position.y <= DIE_HALF_SIZE + 0.025
            && lin_speed < 0.14
            && ang_speed < 0.35
            && top_alignment > 0.985
        {
            self.rest_timer += dt;
            // Gently align pitch/roll to exact flat face while preserving yaw.
            let target = self.nearest_flat_orientation();
            self.orientation = self.orientation.slerp(target, (12.0 * dt).min(1.0));
            self.position.y =
                self.position.y + (DIE_HALF_SIZE - self.position.y) * (14.0 * dt).min(1.0);

            if self.rest_timer > 0.18 {
                self.orientation = target;
                self.position.y = DIE_HALF_SIZE;
                self.velocity = Vec3::ZERO;
                self.angular_velocity = Vec3::ZERO;
                self.is_resting = true;
                self.settle_pulse = 1.0;
            }
        } else {
            self.rest_timer = 0.0;
        }

        impacts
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

    /// Returns the face value (1..=6) currently pointing most upward.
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

impl Default for DiePhysics {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_rests_with_ace_up() {
        let die = DiePhysics::with_rng(Rng::from_seed(42));
        assert!(die.is_resting);
        assert_eq!(die.top_face(), 1);
        assert!((die.position.y - DIE_HALF_SIZE).abs() < 1e-5);
    }

    #[test]
    fn roll_settles_cleanly_on_valid_face_and_never_tunnels() {
        let mut die = DiePhysics::with_rng(Rng::from_seed(1337));
        let mut seen_faces = [false; 6];

        for i in 0..18 {
            let nudge = if i % 2 == 0 {
                Some(Vec2::new(0.4, -0.3))
            } else {
                None
            };
            die.roll(nudge);
            assert!(!die.is_resting);

            let mut total_impacts = 0;
            for _ in 0..600 {
                let impacts = die.step(1.0 / 60.0);
                total_impacts += impacts.len();
                assert!(
                    die.position.y >= DIE_HALF_SIZE - 0.05,
                    "die tunneled below table: y={}",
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

        // Across 18 rolls, a fair 3D tumble should produce multiple distinct faces.
        let unique_count = seen_faces.iter().filter(|&&b| b).count();
        assert!(
            unique_count >= 4,
            "expected varied roll outcomes, got {unique_count} unique faces"
        );
    }
}
