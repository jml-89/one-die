//! Backend-agnostic [`RenderFrame`] DTO and interpolating [`SceneExtractor`] (Sim -> Render ACL).
//!
//! Translates double-buffered [`SimSnapshot`]s and [`RenderAlpha`] into interpolated GPU-ready
//! draw lists, camera/light matrices, animation parameters, and packed portal/water descriptors
//! so rendering adapters (like `one-die-render-webgl`) never depend on `one-die-sim`.

use glam::{Mat4, Quat, Vec2, Vec3};
use one_die_sim::{
    bed_gradient, bed_y, nearest_basin, BiomeKind, CreatureKind, CreatureMood, CreatureSnapshot,
    EnvProp, EnvPropKind, FloraKind, FoodPellet, HabitatSnapshot, MoteKind, PondBubble, RelicKind,
    RenderAlpha, SimSnapshot, SunkenRelic, WaterMote, LILY_PAD_Y, MAX_POND_RIPPLES, MAX_RIPPLES,
    MAX_TABLE_WAVES, RAIN_DURATION,
};

use crate::camera::DieCamera;

/// Maximum number of near-surface creatures contributing meniscus dimples to the water-skin shader.
pub const MAX_SURFACE_DIMPLES: usize = 8;
/// Maximum number of luminous Lantern fish casting warm underwater light pools through murky depth.
pub const MAX_LANTERN_LIGHTS: usize = 4;

/// Re-exported simulation buffer capacities so renderer crates never depend on `one-die-sim`.
pub const RENDER_MAX_RIPPLES: usize = MAX_RIPPLES;
pub const RENDER_MAX_TABLE_WAVES: usize = MAX_TABLE_WAVES;
pub const RENDER_MAX_POND_RIPPLES: usize = MAX_POND_RIPPLES;

/// Half-extent and subdivision density of the scrolling 3D bathymetry pond floor mesh.
pub const POND_BED_HALF_EXTENT: f32 = 24.0;
pub const POND_BED_SEGMENTS: usize = 96;
/// Half-extent and subdivision density of the scrolling living water-skin mesh.
pub const WATER_SKIN_HALF_EXTENT: f32 = 18.0;
pub const WATER_SKIN_SEGMENTS: usize = 40;

/// Procedural mesh asset identifier understood by rendering backends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshKind {
    Die,
    PondBed,
    WaterSkin,
    StoneRing,
    Koi,
    Minnow,
    Turtle,
    Leviathan,
    Lantern,
    LilyPad,
    Kelp,
    Eelgrass,
    Hornwort,
    Cattail,
    WaterFern,
    RiverFan,
    SporePod,
    Duckweed,
    RiverBoulders,
    SunkenDriftwood,
    SteppedStones,
    GrottoArch,
    SunkenObelisk,
    SunkenGate,
    TideDial,
    Pellet,
    Bubble,
    MoteSpeck,
    MotePetal,
    MoteSpore,
}

/// Vertex-shader procedural deformation mode (replaces raw magic floats in domain types).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimKind {
    Rigid,
    Fish,
    Turtle,
    Kelp,
    PondBed,
    WaterSkin,
}

impl AnimKind {
    /// Encodes the deformation mode into the `u_anim_params.w` shader convention.
    #[must_use]
    pub const fn shader_mode(self) -> f32 {
        match self {
            Self::Rigid => 0.0,
            Self::Fish => 1.0,
            Self::Turtle => 2.0,
            Self::Kelp => 3.0,
            Self::PondBed => 4.0,
            Self::WaterSkin => 5.0,
        }
    }
}

/// Procedural vertex animation parameters attached to a draw call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimParams {
    pub phase: f32,
    pub amp: f32,
    pub freq: f32,
    pub kind: AnimKind,
}

impl AnimParams {
    pub const RIGID: Self = Self {
        phase: 0.0,
        amp: 0.0,
        freq: 0.0,
        kind: AnimKind::Rigid,
    };

    #[must_use]
    pub const fn mode_only(kind: AnimKind) -> Self {
        Self {
            phase: 0.0,
            amp: 0.0,
            freq: 0.0,
            kind,
        }
    }

    /// Packs `[phase, amp, freq, mode]` for GPU shader uniform upload.
    #[must_use]
    pub const fn to_shader_vec4(self) -> [f32; 4] {
        [self.phase, self.amp, self.freq, self.kind.shader_mode()]
    }
}

/// Single renderable mesh instance extracted from interpolated simulation state.
#[derive(Clone, Copy, Debug)]
pub struct DrawInstance {
    pub mesh: MeshKind,
    pub model: Mat4,
    pub anim: AnimParams,
    /// Per-instance shader accent `[glow_pulse, color_variant]`.
    pub prop_fx: [f32; 2],
}

/// Nearest Spiral Basin parameters required by the bathymetry and water-skin shaders.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BasinRenderInfo {
    pub center_xz: Vec2,
    pub eye_radius: f32,
    pub spin: f32,
}

/// Packed portal transmission uniforms for the scene shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalFieldsFrame {
    /// `[clarity_x, clarity_z, clarity_window, resonance_pulse]`
    pub clarity: [f32; 4],
    /// `[hearth_x, hearth_z, hearth_glow, rain_norm]`
    pub hearth: [f32; 4],
    /// `[current_x, current_z, dir_x * strength, dir_z * strength]`
    pub current: [f32; 4],
}

/// Nearest Sunken Relic's etched lakebed pip-constellation seal and ley-line beacon parameters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RelicSealFrame {
    pub pos_xz: Vec2,
    /// Target Spiral Basin center toward which an awakened relic projects its faint ley-thread.
    pub ley_target_xz: Vec2,
    /// Attuned die face (`1..=6`), or `0` when no relic is within seal visibility range.
    pub attuned_face: u8,
    pub awake_glow: f32,
    pub reveal: f32,
    pub pulse: f32,
}

/// Interpolated unseen abyssal Deep Drifter parameters projected onto the lakebed and water-skin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeepDrifterFrame {
    pub pos_xz: Vec2,
    pub heading: f32,
    pub phase: f32,
    pub presence: f32,
    pub reveal: f32,
}

/// Meniscus bulge produced by a near-surface creature brushing beneath the water-skin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfaceDimple {
    pub pos_xz: Vec2,
    pub strength: f32,
    pub radius: f32,
}

impl SurfaceDimple {
    #[must_use]
    pub const fn to_shader_vec4(self) -> [f32; 4] {
        [self.pos_xz.x, self.pos_xz.y, self.strength, self.radius]
    }
}

/// Dynamic underwater light pool emitted by a luminous Lantern fish gliding through murky water.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LanternLight {
    pub pos: Vec3,
    pub intensity: f32,
}

impl LanternLight {
    #[must_use]
    pub const fn to_shader_vec4(self) -> [f32; 4] {
        [self.pos.x, self.pos.y, self.pos.z, self.intensity]
    }
}

/// Surface impact ink ripple descriptor (`age < 0.0` marks an inactive slot).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InkRippleFrame {
    pub pos_xz: Vec2,
    pub age: f32,
    pub strength: f32,
}

/// Expanding water-skin tap wave descriptor (`age < 0.0` marks an inactive slot).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TableWaveFrame {
    pub origin_xz: Vec2,
    pub age: f32,
    pub strength: f32,
}

/// Active underwater/under-surface pond ripple ring descriptor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PondRippleFrame {
    pub origin_xz: Vec2,
    pub age: f32,
    pub speed: f32,
    pub max_age: f32,
    pub strength: f32,
    pub kind: u8,
}

/// Complete, backend-agnostic frame snapshot consumed by a rendering adapter.
#[derive(Clone, Debug)]
pub struct RenderFrame {
    /// Interpolated canonical simulation clock (phase-locked to `DiePhysics` water-skin swells).
    pub sim_time_sec: f32,
    /// Wall-derived presentation clock (drives the ~7.5 fps risograph paper boil independently).
    pub presentation_time_sec: f32,
    pub view: Mat4,
    pub view_proj: Mat4,
    pub light_vp: Mat4,
    pub light_dir: Vec3,
    pub camera_pos: Vec3,
    pub die_pos: Vec3,
    pub die_model: Mat4,
    pub settle_pulse: f32,
    pub settle_face: u8,
    pub impact_jolt: f32,
    pub calmness: f32,
    pub basin_eye_charge: f32,
    pub basin_awakening_pulse: f32,
    pub mystery_resonance: f32,
    pub awakened_relic_count: u8,
    pub basin: BasinRenderInfo,
    pub portal: PortalFieldsFrame,
    pub relic_seal: RelicSealFrame,
    pub drifter: DeepDrifterFrame,
    pub surface_dimples: [SurfaceDimple; MAX_SURFACE_DIMPLES],
    pub lantern_lights: [LanternLight; MAX_LANTERN_LIGHTS],
    pub ripples: [InkRippleFrame; RENDER_MAX_RIPPLES],
    pub table_waves: [TableWaveFrame; RENDER_MAX_TABLE_WAVES],
    pub pond_ripples: Vec<PondRippleFrame>,
    pub pond_bed_model: Mat4,
    pub water_skin_model: Mat4,
    /// Instances drawn into Pass 1 (shadow map), including the hero die and nearby underwater life.
    pub shadow_casters: Vec<DrawInstance>,
    /// Instances drawn into Pass 2 beneath the water-skin (stone ring, landmarks, relics, flora, creatures, pellets, bubbles).
    pub underwater_draws: Vec<DrawInstance>,
    /// Suspended 3D water motes drawn into Pass 2D.5 (ink-only, depth-tested without heavy Sobel outlines).
    pub mote_draws: Vec<DrawInstance>,
}

/// Interpolated pose of the hero die for camera framing and tap raycasting.
#[derive(Clone, Copy, Debug)]
pub struct DiePose {
    pub position: Vec3,
    pub orientation: Quat,
}

/// Translates double-buffered [`SimSnapshot`]s into interpolated [`RenderFrame`]s.
#[derive(Clone, Debug, Default)]
pub struct SceneExtractor;

impl SceneExtractor {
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

        let calmness = lerp(prev.world.calmness, curr.world.calmness, a);
        let basin_eye_charge = lerp(prev.world.basin_eye_charge, curr.world.basin_eye_charge, a);
        let basin_awakening_pulse = lerp(
            prev.world.basin_awakening_pulse,
            curr.world.basin_awakening_pulse,
            a,
        );
        let current_strength = lerp(prev.world.current_strength, curr.world.current_strength, a);
        let hearth_glow = lerp(prev.world.hearth_glow, curr.world.hearth_glow, a);
        let clarity_window = lerp(prev.world.clarity_window, curr.world.clarity_window, a);
        let resonance_pulse = lerp(prev.world.resonance_pulse, curr.world.resonance_pulse, a);
        let rain_timer = lerp(prev.world.rain_timer, curr.world.rain_timer, a);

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

        let basin = curr.world.active_basin;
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
        for (idx, p_curr) in curr.world.env_props.iter().enumerate() {
            let p_pulse = prev
                .world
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
        for r_curr in &curr.world.relics {
            let r = prev
                .world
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
                            attuned_face: r.attuned_face,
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
        for (idx, h_curr) in curr.world.habitats.iter().enumerate() {
            let h_interp = prev
                .world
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
        for c_curr in &curr.world.creatures {
            let c = prev
                .world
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
        for (i, p_curr) in curr.world.pellets.iter().enumerate() {
            if !p_curr.active {
                continue;
            }
            let p_prev = &prev.world.pellets[i];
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
        for (i, b_curr) in curr.world.bubbles.iter().enumerate() {
            if !b_curr.active {
                continue;
            }
            let b_prev = &prev.world.bubbles[i];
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
        for (i, m_curr) in curr.world.motes.iter().enumerate() {
            if !m_curr.active {
                continue;
            }
            let m_prev = &prev.world.motes[i];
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
            let r_curr = curr.die.ripples[i];
            let r_prev = prev.die.ripples[i];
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
        let mut table_waves = [TableWaveFrame::default(); RENDER_MAX_TABLE_WAVES];
        for i in 0..RENDER_MAX_TABLE_WAVES {
            let w_curr = curr.die.table_waves[i];
            let w_prev = prev.die.table_waves[i];
            let age = if w_curr.active {
                if w_prev.active && w_curr.age >= w_prev.age {
                    lerp(w_prev.age, w_curr.age, a)
                } else {
                    w_curr.age
                }
            } else {
                -1.0
            };
            table_waves[i] = TableWaveFrame {
                origin_xz: w_curr.origin_xz,
                age,
                strength: w_curr.strength,
            };
        }

        // Underwater/under-surface pond ripples.
        let mut pond_ripples = Vec::with_capacity(RENDER_MAX_POND_RIPPLES);
        for i in 0..RENDER_MAX_POND_RIPPLES {
            let r_curr = curr.world.pond_ripples[i];
            if !r_curr.active {
                continue;
            }
            let r_prev = prev.world.pond_ripples[i];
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
                curr.world.clarity_center_xz.x,
                curr.world.clarity_center_xz.y,
                clarity_window,
                resonance_pulse,
            ],
            hearth: [
                curr.world.hearth_center_xz.x,
                curr.world.hearth_center_xz.y,
                hearth_glow,
                (rain_timer / RAIN_DURATION).clamp(0.0, 1.0),
            ],
            current: [
                curr.world.current_center_xz.x,
                curr.world.current_center_xz.y,
                curr.world.current_dir.x * current_strength,
                curr.world.current_dir.y * current_strength,
            ],
        };

        let drifter = if curr.world.drifter.active {
            let d_curr = curr.world.drifter;
            let d_prev = prev.world.drifter;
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
        let mystery_resonance = lerp(
            prev.world.mystery_resonance,
            curr.world.mystery_resonance,
            a,
        );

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
            settle_face: curr.world.last_settled_face,
            impact_jolt,
            calmness,
            basin_eye_charge,
            basin_awakening_pulse,
            mystery_resonance,
            awakened_relic_count: curr.world.awakened_relic_count,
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
            table_waves,
            pond_ripples,
            pond_bed_model,
            water_skin_model,
            shadow_casters,
            underwater_draws,
            mote_draws,
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let diff =
        (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    a + diff * t
}

fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn interpolate_creature(
    prev: &CreatureSnapshot,
    curr: &CreatureSnapshot,
    t: f32,
) -> CreatureSnapshot {
    CreatureSnapshot {
        pos: prev.pos.lerp(curr.pos, t),
        heading: lerp_angle(prev.heading, curr.heading, t),
        pitch: lerp(prev.pitch, curr.pitch, t),
        bank: lerp(prev.bank, curr.bank, t),
        growth: lerp(prev.growth, curr.growth, t),
        swim_phase: lerp(prev.swim_phase, curr.swim_phase, t),
        emerge: lerp(prev.emerge, curr.emerge, t),
        pulse: lerp(prev.pulse, curr.pulse, t),
        ..*curr
    }
}

fn interpolate_habitat(prev: &HabitatSnapshot, curr: &HabitatSnapshot, t: f32) -> HabitatSnapshot {
    HabitatSnapshot {
        rise: lerp(prev.rise, curr.rise, t),
        bob: lerp(prev.bob, curr.bob, t),
        pulse: lerp(prev.pulse, curr.pulse, t),
        bloom: lerp(prev.bloom, curr.bloom, t),
        current_boost: lerp(prev.current_boost, curr.current_boost, t),
        ..*curr
    }
}

fn interpolate_relic(prev: &SunkenRelic, curr: &SunkenRelic, t: f32) -> SunkenRelic {
    SunkenRelic {
        awake_glow: lerp(prev.awake_glow, curr.awake_glow, t),
        pulse: lerp(prev.pulse, curr.pulse, t),
        reveal: lerp(prev.reveal, curr.reveal, t),
        stillness_charge: lerp(prev.stillness_charge, curr.stillness_charge, t),
        ..*curr
    }
}

const fn creature_mesh_kind(kind: CreatureKind) -> MeshKind {
    match kind {
        CreatureKind::Koi => MeshKind::Koi,
        CreatureKind::Minnow => MeshKind::Minnow,
        CreatureKind::Turtle => MeshKind::Turtle,
        CreatureKind::Leviathan => MeshKind::Leviathan,
        CreatureKind::Lantern => MeshKind::Lantern,
    }
}

const fn flora_mesh_kind(flora: FloraKind) -> MeshKind {
    match flora {
        FloraKind::Kelp => MeshKind::Kelp,
        FloraKind::Eelgrass => MeshKind::Eelgrass,
        FloraKind::Hornwort => MeshKind::Hornwort,
        FloraKind::Cattail => MeshKind::Cattail,
        FloraKind::WaterFern => MeshKind::WaterFern,
        FloraKind::RiverFan => MeshKind::RiverFan,
        FloraKind::SporePod => MeshKind::SporePod,
    }
}

const fn env_prop_mesh_kind(kind: EnvPropKind) -> MeshKind {
    match kind {
        EnvPropKind::RiverBoulders => MeshKind::RiverBoulders,
        EnvPropKind::SunkenDriftwood => MeshKind::SunkenDriftwood,
        EnvPropKind::SteppedStones => MeshKind::SteppedStones,
        EnvPropKind::GrottoArch => MeshKind::GrottoArch,
    }
}

const fn relic_mesh_kind(kind: RelicKind) -> MeshKind {
    match kind {
        RelicKind::SunkenObelisk => MeshKind::SunkenObelisk,
        RelicKind::SunkenGate => MeshKind::SunkenGate,
        RelicKind::TideDial => MeshKind::TideDial,
    }
}

const fn mote_mesh_kind(kind: MoteKind) -> MeshKind {
    match kind {
        MoteKind::SiltSpeck => MeshKind::MoteSpeck,
        MoteKind::PollenPetal => MeshKind::MotePetal,
        MoteKind::BioSpore => MeshKind::MoteSpore,
    }
}

const fn biome_color_variant(biome: BiomeKind) -> f32 {
    match biome {
        BiomeKind::LotusShallows => 0.14,
        BiomeKind::ReedMeadow => 0.30,
        BiomeKind::EelgrassTerrace => 0.48,
        BiomeKind::LanternGrotto => 0.72,
        BiomeKind::BasinSanctuary => 0.88,
    }
}

fn relic_model_matrix(r: &SunkenRelic, time: f32) -> Mat4 {
    let floor_y = bed_y(r.pos_xz);
    let grad = bed_gradient(r.pos_xz);
    // Ancient relics tilt ever so slightly with the lakebed slope; awakened TideDials slowly revolve!
    let slope_follow = match r.kind {
        RelicKind::SunkenObelisk => 0.18,
        RelicKind::SunkenGate => 0.14,
        RelicKind::TideDial => 0.22,
    };
    let pitch = (grad.y * slope_follow).clamp(-0.20, 0.20);
    let roll = (-grad.x * slope_follow).clamp(-0.20, 0.20);
    let dial_spin = if r.kind == RelicKind::TideDial {
        time * (0.04 + r.awake_glow * 0.28)
    } else {
        0.0
    };
    let rot = Quat::from_rotation_x(pitch)
        * Quat::from_rotation_z(roll)
        * Quat::from_rotation_y(r.yaw + dial_spin);
    let y_scale = match r.kind {
        RelicKind::SunkenObelisk => r.scale * 1.12,
        RelicKind::SunkenGate => r.scale * 1.08,
        RelicKind::TideDial => r.scale,
    };
    Mat4::from_scale_rotation_translation(
        Vec3::new(r.scale, y_scale, r.scale),
        rot,
        Vec3::new(r.pos_xz.x, floor_y, r.pos_xz.y),
    )
}

fn env_prop_model_matrix(p: &EnvProp) -> Mat4 {
    let floor_y = bed_y(p.pos_xz);
    // Gently nestle boulders and stepped shelves into local bed slopes while keeping arches upright.
    let slope_follow = match p.kind {
        EnvPropKind::RiverBoulders | EnvPropKind::SteppedStones => 0.42,
        EnvPropKind::SunkenDriftwood => 0.28,
        EnvPropKind::GrottoArch => 0.12,
    };
    let grad = bed_gradient(p.pos_xz);
    let pitch = (grad.y * slope_follow).clamp(-0.28, 0.28);
    let roll = (-grad.x * slope_follow).clamp(-0.28, 0.28);
    let rot =
        Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll) * Quat::from_rotation_y(p.yaw);
    let y_scale = match p.kind {
        EnvPropKind::GrottoArch => p.scale * 1.12,
        EnvPropKind::SteppedStones => p.scale * 1.05,
        EnvPropKind::RiverBoulders | EnvPropKind::SunkenDriftwood => p.scale,
    };
    Mat4::from_scale_rotation_translation(
        Vec3::new(p.scale, y_scale, p.scale),
        rot,
        Vec3::new(p.pos_xz.x, floor_y, p.pos_xz.y),
    )
}

fn mote_model_matrix(m: &WaterMote, dist_sq: f32, time: f32) -> Option<Mat4> {
    let appear = (m.age / 0.95).clamp(0.0, 1.0);
    let fade_out = ((m.max_age - m.age) / 1.35).clamp(0.0, 1.0);
    let dist_fade = (1.0 - (dist_sq / 125.0)).clamp(0.0, 1.0);
    let pulse_mul = 1.0 + m.pulse * 0.45;
    let twinkle = match m.kind {
        MoteKind::BioSpore => {
            0.78 + 0.28 * (time * 2.6 + m.drift_seed * std::f32::consts::TAU).sin()
        }
        MoteKind::PollenPetal | MoteKind::SiltSpeck => 1.0,
    };
    let s = m.base_scale * appear * fade_out * dist_fade.sqrt() * pulse_mul * twinkle;
    if s < 0.004 {
        return None;
    }
    let phase = m.drift_seed * std::f32::consts::TAU;
    let rot = match m.kind {
        MoteKind::PollenPetal => {
            Quat::from_rotation_y(time * 0.55 + phase)
                * Quat::from_rotation_x((time * 1.15 + phase).sin() * 0.65)
                * Quat::from_rotation_z((time * 0.85 + phase * 1.3).cos() * 0.48)
        }
        MoteKind::SiltSpeck | MoteKind::BioSpore => {
            Quat::from_rotation_y(time * 0.72 + phase)
                * Quat::from_rotation_x((time * 0.62 + phase).sin() * 0.45)
        }
    };
    Some(Mat4::from_scale_rotation_translation(
        Vec3::splat(s),
        rot,
        m.pos,
    ))
}

fn creature_model_matrix(c: &CreatureSnapshot) -> Mat4 {
    let ease = ease_out_back(c.emerge);
    let s = (c.base_scale * c.growth * ease.max(0.05)).max(0.02);
    let chub = 1.0 + (c.growth - 1.0) * 0.45;
    let scale_vec = Vec3::new(s, s * chub, s * chub);
    let rot = Quat::from_rotation_y(c.heading)
        * Quat::from_rotation_z(c.pitch)
        * Quat::from_rotation_x(c.bank);
    Mat4::from_scale_rotation_translation(scale_vec, rot, c.pos)
}

const fn creature_anim_params(c: &CreatureSnapshot) -> AnimParams {
    let excited = match c.mood {
        CreatureMood::Feeding => 1.45,
        CreatureMood::HappyWiggle => 1.85,
        CreatureMood::Startled => 1.65,
        CreatureMood::Playful => 1.55,
        CreatureMood::Scouting => 1.35,
        CreatureMood::Summoned => 1.12,
        CreatureMood::Sheltering => 0.58,
        CreatureMood::Basking => 0.72,
        CreatureMood::Reverence => 0.62,
        CreatureMood::Curious => 0.90,
        CreatureMood::Cruise => 1.0,
    };
    match c.kind {
        CreatureKind::Koi => AnimParams {
            phase: c.swim_phase,
            amp: 0.14 * excited,
            freq: 5.2,
            kind: AnimKind::Fish,
        },
        CreatureKind::Minnow => AnimParams {
            phase: c.swim_phase,
            amp: 0.18 * excited,
            freq: 7.6,
            kind: AnimKind::Fish,
        },
        CreatureKind::Turtle => AnimParams {
            phase: c.swim_phase,
            amp: 0.12 * excited,
            freq: 2.0,
            kind: AnimKind::Turtle,
        },
        CreatureKind::Leviathan => AnimParams {
            phase: c.swim_phase,
            amp: 0.16 * excited,
            freq: 3.6,
            kind: AnimKind::Fish,
        },
        CreatureKind::Lantern => AnimParams {
            phase: c.swim_phase,
            amp: 0.17 * excited,
            freq: 5.8,
            kind: AnimKind::Fish,
        },
    }
}

fn compute_surface_dimple(
    c: &CreatureSnapshot,
    calmness: f32,
    clarity_window: f32,
) -> Option<SurfaceDimple> {
    let depth_cutoff = if c.kind == CreatureKind::Leviathan {
        -1.15
    } else {
        -0.82
    };
    if c.pos.y < depth_cutoff {
        return None;
    }
    let span = (-depth_cutoff - 0.22).max(0.35);
    let proximity = ((c.pos.y - depth_cutoff) / span).clamp(0.0, 1.0);
    let calm_boost = 0.65 + calmness * 0.45 + clarity_window * 0.25;
    let strength = (proximity * proximity * calm_boost * c.emerge).clamp(0.0, 1.0);
    if strength < 0.04 {
        return None;
    }
    let radius = match c.kind {
        CreatureKind::Leviathan => 1.05 * c.growth,
        CreatureKind::Turtle => 0.56 * c.growth,
        CreatureKind::Koi => 0.52 * c.growth,
        CreatureKind::Lantern => 0.46 * c.growth,
        CreatureKind::Minnow => 0.34 * c.growth,
    };
    Some(SurfaceDimple {
        pos_xz: Vec2::new(c.pos.x, c.pos.z),
        strength,
        radius,
    })
}

fn lily_model_matrix(h: &HabitatSnapshot, time: f32) -> Mat4 {
    let ease = ease_out_back(h.rise);
    let bloom_scale = 0.96 + h.bloom * 0.12;
    let s = (h.scale * bloom_scale * ease.max(0.02)).max(0.02);
    let phase = h.pos_xz.x * 1.3 + h.pos_xz.y * 1.9;
    let gentle_bob = (time * 1.45 + phase).sin() * 0.015;
    let tilt_x = (time * 1.1 + phase).sin() * 0.035 + h.bob * 0.18;
    let tilt_z = (time * 0.9 + phase * 1.4).cos() * 0.035;
    let rot = Quat::from_rotation_y(h.yaw + (time * 0.18 + phase).sin() * 0.08)
        * Quat::from_rotation_x(tilt_x)
        * Quat::from_rotation_z(tilt_z);
    let emerge_y = (1.0 - h.rise.clamp(0.0, 1.0)) * -0.45;
    Mat4::from_scale_rotation_translation(
        Vec3::splat(s),
        rot,
        Vec3::new(
            h.pos_xz.x,
            (LILY_PAD_Y + gentle_bob + h.bob + emerge_y).min(-0.07),
            h.pos_xz.y,
        ),
    )
}

fn duckweed_model_matrix(h: &HabitatSnapshot, time: f32) -> Mat4 {
    let ease = ease_out_back(h.rise);
    let s = (h.scale * (0.94 + h.bloom * 0.08) * ease.max(0.02)).max(0.02);
    let phase = h.pos_xz.x * 1.7 - h.pos_xz.y * 1.4;
    let offset_ang = h.yaw + 2.1;
    let drift_dist = if h.has_lily_pad { 0.72 } else { 0.34 };
    let dx = offset_ang.cos() * drift_dist + (time * 0.45 + phase).sin() * 0.06;
    let dz = -offset_ang.sin() * drift_dist + (time * 0.38 + phase).cos() * 0.06;
    let gentle_bob = (time * 1.75 + phase).sin() * 0.012;
    let rot = Quat::from_rotation_y(h.yaw * 1.3 + (time * 0.22 + phase).sin() * 0.16);
    Mat4::from_scale_rotation_translation(
        Vec3::splat(s),
        rot,
        Vec3::new(
            h.pos_xz.x + dx,
            (LILY_PAD_Y + 0.045 + gentle_bob + h.bob * 0.85).min(-0.045),
            h.pos_xz.y + dz,
        ),
    )
}

fn flora_model_matrix(h: &HabitatSnapshot) -> Mat4 {
    let ease = ease_out_back(h.rise);
    let s = (h.scale * ease.max(0.02)).max(0.02);
    let rot = Quat::from_rotation_y(h.yaw + 0.7);
    let root_xz = h.pos_xz + h.kelp_offset_xz;
    let floor_y = bed_y(root_xz);
    let water_depth = (-floor_y).max(1.2);
    let depth_stretch = match h.flora {
        FloraKind::Kelp => (water_depth / 2.35).clamp(0.85, 1.85),
        FloraKind::Eelgrass => (water_depth / 3.45).clamp(0.95, 1.72),
        FloraKind::Hornwort => (water_depth / 2.55).clamp(0.82, 1.50),
        FloraKind::Cattail => ((water_depth - 0.14) / 1.76).clamp(0.76, 1.38),
        FloraKind::WaterFern => (water_depth / 2.10).clamp(0.85, 1.18),
        FloraKind::RiverFan => (water_depth / 2.65).clamp(0.85, 1.55),
        FloraKind::SporePod => (water_depth / 2.85).clamp(0.90, 1.52),
    };
    let y_scale = s * depth_stretch * (0.35 + 0.65 * h.rise);
    Mat4::from_scale_rotation_translation(
        Vec3::new(s, y_scale, s),
        rot,
        Vec3::new(root_xz.x, floor_y, root_xz.y),
    )
}

fn flora_anim_params(h: &HabitatSnapshot, time: f32) -> AnimParams {
    let extra_current = h.current_boost;
    let phase = time * (1.45 + extra_current * 1.1) + h.pos_xz.x * 0.9 + h.pos_xz.y * 1.3;
    let (base_amp, freq) = match h.flora {
        FloraKind::Kelp => (0.075, 2.2),
        FloraKind::Eelgrass => (0.052, 1.65),
        FloraKind::Hornwort => (0.058, 2.5),
        FloraKind::Cattail => (0.032, 1.4),
        FloraKind::WaterFern => (0.040, 2.8),
        FloraKind::RiverFan => (0.068, 1.95),
        FloraKind::SporePod => (0.056, 2.1),
    };
    let amp = base_amp + h.pulse * 0.048 + extra_current * 0.082;
    AnimParams {
        phase,
        amp,
        freq,
        kind: AnimKind::Kelp,
    }
}

fn pellet_model_matrix(p: &FoodPellet, time: f32) -> Mat4 {
    let appear = (p.age / 0.18).clamp(0.0, 1.0);
    let fade_out = ((p.max_age - p.age) / 1.5).clamp(0.0, 1.0);
    let s = (0.105 + p.pulse * 0.025) * ease_out_back(appear) * fade_out;
    let bob_y = (time * 3.1 + p.spin_seed * 6.0).sin() * 0.025;
    let rot = Quat::from_rotation_y(time * 0.9 + p.spin_seed * 4.0)
        * Quat::from_rotation_x((time * 1.4 + p.spin_seed).sin() * 0.35);
    Mat4::from_scale_rotation_translation(
        Vec3::splat(s.max(0.004)),
        rot,
        p.pos + Vec3::new(0.0, bob_y, 0.0),
    )
}

fn bubble_model_matrix(b: &PondBubble, time: f32) -> Mat4 {
    let appear = (b.age / 0.10).clamp(0.0, 1.0);
    let flatten = if b.glass_cling > 0.0 {
        1.0 + b.glass_cling * 2.2
    } else {
        1.0
    };
    let r = b.radius * appear;
    let rot = Quat::from_rotation_y(time * 1.2 + b.wobble_seed * 6.0);
    Mat4::from_scale_rotation_translation(
        Vec3::new(r * flatten, r / flatten.sqrt(), r * flatten),
        rot,
        b.pos,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use one_die_sim::{SimCommand, Simulation};

    #[test]
    fn interpolation_endpoints_and_midpoint_are_continuous() {
        let mut sim = Simulation::with_seed(123);
        sim.enqueue(SimCommand::Roll {
            tap_world_dir: Some(Vec2::new(1.0, -0.5)),
        });
        let _ = sim.advance_ticks(12);

        let prev = sim.prev_snapshot();
        let curr = sim.curr_snapshot();
        let cam = DieCamera::new(curr.die.position);

        let f0 = SceneExtractor::extract(prev, curr, RenderAlpha::ZERO, &cam, 16.0 / 9.0, 1.0);
        let f_half =
            SceneExtractor::extract(prev, curr, RenderAlpha::new(0.5), &cam, 16.0 / 9.0, 1.0);
        let f1 = SceneExtractor::extract(prev, curr, RenderAlpha::ONE, &cam, 16.0 / 9.0, 1.0);

        assert!((f0.die_pos - prev.die.position).length() < 1e-5);
        assert!((f1.die_pos - curr.die.position).length() < 1e-5);
        let expected_mid = prev.die.position.lerp(curr.die.position, 0.5);
        assert!((f_half.die_pos - expected_mid).length() < 1e-5);
        assert!(f_half.sim_time_sec >= f0.sim_time_sec && f_half.sim_time_sec <= f1.sim_time_sec);
    }

    #[test]
    fn lerp_angle_wraps_shortest_path_across_pi() {
        let a = std::f32::consts::PI - 0.1;
        let b = -std::f32::consts::PI + 0.1;
        let mid = lerp_angle(a, b, 0.5);
        // Halfway between +pi-0.1 and -pi+0.1 should be near pi (not 0.0!).
        assert!(
            mid.abs() > 3.0,
            "expected shortest-arc wrap near pi, got {mid}"
        );
    }

    #[test]
    fn near_surface_creature_produces_visible_surface_dimple() {
        let sim = Simulation::with_seed(55);
        let mut snap = sim.curr_snapshot().clone();
        snap.world.creatures[0].pos = Vec3::new(0.4, -0.30, -0.2);
        snap.world.creatures[0].emerge = 1.0;

        let cam = DieCamera::new(snap.die.position);
        let frame = SceneExtractor::extract(&snap, &snap, RenderAlpha::ONE, &cam, 16.0 / 9.0, 0.0);
        assert!(
            frame.surface_dimples[0].strength > 0.35,
            "near-surface creature should produce a visible water-skin dimple: {:?}",
            frame.surface_dimples[0]
        );
    }

    #[test]
    fn scene_extracts_luminous_lantern_lights_and_diverse_flora() {
        let sim = Simulation::with_seed(42);
        let snap = sim.curr_snapshot();
        let cam = DieCamera::new(snap.die.position);
        let frame = SceneExtractor::extract(snap, snap, RenderAlpha::ONE, &cam, 16.0 / 9.0, 0.5);

        assert!(
            frame.lantern_lights[0].intensity > 0.5,
            "expected at least one luminous Lantern fish light: {:?}",
            frame.lantern_lights
        );
        for expected in [
            MeshKind::Lantern,
            MeshKind::Kelp,
            MeshKind::Eelgrass,
            MeshKind::Hornwort,
            MeshKind::Cattail,
            MeshKind::WaterFern,
            MeshKind::RiverFan,
            MeshKind::SporePod,
            MeshKind::Duckweed,
            MeshKind::RiverBoulders,
            MeshKind::SunkenDriftwood,
            MeshKind::SteppedStones,
            MeshKind::GrottoArch,
            MeshKind::SunkenObelisk,
            MeshKind::SunkenGate,
            MeshKind::TideDial,
        ] {
            assert!(
                frame.underwater_draws.iter().any(|d| d.mesh == expected),
                "expected {expected:?} in underwater draw list"
            );
        }
        assert!(
            (1..=6).contains(&frame.relic_seal.attuned_face),
            "expected a nearby Sunken Relic seal to be extracted, got {:?}",
            frame.relic_seal
        );
        assert!(
            frame.mote_draws.len() >= 20,
            "expected active suspended water motes in mote_draws, found {}",
            frame.mote_draws.len()
        );
    }
}
