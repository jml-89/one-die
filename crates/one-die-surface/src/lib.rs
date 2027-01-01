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
//! This crate knows neither the die nor the pond. It sees a [`Footprint`] resting on it;
//! `one-die-sim` mediates. The *shape* of the skin (its swell height and normal) is stateless
//! shared vocabulary and lives in `one-die-terrain`.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod skin;
mod types;

pub use skin::{WaterSkin, WaterSkinSnapshot};
pub use types::{
    Footprint, InkRipple, Splash, TapWave, WaveArrival, WaveFront, INK_RIPPLE_MAX_AGE, MAX_RIPPLES,
    MAX_TAP_WAVES, TAP_WAVE_MAX_AGE, TAP_WAVE_SPEED,
};
