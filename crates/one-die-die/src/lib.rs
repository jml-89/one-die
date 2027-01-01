//! Die bounded context: rigid-body physics of the hero die on the living water-skin.
//!
//! The die knows what lies beneath it only through the [`Footing`] it asks for, a
//! [`WaterSkinEnv`] value and the [`WaveStrike`]s handed in each step, and reports the
//! [`Splash`]es it makes. It depends on no other domain: not the terrain, not the water-skin,
//! not the pond. `one-die-sim-core` fills the [`Footing`] and mediates between the contexts.
//!
//! This crate is a functional core. [`DiePhysics`] is the die's whole state as a plain value
//! with public fields, and every operation consumes a die and returns the resulting die
//! together with what it produced. Nothing here holds state between calls.

#![no_std]
#![forbid(unsafe_code)]
// `cargo clippy --all-targets` also builds this crate under the unit-test harness, which links
// `std`; its inherent float methods then shadow the `num_traits` ones imported for `no_std`.
#![cfg_attr(
    test,
    expect(
        unused_imports,
        reason = "std's inherent float methods shadow num_traits under the test harness"
    )
)]

extern crate alloc;

mod geometry;
mod physics;
mod snapshot;
mod types;

pub use geometry::{FaceSpec, DIE_BEVEL_RADIUS, DIE_HALF_SIZE, FACES};
pub use physics::DiePhysics;
pub use snapshot::DieSnapshot;
pub use types::{
    Current, DieStepOutcome, Footing, ImpactEvent, Launch, SettleEvent, Splash, TossFeedback,
    WaterSkinEnv, WaveStrike, DIE_FOOTPRINT_RADIUS,
};
