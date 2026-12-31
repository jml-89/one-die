use glam::{Mat4, Vec2, Vec3};
use js_sys::{Array, Float32Array, Uint32Array};
use wasm_bindgen::JsValue;
use web_sys::{
    WebGl2RenderingContext as GL, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer,
    WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::camera::DieCamera;
use crate::die_mesh::{build_die_mesh, DieMesh, VERTEX_STRIDE_FLOATS};
use crate::physics::{DiePhysics, MAX_RIPPLES, MAX_TABLE_WAVES};
use crate::pond_field::bed_y;
use crate::world::{CreatureKind, WorldState, MAX_POND_RIPPLES, MAX_SURFACE_DIMPLES};
use crate::world_meshes::{
    build_bubble_mesh, build_kelp_mesh, build_koi_mesh, build_leviathan_mesh, build_lily_pad_mesh,
    build_minnow_mesh, build_pellet_mesh, build_pond_bed_mesh, build_stone_ring_mesh,
    build_turtle_mesh, build_water_skin_mesh,
};

const SHADOW_MAP_SIZE: i32 = 1024;
const POND_BED_HALF_EXTENT: f32 = 22.0;
const POND_BED_SEGMENTS: usize = 56;
const WATER_SKIN_HALF_EXTENT: f32 = 18.0;
const WATER_SKIN_SEGMENTS: usize = 40;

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
    surface_dimples: Option<WebGlUniformLocation>,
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

pub(crate) struct RisographRenderer {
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
    lily_pad_mesh: MeshGpu,
    kelp_mesh: MeshGpu,
    pellet_mesh: MeshGpu,
    bubble_mesh: MeshGpu,
}

impl RisographRenderer {
    #[expect(
        clippy::too_many_lines,
        reason = "pre-existing WebGL2 pipeline and mesh initialization; slated for decomposition"
    )]
    pub(crate) fn new(gl: GL, width: i32, height: i32) -> Result<Self, String> {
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
            surface_dimples: gl.get_uniform_location(&scene_program, "u_surface_dimples[0]"),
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

        // Shadow FBO & depth texture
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

        // Scene MRT FBO (attachment 0: 3-plate ink densities + mask, attachment 1: view normal + depth)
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
        let lily_pad_mesh = upload_mesh(&gl, &build_lily_pad_mesh())?;
        let kelp_mesh = upload_mesh(&gl, &build_kelp_mesh())?;
        let pellet_mesh = upload_mesh(&gl, &build_pellet_mesh())?;
        let bubble_mesh = upload_mesh(&gl, &build_bubble_mesh())?;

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
            lily_pad_mesh,
            kelp_mesh,
            pellet_mesh,
            bubble_mesh,
        };

        renderer.allocate_scene_targets(width, height)?;
        Ok(renderer)
    }

    pub(crate) fn resize(&mut self, width: i32, height: i32) -> Result<(), String> {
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

    const fn creature_mesh(&self, kind: CreatureKind) -> &MeshGpu {
        match kind {
            CreatureKind::Koi => &self.koi_mesh,
            CreatureKind::Minnow => &self.minnow_mesh,
            CreatureKind::Turtle => &self.turtle_mesh,
            CreatureKind::Leviathan => &self.leviathan_mesh,
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "pre-existing 3-pass WebGL2 render pipeline; slated for decomposition"
    )]
    pub(crate) fn render(
        &self,
        die: &DiePhysics,
        world: &WorldState,
        camera: &DieCamera,
        time: f32,
    ) {
        let gl = &self.gl;
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let focus_xz = Vec2::new(camera.focus.x, camera.focus.z);

        // Warm high key light from upper-left-front casting crisp shadows onto BOTH the living
        // water-skin (die only) and down onto the sculpted bathymetry floor (die + creatures!).
        let light_dir = Vec3::new(-0.56, 1.0, 0.42).normalize();
        let light_center = Vec3::new(camera.focus.x, -1.6, camera.focus.z);
        let light_pos = light_center + light_dir * 13.0;
        let light_view = Mat4::look_at_rh(light_pos, light_center, Vec3::Y);
        let light_proj = Mat4::orthographic_rh_gl(-9.5, 9.5, -9.5, 9.5, 1.0, 30.0);
        let light_vp = light_proj * light_view;

        let die_model = Mat4::from_rotation_translation(die.orientation, die.position);

        // Snap displaced grids to their exact vertex step so terrain & surface swells never swim!
        let bed_step = (POND_BED_HALF_EXTENT * 2.0) / POND_BED_SEGMENTS as f32;
        let bed_snap_x = (camera.focus.x / bed_step).floor() * bed_step;
        let bed_snap_z = (camera.focus.z / bed_step).floor() * bed_step;
        let pond_bed_model = Mat4::from_translation(Vec3::new(bed_snap_x, 0.0, bed_snap_z));

        let skin_step = (WATER_SKIN_HALF_EXTENT * 2.0) / WATER_SKIN_SEGMENTS as f32;
        let skin_snap_x = (camera.focus.x / skin_step).floor() * skin_step;
        let skin_snap_z = (camera.focus.z / skin_step).floor() * skin_step;
        let water_skin_model = Mat4::from_translation(Vec3::new(skin_snap_x, 0.0, skin_snap_z));

        let basin = world.active_basin;
        let basin_floor_y = bed_y(basin.center);
        let stone_ring_scale = basin.eye_radius * 0.78;
        let stone_ring_model = Mat4::from_scale_rotation_translation(
            Vec3::new(stone_ring_scale, 1.05, stone_ring_scale),
            glam::Quat::from_rotation_y(
                (basin.cell.0 as f32 * 1.7 + basin.cell.1 as f32 * 2.9).sin(),
            ),
            Vec3::new(basin.center.x, basin_floor_y, basin.center.y),
        );
        let basin_near = basin.center.distance_squared(focus_xz) < 320.0;

        // === PASS 1: SHADOW MAP (Die above surface + all underwater pond creatures & flora) ===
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
            &light_vp.to_cols_array(),
        );

        // Cast die shadow (rigid)
        gl.uniform4f(
            self.shadow_uniforms.anim_params.as_ref(),
            0.0,
            0.0,
            0.0,
            0.0,
        );
        gl.uniform_matrix4fv_with_f32_array(
            self.shadow_uniforms.model.as_ref(),
            false,
            &die_model.to_cols_array(),
        );
        gl.bind_vertex_array(Some(&self.die_mesh.vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.die_mesh.index_count,
            GL::UNSIGNED_INT,
            0,
        );

        // Cast subtle monolith shadows inside the nearest Spiral Basin.
        if basin_near {
            gl.uniform_matrix4fv_with_f32_array(
                self.shadow_uniforms.model.as_ref(),
                false,
                &stone_ring_model.to_cols_array(),
            );
            gl.bind_vertex_array(Some(&self.stone_ring_mesh.vao));
            gl.draw_elements_with_i32(
                GL::TRIANGLES,
                self.stone_ring_mesh.index_count,
                GL::UNSIGNED_INT,
                0,
            );
        }

        // Cast animated shadows for all nearby swimming pond creatures!
        for creature in &world.creatures {
            let cxz = Vec2::new(creature.pos.x, creature.pos.z);
            if cxz.distance_squared(focus_xz) > 120.0 {
                continue;
            }
            let model = creature.model_matrix();
            let anim = creature.anim_params();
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
                &model.to_cols_array(),
            );
            let mesh = self.creature_mesh(creature.kind);
            gl.bind_vertex_array(Some(&mesh.vao));
            gl.draw_elements_with_i32(GL::TRIANGLES, mesh.index_count, GL::UNSIGNED_INT, 0);
        }

        // Cast shadows for floating lily pads and swaying underwater kelp groves.
        for hab in &world.habitats {
            if hab.pos_xz.distance_squared(focus_xz) > 120.0 {
                continue;
            }
            if hab.has_lily_pad {
                gl.uniform4f(
                    self.shadow_uniforms.anim_params.as_ref(),
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                );
                let l_model = hab.lily_model_matrix(time);
                gl.uniform_matrix4fv_with_f32_array(
                    self.shadow_uniforms.model.as_ref(),
                    false,
                    &l_model.to_cols_array(),
                );
                gl.bind_vertex_array(Some(&self.lily_pad_mesh.vao));
                gl.draw_elements_with_i32(
                    GL::TRIANGLES,
                    self.lily_pad_mesh.index_count,
                    GL::UNSIGNED_INT,
                    0,
                );
            }

            let k_anim = hab.kelp_anim_params(time, world.habitat_current_boost(hab.pos_xz));
            gl.uniform4f(
                self.shadow_uniforms.anim_params.as_ref(),
                k_anim[0],
                k_anim[1],
                k_anim[2],
                k_anim[3],
            );
            let k_model = hab.kelp_model_matrix();
            gl.uniform_matrix4fv_with_f32_array(
                self.shadow_uniforms.model.as_ref(),
                false,
                &k_model.to_cols_array(),
            );
            gl.bind_vertex_array(Some(&self.kelp_mesh.vao));
            gl.draw_elements_with_i32(
                GL::TRIANGLES,
                self.kelp_mesh.index_count,
                GL::UNSIGNED_INT,
                0,
            );
        }

        // Cast subtle pellet shadows down onto the pond floor.
        gl.uniform4f(
            self.shadow_uniforms.anim_params.as_ref(),
            0.0,
            0.0,
            0.0,
            0.0,
        );
        gl.bind_vertex_array(Some(&self.pellet_mesh.vao));
        for pellet in &world.pellets {
            if !pellet.active {
                continue;
            }
            let pxz = Vec2::new(pellet.pos.x, pellet.pos.z);
            if pxz.distance_squared(focus_xz) > 100.0 {
                continue;
            }
            let model = pellet.model_matrix(time);
            gl.uniform_matrix4fv_with_f32_array(
                self.shadow_uniforms.model.as_ref(),
                false,
                &model.to_cols_array(),
            );
            gl.draw_elements_with_i32(
                GL::TRIANGLES,
                self.pellet_mesh.index_count,
                GL::UNSIGNED_INT,
                0,
            );
        }

        // === PASS 2: MRT SCENE (SCULPTED AQUEOUS DEEP + DIE, THEN LIVING WATER-SKIN) ===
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

        let view = camera.view_matrix();
        let proj = camera.projection_matrix(aspect);
        let view_proj = proj * view;
        let eye = camera.eye_position();

        gl.use_program(Some(&self.scene_program));
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.view_proj.as_ref(),
            false,
            &view_proj.to_cols_array(),
        );
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.view.as_ref(),
            false,
            &view.to_cols_array(),
        );
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.light_vp.as_ref(),
            false,
            &light_vp.to_cols_array(),
        );
        gl.uniform3f(
            self.scene_uniforms.light_dir.as_ref(),
            light_dir.x,
            light_dir.y,
            light_dir.z,
        );
        gl.uniform3f(self.scene_uniforms.camera_pos.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform3f(
            self.scene_uniforms.die_pos.as_ref(),
            die.position.x,
            die.position.y,
            die.position.z,
        );
        gl.uniform1f(self.scene_uniforms.time.as_ref(), time);
        gl.uniform1f(self.scene_uniforms.settle_pulse.as_ref(), die.settle_pulse);
        gl.uniform1f(
            self.scene_uniforms.settle_face.as_ref(),
            f32::from(world.last_settled_face),
        );
        gl.uniform4f(
            self.scene_uniforms.basin_info.as_ref(),
            basin.center.x,
            basin.center.y,
            basin.eye_radius,
            basin.spin,
        );
        gl.uniform4f(
            self.scene_uniforms.water_fx.as_ref(),
            world.calmness,
            world.basin_eye_charge,
            world.basin_awakening_pulse,
            time,
        );
        let p_clarity = world.portal_clarity_uniform();
        gl.uniform4f(
            self.scene_uniforms.portal_clarity.as_ref(),
            p_clarity[0],
            p_clarity[1],
            p_clarity[2],
            p_clarity[3],
        );
        let p_hearth = world.portal_hearth_uniform();
        gl.uniform4f(
            self.scene_uniforms.portal_hearth.as_ref(),
            p_hearth[0],
            p_hearth[1],
            p_hearth[2],
            p_hearth[3],
        );
        let p_current = world.portal_current_uniform();
        gl.uniform4f(
            self.scene_uniforms.portal_current.as_ref(),
            p_current[0],
            p_current[1],
            p_current[2],
            p_current[3],
        );

        let dimples = world.surface_dimples(focus_xz);
        let mut dimples_flat = [0.0_f32; MAX_SURFACE_DIMPLES * 4];
        for (i, d) in dimples.iter().enumerate() {
            let base = i * 4;
            dimples_flat[base] = d[0];
            dimples_flat[base + 1] = d[1];
            dimples_flat[base + 2] = d[2];
            dimples_flat[base + 3] = d[3];
        }
        gl.uniform4fv_with_f32_array(self.scene_uniforms.surface_dimples.as_ref(), &dimples_flat);

        gl.uniform2f(self.scene_uniforms.prop_fx.as_ref(), 0.0, 0.0);
        gl.uniform4f(self.scene_uniforms.anim_params.as_ref(), 0.0, 0.0, 0.0, 0.0);

        let mut ripples_flat = [0.0_f32; MAX_RIPPLES * 4];
        for (i, rip) in die.ripples.iter().enumerate() {
            let base = i * 4;
            ripples_flat[base] = rip.pos_xz.x;
            ripples_flat[base + 1] = rip.pos_xz.y;
            ripples_flat[base + 2] = if rip.active { rip.age } else { -1.0 };
            ripples_flat[base + 3] = rip.strength;
        }
        gl.uniform4fv_with_f32_array(self.scene_uniforms.ripples.as_ref(), &ripples_flat);

        let mut waves_flat = [0.0_f32; MAX_TABLE_WAVES * 4];
        for (i, wave) in die.table_waves.iter().enumerate() {
            let base = i * 4;
            waves_flat[base] = wave.origin_xz.x;
            waves_flat[base + 1] = wave.origin_xz.y;
            waves_flat[base + 2] = if wave.active { wave.age } else { -1.0 };
            waves_flat[base + 3] = wave.strength;
        }
        gl.uniform4fv_with_f32_array(self.scene_uniforms.table_waves.as_ref(), &waves_flat);

        let mut pond_rip_a = [0.0_f32; MAX_POND_RIPPLES * 4];
        let mut pond_rip_b = [0.0_f32; MAX_POND_RIPPLES * 4];
        let mut pond_rip_count = 0usize;
        for r in &world.pond_ripples {
            if !r.active {
                continue;
            }
            let base = pond_rip_count * 4;
            pond_rip_a[base] = r.origin_xz.x;
            pond_rip_a[base + 1] = r.origin_xz.y;
            pond_rip_a[base + 2] = r.age;
            pond_rip_a[base + 3] = r.speed;

            pond_rip_b[base] = r.max_age;
            pond_rip_b[base + 1] = r.strength;
            pond_rip_b[base + 2] = f32::from(r.kind);
            pond_rip_count += 1;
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

        // 2A. Draw sculpted 3D bathymetry pond floor (mode 4: shallows -> drop-off -> deep basin).
        gl.uniform4f(self.scene_uniforms.anim_params.as_ref(), 0.0, 0.0, 0.0, 4.0);
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.model.as_ref(),
            false,
            &pond_bed_model.to_cols_array(),
        );
        gl.bind_vertex_array(Some(&self.pond_bed_mesh.vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.pond_bed_mesh.index_count,
            GL::UNSIGNED_INT,
            0,
        );
        gl.uniform4f(self.scene_uniforms.anim_params.as_ref(), 0.0, 0.0, 0.0, 0.0);

        // 2A-2. Draw weathered Sunken Stone Ring resting deep inside the nearest Spiral Basin!
        if basin_near {
            let ring_pulse = (world.basin_eye_charge * 0.65 + world.basin_awakening_pulse).min(1.0);
            gl.uniform2f(self.scene_uniforms.prop_fx.as_ref(), ring_pulse, 0.25);
            gl.uniform_matrix4fv_with_f32_array(
                self.scene_uniforms.model.as_ref(),
                false,
                &stone_ring_model.to_cols_array(),
            );
            gl.bind_vertex_array(Some(&self.stone_ring_mesh.vao));
            gl.draw_elements_with_i32(
                GL::TRIANGLES,
                self.stone_ring_mesh.index_count,
                GL::UNSIGNED_INT,
                0,
            );
        }

        // 2B. Draw underwater habitats (swaying kelp groves & floating lotus lily pads).
        for hab in &world.habitats {
            if hab.pos_xz.distance_squared(focus_xz) > 225.0 {
                continue;
            }
            let hab_glow = hab.pulse.max((hab.bloom - 0.30).max(0.0) * 0.55);
            gl.uniform2f(self.scene_uniforms.prop_fx.as_ref(), hab_glow, 0.2);

            let k_anim = hab.kelp_anim_params(time, world.habitat_current_boost(hab.pos_xz));
            gl.uniform4f(
                self.scene_uniforms.anim_params.as_ref(),
                k_anim[0],
                k_anim[1],
                k_anim[2],
                k_anim[3],
            );
            let k_model = hab.kelp_model_matrix();
            gl.uniform_matrix4fv_with_f32_array(
                self.scene_uniforms.model.as_ref(),
                false,
                &k_model.to_cols_array(),
            );
            gl.bind_vertex_array(Some(&self.kelp_mesh.vao));
            gl.draw_elements_with_i32(
                GL::TRIANGLES,
                self.kelp_mesh.index_count,
                GL::UNSIGNED_INT,
                0,
            );

            if hab.has_lily_pad {
                gl.uniform4f(self.scene_uniforms.anim_params.as_ref(), 0.0, 0.0, 0.0, 0.0);
                let l_model = hab.lily_model_matrix(time);
                gl.uniform_matrix4fv_with_f32_array(
                    self.scene_uniforms.model.as_ref(),
                    false,
                    &l_model.to_cols_array(),
                );
                gl.bind_vertex_array(Some(&self.lily_pad_mesh.vao));
                gl.draw_elements_with_i32(
                    GL::TRIANGLES,
                    self.lily_pad_mesh.index_count,
                    GL::UNSIGNED_INT,
                    0,
                );
            }
        }

        // 2C. Draw all living swimming pond creatures (Koi, Minnows, Pond Turtles, Giant Leviathan).
        for creature in &world.creatures {
            let cxz = Vec2::new(creature.pos.x, creature.pos.z);
            if cxz.distance_squared(focus_xz) > 240.0 {
                continue;
            }
            let model = creature.model_matrix();
            let anim = creature.anim_params();
            gl.uniform4f(
                self.scene_uniforms.anim_params.as_ref(),
                anim[0],
                anim[1],
                anim[2],
                anim[3],
            );
            gl.uniform_matrix4fv_with_f32_array(
                self.scene_uniforms.model.as_ref(),
                false,
                &model.to_cols_array(),
            );
            gl.uniform2f(
                self.scene_uniforms.prop_fx.as_ref(),
                creature.pulse,
                creature.color_variant,
            );
            let mesh = self.creature_mesh(creature.kind);
            gl.bind_vertex_array(Some(&mesh.vao));
            gl.draw_elements_with_i32(GL::TRIANGLES, mesh.index_count, GL::UNSIGNED_INT, 0);
        }

        // 2D. Draw floating vermilion food pellets & rising air bubbles.
        gl.uniform4f(self.scene_uniforms.anim_params.as_ref(), 0.0, 0.0, 0.0, 0.0);
        gl.bind_vertex_array(Some(&self.pellet_mesh.vao));
        for pellet in &world.pellets {
            if !pellet.active {
                continue;
            }
            let pxz = Vec2::new(pellet.pos.x, pellet.pos.z);
            if pxz.distance_squared(focus_xz) > 225.0 {
                continue;
            }
            let model = pellet.model_matrix(time);
            gl.uniform_matrix4fv_with_f32_array(
                self.scene_uniforms.model.as_ref(),
                false,
                &model.to_cols_array(),
            );
            gl.uniform2f(self.scene_uniforms.prop_fx.as_ref(), pellet.pulse, 0.0);
            gl.draw_elements_with_i32(
                GL::TRIANGLES,
                self.pellet_mesh.index_count,
                GL::UNSIGNED_INT,
                0,
            );
        }

        gl.bind_vertex_array(Some(&self.bubble_mesh.vao));
        for bubble in &world.bubbles {
            if !bubble.active {
                continue;
            }
            let bxz = Vec2::new(bubble.pos.x, bubble.pos.z);
            if bxz.distance_squared(focus_xz) > 180.0 {
                continue;
            }
            let model = bubble.model_matrix(time);
            gl.uniform_matrix4fv_with_f32_array(
                self.scene_uniforms.model.as_ref(),
                false,
                &model.to_cols_array(),
            );
            gl.uniform2f(self.scene_uniforms.prop_fx.as_ref(), 0.1, 0.0);
            gl.draw_elements_with_i32(
                GL::TRIANGLES,
                self.bubble_mesh.index_count,
                GL::UNSIGNED_INT,
                0,
            );
        }

        // 2E. Draw sculpted hero 3D die ABOVE the water-skin (writes depth so surface never covers it).
        gl.uniform2f(self.scene_uniforms.prop_fx.as_ref(), 0.0, 0.0);
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.model.as_ref(),
            false,
            &die_model.to_cols_array(),
        );
        gl.bind_vertex_array(Some(&self.die_mesh.vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.die_mesh.index_count,
            GL::UNSIGNED_INT,
            0,
        );

        // 2F. Draw magical undulating water-skin (mode 5)!
        // Writes ONLY to COLOR_ATTACHMENT0 (ink plates) using premultiplied-alpha RGB blend,
        // leaving COLOR_ATTACHMENT1 (normal + depth) untouched so every underwater creature keeps
        // crisp living hand-inked Sobel contours!
        let ink_only_bufs = Array::of2(
            &JsValue::from(GL::COLOR_ATTACHMENT0),
            &JsValue::from(GL::NONE),
        );
        gl.draw_buffers(&ink_only_bufs);
        gl.enable(GL::BLEND);
        gl.blend_func_separate(GL::ONE, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        gl.depth_mask(false);

        gl.uniform4f(self.scene_uniforms.anim_params.as_ref(), 0.0, 0.0, 0.0, 5.0);
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.model.as_ref(),
            false,
            &water_skin_model.to_cols_array(),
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

        // === PASS 3: LIVING RISOGRAPH COMPOSITE ===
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
        gl.uniform1f(self.riso_uniforms.time.as_ref(), time);
        gl.uniform1f(self.riso_uniforms.impact_jolt.as_ref(), die.impact_jolt);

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

    // location 0: position (vec3)
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 3, GL::FLOAT, false, stride, 0);

    // location 1: normal (vec3)
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_with_i32(1, 3, GL::FLOAT, false, stride, 3 * f32_size);

    // location 2: local_pos (vec3)
    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_with_i32(2, 3, GL::FLOAT, false, stride, 6 * f32_size);

    // location 3: face_id (float)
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
