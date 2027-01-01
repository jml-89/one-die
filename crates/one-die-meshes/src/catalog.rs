//! The mesh catalog: every procedural asset a rendering backend must be able to draw.

use crate::creatures::{
    build_koi_mesh, build_lantern_mesh, build_leviathan_mesh, build_minnow_mesh, build_turtle_mesh,
};
use crate::die::build_die_mesh;
use crate::flora::{
    build_cattail_mesh, build_duckweed_mesh, build_eelgrass_mesh, build_hornwort_mesh,
    build_kelp_mesh, build_lily_pad_mesh, build_river_fan_mesh, build_spore_pod_mesh,
    build_water_fern_mesh,
};
use crate::mesh::CpuMesh;
use crate::particles::{
    build_bubble_mesh, build_mote_petal_mesh, build_mote_speck_mesh, build_mote_spore_mesh,
    build_pellet_mesh,
};
use crate::props::{
    build_grotto_arch_mesh, build_river_boulders_mesh, build_stepped_stones_mesh,
    build_sunken_driftwood_mesh,
};
use crate::relics::{build_sunken_gate_mesh, build_sunken_obelisk_mesh, build_tide_dial_mesh};
use crate::terrain::{build_pond_bed_mesh, build_stone_ring_mesh, build_water_skin_mesh};

/// Half-extent and subdivision density of the scrolling 3D bathymetry pond floor mesh.
pub const POND_BED_HALF_EXTENT: f32 = 24.0;
pub const POND_BED_SEGMENTS: usize = 96;
/// Half-extent and subdivision density of the scrolling living water-skin mesh.
pub const WATER_SKIN_HALF_EXTENT: f32 = 18.0;
pub const WATER_SKIN_SEGMENTS: usize = 40;

/// Procedural mesh asset identifier understood by rendering backends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshKind {
    Die,
    PondBed,
    WaterSkin,
    StoneRing,
    Koi,
    Minnow,
    Turtle,
    Leviathan,
    Lantern,
    LilyPad,
    Kelp,
    Eelgrass,
    Hornwort,
    Cattail,
    WaterFern,
    RiverFan,
    SporePod,
    Duckweed,
    RiverBoulders,
    SunkenDriftwood,
    SteppedStones,
    GrottoArch,
    SunkenObelisk,
    SunkenGate,
    TideDial,
    Pellet,
    Bubble,
    MoteSpeck,
    MotePetal,
    MoteSpore,
}

impl MeshKind {
    /// Every catalog entry, in [`MeshKind::index`] order.
    pub const ALL: [Self; 30] = [
        Self::Die,
        Self::PondBed,
        Self::WaterSkin,
        Self::StoneRing,
        Self::Koi,
        Self::Minnow,
        Self::Turtle,
        Self::Leviathan,
        Self::Lantern,
        Self::LilyPad,
        Self::Kelp,
        Self::Eelgrass,
        Self::Hornwort,
        Self::Cattail,
        Self::WaterFern,
        Self::RiverFan,
        Self::SporePod,
        Self::Duckweed,
        Self::RiverBoulders,
        Self::SunkenDriftwood,
        Self::SteppedStones,
        Self::GrottoArch,
        Self::SunkenObelisk,
        Self::SunkenGate,
        Self::TideDial,
        Self::Pellet,
        Self::Bubble,
        Self::MoteSpeck,
        Self::MotePetal,
        Self::MoteSpore,
    ];

    /// Dense index of this entry into [`MeshKind::ALL`] (and any backend table built from it).
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Builds this entry's CPU mesh. Adding a variant fails to compile until it is built here,
    /// so a backend that uploads [`MeshKind::ALL`] can never miss an asset.
    #[must_use]
    pub fn build(self) -> CpuMesh {
        match self {
            Self::Die => build_die_mesh(),
            Self::PondBed => build_pond_bed_mesh(POND_BED_HALF_EXTENT, POND_BED_SEGMENTS),
            Self::WaterSkin => build_water_skin_mesh(WATER_SKIN_HALF_EXTENT, WATER_SKIN_SEGMENTS),
            Self::StoneRing => build_stone_ring_mesh(),
            Self::Koi => build_koi_mesh(),
            Self::Minnow => build_minnow_mesh(),
            Self::Turtle => build_turtle_mesh(),
            Self::Leviathan => build_leviathan_mesh(),
            Self::Lantern => build_lantern_mesh(),
            Self::LilyPad => build_lily_pad_mesh(),
            Self::Kelp => build_kelp_mesh(),
            Self::Eelgrass => build_eelgrass_mesh(),
            Self::Hornwort => build_hornwort_mesh(),
            Self::Cattail => build_cattail_mesh(),
            Self::WaterFern => build_water_fern_mesh(),
            Self::RiverFan => build_river_fan_mesh(),
            Self::SporePod => build_spore_pod_mesh(),
            Self::Duckweed => build_duckweed_mesh(),
            Self::RiverBoulders => build_river_boulders_mesh(),
            Self::SunkenDriftwood => build_sunken_driftwood_mesh(),
            Self::SteppedStones => build_stepped_stones_mesh(),
            Self::GrottoArch => build_grotto_arch_mesh(),
            Self::SunkenObelisk => build_sunken_obelisk_mesh(),
            Self::SunkenGate => build_sunken_gate_mesh(),
            Self::TideDial => build_tide_dial_mesh(),
            Self::Pellet => build_pellet_mesh(),
            Self::Bubble => build_bubble_mesh(),
            Self::MoteSpeck => build_mote_speck_mesh(),
            Self::MotePetal => build_mote_petal_mesh(),
            Self::MoteSpore => build_mote_spore_mesh(),
        }
    }
}
