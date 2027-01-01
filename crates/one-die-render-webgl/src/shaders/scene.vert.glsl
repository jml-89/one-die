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
// Bed field: r = bed height, g = biome climate. Skin field: r = water-skin height.
uniform highp sampler2D u_bed_field;
uniform highp sampler2D u_skin_field;
// x = bed field texel size, y = skin field texel size (world units).
uniform vec2 u_field_texel;
// Living water state: x = calmness (0..1), y = eye_charge (0..1), z = awakening_pulse (0..1), w = time.
uniform vec4 u_water_fx;

out vec3 v_world_pos;
out vec3 v_world_normal;
out vec3 v_view_normal;
out float v_view_depth;
out vec3 v_local_pos;
out float v_face_id;
out vec4 v_light_space_pos;

// Terrain fields: the pond's shape, sampled on the CPU from the simulation's own terrain
// functions (`one_die_scene::FieldFrame`). There is deliberately no terrain formula in this
// shader; to change the shape of the pond, change `one-die-terrain`.
//
// A field is toroidal: the sample for world position `(gx, gz) * texel_size` lives at texel
// `(gx mod N, gz mod N)`, N a power of two.
vec4 field_texel(highp sampler2D field, ivec2 g) {
    return texelFetch(field, g & (textureSize(field, 0) - 1), 0);
}

// Bilinear reconstruction of a field at world position `wp`.
vec4 sample_field(highp sampler2D field, float texel_size, vec2 wp) {
    vec2 g = wp / texel_size;
    vec2 base = floor(g);
    vec2 t = g - base;
    ivec2 i = ivec2(base);
    vec4 a = field_texel(field, i);
    vec4 b = field_texel(field, i + ivec2(1, 0));
    vec4 c = field_texel(field, i + ivec2(0, 1));
    vec4 d = field_texel(field, i + ivec2(1, 1));
    return mix(mix(a, b, t.x), mix(c, d, t.x), t.y);
}

// Slope `(d/dx, d/dz)` of a field's first channel at `wp`, by central differences `reach` apart.
vec2 field_slope(highp sampler2D field, float texel_size, vec2 wp, float reach) {
    float hx = sample_field(field, texel_size, wp + vec2(reach, 0.0)).r
        - sample_field(field, texel_size, wp - vec2(reach, 0.0)).r;
    float hz = sample_field(field, texel_size, wp + vec2(0.0, reach)).r
        - sample_field(field, texel_size, wp - vec2(0.0, reach)).r;
    return vec2(hx, hz) / (2.0 * reach);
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
        // Mode 4: pond floor grid, lifted onto the bed field.
        vec2 wp = world.xz;
        world.y = sample_field(u_bed_field, u_field_texel.x, wp).r;
        vec2 slope = field_slope(u_bed_field, u_field_texel.x, wp, u_field_texel.x * 3.0);
        world_n = normalize(vec3(-slope.x, 1.0, -slope.y));
    } else if (u_anim_params.w > 4.5) {
        // Mode 5: water-skin grid, lifted onto this frame's skin field.
        vec2 wp = world.xz;
        world.y = sample_field(u_skin_field, u_field_texel.y, wp).r;
        vec2 slope = field_slope(u_skin_field, u_field_texel.y, wp, u_field_texel.y);
        world_n = normalize(vec3(-slope.x * 2.2, 1.0, -slope.y * 2.2));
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
