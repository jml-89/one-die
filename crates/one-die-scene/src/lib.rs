//! Backend-agnostic [`RenderFrame`] DTO and interpolating [`SceneExtractor`] (Sim -> Render ACL).
//!
//! The shape of the pond reaches a backend as sampled [`FieldFrame`]s, never as formulas: no
//! rendering adapter re-derives terrain math that `one-die-terrain` already owns.
//!
//! Translates double-buffered [`one_die_sim::SimSnapshot`]s and [`one_die_sim::RenderAlpha`] into interpolated GPU-ready
//! draw lists, camera/light matrices, animation parameters, and packed portal/water descriptors
//! so rendering adapters (like `one-die-render-webgl`) never depend on `one-die-sim`.

mod extract;
mod fields;
mod frame;
#[cfg(test)]
mod tests;
mod transforms;

pub use extract::SceneExtractor;
pub use fields::{
    FieldFrame, FieldGrid, FieldPatch, BED_FIELD_CHANNELS, BED_FIELD_RESOLUTION,
    BED_FIELD_TEXEL_SIZE, SKIN_FIELD_CHANNELS, SKIN_FIELD_RESOLUTION, SKIN_FIELD_TEXEL_SIZE,
};
pub use frame::{
    AnimKind, AnimParams, BasinRenderInfo, DeepDrifterFrame, DiePose, DrawInstance, InkRippleFrame,
    LanternLight, PondRippleFrame, PortalFieldsFrame, RelicSealFrame, RenderFrame, SurfaceDimple,
    TapWaveFrame, MAX_LANTERN_LIGHTS, MAX_SURFACE_DIMPLES, RENDER_MAX_POND_RIPPLES,
    RENDER_MAX_RIPPLES, RENDER_MAX_TAP_WAVES,
};
