//! Water-skin bounded context: what happens *on* the surface between the die and the pond.
//!
//! A tap on the water-skin launches a [`TapWave`] that travels outward and reports a
//! [`WaveArrival`] when its crest reaches whatever floats on the skin; anything striking the
//! skin leaves an [`InkRipple`]. The live [`WaterSkin`] is private state: other contexts feed
//! it taps and [`Splash`]es, hear arrivals and [`WaveFront`]s, and read it only through the
//! immutable [`WaterSkinSnapshot`].
//!
//! This crate knows neither the die nor the pond. It sees a [`Footprint`] resting on it;
//! `one-die-sim` mediates. The *shape* of the skin (its swell height and normal) is stateless
//! shared vocabulary and lives in `one-die-terrain`.

mod skin;
mod types;

pub use skin::{WaterSkin, WaterSkinSnapshot};
pub use types::{
    Footprint, InkRipple, Splash, TapWave, WaveArrival, WaveFront, INK_RIPPLE_MAX_AGE, MAX_RIPPLES,
    MAX_TAP_WAVES, TAP_WAVE_MAX_AGE, TAP_WAVE_SPEED,
};
