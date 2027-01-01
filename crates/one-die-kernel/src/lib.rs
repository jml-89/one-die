//! Shared kernel for `one-die`: the small vocabulary every domain context agrees on.
//!
//! - [`time`]: the deterministic multi-rate tick clock and fixed-step driver.
//! - [`Rng`]: the explicitly seeded PRNG (host entropy never enters the domain).
//! - Canonical die geometry ([`FACES`], [`DIE_HALF_SIZE`], [`DIE_BEVEL_RADIUS`]) shared by
//!   physics, picking, and mesh authoring.
//!
//! Keep this crate tiny: anything with behavior belongs in a bounded context instead.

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

mod die_geometry;
mod rng;
pub mod time;

pub use die_geometry::{FaceSpec, DIE_BEVEL_RADIUS, DIE_HALF_SIZE, FACES};
pub use rng::Rng;
