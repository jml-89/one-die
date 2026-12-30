use glam::{Mat4, Vec3};
use js_sys::{Array, Float32Array, Uint32Array};
use wasm_bindgen::JsValue;
use web_sys::{
    WebGl2RenderingContext as GL, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer,
    WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::camera::DieCamera;
use crate::die_mesh::{build_die_mesh, build_table_mesh, DieMesh, VERTEX_STRIDE_FLOATS};
use crate::physics::{DiePhysics, MAX_RIPPLES, MAX_TABLE_WAVES};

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
}

struct SceneUniforms {
    view_proj: Option<WebGlUniformLocation>,
    view: Option<WebGlUniformLocation>,
    model: Option<WebGlUniformLocation>,
    light_vp: Option<WebGlUniformLocation>,
    shadow_map: Option<WebGlUniformLocation>,
    light_dir: Option<WebGlUniformLocation>,
    camera_pos: Option<WebGlUniformLocation>,
    die_pos: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
    settle_pulse: Option<WebGlUniformLocation>,
    ripples: Option<WebGlUniformLocation>,
    table_waves: Option<WebGlUniformLocation>,
}

struct RisoUniforms {
    scene_inks: Option<WebGlUniformLocation>,
    scene_normal_depth: Option<WebGlUniformLocation>,
    resolution: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
    impact_jolt: Option<WebGlUniformLocation>,
}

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
    table_mesh: MeshGpu,
}

impl RisographRenderer {
    pub fn new(gl: GL, width: i32, height: i32) -> Result<Self, String> {
        let width = width.max(1);
        let height = height.max(1);

        let shadow_program = link_program(&gl, SHADOW_VERT, SHADOW_FRAG)?;
        let scene_program = link_program(&gl, SCENE_VERT, SCENE_FRAG)?;
        let riso_program = link_program(&gl, RISO_VERT, RISO_FRAG)?;

        let shadow_uniforms = ShadowUniforms {
            light_vp: gl.get_uniform_location(&shadow_program, "u_light_vp"),
            model: gl.get_uniform_location(&shadow_program, "u_model"),
        };

        let scene_uniforms = SceneUniforms {
            view_proj: gl.get_uniform_location(&scene_program, "u_view_proj"),
            view: gl.get_uniform_location(&scene_program, "u_view"),
            model: gl.get_uniform_location(&scene_program, "u_model"),
            light_vp: gl.get_uniform_location(&scene_program, "u_light_vp"),
            shadow_map: gl.get_uniform_location(&scene_program, "u_shadow_map"),
            light_dir: gl.get_uniform_location(&scene_program, "u_light_dir"),
            camera_pos: gl.get_uniform_location(&scene_program, "u_camera_pos"),
            die_pos: gl.get_uniform_location(&scene_program, "u_die_pos"),
            time: gl.get_uniform_location(&scene_program, "u_time"),
            settle_pulse: gl.get_uniform_location(&scene_program, "u_settle_pulse"),
            ripples: gl.get_uniform_location(&scene_program, "u_ripples[0]"),
            table_waves: gl.get_uniform_location(&scene_program, "u_table_waves[0]"),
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
            GL::DEPTH_COMPONENT24 as i32,
            SHADOW_MAP_SIZE,
            SHADOW_MAP_SIZE,
            0,
            GL::DEPTH_COMPONENT,
            GL::UNSIGNED_INT,
            None,
        )
        .map_err(|e| format!("shadow texture alloc failed: {e:?}"))?;
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);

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
        let table_mesh = upload_mesh(&gl, &build_table_mesh(28.0))?;

        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.bind_texture(GL::TEXTURE_2D, None);

        let mut renderer = Self {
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
            table_mesh,
        };

        renderer.allocate_scene_targets(width, height)?;
        Ok(renderer)
    }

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

    fn allocate_scene_targets(&mut self, width: i32, height: i32) -> Result<(), String> {
        let gl = &self.gl;
        for tex in [&self.scene_inks_tex, &self.scene_normal_depth_tex] {
            gl.bind_texture(GL::TEXTURE_2D, Some(tex));
            gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                GL::TEXTURE_2D,
                0,
                GL::RGBA8 as i32,
                width,
                height,
                0,
                GL::RGBA,
                GL::UNSIGNED_BYTE,
                None,
            )
            .map_err(|e| format!("scene attachment alloc failed: {e:?}"))?;
            gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::LINEAR as i32);
            gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::LINEAR as i32);
            gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
            gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);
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

    pub fn render(&self, die: &DiePhysics, camera: &DieCamera, time: f32) {
        let gl = &self.gl;
        let aspect = self.width as f32 / self.height.max(1) as f32;

        // Warm high key light from upper-left-front casting a sculptural diagonal shadow.
        let light_dir = Vec3::new(-0.56, 1.0, 0.42).normalize();
        let light_center = Vec3::new(die.position.x, 0.4, die.position.z);
        let light_pos = light_center + light_dir * 8.0;
        let light_view = Mat4::look_at_rh(light_pos, light_center, Vec3::Y);
        let light_proj = Mat4::orthographic_rh_gl(-3.6, 3.6, -3.6, 3.6, 1.0, 18.0);
        let light_vp = light_proj * light_view;

        let die_model = Mat4::from_rotation_translation(die.orientation, die.position);
        // Keep tabletop centered beneath the camera focus so the die can roll infinitely.
        let table_model = Mat4::from_translation(Vec3::new(camera.focus.x, 0.0, camera.focus.z));

        // === PASS 1: SHADOW MAP ===
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.shadow_fbo));
        gl.viewport(0, 0, SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
        gl.enable(GL::DEPTH_TEST);
        gl.depth_mask(true);
        gl.enable(GL::CULL_FACE);
        gl.cull_face(GL::FRONT); // Front-face culling reduces shadow acne cleanly.
        gl.clear(GL::DEPTH_BUFFER_BIT);

        gl.use_program(Some(&self.shadow_program));
        gl.uniform_matrix4fv_with_f32_array(
            self.shadow_uniforms.light_vp.as_ref(),
            false,
            &light_vp.to_cols_array(),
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

        // === PASS 2: MRT SCENE (INK DENSITIES + NORMAL/DEPTH) ===
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.scene_fbo));
        gl.viewport(0, 0, self.width, self.height);
        gl.cull_face(GL::BACK);
        gl.enable(GL::DEPTH_TEST);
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

        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.shadow_depth_tex));
        gl.uniform1i(self.scene_uniforms.shadow_map.as_ref(), 0);

        // Draw infinite paper tabletop
        gl.uniform_matrix4fv_with_f32_array(
            self.scene_uniforms.model.as_ref(),
            false,
            &table_model.to_cols_array(),
        );
        gl.bind_vertex_array(Some(&self.table_mesh.vao));
        gl.draw_elements_with_i32(
            GL::TRIANGLES,
            self.table_mesh.index_count,
            GL::UNSIGNED_INT,
            0,
        );

        // Draw sculpted 3D die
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
    unsafe {
        let view = Float32Array::view(&mesh.vertices);
        gl.buffer_data_with_array_buffer_view(GL::ARRAY_BUFFER, &view, GL::STATIC_DRAW);
    }

    gl.bind_buffer(GL::ELEMENT_ARRAY_BUFFER, Some(&ibo));
    unsafe {
        let view = Uint32Array::view(&mesh.indices);
        gl.buffer_data_with_array_buffer_view(GL::ELEMENT_ARRAY_BUFFER, &view, GL::STATIC_DRAW);
    }

    let stride = (VERTEX_STRIDE_FLOATS * std::mem::size_of::<f32>()) as i32;
    let f32_size = std::mem::size_of::<f32>() as i32;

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
        index_count: mesh.indices.len() as i32,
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
            .unwrap_or_else(|| "unknown shader compile error".to_string());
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
            .unwrap_or_else(|| "unknown program link error".to_string());
        gl.delete_program(Some(&program));
        Err(log)
    }
}
