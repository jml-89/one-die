//! The reliquary: Sunken Relics, and the memory of which have been awakened.

use alloc::vec::Vec;

use crate::entities::{SunkenRelic, MAX_RELICS};

/// The pond's Sunken Relics.
#[derive(Clone, Debug, PartialEq)]
pub struct Reliquary {
    pub relics: Vec<SunkenRelic>,
    /// Identifiers of relics awakened so far (bounded; the oldest are forgotten first), so a
    /// relic streamed out and back in returns awake.
    pub awakened_ids: Vec<u64>,
    /// How many awakenings have happened in all.
    pub awakened_count: u8,
    /// Seconds until awakened relics next release a pearl.
    pub bubble_timer: f32,
}

impl Reliquary {
    /// A pond with no relics in it.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            relics: Vec::with_capacity(MAX_RELICS),
            awakened_ids: Vec::new(),
            awakened_count: 0,
            bubble_timer: 0.0,
        }
    }
}
