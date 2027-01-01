//! Pure simulation core for `one-die`: the whole domain as one value and one step function.
//!
//! A [`World`] is the die, the water-skin, the portal and the pond at one [`SimTick`].
//! [`World::step`] consumes a world and the [`SimCommand`]s that arrived since the last tick
//! and returns the next world together with the [`SimEvent`]s the tick emitted. This is the
//! only place the three contexts meet, and the portal rule that relates a settled die face to
//! a pond rite lives here too.
//!
//! This crate is a functional core: it holds no state between calls, owns no queue and no
//! clock, and never mutates anything it was lent. Whoever keeps a world across frames (the
//! `one-die-sim` shell) owns those concerns.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod language;
mod portal;
mod waters;
mod world;

// The published language of the domain, deliberately narrow: what presentation crates consume
// or need in order to name the fields of a snapshot or event. `one-die-sim` re-exports it.

// Time kernel: what a host needs to drive and interpolate the fixed-step clock.
pub use one_die_kernel::time::{FixedStepDriver, RenderAlpha, SimTick};
// Die context: snapshot + events, and the canonical geometry picking and mesh authoring need.
pub use one_die_die::{
    DieSnapshot, FaceSpec, ImpactEvent, SettleEvent, TossFeedback, DIE_BEVEL_RADIUS, DIE_HALF_SIZE,
    FACES,
};
// Water-skin context: snapshot + the value records and limits it carries.
pub use one_die_surface::{
    InkRipple, TapWave, WaterSkinSnapshot, MAX_RIPPLES, MAX_TAP_WAVES, TAP_WAVE_SPEED,
};
// Pond context: snapshot + events + the value records the snapshot carries.
pub use one_die_pond::{
    CreatureKind, CreatureMood, CreatureSnapshot, DeepDrifter, EnvProp, EnvPropKind, FloraKind,
    FoodPellet, HabitatSnapshot, MoteKind, PondBubble, PondEvent, PondRipple, PondSnapshot,
    RelicKind, Rite, SunkenRelic, WaterMote, LILY_PAD_Y, MAX_BUBBLES, MAX_MOTES, MAX_PELLETS,
    MAX_POND_RIPPLES, RAIN_DURATION,
};
// Stateless terrain queries used to place the camera and scenery and to bake terrain fields.
pub use one_die_terrain::{
    bed_gradient, bed_y, biome_climate, depth_norm, nearest_basin, BiomeKind, SpiralBasin,
};
// The water-skin's swell fitted over the terrain's basins, for baking the skin field.
pub use waters::{surface_height, surface_height_with_basin, surface_normal};

pub use language::{SimCommand, SimEvent, SimSnapshot};
// The portal rule: which face calls for which rite, and which rites resonate.
pub use portal::{face_of_rite, rite_of_face, Portal, PortalSnapshot, ResonanceAxis, Transmission};
pub use world::World;
