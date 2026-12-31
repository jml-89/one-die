#version 300 es
precision highp float;

layout(location = 0) in vec3 a_position;

uniform mat4 u_light_vp;
uniform mat4 u_model;
// Per-mesh organic animation: x = phase, y = amp, z = freq, w = mode (0 rigid, 1 fish, 2 turtle, 3 kelp).
uniform vec4 u_anim_params;

vec3 apply_pond_anim(vec3 pos, vec4 anim) {
    if (anim.w < 0.5) {
        return pos;
    } else if (anim.w < 1.5) {
        float flex = clamp((0.24 - pos.x) / 0.85, 0.0, 1.45);
        pos.z += sin(anim.x - pos.x * anim.z) * anim.y * flex * flex;
        pos.z += sin(anim.x) * anim.y * 0.08;
        return pos;
    } else if (anim.w < 2.5) {
        float mask = smoothstep(0.15, 0.25, abs(pos.z));
        float side = (pos.z >= 0.0) ? 0.0 : 0.65;
        float front = (pos.x >= 0.0) ? 0.0 : 1.55;
        pos.x += sin(anim.x + side + front) * anim.y * mask;
        pos.y += cos(anim.x + side + front) * anim.y * 0.45 * mask;
        return pos;
    } else {
        float h = max(pos.y, 0.0);
        float sway = h * h * anim.y;
        pos.x += sin(anim.x + h * anim.z) * sway;
        pos.z += cos(anim.x * 0.78 + h * anim.z) * sway * 0.72;
        return pos;
    }
}

void main() {
    vec3 animated = apply_pond_anim(a_position, u_anim_params);
    gl_Position = u_light_vp * u_model * vec4(animated, 1.0);
}
