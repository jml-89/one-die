//! Die bounded context: rigid-body physics of the hero die on the living water-skin.
//!
//! The die knows the pond only as a [`WaterSkinEnv`] value handed in each step and never
//! depends on `one-die-pond`; `one-die-sim` mediates between the two contexts.

mod physics;
mod snapshot;
#[cfg(test)]
mod tests;
mod types;

pub use physics::DiePhysics;
pub use snapshot::DieSnapshot;
pub use types::{
    DieStepOutcome, ImpactEvent, InkRipple, SettleEvent, TableWave, TossFeedback, WaterSkinEnv,
    MAX_RIPPLES, MAX_TABLE_WAVES,
};
