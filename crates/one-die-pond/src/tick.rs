//! The pond's own multi-rate schedule: which of its passes run on a given `120 Hz` tick.

use alloc::vec::Vec;

use one_die_kernel::time::{SimTick, KINEMATICS_DT};

use crate::events::PondEvent;
use crate::rite::{Floater, PassingWave};
use crate::state::PondState;

impl PondState {
    /// Runs the ecology passes that are due on `tick`, in order: the `15 Hz` behavior pass
    /// (also run off-cadence, once, when a discrete event left [`Self::behavior_dirty`] set),
    /// then the `60 Hz` kinematics pass.
    ///
    /// This is the single statement of the pond's cadence. Whoever steps the pond calls this
    /// once per base tick, after [`Self::step_under_nudge_spring`] and after delivering the
    /// tick's surface impacts and rites.
    #[must_use]
    pub fn step_passes(
        mut self,
        tick: SimTick,
        floater: Floater,
        passing_waves: &[PassingWave],
    ) -> (Self, Vec<PondEvent>) {
        let sim_time_sec = tick.elapsed_sec_f32();
        // The refresh flag is consumed only on ticks where the cadence itself does not fire.
        let refresh = !tick.runs_behavior() && self.behavior_dirty;
        if refresh {
            self.behavior_dirty = false;
        }
        if tick.runs_behavior() || refresh {
            self = self.step_behavior(floater, sim_time_sec);
        }
        if tick.runs_kinematics() {
            return self.step_kinematics(KINEMATICS_DT, floater, sim_time_sec, passing_waves);
        }
        (self, Vec::new())
    }
}
