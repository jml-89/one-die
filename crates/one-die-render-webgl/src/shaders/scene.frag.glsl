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
// Nearest Spiral Basin weird attractor: xy = center xz, z = eye_radius, w = spin (+1/-1).
uniform vec4 u_basin_info;
// Living water state: x = calmness (0..1), y = eye_charge (0..1), z = awakening_pulse (0..1), w = time.
uniform vec4 u_water_fx;
// Portal Face 5 Mirror Window + opposite-face resonance: xy = center xz, z = clarity (0..1), w = resonance (0..1).
uniform vec4 u_portal_clarity;
// Portal Face 4 Sunbeam Hearth + Face 3 Ink Rain: xy = hearth center xz, z = hearth_glow (0..1), w = rain_norm (0..1).
uniform vec4 u_portal_hearth;
// Portal Face 2 Twin Current: xy = center xz, zw = dir_xz * strength.
uniform vec4 u_portal_current;
// Near-surface creature underside dimples: xy = world xz, z = strength (0..1), w = radius.
uniform vec4 u_surface_dimples[8];
// Die impact ink ripples on the water-skin: xy = world xz, z = age (<0 inactive), w = strength.
uniform vec4 u_ripples[8];
// Tap waves racing across the water-skin: xy = origin xz, z = age (<0 inactive), w = strength.
uniform vec4 u_table_waves[4];
// Underwater/under-surface pond ripples (splashes, rain, sonar replies, food dinner-bells, Face-6 call waves):
// a: xy = origin xz, z = age (<0 inactive), w = speed.
// b: x = max_age, y = strength, z = kind (0 splash/rain/sonar, 1 food/hearth, 2 grand bell), w = unused.
uniform int u_pond_ripple_count;
uniform vec4 u_pond_ripples_a[16];
uniform vec4 u_pond_ripples_b[16];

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

// Flowing sunlight caustic web on the sunken pond floor & fish backs.
float pond_caustics(vec2 wp, float t) {
    const mat2 R1 = mat2(0.86, -0.50, 0.50, 0.86);
    const mat2 R2 = mat2(0.64, 0.77, -0.77, 0.64);
    vec2 p1 = R1 * wp * 0.78 + vec2(t * 0.16, -t * 0.12);
    vec2 p2 = R2 * wp * 1.12 + vec2(-t * 0.13, t * 0.15);
    float a = abs(organic_noise(p1) * 2.0 - 1.0);
    float b = abs(organic_noise(p2 + vec2(4.2, 7.9)) * 2.0 - 1.0);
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
    float bias = 0.0040;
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

    float calmness = clamp(u_water_fx.x, 0.0, 1.0);
    float eye_charge = clamp(u_water_fx.y, 0.0, 1.0);
    float awake_pulse = clamp(u_water_fx.z, 0.0, 1.0);

    // === MAGICAL LIVING WATER-SKIN AT y ≈ 0 ===
    // Rendered into COLOR_ATTACHMENT0 ONLY using premultiplied-alpha blend:
    //   dst.rgb = src.rgb + dst.rgb * (1.0 - src.a)
    // Setting src.a > 0 with low src.rgb lightens the pond below into luminous liquid shimmer;
    // adding src.rgb inks meniscus shadows, silk wefts, tap waves, and ripple moiré onto the skin!
    if (v_face_id > 19.5) {
        vec2 wp = v_world_pos.xz;
        float cobalt = 0.0;
        float vermilion = 0.0;
        float black = 0.0;
        // Whisper-clear liquid membrane (slightly milkier/choppier when agitated, glassy when calm).
        float agitation = 1.0 - calmness;
        float veil_alpha = 0.025 + agitation * 0.032;

        // 1. Organic domain-warped water-skin shimmer ribbons driven by swell normals & skylight!
        vec2 rel_b = wp - u_basin_info.xy;
        float b_dist = length(rel_b);
        float eye_r = max(u_basin_info.z, 0.5);
        float in_eye = 1.0 - smoothstep(eye_r * 0.50, eye_r * 1.15, b_dist);

        // Gently curve the shimmer coordinates along the Spiral Basin's orbital weft.
        float swirl_zone = exp(-pow((b_dist - eye_r * 1.95) / (eye_r * 1.65), 2.0));
        float angle_b = atan(rel_b.y, rel_b.x);
        vec2 flow_warp = vec2(
            organic_noise(wp * 0.42 + vec2(u_time * 0.09, -u_time * 0.07)) - 0.5,
            organic_noise(wp * 0.42 + vec2(-u_time * 0.07, u_time * 0.08) + vec2(5.4, 9.1)) - 0.5
        ) * (1.25 + agitation * 0.45);
        vec2 shimmer_uv = wp * 0.34 + flow_warp + (u_camera_pos.xz - wp) * 0.14;
        float silk = sin(shimmer_uv.x * 2.1 + shimmer_uv.y * 1.65 + u_time * 0.55) * 0.5 + 0.5;
        float silk_ridge = pow(silk, 4.0) * (0.16 + 0.14 * organic_noise(wp * 1.3 + u_time * 0.12));

        // Catch skylight specular glint on living surface-tension swells (modulated by vertex normal N).
        vec3 H = normalize(L + V);
        float spec = pow(max(dot(N, H), 0.0), 26.0);
        float fresnel = pow(1.0 - max(dot(N, V), 0.0), 3.0);
        float sheen = clamp((silk_ridge + spec * 0.38 + fresnel * 0.12) * (1.0 - in_eye * 0.35), 0.0, 0.42);
        veil_alpha = clamp(veil_alpha + sheen, 0.0, 0.55);

        // 2. Whisper-subtle Spiral Basin orbital weft & Quiet Eye mirror shimmer!
        if (b_dist < eye_r * 5.8) {
            // Faint spiral current filaments bending around the basin rim (no hard lines!).
            float spiral_phase = angle_b * 3.0 * u_basin_info.w + b_dist * 1.45 - u_time * 0.72;
            float filament = pow(max(sin(spiral_phase), 0.0), 6.0)
                * swirl_zone
                * (0.55 + 0.45 * organic_noise(wp * 1.9 - vec2(u_time * 0.15)));
            veil_alpha = clamp(veil_alpha + filament * 0.18, 0.0, 0.62);
            cobalt += filament * 0.11;

            // Quiet Eye mirror threshold ring + calm stillness charge & awakening bloom.
            float eye_ring = exp(-pow((b_dist - eye_r * 0.86) / 0.13, 2.0));
            float calm_glow = (0.14 + eye_charge * 0.52 + awake_pulse * 0.75) * eye_ring;
            veil_alpha = clamp(veil_alpha + in_eye * (0.06 + eye_charge * 0.14) + calm_glow * 0.25, 0.0, 0.68);
            cobalt += calm_glow * 0.34;
            vermilion += (eye_charge * 0.32 + awake_pulse * 0.65) * eye_ring;
        }

        // 2B. Portal Face Visuals on the Water-Skin (2 Current, 3 Ink Rain, 4 Sunbeam Hearth, 5 Mirror Window)!
        float clarity_amt = clamp(u_portal_clarity.z, 0.0, 1.0);
        float res_pulse = clamp(u_portal_clarity.w, 0.0, 1.0);
        float hearth_amt = clamp(u_portal_hearth.z, 0.0, 1.0);
        float rain_amt = clamp(u_portal_hearth.w, 0.0, 1.0);
        float cur_str = length(u_portal_current.zw);

        // Face 5 (Mirror Window): Part the milky sheen into crystal glass framed by a luminous aperture ring!
        if (clarity_amt > 0.01) {
            float c_dist = length(wp - u_portal_clarity.xy);
            float win_r = 2.85 + (1.0 - clarity_amt) * 0.65;
            float win_in = (1.0 - smoothstep(win_r * 0.62, win_r, c_dist)) * clarity_amt;
            float win_rim = exp(-pow((c_dist - win_r * 0.92) / 0.14, 2.0)) * clarity_amt;
            veil_alpha *= (1.0 - win_in * 0.86);
            veil_alpha = clamp(veil_alpha + win_rim * 0.34, 0.0, 0.72);
            cobalt += win_rim * 0.30;
            vermilion += win_rim * res_pulse * 0.35;
        }

        // Face 4 (Sunbeam Hearth): Warm four-cornered sunlight halo kissing the water-skin.
        if (hearth_amt > 0.01) {
            vec2 h_rel = wp - u_portal_hearth.xy;
            float h_dist = length(h_rel);
            float h_ang = atan(h_rel.y, h_rel.x);
            float petal = 0.88 + 0.12 * cos(h_ang * 4.0 + u_time * 0.35);
            float h_rim = exp(-pow((h_dist - 2.35 * petal) / 0.24, 2.0)) * hearth_amt;
            float h_pool = exp(-(h_dist * h_dist) / (2.6 * 2.6)) * hearth_amt;
            veil_alpha = clamp(veil_alpha + h_rim * 0.22 - h_pool * 0.08, 0.0, 0.72);
            vermilion += (h_rim * 0.36 + h_pool * 0.10) * (1.0 + res_pulse * 0.45);
        }

        // Face 2 (Twin Current): Sweeping directional cobalt-and-silk current ribbons!
        if (cur_str > 0.01) {
            vec2 cur_dir = u_portal_current.zw / max(cur_str, 0.001);
            vec2 cur_perp = vec2(-cur_dir.y, cur_dir.x);
            vec2 c_rel = wp - u_portal_current.xy;
            float c_dist = length(c_rel);
            float c_env = exp(-(c_dist * c_dist) / (5.4 * 5.4)) * cur_str;
            if (c_env > 0.01) {
                float along = dot(c_rel, cur_dir);
                float across = dot(c_rel, cur_perp);
                float wave_phase = across * 2.45 + sin(along * 0.85 - u_time * 2.6) * 0.95;
                float ribbon = pow(max(sin(wave_phase), 0.0), 5.0)
                    * (0.55 + 0.45 * sin(along * 1.4 - u_time * 3.8))
                    * c_env;
                veil_alpha = clamp(veil_alpha + ribbon * 0.24, 0.0, 0.74);
                cobalt += ribbon * 0.34;
            }
        }

        // Face 3 (Ink Rain): Subtle cool dappled shower shimmer across the surface.
        if (rain_amt > 0.01) {
            float dapple = organic_noise(wp * 3.2 + vec2(u_time * 1.8, -u_time * 2.2));
            float shower = smoothstep(0.62, 0.92, dapple) * rain_amt * 0.22;
            veil_alpha = clamp(veil_alpha + shower * 0.45, 0.0, 0.74);
            cobalt += shower * 0.32;
        }

        // 3. Underside creature surface-tension dimples!
        // When calm creatures rise near the water-skin, tiny luminous meniscus bulges shimmer above them!
        for (int i = 0; i < 8; i++) {
            vec4 dimp = u_surface_dimples[i];
            if (dimp.z > 0.03) {
                float d = length(wp - dimp.xy);
                float r = max(dimp.w, 0.18);
                if (d < r * 2.2) {
                    float dome = exp(-(d * d) / (r * r * 0.55)) * dimp.z;
                    float meniscus = exp(-pow((d - r * 0.88) / (r * 0.26), 2.0)) * dimp.z;
                    veil_alpha = clamp(veil_alpha + dome * 0.14 + meniscus * 0.22, 0.0, 0.68);
                    cobalt += meniscus * 0.14;
                }
            }
        }

        // 4. Die grounded contact AO, soft surface shadow, & living meniscus cradle halo!
        vec2 d_xz = wp - u_die_pos.xz;
        float dist_sq = dot(d_xz, d_xz);
        float d_rad = sqrt(dist_sq);
        float height_above = max(u_die_pos.y - 0.5, 0.0);
        float surface_cast = sample_shadow(v_light_space_pos, 1.55) * exp(-height_above * 0.30);
        float ao_radius = 0.44 + height_above * 0.24;
        float contact_ao = exp(-dist_sq / (ao_radius * ao_radius)) * exp(-height_above * 1.55);

        // Delicate luminous surface-tension meniscus ring hugging the resting die's footprint!
        float rest_contact = exp(-height_above * 7.5);
        float breath_r = 0.52 + sin(u_time * 1.85) * 0.025;
        float meniscus_ring = exp(-pow((d_rad - breath_r) / 0.062, 2.0)) * rest_contact;
        float meniscus_outer = exp(-pow((d_rad - (breath_r + 0.18)) / 0.09, 2.0))
            * rest_contact * (0.28 + eye_charge * 0.55 + res_pulse * 0.45);

        veil_alpha = clamp(
            veil_alpha + surface_cast * 0.14 + contact_ao * 0.20 + meniscus_ring * 0.26 + meniscus_outer * 0.16,
            0.0,
            0.74
        );
        cobalt += surface_cast * 0.32 + contact_ao * 0.24 + meniscus_ring * 0.14;
        black += contact_ao * 0.34 + surface_cast * 0.08;
        vermilion += smoothstep(0.10, 0.48, surface_cast) * (1.0 - smoothstep(0.48, 0.90, surface_cast)) * 0.08
            + meniscus_outer * (eye_charge * 0.42 + res_pulse * 0.48);

        // 5. Face-tinted settle ring right beneath the die as its portal transmission opens.
        if (u_settle_pulse > 0.01) {
            float ring_r = 0.58 + (1.0 - u_settle_pulse) * 0.62;
            float ring = exp(-pow((d_rad - ring_r) / 0.095, 2.0)) * u_settle_pulse;
            if (u_settle_face < 1.5) {
                // Face 1: Vermilion Offering
                vermilion += ring * 0.66;
            } else if (u_settle_face > 3.5 && u_settle_face < 4.5) {
                // Face 4: Sunbeam Hearth (warm vermilion + luminous paper veil)
                vermilion += ring * 0.52;
                veil_alpha = clamp(veil_alpha + ring * 0.28, 0.0, 0.78);
            } else if (u_settle_face > 4.5 && u_settle_face < 5.5) {
                // Face 5: Mirror Window (pure glass-paper & cobalt rim)
                cobalt += ring * 0.46;
                veil_alpha = clamp(veil_alpha + ring * 0.36, 0.0, 0.78);
            } else if (u_settle_face > 5.5) {
                // Face 6: Deep Bell (double-plate vermilion + cobalt)
                vermilion += ring * 0.52;
                cobalt += ring * 0.54;
            } else {
                // Face 2 (Current) & Face 3 (Ink Rain): crisp cobalt + faint vermilion edge
                cobalt += ring * 0.48;
                vermilion += ring * (0.14 + res_pulse * 0.36);
            }
        }

        // Track cumulative wave crest energy so crossing ripples spark risograph interference moiré!
        float wave_energy = 0.0;

        // 6. Dynamic die-bounce impact rings on the water-skin.
        for (int i = 0; i < 8; i++) {
            vec4 rip = u_ripples[i];
            if (rip.z >= 0.0 && rip.z < 3.2) {
                float t = rip.z;
                float dist = length(wp - rip.xy);
                float expand = 0.20 + pow(t, 0.62) * (0.78 + rip.w * 0.44);
                float band = exp(-pow((dist - expand) / (0.072 + t * 0.032), 2.0));
                float fade = exp(-t * 1.40) * rip.w;
                float org = 0.66 + 0.52 * organic_noise(wp * 6.5 + rip.xy * 3.1);
                float stamp = band * fade * org;

                wave_energy += stamp;
                veil_alpha = clamp(veil_alpha + stamp * 0.22, 0.0, 0.74);
                vermilion += stamp * 0.38;
                cobalt += stamp * 0.22;
            }
        }

        // 7. Expanding surface tap waves (synchronized with physics TABLE_WAVE_SPEED = 5.2).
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
                float glint_crest = exp(-pow((dist - (wave_r + 0.05)) / (crest_w * 0.9), 2.0)) * fade;

                wave_energy += crest * fade;
                veil_alpha = clamp(veil_alpha + glint_crest * 0.30, 0.0, 0.74);
                cobalt += (crest * 0.56 + trail * 0.38) * fade + tap_dot * 0.40;
                vermilion += (verm_edge * 0.28 + trail * 0.14) * fade + tap_dot * 0.34;
                black += crest * 0.09 * fade;
            }
        }

        // 8. Under-surface pond ripples (splashes, rain droplets, sonar replies, food bells, Deep Bell wave).
        for (int i = 0; i < 16; i++) {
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
                    float w_c = 0.055 + t * 0.032;
                    float ring = exp(-pow((dist - r_wave) / w_c, 2.0));
                    wave_energy += ring * fade * 0.75;
                    cobalt += ring * 0.40 * fade;
                    veil_alpha = clamp(veil_alpha + ring * 0.18 * fade, 0.0, 0.74);
                } else if (pb.z < 1.5) {
                    float w_c = 0.075 + t * 0.036;
                    float ring = exp(-pow((dist - r_wave) / w_c, 2.0));
                    float ring2 = exp(-pow((dist - max(r_wave - 0.32, 0.0)) / w_c, 2.0))
                        * smoothstep(0.0, 0.28, r_wave - 0.12) * 0.55;
                    wave_energy += ring * fade;
                    vermilion += (ring * 0.66 + ring2 * 0.42) * fade;
                    cobalt += ring * 0.14 * fade;
                } else {
                    float w_c = 0.13 + t * 0.052;
                    float crest_c = exp(-pow((dist - r_wave) / w_c, 2.0));
                    float crest_v = exp(-pow((dist - (r_wave - 0.12)) / (w_c * 0.92), 2.0));
                    float trail_r = max(r_wave - 0.58, 0.0);
                    float dots = smoothstep(0.0, 0.7, sin(atan(wp.y - pa.y, wp.x - pa.x) * 32.0));
                    float trail = exp(-pow((dist - trail_r) / (0.075 + t * 0.038), 2.0))
                        * smoothstep(0.0, 0.32, r_wave - 0.48) * (0.45 + 0.55 * dots);

                    wave_energy += crest_c * fade;
                    cobalt += (crest_c * 0.66 + trail * 0.40) * fade;
                    vermilion += (crest_v * 0.64 + trail * 0.30) * fade;
                    black += crest_c * 0.15 * fade;
                }
            }
        }

        // Wave-crossing interference shimmer peak (subtle risograph moiré where ripples collide!).
        float moire = smoothstep(0.75, 1.35, wave_energy);
        veil_alpha = clamp(veil_alpha + moire * 0.26, 0.0, 0.80);
        vermilion += moire * 0.22;

        out_inks = vec4(
            clamp(cobalt, 0.0, 1.0),
            clamp(vermilion, 0.0, 1.0),
            clamp(black, 0.0, 1.0),
            clamp(veil_alpha, 0.0, 0.85)
        );
        // COLOR_ATTACHMENT1 is disabled via draw_buffers during the water-skin pass,
        // preserving sharp underwater creature silhouettes for Sobel edge detection.
        out_normal_depth = vec4(0.5, 0.5, 1.0, 1.0);
        return;
    }

    float cobalt = 0.0;
    float vermilion = 0.0;
    float black = 0.0;
    float mask = 0.0;

    if (v_face_id > 9.5) {
        // === SCULPTED 3D UNDERWATER POND CREATURES, HABITAT, STONE RING, PELLETS & BUBBLES ===
        // Deep-water ink-fog submergence: spans real aqueous depth (-0.22 down to -5.8),
        // clarifying when the player slows down or opens Face 5's Mirror Window!
        float win_d = length(v_world_pos.xz - u_portal_clarity.xy);
        float win_clear = (1.0 - smoothstep(2.0, 3.6, win_d)) * clamp(u_portal_clarity.z, 0.0, 1.0);
        float depth_span = mix(3.4, 5.2, calmness) + win_clear * 3.8;
        float submerge = clamp((-v_world_pos.y - 0.22) / depth_span, 0.0, 1.0) * (1.0 - win_clear * 0.62);
        float deep_fog = smoothstep(0.25, 1.0, submerge);
        mask = mix(0.88, 0.16, submerge);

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
            // MAT_STOCK: Warm ivory fish bellies, koi flanks, turtle plastron, bubbles, stone caps.
            cobalt = smoothstep(0.18, 0.92, shade_s) * 0.62 + (1.0 - clamp(N.y * 0.5 + 0.5, 0.0, 1.0)) * 0.08;
            vermilion = lit_rim * 0.26 + pulse * 0.22;
            black = smoothstep(0.74, 1.0, shade_s) * 0.12;
        } else if (v_face_id < 11.5) {
            // MAT_VERMILION: Vivid Koi calico patches, food pellets, lotus petals, Leviathan stripes.
            vermilion = clamp(0.78 + (1.0 - shade_s) * 0.22 + pulse * 0.18 - variant * 0.08, 0.0, 1.0);
            cobalt = smoothstep(0.36, 0.96, shade_s) * 0.28 + variant * 0.08;
            black = smoothstep(0.72, 1.0, shade_s) * 0.14;
        } else if (v_face_id < 12.5) {
            // MAT_COBALT: Deep cobalt minnows, lily pads, turtle shell plates, swaying kelp, monoliths.
            cobalt = clamp(0.52 + shade_s * 0.42, 0.0, 0.94);
            vermilion = lit_rim * 0.22 + pulse * 0.32 + variant * 0.08;
            black = smoothstep(0.58, 1.0, shade_s) * 0.22;
        } else {
            // MAT_CHARCOAL: Crisp eyes, barbels, river pebbles, stems, shadowed stone faces.
            black = clamp(0.76 + shade_s * 0.22, 0.0, 0.96);
            cobalt = 0.26 + shade_s * 0.18;
            vermilion = lit_rim * 0.10 + pulse * 0.14;
        }

        // Subtle sunlit caustic shimmer dancing over the backs of swimming fish (+ Face-4 Hearth warmth)!
        float h_d = length(v_world_pos.xz - u_portal_hearth.xy);
        float hearth_in = exp(-(h_d * h_d) / (3.1 * 3.1)) * clamp(u_portal_hearth.z, 0.0, 1.0);
        float back_caustic = pond_caustics(v_world_pos.xz + vec2(v_world_pos.y * 0.35), u_time)
            * clamp(N.y, 0.0, 1.0) * (1.0 - submerge * 0.65);
        cobalt = max(cobalt - back_caustic * (0.22 + hearth_in * 0.24) - hearth_in * 0.10, 0.0);
        vermilion = clamp(vermilion - back_caustic * 0.08 + hearth_in * 0.18 * clamp(N.y, 0.0, 1.0), 0.0, 1.0);

        // Velvety indigo aqueous depth veil: shapes far down in a basin emerge slowly out of cobalt fog,
        // then snap into crisp warm risograph color as they climb toward the water-skin or Mirror Window!
        float fog_cobalt = mix(0.54, 0.78, deep_fog);
        cobalt = mix(cobalt, max(cobalt, fog_cobalt), submerge * 0.68);
        vermilion *= mix(1.0, 0.34, submerge);
        vermilion += pulse * 0.28 * (1.0 - deep_fog * 0.35);
        black = mix(black, max(black * 0.65, 0.16 * deep_fog), submerge * 0.62);
    } else if (v_face_id > 0.5) {
        // === HERO 3D DIE SURFACE (ABOVE THE WATER-SKIN) ===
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
        // === SCULPTED 3D AQUEOUS BATHYMETRY FLOOR (SHALLOWS -> DROP-OFF -> DEEP INDIGO BASIN) ===
        mask = 0.0;
        vec2 wp = v_world_pos.xz;
        float depth = max(-v_world_pos.y, 0.0);
        // 0.0 = sunlit pebble shallows (~1.9), 1.0 = deep indigo basin (~6.0).
        float depth_t = clamp((depth - 1.85) / 4.15, 0.0, 1.0);
        float shallow_t = 1.0 - depth_t;
        // Agitation slightly clouds the deep water veil; stillness & Face-5 Mirror Window clarify the sunken floor!
        float win_d = length(wp - u_portal_clarity.xy);
        float win_clear = (1.0 - smoothstep(1.9, 3.7, win_d)) * clamp(u_portal_clarity.z, 0.0, 1.0);
        float hearth_d = length(wp - u_portal_hearth.xy);
        float hearth_pool = exp(-(hearth_d * hearth_d) / (3.2 * 3.2)) * clamp(u_portal_hearth.z, 0.0, 1.0);
        float murk = (1.0 - calmness) * 0.14 * depth_t * (1.0 - win_clear * 0.85);

        // 1. Directional 3D slope shading so underwater drop-off cliffs read dramatically!
        float slope_ndl = clamp(dot(N, L) * 0.5 + 0.5, 0.0, 1.0);
        float slope_shade = (1.0 - slope_ndl) * 0.34;
        float slope_steep = 1.0 - clamp(N.y, 0.0, 1.0);

        // 2. Risograph topographic bathymetry contour lines stepping down into the deep!
        float bed_detail = organic_noise(wp * 0.95 + vec2(14.3, 2.7));
        float contour_line = exp(-pow(abs(fract(depth * 1.55) - 0.5) / 0.048, 2.0));
        float contour = contour_line * (0.09 + slope_steep * 0.38) * (0.65 + calmness * 0.35 + win_clear * 0.45);

        // Layered cobalt wash: bright warm cotton paper in the shallows, velvety indigo in deep basins.
        cobalt = mix(0.21, 0.78, pow(depth_t, 0.88)) * (1.0 - win_clear * 0.32 * depth_t)
            + bed_detail * (0.055 * shallow_t)
            + slope_shade
            + contour
            + murk;
        black = smoothstep(0.42, 1.0, depth_t) * 0.22 * (1.0 - win_clear * 0.35) + slope_shade * 0.28 + contour * 0.22;

        // 3. Luminous drifting sunlight caustics — vivid in shallows, amplified inside Face-4 Sunbeam Hearth!
        float caust = pond_caustics(wp, u_time);
        float caust_vis = mix(0.21, 0.055, depth_t) * (0.72 + calmness * 0.28)
            + hearth_pool * 0.28
            + win_clear * 0.14;
        cobalt = max(cobalt - caust * caust_vis - hearth_pool * 0.14, 0.04);
        vermilion += hearth_pool * (0.12 + caust * 0.34);

        // 4. Smooth submerged river pebbles (read crisply in sunlit shallows, fade into silt in the deep).
        if (shallow_t > 0.12) {
            vec2 pebble_cell = floor(wp * 0.52);
            vec2 pebble_f = fract(wp * 0.52) - 0.5;
            vec2 jitter = vec2(hash21(pebble_cell), hash21(pebble_cell + vec2(19.1, 7.3))) - 0.5;
            float pd = length(pebble_f - jitter * 0.52);
            float pr = 0.12 + hash21(pebble_cell + vec2(4.7, 31.2)) * 0.12;
            float has_pebble = step(0.75, hash21(pebble_cell + vec2(9.2, 13.4)));
            float pebble_ring = exp(-pow((pd - pr) / 0.036, 2.0)) * has_pebble * 0.085 * shallow_t;
            float pebble_fill = smoothstep(pr + 0.03, pr - 0.03, pd) * has_pebble * 0.055 * shallow_t;
            cobalt += pebble_ring + pebble_fill;
            black += pebble_ring * 0.22;
        }

        // 5. Sacred Spiral Basin floor resonance halo around the Sunken Stone Ring!
        float bd = length(wp - u_basin_info.xy);
        float eye_r = max(u_basin_info.z, 0.5);
        if (bd < eye_r * 2.2) {
            float ring_glow = exp(-pow((bd - eye_r * 0.78) / 0.28, 2.0));
            float center_glow = exp(-(bd * bd) / (eye_r * eye_r * 0.45));
            float resonance = 0.12 + eye_charge * 0.65 + awake_pulse * 0.95 + win_clear * 0.35;
            cobalt = max(cobalt - ring_glow * resonance * 0.22, 0.10);
            vermilion += (ring_glow * 0.45 + center_glow * 0.22) * resonance;
        }

        // 6. Cast shadows projected onto the sculpted floor (softening gracefully at abyssal depths).
        float floor_shadow = sample_shadow(v_light_space_pos, 2.35 + depth_t * 1.4);
        float shadow_strength = mix(1.0, 0.48, depth_t);
        cobalt += floor_shadow * 0.42 * shadow_strength;
        black += floor_shadow * 0.16 * shadow_strength;
        vermilion += smoothstep(0.08, 0.45, floor_shadow)
            * (1.0 - smoothstep(0.45, 0.90, floor_shadow))
            * 0.075 * shadow_strength;

        // 7. Soft underwater caustic echo of active pond ripples projected down onto the bed!
        for (int i = 0; i < 16; i++) {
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
                    vermilion += band * fade * 0.55;
                } else {
                    cobalt = max(cobalt - band * fade * 0.35, 0.05);
                    vermilion += band * fade * 0.35;
                }
            }
        }

        // Subtle warm paper specks so the pond bed feels authentically risograph-printed.
        float dust_v = organic_noise(wp * 4.4 + vec2(27.2, 11.8))
            * organic_noise(wp * 13.8 + vec2(8.6, 21.4));
        vermilion += smoothstep(0.66, 0.88, dust_v) * (0.07 * shallow_t + 0.025);
    }

    out_inks = vec4(clamp(cobalt, 0.0, 1.0), clamp(vermilion, 0.0, 1.0), clamp(black, 0.0, 1.0), mask);

    vec3 vn = normalize(v_view_normal) * 0.5 + 0.5;
    float norm_depth = clamp((v_view_depth - 0.2) / 18.5, 0.0, 1.0);
    out_normal_depth = vec4(vn, norm_depth);
}
