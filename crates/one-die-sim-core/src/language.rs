//! The simulation's published language: commands in, events and snapshots out.

use glam::{Vec2, Vec3};
use one_die_die::{DieSnapshot, ImpactEvent, SettleEvent, TossFeedback};
use one_die_kernel::time::SimTick;
use one_die_pond::{PondEvent, PondSnapshot};
use one_die_surface::WaterSkinSnapshot;

use crate::portal::{PortalSnapshot, ResonanceAxis};

/// World-space domain commands accepted by the simulation.
///
/// Screen coordinates, aspect ratios, and DOM events are translated out before crossing this boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimCommand {
    /// Launch a standard 3D roll with an optional pond-space horizontal nudge.
    Roll { tap_world_dir: Option<Vec2> },
    /// Apply a hit-point torque impulse directly to the 3D die in pond space.
    TapDie {
        world_point: Vec3,
        world_normal: Vec3,
    },
    /// Spawn an expanding water-skin wave from `world_xz` that rolls the die upon arrival.
    TapWaterSkin { world_xz: Vec2 },
}

/// Domain events emitted during simulation ticks (consumed by presentation & audio planners).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimEvent {
    /// Die was launched by a direct tap, keyboard roll, or arriving surface wave.
    Toss(TossFeedback),
    /// User tapped the water-skin at a location with normalized pond depth `depth_norm`.
    WaterSkinTap { depth_norm: f32 },
    /// Die struck the living water-skin.
    Impact(ImpactEvent),
    /// Die came cleanly to rest on a face.
    Settled(SettleEvent),
    /// The settled face lies opposite the previous one, so its rite resonates across the portal.
    Resonance(ResonanceAxis),
    /// Ecosystem or portal event emitted beneath the water-skin.
    Pond(PondEvent),
}

/// Complete immutable snapshot of the simulation at a discrete [`SimTick`].
#[derive(Clone, Debug)]
pub struct SimSnapshot {
    pub tick: SimTick,
    pub sim_time_sec: f64,
    pub die: DieSnapshot,
    pub surface: WaterSkinSnapshot,
    pub portal: PortalSnapshot,
    pub pond: PondSnapshot,
}
