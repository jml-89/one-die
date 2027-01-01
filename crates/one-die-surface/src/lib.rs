//! Water-skin bounded context: what happens *on* the surface between the die and the pond.
//!
//! A tap on the water-skin launches a [`TapWave`] that travels outward and reports a
//! [`WaveArrival`] when its crest reaches whatever floats on the skin; anything striking the
//! skin leaves an [`InkRipple`].
//!
//! This crate is a functional core. [`WaterSkin`] is the skin's whole state as a plain value
//! with public fields; tapping, splashing and stepping each consume a skin and return the
//! skin that results. Nothing here holds state between calls. Presentation still reads the
//! skin only through the [`WaterSkinSnapshot`] that `one-die-sim` publishes.
//!
//! The *shape* of the skin lives here too: [`swell_height`] and [`swell_normal`] describe how
//! it rises and tilts around the nearest [`StillEye`].
//!
//! This crate knows neither the die nor the pond nor the bed beneath them. It sees a
//! [`Footprint`] resting on it and is told where the still eyes are; `one-die-sim-core`
//! mediates.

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

mod skin;
mod swell;
mod types;

pub use skin::{WaterSkin, WaterSkinSnapshot};
pub use swell::{swell_height, swell_normal, StillEye};
pub use types::{
    Footprint, InkRipple, Splash, TapWave, WaveArrival, WaveFront, INK_RIPPLE_MAX_AGE, MAX_RIPPLES,
    MAX_TAP_WAVES, TAP_WAVE_MAX_AGE, TAP_WAVE_SPEED,
};
