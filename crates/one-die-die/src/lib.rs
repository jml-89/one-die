//! Die bounded context: rigid-body physics of the hero die on the living water-skin.
//!
//! The die knows what lies beneath it only as a [`WaterSkinEnv`] value and the [`WaveStrike`]s
//! handed in each step, and reports the [`Splash`]es it makes. It never depends on
//! `one-die-surface` or `one-die-pond`; `one-die-sim` mediates between the contexts.

mod physics;
mod snapshot;
#[cfg(test)]
mod tests;
mod types;

pub use physics::DiePhysics;
pub use snapshot::DieSnapshot;
pub use types::{
    DieStepOutcome, ImpactEvent, Launch, SettleEvent, Splash, TossFeedback, WaterSkinEnv,
    WaveStrike, DIE_FOOTPRINT_RADIUS,
};
