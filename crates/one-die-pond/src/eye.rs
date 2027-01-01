//! The Quiet Eye: the Spiral Basin the floater is nearest, and the vigil that awakens it.

use alloc::vec::Vec;

use one_die_terrain::SpiralBasin;

/// The vigil kept over the basin nearest the floater.
#[derive(Clone, Debug, PartialEq)]
pub struct QuietEye {
    /// The Spiral Basin nearest the floater.
    pub basin: SpiralBasin,
    /// `0..1` charge built by resting calmly inside the eye.
    pub charge: f32,
    /// Decaying `0..1` pulse set the moment a basin awakens.
    pub awakening_pulse: f32,
    /// Identifiers of basins awakened so far (bounded; the oldest are forgotten first).
    pub awakened_ids: Vec<u64>,
    /// Seconds until the basin rim next releases a bubble.
    pub bubble_timer: f32,
}

impl QuietEye {
    /// An uncharged vigil over `basin`.
    #[must_use]
    pub const fn over(basin: SpiralBasin) -> Self {
        Self {
            basin,
            charge: 0.0,
            awakening_pulse: 0.0,
            awakened_ids: Vec::new(),
            bubble_timer: 0.0,
        }
    }
}
