//! Simulation façade for `one-die`: the single entry point to the deterministic domain.
//!
//! [`Simulation`] owns the die, water-skin, and pond contexts and is the only place they meet;
//! the portal rule that relates a settled die face to a pond rite lives here too. Adapters
//! talk to the domain exclusively through this crate: [`SimCommand`]s in, [`SimEvent`]s and
//! double-buffered [`SimSnapshot`]s out. Everything re-exported below is the published
//! language of the domain; the live state of each context stays private to its own crate.

mod portal;
mod session;

// The façade is deliberately narrow: it re-exports only what presentation crates consume or
// need in order to name the fields of a snapshot or event. Widen it one item at a time, when
// an adapter has a concrete need, rather than mirroring the context crates wholesale.

// Time kernel: what a host needs to drive and interpolate the fixed-step clock.
pub use one_die_kernel::time::{FixedStepDriver, RenderAlpha, SimTick};
// Canonical die geometry needed for picking.
pub use one_die_kernel::DIE_HALF_SIZE;
// Die context: snapshot + events.
pub use one_die_die::{DieSnapshot, ImpactEvent, SettleEvent, TossFeedback};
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
    bed_gradient, bed_y, biome_climate, depth_norm, nearest_basin, surface_height,
    surface_height_with_basin, BiomeKind, SpiralBasin,
};
// The portal rule: which face calls for which rite, and which rites resonate.
pub use portal::{face_of_rite, rite_of_face, PortalSnapshot, ResonanceAxis};
pub use session::{RealtimeStep, SimCommand, SimEvent, SimSnapshot, Simulation};
