//! Procedural CPU mesh builders for the hero die and underwater pond ecology.

pub mod die_mesh;
pub mod world_meshes;

pub use die_mesh::{
    build_die_mesh, build_table_mesh, face_pips, DieMesh, ACE_PIP_DEPTH, ACE_PIP_RADIUS, PIP_DEPTH,
    PIP_OFFSET, PIP_RADIUS, VERTEX_STRIDE_FLOATS,
};
pub use world_meshes::{
    build_bubble_mesh, build_cattail_mesh, build_duckweed_mesh, build_eelgrass_mesh,
    build_glass_mesh, build_grotto_arch_mesh, build_hornwort_mesh, build_kelp_mesh, build_koi_mesh,
    build_lantern_mesh, build_leviathan_mesh, build_lily_pad_mesh, build_minnow_mesh,
    build_mote_petal_mesh, build_mote_speck_mesh, build_mote_spore_mesh, build_pellet_mesh,
    build_pond_bed_mesh, build_river_boulders_mesh, build_river_fan_mesh, build_spore_pod_mesh,
    build_stepped_stones_mesh, build_stone_ring_mesh, build_sunken_driftwood_mesh,
    build_sunken_gate_mesh, build_sunken_obelisk_mesh, build_tide_dial_mesh, build_turtle_mesh,
    build_water_fern_mesh, build_water_skin_mesh, MAT_CHARCOAL, MAT_COBALT, MAT_GLASS,
    MAT_LUMINOUS, MAT_RELIC_CORE, MAT_STOCK, MAT_VERMILION,
};
