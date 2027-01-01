//! Intimate spring-damped cinema camera and screen-to-world tap raycasting ACL.
//!
//! Lives in `one-die-view` so the simulation crate stays completely oblivious to
//! viewports, aspect ratios, NDC coordinates, and projection matrices.

use glam::{Mat4, Quat, Vec2, Vec3};
use one_die_sim::{depth_norm, DieSnapshot, PondSnapshot, SimCommand, DIE_HALF_SIZE};

/// Exact surface hit on the 3D die from a user tap/click.
#[derive(Clone, Copy, Debug)]
pub struct DieTapHit {
    /// Hit point in world space on the die's surface.
    pub world_point: Vec3,
    /// Outward surface normal in world space at the hit face.
    pub world_normal: Vec3,
    /// Hit point in die-local coordinates within `[-DIE_HALF_SIZE, DIE_HALF_SIZE]^3`.
    pub local_point: Vec3,
}

/// Result of raycasting a screen pointer tap into the 3D scene.
#[derive(Clone, Copy, Debug)]
pub enum TapTarget {
    /// User tapped directly on the 3D die.
    Die(DieTapHit),
    /// User tapped the water-skin plane at world XZ coordinates.
    WaterSkin(Vec2),
}

/// Intimate, spring-damped cinema camera permanently focused on the single die.
#[derive(Clone, Debug)]
pub struct DieCamera {
    pub focus: Vec3,
    pub focus_vel: Vec3,
    pub zoom_distance: f32,
    pub zoom_vel: f32,
    /// Monotonic presentation clock in `f64` seconds (prevents `f32` drift over long sessions).
    pub time_sec: f64,
    /// Current screen-space shake offset driven by die impacts.
    pub shake: Vec3,
    /// Base elevation/azimuth viewing angle around the die.
    base_dir: Vec3,
}

impl DieCamera {
    /// Creates a new cinema camera framed around `initial_target`.
    #[must_use]
    pub fn new(initial_target: Vec3) -> Self {
        let base_dir = Vec3::new(0.42, 0.86, 0.56).normalize();
        Self {
            focus: initial_target,
            focus_vel: Vec3::ZERO,
            zoom_distance: 4.45,
            zoom_vel: 0.0,
            time_sec: 0.0,
            shake: Vec3::ZERO,
            base_dir,
        }
    }

    /// Advances the camera spring using bounded micro-substeps (`<= 1/120 s`) so camera damping
    /// feels identical across 30 Hz, 60 Hz, 120 Hz, and 240 Hz displays.
    pub fn update(&mut self, die: &DieSnapshot, pond: Option<&PondSnapshot>, dt_sec: f64) {
        let dt_total = if dt_sec.is_finite() && dt_sec > 0.0 {
            dt_sec.min(0.1)
        } else {
            0.0
        };
        if dt_total <= 0.0 {
            return;
        }

        // Substep at <= 1/120 s for refresh-rate-independent critically-damped spring stability.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "dt_total is clamped to (0.0, 0.1], so (dt_total * 120.0).ceil() is in [1, 12]"
        )]
        let substeps = ((dt_total * 120.0).ceil() as usize).clamp(1, 16);
        let sub_dt_f64 = dt_total / (substeps as f64);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "sub_dt_f64 is <= 1/120 s and fits cleanly in f32"
        )]
        let sub_dt = sub_dt_f64 as f32;

        let lead = Vec3::new(
            die.velocity.x * 0.055,
            (die.position.y - 0.5) * 0.35,
            die.velocity.z * 0.055,
        );
        let desired_focus = Vec3::new(
            die.position.x,
            0.5 + (die.position.y - 0.5) * 0.55,
            die.position.z,
        ) + lead;

        let airborne_boost = (die.position.y - 0.5).max(0.0) * 0.72;
        let speed_boost = (die.velocity.length() * 0.075).min(0.65);
        let rest_lean_in = if die.is_resting { -0.18 } else { 0.0 };
        let world_breath = pond.map_or(0.0, |w| {
            let die_xz = Vec2::new(die.position.x, die.position.z);
            let deep_open = depth_norm(die_xz) * 0.85;
            let eye_open = w.basin_eye_charge * 0.45 + w.basin_awakening_pulse * 0.55;
            let portal_open = w.clarity_window * 0.42 + w.hearth_glow * 0.28;
            let mystery_open = w.drifter.presence * 0.24 + w.mystery_resonance * 0.14;
            w.local_richness_at_floater * 0.72
                + w.feeding_excitement * 0.32
                + w.camera_awe * 0.65
                + deep_open
                + eye_open
                + portal_open
                + mystery_open
        });
        let desired_zoom =
            (4.45 + airborne_boost + speed_boost + rest_lean_in + world_breath).clamp(3.95, 7.75);

        for _ in 0..substeps {
            self.time_sec += sub_dt_f64;

            let acc = (desired_focus - self.focus) * 46.0 - self.focus_vel * 12.2;
            self.focus_vel += acc * sub_dt;
            self.focus += self.focus_vel * sub_dt;

            let zoom_acc = (desired_zoom - self.zoom_distance) * 26.0 - self.zoom_vel * 9.5;
            self.zoom_vel += zoom_acc * sub_dt;
            self.zoom_distance += self.zoom_vel * sub_dt;

            let j = die.impact_jolt;
            if j > 0.01 {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "camera tremor oscillator wraps modulo 2pi before narrowing to f32"
                )]
                let t = ((self.time_sec * 47.0) % std::f64::consts::TAU) as f32;
                self.shake = Vec3::new(
                    t.sin() * 0.045,
                    (t * 1.37).cos() * 0.055,
                    (t * 0.83).sin() * 0.04,
                ) * j;
            } else {
                self.shake *= (-18.0 * sub_dt).exp();
            }
        }
    }

    /// World-space camera eye position with subtle living breathing drift.
    #[must_use]
    pub fn eye_position(&self) -> Vec3 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "breathing phases are wrapped modulo TAU in f64 before narrowing to f32"
        )]
        let bx = ((self.time_sec * 0.42) % std::f64::consts::TAU) as f32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "breathing phases are wrapped modulo TAU in f64 before narrowing to f32"
        )]
        let by = ((self.time_sec * 0.31 + 1.1) % std::f64::consts::TAU) as f32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "breathing phases are wrapped modulo TAU in f64 before narrowing to f32"
        )]
        let bz = ((self.time_sec * 0.37 + 2.3) % std::f64::consts::TAU) as f32;

        let breath_x = bx.sin() * 0.055;
        let breath_y = by.cos() * 0.035;
        let breath_z = bz.sin() * 0.045;
        let dir = (self.base_dir + Vec3::new(breath_x, breath_y, breath_z) * 0.25).normalize();
        self.focus + dir * self.zoom_distance + self.shake
    }

    #[must_use]
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye_position(), self.focus + self.shake * 0.35, Vec3::Y)
    }

    #[must_use]
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        let base_fov = 34.0_f32.to_radians();
        let fov = if aspect < 0.85 {
            (base_fov / aspect.max(0.45)).min(58.0_f32.to_radians())
        } else {
            base_fov
        };
        Mat4::perspective_rh_gl(fov, aspect.max(0.1), 0.2, 45.0)
    }

    /// Builds a world-space ray `(origin, unit_dir)` from normalized device coordinates `[-1, 1]^2`.
    #[must_use]
    pub fn screen_ray(&self, ndc: Vec2, aspect: f32) -> (Vec3, Vec3) {
        let inv_vp = (self.projection_matrix(aspect) * self.view_matrix()).inverse();
        let near_p = inv_vp.project_point3(Vec3::new(ndc.x, ndc.y, -1.0));
        let far_p = inv_vp.project_point3(Vec3::new(ndc.x, ndc.y, 1.0));
        let dir = (far_p - near_p).normalize_or_zero();
        (near_p, dir)
    }

    /// Classifies a screen tap in normalized device coordinates `[-1, 1]^2` against the die's pose.
    #[must_use]
    pub fn classify_tap(
        &self,
        ndc: Vec2,
        aspect: f32,
        die_pos: Vec3,
        die_orientation: Quat,
    ) -> Option<TapTarget> {
        let (ray_origin, ray_dir) = self.screen_ray(ndc, aspect);
        if ray_dir.length_squared() < 1e-6 {
            return None;
        }

        if let Some(hit) =
            ray_intersect_die(ray_origin, ray_dir, die_pos, die_orientation, DIE_HALF_SIZE)
        {
            return Some(TapTarget::Die(hit));
        }

        if ray_dir.y.abs() < 1e-4 {
            return None;
        }
        let t = -ray_origin.y / ray_dir.y;
        if t <= 0.0 {
            return None;
        }
        let skin_hit = ray_origin + ray_dir * t;
        Some(TapTarget::WaterSkin(Vec2::new(skin_hit.x, skin_hit.z)))
    }

    /// Translates a screen-space tap in NDC into a world-space [`SimCommand`] (Presentation -> Sim ACL).
    #[must_use]
    pub fn tap_to_command(
        &self,
        ndc: Vec2,
        aspect: f32,
        die_pos: Vec3,
        die_orientation: Quat,
    ) -> SimCommand {
        match self.classify_tap(ndc, aspect, die_pos, die_orientation) {
            Some(TapTarget::Die(hit)) => SimCommand::TapDie {
                world_point: hit.world_point,
                world_normal: hit.world_normal,
            },
            Some(TapTarget::WaterSkin(world_xz)) => SimCommand::TapWaterSkin { world_xz },
            None => SimCommand::Roll {
                tap_world_dir: None,
            },
        }
    }
}

/// Exact slab ray-OBB intersection against the die in local coordinates.
#[must_use]
pub fn ray_intersect_die(
    ray_origin: Vec3,
    ray_dir: Vec3,
    die_pos: Vec3,
    die_orientation: Quat,
    half_extent: f32,
) -> Option<DieTapHit> {
    let inv_rot = die_orientation.conjugate();
    let local_origin = inv_rot * (ray_origin - die_pos);
    let local_dir = inv_rot * ray_dir;

    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;
    let mut local_normal = Vec3::Y;

    let origins = [local_origin.x, local_origin.y, local_origin.z];
    let dirs = [local_dir.x, local_dir.y, local_dir.z];
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];

    for i in 0..3 {
        let o = origins[i];
        let d = dirs[i];
        if d.abs() < 1e-6 {
            if o < -half_extent || o > half_extent {
                return None;
            }
            continue;
        }
        let inv_d = 1.0 / d;
        let t_near = (-half_extent - o) * inv_d;
        let t_far = (half_extent - o) * inv_d;
        let (t1, t2, n) = if t_near > t_far {
            (t_far, t_near, axes[i])
        } else {
            (t_near, t_far, -axes[i])
        };
        if t1 > t_min {
            t_min = t1;
            local_normal = n;
        }
        t_max = t_max.min(t2);
        if t_min > t_max {
            return None;
        }
    }

    if t_max <= 0.0 {
        return None;
    }

    let t_hit = if t_min > 0.0 { t_min } else { t_max };
    let local_point = local_origin + local_dir * t_hit;
    let world_point = die_pos + die_orientation * local_point;
    let world_normal = (die_orientation * local_normal).normalize();

    Some(DieTapHit {
        world_point,
        world_normal,
        local_point,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use one_die_sim::Simulation;

    #[test]
    fn camera_smoothly_tracks_moving_die() {
        let mut sim = Simulation::with_seed(7);
        let mut cam = DieCamera::new(sim.curr_snapshot().die.position);
        sim.enqueue(SimCommand::Roll {
            tap_world_dir: Some(Vec2::new(1.0, 0.0)),
        });

        for _ in 0..180 {
            let _ = sim.advance_ticks(2);
            cam.update(
                &sim.curr_snapshot().die,
                Some(&sim.curr_snapshot().pond),
                1.0 / 60.0,
            );
        }

        let dist = cam.focus.distance(sim.curr_snapshot().die.position);
        assert!(
            dist < 0.6,
            "camera should closely track die, got dist={dist}"
        );
    }

    #[test]
    fn center_screen_tap_hits_die_and_outer_tap_hits_water_skin() {
        let sim = Simulation::with_seed(9);
        let die = &sim.curr_snapshot().die;
        let cam = DieCamera::new(die.position);

        let center_cmd = cam.tap_to_command(Vec2::ZERO, 16.0 / 9.0, die.position, die.orientation);
        match center_cmd {
            SimCommand::TapDie {
                world_point,
                world_normal,
            } => {
                assert!(world_point.distance(die.position) <= DIE_HALF_SIZE * 1.8);
                assert!(world_normal.length() > 0.99);
            }
            other => panic!("expected center tap to produce TapDie, got {other:?}"),
        }

        let skin_cmd = cam.tap_to_command(
            Vec2::new(0.75, -0.45),
            16.0 / 9.0,
            die.position,
            die.orientation,
        );
        match skin_cmd {
            SimCommand::TapWaterSkin { world_xz } => {
                assert!(world_xz.length() > DIE_HALF_SIZE);
            }
            other => panic!("expected outer tap to produce TapWaterSkin, got {other:?}"),
        }
    }
}
