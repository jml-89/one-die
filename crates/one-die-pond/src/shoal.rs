//! The shoal: every native creature alive in the pond, and the counter that names the next one.

use alloc::vec::Vec;

use crate::entities::{PondCreature, MAX_CREATURES};

/// The pond's living creatures.
#[derive(Clone, Debug, PartialEq)]
pub struct Shoal {
    pub creatures: Vec<PondCreature>,
    /// Identifier the next spawned creature will carry.
    pub next_id: u64,
}

impl Shoal {
    /// An empty shoal.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            creatures: Vec::with_capacity(MAX_CREATURES),
            next_id: 1,
        }
    }
}
