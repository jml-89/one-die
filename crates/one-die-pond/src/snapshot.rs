//! Immutable published view of the pond: the only pond state other contexts may read.

use glam::{Vec2, Vec3};
use one_die_terrain::{BiomeKind, SpiralBasin};

use crate::entities::{
    CreatureKind, CreatureMood, DeepDrifter, EnvProp, FloraKind, FoodPellet, PondBubble,
    PondCreature, PondHabitat, PondRipple, SunkenRelic, WaterMote, MAX_BUBBLES, MAX_MOTES,
    MAX_PELLETS, MAX_POND_RIPPLES,
};
use crate::state::WorldState;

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
    fn capture(h: &PondHabitat, world: &WorldState) -> Self {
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
            current_boost: world.habitat_current_boost(h.pos_xz),
        }
    }
}

/// Immutable pond world state captured at a discrete simulation tick.
#[derive(Clone, Debug)]
pub struct WorldSnapshot {
    pub creatures: Vec<CreatureSnapshot>,
    pub pellets: [FoodPellet; MAX_PELLETS],
    pub habitats: Vec<HabitatSnapshot>,
    pub env_props: Vec<EnvProp>,
    pub relics: Vec<SunkenRelic>,
    pub drifter: DeepDrifter,
    pub bubbles: [PondBubble; MAX_BUBBLES],
    pub motes: [WaterMote; MAX_MOTES],
    pub pond_ripples: [PondRipple; MAX_POND_RIPPLES],
    pub last_settled_face: u8,
    pub camera_awe: f32,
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
    pub local_richness_at_die: f32,
    pub total_creations: u64,
}

impl WorldState {
    /// Captures the published, immutable view of the pond. `die_xz` is where local richness
    /// is sampled for the presentation layer.
    #[must_use]
    pub fn snapshot(&self, die_xz: Vec2) -> WorldSnapshot {
        let world = self;
        WorldSnapshot {
            creatures: world
                .creatures
                .iter()
                .map(CreatureSnapshot::capture)
                .collect(),
            pellets: world.pellets,
            habitats: world
                .habitats
                .iter()
                .map(|h| HabitatSnapshot::capture(h, world))
                .collect(),
            env_props: world.env_props.clone(),
            relics: world.relics.clone(),
            drifter: world.drifter,
            bubbles: world.bubbles,
            motes: world.motes,
            pond_ripples: world.pond_ripples,
            last_settled_face: world.last_settled_face,
            camera_awe: world.camera_awe,
            feeding_excitement: world.feeding_excitement,
            calmness: world.calmness,
            active_basin: world.active_basin,
            basin_eye_charge: world.basin_eye_charge,
            basin_awakening_pulse: world.basin_awakening_pulse,
            mystery_resonance: world.mystery_resonance,
            awakened_relic_count: world.awakened_relic_count,
            current_center_xz: world.current_center_xz,
            current_dir: world.current_dir,
            current_strength: world.current_strength,
            rain_center_xz: world.rain_center_xz,
            rain_timer: world.rain_timer,
            hearth_center_xz: world.hearth_center_xz,
            hearth_glow: world.hearth_glow,
            clarity_center_xz: world.clarity_center_xz,
            clarity_window: world.clarity_window,
            resonance_pulse: world.resonance_pulse,
            local_richness_at_die: world.local_richness(die_xz),
            total_creations: world.total_creations,
        }
    }
}
