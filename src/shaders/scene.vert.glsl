#version 300 es
precision highp float;

layout(location = 0) in vec3 a_position;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec3 a_local_pos;
layout(location = 3) in float a_face_id;

uniform mat4 u_view_proj;
uniform mat4 u_view;
uniform mat4 u_model;
uniform mat4 u_light_vp;

out vec3 v_world_pos;
out vec3 v_world_normal;
out vec3 v_view_normal;
out float v_view_depth;
out vec3 v_local_pos;
out float v_face_id;
out vec4 v_light_space_pos;

void main() {
    vec4 world = u_model * vec4(a_position, 1.0);
    v_world_pos = world.xyz;

    mat3 normal_mat = transpose(inverse(mat3(u_model)));
    v_world_normal = normalize(normal_mat * a_normal);
    v_view_normal = normalize(mat3(u_view) * v_world_normal);

    vec4 view_pos = u_view * world;
    v_view_depth = -view_pos.z;

    v_local_pos = a_local_pos;
    v_face_id = a_face_id;
    v_light_space_pos = u_light_vp * world;

    gl_Position = u_view_proj * world;
}
