//! Procedural CPU mesh authoring for `one-die`.
//!
//! Backends draw from the [`MeshKind`] catalog: iterate [`MeshKind::ALL`], call
//! [`MeshKind::build`], and index uploaded buffers by [`MeshKind::index`]. Individual builders
//! stay private so adding an asset is a one-crate change that no backend can forget.
//!
//! This crate knows nothing about the simulation beyond the canonical die geometry in
//! `one-die-kernel`.

mod builder;
mod catalog;
mod creatures;
mod die;
mod flora;
mod materials;
mod mesh;
mod particles;
mod props;
mod relics;
mod terrain;
#[cfg(test)]
mod tests;

pub use catalog::{
    MeshKind, POND_BED_HALF_EXTENT, POND_BED_SEGMENTS, WATER_SKIN_HALF_EXTENT, WATER_SKIN_SEGMENTS,
};
pub use die::{
    build_table_mesh, face_pips, ACE_PIP_DEPTH, ACE_PIP_RADIUS, PIP_DEPTH, PIP_OFFSET, PIP_RADIUS,
};
pub use materials::{
    MAT_CHARCOAL, MAT_COBALT, MAT_GLASS, MAT_LUMINOUS, MAT_RELIC_CORE, MAT_STOCK, MAT_VERMILION,
};
pub use mesh::{CpuMesh, VERTEX_STRIDE_FLOATS};
pub use terrain::build_glass_mesh;
