use glam::{Vec2, Vec3};

/// Half-extent of the unit die (full side length = 1.0).
pub const DIE_HALF_SIZE: f32 = 0.5;
/// Corner/edge rounding radius of the die.
pub const DIE_BEVEL_RADIUS: f32 = 0.115;
/// Offset of outer pips from face center in local coordinates.
pub const PIP_OFFSET: f32 = 0.215;
/// Radius of standard pips (faces 2..=6).
pub const PIP_RADIUS: f32 = 0.080;
/// Radius of the iconic vermilion ace pip (face 1).
pub const ACE_PIP_RADIUS: f32 = 0.112;
/// Depth of the sculpted hemispherical dimple for standard pips.
pub const PIP_DEPTH: f32 = 0.032;
/// Depth of the sculpted hemispherical dimple for the ace pip.
pub const ACE_PIP_DEPTH: f32 = 0.044;

/// Number of grid subdivisions per face edge.
const FACE_SUBDIVS: u32 = 32;

/// Interleaved vertex layout: position (3), normal (3), `local_pos` (3), `face_id` (1).
/// Total = 10 floats per vertex.
pub const VERTEX_STRIDE_FLOATS: usize = 10;

#[derive(Debug)]
pub struct DieMesh {
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
}

/// Standard right-handed die face descriptors.
/// Opposite faces sum to 7; 1-2-3 runs counter-clockwise around the (+X, +Y, +Z) vertex.
#[derive(Clone, Copy, Debug)]
pub struct FaceSpec {
    pub value: u8,
    pub normal: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

pub const FACES: [FaceSpec; 6] = [
    // +Y = 1 (vermilion ace)
    FaceSpec {
        value: 1,
        normal: Vec3::Y,
        right: Vec3::X,
        up: Vec3::NEG_Z,
    },
    // +Z = 2
    FaceSpec {
        value: 2,
        normal: Vec3::Z,
        right: Vec3::X,
        up: Vec3::Y,
    },
    // +X = 3
    FaceSpec {
        value: 3,
        normal: Vec3::X,
        right: Vec3::NEG_Z,
        up: Vec3::Y,
    },
    // -X = 4
    FaceSpec {
        value: 4,
        normal: Vec3::NEG_X,
        right: Vec3::Z,
        up: Vec3::Y,
    },
    // -Z = 5
    FaceSpec {
        value: 5,
        normal: Vec3::NEG_Z,
        right: Vec3::NEG_X,
        up: Vec3::Y,
    },
    // -Y = 6
    FaceSpec {
        value: 6,
        normal: Vec3::NEG_Y,
        right: Vec3::X,
        up: Vec3::Z,
    },
];

/// Returns local 2D pip coordinates (u, v) for face value 1..=6.
#[must_use]
pub const fn face_pips(value: u8) -> &'static [(f32, f32)] {
    const S: f32 = PIP_OFFSET;
    match value {
        1 => &[(0.0, 0.0)],
        2 => &[(-S, S), (S, -S)],
        3 => &[(-S, S), (0.0, 0.0), (S, -S)],
        4 => &[(-S, -S), (-S, S), (S, -S), (S, S)],
        5 => &[(-S, -S), (-S, S), (0.0, 0.0), (S, -S), (S, S)],
        6 => &[(-S, -S), (-S, 0.0), (-S, S), (S, -S), (S, 0.0), (S, S)],
        _ => &[],
    }
}

/// Evaluates the recessed pip depth (0.0 outside any pip, positive inside) on a given face.
fn pip_recess_depth(face_value: u8, uv: Vec2) -> f32 {
    let radius = if face_value == 1 {
        ACE_PIP_RADIUS
    } else {
        PIP_RADIUS
    };
    let max_depth = if face_value == 1 {
        ACE_PIP_DEPTH
    } else {
        PIP_DEPTH
    };

    let mut depth = 0.0_f32;
    for &(px, py) in face_pips(face_value) {
        let d = uv.distance(Vec2::new(px, py));
        if d < radius {
            let t = d / radius;
            // Smooth spherical-like bowl with zero slope at the rim to avoid faceted artifacts.
            let bowl = (1.0 - t * t).powf(1.35);
            depth = depth.max(max_depth * bowl);
        }
    }
    depth
}

/// Generates a watertight, smoothly beveled 3D rounded-cube die mesh with sculpted recessed pips.
#[must_use]
pub fn build_die_mesh() -> DieMesh {
    let inner = DIE_HALF_SIZE - DIE_BEVEL_RADIUS;
    let ring = FACE_SUBDIVS + 1;
    let verts_per_face = (ring * ring) as usize;
    let total_verts = verts_per_face * 6;

    let mut positions = Vec::with_capacity(total_verts);
    let mut normals = Vec::with_capacity(total_verts);
    let mut local_coords = Vec::with_capacity(total_verts);
    let mut face_ids = Vec::with_capacity(total_verts);
    let mut indices = Vec::with_capacity(6 * (FACE_SUBDIVS * FACE_SUBDIVS) as usize * 6);

    for (face_idx, face) in FACES.iter().enumerate() {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "face_idx is 0..6 and ring*ring is 1,089, always fitting in u32"
        )]
        let base_vertex = (face_idx as u32) * ring * ring;

        for iy in 0..=FACE_SUBDIVS {
            let ty = (iy as f32 / FACE_SUBDIVS as f32) * 2.0 - 1.0;
            let v = ty * DIE_HALF_SIZE;

            for ix in 0..=FACE_SUBDIVS {
                let tx = (ix as f32 / FACE_SUBDIVS as f32) * 2.0 - 1.0;
                let u = tx * DIE_HALF_SIZE;

                let raw = face.normal * DIE_HALF_SIZE + face.right * u + face.up * v;
                let clamped = raw.clamp(Vec3::splat(-inner), Vec3::splat(inner));
                let delta = raw - clamped;
                let base_normal = if delta.length_squared() > 1e-10 {
                    delta.normalize()
                } else {
                    face.normal
                };

                let mut pos = clamped + base_normal * DIE_BEVEL_RADIUS;

                // Carve recessed hemispherical pips on the flat face interior.
                let recess = pip_recess_depth(face.value, Vec2::new(u, v));
                if recess > 0.0 {
                    pos -= face.normal * recess;
                }

                positions.push(pos);
                normals.push(base_normal);
                local_coords.push(pos);
                face_ids.push(f32::from(face.value));
            }
        }

        // Emit counter-clockwise triangles for outward-facing winding.
        for iy in 0..FACE_SUBDIVS {
            for ix in 0..FACE_SUBDIVS {
                let i0 = base_vertex + iy * ring + ix;
                let i1 = i0 + 1;
                let i2 = i0 + ring;
                let i3 = i2 + 1;

                // Check face orientation: right x up should align with normal.
                let flip = face.right.cross(face.up).dot(face.normal) < 0.0;
                if flip {
                    indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
                } else {
                    indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
                }
            }
        }
    }

    // Recompute smooth vertex normals for vertices inside sculpted pip bowls while preserving
    // analytic rounded-box normals on the bevels and flat exterior.
    let mut accum_normals = vec![Vec3::ZERO; total_verts];
    for tri in indices.as_chunks::<3>().0 {
        let a = tri[0] as usize;
        let b = tri[1] as usize;
        let c = tri[2] as usize;
        let e1 = positions[b] - positions[a];
        let e2 = positions[c] - positions[a];
        let fnrm = e1.cross(e2);
        accum_normals[a] += fnrm;
        accum_normals[b] += fnrm;
        accum_normals[c] += fnrm;
    }

    for i in 0..total_verts {
        let p = positions[i];
        // Blend into mesh-computed normal whenever vertex is recessed inside a pip dimple.
        let max_axis = p.abs().max_element();
        if max_axis < DIE_HALF_SIZE - 1e-4 && p.abs().min_element() < inner {
            let n = accum_normals[i];
            if n.length_squared() > 1e-10 {
                normals[i] = n.normalize();
            }
        }
    }

    let mut vertices = Vec::with_capacity(total_verts * VERTEX_STRIDE_FLOATS);
    for i in 0..total_verts {
        let p = positions[i];
        let n = normals[i];
        let l = local_coords[i];
        vertices.extend_from_slice(&[p.x, p.y, p.z, n.x, n.y, n.z, l.x, l.y, l.z, face_ids[i]]);
    }

    DieMesh { vertices, indices }
}

/// Builds a large paper tabletop quad centered at the origin on y = 0.
/// Layout matches `VERTEX_STRIDE_FLOATS` (pos, normal, `local_pos`, `face_id` = 0.0 for paper).
#[must_use]
pub fn build_table_mesh(half_extent: f32) -> DieMesh {
    let e = half_extent;
    let corners = [
        Vec3::new(-e, 0.0, -e),
        Vec3::new(-e, 0.0, e),
        Vec3::new(e, 0.0, e),
        Vec3::new(e, 0.0, -e),
    ];

    let mut vertices = Vec::with_capacity(4 * VERTEX_STRIDE_FLOATS);
    for c in corners {
        vertices.extend_from_slice(&[c.x, c.y, c.z, 0.0, 1.0, 0.0, c.x, c.y, c.z, 0.0]);
    }
    let indices = vec![0, 1, 2, 0, 2, 3];
    DieMesh { vertices, indices }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_faces_sum_to_seven() {
        for a in &FACES {
            let opp = FACES
                .iter()
                .find(|b| b.normal.dot(a.normal) < -0.99)
                .expect("every face must have an opposite face");
            assert_eq!(a.value + opp.value, 7);
        }
    }

    #[test]
    fn die_mesh_has_valid_bounds_and_normals() {
        let mesh = build_die_mesh();
        assert!(
            !mesh.vertices.is_empty(),
            "die mesh should contain vertices"
        );
        assert_eq!(mesh.vertices.len() % VERTEX_STRIDE_FLOATS, 0);
        assert_eq!(mesh.indices.len() % 3, 0);

        let vert_count = mesh.vertices.len() / VERTEX_STRIDE_FLOATS;
        for &idx in &mesh.indices {
            assert!((idx as usize) < vert_count);
        }

        for chunk in mesh.vertices.as_chunks::<VERTEX_STRIDE_FLOATS>().0 {
            let p = Vec3::new(chunk[0], chunk[1], chunk[2]);
            let n = Vec3::new(chunk[3], chunk[4], chunk[5]);
            assert!(p.x.abs() <= DIE_HALF_SIZE + 1e-4);
            assert!(p.y.abs() <= DIE_HALF_SIZE + 1e-4);
            assert!(p.z.abs() <= DIE_HALF_SIZE + 1e-4);
            assert!((n.length() - 1.0).abs() < 1e-3);
        }
    }
}
