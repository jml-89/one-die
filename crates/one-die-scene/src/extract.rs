//! Interpolates double-buffered snapshots into a [`RenderFrame`].

use glam::{Mat4, Quat, Vec2, Vec3};
use one_die_meshes::{
    MeshKind, POND_BED_HALF_EXTENT, POND_BED_SEGMENTS, WATER_SKIN_HALF_EXTENT, WATER_SKIN_SEGMENTS,
};
use one_die_sim::{
    bed_y, face_of_rite, nearest_basin, CreatureKind, FloraKind, FoodPellet, PondBubble, RelicKind,
    RenderAlpha, SimSnapshot, WaterMote, RAIN_DURATION, TAP_WAVE_SPEED,
};
use one_die_view::DieCamera;

use crate::fields::FieldBaker;
use crate::frame::{
    AnimParams, BasinRenderInfo, DeepDrifterFrame, DiePose, DrawInstance, InkRippleFrame,
    LanternLight, PondRippleFrame, PortalFieldsFrame, RelicSealFrame, RenderFrame, SurfaceDimple,
    TapWaveFrame, MAX_LANTERN_LIGHTS, MAX_SURFACE_DIMPLES, RENDER_MAX_POND_RIPPLES,
    RENDER_MAX_RIPPLES, RENDER_MAX_TAP_WAVES,
};
use crate::transforms::{
    biome_color_variant, bubble_model_matrix, compute_surface_dimple, creature_anim_params,
    creature_mesh_kind, creature_model_matrix, duckweed_model_matrix, env_prop_mesh_kind,
    env_prop_model_matrix, flora_anim_params, flora_mesh_kind, flora_model_matrix,
    interpolate_creature, interpolate_habitat, interpolate_relic, lerp, lerp_angle,
    lily_model_matrix, mote_mesh_kind, mote_model_matrix, pellet_model_matrix, relic_mesh_kind,
    relic_model_matrix,
};

/// Translates double-buffered [`SimSnapshot`]s into interpolated [`RenderFrame`]s.
///
/// The extractor remembers which terrain field samples it has already handed out, so frames
/// must be consumed in order by a single backend.
#[derive(Clone, Debug)]
pub struct SceneExtractor {
    fields: FieldBaker,
}

impl Default for SceneExtractor {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneExtractor {
    /// Creates an extractor that has sent no terrain fields yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            fields: FieldBaker::new(),
        }
    }

    /// Makes the next frame carry both terrain fields whole, for a backend that has lost its
    /// copy (a new renderer, or a restored graphics context).
    pub const fn resend_fields(&mut self) {
        self.fields.reset();
    }

    /// Returns the interpolated world pose of the hero die between `prev` and `curr`.
    #[must_use]
    pub fn interpolated_die_pose(
        prev: &SimSnapshot,
        curr: &SimSnapshot,
        alpha: RenderAlpha,
    ) -> DiePose {
        let a = alpha.value();
        DiePose {
            position: prev.die.position.lerp(curr.die.position, a),
            orientation: prev.die.orientation.slerp(curr.die.orientation, a),
        }
    }

    /// Extracts a complete backend-agnostic [`RenderFrame`] by interpolating `prev` -> `curr`
    /// with `alpha` and evaluating camera/shadow transforms and culled draw lists.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "interpolates all domain entities and populates shadow + underwater render lists in one pass"
    )]
    pub fn extract(
        &mut self,
        prev: &SimSnapshot,
        curr: &SimSnapshot,
        alpha: RenderAlpha,
        camera: &DieCamera,
        aspect: f32,
        presentation_time_sec: f64,
    ) -> RenderFrame {
        let a = alpha.value();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "interpolated sim time narrows to f32 once at the shader boundary"
        )]
        let sim_time_sec =
            (prev.sim_time_sec + (curr.sim_time_sec - prev.sim_time_sec) * f64::from(a)) as f32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "presentation time wraps modulo 10,000s before narrowing to f32 for crisp 7.5Hz boil precision"
        )]
        let pres_time_f32 = (presentation_time_sec.rem_euclid(10_000.0)) as f32;

        let die_pose = Self::interpolated_die_pose(prev, curr, alpha);
        let die_model = Mat4::from_rotation_translation(die_pose.orientation, die_pose.position);
        let settle_pulse = lerp(prev.die.settle_pulse, curr.die.settle_pulse, a);
        let impact_jolt = lerp(prev.die.impact_jolt, curr.die.impact_jolt, a);

        let calmness = lerp(prev.pond.calmness, curr.pond.calmness, a);
        let basin_eye_charge = lerp(prev.pond.basin_eye_charge, curr.pond.basin_eye_charge, a);
        let basin_awakening_pulse = lerp(
            prev.pond.basin_awakening_pulse,
            curr.pond.basin_awakening_pulse,
            a,
        );
        let current_strength = lerp(prev.pond.current_strength, curr.pond.current_strength, a);
        let hearth_glow = lerp(prev.pond.hearth_glow, curr.pond.hearth_glow, a);
        let clarity_window = lerp(prev.pond.clarity_window, curr.pond.clarity_window, a);
        let resonance_pulse = lerp(prev.pond.resonance_pulse, curr.pond.resonance_pulse, a);
        let rain_timer = lerp(prev.pond.rain_timer, curr.pond.rain_timer, a);

        let focus_xz = Vec2::new(camera.focus.x, camera.focus.z);
        let view = camera.view_matrix();
        let proj = camera.projection_matrix(aspect);
        let view_proj = proj * view;
        let camera_pos = camera.eye_position();

        let light_dir = Vec3::new(-0.56, 1.0, 0.42).normalize();
        let light_center = Vec3::new(camera.focus.x, -1.6, camera.focus.z);
        let light_pos = light_center + light_dir * 13.0;
        let light_view = Mat4::look_at_rh(light_pos, light_center, Vec3::Y);
        let light_proj = Mat4::orthographic_rh_gl(-9.5, 9.5, -9.5, 9.5, 1.0, 30.0);
        let light_vp = light_proj * light_view;

        // Snap displaced grids to their exact vertex step so terrain & swells never swim.
        let bed_step = (POND_BED_HALF_EXTENT * 2.0) / POND_BED_SEGMENTS as f32;
        let bed_snap_x = (camera.focus.x / bed_step).floor() * bed_step;
        let bed_snap_z = (camera.focus.z / bed_step).floor() * bed_step;
        let pond_bed_model = Mat4::from_translation(Vec3::new(bed_snap_x, 0.0, bed_snap_z));

        let skin_step = (WATER_SKIN_HALF_EXTENT * 2.0) / WATER_SKIN_SEGMENTS as f32;
        let skin_snap_x = (camera.focus.x / skin_step).floor() * skin_step;
        let skin_snap_z = (camera.focus.z / skin_step).floor() * skin_step;
        let water_skin_model = Mat4::from_translation(Vec3::new(skin_snap_x, 0.0, skin_snap_z));

        // Sample the terrain under both grids; the backend displaces them from these samples.
        let bed_field = self
            .fields
            .bake_bed(Vec2::new(camera.focus.x, camera.focus.z));
        let skin_field =
            self.fields
                .bake_skin(Vec2::new(skin_snap_x, skin_snap_z), sim_time_sec, calmness);

        let basin = curr.pond.active_basin;
        let basin_floor_y = bed_y(basin.center);
        let stone_ring_scale = basin.eye_radius * 0.78;
        let stone_ring_model = Mat4::from_scale_rotation_translation(
            Vec3::new(stone_ring_scale, 1.05, stone_ring_scale),
            Quat::from_rotation_y((basin.cell.0 as f32 * 1.7 + basin.cell.1 as f32 * 2.9).sin()),
            Vec3::new(basin.center.x, basin_floor_y, basin.center.y),
        );
        let basin_near = basin.center.distance_squared(focus_xz) < 320.0;

        let mut shadow_casters = Vec::with_capacity(80);
        let mut underwater_draws = Vec::with_capacity(140);
        let mut mote_draws = Vec::with_capacity(96);

        // Hero die casts shadow in Pass 1 (drawn separately in Pass 2E above the water-skin).
        shadow_casters.push(DrawInstance {
            mesh: MeshKind::Die,
            model: die_model,
            anim: AnimParams::RIGID,
            prop_fx: [0.0, 0.0],
        });

        if basin_near {
            let ring_pulse = (basin_eye_charge * 0.65 + basin_awakening_pulse).min(1.0);
            let ring_inst = DrawInstance {
                mesh: MeshKind::StoneRing,
                model: stone_ring_model,
                anim: AnimParams::RIGID,
                prop_fx: [ring_pulse, 0.25],
            };
            shadow_casters.push(ring_inst);
            underwater_draws.push(ring_inst);
        }

        // Grounded miniature-biome landmarks (river boulders, driftwood arches, stepped stones, grotto arches).
        for (idx, p_curr) in curr.pond.env_props.iter().enumerate() {
            let p_pulse = prev
                .pond
                .env_props
                .get(idx)
                .filter(|p_prev| p_prev.pos_xz == p_curr.pos_xz)
                .map_or(p_curr.pulse, |p_prev| lerp(p_prev.pulse, p_curr.pulse, a));
            let dist_sq = p_curr.pos_xz.distance_squared(focus_xz);
            if dist_sq > 280.0 {
                continue;
            }
            let prop_inst = DrawInstance {
                mesh: env_prop_mesh_kind(p_curr.kind),
                model: env_prop_model_matrix(p_curr),
                anim: AnimParams::RIGID,
                prop_fx: [p_pulse, biome_color_variant(p_curr.biome)],
            };
            if dist_sq <= 132.0 {
                shadow_casters.push(prop_inst);
            }
            underwater_draws.push(prop_inst);
        }

        // Ancient Sunken Relics (Obelisk, Gate, TideDial) + nearest lakebed pip-constellation seal.
        let mut relic_light_candidates: Vec<(f32, LanternLight)> = Vec::new();
        let mut best_seal: Option<(f32, RelicSealFrame)> = None;
        for r_curr in &curr.pond.relics {
            let r = prev
                .pond
                .relics
                .iter()
                .find(|r_prev| r_prev.id == r_curr.id)
                .map_or(*r_curr, |r_prev| interpolate_relic(r_prev, r_curr, a));
            let dist_sq = r.pos_xz.distance_squared(focus_xz);
            if dist_sq > 300.0 {
                continue;
            }

            let core_glow = r.awake_glow.max(r.pulse * 0.92).clamp(0.0, 1.0);
            let relic_inst = DrawInstance {
                mesh: relic_mesh_kind(r.kind),
                model: relic_model_matrix(&r, sim_time_sec),
                anim: AnimParams::RIGID,
                prop_fx: [core_glow, r.stillness_charge.max(r.reveal * 0.45)],
            };
            if dist_sq <= 156.0 {
                shadow_casters.push(relic_inst);
            }
            underwater_draws.push(relic_inst);

            if core_glow > 0.14 && dist_sq <= 225.0 {
                let floor_y = bed_y(r.pos_xz);
                let breath = 0.88 + 0.12 * (sim_time_sec * 1.65 + r.yaw * 2.1).sin();
                let intensity = (core_glow * 0.96 * breath).clamp(0.0, 1.15);
                let light_y = match r.kind {
                    RelicKind::SunkenObelisk => floor_y + 1.35 * r.scale,
                    RelicKind::SunkenGate | RelicKind::TideDial => floor_y + 0.80 * r.scale,
                };
                relic_light_candidates.push((
                    dist_sq,
                    LanternLight {
                        pos: Vec3::new(r.pos_xz.x, light_y.min(-0.38), r.pos_xz.y),
                        intensity,
                    },
                ));
            }

            if dist_sq <= 210.0 {
                // Favor nearby relics that are actively revealed or awakened for the primary lakebed seal.
                let score = dist_sq - (r.reveal * 18.0 + r.awake_glow * 14.0);
                if best_seal.is_none_or(|(best_s, _)| score < best_s) {
                    let target_basin = nearest_basin(r.pos_xz);
                    best_seal = Some((
                        score,
                        RelicSealFrame {
                            pos_xz: r.pos_xz,
                            ley_target_xz: target_basin.center,
                            attuned_face: face_of_rite(r.attuned_rite),
                            awake_glow: r.awake_glow,
                            reveal: r.reveal,
                            pulse: r.pulse,
                        },
                    ));
                }
            }
        }
        let relic_seal = best_seal.map_or_else(RelicSealFrame::default, |(_, s)| s);

        // Habitats (stratified miniature-biome flora, floating lotus pads, and duckweed drifts).
        let mut spore_light_candidates: Vec<(f32, LanternLight)> = Vec::new();
        for (idx, h_curr) in curr.pond.habitats.iter().enumerate() {
            let h_interp = prev
                .pond
                .habitats
                .get(idx)
                .filter(|h_prev| h_prev.pos_xz == h_curr.pos_xz)
                .map_or(*h_curr, |h_prev| interpolate_habitat(h_prev, h_curr, a));

            let dist_sq = h_interp.pos_xz.distance_squared(focus_xz);
            if dist_sq > 280.0 {
                continue;
            }
            let in_shadow = dist_sq <= 132.0;
            let hab_glow = h_interp.pulse.max((h_interp.bloom - 0.30).max(0.0) * 0.55);
            let variant = biome_color_variant(h_interp.biome);

            let flora_inst = DrawInstance {
                mesh: flora_mesh_kind(h_interp.flora),
                model: flora_model_matrix(&h_interp),
                anim: flora_anim_params(&h_interp, sim_time_sec),
                prop_fx: [hab_glow, variant],
            };
            if in_shadow {
                shadow_casters.push(flora_inst);
            }
            underwater_draws.push(flora_inst);

            if h_interp.flora == FloraKind::SporePod && dist_sq <= 160.0 {
                let floor_y = bed_y(h_interp.pos_xz);
                let breath = 0.84
                    + 0.16 * (sim_time_sec * 1.9 + h_interp.yaw * 2.7 + h_interp.pos_xz.x).sin();
                let intensity =
                    ((0.38 + hab_glow * 0.36) * breath * h_interp.rise).clamp(0.0, 0.72);
                if intensity > 0.05 {
                    spore_light_candidates.push((
                        dist_sq,
                        LanternLight {
                            pos: Vec3::new(
                                h_interp.pos_xz.x,
                                (floor_y + 1.25 * h_interp.scale).min(-0.45),
                                h_interp.pos_xz.y,
                            ),
                            intensity,
                        },
                    ));
                }
            }

            if h_interp.has_lily_pad {
                let lily_inst = DrawInstance {
                    mesh: MeshKind::LilyPad,
                    model: lily_model_matrix(&h_interp, sim_time_sec),
                    anim: AnimParams::RIGID,
                    prop_fx: [hab_glow, variant],
                };
                if in_shadow {
                    shadow_casters.push(lily_inst);
                }
                underwater_draws.push(lily_inst);
            }

            if h_interp.has_duckweed {
                let duck_inst = DrawInstance {
                    mesh: MeshKind::Duckweed,
                    model: duckweed_model_matrix(&h_interp, sim_time_sec),
                    anim: AnimParams::RIGID,
                    prop_fx: [hab_glow * 0.75, 0.15],
                };
                if in_shadow {
                    shadow_casters.push(duck_inst);
                }
                underwater_draws.push(duck_inst);
            }
        }

        // Interpolated creatures + near-surface meniscus dimple & luminous lantern light candidates.
        let mut dimple_candidates: Vec<(f32, SurfaceDimple)> = Vec::new();
        let mut lantern_candidates: Vec<(f32, LanternLight)> = Vec::new();
        for c_curr in &curr.pond.creatures {
            let c = prev
                .pond
                .creatures
                .iter()
                .find(|c_prev| c_prev.id == c_curr.id)
                .map_or(*c_curr, |c_prev| interpolate_creature(c_prev, c_curr, a));

            let cxz = Vec2::new(c.pos.x, c.pos.z);
            let dist_sq = cxz.distance_squared(focus_xz);

            if dist_sq <= 144.0 {
                if let Some(dimple) = compute_surface_dimple(&c, calmness, clarity_window) {
                    dimple_candidates.push((dimple.strength, dimple));
                }
            }

            if c.kind == CreatureKind::Lantern && dist_sq <= 260.0 {
                let breath = 0.86
                    + 0.14 * (sim_time_sec * 2.2 + c.color_variant * std::f32::consts::TAU).sin();
                let intensity = ((0.82 + c.pulse * 0.45) * breath * c.emerge).clamp(0.0, 1.35);
                if intensity > 0.05 {
                    let fwd = Vec3::new(c.heading.cos(), 0.0, -c.heading.sin());
                    let lure_pos = c.pos + fwd * (0.28 * c.base_scale) + Vec3::new(0.0, 0.04, 0.0);
                    lantern_candidates.push((
                        dist_sq,
                        LanternLight {
                            pos: lure_pos,
                            intensity,
                        },
                    ));
                }
            }

            if dist_sq > 260.0 {
                continue;
            }
            let inst = DrawInstance {
                mesh: creature_mesh_kind(c.kind),
                model: creature_model_matrix(&c),
                anim: creature_anim_params(&c),
                prop_fx: [c.pulse, c.color_variant],
            };
            if dist_sq <= 130.0 {
                shadow_casters.push(inst);
            }
            underwater_draws.push(inst);
        }

        dimple_candidates.sort_by(|lhs, rhs| rhs.0.total_cmp(&lhs.0));
        let mut surface_dimples = [SurfaceDimple::default(); MAX_SURFACE_DIMPLES];
        for (slot, (_, item)) in dimple_candidates
            .into_iter()
            .take(MAX_SURFACE_DIMPLES)
            .enumerate()
        {
            surface_dimples[slot] = item;
        }

        // Prioritize luminous Lantern fish first, then awakened Sunken Relics, then SporePod groves.
        lantern_candidates.sort_by(|lhs, rhs| lhs.0.total_cmp(&rhs.0));
        relic_light_candidates.sort_by(|lhs, rhs| lhs.0.total_cmp(&rhs.0));
        spore_light_candidates.sort_by(|lhs, rhs| lhs.0.total_cmp(&rhs.0));
        let mut lantern_lights = [LanternLight::default(); MAX_LANTERN_LIGHTS];
        let mut light_slot = 0usize;
        for (_, item) in lantern_candidates.into_iter().take(MAX_LANTERN_LIGHTS) {
            lantern_lights[light_slot] = item;
            light_slot += 1;
        }
        if light_slot < MAX_LANTERN_LIGHTS {
            for (_, item) in relic_light_candidates
                .into_iter()
                .take(MAX_LANTERN_LIGHTS - light_slot)
            {
                lantern_lights[light_slot] = item;
                light_slot += 1;
            }
        }
        if light_slot < MAX_LANTERN_LIGHTS {
            for (_, item) in spore_light_candidates
                .into_iter()
                .take(MAX_LANTERN_LIGHTS - light_slot)
            {
                lantern_lights[light_slot] = item;
                light_slot += 1;
            }
        }

        // Floating vermilion food pellets.
        for (i, p_curr) in curr.pond.pellets.iter().enumerate() {
            if !p_curr.active {
                continue;
            }
            let p_prev = &prev.pond.pellets[i];
            let p = if p_prev.active && p_curr.age >= p_prev.age {
                FoodPellet {
                    pos: p_prev.pos.lerp(p_curr.pos, a),
                    age: lerp(p_prev.age, p_curr.age, a),
                    pulse: lerp(p_prev.pulse, p_curr.pulse, a),
                    ..*p_curr
                }
            } else {
                *p_curr
            };

            let pxz = Vec2::new(p.pos.x, p.pos.z);
            let dist_sq = pxz.distance_squared(focus_xz);
            if dist_sq > 225.0 {
                continue;
            }
            let inst = DrawInstance {
                mesh: MeshKind::Pellet,
                model: pellet_model_matrix(&p, sim_time_sec),
                anim: AnimParams::RIGID,
                prop_fx: [p.pulse, 0.0],
            };
            if dist_sq <= 100.0 {
                shadow_casters.push(inst);
            }
            underwater_draws.push(inst);
        }

        // Rising air bubbles (do not cast shadows).
        for (i, b_curr) in curr.pond.bubbles.iter().enumerate() {
            if !b_curr.active {
                continue;
            }
            let b_prev = &prev.pond.bubbles[i];
            let b = if b_prev.active && b_curr.age >= b_prev.age {
                PondBubble {
                    pos: b_prev.pos.lerp(b_curr.pos, a),
                    age: lerp(b_prev.age, b_curr.age, a),
                    glass_cling: lerp(b_prev.glass_cling, b_curr.glass_cling, a),
                    ..*b_curr
                }
            } else {
                *b_curr
            };

            let bxz = Vec2::new(b.pos.x, b.pos.z);
            if bxz.distance_squared(focus_xz) > 180.0 {
                continue;
            }
            underwater_draws.push(DrawInstance {
                mesh: MeshKind::Bubble,
                model: bubble_model_matrix(&b, sim_time_sec),
                anim: AnimParams::RIGID,
                prop_fx: [0.1, 0.0],
            });
        }

        // Suspended 3D underwater motes (drawn borderless in Pass 2D.5 without Sobel outline weight).
        for (i, m_curr) in curr.pond.motes.iter().enumerate() {
            if !m_curr.active {
                continue;
            }
            let m_prev = &prev.pond.motes[i];
            let m = if m_prev.active && m_curr.age >= m_prev.age {
                WaterMote {
                    pos: m_prev.pos.lerp(m_curr.pos, a),
                    age: lerp(m_prev.age, m_curr.age, a),
                    pulse: lerp(m_prev.pulse, m_curr.pulse, a),
                    ..*m_curr
                }
            } else {
                *m_curr
            };

            let mxz = Vec2::new(m.pos.x, m.pos.z);
            let dist_sq = mxz.distance_squared(focus_xz);
            if dist_sq > 125.0 {
                continue;
            }
            if let Some(model) = mote_model_matrix(&m, dist_sq, sim_time_sec) {
                mote_draws.push(DrawInstance {
                    mesh: mote_mesh_kind(m.kind),
                    model,
                    anim: AnimParams::RIGID,
                    prop_fx: [m.pulse, m.drift_seed],
                });
            }
        }

        // Surface ink ripples.
        let mut ripples = [InkRippleFrame::default(); RENDER_MAX_RIPPLES];
        for i in 0..RENDER_MAX_RIPPLES {
            let r_curr = curr.surface.ripples[i];
            let r_prev = prev.surface.ripples[i];
            let age = if r_curr.active {
                if r_prev.active && r_curr.age >= r_prev.age {
                    lerp(r_prev.age, r_curr.age, a)
                } else {
                    r_curr.age
                }
            } else {
                -1.0
            };
            ripples[i] = InkRippleFrame {
                pos_xz: r_curr.pos_xz,
                age,
                strength: r_curr.strength,
            };
        }

        // Expanding water-skin tap waves.
        let mut tap_waves = [TapWaveFrame::default(); RENDER_MAX_TAP_WAVES];
        for i in 0..RENDER_MAX_TAP_WAVES {
            let w_curr = curr.surface.tap_waves[i];
            let w_prev = prev.surface.tap_waves[i];
            let age = if w_curr.active {
                if w_prev.active && w_curr.age >= w_prev.age {
                    lerp(w_prev.age, w_curr.age, a)
                } else {
                    w_curr.age
                }
            } else {
                -1.0
            };
            tap_waves[i] = TapWaveFrame {
                origin_xz: w_curr.origin_xz,
                age,
                strength: w_curr.strength,
            };
        }

        // Underwater/under-surface pond ripples.
        let mut pond_ripples = Vec::with_capacity(RENDER_MAX_POND_RIPPLES);
        for i in 0..RENDER_MAX_POND_RIPPLES {
            let r_curr = curr.pond.pond_ripples[i];
            if !r_curr.active {
                continue;
            }
            let r_prev = prev.pond.pond_ripples[i];
            let age = if r_prev.active && r_curr.age >= r_prev.age {
                lerp(r_prev.age, r_curr.age, a)
            } else {
                r_curr.age
            };
            pond_ripples.push(PondRippleFrame {
                origin_xz: r_curr.origin_xz,
                age,
                speed: r_curr.speed,
                max_age: r_curr.max_age,
                strength: r_curr.strength,
                kind: r_curr.kind,
            });
        }

        let portal = PortalFieldsFrame {
            clarity: [
                curr.pond.clarity_center_xz.x,
                curr.pond.clarity_center_xz.y,
                clarity_window,
                resonance_pulse,
            ],
            hearth: [
                curr.pond.hearth_center_xz.x,
                curr.pond.hearth_center_xz.y,
                hearth_glow,
                (rain_timer / RAIN_DURATION).clamp(0.0, 1.0),
            ],
            current: [
                curr.pond.current_center_xz.x,
                curr.pond.current_center_xz.y,
                curr.pond.current_dir.x * current_strength,
                curr.pond.current_dir.y * current_strength,
            ],
        };

        let drifter = if curr.pond.drifter.active {
            let d_curr = curr.pond.drifter;
            let d_prev = prev.pond.drifter;
            if d_prev.active && d_curr.age >= d_prev.age {
                DeepDrifterFrame {
                    pos_xz: d_prev.pos_xz.lerp(d_curr.pos_xz, a),
                    heading: lerp_angle(d_prev.heading, d_curr.heading, a),
                    phase: lerp(d_prev.phase, d_curr.phase, a),
                    presence: lerp(d_prev.presence, d_curr.presence, a),
                    reveal: lerp(d_prev.reveal, d_curr.reveal, a),
                }
            } else {
                DeepDrifterFrame {
                    pos_xz: d_curr.pos_xz,
                    heading: d_curr.heading,
                    phase: d_curr.phase,
                    presence: d_curr.presence,
                    reveal: d_curr.reveal,
                }
            }
        } else {
            DeepDrifterFrame::default()
        };
        let mystery_resonance = lerp(prev.pond.mystery_resonance, curr.pond.mystery_resonance, a);

        RenderFrame {
            sim_time_sec,
            presentation_time_sec: pres_time_f32,
            view,
            view_proj,
            light_vp,
            light_dir,
            camera_pos,
            die_pos: die_pose.position,
            die_model,
            settle_pulse,
            settle_face: curr.portal.last_rite.map_or(0, face_of_rite),
            impact_jolt,
            calmness,
            basin_eye_charge,
            basin_awakening_pulse,
            mystery_resonance,
            awakened_relic_count: curr.pond.awakened_relic_count,
            basin: BasinRenderInfo {
                center_xz: basin.center,
                eye_radius: basin.eye_radius,
                spin: basin.spin,
            },
            portal,
            relic_seal,
            drifter,
            surface_dimples,
            lantern_lights,
            ripples,
            tap_waves,
            pond_ripples,
            tap_wave_speed: TAP_WAVE_SPEED,
            pond_bed_model,
            water_skin_model,
            bed_field,
            skin_field,
            shadow_casters,
            underwater_draws,
            mote_draws,
        }
    }
}
