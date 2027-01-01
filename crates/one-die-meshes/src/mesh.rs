//! The backend-agnostic CPU mesh buffer every builder produces.

/// Interleaved vertex layout: position (3), normal (3), `local_pos` (3), `face_id` (1).
/// Total = 10 floats per vertex.
pub const VERTEX_STRIDE_FLOATS: usize = 10;

/// Backend-agnostic indexed triangle mesh buffer ready for GPU upload.
#[derive(Debug)]
pub struct CpuMesh {
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
}
