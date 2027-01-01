//! Suspended motes: silt specks, pollen petals and luminous bio-spores adrift around the floater.

use crate::entities::{WaterMote, MAX_MOTES};

/// The pond's suspended motes.
#[derive(Clone, Debug, PartialEq)]
pub struct Motes {
    pub slots: [WaterMote; MAX_MOTES],
}

impl Motes {
    /// Clear water.
    #[must_use]
    pub fn none() -> Self {
        Self {
            slots: [WaterMote::default(); MAX_MOTES],
        }
    }
}
