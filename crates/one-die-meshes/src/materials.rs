//! Material identifiers baked into mesh vertices and decoded by shaders.

/// Material IDs stored in `a_face_id` for 3D underwater pond meshes (distinct from pond bed 0.0,
/// die 1..6, and glass pane 20.0).
pub const MAT_STOCK: f32 = 10.0;
pub const MAT_VERMILION: f32 = 11.0;
pub const MAT_COBALT: f32 = 12.0;
pub const MAT_CHARCOAL: f32 = 13.0;
/// Material ID for self-luminous deep-water bio-lantern accents that glow warmly through murky depth.
pub const MAT_LUMINOUS: f32 = 14.0;
/// Material ID for Sunken Relic cores that rest as dark stone when dormant and ignite when awakened.
pub const MAT_RELIC_CORE: f32 = 15.0;
/// Material ID for the translucent glass pane resting at `y ≈ 0` above the pond.
pub const MAT_GLASS: f32 = 20.0;
