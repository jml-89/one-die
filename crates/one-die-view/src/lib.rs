//! View and input context for `one-die` (the inbound Presentation -> Sim ACL).
//!
//! Owns the cinema [`DieCamera`] and translates screen-space taps into world-space
//! [`one_die_sim::SimCommand`]s, so no screen coordinate ever reaches the domain.

mod camera;

pub use camera::{ray_intersect_die, DieCamera, DieTapHit, TapTarget};
