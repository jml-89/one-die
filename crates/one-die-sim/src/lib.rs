//! Simulation façade for `one-die`: the single entry point to the deterministic domain.
//!
//! [`Simulation`] owns the die and pond contexts and is the only place they meet. Adapters
//! talk to the domain exclusively through this crate: [`SimCommand`]s in, [`SimEvent`]s and
//! double-buffered [`SimSnapshot`]s out. Everything re-exported below is the published
//! language of the domain; the live state of each context stays private to its own crate.

mod session;

// Time kernel.
pub use one_die_kernel::time::{
    FixedStepConfig, FixedStepDriver, FrameStepPlan, RenderAlpha, SimClock, SimTick,
    BEHAVIOR_DIVIDER, BEHAVIOR_DT, KINEMATICS_DIVIDER, KINEMATICS_DT, PHYSICS_DT, PHYSICS_DT_F64,
    PHYSICS_HZ, PHYSICS_SUBSTEPS,
};
// Canonical die geometry.
pub use one_die_kernel::{FaceSpec, DIE_BEVEL_RADIUS, DIE_HALF_SIZE, FACES};
// Die context: snapshot + events.
pub use one_die_die::{
    DieSnapshot, ImpactEvent, InkRipple, SettleEvent, TableWave, TossFeedback, MAX_RIPPLES,
    MAX_TABLE_WAVES,
};
// Pond context: snapshot + events + the value records the snapshot carries.
pub use one_die_pond::{
    CreatureKind, CreatureMood, CreatureSnapshot, DeepDrifter, EnvProp, EnvPropKind, FloraKind,
    FoodPellet, HabitatSnapshot, MoteKind, PondBubble, PondRipple, RelicKind, SunkenRelic,
    WaterMote, WorldEvent, WorldSnapshot, GLASS_PANE_Y, LILY_PAD_Y, MAX_BUBBLES, MAX_CREATURES,
    MAX_ENV_PROPS, MAX_HABITATS, MAX_MOTES, MAX_PELLETS, MAX_POND_RIPPLES, MAX_RELICS, POND_BED_Y,
    POND_CALL_MAX_AGE, POND_CALL_SPEED, RAIN_DURATION,
};
// Stateless terrain fields.
pub use one_die_terrain::{
    attractor_flow, basin_in_cell, bed_gradient, bed_y, bed_y_with_basin, biome_at,
    biome_at_with_basin, biome_climate, cell_coords, depth_norm, nearest_basin,
    organic_field_noise, region_hash, surface_height, surface_normal, AttractorSample, BiomeKind,
    SpiralBasin, BASIN_CELL_SIZE, DEEP_BASIN_BED_Y, SHALLOW_BED_Y, TABLE_WAVE_MAX_AGE,
    TABLE_WAVE_SPEED,
};
pub use session::{RealtimeStep, SimCommand, SimEvent, SimSnapshot, Simulation};
