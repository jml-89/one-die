//! WebGL2 resource helpers: mesh upload and shader program compilation.

use js_sys::{Float32Array, Uint32Array};
use one_die_meshes::{CpuMesh, VERTEX_STRIDE_FLOATS};
use web_sys::{
    WebGl2RenderingContext as GL, WebGlBuffer, WebGlProgram, WebGlShader, WebGlVertexArrayObject,
};

pub(crate) struct MeshGpu {
    pub(crate) vao: WebGlVertexArrayObject,
    pub(crate) _vbo: WebGlBuffer,
    pub(crate) _ibo: WebGlBuffer,
    pub(crate) index_count: i32,
}

pub(crate) fn upload_mesh(gl: &GL, mesh: &CpuMesh) -> Result<MeshGpu, String> {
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

pub(crate) fn compile_shader(
    gl: &GL,
    shader_type: u32,
    source: &str,
) -> Result<WebGlShader, String> {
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

pub(crate) fn link_program(
    gl: &GL,
    vert_src: &str,
    frag_src: &str,
) -> Result<WebGlProgram, String> {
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
