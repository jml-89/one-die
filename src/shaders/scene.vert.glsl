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
// Per-mesh organic animation: x = phase, y = amp, z = freq, w = mode (0 rigid, 1 fish, 2 turtle, 3 kelp).
uniform vec4 u_anim_params;

out vec3 v_world_pos;
out vec3 v_world_normal;
out vec3 v_view_normal;
out float v_view_depth;
out vec3 v_local_pos;
out float v_face_id;
out vec4 v_light_space_pos;

vec3 apply_pond_anim(vec3 pos, vec4 anim) {
    if (anim.w < 0.5) {
        return pos;
    } else if (anim.w < 1.5) {
        // Sinusoidal fish / koi / minnow / leviathan body-and-tail swim wave.
        float flex = clamp((0.24 - pos.x) / 0.85, 0.0, 1.45);
        pos.z += sin(anim.x - pos.x * anim.z) * anim.y * flex * flex;
        pos.z += sin(anim.x) * anim.y * 0.08;
        return pos;
    } else if (anim.w < 2.5) {
        // Rhythmic pond turtle flipper paddling on outer |z| limbs.
        float mask = smoothstep(0.15, 0.25, abs(pos.z));
        float side = (pos.z >= 0.0) ? 0.0 : 0.65;
        float front = (pos.x >= 0.0) ? 0.0 : 1.55;
        pos.x += sin(anim.x + side + front) * anim.y * mask;
        pos.y += cos(anim.x + side + front) * anim.y * 0.45 * mask;
        return pos;
    } else {
        // Gentle underwater kelp / reed sway rooted at y = 0.
        float h = max(pos.y, 0.0);
        float sway = h * h * anim.y;
        pos.x += sin(anim.x + h * anim.z) * sway;
        pos.z += cos(anim.x * 0.78 + h * anim.z) * sway * 0.72;
        return pos;
    }
}

void main() {
    vec3 animated = apply_pond_anim(a_position, u_anim_params);
    vec4 world = u_model * vec4(animated, 1.0);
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
