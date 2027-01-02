//! Immutable published view of the pond: the only pond state other contexts may read.

use alloc::vec::Vec;

use glam::{Vec2, Vec3};
use one_die_terrain::{BiomeKind, SpiralBasin};

use crate::entities::{
    CreatureKind, CreatureMood, DeepDrifter, EnvProp, FloraKind, FoodPellet, PondBubble,
    PondCreature, PondHabitat, PondRipple, SunkenRelic, WaterMote, MAX_BUBBLES, MAX_MOTES,
    MAX_PELLETS, MAX_POND_RIPPLES,
};
use crate::state::PondState;

/// Immutable creature state captured at a discrete simulation tick.
#[derive(Clone, Copy, Debug)]
pub struct CreatureSnapshot {
    pub id: u64,
    pub kind: CreatureKind,
    pub mood: CreatureMood,
    pub pos: Vec3,
    pub heading: f32,
    pub pitch: f32,
    pub bank: f32,
    pub base_scale: f32,
    pub growth: f32,
    pub swim_phase: f32,
    pub emerge: f32,
    pub pulse: f32,
    pub color_variant: f32,
}

impl CreatureSnapshot {
    const fn capture(c: &PondCreature) -> Self {
        Self {
            id: c.id,
            kind: c.kind,
            mood: c.mood,
            pos: c.pos,
            heading: c.heading,
            pitch: c.pitch,
            bank: c.bank,
            base_scale: c.base_scale,
            growth: c.growth,
            swim_phase: c.swim_phase,
            emerge: c.emerge,
            pulse: c.pulse,
            color_variant: c.color_variant,
        }
    }
}

/// Immutable habitat state captured at a discrete simulation tick.
#[derive(Clone, Copy, Debug)]
pub struct HabitatSnapshot {
    pub pos_xz: Vec2,
    pub kelp_offset_xz: Vec2,
    pub biome: BiomeKind,
    pub yaw: f32,
    pub scale: f32,
    pub rise: f32,
    pub bob: f32,
    pub pulse: f32,
    pub bloom: f32,
    pub flora: FloraKind,
    pub has_lily_pad: bool,
    pub has_duckweed: bool,
    pub current_boost: f32,
}

impl HabitatSnapshot {
    fn capture(h: &PondHabitat, pond: &PondState) -> Self {
        Self {
            pos_xz: h.pos_xz,
            kelp_offset_xz: h.kelp_offset_xz,
            biome: h.biome,
            yaw: h.yaw,
            scale: h.scale,
            rise: h.rise,
            bob: h.bob,
            pulse: h.pulse,
            bloom: h.bloom,
            flora: h.flora,
            has_lily_pad: h.has_lily_pad,
            has_duckweed: h.has_duckweed,
            current_boost: pond.habitat_current_boost(h.pos_xz),
        }
    }
}

/// Immutable pond pond state captured at a discrete simulation tick.
#[derive(Clone, Debug)]
pub struct PondSnapshot {
    pub creatures: Vec<CreatureSnapshot>,
    pub pellets: [FoodPellet; MAX_PELLETS],
    pub habitats: Vec<HabitatSnapshot>,
    pub env_props: Vec<EnvProp>,
    pub relics: Vec<SunkenRelic>,
    pub drifter: DeepDrifter,
    pub bubbles: [PondBubble; MAX_BUBBLES],
    pub motes: [WaterMote; MAX_MOTES],
    pub pond_ripples: [PondRipple; MAX_POND_RIPPLES],
    pub awe: f32,
    pub feeding_excitement: f32,
    pub calmness: f32,
    pub active_basin: SpiralBasin,
    pub basin_eye_charge: f32,
    pub basin_awakening_pulse: f32,
    pub mystery_resonance: f32,
    pub awakened_relic_count: u8,
    pub current_center_xz: Vec2,
    pub current_dir: Vec2,
    pub current_strength: f32,
    pub rain_center_xz: Vec2,
    pub rain_timer: f32,
    pub hearth_center_xz: Vec2,
    pub hearth_glow: f32,
    pub clarity_center_xz: Vec2,
    pub clarity_window: f32,
    pub resonance_pulse: f32,
    pub local_richness_at_floater: f32,
    pub total_creations: u64,
}

impl PondState {
    /// Captures the published, immutable view of the pond. `floater_xz` is where local richness
    /// is sampled for the presentation layer.
    #[must_use]
    pub fn snapshot(&self, floater_xz: Vec2) -> PondSnapshot {
        let pond = self;
        PondSnapshot {
            creatures: pond
                .shoal
                .creatures
                .iter()
                .map(CreatureSnapshot::capture)
                .collect(),
            pellets: pond.larder.pellets,
            habitats: pond
                .flora
                .habitats
                .iter()
                .map(|h| HabitatSnapshot::capture(h, pond))
                .collect(),
            env_props: pond.flora.env_props.clone(),
            relics: pond.reliquary.relics.clone(),
            drifter: pond.drifter,
            bubbles: pond.bubbles.slots,
            motes: pond.motes.slots,
            pond_ripples: pond.ripples.slots,
            awe: pond.mood.awe,
            feeding_excitement: pond.mood.feeding_excitement,
            calmness: pond.mood.calmness,
            active_basin: pond.eye.basin,
            basin_eye_charge: pond.eye.charge,
            basin_awakening_pulse: pond.eye.awakening_pulse,
            mystery_resonance: pond.mood.mystery_resonance,
            awakened_relic_count: pond.reliquary.awakened_count,
            current_center_xz: pond.fields.current_center_xz,
            current_dir: pond.fields.current_dir,
            current_strength: pond.fields.current_strength,
            rain_center_xz: pond.fields.rain_center_xz,
            rain_timer: pond.fields.rain_timer,
            hearth_center_xz: pond.fields.hearth_center_xz,
            hearth_glow: pond.fields.hearth_glow,
            clarity_center_xz: pond.fields.clarity_center_xz,
            clarity_window: pond.fields.clarity_window,
            resonance_pulse: pond.fields.resonance_pulse,
            local_richness_at_floater: pond.local_richness(floater_xz),
            total_creations: pond.total_creations,
        }
    }
}
