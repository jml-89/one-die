#version 300 es
precision highp float;

in vec2 v_uv;

uniform sampler2D u_scene_inks;
uniform sampler2D u_scene_normal_depth;
uniform vec2 u_resolution;
uniform float u_time;
uniform float u_impact_jolt;

out vec4 frag_color;

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float value_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + vec2(1.0, 0.0));
    float c = hash12(i + vec2(0.0, 1.0));
    float d = hash12(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Rotated risograph halftone dot screen blended with organic soy-ink grain.
float riso_screen(vec2 frag_px, float density, float angle_rad, float cell_px, float boil_seed) {
    if (density <= 0.004) {
        return 0.0;
    }

    float c = cos(angle_rad);
    float s = sin(angle_rad);
    mat2 rot = mat2(c, -s, s, c);

    // Subtle organic boil jitter in screen alignment so the print feels alive.
    vec2 jitter = vec2(
        hash12(vec2(boil_seed, angle_rad * 7.3)) - 0.5,
        hash12(vec2(angle_rad * 11.1, boil_seed)) - 0.5
    ) * 0.75;

    vec2 p = rot * (frag_px + jitter) / cell_px;
    vec2 cell = fract(p) - 0.5;
    float dist_dot = length(cell) * 1.42; // 0 at dot center, ~1 at corner

    // Fine stochastic soy-ink stipple noise (paper tooth + drum grain).
    float grain = hash12(floor(frag_px * 0.65) + vec2(boil_seed * 13.7, angle_rad * 29.0));
    float coarse = value_noise(frag_px * 0.09 + vec2(boil_seed * 3.1, -boil_seed * 2.3));

    // Combine crisp halftone dot coverage with organic stipple softness.
    float dot_radius = sqrt(clamp(density, 0.0, 1.0)) * 0.96;
    float halftone = 1.0 - smoothstep(dot_radius - 0.14, dot_radius + 0.12, dist_dot + (grain - 0.5) * 0.22);

    // Smooth tonal wash underneath so shading feels rich rather than harsh 1-bit dithering.
    float stipple = smoothstep(0.10, 0.92, density * 1.08 + (grain - 0.5) * 0.36 + (coarse - 0.5) * 0.16);
    float ink = mix(stipple, halftone, 0.58);

    // Preserve solid velvety ink for very dense regions (pips & bold contours) with microscopic tooth.
    float solid_blend = smoothstep(0.76, 0.95, density);
    float paper_pinhole = 1.0 - smoothstep(0.90, 1.0, grain) * 0.14;
    return mix(ink, density * paper_pinhole, solid_blend);
}

// Sobel depth + normal edge detector for hand-inked contour lines.
float detect_ink_edges(vec2 uv, vec2 texel, float boil_seed) {
    // Organic living line-boil displacement (1px subtle hand-drawn wobble at 7.5fps).
    vec2 wobble = vec2(
        value_noise(uv * 38.0 + vec2(boil_seed * 4.7, 1.3)) - 0.5,
        value_noise(uv * 38.0 + vec2(9.2, boil_seed * 5.3)) - 0.5
    ) * texel * 1.35;

    vec2 u = uv + wobble;
    float step_px = 1.25;
    vec2 dx = vec2(texel.x * step_px, 0.0);
    vec2 dy = vec2(0.0, texel.y * step_px);

    vec4 tl = texture(u_scene_normal_depth, u - dx + dy);
    vec4 tc = texture(u_scene_normal_depth, u + dy);
    vec4 tr = texture(u_scene_normal_depth, u + dx + dy);
    vec4 ml = texture(u_scene_normal_depth, u - dx);
    vec4 mr = texture(u_scene_normal_depth, u + dx);
    vec4 bl = texture(u_scene_normal_depth, u - dx - dy);
    vec4 bc = texture(u_scene_normal_depth, u - dy);
    vec4 br = texture(u_scene_normal_depth, u + dx - dy);

    vec3 gx_n = -tl.rgb - 2.0 * ml.rgb - bl.rgb + tr.rgb + 2.0 * mr.rgb + br.rgb;
    vec3 gy_n = -tl.rgb - 2.0 * tc.rgb - tr.rgb + bl.rgb + 2.0 * bc.rgb + br.rgb;
    float edge_n = sqrt(dot(gx_n, gx_n) + dot(gy_n, gy_n));

    float gx_d = -tl.a - 2.0 * ml.a - bl.a + tr.a + 2.0 * mr.a + br.a;
    float gy_d = -tl.a - 2.0 * tc.a - tr.a + bl.a + 2.0 * bc.a + br.a;
    float edge_d = sqrt(gx_d * gx_d + gy_d * gy_d);

    // Bold silhouette outline on depth jump + delicate hand-inked crease on bevel folds and pip rims.
    float silhouette = smoothstep(0.035, 0.125, edge_d);
    float crease = smoothstep(0.34, 1.05, edge_n) * 0.44;
    return clamp(max(silhouette, crease), 0.0, 1.0);
}

void main() {
    vec2 texel = 1.0 / max(u_resolution, vec2(1.0));
    vec2 frag_px = v_uv * u_resolution;

    // Living stop-motion zine cadence (~7.5 fps) for paper boil & subtle ink registration breath.
    float boil_step = floor(u_time * 7.5);
    float slow_breath = u_time * 0.85;

    // Scale plate offset cleanly with viewport DPR / size so misregistration feels tactile on any screen.
    float px_scale = clamp(min(u_resolution.x, u_resolution.y) / 720.0, 0.75, 2.2);
    float jolt_px = u_impact_jolt * 3.8;

    vec4 center_sample = texture(u_scene_inks, v_uv);
    float die_mask = center_sample.a;
    float scene_depth = texture(u_scene_normal_depth, v_uv).a;
    // Deeper murky water gently widens risograph plate drift (thick-water refraction) and softens ink lines.
    float deep_t = smoothstep(0.36, 0.94, scene_depth) * (1.0 - smoothstep(0.85, 0.98, die_mask));
    float depth_drift = deep_t * 0.85;

    // Independent ink-plate misregistration vectors (classic risograph drum slip + aqueous depth drift).
    vec2 cobalt_off = (vec2(-1.65 - depth_drift, -1.15 - depth_drift * 0.45)
        + vec2(sin(slow_breath), cos(slow_breath * 0.73)) * 0.55
        + vec2(-jolt_px, -jolt_px * 0.6)) * px_scale * texel;

    vec2 vermilion_off = (vec2(1.85 + depth_drift * 0.85, 1.25 + depth_drift * 0.55)
        + vec2(cos(slow_breath * 0.91), sin(slow_breath * 1.13)) * 0.60
        + vec2(jolt_px * 0.9, jolt_px * 0.7)) * px_scale * texel;

    vec2 black_off = (vec2(0.25, -0.35)
        + vec2(sin(slow_breath * 0.5 + 1.2), cos(slow_breath * 0.6)) * 0.20) * px_scale * texel;

    float cobalt_raw = texture(u_scene_inks, clamp(v_uv + cobalt_off, 0.0, 1.0)).r;
    float vermilion_raw = texture(u_scene_inks, clamp(v_uv + vermilion_off, 0.0, 1.0)).g;
    float black_raw = texture(u_scene_inks, clamp(v_uv + black_off, 0.0, 1.0)).b;

    // Hand-inked living contour outlines: crisp charcoal in shallows, dissolving into soft cobalt in murk.
    float edge = detect_ink_edges(v_uv, texel * px_scale, boil_step);
    float edge_grain = 0.75 + 0.35 * value_noise(frag_px * 0.14 + vec2(boil_step * 7.1, boil_step * 2.9));
    float ink_line = edge * edge_grain;

    // Feed living outlines into the Soy Black plate and Cobalt plate with depth-dissolved charcoal softening.
    black_raw = clamp(max(black_raw, ink_line * mix(0.88, 0.30, deep_t)), 0.0, 1.0);
    cobalt_raw = clamp(max(cobalt_raw, ink_line * mix(0.28, 0.62, deep_t)), 0.0, 1.0);

    // Halftone dot spacing scaled to display density.
    float dot_cell = 4.2 * px_scale;
    float ink_cobalt = riso_screen(frag_px, cobalt_raw, radians(15.0), dot_cell, boil_step + 1.0);
    float ink_vermilion = riso_screen(frag_px, vermilion_raw, radians(75.0), dot_cell * 0.96, boil_step + 17.0);
    float ink_black = riso_screen(frag_px, black_raw, radians(45.0), dot_cell * 0.88, boil_step + 41.0);

    // === WARM COTTON RAG PAPER SUBSTRATE ===
    float fiber_fine = hash12(floor(frag_px * 0.85) + vec2(boil_step * 0.37, boil_step * 0.91));
    float fiber_med = value_noise(frag_px * 0.045 + vec2(boil_step * 0.11, 0.0));
    float fiber_streak = value_noise(vec2(frag_px.x * 0.014, frag_px.y * 0.11) + vec2(2.3, boil_step * 0.07));
    float paper_tooth = (fiber_fine - 0.5) * 0.036 + (fiber_med - 0.5) * 0.028 + (fiber_streak - 0.5) * 0.022;

    // Warm archival off-white paper, subtly brighter ivory on the die itself so it reads tactilely.
    vec3 table_paper = vec3(0.952, 0.922, 0.866) + vec3(paper_tooth, paper_tooth * 0.92, paper_tooth * 0.78);
    vec3 die_stock = vec3(0.985, 0.968, 0.928) + vec3(paper_tooth * 0.75);
    vec3 col = mix(table_paper, die_stock, die_mask);

    // Authentic translucent soy-ink risograph spot colors.
    const vec3 RISO_COBALT    = vec3(0.118, 0.295, 0.615); // Federal / Medium Blue
    const vec3 RISO_VERMILION = vec3(0.925, 0.285, 0.165); // Bright Fluorescent Orange-Red
    const vec3 RISO_BLACK     = vec3(0.135, 0.118, 0.106); // Warm Soy Charcoal

    // Subtractive multiplicative overprint blending: overlapping plates naturally mix into rich plum/indigo!
    col *= mix(vec3(1.0), RISO_COBALT, ink_cobalt * 0.86);
    col *= mix(vec3(1.0), RISO_VERMILION, ink_vermilion * 0.90);
    col *= mix(vec3(1.0), RISO_BLACK, ink_black * 0.91);

    // Very soft, organic paper-margin vignette so the center die feels intimate and framed.
    vec2 centered = (v_uv - 0.5) * vec2(u_resolution.x / max(u_resolution.y, 1.0), 1.0);
    float vig = smoothstep(0.55, 1.48, length(centered));
    col *= mix(vec3(1.0), vec3(0.925, 0.905, 0.865), vig * 0.65);

    // Subtle filmic paper contrast curve.
    col = clamp(col, 0.0, 1.0);
    frag_color = vec4(col, 1.0);
}
