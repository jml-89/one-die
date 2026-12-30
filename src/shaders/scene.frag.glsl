#version 300 es
precision highp float;

in vec3 v_world_pos;
in vec3 v_world_normal;
in vec3 v_view_normal;
in float v_view_depth;
in vec3 v_local_pos;
in float v_face_id;
in vec4 v_light_space_pos;

uniform sampler2D u_shadow_map;
uniform vec3 u_light_dir;
uniform vec3 u_camera_pos;
uniform vec3 u_die_pos;
uniform float u_time;
uniform float u_settle_pulse;
// Each ripple: xy = world xz, z = age (seconds, <0 inactive), w = strength.
uniform vec4 u_ripples[8];
// Each table wave: xy = origin world xz, z = age (seconds, <0 inactive), w = strength.
uniform vec4 u_table_waves[4];

layout(location = 0) out vec4 out_inks;
layout(location = 1) out vec4 out_normal_depth;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float value_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Rotated 2-octave organic value noise to avoid axis-aligned blocky artifacts.
float organic_noise(vec2 p) {
    const mat2 ROT = mat2(0.80, -0.60, 0.60, 0.80);
    float n1 = value_noise(p);
    float n2 = value_noise(ROT * p * 2.13 + vec2(11.7, 5.3));
    return n1 * 0.62 + n2 * 0.38;
}

// Analytical pip SDF on local die coordinates so pips remain razor-sharp at any magnification.
// Returns vec2(pip_fill, is_ace).
vec2 eval_die_pips(vec3 p) {
    vec3 ap = abs(p);
    const float S = 0.215;
    const float R_PIP = 0.079;
    const float R_ACE = 0.112;
    const float FLAT_LIMIT = 0.405;

    // Identify dominant face axis and face-local 2D coordinates matching die_mesh.rs.
    int face = 0;
    vec2 uv = vec2(0.0);

    if (ap.y >= ap.x && ap.y >= ap.z) {
        if (p.y > 0.0) {
            face = 1; // +Y = 1 (right = +X, up = -Z)
            uv = vec2(p.x, -p.z);
        } else {
            face = 6; // -Y = 6 (right = +X, up = +Z)
            uv = vec2(p.x, p.z);
        }
    } else if (ap.z >= ap.x && ap.z >= ap.y) {
        if (p.z > 0.0) {
            face = 2; // +Z = 2 (right = +X, up = +Y)
            uv = vec2(p.x, p.y);
        } else {
            face = 5; // -Z = 5 (right = -X, up = +Y)
            uv = vec2(-p.x, p.y);
        }
    } else {
        if (p.x > 0.0) {
            face = 3; // +X = 3 (right = -Z, up = +Y)
            uv = vec2(-p.z, p.y);
        } else {
            face = 4; // -X = 4 (right = +Z, up = +Y)
            uv = vec2(p.z, p.y);
        }
    }

    // Never bleed pips onto bevel corners.
    if (max(abs(uv.x), abs(uv.y)) > FLAT_LIMIT) {
        return vec2(0.0);
    }

    float min_d = 10.0;
    float radius = (face == 1) ? R_ACE : R_PIP;

    if (face == 1) {
        min_d = length(uv);
    } else if (face == 2) {
        min_d = min(length(uv - vec2(-S, S)), length(uv - vec2(S, -S)));
    } else if (face == 3) {
        min_d = min(length(uv), min(length(uv - vec2(-S, S)), length(uv - vec2(S, -S))));
    } else if (face == 4) {
        min_d = length(abs(uv) - vec2(S, S));
    } else if (face == 5) {
        min_d = min(length(uv), length(abs(uv) - vec2(S, S)));
    } else if (face == 6) {
        vec2 q = vec2(abs(uv.x) - S, abs(uv.y));
        min_d = min(length(vec2(q.x, q.y - S)), length(q));
    }

    // Soft ink-press edge with anti-aliasing.
    float aa = max(fwidth(min_d), 0.003);
    float fill = 1.0 - smoothstep(radius - aa * 1.4, radius + aa * 0.6, min_d);
    return vec2(fill, face == 1 ? 1.0 : 0.0);
}

// Smooth 9-tap rotated shadow map lookup.
float sample_shadow(vec4 light_pos) {
    vec3 proj = light_pos.xyz / light_pos.w;
    proj = proj * 0.5 + 0.5;
    if (proj.x < 0.01 || proj.x > 0.99 || proj.y < 0.01 || proj.y > 0.99 || proj.z > 1.0) {
        return 0.0;
    }

    vec2 texel = 1.0 / vec2(textureSize(u_shadow_map, 0));
    float bias = 0.0035;
    float occ = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            float d = texture(u_shadow_map, proj.xy + vec2(float(x), float(y)) * texel * 1.85).r;
            occ += (proj.z - bias > d) ? 1.0 : 0.0;
        }
    }
    return occ / 9.0;
}

void main() {
    vec3 N = normalize(v_world_normal);
    vec3 L = normalize(u_light_dir);
    vec3 V = normalize(u_camera_pos - v_world_pos);

    // Secondary soft warm fill light from camera-left so the two visible vertical faces of the cube
    // always separate cleanly into distinct light / mid-tone / deep-cobalt risograph planes.
    vec3 L_fill = normalize(vec3(-0.78, 0.36, 0.51));

    float cobalt = 0.0;
    float vermilion = 0.0;
    float black = 0.0;
    float mask = 0.0;

    if (v_face_id > 0.5) {
        // === DIE SURFACE ===
        mask = 1.0;

        float ndl = dot(N, L);
        float ndl_fill = clamp(dot(N, L_fill) * 0.5 + 0.5, 0.0, 1.0);

        // Combine directional key + subtle left-side fill so every face gets crisp architectural volume.
        float wrap = clamp((ndl + 0.25) / 1.25, 0.0, 1.0);
        float shade = 1.0 - clamp(wrap * 0.82 + ndl_fill * 0.24, 0.0, 1.0);

        float cobalt_shade = smoothstep(0.14, 0.90, shade) * 0.78;

        // Distinct plane separation: top faces stay airy warm cream, side faces step into cobalt halftone.
        float side_tone = (1.0 - clamp(N.y * 0.5 + 0.5, 0.0, 1.0)) * 0.20;
        cobalt = clamp(cobalt_shade + side_tone * 0.42, 0.0, 0.84);

        // Warm risograph vermilion rim/bevel blush on sunlit grazing edges.
        float rim = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 2.2);
        float lit_rim = rim * smoothstep(-0.15, 0.65, ndl);
        vermilion = lit_rim * 0.36;

        // Subtle bevel wear warmth + delicate inked corner highlight along rounded edges.
        vec3 ap = abs(v_local_pos);
        float bevel_edge = smoothstep(0.355, 0.465, max(min(ap.x, ap.y), max(min(ap.y, ap.z), min(ap.x, ap.z))));
        vermilion += bevel_edge * 0.095 * wrap;
        // Subtle inner edge crease accent on shadowed bevels so two shaded faces stay sculpted.
        black = smoothstep(0.68, 1.0, shade) * 0.16 + bevel_edge * (1.0 - wrap) * 0.14;

        // Sculpted analytical pips: Ace (1) in Fluorescent Vermilion, 2-6 in rich Soy Charcoal + Cobalt depth.
        vec2 pip = eval_die_pips(v_local_pos);
        if (pip.x > 0.001) {
            if (pip.y > 0.5) {
                // Iconic vermilion ace pip with slight ink pooling toward center/rim.
                vermilion = mix(vermilion, 0.98, pip.x);
                cobalt = mix(cobalt, 0.06 + shade * 0.14, pip.x);
                black = mix(black, 0.08 + shade * 0.12, pip.x);
            } else {
                // Deep charcoal-cobalt artisan pips.
                black = mix(black, 0.86, pip.x);
                cobalt = mix(cobalt, 0.50, pip.x);
                vermilion = mix(vermilion, 0.03, pip.x);
            }
        }
    } else {
        // === INFINITE PAPER TABLETOP ===
        mask = 0.0;

        // Directional cast shadow from shadow map, softened slightly as die rises into the air.
        float height_above = max(u_die_pos.y - 0.5, 0.0);
        float raw_shadow = sample_shadow(v_light_space_pos);
        float shadow_fade = exp(-height_above * 0.24);
        float cast_shadow = raw_shadow * shadow_fade;

        // Tight, grounded contact ambient occlusion directly beneath the die footprint.
        vec2 d_xz = v_world_pos.xz - u_die_pos.xz;
        float dist_sq = dot(d_xz, d_xz);
        float ao_radius = 0.46 + height_above * 0.26;
        float contact_ao = exp(-dist_sq / (ao_radius * ao_radius)) * exp(-height_above * 1.45);

        // Cobalt halftone cast shadow + subtle vermilion warmth along shadow penumbra.
        cobalt += cast_shadow * 0.58 + contact_ao * 0.30;
        black += contact_ao * 0.32 + cast_shadow * 0.11;
        vermilion += smoothstep(0.08, 0.45, cast_shadow) * (1.0 - smoothstep(0.45, 0.92, cast_shadow)) * 0.14;

        // Subtle settle ink-halo right when the die comes to rest.
        if (u_settle_pulse > 0.01) {
            float r = length(d_xz);
            float ring_r = 0.62 + (1.0 - u_settle_pulse) * 0.40;
            float ring = exp(-pow((r - ring_r) / 0.10, 2.0)) * u_settle_pulse;
            vermilion += ring * 0.26;
        }

        // Dynamic impact ink-stamp ripples left on the paper at each bounce point.
        for (int i = 0; i < 8; i++) {
            vec4 rip = u_ripples[i];
            if (rip.z >= 0.0 && rip.z < 3.2) {
                float t = rip.z;
                float dist = length(v_world_pos.xz - rip.xy);
                float expand = 0.22 + pow(t, 0.62) * (0.72 + rip.w * 0.45);
                float band = exp(-pow((dist - expand) / (0.08 + t * 0.032), 2.0));
                float fade = exp(-t * 1.38) * rip.w;
                float organic = 0.62 + 0.58 * organic_noise(v_world_pos.xz * 6.5 + rip.xy * 3.1);
                float stamp = band * fade * organic;

                // Warm vermilion outer ring + cobalt inner dust smudge.
                vermilion += stamp * 0.46;
                float inner_dust = exp(-dist * dist / (0.18 + t * 0.10)) * exp(-t * 1.85) * rip.w * organic;
                cobalt += inner_dust * 0.22;
            }
        }

        // Expanding ink waves triggered by tapping the paper tabletop (synchronized with physics TABLE_WAVE_SPEED = 5.2).
        const float TABLE_WAVE_SPEED = 5.2;
        for (int i = 0; i < 4; i++) {
            vec4 w = u_table_waves[i];
            if (w.z >= 0.0 && w.z < 2.6) {
                float t = w.z;
                float dist = length(v_world_pos.xz - w.xy);
                float wave_r = t * TABLE_WAVE_SPEED;
                float organic = 0.68 + 0.50 * organic_noise(v_world_pos.xz * 5.8 + w.xy * 2.7);
                float fade = exp(-t * 1.08) * w.w * organic;

                // Crisp primary cobalt wavefront crest with slightly offset vermilion risograph overprint edge.
                float crest_w = 0.085 + t * 0.045;
                float d_crest = (dist - wave_r) / crest_w;
                float crest = exp(-(d_crest * d_crest));
                float d_verm = (dist - (wave_r - 0.055)) / (crest_w * 0.85);
                float verm_edge = exp(-(d_verm * d_verm));

                // Secondary trailing concentric ripple.
                float trail_r = wave_r - 0.36;
                float trail_mask = smoothstep(0.0, 0.22, trail_r);
                float d_trail = (dist - max(trail_r, 0.0)) / (0.072 + t * 0.04);
                float trail = exp(-(d_trail * d_trail)) * trail_mask * 0.55;

                // Delicate third echo ring for a lush multi-ripple wave train.
                float echo_r = wave_r - 0.68;
                float echo_mask = smoothstep(0.0, 0.25, echo_r);
                float d_echo = (dist - max(echo_r, 0.0)) / (0.068 + t * 0.045);
                float echo = exp(-(d_echo * d_echo)) * echo_mask * 0.28;

                // Brief tactile ink drop right at the fingertip tap point.
                float tap_dot = exp(-dist * dist / (0.025 + t * 0.09)) * exp(-t * 5.2) * w.w * organic;

                cobalt += (crest * 0.64 + trail * 0.44 + echo * 0.26) * fade + tap_dot * 0.46;
                vermilion += (verm_edge * 0.34 + trail * 0.16) * fade + tap_dot * 0.38;
                black += crest * 0.12 * fade;
            }
        }

        // Subtle world-anchored organic paper print specks (rotated multi-octave so never blocky).
        float dust_c = organic_noise(v_world_pos.xz * 3.6 + vec2(3.1, 7.4))
            * organic_noise(v_world_pos.xz * 13.7 + vec2(19.3, 4.7));
        float dust_v = organic_noise(v_world_pos.xz * 4.9 + vec2(27.2, 11.8))
            * organic_noise(v_world_pos.xz * 15.1 + vec2(8.6, 21.4));
        cobalt += smoothstep(0.60, 0.84, dust_c) * 0.14;
        vermilion += smoothstep(0.64, 0.86, dust_v) * 0.11;
    }

    out_inks = vec4(clamp(cobalt, 0.0, 1.0), clamp(vermilion, 0.0, 1.0), clamp(black, 0.0, 1.0), mask);

    vec3 vn = normalize(v_view_normal) * 0.5 + 0.5;
    float norm_depth = clamp((v_view_depth - 0.2) / 14.0, 0.0, 1.0);
    out_normal_depth = vec4(vn, norm_depth);
}
