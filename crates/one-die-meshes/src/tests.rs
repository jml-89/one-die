//! Mesh validity and catalog tests.

use glam::Vec3;

use crate::catalog::MeshKind;
use crate::die::build_table_mesh;
use crate::materials::MAT_GLASS;
use crate::mesh::{CpuMesh, VERTEX_STRIDE_FLOATS};
use crate::terrain::build_glass_mesh;

fn assert_well_formed(name: &str, mesh: &CpuMesh) {
    assert!(!mesh.vertices.is_empty(), "{name} has no vertices");
    assert_eq!(mesh.vertices.len() % VERTEX_STRIDE_FLOATS, 0);
    assert!(!mesh.indices.is_empty(), "{name} has no indices");
    assert_eq!(mesh.indices.len() % 3, 0);

    let vert_count = mesh.vertices.len() / VERTEX_STRIDE_FLOATS;
    for &idx in &mesh.indices {
        assert!((idx as usize) < vert_count, "{name} index out of bounds");
    }
    assert!(
        mesh.vertices.iter().all(|v| v.is_finite()),
        "{name} has a non-finite vertex attribute"
    );
}

/// Pond meshes additionally carry unit normals and a material id the scene shader decodes.
fn assert_valid_pond_mesh(name: &str, mesh: &CpuMesh, allow_glass: bool) {
    assert_well_formed(name, mesh);
    for chunk in mesh.vertices.as_chunks::<VERTEX_STRIDE_FLOATS>().0 {
        let n = Vec3::new(chunk[3], chunk[4], chunk[5]);
        assert!(
            (n.length() - 1.0).abs() < 1e-3,
            "{name} normal not unit length: {}",
            n.length()
        );
        let mat = chunk[9];
        let valid = (9.5..=15.5).contains(&mat)
            || (allow_glass && ((mat - MAT_GLASS).abs() < 0.1 || mat.abs() < 0.1));
        assert!(valid, "{name} material id out of valid range: {mat}");
    }
}

#[test]
fn catalog_indices_are_dense_and_match_all_order() {
    for (position, kind) in MeshKind::ALL.iter().enumerate() {
        assert_eq!(kind.index(), position, "{kind:?} is out of order in ALL");
    }
}

#[test]
fn every_catalog_mesh_is_valid() {
    for kind in MeshKind::ALL {
        let name = format!("{kind:?}");
        let mesh = kind.build();
        match kind {
            MeshKind::Die => assert_well_formed(&name, &mesh),
            MeshKind::PondBed | MeshKind::WaterSkin => assert_valid_pond_mesh(&name, &mesh, true),
            _ => assert_valid_pond_mesh(&name, &mesh, false),
        }
    }
}

#[test]
fn uncatalogued_plane_meshes_are_valid() {
    assert_valid_pond_mesh("glass", &build_glass_mesh(34.0), true);
    assert_well_formed("table", &build_table_mesh(12.0));
}
