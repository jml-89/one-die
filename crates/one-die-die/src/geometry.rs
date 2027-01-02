//! Canonical die geometry: the one statement of the die's size and face layout, read by its
//! own face detection and, through the simulation façade, by picking and mesh authoring.

use glam::Vec3;

/// Half-extent of the unit die (full side length = 1.0).
pub const DIE_HALF_SIZE: f32 = 0.5;
/// Corner/edge rounding radius of the die.
pub const DIE_BEVEL_RADIUS: f32 = 0.115;

/// Standard right-handed die face descriptors.
/// Opposite faces sum to 7; 1-2-3 runs counter-clockwise around the `(+X, +Y, +Z)` vertex.
#[derive(Clone, Copy, Debug)]
pub struct FaceSpec {
    pub value: u8,
    pub normal: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// Canonical 6-face orientation table shared by rigid-body face detection and mesh builders.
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
