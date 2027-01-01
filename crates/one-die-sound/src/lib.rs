//! Pure, natively testable foley and musical audio synthesis planner (Sim -> Audio ACL).
//!
//! Translates domain [`one_die_sim::SimEvent`]s into backend-agnostic [`AudioCommand`] batches consumed by
//! `one-die-audio-webaudio` (or any future audio backend) with zero `web_sys` coupling.

mod commands;
mod planner;

pub use commands::{
    AudioCommand, FilterKind, FilterSpec, PitchSweepSpec, ToneSpec, WaterSwishSpec, Waveform,
};
pub use planner::AudioPlanner;
