//! Pure deterministic simulation domain and multi-rate time kernel for `one-die`.
//!
//! This crate has zero knowledge of browsers, WebGL2, `WebAudio`, meshes, cameras, or wall clocks.
//! External adapters interact with it through [`Simulation`], [`SimCommand`], [`SimEvent`], and
//! double-buffered [`SimSnapshot`]s.

pub mod die;
pub mod pond_field;
pub mod session;
pub mod time;
pub mod world;

pub use die::{
    DiePhysics, DieStepOutcome, FaceSpec, ImpactEvent, InkRipple, Rng, SettleEvent, TableWave,
    TossFeedback, WaterSkinEnv, DIE_BEVEL_RADIUS, DIE_HALF_SIZE, FACES, MAX_RIPPLES,
    MAX_TABLE_WAVES, TABLE_WAVE_MAX_AGE, TABLE_WAVE_SPEED,
};
pub use pond_field::{
    attractor_flow, basin_in_cell, bed_gradient, bed_y, bed_y_with_basin, biome_at,
    biome_at_with_basin, biome_climate, cell_coords, depth_norm, nearest_basin,
    organic_field_noise, region_hash, surface_height, surface_normal, AttractorSample, BiomeKind,
    SpiralBasin, BASIN_CELL_SIZE, DEEP_BASIN_BED_Y, SHALLOW_BED_Y,
};
pub use session::{
    CreatureSnapshot, DieSnapshot, HabitatSnapshot, RealtimeStep, SimCommand, SimEvent,
    SimSnapshot, Simulation, WorldSnapshot,
};
pub use time::{
    FixedStepConfig, FixedStepDriver, FrameStepPlan, RenderAlpha, SimClock, SimTick,
    BEHAVIOR_DIVIDER, BEHAVIOR_DT, KINEMATICS_DIVIDER, KINEMATICS_DT, PHYSICS_DT, PHYSICS_DT_F64,
    PHYSICS_HZ, PHYSICS_SUBSTEPS,
};
pub use world::{
    CreatureKind, CreatureMood, DeepDrifter, EnvProp, EnvPropKind, FloraKind, FoodPellet, MoteKind,
    PondBubble, PondCreature, PondHabitat, PondRipple, RelicKind, SteeringIntent, SunkenRelic,
    WaterMote, WorldEvent, WorldState, GLASS_PANE_Y, LILY_PAD_Y, MAX_BUBBLES, MAX_CREATURES,
    MAX_ENV_PROPS, MAX_HABITATS, MAX_MOTES, MAX_PELLETS, MAX_POND_RIPPLES, MAX_RELICS, POND_BED_Y,
    POND_CALL_MAX_AGE, POND_CALL_SPEED, RAIN_DURATION,
};
