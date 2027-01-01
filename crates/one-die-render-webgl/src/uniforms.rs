//! Cached uniform locations for the three render passes.

use web_sys::WebGlUniformLocation;

pub(crate) struct ShadowUniforms {
    pub(crate) light_vp: Option<WebGlUniformLocation>,
    pub(crate) model: Option<WebGlUniformLocation>,
    pub(crate) anim_params: Option<WebGlUniformLocation>,
}

pub(crate) struct SceneUniforms {
    pub(crate) view_proj: Option<WebGlUniformLocation>,
    pub(crate) view: Option<WebGlUniformLocation>,
    pub(crate) model: Option<WebGlUniformLocation>,
    pub(crate) light_vp: Option<WebGlUniformLocation>,
    pub(crate) anim_params: Option<WebGlUniformLocation>,
    pub(crate) basin_info: Option<WebGlUniformLocation>,
    pub(crate) bed_field: Option<WebGlUniformLocation>,
    pub(crate) skin_field: Option<WebGlUniformLocation>,
    pub(crate) field_texel: Option<WebGlUniformLocation>,
    pub(crate) tap_wave_speed: Option<WebGlUniformLocation>,
    pub(crate) water_fx: Option<WebGlUniformLocation>,
    pub(crate) portal_clarity: Option<WebGlUniformLocation>,
    pub(crate) portal_hearth: Option<WebGlUniformLocation>,
    pub(crate) portal_current: Option<WebGlUniformLocation>,
    pub(crate) drifter_a: Option<WebGlUniformLocation>,
    pub(crate) drifter_b: Option<WebGlUniformLocation>,
    pub(crate) relic_seal_a: Option<WebGlUniformLocation>,
    pub(crate) relic_seal_b: Option<WebGlUniformLocation>,
    pub(crate) surface_dimples: Option<WebGlUniformLocation>,
    pub(crate) lantern_lights: Option<WebGlUniformLocation>,
    pub(crate) shadow_map: Option<WebGlUniformLocation>,
    pub(crate) light_dir: Option<WebGlUniformLocation>,
    pub(crate) camera_pos: Option<WebGlUniformLocation>,
    pub(crate) die_pos: Option<WebGlUniformLocation>,
    pub(crate) time: Option<WebGlUniformLocation>,
    pub(crate) settle_pulse: Option<WebGlUniformLocation>,
    pub(crate) settle_face: Option<WebGlUniformLocation>,
    pub(crate) prop_fx: Option<WebGlUniformLocation>,
    pub(crate) ripples: Option<WebGlUniformLocation>,
    pub(crate) tap_waves: Option<WebGlUniformLocation>,
    pub(crate) pond_ripple_count: Option<WebGlUniformLocation>,
    pub(crate) pond_ripples_a: Option<WebGlUniformLocation>,
    pub(crate) pond_ripples_b: Option<WebGlUniformLocation>,
}

pub(crate) struct RisoUniforms {
    pub(crate) scene_inks: Option<WebGlUniformLocation>,
    pub(crate) scene_normal_depth: Option<WebGlUniformLocation>,
    pub(crate) resolution: Option<WebGlUniformLocation>,
    pub(crate) time: Option<WebGlUniformLocation>,
    pub(crate) impact_jolt: Option<WebGlUniformLocation>,
}
