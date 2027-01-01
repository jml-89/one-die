//! Simulation façade for `one-die`: the single entry point to the deterministic domain.
//!
//! The domain itself is a set of pure crates: `one-die-die`, `one-die-surface` and
//! `one-die-pond` each describe one context as a value, and `one-die-sim-core` mediates
//! between them in a single pure step. This crate is the imperative shell around that core.
//! [`Simulation`] holds the current world, queues [`SimCommand`]s, and keeps double-buffered
//! [`SimSnapshot`]s.
//!
//! Adapters talk to the domain exclusively through this crate: commands in, [`SimEvent`]s and
//! snapshots out. Everything re-exported below is the published language of the domain. The
//! world value and the context states stay out of it, so presentation cannot reach them.

mod session;

// The façade is deliberately narrow: it re-exports only what presentation crates consume or
// need in order to name the fields of a snapshot or event. Widen it one item at a time, when
// an adapter has a concrete need, rather than mirroring the core wholesale.
pub use one_die_sim_core::{
    bed_gradient, bed_y, biome_climate, depth_norm, face_of_rite, nearest_basin, rite_of_face,
    surface_height, surface_height_with_basin, BiomeKind, CreatureKind, CreatureMood,
    CreatureSnapshot, DeepDrifter, DieSnapshot, EnvProp, EnvPropKind, FaceSpec, FixedStepDriver,
    FloraKind, FoodPellet, HabitatSnapshot, ImpactEvent, InkRipple, MoteKind, PondBubble,
    PondEvent, PondRipple, PondSnapshot, PortalSnapshot, RelicKind, RenderAlpha, ResonanceAxis,
    Rite, SettleEvent, SimCommand, SimEvent, SimSnapshot, SimTick, SpiralBasin, SunkenRelic,
    TapWave, TossFeedback, WaterMote, WaterSkinSnapshot, DIE_BEVEL_RADIUS, DIE_HALF_SIZE, FACES,
    LILY_PAD_Y, MAX_BUBBLES, MAX_MOTES, MAX_PELLETS, MAX_POND_RIPPLES, MAX_RIPPLES, MAX_TAP_WAVES,
    RAIN_DURATION, TAP_WAVE_SPEED,
};
pub use session::{RealtimeStep, Simulation};
