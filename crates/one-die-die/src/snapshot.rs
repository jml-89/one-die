//! Immutable published view of the die.

use glam::{Quat, Vec3};

use crate::physics::DiePhysics;
use crate::types::{InkRipple, TableWave, MAX_RIPPLES, MAX_TABLE_WAVES};

/// Immutable die state captured at a discrete simulation tick.
#[derive(Clone, Debug)]
pub struct DieSnapshot {
    pub position: Vec3,
    pub velocity: Vec3,
    pub orientation: Quat,
    pub is_resting: bool,
    pub roll_count: u64,
    pub impact_jolt: f32,
    pub settle_pulse: f32,
    pub ripples: [InkRipple; MAX_RIPPLES],
    pub table_waves: [TableWave; MAX_TABLE_WAVES],
}

impl DiePhysics {
    /// Captures the published, immutable view of the die.
    #[must_use]
    pub const fn snapshot(&self) -> DieSnapshot {
        DieSnapshot {
            position: self.position,
            velocity: self.velocity,
            orientation: self.orientation,
            is_resting: self.is_resting,
            roll_count: self.roll_count,
            impact_jolt: self.impact_jolt,
            settle_pulse: self.settle_pulse,
            ripples: self.ripples,
            table_waves: self.table_waves,
        }
    }
}
