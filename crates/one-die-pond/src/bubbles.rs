//! Rising bubbles, in a fixed ring of slots.

use crate::entities::{PondBubble, MAX_BUBBLES};

/// The pond's bubbles.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubbles {
    pub slots: [PondBubble; MAX_BUBBLES],
    /// Slot the next bubble is written to; the oldest is overwritten.
    pub cursor: usize,
}

impl Bubbles {
    /// No bubbles.
    #[must_use]
    pub fn none() -> Self {
        Self {
            slots: [PondBubble::default(); MAX_BUBBLES],
            cursor: 0,
        }
    }
}
