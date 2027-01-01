//! Sim-to-Render and Sim-to-Audio Anti-Corruption Layer (ACL) for `one-die`.
//!
//! Pure Rust with zero browser, WebGL, or `WebAudio` dependencies:
//! - Translates screen-space taps into world-space [`one_die_sim::SimCommand`]s via [`DieCamera`].
//! - Interpolates double-buffered [`one_die_sim::SimSnapshot`]s into backend-agnostic [`RenderFrame`]s.
//! - Translates domain [`one_die_sim::SimEvent`]s into backend-agnostic [`AudioCommand`]s.
//! - Builds procedural CPU meshes shared by any rendering backend.

pub mod audio_plan;
pub mod camera;
pub mod meshes;
pub mod render_frame;

pub use audio_plan::{
    AudioCommand, AudioPlanner, FilterKind, FilterSpec, PitchSweepSpec, ToneSpec, WaterSwishSpec,
    Waveform,
};
pub use camera::{ray_intersect_die, DieCamera, DieTapHit, TapTarget};
pub use meshes::{
    build_bubble_mesh, build_cattail_mesh, build_die_mesh, build_duckweed_mesh,
    build_eelgrass_mesh, build_glass_mesh, build_grotto_arch_mesh, build_hornwort_mesh,
    build_kelp_mesh, build_koi_mesh, build_lantern_mesh, build_leviathan_mesh, build_lily_pad_mesh,
    build_minnow_mesh, build_mote_petal_mesh, build_mote_speck_mesh, build_mote_spore_mesh,
    build_pellet_mesh, build_pond_bed_mesh, build_river_boulders_mesh, build_river_fan_mesh,
    build_spore_pod_mesh, build_stepped_stones_mesh, build_stone_ring_mesh,
    build_sunken_driftwood_mesh, build_sunken_gate_mesh, build_sunken_obelisk_mesh,
    build_table_mesh, build_tide_dial_mesh, build_turtle_mesh, build_water_fern_mesh,
    build_water_skin_mesh, face_pips, DieMesh, ACE_PIP_DEPTH, ACE_PIP_RADIUS, MAT_CHARCOAL,
    MAT_COBALT, MAT_GLASS, MAT_LUMINOUS, MAT_RELIC_CORE, MAT_STOCK, MAT_VERMILION, PIP_DEPTH,
    PIP_OFFSET, PIP_RADIUS, VERTEX_STRIDE_FLOATS,
};
pub use render_frame::{
    AnimKind, AnimParams, BasinRenderInfo, DeepDrifterFrame, DiePose, DrawInstance, InkRippleFrame,
    LanternLight, MeshKind, PondRippleFrame, PortalFieldsFrame, RelicSealFrame, RenderFrame,
    SceneExtractor, SurfaceDimple, TableWaveFrame, MAX_LANTERN_LIGHTS, MAX_SURFACE_DIMPLES,
    POND_BED_HALF_EXTENT, POND_BED_SEGMENTS, RENDER_MAX_POND_RIPPLES, RENDER_MAX_RIPPLES,
    RENDER_MAX_TABLE_WAVES, WATER_SKIN_HALF_EXTENT, WATER_SKIN_SEGMENTS,
};
