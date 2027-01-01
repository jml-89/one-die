//! Die bounded context: rigid-body physics of the hero die on the living water-skin.
//!
//! The die knows what lies beneath it only as a [`WaterSkinEnv`] value and the [`WaveStrike`]s
//! handed in each step, and reports the [`Splash`]es it makes. It never depends on
//! `one-die-surface` or `one-die-pond`; `one-die-sim` mediates between the contexts.
//!
//! This crate is a functional core. [`DiePhysics`] is the die's whole state as a plain value
//! with public fields, and every operation consumes a die and returns the resulting die
//! together with what it produced. Nothing here holds state between calls.

mod physics;
mod snapshot;
mod types;

pub use physics::DiePhysics;
pub use snapshot::DieSnapshot;
pub use types::{
    DieStepOutcome, ImpactEvent, Launch, SettleEvent, Splash, TossFeedback, WaterSkinEnv,
    WaveStrike, DIE_FOOTPRINT_RADIUS,
};
