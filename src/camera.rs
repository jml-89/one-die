use glam::{Mat4, Vec2, Vec3};

use crate::physics::DiePhysics;

/// Intimate, spring-damped cinema camera permanently focused on the single die.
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
    pub fn new(initial_target: Vec3) -> Self {
        // Elevated 3/4 isometric-cinema framing: shows top face clearly + two side faces for rich 3D volume.
        let base_dir = Vec3::new(0.42, 0.86, 0.56).normalize();
        Self {
            focus: initial_target,
            focus_vel: Vec3::ZERO,
            zoom_distance: 4.15,
            zoom_vel: 0.0,
            time: 0.0,
            shake: Vec3::ZERO,
            base_dir,
        }
    }

    pub fn update(&mut self, die: &DiePhysics, dt: f32) {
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

        // Pull back gently when the die arcs high or travels fast; lean in softly when resting.
        let airborne_boost = (die.position.y - 0.5).max(0.0) * 0.72;
        let speed_boost = (die.velocity.length() * 0.075).min(0.65);
        let rest_lean_in = if die.is_resting { -0.22 } else { 0.0 };
        let desired_zoom = (4.15 + airborne_boost + speed_boost + rest_lean_in).clamp(3.65, 6.2);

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
    pub fn eye_position(&self) -> Vec3 {
        let breath_x = (self.time * 0.42).sin() * 0.055;
        let breath_y = (self.time * 0.31 + 1.1).cos() * 0.035;
        let breath_z = (self.time * 0.37 + 2.3).sin() * 0.045;
        let dir = (self.base_dir + Vec3::new(breath_x, breath_y, breath_z) * 0.25).normalize();
        self.focus + dir * self.zoom_distance + self.shake
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye_position(), self.focus + self.shake * 0.35, Vec3::Y)
    }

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

    /// Projects a screen tap in normalized device coordinates `[-1, 1]^2` onto the tabletop plane
    /// and returns a horizontal direction pointing from the tap point toward the die (so tapping
    /// beside the die flicks it away naturally).
    pub fn tap_throw_direction(&self, ndc: Vec2, aspect: f32, die_pos: Vec3) -> Option<Vec2> {
        let inv_vp = (self.projection_matrix(aspect) * self.view_matrix()).inverse();
        let near_p = inv_vp.project_point3(Vec3::new(ndc.x, ndc.y, -1.0));
        let far_p = inv_vp.project_point3(Vec3::new(ndc.x, ndc.y, 1.0));
        let ray_dir = (far_p - near_p).normalize_or_zero();
        if ray_dir.y.abs() < 1e-4 {
            return None;
        }
        let t = -near_p.y / ray_dir.y;
        if t <= 0.0 {
            return None;
        }
        let hit = near_p + ray_dir * t;
        let away = Vec2::new(die_pos.x - hit.x, die_pos.z - hit.z);
        if away.length() < 0.45 {
            // Tapped right on the die: let pure RNG pick the throw angle.
            None
        } else {
            Some(away.normalize())
        }
    }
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
}
