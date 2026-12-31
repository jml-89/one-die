use glam::{Mat4, Quat, Vec2, Vec3};

use crate::die_mesh::DIE_HALF_SIZE;
use crate::physics::DiePhysics;
use crate::pond_field::depth_norm;
use crate::world::WorldState;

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
    /// User tapped the paper tabletop at world XZ coordinates.
    Table(Vec2),
}

/// Intimate, spring-damped cinema camera permanently focused on the single die.
#[derive(Debug)]
pub struct DieCamera {
    pub focus: Vec3,
    pub focus_vel: Vec3,
    pub zoom_distance: f32,
    pub zoom_vel: f32,
    pub time: f32,
    /// Current screen-space shake offset driven by die impacts.
    pub shake: Vec3,
    /// Base elevation/azimuth viewing angle around the die.
    base_dir: Vec3,
}

impl DieCamera {
    #[must_use]
    pub fn new(initial_target: Vec3) -> Self {
        // Elevated 3/4 isometric-cinema framing: shows top face clearly + two side faces for rich 3D volume.
        let base_dir = Vec3::new(0.42, 0.86, 0.56).normalize();
        Self {
            focus: initial_target,
            focus_vel: Vec3::ZERO,
            zoom_distance: 4.45,
            zoom_vel: 0.0,
            time: 0.0,
            shake: Vec3::ZERO,
            base_dir,
        }
    }

    pub fn update(&mut self, die: &DiePhysics, dt: f32) {
        self.update_with_world(die, None, dt);
    }

    pub fn update_with_world(&mut self, die: &DiePhysics, world: Option<&WorldState>, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        self.time += dt;

        // Slight lead along the die's horizontal travel so the die feels dynamic inside the frame,
        // while still remaining the unmistakable hero at center.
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

        // Critically-damped spring follow for focus point.
        let stiffness = 46.0;
        let damping = 12.2;
        let acc = (desired_focus - self.focus) * stiffness - self.focus_vel * damping;
        self.focus_vel += acc * dt;
        self.focus += self.focus_vel * dt;

        // Pull back gently when the die arcs high, travels fast, or as the pond swarms beneath the glass.
        let airborne_boost = (die.position.y - 0.5).max(0.0) * 0.72;
        let speed_boost = (die.velocity.length() * 0.075).min(0.65);
        let rest_lean_in = if die.is_resting { -0.18 } else { 0.0 };
        let world_breath = world.map_or(0.0, |w| {
            let die_xz = Vec2::new(die.position.x, die.position.z);
            let richness = w.local_richness(die_xz);
            let deep_open = depth_norm(die_xz) * 0.85;
            let eye_open = w.basin_eye_charge * 0.45 + w.basin_awakening_pulse * 0.55;
            let portal_open = w.clarity_window * 0.42 + w.hearth_glow * 0.22;
            richness * 0.72
                + w.feeding_excitement * 0.32
                + w.camera_awe * 0.65
                + deep_open
                + eye_open
                + portal_open
        });
        let desired_zoom =
            (4.45 + airborne_boost + speed_boost + rest_lean_in + world_breath).clamp(3.95, 7.75);

        let zoom_acc = (desired_zoom - self.zoom_distance) * 26.0 - self.zoom_vel * 9.5;
        self.zoom_vel += zoom_acc * dt;
        self.zoom_distance += self.zoom_vel * dt;

        // Subtle organic handheld/print-table tremor on heavy impacts.
        let j = die.impact_jolt;
        if j > 0.01 {
            let t = self.time * 47.0;
            self.shake = Vec3::new(
                t.sin() * 0.045,
                (t * 1.37).cos() * 0.055,
                (t * 0.83).sin() * 0.04,
            ) * j;
        } else {
            self.shake *= (-18.0 * dt).exp();
        }
    }

    /// World-space camera eye position with subtle living breathing drift.
    #[must_use]
    pub fn eye_position(&self) -> Vec3 {
        let breath_x = (self.time * 0.42).sin() * 0.055;
        let breath_y = (self.time * 0.31 + 1.1).cos() * 0.035;
        let breath_z = (self.time * 0.37 + 2.3).sin() * 0.045;
        let dir = (self.base_dir + Vec3::new(breath_x, breath_y, breath_z) * 0.25).normalize();
        self.focus + dir * self.zoom_distance + self.shake
    }

    #[must_use]
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye_position(), self.focus + self.shake * 0.35, Vec3::Y)
    }

    #[must_use]
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        // Slightly narrow cinema lens (34 deg vertical FOV) reduces perspective distortion and gives
        // a tactile editorial tabletop feel. On portrait viewports, widen vertical FOV gently so the
        // die never clips horizontally.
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

    /// Classifies a screen tap in normalized device coordinates `[-1, 1]^2`:
    /// first tests exact intersection against the oriented 3D die, and otherwise projects onto
    /// the tabletop plane `y = 0`.
    #[must_use]
    pub fn classify_tap(&self, ndc: Vec2, aspect: f32, die: &DiePhysics) -> Option<TapTarget> {
        let (ray_origin, ray_dir) = self.screen_ray(ndc, aspect);
        if ray_dir.length_squared() < 1e-6 {
            return None;
        }

        if let Some(hit) = ray_intersect_die(
            ray_origin,
            ray_dir,
            die.position,
            die.orientation,
            DIE_HALF_SIZE,
        ) {
            return Some(TapTarget::Die(hit));
        }

        if ray_dir.y.abs() < 1e-4 {
            return None;
        }
        let t = -ray_origin.y / ray_dir.y;
        if t <= 0.0 {
            return None;
        }
        let table_hit = ray_origin + ray_dir * t;
        Some(TapTarget::Table(Vec2::new(table_hit.x, table_hit.z)))
    }
}

/// Exact slab ray–OBB intersection against the die in local coordinates.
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
    use crate::physics::Rng;

    #[test]
    fn camera_smoothly_tracks_moving_die() {
        let mut die = DiePhysics::with_rng(Rng::from_seed(7));
        let mut cam = DieCamera::new(die.position);
        die.roll(Some(Vec2::new(1.0, 0.0)));

        for _ in 0..180 {
            die.step(1.0 / 60.0);
            cam.update(&die, 1.0 / 60.0);
        }

        let dist = cam.focus.distance(die.position);
        assert!(
            dist < 0.6,
            "camera should closely track die, got dist={dist}"
        );
    }

    #[test]
    fn center_screen_tap_hits_die_and_outer_tap_hits_table() {
        let die = DiePhysics::with_rng(Rng::from_seed(9));
        let cam = DieCamera::new(die.position);

        let center_hit = cam.classify_tap(Vec2::ZERO, 16.0 / 9.0, &die);
        match center_hit {
            Some(TapTarget::Die(hit)) => {
                assert!(hit.world_point.distance(die.position) <= DIE_HALF_SIZE * 1.8);
                assert!(hit.world_normal.length() > 0.99);
            }
            other => panic!("expected center tap to hit die, got {other:?}"),
        }

        let table_hit = cam.classify_tap(Vec2::new(0.75, -0.45), 16.0 / 9.0, &die);
        match table_hit {
            Some(TapTarget::Table(xz)) => {
                assert!(xz.length() > DIE_HALF_SIZE);
            }
            other => panic!("expected outer tap to hit table, got {other:?}"),
        }
    }
}
