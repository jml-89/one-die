//! Ripples spreading beneath the water-skin, in a fixed ring of slots.

use crate::entities::{PondRipple, MAX_POND_RIPPLES};

/// The pond's ripples, Deep Bell call waves included.
#[derive(Clone, Debug, PartialEq)]
pub struct Ripples {
    pub slots: [PondRipple; MAX_POND_RIPPLES],
    /// Slot the next ripple is written to; the oldest is overwritten.
    pub cursor: usize,
}

impl Ripples {
    /// Still water.
    #[must_use]
    pub fn none() -> Self {
        Self {
            slots: [PondRipple::default(); MAX_POND_RIPPLES],
            cursor: 0,
        }
    }
}
