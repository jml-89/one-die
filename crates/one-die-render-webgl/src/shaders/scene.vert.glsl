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
// Per-mesh organic animation:
// x = phase, y = amp, z = freq,
// w = mode (0 rigid, 1 fish, 2 turtle, 3 kelp, 4 3D bathymetry pond bed, 5 living water-skin).
uniform vec4 u_anim_params;
// Nearest Spiral Basin weird attractor: xy = center xz, z = eye_radius, w = spin (+1/-1).
uniform vec4 u_basin_info;
// Living water state: x = calmness (0..1), y = eye_charge (0..1), z = awakening_pulse (0..1), w = time.
uniform vec4 u_water_fx;

out vec3 v_world_pos;
out vec3 v_world_normal;
out vec3 v_view_normal;
out float v_view_depth;
out vec3 v_local_pos;
out float v_face_id;
out vec4 v_light_space_pos;

// Exact match with `pond_field::bed_y_with_basin` so kelp, stone ring, and floor align seamlessly.
float eval_bed_y(vec2 wp, vec4 basin) {
    float w1 = sin(wp.x * 0.145 + wp.y * 0.085 + 0.4)
        * cos(wp.y * 0.135 - wp.x * 0.075 + 1.1);
    float w2 = sin(wp.x * 0.27 - wp.y * 0.22 + 2.3) * 0.55
        + cos(wp.x * 0.11 + wp.y * 0.29 - 0.8) * 0.45;
    float raw = 0.5 + 0.34 * w1 + 0.18 * w2;

    float shelf = smoothstep(0.30, 0.72, raw);
    float y = -1.95 - shelf * 2.55;

    float origin_d = length(wp);
    float start_shoal = 1.0 - smoothstep(3.2, 7.6, origin_d);
    y = y + (-2.05 - y) * start_shoal * 0.88;

    float bd = length(wp - basin.xy);
    float outer_bowl = 1.0 - smoothstep(basin.z * 1.45, basin.z * 4.2, bd);
    float inner_pit = 1.0 - smoothstep(basin.z * 0.45, basin.z * 1.75, bd);
    float dr = bd - basin.z * 3.15;
    float rim_w = basin.z * 1.15;
    float rim_bump = exp(-(dr * dr) / max(rim_w * rim_w, 0.1)) * 0.34;
    y += rim_bump;
    y -= outer_bowl * 1.85 + inner_pit * 1.15;

    float micro = sin(wp.x * 0.82 + 0.7) * cos(wp.y * 0.76 - 1.2) * 0.08;
    return clamp(y + micro, -6.15, -1.65);
}

// Exact match with `pond_field::surface_height` for living surface-tension swells.
float eval_surface_y(vec2 wp, vec4 basin, float t, float calmness) {
    float bd = length(wp - basin.xy);
    float in_eye = 1.0 - smoothstep(basin.z * 0.45, basin.z * 1.15, bd);
    float agitation = 1.0 - clamp(calmness, 0.0, 1.0);

    float swell1 = sin(wp.x * 0.48 + wp.y * 0.31 + t * 1.15);
    float swell2 = cos(wp.x * -0.34 + wp.y * 0.56 - t * 0.88);
    float chop = sin(wp.x * 1.35 - wp.y * 1.18 + t * 2.9) * agitation * 0.45;

    float dr = bd - basin.z * 1.55;
    float rw = basin.z * 1.1;
    float rim_ring = exp(-(dr * dr) / max(rw * rw, 0.1))
        * sin(bd * 2.4 - t * 1.55) * 0.35;

    float amp = (0.022 + agitation * 0.016) * (1.0 - in_eye * 0.78);
    return (swell1 * 0.52 + swell2 * 0.38 + chop + rim_ring) * amp;
}

vec3 apply_pond_anim(vec3 pos, vec4 anim) {
    if (anim.w < 0.5 || anim.w > 3.5) {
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
    vec3 world_n;

    if (u_anim_params.w > 3.5 && u_anim_params.w < 4.5) {
        // Mode 4: Sculpted 3D bathymetry pond floor with analytical cliff/shelf normals.
        vec2 wp = world.xz;
        world.y = eval_bed_y(wp, u_basin_info);
        float eps = 0.42;
        float hx = (eval_bed_y(wp + vec2(eps, 0.0), u_basin_info)
            - eval_bed_y(wp - vec2(eps, 0.0), u_basin_info)) / (2.0 * eps);
        float hz = (eval_bed_y(wp + vec2(0.0, eps), u_basin_info)
            - eval_bed_y(wp - vec2(0.0, eps), u_basin_info)) / (2.0 * eps);
        world_n = normalize(vec3(-hx, 1.0, -hz));
    } else if (u_anim_params.w > 4.5) {
        // Mode 5: Living undulating water-skin plane.
        vec2 wp = world.xz;
        float t = u_water_fx.w;
        float calm = u_water_fx.x;
        world.y = -0.002 + eval_surface_y(wp, u_basin_info, t, calm);
        float eps = 0.25;
        float hx = (eval_surface_y(wp + vec2(eps, 0.0), u_basin_info, t, calm)
            - eval_surface_y(wp - vec2(eps, 0.0), u_basin_info, t, calm)) / (2.0 * eps);
        float hz = (eval_surface_y(wp + vec2(0.0, eps), u_basin_info, t, calm)
            - eval_surface_y(wp - vec2(0.0, eps), u_basin_info, t, calm)) / (2.0 * eps);
        world_n = normalize(vec3(-hx * 2.2, 1.0, -hz * 2.2));
    } else {
        mat3 normal_mat = transpose(inverse(mat3(u_model)));
        world_n = normalize(normal_mat * a_normal);
    }

    v_world_pos = world.xyz;
    v_world_normal = world_n;
    v_view_normal = normalize(mat3(u_view) * world_n);

    vec4 view_pos = u_view * world;
    v_view_depth = -view_pos.z;

    v_local_pos = a_local_pos;
    v_face_id = a_face_id;
    v_light_space_pos = u_light_vp * world;

    gl_Position = u_view_proj * world;
}
