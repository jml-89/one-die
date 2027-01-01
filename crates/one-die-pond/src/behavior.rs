//! `15 Hz` ecology pass: streams the native population in around the floater, then shows the
//! shoal its surroundings so every creature can decide what to do next.

use one_die_terrain::attractor_flow;

use crate::rite::Floater;
use crate::shoal::Surroundings;
use crate::state::PondState;

impl PondState {
    /// **15 Hz Ecology & AI Behavior Pass:**
    /// Hydrates/retires regional ecology, then has every creature re-evaluate its mood and
    /// write the steering intent that [`Self::step_kinematics`] follows smoothly.
    #[must_use]
    pub fn step_behavior(mut self, floater: Floater, sim_time_sec: f32) -> Self {
        let floater_xz = floater.xz();
        self.sync_native_ecology(floater_xz);

        let floater_attr = attractor_flow(floater_xz, sim_time_sec);
        self.eye = self.eye.watching(floater_attr.basin);

        let around = Surroundings {
            floater,
            sim_time_sec,
            basin: self.eye.basin,
            excitement: self.mood.feeding_excitement,
            calmness: self.mood.calmness,
            floater_still_time: self.mood.floater_still_time,
            glow: self.fields.glow(),
            rain_active: self.fields.rain_timer > 0.0,
            rain_center_xz: self.fields.rain_center_xz,
            current_center_xz: self.fields.current_center_xz,
            current_dir: self.fields.current_dir,
            current_strength: self.fields.current_strength,
            pellets: &self.larder.pellets,
            habitats: &self.flora.habitats,
            relics: &self.reliquary.relics,
            drifter: self.drifter,
        };
        self.shoal = self.shoal.decide(&around);
        self
    }
}
