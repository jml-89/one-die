//! The larder: food pellets adrift in the pond, in a fixed ring of slots.

use crate::entities::{FoodPellet, MAX_PELLETS};

/// The pond's floating food.
#[derive(Clone, Debug, PartialEq)]
pub struct Larder {
    pub pellets: [FoodPellet; MAX_PELLETS],
    /// Slot the next dropped pellet is tried in first.
    pub cursor: usize,
}

impl Larder {
    /// A larder with no food in it.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            pellets: [FoodPellet::default(); MAX_PELLETS],
            cursor: 0,
        }
    }
}
