//! The backend-agnostic [`RenderFrame`] DTO handed to rendering adapters.

use glam::{Mat4, Quat, Vec2, Vec3};
use one_die_meshes::MeshKind;

use crate::fields::FieldFrame;
use one_die_sim::{MAX_POND_RIPPLES, MAX_RIPPLES, MAX_TAP_WAVES};

/// Maximum number of near-surface creatures contributing meniscus dimples to the water-skin shader.
pub const MAX_SURFACE_DIMPLES: usize = 8;
/// Maximum number of luminous Lantern fish casting warm underwater light pools through murky depth.
pub const MAX_LANTERN_LIGHTS: usize = 4;

/// Re-exported simulation buffer capacities so renderer crates never depend on `one-die-sim`.
pub const RENDER_MAX_RIPPLES: usize = MAX_RIPPLES;
pub const RENDER_MAX_TAP_WAVES: usize = MAX_TAP_WAVES;
pub const RENDER_MAX_POND_RIPPLES: usize = MAX_POND_RIPPLES;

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

/// The Spiral Basin nearest the die, for the basin's own decorative effects (its shape is
/// already part of the terrain fields).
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
pub struct TapWaveFrame {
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
    pub tap_waves: [TapWaveFrame; RENDER_MAX_TAP_WAVES],
    pub pond_ripples: Vec<PondRippleFrame>,
    /// Crest speed of every tap wave in world units per second (radius = `age * speed`).
    pub tap_wave_speed: f32,
    pub pond_bed_model: Mat4,
    pub water_skin_model: Mat4,
    /// This frame's updates to the bed field (`[bed height, biome climate]` per texel), which
    /// the pond-bed grid is displaced and shaded from.
    pub bed_field: FieldFrame,
    /// This frame's water-skin height field, which the water-skin grid is displaced from.
    pub skin_field: FieldFrame,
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
