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
// Portal Face 4 Warm Lantern Hearth + Face 3 Ink Rain: xy = hearth center xz, z = hearth_glow (0..1), w = rain_norm (0..1).
uniform vec4 u_portal_hearth;
// Portal Face 2 Twin Current: xy = center xz, zw = dir_xz * strength.
uniform vec4 u_portal_current;
// Unseen colossal Deep Drifter: a = (pos_x, pos_z, heading, phase), b = (presence, reveal, mystery_resonance, awake_norm).
uniform vec4 u_drifter_a;
uniform vec4 u_drifter_b;
// Nearest Sunken Relic seal & ley-line: a = (pos_x, pos_z, attuned_face, awake_glow), b = (ley_x, ley_z, reveal, pulse).
uniform vec4 u_relic_seal_a;
uniform vec4 u_relic_seal_b;
// Near-surface creature underside dimples: xy = world xz, z = strength (0..1), w = radius.
uniform vec4 u_surface_dimples[8];
// Luminous Lantern fish underwater light pools: xyz = world pos, w = glow intensity.
uniform vec4 u_lantern_lights[4];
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

// Exact match with `one_die_terrain::bed_y_with_basin` for razor-sharp per-fragment terrace & channel normals.
float eval_bed_y(vec2 wp, vec4 basin) {
    float warp_x = sin(wp.y * 0.125 + 0.6) * 1.85 + cos(wp.x * 0.082 - 1.3) * 1.15;
    float warp_z = cos(wp.x * 0.118 - 0.9) * 1.85 + sin(wp.y * 0.091 + 0.7) * 1.15;
    vec2 ww = wp + vec2(warp_x, warp_z);

    float w1 = sin(ww.x * 0.135 + ww.y * 0.075 + 0.4)
        * cos(ww.y * 0.125 - ww.x * 0.068 + 1.1);
    float w2 = sin(ww.x * 0.25 - ww.y * 0.21 + 2.3) * 0.55
        + cos(ww.x * 0.105 + ww.y * 0.28 - 0.8) * 0.45;
    float raw = 0.5 + 0.36 * w1 + 0.20 * w2;

    float shelf = smoothstep(0.24, 0.78, raw);
    float st = shelf * 3.0;
    float si = floor(st);
    float sf = st - si;
    float terraced = (si + smoothstep(0.20, 0.80, sf)) / 3.0;
    float y = -1.78 - terraced * 3.10;

    float ch_phase = (wp.x * 0.102 - wp.y * 0.086 + 0.55)
        + sin(wp.y * 0.074 + wp.x * 0.042 + 0.9) * 1.35
        + cos(wp.x * 0.185 + wp.y * 0.155 - 1.2) * 0.38;
    float ch_ridge = abs(sin(ch_phase));
    float channel_cut = 1.0 - smoothstep(0.06, 0.38, ch_ridge);
    float dc = ch_ridge - 0.44;
    float channel_bank = exp(-(dc * dc) / (0.16 * 0.16)) * 0.24;
    y += channel_bank;
    y -= channel_cut * 2.25;

    float origin_d = length(wp);
    float start_shoal = 1.0 - smoothstep(2.9, 6.8, origin_d);
    y = y + (-1.92 - y) * start_shoal * 0.90;

    float bd = length(wp - basin.xy);
    float outer_bowl = 1.0 - smoothstep(basin.z * 1.45, basin.z * 4.35, bd);
    float inner_pit = 1.0 - smoothstep(basin.z * 0.42, basin.z * 1.85, bd);
    float dr = bd - basin.z * 3.20;
    float rim_w = basin.z * 1.05;
    float rim_bump = exp(-(dr * dr) / max(rim_w * rim_w, 0.1)) * 0.46;
    y += rim_bump;
    y -= outer_bowl * 2.55 + inner_pit * 2.15;

    float mound = sin(ww.x * 0.54 + 0.4) * cos(ww.y * 0.49 - 0.8) * 0.14;
    float ripple = sin(wp.x * 1.15 + wp.y * 0.62 + 0.7)
        * cos(wp.y * 1.02 - wp.x * 0.58 - 1.2)
        * 0.065;
    return clamp(y + mound + ripple, -8.60, -1.45);
}

// Per-fragment analytical lakebed normal + subtle sand-ripple / strata micro-relief.
vec3 eval_bed_normal(vec2 wp, vec4 basin) {
    float eps = 0.14;
    float hx = (eval_bed_y(wp + vec2(eps, 0.0), basin) - eval_bed_y(wp - vec2(eps, 0.0), basin)) / (2.0 * eps);
    float hz = (eval_bed_y(wp + vec2(0.0, eps), basin) - eval_bed_y(wp - vec2(0.0, eps), basin)) / (2.0 * eps);
    // Subtle micro-ripple relief from flowing water across sand bars and silt ledges.
    float rx = cos(wp.x * 3.4 + wp.y * 1.5 + organic_noise(wp * 0.7) * 2.2) * 0.07;
    float rz = sin(wp.y * 3.1 - wp.x * 1.4 + organic_noise(wp * 0.7 + vec2(4.1, 8.3)) * 2.2) * 0.07;
    return normalize(vec3(-(hx + rx), 1.0, -(hz + rz)));
}

// Exact match with `one_die_terrain::biome_climate` so lakebed ground textures align with miniature biomes.
float eval_biome_climate(vec2 wp) {
    float wx = wp.x + sin(wp.y * 0.14 + 0.8) * 1.65;
    float wz = wp.y + cos(wp.x * 0.13 - 0.5) * 1.65;
    float s1 = sin(wx * 0.165 + wz * 0.115 + 0.35);
    float s2 = cos(wx * 0.095 - wz * 0.185 + 1.45);
    return clamp(0.5 + 0.30 * s1 + 0.22 * s2, 0.0, 1.0);
}

// Two parallaxed drifting strata of delicate suspended micro-motes in the underwater column,
// catching sunlight in shallows and warm ember light inside Lantern fish & Face-4 Hearth pools.
vec2 eval_micro_motes(vec3 world_pos, float hearth_pool, float lantern_glow) {
    vec3 ray = world_pos - u_camera_pos;
    float under_y = max(-world_pos.y, 0.0);
    if (under_y < 0.45 || ray.y >= -0.05) {
        return vec2(0.0);
    }
    vec2 cur_drift = u_portal_current.zw * 0.35;
    float lit_mote = 0.0;
    float warm_mote = 0.0;

    // Upper sunlit plankton/silt plane (y = -0.68)
    if (under_y > 0.72) {
        float t1 = (-0.68 - u_camera_pos.y) / ray.y;
        vec2 p1 = u_camera_pos.xz + ray.xz * t1 + vec2(u_time * 0.075, -u_time * 0.052) - cur_drift * u_time * 0.08;
        vec2 cell1 = floor(p1 * 1.95);
        vec2 f1 = fract(p1 * 1.95) - 0.5;
        vec2 j1 = vec2(hash21(cell1 + vec2(3.1, 7.4)), hash21(cell1 + vec2(17.9, 5.2))) - 0.5;
        j1 += vec2(sin(u_time * 0.75 + hash21(cell1) * 6.28), cos(u_time * 0.62 + hash21(cell1 + 4.0) * 6.28)) * 0.14;
        float d1 = length(f1 - j1 * 0.55);
        float present1 = step(0.68, hash21(cell1 + vec2(9.7, 23.1)));
        float speck1 = smoothstep(0.075, 0.018, d1) * present1 * smoothstep(0.72, 1.35, under_y);
        lit_mote += speck1 * 0.55;
        warm_mote += speck1 * (hearth_pool * 0.85 + lantern_glow * 0.55);
    }

    // Mid-depth suspended snow/spore plane (y = -1.85)
    if (under_y > 1.90) {
        float t2 = (-1.85 - u_camera_pos.y) / ray.y;
        vec2 p2 = u_camera_pos.xz + ray.xz * t2 + vec2(-u_time * 0.055, u_time * 0.068) - cur_drift * u_time * 0.06;
        vec2 cell2 = floor(p2 * 1.55 + vec2(13.2, 6.7));
        vec2 f2 = fract(p2 * 1.55 + vec2(13.2, 6.7)) - 0.5;
        vec2 j2 = vec2(hash21(cell2 + vec2(11.3, 2.9)), hash21(cell2 + vec2(4.6, 19.8))) - 0.5;
        j2 += vec2(cos(u_time * 0.58 + hash21(cell2) * 6.28), sin(u_time * 0.64 + hash21(cell2 + 8.0) * 6.28)) * 0.16;
        float d2 = length(f2 - j2 * 0.55);
        float present2 = step(0.72, hash21(cell2 + vec2(15.4, 8.9)));
        float twinkle = 0.55 + 0.45 * sin(u_time * 2.1 + hash21(cell2) * 6.28);
        float speck2 = smoothstep(0.085, 0.022, d2) * present2 * smoothstep(1.90, 2.70, under_y) * twinkle;
        lit_mote += speck2 * 0.45;
        warm_mote += speck2 * (0.30 + hearth_pool * 0.80 + lantern_glow * 0.90);
    }

    return clamp(vec2(lit_mote, warm_mote), 0.0, 1.0);
}

// Etched sunken stone-ring seal with 1..6 attuned-face pip-constellation nodes and an awakening
// ley-line thread curving softly across the lakebed toward the nearest Spiral Basin.
// Returns vec3(ring_glow, pip_glow, ley_glow).
vec3 eval_relic_seal(vec2 wp, float extra_vis) {
    float face_f = u_relic_seal_a.z;
    if (face_f < 0.5) {
        return vec3(0.0);
    }
    vec2 center = u_relic_seal_a.xy;
    float awake = clamp(u_relic_seal_a.w, 0.0, 1.0);
    float reveal = clamp(u_relic_seal_b.z, 0.0, 1.0);
    float pulse = clamp(u_relic_seal_b.w, 0.0, 1.0);
    float vis = clamp(max(max(reveal, awake), max(pulse, extra_vis)), 0.0, 1.0);
    if (vis < 0.03) {
        return vec3(0.0);
    }

    vec2 rel = wp - center;
    float d = length(rel);
    float ring_glow = 0.0;
    float pip_glow = 0.0;
    float ley_glow = 0.0;

    if (d < 2.2) {
        float seal_r = 1.18;
        float ang = atan(rel.y, rel.x);
        float dash = 0.58 + 0.42 * sin(ang * 12.0 - u_time * (0.25 + awake * 0.45));
        float outer_ring = exp(-pow((d - seal_r) / 0.068, 2.0)) * (0.55 + 0.45 * dash);
        float inner_ring = exp(-pow((d - 0.86) / 0.052, 2.0)) * (0.35 + awake * 0.45);
        ring_glow = (outer_ring + inner_ring * 0.55) * vis;

        // 1..6 symmetric pip-constellation nodes etched along the seal ring.
        int pip_count = int(clamp(floor(face_f + 0.5), 1.0, 6.0));
        float spin = u_time * (0.04 + awake * 0.16);
        for (int i = 0; i < 6; i++) {
            if (i >= pip_count) {
                break;
            }
            float pa = spin + (float(i) / float(pip_count)) * 6.2831853 + 0.35;
            vec2 p_pos = vec2(cos(pa), sin(pa)) * seal_r;
            float pd = length(rel - p_pos);
            float pip = exp(-(pd * pd) / (0.088 * 0.088));
            float halo = exp(-(pd * pd) / (0.20 * 0.20)) * (0.35 + awake * 0.40);
            pip_glow = max(pip_glow, (pip + halo) * vis);
        }
    }

    // Awakened gossamer ley-line ribbon drifting across the lakebed toward the nearest Spiral Basin.
    if (awake > 0.05) {
        vec2 target = u_relic_seal_b.xy;
        vec2 seg = target - center;
        float seg_len = length(seg);
        if (seg_len > 1.5) {
            vec2 dir = seg / seg_len;
            vec2 perp = vec2(-dir.y, dir.x);
            float along = dot(rel, dir);
            if (along > 1.05 && along < seg_len - 1.2) {
                float meander = sin(along * 0.65 - u_time * 0.55) * 0.24;
                float across = abs(dot(rel, perp) - meander);
                float line = exp(-pow(across / 0.13, 2.0));
                float travel = 0.45 + 0.55 * pow(max(sin(along * 1.45 - u_time * 1.85), 0.0), 3.0);
                float end_fade = smoothstep(1.05, 2.2, along) * (1.0 - smoothstep(seg_len - 2.6, seg_len - 1.2, along));
                ley_glow = line * travel * end_fade * awake * 0.72;
            }
        }
    }

    return clamp(vec3(ring_glow, pip_glow, ley_glow), 0.0, 1.0);
}

// Unseen colossal Deep Drifter gliding slowly across the abyssal lakebed.
// Returns vec2(velvet_abyss_shadow, dorsal_star_pips).
vec2 eval_deep_drifter(vec2 wp, float light_reveal) {
    float presence = clamp(u_drifter_b.x, 0.0, 1.0);
    if (presence < 0.015) {
        return vec2(0.0);
    }
    vec2 rel = wp - u_drifter_a.xy;
    if (dot(rel, rel) > 58.0) {
        return vec2(0.0);
    }

    float h = u_drifter_a.z;
    float phase = u_drifter_a.w;
    vec2 fwd = vec2(cos(h), -sin(h));
    vec2 side = vec2(-fwd.y, fwd.x);
    float along = dot(rel, fwd);
    float across_raw = dot(rel, side);

    // Slow, majestic serpentine undulation growing gently from head toward ribbon tail.
    float tail_flex = clamp((1.6 - along) / 5.2, 0.0, 1.35);
    float wave = sin(along * 0.58 - phase * 1.25) * (0.14 + 0.52 * tail_flex * tail_flex);
    float across = across_raw - wave;

    // Tapered elongated head & torso + sweeping manta-like pectoral wings + long ribbon tail.
    float body_t = clamp((along + 5.2) / 7.3, 0.0, 1.0);
    float torso_w = (0.16 + 0.88 * pow(sin(body_t * 3.14159), 1.35)) * smoothstep(-5.6, -4.4, along)
        * (1.0 - smoothstep(1.35, 2.25, along));
    // Sweeping curved wings flanking the upper mantle.
    float wing_env = exp(-pow((along - 0.15) / 1.15, 2.0));
    float wing_sweep = abs(across) * 0.42;
    float wing_al = along + wing_sweep;
    float wing_w = exp(-pow((wing_al - 0.25) / 1.05, 2.0)) * 2.15 * wing_env;

    float half_w = max(torso_w, wing_w);
    float edge_org = 0.86 + 0.28 * organic_noise(wp * 1.15 + vec2(phase * 0.2));
    float body_mask = (1.0 - smoothstep(half_w * 0.52, half_w * 1.18 + 0.25, abs(across)))
        * smoothstep(-5.5, -4.2, along)
        * (1.0 - smoothstep(1.45, 2.35, along))
        * edge_org;

    // Faint bioluminescent dorsal star-pips unveiled only by Mirror Window, Hearth, Lanterns, or Deep Bell.
    float dorsal = 0.0;
    float rev = clamp(max(u_drifter_b.y, light_reveal), 0.0, 1.0);
    if (rev > 0.06 && body_mask > 0.08) {
        for (int i = 0; i < 5; i++) {
            float node_al = 1.15 - float(i) * 0.92;
            float dx = along - node_al;
            float dy = across;
            float dot_r = 0.15 - float(i) * 0.014;
            float spark = exp(-(dx * dx + dy * dy) / (dot_r * dot_r));
            float tw = 0.68 + 0.32 * sin(u_time * 2.2 + float(i) * 1.45);
            dorsal = max(dorsal, spark * tw);
        }
        dorsal *= rev * presence;
    }

    return clamp(vec2(body_mask * presence, dorsal), 0.0, 1.0);
}

// Impossible twilight starlight & faint crescent reflection shimmering on still water-skin.
// Returns vec2(paper_starlight, vermilion_glint).
vec2 eval_celestial_reflection(
    vec2 wp,
    vec2 flow_warp,
    float mirror_t,
    float wave_energy,
    float mystery_res
) {
    float calm_mirror = clamp(mirror_t, 0.0, 1.0) * exp(-wave_energy * 2.4);
    if (calm_mirror < 0.04) {
        return vec2(0.0);
    }

    // Parallaxed reflection coordinates shifted by view vector as if mirroring a hidden twilight sky.
    vec2 sky_uv = wp * 0.62 - (u_camera_pos.xz - wp) * 0.24 + flow_warp * (0.24 + wave_energy * 0.90);
    vec2 cell = floor(sky_uv * 1.65);
    vec2 f = fract(sky_uv * 1.65) - 0.5;
    vec2 j = vec2(hash21(cell + vec2(5.1, 13.7)), hash21(cell + vec2(21.3, 4.9))) - 0.5;
    float d = length(f - j * 0.64);
    float seed = hash21(cell + vec2(17.2, 31.6));
    float threshold = mix(0.84, 0.75, mystery_res);
    float is_star = step(threshold, seed);
    float twinkle = 0.52 + 0.48 * sin(u_time * (1.8 + seed * 1.4) + seed * 6.28318);
    float star = smoothstep(0.072, 0.014, d) * is_star * twinkle;
    float is_warm = step(0.92 - mystery_res * 0.08, seed);

    // Subtle gossamer celestial arc echoing an unseen crescent/astrolabe in deep stillness.
    vec2 arc_p = (wp - u_die_pos.xz) * 0.48 - (u_camera_pos.xz - wp) * 0.14 + flow_warp * 0.18;
    float arc_r = length(arc_p - vec2(-0.55, 0.42));
    float arc_cut = smoothstep(0.45, 0.95, length(arc_p - vec2(-0.22, 0.62)));
    float crescent = exp(-pow((arc_r - 1.15) / 0.065, 2.0)) * arc_cut * (0.22 + mystery_res * 0.36);

    float paper = (star * 0.52 + crescent * 0.32) * calm_mirror;
    float verm = (star * is_warm * 0.48 + crescent * mystery_res * 0.24) * calm_mirror;
    return clamp(vec2(paper, verm), 0.0, 1.0);
}

// Warm 3D light pools cast by luminous Lantern fish gliding through murky depth.
float eval_lantern_glow(vec3 world_pos) {
    float glow = 0.0;
    for (int i = 0; i < 4; i++) {
        vec4 lt = u_lantern_lights[i];
        if (lt.w > 0.02) {
            vec3 d = world_pos - lt.xyz;
            // Slightly broader horizontal reach so lantern embers illuminate nearby shelves & flora.
            float dist2 = dot(d.xz, d.xz) * 0.65 + d.y * d.y * 1.15;
            glow += exp(-dist2 / 4.4) * lt.w;
        }
    }
    return clamp(glow, 0.0, 1.35);
}

// Face-4 Warm Lantern Hearth: descending 3D ember cone + gentle rising thermal shimmer
// that penetrates murky shelves & channels in warm vermilion light.
float eval_hearth_lantern_cone(vec3 world_pos) {
    float h_glow = clamp(u_portal_hearth.z, 0.0, 1.0);
    if (h_glow <= 0.01) {
        return 0.0;
    }
    float under_y = max(-world_pos.y, 0.0);
    float cone_r = 2.45 + under_y * 0.44;
    float d = length(world_pos.xz - u_portal_hearth.xy);
    float radial = exp(-(d * d) / (cone_r * cone_r));
    float depth_reach = exp(-under_y * 0.19);
    float shimmer = 0.90 + 0.10 * sin(
        under_y * 3.8
            + u_time * 3.1
            + organic_noise(world_pos.xz * 1.15 - vec2(0.0, u_time * 0.35)) * 3.0
    );
    return clamp(radial * depth_reach * shimmer * h_glow, 0.0, 1.15);
}

// Face-6 Deep Bell traveling underwater acoustic shell that momentarily etches unseen shapes out of murk!
float eval_sonar_etch(vec3 world_pos) {
    float under_y = max(-world_pos.y, 0.0);
    float etch = 0.0;
    for (int i = 0; i < 16; i++) {
        if (i >= u_pond_ripple_count) {
            break;
        }
        vec4 pa = u_pond_ripples_a[i];
        vec4 pb = u_pond_ripples_b[i];
        float t = pa.z;
        float max_t = max(pb.x, 0.05);
        if (pb.z > 1.5 && t >= 0.0 && t < max_t) {
            float dist = length(world_pos.xz - pa.xy);
            // Acoustic shell sweeps slightly downward into deeper trenches as it expands outward.
            float r_wave = max(t * pa.w - under_y * 0.28, 0.0);
            float norm_t = t / max_t;
            float fade = (1.0 - norm_t) * (1.0 - norm_t) * pb.y;
            float band = exp(-pow((dist - r_wave) / (0.42 + t * 0.14), 2.0));
            etch = max(etch, band * fade);
        }
    }
    return clamp(etch, 0.0, 1.0);
}

// Swirling suspended silt plumes stirred up beneath recent die impacts.
float eval_impact_silt(vec2 wp, float t_now) {
    float silt = 0.0;
    for (int i = 0; i < 8; i++) {
        vec4 rip = u_ripples[i];
        if (rip.z >= 0.0 && rip.z < 3.2) {
            float age = rip.z;
            float d = length(wp - rip.xy);
            float r = 0.55 + age * 0.65;
            float cloud = exp(-(d * d) / (r * r)) * exp(-age * 0.85) * rip.w;
            float swirl = 0.55 + 0.45 * organic_noise(wp * 2.1 + vec2(t_now * 0.35, -t_now * 0.28));
            silt += cloud * swirl;
        }
    }
    return clamp(silt, 0.0, 1.0);
}

// Volumetric risographic murky-depth evaluation along the real underwater view ray!
// Returns vec3(murk_extinction, parallax_silt_veil, sobel_edge_visibility).
vec3 eval_water_murk(
    vec3 world_pos,
    float calmness,
    float win_clear,
    float hearth_pool,
    float lantern_glow,
    float sonar_etch
) {
    vec3 ray = world_pos - u_camera_pos;
    float under_y = max(-world_pos.y, 0.0);
    // True underwater optical path length: steep straight-down rays see deeper than glancing angles!
    float water_frac = under_y / max(-ray.y, 0.12);
    float water_ray_len = length(ray) * clamp(water_frac, 0.0, 1.0);

    // 2 parallaxed suspended-silt volumetric strata drifting slowly in 3D depth space.
    float silt_veil = 0.0;
    if (under_y > 1.35) {
        float t1 = (-1.45 - u_camera_pos.y) / min(ray.y, -0.05);
        vec2 p1 = u_camera_pos.xz + ray.xz * t1;
        float w1 = smoothstep(1.35, 2.55, under_y);
        float c1 = organic_noise(p1 * 0.46 + vec2(u_time * 0.045, -u_time * 0.032));
        silt_veil += smoothstep(0.32, 0.82, c1) * w1 * 0.38;
    }
    if (under_y > 2.95) {
        float t2 = (-3.15 - u_camera_pos.y) / min(ray.y, -0.05);
        vec2 p2 = u_camera_pos.xz + ray.xz * t2;
        float w2 = smoothstep(2.95, 4.60, under_y);
        float c2 = organic_noise(p2 * 0.34 + vec2(-u_time * 0.035, u_time * 0.028) + vec2(9.4, 3.7));
        silt_veil += smoothstep(0.26, 0.78, c2) * w2 * 0.48;
    }

    float impact_silt = eval_impact_silt(world_pos.xz, u_time) * smoothstep(0.15, 1.25, under_y);
    float agitation = 1.0 - calmness;

    // Effective optical extinction distance: calm stillness, Mirror Window, Lantern Hearth, Lanterns & Deep Bell push it deeper.
    float ext_dist = mix(3.05, 5.10, calmness)
        + win_clear * 3.85
        + hearth_pool * 1.95
        + lantern_glow * 2.15
        + sonar_etch * 2.40;
    float raw_opt = clamp((water_ray_len - 0.32) / max(ext_dist, 1.2), 0.0, 1.45);
    float murk = clamp(
        1.0 - exp(-raw_opt * 1.65) + silt_veil * (0.28 + agitation * 0.22) + impact_silt * 0.26,
        0.0,
        1.0
    );
    // Clear back murk inside Face 5's Mirror Window, Face 4's warm lantern cone, glowing Lantern auras, and Deep Bell shell.
    murk *= (1.0 - win_clear * 0.56);
    murk = max(murk - lantern_glow * 0.34 - hearth_pool * 0.28 - sonar_etch * 0.30, 0.0);

    // Subtle stepped risographic ink strata so murky volume reads like overprinted soy-ink plates!
    float dither = (organic_noise(world_pos.xz * 2.8 + vec2(under_y * 1.4)) - 0.5) * 0.24;
    float strata = clamp(floor(murk * 4.0 + 0.5 + dither) / 4.0, 0.0, 1.0);
    murk = clamp(mix(murk, strata, 0.22), 0.0, 1.0);

    // Sobel edge visibility: crisp charcoal in shallows, dissolving cleanly into the unseen in deep murk,
    // and re-etched warmly inside Face-4's lantern cone, passing Lantern fish, or Face-6 sonar!
    float edge_vis = clamp(
        (1.0 - smoothstep(0.16, 0.80, murk)) + sonar_etch * 0.78 + lantern_glow * 0.48 + hearth_pool * 0.42,
        0.0,
        1.0
    );
    return vec3(murk, clamp(silt_veil + impact_silt * 0.5, 0.0, 1.0), edge_vis);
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

        // 2B. Portal Face Visuals on the Water-Skin (2 Current, 3 Ink Rain, 4 Warm Lantern Hearth, 5 Mirror Window)!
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

        // Face 4 (Warm Lantern Hearth): Paper-lantern halo + gentle convective thermal shimmer on the water-skin.
        if (hearth_amt > 0.01) {
            vec2 h_rel = wp - u_portal_hearth.xy;
            float h_dist = length(h_rel);
            float h_ang = atan(h_rel.y, h_rel.x);
            float petal = 0.88 + 0.12 * cos(h_ang * 4.0 + u_time * 0.35);
            float h_rim = exp(-pow((h_dist - 2.35 * petal) / 0.24, 2.0)) * hearth_amt;
            float h_pool = exp(-(h_dist * h_dist) / (2.75 * 2.75)) * hearth_amt;
            float thermal_wave = (0.5 + 0.5 * sin(h_dist * 4.8 - u_time * 2.3 + h_ang * 2.0))
                * exp(-(h_dist * h_dist) / (2.1 * 2.1))
                * hearth_amt;
            veil_alpha = clamp(veil_alpha + h_rim * 0.24 + thermal_wave * 0.08 - h_pool * 0.10, 0.0, 0.72);
            vermilion += (h_rim * 0.40 + h_pool * 0.16 + thermal_wave * 0.14) * (1.0 + res_pulse * 0.45);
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

        // 3B. Soft luminous Lantern fish ember breathing gently up against the water-skin from the murky depths!
        for (int i = 0; i < 4; i++) {
            vec4 lt = u_lantern_lights[i];
            if (lt.w > 0.05) {
                float depth_l = max(-lt.y, 0.25);
                float spread = 0.85 + depth_l * 0.42;
                float d = length(wp - lt.xz);
                if (d < spread * 2.4) {
                    float halo = exp(-(d * d) / (spread * spread)) * exp(-depth_l * 0.28) * lt.w;
                    veil_alpha = clamp(veil_alpha + halo * 0.18, 0.0, 0.72);
                    vermilion += halo * 0.26;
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
                // Face 4: Warm Lantern Hearth (warm vermilion + luminous paper veil)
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

        // 9. Impossible twilight celestial reflection (stars & faint crescent) in deep stillness,
        // inside the Quiet Eye, or through Face 5's Mirror Window — shattering softly across ripples!
        float mystery_res = clamp(u_drifter_b.z, 0.0, 1.0);
        float win_mirror = 0.0;
        if (clarity_amt > 0.01) {
            float c_d = length(wp - u_portal_clarity.xy);
            win_mirror = (1.0 - smoothstep(1.8, 3.2, c_d)) * clarity_amt;
        }
        float mirror_t = clamp(
            smoothstep(0.68, 0.96, calmness) * (0.46 + 0.54 * mystery_res)
                + in_eye * (0.45 + eye_charge * 0.45)
                + win_mirror * 0.65,
            0.0,
            1.0
        );
        vec2 sky_stars = eval_celestial_reflection(wp, flow_warp, mirror_t, wave_energy, mystery_res);
        veil_alpha = clamp(veil_alpha + sky_stars.x * 0.48, 0.0, 0.85);
        vermilion += sky_stars.y * 0.52;

        // 10. Hushed silky stillness halo on the water-skin directly above a passing Deep Drifter.
        if (u_drifter_b.x > 0.05) {
            float dd = length(wp - u_drifter_a.xy);
            float hush = exp(-(dd * dd) / (3.4 * 3.4)) * u_drifter_b.x;
            cobalt += hush * 0.08;
            veil_alpha = clamp(veil_alpha - hush * 0.04, 0.0, 0.85);
        }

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
    float edge_vis = 1.0;

    if (v_face_id > 9.5) {
        // === SCULPTED 3D UNDERWATER CREATURES, FRESH FLORA, STONE RING, RELICS, PELLETS & BUBBLES ===
        float win_d = length(v_world_pos.xz - u_portal_clarity.xy);
        float win_clear = (1.0 - smoothstep(2.0, 3.8, win_d)) * clamp(u_portal_clarity.z, 0.0, 1.0);
        float hearth_in = eval_hearth_lantern_cone(v_world_pos);
        float lantern_glow = eval_lantern_glow(v_world_pos);
        float sonar_etch = eval_sonar_etch(v_world_pos);

        vec3 murk_info = eval_water_murk(
            v_world_pos,
            calmness,
            win_clear,
            hearth_in,
            lantern_glow,
            sonar_etch
        );
        float murk = murk_info.x;
        float silt_veil = murk_info.y;
        edge_vis = murk_info.z;

        float pulse = u_prop_fx.x;
        float variant = u_prop_fx.y;

        bool is_relic_core = v_face_id > 14.5;
        float lum_strength = is_relic_core ? clamp(pulse, 0.0, 1.0) : (v_face_id > 13.5 ? 1.0 : 0.0);
        mask = mix(mix(0.88, 0.04, murk), mix(0.95, 0.62, murk), lum_strength);

        float ndl = dot(N, L);
        float ndl_fill = clamp(dot(N, L_fill) * 0.5 + 0.5, 0.0, 1.0);
        float wrap = clamp((ndl + 0.30) / 1.30, 0.0, 1.0);
        float shade = 1.0 - clamp(wrap * 0.78 + ndl_fill * 0.28, 0.0, 1.0);
        float rim = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 2.1);
        float lit_rim = rim * smoothstep(-0.15, 0.70, ndl);
        // Die shadow glides across fish & flora beneath it!
        float cast_s = sample_shadow(v_light_space_pos, 1.8) * 0.36;
        float shade_s = clamp(shade + cast_s * 0.48, 0.0, 1.0);

        if (v_face_id < 10.5) {
            // MAT_STOCK: Warm ivory fish bellies, koi flanks, sunlit eelgrass tips, bubbles, stone caps.
            cobalt = smoothstep(0.18, 0.92, shade_s) * 0.62 + (1.0 - clamp(N.y * 0.5 + 0.5, 0.0, 1.0)) * 0.08;
            vermilion = lit_rim * 0.26 + pulse * 0.22;
            black = smoothstep(0.74, 1.0, shade_s) * 0.12;
        } else if (v_face_id < 11.5) {
            // MAT_VERMILION: Vivid Koi calico patches, food pellets, lotus petals, cattail spikes, Leviathan stripes.
            vermilion = clamp(0.78 + (1.0 - shade_s) * 0.22 + pulse * 0.18 - variant * 0.08, 0.0, 1.0);
            cobalt = smoothstep(0.36, 0.96, shade_s) * 0.28 + variant * 0.08;
            black = smoothstep(0.72, 1.0, shade_s) * 0.14;
        } else if (v_face_id < 12.5) {
            // MAT_COBALT: Minnows, lily pads, duckweed, eelgrass & hornwort fronds, turtle shell plates.
            cobalt = clamp(0.52 + shade_s * 0.42, 0.0, 0.94);
            vermilion = lit_rim * 0.22 + pulse * 0.32 + variant * 0.08;
            black = smoothstep(0.58, 1.0, shade_s) * 0.22;
        } else if (v_face_id < 13.5) {
            // MAT_CHARCOAL: Crisp eyes, barbels, stems, cattail stalks, river cobbles.
            black = clamp(0.76 + shade_s * 0.22, 0.0, 0.96);
            cobalt = 0.26 + shade_s * 0.18;
            vermilion = lit_rim * 0.10 + pulse * 0.14;
        } else if (v_face_id < 14.5) {
            // MAT_LUMINOUS: Self-luminous Lantern fish bio-ember core, lure orb, and glowing veil tips!
            float ember = 0.80 + 0.20 * sin(u_time * 3.1 + variant * 6.28318);
            cobalt = 0.03 + shade_s * 0.06;
            vermilion = clamp(0.72 * ember + rim * 0.32 + pulse * 0.28, 0.0, 1.0);
            black = 0.0;
            edge_vis = max(edge_vis, 0.45);
        } else {
            // MAT_RELIC_CORE: Dark sleeping obsidian-cobalt gem when dormant, igniting into radiant
            // living vermilion ember when awakened or touched by sonar/hearth/window!
            float ember = 0.84 + 0.16 * sin(u_time * 2.4 + v_world_pos.x * 1.7 + v_world_pos.z * 1.3);
            float dorm_cobalt = 0.56 + shade_s * 0.32;
            float dorm_black = 0.42 + shade_s * 0.30;
            float dorm_verm = lit_rim * 0.22 + variant * 0.34;

            cobalt = mix(dorm_cobalt, 0.03 + shade_s * 0.05, lum_strength);
            black = mix(dorm_black, 0.0, lum_strength);
            vermilion = clamp(mix(dorm_verm, 0.82 * ember + rim * 0.28, lum_strength), 0.0, 1.0);
            edge_vis = max(edge_vis, mix(0.20, 0.55, lum_strength));
        }

        // Sunlit caustic shimmer + Face-4 Warm Lantern Hearth cone + dynamic Lantern fish ember lighting!
        float back_caustic = pond_caustics(v_world_pos.xz + vec2(v_world_pos.y * 0.35), u_time)
            * clamp(N.y, 0.0, 1.0) * (1.0 - murk * 0.78);
        cobalt = max(cobalt - back_caustic * (0.22 + hearth_in * 0.26) - hearth_in * 0.24 - lantern_glow * 0.32, 0.0);
        vermilion = clamp(
            vermilion - back_caustic * 0.06
                + hearth_in * (0.24 * clamp(N.y, 0.0, 1.0) + rim * 0.20)
                + lantern_glow * (0.24 + rim * 0.22),
            0.0,
            1.0
        );
        black = max(black - lantern_glow * 0.18 - hearth_in * 0.12, 0.0);

        // Volumetric risographic murky extinction:
        // Objects sink through parallaxed cobalt silt curtains into velvety Prussian-indigo-plum abyss,
        // while MAT_LUMINOUS & awakened MAT_RELIC_CORE embers resist extinction to glow from the unseen!
        float eff_murk = mix(murk, murk * 0.26, lum_strength);
        float deep_abyss = smoothstep(0.42, 1.0, eff_murk);
        float target_cobalt = mix(0.64, 0.91, deep_abyss);
        float target_black = mix(0.10, 0.44, deep_abyss);
        float target_vermilion = mix(0.05, 0.09, deep_abyss);

        cobalt = mix(cobalt, target_cobalt, eff_murk * 0.94);
        cobalt = clamp(cobalt + silt_veil * mix(0.10, 0.04, lum_strength), 0.0, 0.96);
        vermilion = mix(vermilion, target_vermilion, eff_murk * mix(0.92, 0.25, lum_strength));
        black = mix(black, target_black, eff_murk * 0.90);

        // Face-6 Deep Bell sonar ink-etch: briefly traces hidden silhouettes & pulses right through murky ink!
        if (sonar_etch > 0.02) {
            float sonar_rim = (0.35 + rim * 0.75) * sonar_etch;
            cobalt = max(cobalt - sonar_rim * 0.34, 0.12);
            vermilion = clamp(vermilion + sonar_rim * 0.68, 0.0, 1.0);
            black = max(black - sonar_rim * 0.24, 0.04);
        }
        vermilion = clamp(vermilion + pulse * 0.26 * (1.0 - deep_abyss * 0.45), 0.0, 1.0);
    } else if (v_face_id > 0.5) {
        // === HERO 3D DIE SURFACE (ABOVE THE WATER-SKIN) ===
        mask = 1.0;
        edge_vis = 1.0;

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
        // === SCULPTED PER-FRAGMENT LAKEBED (GRAVEL SHOALS -> TERRACED SHELVES -> MURKY ABYSS) ===
        mask = 0.0;
        vec2 wp = v_world_pos.xz;
        float depth = max(-v_world_pos.y, 0.0);
        // Recompute razor-sharp analytical bed normal per fragment so drop-off cliffs & terraces pop!
        vec3 bed_n = eval_bed_normal(wp, u_basin_info);
        N = bed_n;

        // 0.0 = sunlit gravel shoals (~1.6), 1.0 = deep abyssal trough (~8.2).
        float depth_t = clamp((depth - 1.65) / 6.45, 0.0, 1.0);
        float shallow_t = 1.0 - smoothstep(0.0, 0.36, depth_t);

        float win_d = length(wp - u_portal_clarity.xy);
        float win_clear = (1.0 - smoothstep(1.9, 3.8, win_d)) * clamp(u_portal_clarity.z, 0.0, 1.0);
        float hearth_pool = eval_hearth_lantern_cone(v_world_pos);
        float lantern_glow = eval_lantern_glow(v_world_pos);
        float sonar_etch = eval_sonar_etch(v_world_pos);

        vec3 murk_info = eval_water_murk(
            v_world_pos,
            calmness,
            win_clear,
            hearth_pool,
            lantern_glow,
            sonar_etch
        );
        float murk = murk_info.x;
        float silt_veil = murk_info.y;
        edge_vis = murk_info.z;

        // 1. Directional 3D slope lighting + steep terrace bank strata!
        float slope_ndl = clamp(dot(bed_n, L) * 0.5 + 0.5, 0.0, 1.0);
        float slope_shade = (1.0 - slope_ndl) * 0.44;
        float slope_steep = clamp(1.0 - clamp(bed_n.y, 0.0, 1.0), 0.0, 1.0);

        // Stratified clay/limestone shelf banding & crisp topographic riso contour rings on drop-offs!
        float climate = eval_biome_climate(wp);
        float meadow_t = smoothstep(0.42, 0.68, climate) * (1.0 - smoothstep(0.18, 0.50, depth_t))
            * smoothstep(2.4, 4.2, length(wp));
        float grotto_t = smoothstep(0.24, 0.52, depth_t) * smoothstep(0.54, 0.78, climate);

        float bed_detail = organic_noise(wp * 0.92 + vec2(14.3, 2.7));
        float silt_grain = organic_noise(wp * 2.65 + vec2(3.1, 19.4));
        float moss_patch = smoothstep(0.48, 0.80, organic_noise(wp * 1.35 + vec2(6.2, -9.4))) * meadow_t;
        float contour_line = exp(-pow(abs(fract(depth * 1.45) - 0.5) / 0.052, 2.0));
        float fine_strata = exp(-pow(abs(fract(depth * 4.2 + bed_detail * 0.35) - 0.5) / 0.085, 2.0));
        float bank_hatch = (contour_line * (0.10 + slope_steep * 0.58) + fine_strata * slope_steep * 0.36)
            * (0.68 + calmness * 0.32 + win_clear * 0.45 + hearth_pool * 0.25);

        // Flowing sand-bar ripple texture across sunlit gravel shallows.
        float sand_ripple = sin(wp.x * 2.9 + wp.y * 1.45 + bed_detail * 3.8) * 0.5 + 0.5;
        float sand_band = smoothstep(0.62, 0.92, sand_ripple) * shallow_t * (1.0 - meadow_t * 0.55) * 0.075;

        // Base un-obscured lakebed inks: warm paper shoals -> mossy meadow flats -> terraced cobalt banks -> grotto silt.
        cobalt = mix(0.17, 0.68, pow(depth_t, 0.78))
            + bed_detail * (0.065 * shallow_t + 0.03)
            + sand_band
            + moss_patch * 0.14
            + grotto_t * 0.08
            + slope_shade
            + bank_hatch;
        black = smoothstep(0.32, 0.95, depth_t) * 0.24
            + moss_patch * 0.07
            + grotto_t * 0.09
            + slope_shade * 0.34
            + bank_hatch * 0.28
            + slope_steep * silt_grain * 0.14;

        // 2. Luminous drifting sunlight caustics + Face-4 Warm Lantern Hearth cone illuminating shelves & banks!
        float caust = pond_caustics(wp, u_time);
        float caust_vis = mix(0.24, 0.03, depth_t) * (0.72 + calmness * 0.28)
            + hearth_pool * 0.36
            + win_clear * 0.14;
        cobalt = max(cobalt - caust * caust_vis - hearth_pool * 0.26, 0.04);
        black = max(black - hearth_pool * 0.16, 0.02);
        vermilion += hearth_pool * (0.20 + caust * 0.38 + slope_steep * 0.22);

        // 3. Multi-scale natural river cobbles & gravel bars in sunlit shallows and shelf rims.
        if (shallow_t > 0.06) {
            // Coarse smooth river stones
            vec2 c1 = floor(wp * 0.56);
            vec2 f1 = fract(wp * 0.56) - 0.5;
            vec2 j1 = vec2(hash21(c1), hash21(c1 + vec2(19.1, 7.3))) - 0.5;
            float d1 = length(f1 - j1 * 0.52);
            float r1 = 0.12 + hash21(c1 + vec2(4.7, 31.2)) * 0.13;
            float has1 = step(0.66, hash21(c1 + vec2(9.2, 13.4)));
            float ring1 = exp(-pow((d1 - r1) / 0.036, 2.0)) * has1 * 0.11 * shallow_t;
            float fill1 = smoothstep(r1 + 0.03, r1 - 0.03, d1) * has1 * 0.065 * shallow_t;

            // Fine nested river gravel flecks clustered along shoal edges
            vec2 c2 = floor(wp * 1.48 + vec2(7.1, 3.3));
            vec2 f2 = fract(wp * 1.48 + vec2(7.1, 3.3)) - 0.5;
            vec2 j2 = vec2(hash21(c2 + vec2(2.3, 9.7)), hash21(c2 + vec2(11.4, 5.1))) - 0.5;
            float d2 = length(f2 - j2 * 0.58);
            float r2 = 0.10 + hash21(c2 + vec2(8.1, 17.5)) * 0.09;
            float has2 = step(0.72, hash21(c2 + vec2(5.9, 21.8)));
            float grav = smoothstep(r2 + 0.03, r2 - 0.03, d2) * has2 * 0.06 * shallow_t;

            cobalt += ring1 + fill1 + grav;
            black += ring1 * 0.28 + grav * 0.22;
        }

        // 3B. Subtle glowing mineral / spore-lichen pinpoints nestled along LanternGrotto floors.
        if (grotto_t > 0.05) {
            vec2 gc = floor(wp * 1.35 + vec2(4.2, 11.7));
            vec2 gf = fract(wp * 1.35 + vec2(4.2, 11.7)) - 0.5;
            vec2 gj = vec2(hash21(gc), hash21(gc + vec2(8.3, 14.1))) - 0.5;
            float gd = length(gf - gj * 0.54);
            float g_has = step(0.78, hash21(gc + vec2(3.7, 19.2)));
            float g_twinkle = 0.60 + 0.40 * sin(u_time * 1.7 + hash21(gc) * 6.28);
            float lichen = smoothstep(0.11, 0.025, gd) * g_has * g_twinkle * grotto_t;
            vermilion += lichen * (0.28 + lantern_glow * 0.45 + hearth_pool * 0.35);
            cobalt = max(cobalt - lichen * 0.18, 0.06);
        }

        // 4. Sacred Spiral Basin floor resonance halo around the Sunken Stone Ring!
        float bd = length(wp - u_basin_info.xy);
        float eye_r = max(u_basin_info.z, 0.5);
        if (bd < eye_r * 2.2) {
            float ring_glow = exp(-pow((bd - eye_r * 0.78) / 0.28, 2.0));
            float center_glow = exp(-(bd * bd) / (eye_r * eye_r * 0.45));
            float resonance = 0.14 + eye_charge * 0.68 + awake_pulse * 0.95 + win_clear * 0.35;
            cobalt = max(cobalt - ring_glow * resonance * 0.26, 0.10);
            vermilion += (ring_glow * 0.52 + center_glow * 0.26) * resonance;
        }

        // 5. Cast shadows projected onto the sculpted lakebed (softening through deeper water).
        float floor_shadow = sample_shadow(v_light_space_pos, 2.25 + depth_t * 1.6);
        float shadow_strength = mix(1.0, 0.32, depth_t);
        cobalt += floor_shadow * 0.42 * shadow_strength;
        black += floor_shadow * 0.18 * shadow_strength;
        vermilion += smoothstep(0.08, 0.45, floor_shadow)
            * (1.0 - smoothstep(0.45, 0.90, floor_shadow))
            * 0.075 * shadow_strength;

        // 5B. The Unseen Below: Colossal Deep Drifter shadow gliding slowly across the lakebed!
        float drifter_light_rev = max(max(win_clear, hearth_pool * 0.90), max(sonar_etch, lantern_glow * 0.65));
        vec2 drifter_fx = eval_deep_drifter(wp, drifter_light_rev);
        if (drifter_fx.x > 0.01) {
            float d_sh = drifter_fx.x;
            cobalt = clamp(cobalt + d_sh * 0.48, 0.0, 0.96);
            black = clamp(black + d_sh * 0.34, 0.0, 0.92);
            vermilion = max(vermilion - d_sh * 0.16, 0.0);
        }

        // 6. Luminous Lantern fish ember pools dancing across terraced shelves & silt below!
        if (lantern_glow > 0.01) {
            cobalt = max(cobalt - lantern_glow * 0.38, 0.08);
            black = max(black - lantern_glow * 0.24, 0.02);
            vermilion += lantern_glow * (0.28 + slope_steep * 0.26 + caust * 0.12);
        }

        // 7. Soft underwater caustic echo of active pond ripples projected down onto the bed!
        for (int i = 0; i < 16; i++) {
            if (i >= u_pond_ripple_count) {
                break;
            }
            vec4 pa = u_pond_ripples_a[i];
            vec4 pb = u_pond_ripples_b[i];
            float t = pa.z;
            float max_t = max(pb.x, 0.05);
            if (t >= 0.0 && t < max_t && pb.z > 0.5 && pb.z < 1.5) {
                float dist = length(wp - pa.xy);
                float r_wave = t * pa.w;
                float norm_t = t / max_t;
                float fade = (1.0 - norm_t) * (1.0 - norm_t) * pb.y * 0.35;
                float band = exp(-pow((dist - r_wave) / (0.24 + t * 0.08), 2.0));
                vermilion += band * fade * 0.55;
            }
        }

        // Subtle warm paper specks so sunlit shoals feel authentically risograph-printed.
        float dust_v = organic_noise(wp * 4.4 + vec2(27.2, 11.8))
            * organic_noise(wp * 13.8 + vec2(8.6, 21.4));
        vermilion += smoothstep(0.66, 0.88, dust_v) * (0.07 * shallow_t + 0.02 + meadow_t * 0.04);

        // 8. Volumetric risographic murky extinction across the lakebed!
        // Shallow bars remain bright warm cotton; deep channels & Spiral Basins vanish into rich velvety indigo-plum!
        float deep_abyss = smoothstep(0.38, 1.0, murk);
        float abyss_cobalt = mix(0.64, 0.91, deep_abyss);
        float abyss_black = mix(0.10, 0.44, deep_abyss);
        float abyss_vermilion = mix(0.05, 0.09, deep_abyss);

        cobalt = mix(cobalt, abyss_cobalt, murk * 0.94);
        cobalt = clamp(cobalt + silt_veil * 0.11, 0.0, 0.96);
        vermilion = mix(vermilion, abyss_vermilion, murk * 0.90);
        black = mix(black, abyss_black, murk * 0.90);

        // 8B. Parallaxed suspended micro-motes glinting gently in the water column above the bed!
        vec2 micro_motes = eval_micro_motes(v_world_pos, hearth_pool, lantern_glow);
        cobalt = max(cobalt - micro_motes.x * 0.24, 0.04);
        black = max(black - micro_motes.x * 0.14, 0.01);
        vermilion = clamp(vermilion + micro_motes.y * 0.48, 0.0, 1.0);

        // 8C. Ancient Sunken Relic pip-constellation seal & awakened ley-line thread piercing the murk!
        float seal_extra_vis = max(max(win_clear, hearth_pool * 0.85), max(sonar_etch, lantern_glow * 0.55));
        vec3 relic_seal = eval_relic_seal(wp, seal_extra_vis);
        float seal_luma = clamp(relic_seal.x * 0.52 + relic_seal.y * 0.95 + relic_seal.z * 0.65, 0.0, 1.0);
        if (seal_luma > 0.01) {
            float murk_pierce = mix(1.0, 0.55, deep_abyss);
            cobalt = max(cobalt - seal_luma * 0.48 * murk_pierce, 0.06);
            black = max(black - seal_luma * 0.30 * murk_pierce, 0.01);
            vermilion = clamp(
                vermilion + (relic_seal.x * 0.42 + relic_seal.y * 0.88 + relic_seal.z * 0.60) * murk_pierce,
                0.0,
                1.0
            );
        }

        // 8D. Faint bioluminescent dorsal star-pips across the Deep Drifter when unveiled by light or sonar!
        if (drifter_fx.y > 0.01) {
            cobalt = max(cobalt - drifter_fx.y * 0.52, 0.08);
            black = max(black - drifter_fx.y * 0.32, 0.02);
            vermilion = clamp(vermilion + drifter_fx.y * 0.86, 0.0, 1.0);
        }

        // 9. Face-6 Deep Bell sonar bathymetry etch: briefly prints glowing contours of unseen shelves & abyss!
        if (sonar_etch > 0.02) {
            float ridge_reveal = (0.28 + contour_line * 0.65 + slope_steep * 0.72) * sonar_etch;
            cobalt = max(cobalt - ridge_reveal * 0.42, 0.14);
            vermilion = clamp(vermilion + ridge_reveal * 0.72, 0.0, 1.0);
            black = max(black - ridge_reveal * 0.25, 0.04);
        }
    }

    out_inks = vec4(clamp(cobalt, 0.0, 1.0), clamp(vermilion, 0.0, 1.0), clamp(black, 0.0, 1.0), mask);

    // Depth-dissolved normal/depth buffer: crisp edges in shallows & sonar/lantern light,
    // dissolving cleanly toward neutral flat depth (1.0) so deep outlines vanish into the unseen!
    vec3 raw_vn = normalize(v_view_normal);
    vec3 dissolved_vn = normalize(mix(vec3(0.0, 0.0, 1.0), raw_vn, edge_vis));
    float raw_depth = clamp((v_view_depth - 0.2) / 22.0, 0.0, 1.0);
    float dissolved_depth = mix(1.0, raw_depth, edge_vis);
    out_normal_depth = vec4(dissolved_vn * 0.5 + 0.5, dissolved_depth);
}
