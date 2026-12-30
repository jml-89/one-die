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
uniform float u_settle_face;
// Per-prop reactive modulation: x = pulse (0..1), y = bloom/charge (0..1).
uniform vec2 u_prop_fx;
// Each ripple: xy = world xz, z = age (seconds, <0 inactive), w = strength.
uniform vec4 u_ripples[8];
// Each table wave: xy = origin world xz, z = age (seconds, <0 inactive), w = strength.
uniform vec4 u_table_waves[4];
// Persistent paper marks stamped by settled die faces (1..6):
// a: xy = world xz, z = face (1..6), w = age (<0 inactive).
// b: x = yaw, y = scale, z = pulse, w = bloom.
uniform int u_mark_count;
uniform vec4 u_marks_a[24];
uniform vec4 u_marks_b[24];
// Cartographic survey threads woven by Face-4 Loom Shrines:
// a: xy = start xz, zw = end xz. b: x = progress (<0 inactive), y = pulse.
uniform int u_thread_count;
uniform vec4 u_threads_a[12];
uniform vec4 u_threads_b[12];
// Face-6 Grand Ink Tides: xy = origin xz, z = age (<0 inactive), w = strength.
uniform int u_tide_count;
uniform vec4 u_tides[2];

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

// Distance from point p to 2D line segment ab, returning vec2(dist, parametric_t).
vec2 dist_to_segment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float denom = max(dot(ba, ba), 1e-6);
    float h = clamp(dot(pa, ba) / denom, 0.0, 1.0);
    return vec2(length(pa - ba * h), h);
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

    // Secondary soft warm fill light from camera-left so visible vertical faces always
    // separate cleanly into distinct light / mid-tone / deep-cobalt risograph planes.
    vec3 L_fill = normalize(vec3(-0.78, 0.36, 0.51));

    float cobalt = 0.0;
    float vermilion = 0.0;
    float black = 0.0;
    float mask = 0.0;

    if (v_face_id > 9.5) {
        // === SCULPTED 3D RISOGRAPH WORLD PROPS ===
        mask = 0.88;

        float ndl = dot(N, L);
        float ndl_fill = clamp(dot(N, L_fill) * 0.5 + 0.5, 0.0, 1.0);
        float wrap = clamp((ndl + 0.28) / 1.28, 0.0, 1.0);
        float shade = 1.0 - clamp(wrap * 0.80 + ndl_fill * 0.26, 0.0, 1.0);
        float rim = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 2.1);
        float lit_rim = rim * smoothstep(-0.15, 0.70, ndl);
        float self_shadow = sample_shadow(v_light_space_pos) * 0.35;
        float shade_s = clamp(shade + self_shadow * 0.45, 0.0, 1.0);

        float pulse = u_prop_fx.x;
        float bloom = u_prop_fx.y;
        float upper_grad = smoothstep(0.15, 0.85, v_local_pos.y);

        if (v_face_id < 10.5) {
            // MAT_STOCK: Warm archival paper-craft with cobalt halftone shadows.
            cobalt = smoothstep(0.16, 0.92, shade_s) * 0.72 + (1.0 - clamp(N.y * 0.5 + 0.5, 0.0, 1.0)) * 0.08;
            vermilion = lit_rim * 0.34 + bloom * upper_grad * 0.30 + pulse * 0.24;
            black = smoothstep(0.72, 1.0, shade_s) * 0.14;
        } else if (v_face_id < 11.5) {
            // MAT_VERMILION: Fluorescent Vermilion soy-ink petals, lanterns, stars, capstones.
            vermilion = clamp(0.74 + (1.0 - shade_s) * 0.24 + pulse * 0.18, 0.0, 1.0);
            cobalt = smoothstep(0.32, 0.96, shade_s) * 0.34;
            black = smoothstep(0.70, 1.0, shade_s) * 0.16;
        } else if (v_face_id < 12.5) {
            // MAT_COBALT: Deep Federal Cobalt standing stones, vanes, roofs, obelisk tiers.
            cobalt = clamp(0.50 + shade_s * 0.44, 0.0, 0.94);
            // Nourished / ricochet-charged cobalt stones take on a warm vermilion upper blush!
            vermilion = lit_rim * 0.24 + bloom * (0.20 + upper_grad * 0.42) + pulse * 0.36;
            black = smoothstep(0.58, 1.0, shade_s) * 0.24;
        } else {
            // MAT_CHARCOAL: Warm Soy Charcoal stems, plinths, and ink inlays.
            black = clamp(0.70 + shade_s * 0.24, 0.0, 0.95);
            cobalt = 0.28 + shade_s * 0.18;
            vermilion = lit_rim * 0.14 + pulse * 0.16;
        }
    } else if (v_face_id > 0.5) {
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
        vec2 wp = v_world_pos.xz;

        // 1. Cartographic Loom survey threads connecting Face-4 sanctuaries to neighbors.
        for (int i = 0; i < 12; i++) {
            if (i >= u_thread_count) {
                break;
            }
            vec4 tb = u_threads_b[i];
            vec4 ta = u_threads_a[i];
            vec2 cur_end = mix(ta.xy, ta.zw, clamp(tb.x, 0.0, 1.0));
            vec2 bb_min = min(ta.xy, cur_end) - vec2(0.18);
            vec2 bb_max = max(ta.xy, cur_end) + vec2(0.18);
            if (wp.x < bb_min.x || wp.x > bb_max.x || wp.y < bb_min.y || wp.y > bb_max.y) {
                continue;
            }
            vec2 seg = dist_to_segment(wp, ta.xy, cur_end);
            if (seg.x < 0.11) {
                float seg_len = length(cur_end - ta.xy);
                float along = seg.y * seg_len;
                float dash = smoothstep(-0.15, 0.35, sin(along * 16.0 - u_time * 1.4));
                float line = exp(-pow(seg.x / 0.030, 2.0)) * (0.30 + 0.70 * dash);
                float organic = 0.76 + 0.36 * organic_noise(wp * 8.0);
                float pulse = tb.y;
                cobalt += line * (0.56 + pulse * 0.36) * organic;
                vermilion += line * (0.08 + pulse * 0.48) * organic;
            }
        }

        // 2. Persistent risograph paper marks stamped by each settled roll (Faces 1..6).
        for (int i = 0; i < 24; i++) {
            if (i >= u_mark_count) {
                break;
            }
            vec4 ma = u_marks_a[i];
            vec4 mb = u_marks_b[i];
            float face = ma.z;
            float s = mb.y;
            float max_r = (face > 2.5 && face < 3.5) ? (3.8 * sqrt(s)) : (2.15 * sqrt(s));
            vec2 rel = wp - ma.xy;
            if (dot(rel, rel) > max_r * max_r) {
                continue;
            }

            float appear = smoothstep(0.0, 0.35, ma.w);
            float pulse = mb.z;
            float bloom = mb.w;
            float yaw = mb.x;
            float org = 0.75 + 0.40 * organic_noise(wp * 6.0 + ma.xy * 1.7);

            if (face < 1.5) {
                // FACE 1 — VERMILION SUN-BLOOM SEAL (springy bounce pad + nourishment aura)
                float r = length(rel);
                float sr = 1.0 * sqrt(s);
                float ang = atan(rel.y, rel.x) + yaw;
                float scallop = sr * (0.78 + 0.070 * cos(ang * 12.0 + u_time * 0.55));
                float inner_wash = exp(-pow(r / (0.70 * sr), 2.0)) * 0.28;
                float sun_ring = exp(-pow((r - scallop) / 0.072, 2.0)) * 0.74;
                float rays = smoothstep(0.50, 0.94, cos(ang * 12.0))
                    * exp(-pow((r - sr * 1.04) / 0.15, 2.0)) * 0.46;
                float pulse_ring = exp(-pow((r - sr * (1.05 + (1.0 - pulse) * 0.65)) / 0.09, 2.0)) * pulse * 0.55;

                vermilion += (inner_wash + sun_ring + rays + pulse_ring) * appear * org;
                cobalt += exp(-pow((r - sr * 0.44) / 0.048, 2.0)) * 0.24 * appear * org;
            } else if (face < 2.5) {
                // FACE 2 — TWIN CAIRN ARCHITECTURAL FOOTPRINTS (aligned along 2-pip diagonal)
                float diag = yaw + 0.785398;
                vec2 axis = vec2(cos(diag), -sin(diag));
                vec2 p1 = rel - axis * 1.24;
                vec2 p2 = rel + axis * 1.24;
                float d1 = length(p1);
                float d2 = length(p2);
                float r_c = length(rel);
                float ring1 = exp(-pow((d1 - 0.38) / 0.060, 2.0)) + exp(-pow((d1 - 0.58) / 0.038, 2.0)) * 0.52;
                float ring2 = exp(-pow((d2 - 0.38) / 0.060, 2.0)) + exp(-pow((d2 - 0.58) / 0.038, 2.0)) * 0.52;
                // Delicate tie-line across center connecting the twin stones.
                vec2 bar = dist_to_segment(rel, -axis * 0.78, axis * 0.78);
                float tie = exp(-pow(bar.x / 0.028, 2.0)) * 0.36;
                float center_pip = exp(-pow((r_c - 0.15) / 0.034, 2.0)) * 0.32;

                float ink = (ring1 + ring2) * 0.58 + tie + center_pip;
                cobalt += ink * appear * org;
                vermilion += (ring1 + ring2) * (bloom * 0.44 + pulse * 0.40) * appear * org;
                black += tie * 0.36 * appear;
            } else if (face < 3.5) {
                // FACE 3 — THREE FLOWING COBALT WIND-CURRENT RIBBONS
                // For Face 3, yaw = atan(flow.y, flow.x), so local +x is downstream!
                float c = cos(yaw);
                float sn = sin(yaw);
                vec2 loc = vec2(rel.x * c + rel.y * sn, -rel.x * sn + rel.y * c);
                float stream_len = 3.35 * sqrt(s);
                if (loc.x > -0.95 && loc.x < stream_len + 0.35 && abs(loc.y) < 1.25) {
                    float env_x = smoothstep(-0.85, -0.05, loc.x) * (1.0 - smoothstep(stream_len - 0.75, stream_len + 0.15, loc.x));
                    float ribbons = 0.0;
                    for (int lane = -1; lane <= 1; lane++) {
                        float fl = float(lane);
                        float wave_y = fl * 0.44 + 0.13 * sin(loc.x * 2.3 - u_time * 2.6 + fl * 1.4);
                        float d_lane = abs(loc.y - wave_y);
                        float w_lane = (lane == 0) ? 0.054 : 0.042;
                        ribbons += exp(-pow(d_lane / w_lane, 2.0)) * (lane == 0 ? 0.76 : 0.56);
                    }
                    // Drifting directional chevrons moving downstream so flow direction is unmistakable.
                    float chev_u = fract(loc.x * 0.85 - u_time * 1.05) - 0.5;
                    float chev_d = abs(chev_u + abs(loc.y) * 0.52);
                    float chev = exp(-pow(chev_d / 0.048, 2.0)) * smoothstep(0.68, 0.15, abs(loc.y)) * 0.52;

                    float flow_ink = (ribbons + chev) * env_x * appear * org;
                    cobalt += flow_ink * (0.86 + pulse * 0.30);
                    vermilion += (chev * 0.40 + flow_ink * (bloom * 0.32 + pulse * 0.24)) * env_x * appear;
                }
            } else if (face < 4.5) {
                // FACE 4 — PRINTMAKER'S 4-CORNER REGISTRATION LOOM SANCTUARY
                float c = cos(yaw);
                float sn = sin(yaw);
                // World rotation_y(yaw) maps +X -> (cos, -sin), so inverse rotates by +yaw in (x, -z)
                vec2 loc = vec2(rel.x * c - rel.y * sn, rel.x * sn + rel.y * c);
                vec2 al = abs(loc);
                float half_s = 1.08 * sqrt(s);
                float box_edge = abs(max(al.x, al.y) - half_s);
                // Corner L-brackets only near corners (authentic printmaker crop marks!).
                float near_corner = smoothstep(half_s * 0.45, half_s * 0.70, min(al.x, al.y));
                float bracket = exp(-pow(box_edge / 0.038, 2.0)) * near_corner;
                // Subtle inner hairline square + delicate woven lattice.
                float inner_sq = exp(-pow(abs(max(al.x, al.y) - half_s * 0.72) / 0.026, 2.0)) * 0.40;
                float in_tile = step(max(al.x, al.y), half_s * 0.70);
                float weave = (exp(-pow(abs(fract((loc.x + loc.y) * 2.2) - 0.5) / 0.075, 2.0))
                             + exp(-pow(abs(fract((loc.x - loc.y) * 2.2) - 0.5) / 0.075, 2.0)))
                             * 0.14 * in_tile;
                // 4 tiny '+' crop crosshairs right outside the square corners.
                vec2 cp = al - vec2(half_s * 1.12);
                float cross_h = exp(-pow(cp.y / 0.026, 2.0)) * smoothstep(0.14, 0.09, abs(cp.x));
                float cross_v = exp(-pow(cp.x / 0.026, 2.0)) * smoothstep(0.14, 0.09, abs(cp.y));
                float crop = clamp(cross_h + cross_v, 0.0, 1.0) * 0.68;

                cobalt += (bracket * 0.70 + inner_sq + weave + crop * 0.54) * appear * org;
                black += (bracket * 0.30 + crop * 0.48) * appear;
                vermilion += (inner_sq * (0.42 + pulse * 0.75 + bloom * 0.48) + bracket * pulse * 0.42) * appear * org;
            } else if (face < 5.5) {
                // FACE 5 — CELESTIAL 5-STAR ASTROLABE CHART
                float r = length(rel);
                float sr = 1.05 * sqrt(s);
                float ang = atan(rel.y, rel.x);
                // Slowly rotating 25-dot astrolabe ring.
                float dots = smoothstep(0.20, 0.85, cos((ang - u_time * 0.16) * 25.0));
                float astro_ring = exp(-pow((r - sr) / 0.048, 2.0)) * (0.36 + 0.64 * dots);
                float inner_ring = exp(-pow((r - sr * 0.46) / 0.030, 2.0)) * 0.42;
                // 5 vermilion star-pips at pentagon vertices!
                float pent_a = mod(ang - yaw + 0.6283185, 1.256637) - 0.6283185;
                vec2 star_pt = vec2(cos(pent_a) * r - sr * 0.80, sin(pent_a) * r);
                float star_pip = exp(-dot(star_pt, star_pt) / 0.015) * 0.88;

                cobalt += (astro_ring * 0.68 + inner_ring) * appear * org;
                vermilion += (star_pip + astro_ring * (pulse * 0.45 + bloom * 0.30)) * appear * org;
            } else {
                // FACE 6 — GRAND STEPPED-DIAMOND MONUMENTAL SEAL (Cobalt + Vermilion plum overprint)
                float c = cos(yaw);
                float sn = sin(yaw);
                vec2 loc = vec2(rel.x * c - rel.y * sn, rel.x * sn + rel.y * c);
                float dm = (abs(loc.x) + abs(loc.y)) / sqrt(s);
                float d1 = exp(-pow((dm - 1.48) / 0.075, 2.0)) * 0.78;
                float d2 = exp(-pow((dm - 1.16) / 0.054, 2.0)) * 0.62;
                float d3 = exp(-pow((dm - 0.82) / 0.046, 2.0)) * 0.46;
                float radial_ticks = smoothstep(0.68, 0.95, cos(atan(loc.y, loc.x) * 8.0))
                    * exp(-pow((dm - 1.72) / 0.15, 2.0)) * 0.44;

                float seal = (d1 + d2 + d3 + radial_ticks) * appear * org;
                cobalt += seal * 0.84;
                vermilion += (d1 * 0.70 + d3 * 0.56 + seal * (0.22 + pulse * 0.38 + bloom * 0.28)) * appear * org;
                black += d2 * 0.26 * appear;
            }
        }

        // 3. Face-6 Grand Ink Tides sweeping majestically across the infinite sheet.
        const float GRAND_TIDE_SPEED = 4.2;
        for (int i = 0; i < 2; i++) {
            if (i >= u_tide_count) {
                break;
            }
            vec4 td = u_tides[i];
            if (td.z >= 0.0 && td.z < 2.8) {
                float t = td.z;
                float dist = length(wp - td.xy);
                float r_wave = t * GRAND_TIDE_SPEED;
                float org = 0.72 + 0.46 * organic_noise(wp * 4.5 + td.xy * 1.9);
                float fade = exp(-t * 0.78) * td.w * org;

                float w_crest = 0.14 + t * 0.055;
                float crest_c = exp(-pow((dist - r_wave) / w_crest, 2.0));
                float crest_v = exp(-pow((dist - (r_wave - 0.13)) / (w_crest * 0.95), 2.0));
                float trail_r = max(r_wave - 0.62, 0.0);
                float dots = smoothstep(0.0, 0.7, sin(atan(wp.y - td.y, wp.x - td.x) * 36.0));
                float trail = exp(-pow((dist - trail_r) / (0.08 + t * 0.04), 2.0))
                    * smoothstep(0.0, 0.35, r_wave - 0.55) * (0.45 + 0.55 * dots);

                cobalt += (crest_c * 0.74 + trail * 0.44) * fade;
                vermilion += (crest_v * 0.72 + trail * 0.34) * fade;
                black += crest_c * 0.18 * fade;
            }
        }

        // 4. Directional cast shadow from shadow map (die + all 3D world props!).
        float height_above = max(u_die_pos.y - 0.5, 0.0);
        float raw_shadow = sample_shadow(v_light_space_pos);
        // Only soften the die's shadow when airborne; keep nearby prop shadows crisp.
        vec2 d_xz = wp - u_die_pos.xz;
        float dist_sq = dot(d_xz, d_xz);
        float near_die = exp(-dist_sq / 2.2);
        float shadow_fade = mix(1.0, exp(-height_above * 0.24), near_die);
        float cast_shadow = raw_shadow * shadow_fade;

        // Tight, grounded contact ambient occlusion directly beneath the die footprint.
        float ao_radius = 0.46 + height_above * 0.26;
        float contact_ao = exp(-dist_sq / (ao_radius * ao_radius)) * exp(-height_above * 1.45);

        // Cobalt halftone cast shadow + subtle vermilion warmth along shadow penumbra.
        cobalt += cast_shadow * 0.56 + contact_ao * 0.30;
        black += contact_ao * 0.32 + cast_shadow * 0.11;
        vermilion += smoothstep(0.08, 0.45, cast_shadow) * (1.0 - smoothstep(0.45, 0.92, cast_shadow)) * 0.13;

        // Face-tinted settle ink-halo right when the die comes to rest.
        if (u_settle_pulse > 0.01) {
            float r = length(d_xz);
            float ring_r = 0.62 + (1.0 - u_settle_pulse) * 0.48;
            float ring = exp(-pow((r - ring_r) / 0.10, 2.0)) * u_settle_pulse;
            if (u_settle_face < 1.5 || (u_settle_face > 4.5 && u_settle_face < 5.5)) {
                vermilion += ring * 0.36;
            } else if (u_settle_face > 5.5) {
                vermilion += ring * 0.34;
                cobalt += ring * 0.38;
            } else {
                cobalt += ring * 0.36;
                vermilion += ring * 0.12;
            }
        }

        // Dynamic impact ink-stamp ripples left on the paper at each bounce point.
        for (int i = 0; i < 8; i++) {
            vec4 rip = u_ripples[i];
            if (rip.z >= 0.0 && rip.z < 3.2) {
                float t = rip.z;
                float dist = length(wp - rip.xy);
                float expand = 0.22 + pow(t, 0.62) * (0.72 + rip.w * 0.45);
                float band = exp(-pow((dist - expand) / (0.08 + t * 0.032), 2.0));
                float fade = exp(-t * 1.38) * rip.w;
                float organic = 0.62 + 0.58 * organic_noise(wp * 6.5 + rip.xy * 3.1);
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
                float dist = length(wp - w.xy);
                float wave_r = t * TABLE_WAVE_SPEED;
                float organic = 0.68 + 0.50 * organic_noise(wp * 5.8 + w.xy * 2.7);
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
        float dust_c = organic_noise(wp * 3.6 + vec2(3.1, 7.4))
            * organic_noise(wp * 13.7 + vec2(19.3, 4.7));
        float dust_v = organic_noise(wp * 4.9 + vec2(27.2, 11.8))
            * organic_noise(wp * 15.1 + vec2(8.6, 21.4));
        cobalt += smoothstep(0.60, 0.84, dust_c) * 0.14;
        vermilion += smoothstep(0.64, 0.86, dust_v) * 0.11;
    }

    out_inks = vec4(clamp(cobalt, 0.0, 1.0), clamp(vermilion, 0.0, 1.0), clamp(black, 0.0, 1.0), mask);

    vec3 vn = normalize(v_view_normal) * 0.5 + 0.5;
    float norm_depth = clamp((v_view_depth - 0.2) / 14.0, 0.0, 1.0);
    out_normal_depth = vec4(vn, norm_depth);
}
