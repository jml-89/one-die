//! WebGL2 3-pass living risograph rendering adapter for `one-die`.
//!
//! Enforces the Sim <-> Render ACL at the Cargo dependency level: this crate depends strictly on
//! `one-die-presentation` and never imports `one-die-sim`.

use std::fmt;

use js_sys::{Array, Float32Array, Uint32Array};
use one_die_presentation::{
    build_bubble_mesh, build_cattail_mesh, build_die_mesh, build_duckweed_mesh,
    build_eelgrass_mesh, build_grotto_arch_mesh, build_hornwort_mesh, build_kelp_mesh,
    build_koi_mesh, build_lantern_mesh, build_leviathan_mesh, build_lily_pad_mesh,
    build_minnow_mesh, build_mote_petal_mesh, build_mote_speck_mesh, build_mote_spore_mesh,
    build_pellet_mesh, build_pond_bed_mesh, build_river_boulders_mesh, build_river_fan_mesh,
    build_spore_pod_mesh, build_stepped_stones_mesh, build_stone_ring_mesh,
    build_sunken_driftwood_mesh, build_sunken_gate_mesh, build_sunken_obelisk_mesh,
    build_tide_dial_mesh, build_turtle_mesh, build_water_fern_mesh, build_water_skin_mesh,
    AnimKind, DieMesh, MeshKind, RenderFrame, MAX_LANTERN_LIGHTS, MAX_SURFACE_DIMPLES,
    POND_BED_HALF_EXTENT, POND_BED_SEGMENTS, RENDER_MAX_POND_RIPPLES, RENDER_MAX_RIPPLES,
    RENDER_MAX_TABLE_WAVES, VERTEX_STRIDE_FLOATS, WATER_SKIN_HALF_EXTENT, WATER_SKIN_SEGMENTS,
};
use wasm_bindgen::JsValue;
use web_sys::{
    WebGl2RenderingContext as GL, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer,
    WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

const SHADOW_MAP_SIZE: i32 = 1024;

const SHADOW_VERT: &str = include_str!("shaders/shadow.vert.glsl");
const SHADOW_FRAG: &str = include_str!("shaders/shadow.frag.glsl");
const SCENE_VERT: &str = include_str!("shaders/scene.vert.glsl");
const SCENE_FRAG: &str = include_str!("shaders/scene.frag.glsl");
const RISO_VERT: &str = include_str!("shaders/risograph.vert.glsl");
const RISO_FRAG: &str = include_str!("shaders/risograph.frag.glsl");

struct MeshGpu {
    vao: WebGlVertexArrayObject,
    _vbo: WebGlBuffer,
    _ibo: WebGlBuffer,
    index_count: i32,
}

struct ShadowUniforms {
    light_vp: Option<WebGlUniformLocation>,
    model: Option<WebGlUniformLocation>,
    anim_params: Option<WebGlUniformLocation>,
}

struct SceneUniforms {
    view_proj: Option<WebGlUniformLocation>,
    view: Option<WebGlUniformLocation>,
    model: Option<WebGlUniformLocation>,
    light_vp: Option<WebGlUniformLocation>,
    anim_params: Option<WebGlUniformLocation>,
    basin_info: Option<WebGlUniformLocation>,
    water_fx: Option<WebGlUniformLocation>,
    portal_clarity: Option<WebGlUniformLocation>,
    portal_hearth: Option<WebGlUniformLocation>,
    portal_current: Option<WebGlUniformLocation>,
    drifter_a: Option<WebGlUniformLocation>,
    drifter_b: Option<WebGlUniformLocation>,
    relic_seal_a: Option<WebGlUniformLocation>,
    relic_seal_b: Option<WebGlUniformLocation>,
    surface_dimples: Option<WebGlUniformLocation>,
    lantern_lights: Option<WebGlUniformLocation>,
    shadow_map: Option<WebGlUniformLocation>,
    light_dir: Option<WebGlUniformLocation>,
    camera_pos: Option<WebGlUniformLocation>,
    die_pos: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
    settle_pulse: Option<WebGlUniformLocation>,
    settle_face: Option<WebGlUniformLocation>,
    prop_fx: Option<WebGlUniformLocation>,
    ripples: Option<WebGlUniformLocation>,
    table_waves: Option<WebGlUniformLocation>,
    pond_ripple_count: Option<WebGlUniformLocation>,
    pond_ripples_a: Option<WebGlUniformLocation>,
    pond_ripples_b: Option<WebGlUniformLocation>,
}

struct RisoUniforms {
    scene_inks: Option<WebGlUniformLocation>,
    scene_normal_depth: Option<WebGlUniformLocation>,
    resolution: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
    impact_jolt: Option<WebGlUniformLocation>,
}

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

    riso_program: WebGlProgram,
    riso_uniforms: RisoUniforms,
    fullscreen_vao: WebGlVertexArrayObject,

    die_mesh: MeshGpu,
    pond_bed_mesh: MeshGpu,
    water_skin_mesh: MeshGpu,
    stone_ring_mesh: MeshGpu,
    koi_mesh: MeshGpu,
    minnow_mesh: MeshGpu,
    turtle_mesh: MeshGpu,
    leviathan_mesh: MeshGpu,
    lantern_mesh: MeshGpu,
    lily_pad_mesh: MeshGpu,
    kelp_mesh: MeshGpu,
    eelgrass_mesh: MeshGpu,
    hornwort_mesh: MeshGpu,
    cattail_mesh: MeshGpu,
    water_fern_mesh: MeshGpu,
    river_fan_mesh: MeshGpu,
    spore_pod_mesh: MeshGpu,
    duckweed_mesh: MeshGpu,
    river_boulders_mesh: MeshGpu,
    sunken_driftwood_mesh: MeshGpu,
    stepped_stones_mesh: MeshGpu,
    grotto_arch_mesh: MeshGpu,
    sunken_obelisk_mesh: MeshGpu,
    sunken_gate_mesh: MeshGpu,
    tide_dial_mesh: MeshGpu,
    pellet_mesh: MeshGpu,
    bubble_mesh: MeshGpu,
    mote_speck_mesh: MeshGpu,
    mote_petal_mesh: MeshGpu,
    mote_spore_mesh: MeshGpu,
}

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
            table_waves: gl.get_uniform_location(&scene_program, "u_table_waves[0]"),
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

        let die_mesh = upload_mesh(&gl, &build_die_mesh())?;
        let pond_bed_mesh = upload_mesh(
            &gl,
            &build_pond_bed_mesh(POND_BED_HALF_EXTENT, POND_BED_SEGMENTS),
        )?;
        let water_skin_mesh = upload_mesh(
            &gl,
            &build_water_skin_mesh(WATER_SKIN_HALF_EXTENT, WATER_SKIN_SEGMENTS),
        )?;
        let stone_ring_mesh = upload_mesh(&gl, &build_stone_ring_mesh())?;
        let koi_mesh = upload_mesh(&gl, &build_koi_mesh())?;
        let minnow_mesh = upload_mesh(&gl, &build_minnow_mesh())?;
        let turtle_mesh = upload_mesh(&gl, &build_turtle_mesh())?;
        let leviathan_mesh = upload_mesh(&gl, &build_leviathan_mesh())?;
        let lantern_mesh = upload_mesh(&gl, &build_lantern_mesh())?;
        let lily_pad_mesh = upload_mesh(&gl, &build_lily_pad_mesh())?;
        let kelp_mesh = upload_mesh(&gl, &build_kelp_mesh())?;
        let eelgrass_mesh = upload_mesh(&gl, &build_eelgrass_mesh())?;
        let hornwort_mesh = upload_mesh(&gl, &build_hornwort_mesh())?;
        let cattail_mesh = upload_mesh(&gl, &build_cattail_mesh())?;
        let water_fern_mesh = upload_mesh(&gl, &build_water_fern_mesh())?;
        let river_fan_mesh = upload_mesh(&gl, &build_river_fan_mesh())?;
        let spore_pod_mesh = upload_mesh(&gl, &build_spore_pod_mesh())?;
        let duckweed_mesh = upload_mesh(&gl, &build_duckweed_mesh())?;
        let river_boulders_mesh = upload_mesh(&gl, &build_river_boulders_mesh())?;
        let sunken_driftwood_mesh = upload_mesh(&gl, &build_sunken_driftwood_mesh())?;
        let stepped_stones_mesh = upload_mesh(&gl, &build_stepped_stones_mesh())?;
        let grotto_arch_mesh = upload_mesh(&gl, &build_grotto_arch_mesh())?;
        let sunken_obelisk_mesh = upload_mesh(&gl, &build_sunken_obelisk_mesh())?;
        let sunken_gate_mesh = upload_mesh(&gl, &build_sunken_gate_mesh())?;
        let tide_dial_mesh = upload_mesh(&gl, &build_tide_dial_mesh())?;
        let pellet_mesh = upload_mesh(&gl, &build_pellet_mesh())?;
        let bubble_mesh = upload_mesh(&gl, &build_bubble_mesh())?;
        let mote_speck_mesh = upload_mesh(&gl, &build_mote_speck_mesh())?;
        let mote_petal_mesh = upload_mesh(&gl, &build_mote_petal_mesh())?;
        let mote_spore_mesh = upload_mesh(&gl, &build_mote_spore_mesh())?;

        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.bind_texture(GL::TEXTURE_2D, None);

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
            riso_program,
            riso_uniforms,
            fullscreen_vao,
            die_mesh,
            pond_bed_mesh,
            water_skin_mesh,
            stone_ring_mesh,
            koi_mesh,
            minnow_mesh,
            turtle_mesh,
            leviathan_mesh,
            lantern_mesh,
            lily_pad_mesh,
            kelp_mesh,
            eelgrass_mesh,
            hornwort_mesh,
            cattail_mesh,
            water_fern_mesh,
            river_fan_mesh,
            spore_pod_mesh,
            duckweed_mesh,
            river_boulders_mesh,
            sunken_driftwood_mesh,
            stepped_stones_mesh,
            grotto_arch_mesh,
            sunken_obelisk_mesh,
            sunken_gate_mesh,
            tide_dial_mesh,
            pellet_mesh,
            bubble_mesh,
            mote_speck_mesh,
            mote_petal_mesh,
            mote_spore_mesh,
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

    const fn mesh_gpu(&self, kind: MeshKind) -> &MeshGpu {
        match kind {
            MeshKind::Die => &self.die_mesh,
            MeshKind::PondBed => &self.pond_bed_mesh,
            MeshKind::WaterSkin => &self.water_skin_mesh,
            MeshKind::StoneRing => &self.stone_ring_mesh,
            MeshKind::Koi => &self.koi_mesh,
            MeshKind::Minnow => &self.minnow_mesh,
            MeshKind::Turtle => &self.turtle_mesh,
            MeshKind::Leviathan => &self.leviathan_mesh,
            MeshKind::Lantern => &self.lantern_mesh,
            MeshKind::LilyPad => &self.lily_pad_mesh,
            MeshKind::Kelp => &self.kelp_mesh,
            MeshKind::Eelgrass => &self.eelgrass_mesh,
            MeshKind::Hornwort => &self.hornwort_mesh,
            MeshKind::Cattail => &self.cattail_mesh,
            MeshKind::WaterFern => &self.water_fern_mesh,
            MeshKind::RiverFan => &self.river_fan_mesh,
            MeshKind::SporePod => &self.spore_pod_mesh,
            MeshKind::Duckweed => &self.duckweed_mesh,
            MeshKind::RiverBoulders => &self.river_boulders_mesh,
            MeshKind::SunkenDriftwood => &self.sunken_driftwood_mesh,
            MeshKind::SteppedStones => &self.stepped_stones_mesh,
            MeshKind::GrottoArch => &self.grotto_arch_mesh,
            MeshKind::SunkenObelisk => &self.sunken_obelisk_mesh,
            MeshKind::SunkenGate => &self.sunken_gate_mesh,
            MeshKind::TideDial => &self.tide_dial_mesh,
            MeshKind::Pellet => &self.pellet_mesh,
            MeshKind::Bubble => &self.bubble_mesh,
            MeshKind::MoteSpeck => &self.mote_speck_mesh,
            MeshKind::MotePetal => &self.mote_petal_mesh,
            MeshKind::MoteSpore => &self.mote_spore_mesh,
        }
    }

    /// Executes the 3-pass risograph render pipeline from a backend-agnostic [`RenderFrame`].
    pub fn render(&self, frame: &RenderFrame) {
        self.render_shadow_pass(frame);
        self.render_scene_pass(frame);
        self.render_risograph_composite(frame);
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

        let mut waves_flat = [0.0_f32; RENDER_MAX_TABLE_WAVES * 4];
        for (i, w) in frame.table_waves.iter().enumerate() {
            let base = i * 4;
            waves_flat[base] = w.origin_xz.x;
            waves_flat[base + 1] = w.origin_xz.y;
            waves_flat[base + 2] = w.age;
            waves_flat[base + 3] = w.strength;
        }
        gl.uniform4fv_with_f32_array(self.scene_uniforms.table_waves.as_ref(), &waves_flat);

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
        gl.bind_vertex_array(Some(&self.pond_bed_mesh.vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.pond_bed_mesh.index_count,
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
        gl.bind_vertex_array(Some(&self.die_mesh.vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.die_mesh.index_count,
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
        gl.bind_vertex_array(Some(&self.water_skin_mesh.vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.water_skin_mesh.index_count,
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

fn upload_mesh(gl: &GL, mesh: &DieMesh) -> Result<MeshGpu, String> {
    let vao = gl
        .create_vertex_array()
        .ok_or("failed to create mesh VAO")?;
    let vbo = gl.create_buffer().ok_or("failed to create mesh VBO")?;
    let ibo = gl.create_buffer().ok_or("failed to create mesh IBO")?;

    gl.bind_vertex_array(Some(&vao));

    gl.bind_buffer(GL::ARRAY_BUFFER, Some(&vbo));
    #[expect(
        unsafe_code,
        reason = "js_sys::Float32Array::view borrows WASM linear memory directly for zero-copy WebGL buffer upload"
    )]
    // SAFETY: No WASM memory allocation occurs between creating `view` and finishing the
    // synchronous `buffer_data_with_array_buffer_view` copy, and `view` is dropped immediately.
    unsafe {
        let view = Float32Array::view(&mesh.vertices);
        gl.buffer_data_with_array_buffer_view(GL::ARRAY_BUFFER, &view, GL::STATIC_DRAW);
    }

    gl.bind_buffer(GL::ELEMENT_ARRAY_BUFFER, Some(&ibo));
    #[expect(
        unsafe_code,
        reason = "js_sys::Uint32Array::view borrows WASM linear memory directly for zero-copy WebGL index upload"
    )]
    // SAFETY: No WASM memory allocation occurs between creating `view` and finishing the
    // synchronous `buffer_data_with_array_buffer_view` copy, and `view` is dropped immediately.
    unsafe {
        let view = Uint32Array::view(&mesh.indices);
        gl.buffer_data_with_array_buffer_view(GL::ELEMENT_ARRAY_BUFFER, &view, GL::STATIC_DRAW);
    }

    let f32_size =
        i32::try_from(size_of::<f32>()).map_err(|_| "f32 size overflows i32".to_owned())?;
    let stride = i32::try_from(VERTEX_STRIDE_FLOATS * size_of::<f32>())
        .map_err(|_| "vertex stride overflows i32".to_owned())?;
    let index_count = i32::try_from(mesh.indices.len())
        .map_err(|_| "mesh index count overflows i32".to_owned())?;

    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 3, GL::FLOAT, false, stride, 0);

    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_with_i32(1, 3, GL::FLOAT, false, stride, 3 * f32_size);

    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_with_i32(2, 3, GL::FLOAT, false, stride, 6 * f32_size);

    gl.enable_vertex_attrib_array(3);
    gl.vertex_attrib_pointer_with_i32(3, 1, GL::FLOAT, false, stride, 9 * f32_size);

    gl.bind_vertex_array(None);

    Ok(MeshGpu {
        vao,
        _vbo: vbo,
        _ibo: ibo,
        index_count,
    })
}

fn compile_shader(gl: &GL, shader_type: u32, source: &str) -> Result<WebGlShader, String> {
    let shader = gl
        .create_shader(shader_type)
        .ok_or("failed to create WebGL shader")?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);

    if gl
        .get_shader_parameter(&shader, GL::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(shader)
    } else {
        let log = gl
            .get_shader_info_log(&shader)
            .unwrap_or_else(|| "unknown shader compile error".to_owned());
        gl.delete_shader(Some(&shader));
        Err(log)
    }
}

fn link_program(gl: &GL, vert_src: &str, frag_src: &str) -> Result<WebGlProgram, String> {
    let vert = compile_shader(gl, GL::VERTEX_SHADER, vert_src)?;
    let frag = compile_shader(gl, GL::FRAGMENT_SHADER, frag_src)?;
    let program = gl
        .create_program()
        .ok_or("failed to create WebGL program")?;
    gl.attach_shader(&program, &vert);
    gl.attach_shader(&program, &frag);
    gl.link_program(&program);

    gl.delete_shader(Some(&vert));
    gl.delete_shader(Some(&frag));

    if gl
        .get_program_parameter(&program, GL::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(program)
    } else {
        let log = gl
            .get_program_info_log(&program)
            .unwrap_or_else(|| "unknown program link error".to_owned());
        gl.delete_program(Some(&program));
        Err(log)
    }
}
