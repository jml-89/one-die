//! Shared kernel for `one-die`: the small vocabulary every domain context agrees on.
//!
//! - [`time`]: the deterministic multi-rate tick clock and fixed-step driver.
//! - [`Rng`]: the explicitly seeded PRNG (host entropy never enters the domain).
//!
//! Keep this crate tiny: it is vocabulary, visible to every domain and seeing none. Anything
//! that belongs to one domain (the die's geometry, say) lives in that domain instead.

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

mod rng;
pub mod time;

pub use rng::Rng;
