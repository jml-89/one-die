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
// Per-mesh reactive modulation: x = pulse (0..1), y = color_variant (0..1).
uniform vec2 u_prop_fx;
// Die impact ink ripples on the glass pane: xy = world xz, z = age (<0 inactive), w = strength.
uniform vec4 u_ripples[8];
// Tap waves racing across the glass pane: xy = origin xz, z = age (<0 inactive), w = strength.
uniform vec4 u_table_waves[4];
// Underwater/under-glass pond ripples (splashes, food dinner-bells, Face-6 grand call waves):
// a: xy = origin xz, z = age (<0 inactive), w = speed.
// b: x = max_age, y = strength, z = kind (0 splash, 1 food, 2 grand call), w = unused.
uniform int u_pond_ripple_count;
uniform vec4 u_pond_ripples_a[12];
uniform vec4 u_pond_ripples_b[12];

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

// Flowing sunlight caustic web on the sunken pond floor.
float pond_caustics(vec2 wp, float t) {
    const mat2 R1 = mat2(0.86, -0.50, 0.50, 0.86);
    const mat2 R2 = mat2(0.64, 0.77, -0.77, 0.64);
    vec2 p1 = R1 * wp * 0.78 + vec2(t * 0.16, -t * 0.12);
    vec2 p2 = R2 * wp * 1.12 + vec2(-t * 0.13, t * 0.15);
    float a = abs(organic_noise(p1) * 2.0 - 1.0);
    float b = abs(organic_noise(p2 + vec2(4.2, 7.9)) * 2.0 - 1.0);
    // Bright caustic ridges appear where both noise sheets cross zero together.
    float web = (1.0 - smoothstep(0.0, 0.24, a)) * 0.55 + (1.0 - smoothstep(0.0, 0.22, b)) * 0.55;
    return clamp(web * web * 1.15, 0.0, 1.0);
}

// Analytical pip SDF on local die coordinates so pips remain razor-sharp at any magnification.
// Returns vec2(pip_fill, is_ace).
vec2 eval_die_pips(vec3 p) {
    vec3 ap = abs(p);
    const float S = 0.215;
    const float R_PIP = 0.079;
    const float R_ACE = 0.112;
    const float FLAT_LIMIT = 0.405;

    int face = 0;
    vec2 uv = vec2(0.0);

    if (ap.y >= ap.x && ap.y >= ap.z) {
        if (p.y > 0.0) {
            face = 1;
            uv = vec2(p.x, -p.z);
        } else {
            face = 6;
            uv = vec2(p.x, p.z);
        }
    } else if (ap.z >= ap.x && ap.z >= ap.y) {
        if (p.z > 0.0) {
            face = 2;
            uv = vec2(p.x, p.y);
        } else {
            face = 5;
            uv = vec2(-p.x, p.y);
        }
    } else {
        if (p.x > 0.0) {
            face = 3;
            uv = vec2(-p.z, p.y);
        } else {
            face = 4;
            uv = vec2(p.z, p.y);
        }
    }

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

    float aa = max(fwidth(min_d), 0.003);
    float fill = 1.0 - smoothstep(radius - aa * 1.4, radius + aa * 0.6, min_d);
    return vec2(fill, face == 1 ? 1.0 : 0.0);
}

// Smooth 9-tap shadow map lookup.
float sample_shadow(vec4 light_pos, float spread) {
    vec3 proj = light_pos.xyz / light_pos.w;
    proj = proj * 0.5 + 0.5;
    if (proj.x < 0.01 || proj.x > 0.99 || proj.y < 0.01 || proj.y > 0.99 || proj.z > 1.0) {
        return 0.0;
    }

    vec2 texel = 1.0 / vec2(textureSize(u_shadow_map, 0));
    float bias = 0.0038;
    float occ = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            float d = texture(u_shadow_map, proj.xy + vec2(float(x), float(y)) * texel * spread).r;
            occ += (proj.z - bias > d) ? 1.0 : 0.0;
        }
    }
    return occ / 9.0;
}

void main() {
    vec3 N = normalize(v_world_normal);
    vec3 L = normalize(u_light_dir);
    vec3 V = normalize(u_camera_pos - v_world_pos);
    vec3 L_fill = normalize(vec3(-0.78, 0.36, 0.51));

    // === TRANSLUCENT GLASS PANE AT y ≈ 0 ===
    // Rendered into COLOR_ATTACHMENT0 ONLY using premultiplied-alpha blend:
    //   dst.rgb = src.rgb + dst.rgb * (1.0 - src.a)
    // Setting src.a > 0 with low src.rgb lightens the pond below into glossy glass reflection;
    // adding src.rgb inks crisp shadows, glass seams, tap ripples, and pond rings right onto the pane!
    if (v_face_id > 19.5) {
        vec2 wp = v_world_pos.xz;
        float cobalt = 0.0;
        float vermilion = 0.0;
        float black = 0.0;
        float veil_alpha = 0.045; // whisper-thin clear glass presence

        // 1. View-dependent diagonal glossy skylight reflections gliding across the glass pane.
        vec2 view_shift = (u_camera_pos.xz - wp) * 0.26;
        vec2 refl_uv = wp * 0.36 + view_shift;
        float diag = refl_uv.x * 0.74 + refl_uv.y * 0.67;
        float glint_noise = organic_noise(wp * 1.4 + vec2(u_time * 0.04, -u_time * 0.03));
        float band1 = exp(-pow(fract(diag * 0.28 + 0.15) - 0.5, 2.0) / 0.0085);
        float band2 = exp(-pow(fract(diag * 0.28 + 0.27) - 0.5, 2.0) / 0.0022) * 0.72;
        float sheen = clamp((band1 * 0.30 + band2 * 0.22) * (0.76 + 0.38 * glint_noise), 0.0, 0.50);
        veil_alpha = clamp(veil_alpha + sheen, 0.0, 0.58);

        // 2. Delicate architectural glass-pane seam grid & printmaker '+' registration ticks (every 6.5 units).
        // Seeing fish swim cleanly *underneath* these faint glass hairlines gives instant depth parallax!
        const float PANE_SIZE = 6.5;
        vec2 pane_local = fract(wp / PANE_SIZE + 0.5) - 0.5;
        vec2 pane_dist = abs(abs(pane_local) - 0.5) * PANE_SIZE;
        float seam_x = exp(-pow(pane_dist.x / 0.016, 2.0));
        float seam_z = exp(-pow(pane_dist.y / 0.016, 2.0));
        float seam = max(seam_x, seam_z) * 0.14;
        // Crisp tiny '+' corner registration ticks where panes meet.
        float tick_h = exp(-pow(pane_dist.y / 0.018, 2.0)) * smoothstep(0.24, 0.16, pane_dist.x);
        float tick_v = exp(-pow(pane_dist.x / 0.018, 2.0)) * smoothstep(0.24, 0.16, pane_dist.y);
        float reg_tick = clamp(tick_h + tick_v, 0.0, 1.0) * 0.34;
        // Subtle specular bright bevel right beside the glass seam.
        float seam_glint = max(
            exp(-pow((pane_dist.x - 0.028) / 0.016, 2.0)),
            exp(-pow((pane_dist.y - 0.028) / 0.016, 2.0))
        ) * 0.16;
        veil_alpha = clamp(veil_alpha + seam_glint, 0.0, 0.56);
        cobalt += seam + reg_tick * 0.65;
        black += reg_tick * 0.38;

        // 3. Die grounded contact AO & crisp frosted glass shadow directly on the y = 0 pane.
        // Because only the die sits ABOVE y = 0, sample_shadow here captures ONLY the die's shadow!
        vec2 d_xz = wp - u_die_pos.xz;
        float dist_sq = dot(d_xz, d_xz);
        float height_above = max(u_die_pos.y - 0.5, 0.0);
        float glass_cast = sample_shadow(v_light_space_pos, 1.55) * exp(-height_above * 0.30);
        float ao_radius = 0.44 + height_above * 0.24;
        float contact_ao = exp(-dist_sq / (ao_radius * ao_radius)) * exp(-height_above * 1.55);

        cobalt += glass_cast * 0.34 + contact_ao * 0.26;
        black += contact_ao * 0.36 + glass_cast * 0.09;
        vermilion += smoothstep(0.10, 0.48, glass_cast) * (1.0 - smoothstep(0.48, 0.90, glass_cast)) * 0.09;
        veil_alpha = clamp(veil_alpha + glass_cast * 0.16 + contact_ao * 0.22, 0.0, 0.72);

        // 4. Face-tinted settle ring right beneath the die as it drops its gift into the pond.
        if (u_settle_pulse > 0.01) {
            float r = length(d_xz);
            float ring_r = 0.58 + (1.0 - u_settle_pulse) * 0.55;
            float ring = exp(-pow((r - ring_r) / 0.095, 2.0)) * u_settle_pulse;
            if (u_settle_face < 1.5) {
                // Face 1 (Food Shower): bright vermilion dinner halo!
                vermilion += ring * 0.62;
            } else if (u_settle_face > 5.5) {
                // Face 6 (Giant Leviathan): royal plum double halo!
                vermilion += ring * 0.48;
                cobalt += ring * 0.50;
            } else {
                cobalt += ring * 0.44;
                vermilion += ring * 0.16;
            }
        }

        // 5. Dynamic die-bounce impact rings on the glass pane.
        for (int i = 0; i < 8; i++) {
            vec4 rip = u_ripples[i];
            if (rip.z >= 0.0 && rip.z < 3.2) {
                float t = rip.z;
                float dist = length(wp - rip.xy);
                float expand = 0.20 + pow(t, 0.62) * (0.76 + rip.w * 0.42);
                float band = exp(-pow((dist - expand) / (0.072 + t * 0.030), 2.0));
                float fade = exp(-t * 1.45) * rip.w;
                float org = 0.66 + 0.52 * organic_noise(wp * 6.5 + rip.xy * 3.1);
                float stamp = band * fade * org;

                // Crisp bright glass-glint ring + vermilion/cobalt impact ink.
                veil_alpha = clamp(veil_alpha + stamp * 0.20, 0.0, 0.72);
                vermilion += stamp * 0.40;
                cobalt += stamp * 0.20;
            }
        }

        // 6. Expanding glass tap waves (synchronized with physics TABLE_WAVE_SPEED = 5.2).
        const float TABLE_WAVE_SPEED = 5.2;
        for (int i = 0; i < 4; i++) {
            vec4 w = u_table_waves[i];
            if (w.z >= 0.0 && w.z < 2.6) {
                float t = w.z;
                float dist = length(wp - w.xy);
                float wave_r = t * TABLE_WAVE_SPEED;
                float org = 0.70 + 0.46 * organic_noise(wp * 5.8 + w.xy * 2.7);
                float fade = exp(-t * 1.12) * w.w * org;

                float crest_w = 0.078 + t * 0.042;
                float crest = exp(-pow((dist - wave_r) / crest_w, 2.0));
                float verm_edge = exp(-pow((dist - (wave_r - 0.055)) / (crest_w * 0.85), 2.0));

                float trail_r = wave_r - 0.36;
                float trail = exp(-pow((dist - max(trail_r, 0.0)) / (0.068 + t * 0.038), 2.0))
                    * smoothstep(0.0, 0.22, trail_r) * 0.52;

                float tap_dot = exp(-dist * dist / (0.024 + t * 0.085)) * exp(-t * 5.0) * w.w * org;

                // Bright glassy highlight crest riding just ahead of the cobalt ink wave.
                float glint_crest = exp(-pow((dist - (wave_r + 0.05)) / (crest_w * 0.9), 2.0)) * fade;
                veil_alpha = clamp(veil_alpha + glint_crest * 0.28, 0.0, 0.72);

                cobalt += (crest * 0.58 + trail * 0.40) * fade + tap_dot * 0.42;
                vermilion += (verm_edge * 0.30 + trail * 0.14) * fade + tap_dot * 0.36;
                black += crest * 0.10 * fade;
            }
        }

        // 7. Under-glass pond ripples (creature splashes, Face-1 food dinner-bell, Face-6 Grand Call).
        for (int i = 0; i < 12; i++) {
            if (i >= u_pond_ripple_count) {
                break;
            }
            vec4 pa = u_pond_ripples_a[i];
            vec4 pb = u_pond_ripples_b[i];
            float t = pa.z;
            float max_t = max(pb.x, 0.05);
            if (t >= 0.0 && t < max_t) {
                float dist = length(wp - pa.xy);
                float r_wave = t * pa.w;
                float norm_t = t / max_t;
                float org = 0.72 + 0.44 * organic_noise(wp * 4.8 + pa.xy * 2.1);
                float fade = (1.0 - norm_t) * (1.0 - norm_t) * pb.y * org;

                if (pb.z < 0.5) {
                    // Kind 0: Cobalt splash / bubble pop ring.
                    float w_c = 0.055 + t * 0.032;
                    float ring = exp(-pow((dist - r_wave) / w_c, 2.0));
                    cobalt += ring * 0.42 * fade;
                    veil_alpha = clamp(veil_alpha + ring * 0.16 * fade, 0.0, 0.72);
                } else if (pb.z < 1.5) {
                    // Kind 1: Warm vermilion food dinner-bell ring!
                    float w_c = 0.075 + t * 0.036;
                    float ring = exp(-pow((dist - r_wave) / w_c, 2.0));
                    float ring2 = exp(-pow((dist - max(r_wave - 0.32, 0.0)) / w_c, 2.0))
                        * smoothstep(0.0, 0.28, r_wave - 0.12) * 0.55;
                    vermilion += (ring * 0.68 + ring2 * 0.45) * fade;
                    cobalt += ring * 0.14 * fade;
                } else {
                    // Kind 2: Face-6 Grand Pond Call Wave (lush double-plate cobalt + vermilion!).
                    float w_c = 0.13 + t * 0.052;
                    float crest_c = exp(-pow((dist - r_wave) / w_c, 2.0));
                    float crest_v = exp(-pow((dist - (r_wave - 0.12)) / (w_c * 0.92), 2.0));
                    float trail_r = max(r_wave - 0.58, 0.0);
                    float dots = smoothstep(0.0, 0.7, sin(atan(wp.y - pa.y, wp.x - pa.x) * 32.0));
                    float trail = exp(-pow((dist - trail_r) / (0.075 + t * 0.038), 2.0))
                        * smoothstep(0.0, 0.32, r_wave - 0.48) * (0.45 + 0.55 * dots);

                    cobalt += (crest_c * 0.68 + trail * 0.42) * fade;
                    vermilion += (crest_v * 0.66 + trail * 0.32) * fade;
                    black += crest_c * 0.16 * fade;
                }
            }
        }

        // Subtle glass dust motes anchored to the y = 0 pane (parallax against the pond!).
        float mote = organic_noise(wp * 11.5 + vec2(5.1, 13.7))
            * organic_noise(wp * 23.0 + vec2(17.2, 2.9));
        float speck = smoothstep(0.68, 0.88, mote);
        veil_alpha = clamp(veil_alpha + speck * 0.14, 0.0, 0.75);

        out_inks = vec4(
            clamp(cobalt, 0.0, 1.0),
            clamp(vermilion, 0.0, 1.0),
            clamp(black, 0.0, 1.0),
            clamp(veil_alpha, 0.0, 0.85)
        );
        // COLOR_ATTACHMENT1 is disabled via draw_buffers during the glass pass,
        // preserving sharp underwater creature silhouettes for Sobel edge detection.
        out_normal_depth = vec4(0.5, 0.5, 1.0, 1.0);
        return;
    }

    float cobalt = 0.0;
    float vermilion = 0.0;
    float black = 0.0;
    float mask = 0.0;

    if (v_face_id > 9.5) {
        // === SCULPTED 3D UNDERWATER POND CREATURES, HABITAT, PELLETS & BUBBLES ===
        float submerge = clamp((-v_world_pos.y - 0.24) / 2.15, 0.0, 1.0);
        // Creatures near the glass pop onto bright stock; deeper creatures soften into the pond!
        mask = mix(0.86, 0.34, submerge);

        float ndl = dot(N, L);
        float ndl_fill = clamp(dot(N, L_fill) * 0.5 + 0.5, 0.0, 1.0);
        float wrap = clamp((ndl + 0.30) / 1.30, 0.0, 1.0);
        float shade = 1.0 - clamp(wrap * 0.78 + ndl_fill * 0.28, 0.0, 1.0);
        float rim = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 2.1);
        float lit_rim = rim * smoothstep(-0.15, 0.70, ndl);
        // Die shadow glides across fish swimming beneath it!
        float cast_s = sample_shadow(v_light_space_pos, 1.8) * 0.36;
        float shade_s = clamp(shade + cast_s * 0.48, 0.0, 1.0);

        float pulse = u_prop_fx.x;
        float variant = u_prop_fx.y;

        if (v_face_id < 10.5) {
            // MAT_STOCK: Warm ivory fish bellies, koi flanks, turtle plastron, bubbles.
            cobalt = smoothstep(0.18, 0.92, shade_s) * 0.62 + (1.0 - clamp(N.y * 0.5 + 0.5, 0.0, 1.0)) * 0.08;
            vermilion = lit_rim * 0.26 + pulse * 0.22;
            black = smoothstep(0.74, 1.0, shade_s) * 0.12;
        } else if (v_face_id < 11.5) {
            // MAT_VERMILION: Vivid Koi calico patches, food pellets, lotus petals, Leviathan stripes.
            vermilion = clamp(0.78 + (1.0 - shade_s) * 0.22 + pulse * 0.18 - variant * 0.08, 0.0, 1.0);
            cobalt = smoothstep(0.36, 0.96, shade_s) * 0.28 + variant * 0.08;
            black = smoothstep(0.72, 1.0, shade_s) * 0.14;
        } else if (v_face_id < 12.5) {
            // MAT_COBALT: Deep cobalt minnows, lily pads, turtle shell plates, swaying kelp.
            cobalt = clamp(0.52 + shade_s * 0.42, 0.0, 0.94);
            vermilion = lit_rim * 0.22 + pulse * 0.32 + variant * 0.08;
            black = smoothstep(0.58, 1.0, shade_s) * 0.22;
        } else {
            // MAT_CHARCOAL: Crisp eyes, barbels, river pebbles, stems.
            black = clamp(0.76 + shade_s * 0.22, 0.0, 0.96);
            cobalt = 0.26 + shade_s * 0.18;
            vermilion = lit_rim * 0.10 + pulse * 0.14;
        }

        // Subtle sunlit caustic shimmer dancing over the backs of swimming fish!
        float back_caustic = pond_caustics(v_world_pos.xz + vec2(v_world_pos.y * 0.35), u_time)
            * clamp(N.y, 0.0, 1.0) * (1.0 - submerge * 0.45);
        cobalt = max(cobalt - back_caustic * 0.22, 0.0);
        vermilion = max(vermilion - back_caustic * 0.08, 0.0);

        // Dreamy watery depth veil: deeper creatures blend softly toward serene mystery-pond cobalt,
        // then emerge into vivid razor-sharp contrast as they rise toward the glass!
        cobalt = mix(cobalt, max(cobalt, 0.48), submerge * 0.48);
        vermilion *= mix(1.0, 0.56, submerge);
        black *= mix(1.0, 0.62, submerge);
    } else if (v_face_id > 0.5) {
        // === HERO 3D DIE SURFACE (ABOVE THE GLASS) ===
        mask = 1.0;

        float ndl = dot(N, L);
        float ndl_fill = clamp(dot(N, L_fill) * 0.5 + 0.5, 0.0, 1.0);

        float wrap = clamp((ndl + 0.25) / 1.25, 0.0, 1.0);
        float shade = 1.0 - clamp(wrap * 0.82 + ndl_fill * 0.24, 0.0, 1.0);

        float cobalt_shade = smoothstep(0.14, 0.90, shade) * 0.78;
        float side_tone = (1.0 - clamp(N.y * 0.5 + 0.5, 0.0, 1.0)) * 0.20;
        cobalt = clamp(cobalt_shade + side_tone * 0.42, 0.0, 0.84);

        float rim = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 2.2);
        float lit_rim = rim * smoothstep(-0.15, 0.65, ndl);
        vermilion = lit_rim * 0.36;

        vec3 ap = abs(v_local_pos);
        float bevel_edge = smoothstep(0.355, 0.465, max(min(ap.x, ap.y), max(min(ap.y, ap.z), min(ap.x, ap.z))));
        vermilion += bevel_edge * 0.095 * wrap;
        black = smoothstep(0.68, 1.0, shade) * 0.16 + bevel_edge * (1.0 - wrap) * 0.14;

        vec2 pip = eval_die_pips(v_local_pos);
        if (pip.x > 0.001) {
            if (pip.y > 0.5) {
                vermilion = mix(vermilion, 0.98, pip.x);
                cobalt = mix(cobalt, 0.06 + shade * 0.14, pip.x);
                black = mix(black, 0.08 + shade * 0.12, pip.x);
            } else {
                black = mix(black, 0.86, pip.x);
                cobalt = mix(cobalt, 0.50, pip.x);
                vermilion = mix(vermilion, 0.03, pip.x);
            }
        }
    } else {
        // === SUNKEN MYSTERY POND FLOOR (y = -2.4) ===
        mask = 0.0;
        vec2 wp = v_world_pos.xz;

        // 1. Serene layered cobalt pond-depth base wash with organic bathymetric contours.
        float depth_field = organic_noise(wp * 0.24 + vec2(3.1, 7.4));
        float bed_detail = organic_noise(wp * 0.95 + vec2(14.3, 2.7));
        float contour = exp(-pow(abs(fract(depth_field * 5.0) - 0.5) / 0.045, 2.0)) * 0.10;
        cobalt = 0.25 + depth_field * 0.16 + bed_detail * 0.05 + contour;

        // 2. Luminous drifting sunlight caustics carving bright paper-white water ribbons!
        float caust = pond_caustics(wp, u_time);
        cobalt = max(cobalt - caust * 0.19, 0.06);

        // 3. Subtle submerged smooth river-pebble & silt print rings (gives clear floor parallax
        // without competing visually with swimming fish and food pellets).
        vec2 pebble_cell = floor(wp * 0.52);
        vec2 pebble_f = fract(wp * 0.52) - 0.5;
        vec2 jitter = vec2(hash21(pebble_cell), hash21(pebble_cell + vec2(19.1, 7.3))) - 0.5;
        float pd = length(pebble_f - jitter * 0.52);
        float pr = 0.12 + hash21(pebble_cell + vec2(4.7, 31.2)) * 0.12;
        float has_pebble = step(0.76, hash21(pebble_cell + vec2(9.2, 13.4)));
        float pebble_ring = exp(-pow((pd - pr) / 0.036, 2.0)) * has_pebble * 0.085;
        float pebble_fill = smoothstep(pr + 0.03, pr - 0.03, pd) * has_pebble * 0.055;
        cobalt += pebble_ring + pebble_fill;
        black += pebble_ring * 0.22;

        // 4. Deep cast shadows projected onto the pond bed from BOTH the die high above on the glass
        // AND every swimming fish, turtle, giant leviathan, lily pad, and swaying kelp stalk!
        float floor_shadow = sample_shadow(v_light_space_pos, 2.45);
        cobalt += floor_shadow * 0.44;
        black += floor_shadow * 0.16;
        vermilion += smoothstep(0.08, 0.45, floor_shadow) * (1.0 - smoothstep(0.45, 0.90, floor_shadow)) * 0.08;

        // 5. Soft underwater caustic echo of active pond ripples projected down onto the bed!
        for (int i = 0; i < 12; i++) {
            if (i >= u_pond_ripple_count) {
                break;
            }
            vec4 pa = u_pond_ripples_a[i];
            vec4 pb = u_pond_ripples_b[i];
            float t = pa.z;
            float max_t = max(pb.x, 0.05);
            if (t >= 0.0 && t < max_t && pb.z > 0.5) {
                float dist = length(wp - pa.xy);
                float r_wave = t * pa.w;
                float norm_t = t / max_t;
                float fade = (1.0 - norm_t) * (1.0 - norm_t) * pb.y * 0.35;
                float band = exp(-pow((dist - r_wave) / (0.24 + t * 0.08), 2.0));
                if (pb.z < 1.5) {
                    // Warm golden-vermilion underwater glow beneath dropped food!
                    vermilion += band * fade * 0.55;
                } else {
                    // Face-6 deep floor caustic flash!
                    cobalt = max(cobalt - band * fade * 0.35, 0.05);
                    vermilion += band * fade * 0.35;
                }
            }
        }

        // Subtle warm paper specks so the pond bed feels authentically risograph-printed.
        float dust_v = organic_noise(wp * 4.4 + vec2(27.2, 11.8))
            * organic_noise(wp * 13.8 + vec2(8.6, 21.4));
        vermilion += smoothstep(0.66, 0.88, dust_v) * 0.07;
    }

    out_inks = vec4(clamp(cobalt, 0.0, 1.0), clamp(vermilion, 0.0, 1.0), clamp(black, 0.0, 1.0), mask);

    vec3 vn = normalize(v_view_normal) * 0.5 + 0.5;
    float norm_depth = clamp((v_view_depth - 0.2) / 15.5, 0.0, 1.0);
    out_normal_depth = vec4(vn, norm_depth);
}
