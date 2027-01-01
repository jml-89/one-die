//! Backend-agnostic [`RenderFrame`] DTO and interpolating [`SceneExtractor`] (Sim -> Render ACL).
//!
//! Translates double-buffered [`one_die_sim::SimSnapshot`]s and [`one_die_sim::RenderAlpha`] into interpolated GPU-ready
//! draw lists, camera/light matrices, animation parameters, and packed portal/water descriptors
//! so rendering adapters (like `one-die-render-webgl`) never depend on `one-die-sim`.

mod extract;
mod frame;
#[cfg(test)]
mod tests;
mod transforms;

pub use extract::SceneExtractor;
pub use frame::{
    AnimKind, AnimParams, BasinRenderInfo, DeepDrifterFrame, DiePose, DrawInstance, InkRippleFrame,
    LanternLight, PondRippleFrame, PortalFieldsFrame, RelicSealFrame, RenderFrame, SurfaceDimple,
    TableWaveFrame, MAX_LANTERN_LIGHTS, MAX_SURFACE_DIMPLES, RENDER_MAX_POND_RIPPLES,
    RENDER_MAX_RIPPLES, RENDER_MAX_TABLE_WAVES,
};
