//! WebGL2 3-pass living risograph rendering adapter for `one-die`.
//!
//! Enforces the Sim <-> Render ACL at the Cargo dependency level: this crate executes
//! `one-die-scene` frames over `one-die-meshes` assets and can never see `one-die-sim`.

mod fields;
mod gl_util;
mod uniforms;

use std::fmt;

use js_sys::Array;
use one_die_meshes::MeshKind;
use one_die_scene::{
    AnimKind, RenderFrame, BED_FIELD_CHANNELS, BED_FIELD_RESOLUTION, MAX_LANTERN_LIGHTS,
    MAX_SURFACE_DIMPLES, RENDER_MAX_POND_RIPPLES, RENDER_MAX_RIPPLES, RENDER_MAX_TAP_WAVES,
    SKIN_FIELD_CHANNELS, SKIN_FIELD_RESOLUTION,
};
use wasm_bindgen::JsValue;

use crate::fields::FieldTexture;
use crate::gl_util::{link_program, upload_mesh, MeshGpu};
use crate::uniforms::{RisoUniforms, SceneUniforms, ShadowUniforms};
use web_sys::{
    WebGl2RenderingContext as GL, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer, WebGlTexture,
    WebGlVertexArrayObject,
};

const SHADOW_MAP_SIZE: i32 = 1024;

const SHADOW_VERT: &str = include_str!("shaders/shadow.vert.glsl");
const SHADOW_FRAG: &str = include_str!("shaders/shadow.frag.glsl");
const SCENE_VERT: &str = include_str!("shaders/scene.vert.glsl");
const SCENE_FRAG: &str = include_str!("shaders/scene.frag.glsl");
const RISO_VERT: &str = include_str!("shaders/risograph.vert.glsl");
const RISO_FRAG: &str = include_str!("shaders/risograph.frag.glsl");

/// 3-pass WebGL2 Risograph renderer (shadow depth pass, MRT scene pass, risograph print composite).
pub struct RisographRenderer {
    gl: GL,
    width: i32,
    height: i32,

    shadow_program: WebGlProgram,
    shadow_uniforms: ShadowUniforms,
    shadow_fbo: WebGlFramebuffer,
    shadow_depth_tex: WebGlTexture,

    scene_program: WebGlProgram,
    scene_uniforms: SceneUniforms,
    scene_fbo: WebGlFramebuffer,
    scene_inks_tex: WebGlTexture,
    scene_normal_depth_tex: WebGlTexture,
    scene_depth_rb: WebGlRenderbuffer,
    /// The pond bed's shape and biome climate, as sampled by the scene.
    bed_field: FieldTexture,
    /// The water-skin's height this frame, as sampled by the scene.
    skin_field: FieldTexture,

    riso_program: WebGlProgram,
    riso_uniforms: RisoUniforms,
    fullscreen_vao: WebGlVertexArrayObject,

    /// GPU buffers for every catalog mesh, indexed by [`MeshKind::index`].
    meshes: Vec<MeshGpu>,
}

/// Texture units of the terrain fields during the scene pass (unit 0 is the shadow map).
const BED_FIELD_UNIT: u32 = 1;
const SKIN_FIELD_UNIT: u32 = 2;

impl fmt::Debug for RisographRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RisographRenderer")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl RisographRenderer {
    /// Initializes shaders, framebuffers, and procedural GPU mesh buffers for the given WebGL2 context.
    ///
    /// # Errors
    ///
    /// Returns an error message if shader compilation/linking, framebuffer creation, texture
    /// allocation, or GPU buffer upload fails.
    #[expect(
        clippy::too_many_lines,
        reason = "WebGL2 pipeline, FBO, and procedural mesh initialization"
    )]
    pub fn new(gl: GL, width: i32, height: i32) -> Result<Self, String> {
        let width = width.max(1);
        let height = height.max(1);

        let shadow_program = link_program(&gl, SHADOW_VERT, SHADOW_FRAG)?;
        let scene_program = link_program(&gl, SCENE_VERT, SCENE_FRAG)?;
        let riso_program = link_program(&gl, RISO_VERT, RISO_FRAG)?;

        let shadow_uniforms = ShadowUniforms {
            light_vp: gl.get_uniform_location(&shadow_program, "u_light_vp"),
            model: gl.get_uniform_location(&shadow_program, "u_model"),
            anim_params: gl.get_uniform_location(&shadow_program, "u_anim_params"),
        };

        let scene_uniforms = SceneUniforms {
            view_proj: gl.get_uniform_location(&scene_program, "u_view_proj"),
            view: gl.get_uniform_location(&scene_program, "u_view"),
            model: gl.get_uniform_location(&scene_program, "u_model"),
            light_vp: gl.get_uniform_location(&scene_program, "u_light_vp"),
            anim_params: gl.get_uniform_location(&scene_program, "u_anim_params"),
            basin_info: gl.get_uniform_location(&scene_program, "u_basin_info"),
            bed_field: gl.get_uniform_location(&scene_program, "u_bed_field"),
            skin_field: gl.get_uniform_location(&scene_program, "u_skin_field"),
            field_texel: gl.get_uniform_location(&scene_program, "u_field_texel"),
            tap_wave_speed: gl.get_uniform_location(&scene_program, "u_tap_wave_speed"),
            water_fx: gl.get_uniform_location(&scene_program, "u_water_fx"),
            portal_clarity: gl.get_uniform_location(&scene_program, "u_portal_clarity"),
            portal_hearth: gl.get_uniform_location(&scene_program, "u_portal_hearth"),
            portal_current: gl.get_uniform_location(&scene_program, "u_portal_current"),
            drifter_a: gl.get_uniform_location(&scene_program, "u_drifter_a"),
            drifter_b: gl.get_uniform_location(&scene_program, "u_drifter_b"),
            relic_seal_a: gl.get_uniform_location(&scene_program, "u_relic_seal_a"),
            relic_seal_b: gl.get_uniform_location(&scene_program, "u_relic_seal_b"),
            surface_dimples: gl.get_uniform_location(&scene_program, "u_surface_dimples[0]"),
            lantern_lights: gl.get_uniform_location(&scene_program, "u_lantern_lights[0]"),
            shadow_map: gl.get_uniform_location(&scene_program, "u_shadow_map"),
            light_dir: gl.get_uniform_location(&scene_program, "u_light_dir"),
            camera_pos: gl.get_uniform_location(&scene_program, "u_camera_pos"),
            die_pos: gl.get_uniform_location(&scene_program, "u_die_pos"),
            time: gl.get_uniform_location(&scene_program, "u_time"),
            settle_pulse: gl.get_uniform_location(&scene_program, "u_settle_pulse"),
            settle_face: gl.get_uniform_location(&scene_program, "u_settle_face"),
            prop_fx: gl.get_uniform_location(&scene_program, "u_prop_fx"),
            ripples: gl.get_uniform_location(&scene_program, "u_ripples[0]"),
            tap_waves: gl.get_uniform_location(&scene_program, "u_tap_waves[0]"),
            pond_ripple_count: gl.get_uniform_location(&scene_program, "u_pond_ripple_count"),
            pond_ripples_a: gl.get_uniform_location(&scene_program, "u_pond_ripples_a[0]"),
            pond_ripples_b: gl.get_uniform_location(&scene_program, "u_pond_ripples_b[0]"),
        };

        let riso_uniforms = RisoUniforms {
            scene_inks: gl.get_uniform_location(&riso_program, "u_scene_inks"),
            scene_normal_depth: gl.get_uniform_location(&riso_program, "u_scene_normal_depth"),
            resolution: gl.get_uniform_location(&riso_program, "u_resolution"),
            time: gl.get_uniform_location(&riso_program, "u_time"),
            impact_jolt: gl.get_uniform_location(&riso_program, "u_impact_jolt"),
        };

        let shadow_fbo = gl
            .create_framebuffer()
            .ok_or("failed to create shadow FBO")?;
        let shadow_depth_tex = gl
            .create_texture()
            .ok_or("failed to create shadow depth texture")?;
        gl.bind_texture(GL::TEXTURE_2D, Some(&shadow_depth_tex));
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            GL::TEXTURE_2D,
            0,
            GL::DEPTH_COMPONENT24.cast_signed(),
            SHADOW_MAP_SIZE,
            SHADOW_MAP_SIZE,
            0,
            GL::DEPTH_COMPONENT,
            GL::UNSIGNED_INT,
            None,
        )
        .map_err(|e| format!("shadow texture alloc failed: {e:?}"))?;
        gl.tex_parameteri(
            GL::TEXTURE_2D,
            GL::TEXTURE_MIN_FILTER,
            GL::NEAREST.cast_signed(),
        );
        gl.tex_parameteri(
            GL::TEXTURE_2D,
            GL::TEXTURE_MAG_FILTER,
            GL::NEAREST.cast_signed(),
        );
        gl.tex_parameteri(
            GL::TEXTURE_2D,
            GL::TEXTURE_WRAP_S,
            GL::CLAMP_TO_EDGE.cast_signed(),
        );
        gl.tex_parameteri(
            GL::TEXTURE_2D,
            GL::TEXTURE_WRAP_T,
            GL::CLAMP_TO_EDGE.cast_signed(),
        );

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&shadow_fbo));
        gl.framebuffer_texture_2d(
            GL::FRAMEBUFFER,
            GL::DEPTH_ATTACHMENT,
            GL::TEXTURE_2D,
            Some(&shadow_depth_tex),
            0,
        );
        gl.draw_buffers(&Array::of1(&JsValue::from(GL::NONE)));
        gl.read_buffer(GL::NONE);

        let scene_fbo = gl
            .create_framebuffer()
            .ok_or("failed to create scene FBO")?;
        let scene_inks_tex = gl.create_texture().ok_or("failed to create inks texture")?;
        let scene_normal_depth_tex = gl
            .create_texture()
            .ok_or("failed to create normal/depth texture")?;
        let scene_depth_rb = gl
            .create_renderbuffer()
            .ok_or("failed to create scene depth renderbuffer")?;

        let fullscreen_vao = gl
            .create_vertex_array()
            .ok_or("failed to create fullscreen VAO")?;

        let meshes = MeshKind::ALL
            .iter()
            .map(|kind| upload_mesh(&gl, &kind.build()))
            .collect::<Result<Vec<_>, _>>()?;

        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.bind_texture(GL::TEXTURE_2D, None);

        let bed_field = FieldTexture::new(&gl, BED_FIELD_RESOLUTION, BED_FIELD_CHANNELS)?;
        let skin_field = FieldTexture::new(&gl, SKIN_FIELD_RESOLUTION, SKIN_FIELD_CHANNELS)?;

        let renderer = Self {
            gl,
            width,
            height,
            shadow_program,
            shadow_uniforms,
            shadow_fbo,
            shadow_depth_tex,
            scene_program,
            scene_uniforms,
            scene_fbo,
            scene_inks_tex,
            scene_normal_depth_tex,
            scene_depth_rb,
            bed_field,
            skin_field,
            riso_program,
            riso_uniforms,
            fullscreen_vao,
            meshes,
        };

        renderer.allocate_scene_targets(width, height)?;
        Ok(renderer)
    }

    /// Resizes offscreen MRT render targets to match the canvas pixel dimensions.
    ///
    /// # Errors
    ///
    /// Returns an error string if texture reallocation or framebuffer completeness fails.
    pub fn resize(&mut self, width: i32, height: i32) -> Result<(), String> {
        let width = width.max(1);
        let height = height.max(1);
        if width == self.width && height == self.height {
            return Ok(());
        }
        self.width = width;
        self.height = height;
        self.allocate_scene_targets(width, height)
    }

    fn allocate_scene_targets(&self, width: i32, height: i32) -> Result<(), String> {
        let gl = &self.gl;
        for tex in [&self.scene_inks_tex, &self.scene_normal_depth_tex] {
            gl.bind_texture(GL::TEXTURE_2D, Some(tex));
            gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                GL::TEXTURE_2D,
                0,
                GL::RGBA8.cast_signed(),
                width,
                height,
                0,
                GL::RGBA,
                GL::UNSIGNED_BYTE,
                None,
            )
            .map_err(|e| format!("scene attachment alloc failed: {e:?}"))?;
            gl.tex_parameteri(
                GL::TEXTURE_2D,
                GL::TEXTURE_MIN_FILTER,
                GL::LINEAR.cast_signed(),
            );
            gl.tex_parameteri(
                GL::TEXTURE_2D,
                GL::TEXTURE_MAG_FILTER,
                GL::LINEAR.cast_signed(),
            );
            gl.tex_parameteri(
                GL::TEXTURE_2D,
                GL::TEXTURE_WRAP_S,
                GL::CLAMP_TO_EDGE.cast_signed(),
            );
            gl.tex_parameteri(
                GL::TEXTURE_2D,
                GL::TEXTURE_WRAP_T,
                GL::CLAMP_TO_EDGE.cast_signed(),
            );
        }

        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&self.scene_depth_rb));
        gl.renderbuffer_storage(GL::RENDERBUFFER, GL::DEPTH_COMPONENT24, width, height);

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.scene_fbo));
        gl.framebuffer_texture_2d(
            GL::FRAMEBUFFER,
            GL::COLOR_ATTACHMENT0,
            GL::TEXTURE_2D,
            Some(&self.scene_inks_tex),
            0,
        );
        gl.framebuffer_texture_2d(
            GL::FRAMEBUFFER,
            GL::COLOR_ATTACHMENT1,
            GL::TEXTURE_2D,
            Some(&self.scene_normal_depth_tex),
            0,
        );
        gl.framebuffer_renderbuffer(
            GL::FRAMEBUFFER,
            GL::DEPTH_ATTACHMENT,
            GL::RENDERBUFFER,
            Some(&self.scene_depth_rb),
        );

        let bufs = Array::of2(
            &JsValue::from(GL::COLOR_ATTACHMENT0),
            &JsValue::from(GL::COLOR_ATTACHMENT1),
        );
        gl.draw_buffers(&bufs);

        let status = gl.check_framebuffer_status(GL::FRAMEBUFFER);
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.bind_texture(GL::TEXTURE_2D, None);
        gl.bind_renderbuffer(GL::RENDERBUFFER, None);

        if status != GL::FRAMEBUFFER_COMPLETE {
            return Err(format!("scene framebuffer incomplete: 0x{status:x}"));
        }
        Ok(())
    }

    fn mesh_gpu(&self, kind: MeshKind) -> &MeshGpu {
        &self.meshes[kind.index()]
    }

    /// Executes the 3-pass risograph render pipeline from a backend-agnostic [`RenderFrame`].
    ///
    /// Frames must be rendered in the order the scene produced them: each carries only the
    /// terrain field samples that changed since the one before.
    ///
    /// # Errors
    ///
    /// Returns an error message if the frame's terrain fields cannot be uploaded.
    pub fn render(&self, frame: &RenderFrame) -> Result<(), String> {
        self.render_shadow_pass(frame);
        self.upload_fields(frame)?;
        self.render_scene_pass(frame);
        self.render_risograph_composite(frame);
        Ok(())
    }

    /// Brings both terrain field textures up to date and leaves them bound for the scene pass.
    fn upload_fields(&self, frame: &RenderFrame) -> Result<(), String> {
        self.bed_field
            .update(&self.gl, BED_FIELD_UNIT, &frame.bed_field)?;
        self.skin_field
            .update(&self.gl, SKIN_FIELD_UNIT, &frame.skin_field)
    }

    fn render_shadow_pass(&self, frame: &RenderFrame) {
        let gl = &self.gl;
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.shadow_fbo));
        gl.viewport(0, 0, SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
        gl.disable(GL::BLEND);
        gl.enable(GL::DEPTH_TEST);
        gl.depth_mask(true);
        gl.enable(GL::CULL_FACE);
        gl.cull_face(GL::FRONT);
        gl.clear(GL::DEPTH_BUFFER_BIT);

        gl.use_program(Some(&self.shadow_program));
        gl.uniform_matrix4fv_with_f32_array(
            self.shadow_uniforms.light_vp.as_ref(),
            false,
            &frame.light_vp.to_cols_array(),
        );

        for inst in &frame.shadow_casters {
            let anim = inst.anim.to_shader_vec4();
            gl.uniform4f(
                self.shadow_uniforms.anim_params.as_ref(),
                anim[0],
                anim[1],
                anim[2],
                anim[3],
            );
            gl.uniform_matrix4fv_with_f32_array(
                self.shadow_uniforms.model.as_ref(),
                false,
                &inst.model.to_cols_array(),
            );
            let mesh = self.mesh_gpu(inst.mesh);
            gl.bind_vertex_array(Some(&mesh.vao));
            gl.draw_elements_with_i32(GL::TRIANGLES, mesh.index_count, GL::UNSIGNED_INT, 0);
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "MRT scene uniform uploads and ordered underwater / die / water-skin draw sequence"
    )]
    fn render_scene_pass(&self, frame: &RenderFrame) {
        let gl = &self.gl;
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.scene_fbo));
        let both_bufs = Array::of2(
            &JsValue::from(GL::COLOR_ATTACHMENT0),
            &JsValue::from(GL::COLOR_ATTACHMENT1),
        );
        gl.draw_buffers(&both_bufs);
        gl.viewport(0, 0, self.width, self.height);
        gl.cull_face(GL::BACK);
        gl.enable(GL::DEPTH_TEST);
        gl.depth_mask(true);
        gl.disable(GL::BLEND);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear(GL::COLOR_BUFFER_BIT | GL::DEPTH_BUFFER_BIT);

        gl.use_program(Some(&self.scene_program));
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.view_proj.as_ref(),
            false,
            &frame.view_proj.to_cols_array(),
        );
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.view.as_ref(),
            false,
            &frame.view.to_cols_array(),
        );
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.light_vp.as_ref(),
            false,
            &frame.light_vp.to_cols_array(),
        );
        gl.uniform3f(
            self.scene_uniforms.light_dir.as_ref(),
            frame.light_dir.x,
            frame.light_dir.y,
            frame.light_dir.z,
        );
        gl.uniform3f(
            self.scene_uniforms.camera_pos.as_ref(),
            frame.camera_pos.x,
            frame.camera_pos.y,
            frame.camera_pos.z,
        );
        gl.uniform3f(
            self.scene_uniforms.die_pos.as_ref(),
            frame.die_pos.x,
            frame.die_pos.y,
            frame.die_pos.z,
        );
        gl.uniform1f(self.scene_uniforms.time.as_ref(), frame.sim_time_sec);
        gl.uniform1f(
            self.scene_uniforms.settle_pulse.as_ref(),
            frame.settle_pulse,
        );
        gl.uniform1f(
            self.scene_uniforms.settle_face.as_ref(),
            f32::from(frame.settle_face),
        );
        gl.uniform4f(
            self.scene_uniforms.basin_info.as_ref(),
            frame.basin.center_xz.x,
            frame.basin.center_xz.y,
            frame.basin.eye_radius,
            frame.basin.spin,
        );
        gl.uniform4f(
            self.scene_uniforms.water_fx.as_ref(),
            frame.calmness,
            frame.basin_eye_charge,
            frame.basin_awakening_pulse,
            frame.sim_time_sec,
        );
        gl.uniform4f(
            self.scene_uniforms.portal_clarity.as_ref(),
            frame.portal.clarity[0],
            frame.portal.clarity[1],
            frame.portal.clarity[2],
            frame.portal.clarity[3],
        );
        gl.uniform4f(
            self.scene_uniforms.portal_hearth.as_ref(),
            frame.portal.hearth[0],
            frame.portal.hearth[1],
            frame.portal.hearth[2],
            frame.portal.hearth[3],
        );
        gl.uniform4f(
            self.scene_uniforms.portal_current.as_ref(),
            frame.portal.current[0],
            frame.portal.current[1],
            frame.portal.current[2],
            frame.portal.current[3],
        );
        gl.uniform4f(
            self.scene_uniforms.drifter_a.as_ref(),
            frame.drifter.pos_xz.x,
            frame.drifter.pos_xz.y,
            frame.drifter.heading,
            frame.drifter.phase,
        );
        let awake_norm = (f32::from(frame.awakened_relic_count) / 4.0).clamp(0.0, 1.0);
        gl.uniform4f(
            self.scene_uniforms.drifter_b.as_ref(),
            frame.drifter.presence,
            frame.drifter.reveal,
            frame.mystery_resonance,
            awake_norm,
        );
        gl.uniform4f(
            self.scene_uniforms.relic_seal_a.as_ref(),
            frame.relic_seal.pos_xz.x,
            frame.relic_seal.pos_xz.y,
            f32::from(frame.relic_seal.attuned_face),
            frame.relic_seal.awake_glow,
        );
        gl.uniform4f(
            self.scene_uniforms.relic_seal_b.as_ref(),
            frame.relic_seal.ley_target_xz.x,
            frame.relic_seal.ley_target_xz.y,
            frame.relic_seal.reveal,
            frame.relic_seal.pulse,
        );

        let mut dimples_flat = [0.0_f32; MAX_SURFACE_DIMPLES * 4];
        for (i, d) in frame.surface_dimples.iter().enumerate() {
            let v = d.to_shader_vec4();
            let base = i * 4;
            dimples_flat[base..base + 4].copy_from_slice(&v);
        }
        gl.uniform4fv_with_f32_array(self.scene_uniforms.surface_dimples.as_ref(), &dimples_flat);

        let mut lanterns_flat = [0.0_f32; MAX_LANTERN_LIGHTS * 4];
        for (i, l) in frame.lantern_lights.iter().enumerate() {
            let v = l.to_shader_vec4();
            let base = i * 4;
            lanterns_flat[base..base + 4].copy_from_slice(&v);
        }
        gl.uniform4fv_with_f32_array(self.scene_uniforms.lantern_lights.as_ref(), &lanterns_flat);

        let mut ripples_flat = [0.0_f32; RENDER_MAX_RIPPLES * 4];
        for (i, r) in frame.ripples.iter().enumerate() {
            let base = i * 4;
            ripples_flat[base] = r.pos_xz.x;
            ripples_flat[base + 1] = r.pos_xz.y;
            ripples_flat[base + 2] = r.age;
            ripples_flat[base + 3] = r.strength;
        }
        gl.uniform4fv_with_f32_array(self.scene_uniforms.ripples.as_ref(), &ripples_flat);

        let mut waves_flat = [0.0_f32; RENDER_MAX_TAP_WAVES * 4];
        for (i, w) in frame.tap_waves.iter().enumerate() {
            let base = i * 4;
            waves_flat[base] = w.origin_xz.x;
            waves_flat[base + 1] = w.origin_xz.y;
            waves_flat[base + 2] = w.age;
            waves_flat[base + 3] = w.strength;
        }
        gl.uniform4fv_with_f32_array(self.scene_uniforms.tap_waves.as_ref(), &waves_flat);

        let mut pond_rip_a = [0.0_f32; RENDER_MAX_POND_RIPPLES * 4];
        let mut pond_rip_b = [0.0_f32; RENDER_MAX_POND_RIPPLES * 4];
        let pond_rip_count = frame.pond_ripples.len().min(RENDER_MAX_POND_RIPPLES);
        for (i, r) in frame.pond_ripples.iter().take(pond_rip_count).enumerate() {
            let base = i * 4;
            pond_rip_a[base] = r.origin_xz.x;
            pond_rip_a[base + 1] = r.origin_xz.y;
            pond_rip_a[base + 2] = r.age;
            pond_rip_a[base + 3] = r.speed;

            pond_rip_b[base] = r.max_age;
            pond_rip_b[base + 1] = r.strength;
            pond_rip_b[base + 2] = f32::from(r.kind);
        }
        gl.uniform1i(
            self.scene_uniforms.pond_ripple_count.as_ref(),
            i32::try_from(pond_rip_count).unwrap_or(i32::MAX),
        );
        if pond_rip_count > 0 {
            gl.uniform4fv_with_f32_array(
                self.scene_uniforms.pond_ripples_a.as_ref(),
                &pond_rip_a[..pond_rip_count * 4],
            );
            gl.uniform4fv_with_f32_array(
                self.scene_uniforms.pond_ripples_b.as_ref(),
                &pond_rip_b[..pond_rip_count * 4],
            );
        }

        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.shadow_depth_tex));
        gl.uniform1i(self.scene_uniforms.shadow_map.as_ref(), 0);

        gl.uniform1i(
            self.scene_uniforms.bed_field.as_ref(),
            BED_FIELD_UNIT.cast_signed(),
        );
        gl.uniform1i(
            self.scene_uniforms.skin_field.as_ref(),
            SKIN_FIELD_UNIT.cast_signed(),
        );
        gl.uniform2f(
            self.scene_uniforms.field_texel.as_ref(),
            frame.bed_field.grid.texel_size,
            frame.skin_field.grid.texel_size,
        );
        gl.uniform1f(
            self.scene_uniforms.tap_wave_speed.as_ref(),
            frame.tap_wave_speed,
        );

        // 2A. Sculpted 3D bathymetry pond floor.
        gl.uniform2f(self.scene_uniforms.prop_fx.as_ref(), 0.0, 0.0);
        gl.uniform4f(
            self.scene_uniforms.anim_params.as_ref(),
            0.0,
            0.0,
            0.0,
            AnimKind::PondBed.shader_mode(),
        );
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.model.as_ref(),
            false,
            &frame.pond_bed_model.to_cols_array(),
        );
        gl.bind_vertex_array(Some(&self.mesh_gpu(MeshKind::PondBed).vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.mesh_gpu(MeshKind::PondBed).index_count,
            GL::UNSIGNED_INT,
            0,
        );

        // 2B-2D. Underwater stone ring, landmarks, habitats, creatures, pellets, and bubbles.
        for inst in &frame.underwater_draws {
            let anim = inst.anim.to_shader_vec4();
            gl.uniform4f(
                self.scene_uniforms.anim_params.as_ref(),
                anim[0],
                anim[1],
                anim[2],
                anim[3],
            );
            gl.uniform2f(
                self.scene_uniforms.prop_fx.as_ref(),
                inst.prop_fx[0],
                inst.prop_fx[1],
            );
            gl.uniform_matrix4fv_with_f32_array(
                self.scene_uniforms.model.as_ref(),
                false,
                &inst.model.to_cols_array(),
            );
            let mesh = self.mesh_gpu(inst.mesh);
            gl.bind_vertex_array(Some(&mesh.vao));
            gl.draw_elements_with_i32(GL::TRIANGLES, mesh.index_count, GL::UNSIGNED_INT, 0);
        }

        let ink_only_bufs = Array::of2(
            &JsValue::from(GL::COLOR_ATTACHMENT0),
            &JsValue::from(GL::NONE),
        );

        // 2D.5. Suspended 3D underwater motes (depth-tested against underwater forms, ink-only so
        // tiny floating specks & glowing spores stay delicate without heavy Sobel borders).
        if !frame.mote_draws.is_empty() {
            gl.draw_buffers(&ink_only_bufs);
            gl.depth_mask(false);
            gl.uniform4f(self.scene_uniforms.anim_params.as_ref(), 0.0, 0.0, 0.0, 0.0);
            for inst in &frame.mote_draws {
                gl.uniform2f(
                    self.scene_uniforms.prop_fx.as_ref(),
                    inst.prop_fx[0],
                    inst.prop_fx[1],
                );
                gl.uniform_matrix4fv_with_f32_array(
                    self.scene_uniforms.model.as_ref(),
                    false,
                    &inst.model.to_cols_array(),
                );
                let mesh = self.mesh_gpu(inst.mesh);
                gl.bind_vertex_array(Some(&mesh.vao));
                gl.draw_elements_with_i32(GL::TRIANGLES, mesh.index_count, GL::UNSIGNED_INT, 0);
            }
            gl.depth_mask(true);
            gl.draw_buffers(&both_bufs);
        }

        // 2E. Sculpted hero 3D die above the water-skin.
        gl.uniform4f(self.scene_uniforms.anim_params.as_ref(), 0.0, 0.0, 0.0, 0.0);
        gl.uniform2f(self.scene_uniforms.prop_fx.as_ref(), 0.0, 0.0);
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.model.as_ref(),
            false,
            &frame.die_model.to_cols_array(),
        );
        gl.bind_vertex_array(Some(&self.mesh_gpu(MeshKind::Die).vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.mesh_gpu(MeshKind::Die).index_count,
            GL::UNSIGNED_INT,
            0,
        );

        // 2F. Undulating living water-skin (writes only to ink attachment so underwater Sobel stays crisp).
        gl.draw_buffers(&ink_only_bufs);
        gl.enable(GL::BLEND);
        gl.blend_func_separate(GL::ONE, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        gl.depth_mask(false);

        gl.uniform4f(
            self.scene_uniforms.anim_params.as_ref(),
            0.0,
            0.0,
            0.0,
            AnimKind::WaterSkin.shader_mode(),
        );
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.model.as_ref(),
            false,
            &frame.water_skin_model.to_cols_array(),
        );
        gl.bind_vertex_array(Some(&self.mesh_gpu(MeshKind::WaterSkin).vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.mesh_gpu(MeshKind::WaterSkin).index_count,
            GL::UNSIGNED_INT,
            0,
        );

        gl.disable(GL::BLEND);
        gl.depth_mask(true);
        gl.draw_buffers(&both_bufs);
    }

    fn render_risograph_composite(&self, frame: &RenderFrame) {
        let gl = &self.gl;
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.viewport(0, 0, self.width, self.height);
        gl.disable(GL::DEPTH_TEST);
        gl.disable(GL::CULL_FACE);

        gl.use_program(Some(&self.riso_program));

        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.scene_inks_tex));
        gl.uniform1i(self.riso_uniforms.scene_inks.as_ref(), 0);

        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.scene_normal_depth_tex));
        gl.uniform1i(self.riso_uniforms.scene_normal_depth.as_ref(), 1);

        gl.uniform2f(
            self.riso_uniforms.resolution.as_ref(),
            self.width as f32,
            self.height as f32,
        );
        // Uses the wall-derived presentation clock so the ~7.5 fps paper boil stays alive
        // independently of simulation time scaling or pause.
        gl.uniform1f(
            self.riso_uniforms.time.as_ref(),
            frame.presentation_time_sec,
        );
        gl.uniform1f(self.riso_uniforms.impact_jolt.as_ref(), frame.impact_jolt);

        gl.bind_vertex_array(Some(&self.fullscreen_vao));
        gl.draw_arrays(GL::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);
    }
}
