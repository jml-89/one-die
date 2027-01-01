//! Per-entity interpolation, mesh selection, model matrices, and animation parameters.

use glam::{Mat4, Quat, Vec2, Vec3};
use one_die_meshes::MeshKind;
use one_die_sim::{
    bed_gradient, bed_y, BiomeKind, CreatureKind, CreatureMood, CreatureSnapshot, EnvProp,
    EnvPropKind, FloraKind, FoodPellet, HabitatSnapshot, MoteKind, PondBubble, RelicKind,
    SunkenRelic, WaterMote, LILY_PAD_Y,
};

use crate::frame::{AnimKind, AnimParams, SurfaceDimple};

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(crate) fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let diff =
        (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    a + diff * t
}

pub(crate) fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub(crate) fn interpolate_creature(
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

pub(crate) fn interpolate_habitat(
    prev: &HabitatSnapshot,
    curr: &HabitatSnapshot,
    t: f32,
) -> HabitatSnapshot {
    HabitatSnapshot {
        rise: lerp(prev.rise, curr.rise, t),
        bob: lerp(prev.bob, curr.bob, t),
        pulse: lerp(prev.pulse, curr.pulse, t),
        bloom: lerp(prev.bloom, curr.bloom, t),
        current_boost: lerp(prev.current_boost, curr.current_boost, t),
        ..*curr
    }
}

pub(crate) fn interpolate_relic(prev: &SunkenRelic, curr: &SunkenRelic, t: f32) -> SunkenRelic {
    SunkenRelic {
        awake_glow: lerp(prev.awake_glow, curr.awake_glow, t),
        pulse: lerp(prev.pulse, curr.pulse, t),
        reveal: lerp(prev.reveal, curr.reveal, t),
        stillness_charge: lerp(prev.stillness_charge, curr.stillness_charge, t),
        ..*curr
    }
}

pub(crate) const fn creature_mesh_kind(kind: CreatureKind) -> MeshKind {
    match kind {
        CreatureKind::Koi => MeshKind::Koi,
        CreatureKind::Minnow => MeshKind::Minnow,
        CreatureKind::Turtle => MeshKind::Turtle,
        CreatureKind::Leviathan => MeshKind::Leviathan,
        CreatureKind::Lantern => MeshKind::Lantern,
    }
}

pub(crate) const fn flora_mesh_kind(flora: FloraKind) -> MeshKind {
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

pub(crate) const fn env_prop_mesh_kind(kind: EnvPropKind) -> MeshKind {
    match kind {
        EnvPropKind::RiverBoulders => MeshKind::RiverBoulders,
        EnvPropKind::SunkenDriftwood => MeshKind::SunkenDriftwood,
        EnvPropKind::SteppedStones => MeshKind::SteppedStones,
        EnvPropKind::GrottoArch => MeshKind::GrottoArch,
    }
}

pub(crate) const fn relic_mesh_kind(kind: RelicKind) -> MeshKind {
    match kind {
        RelicKind::SunkenObelisk => MeshKind::SunkenObelisk,
        RelicKind::SunkenGate => MeshKind::SunkenGate,
        RelicKind::TideDial => MeshKind::TideDial,
    }
}

pub(crate) const fn mote_mesh_kind(kind: MoteKind) -> MeshKind {
    match kind {
        MoteKind::SiltSpeck => MeshKind::MoteSpeck,
        MoteKind::PollenPetal => MeshKind::MotePetal,
        MoteKind::BioSpore => MeshKind::MoteSpore,
    }
}

pub(crate) const fn biome_color_variant(biome: BiomeKind) -> f32 {
    match biome {
        BiomeKind::LotusShallows => 0.14,
        BiomeKind::ReedMeadow => 0.30,
        BiomeKind::EelgrassTerrace => 0.48,
        BiomeKind::LanternGrotto => 0.72,
        BiomeKind::BasinSanctuary => 0.88,
    }
}

pub(crate) fn relic_model_matrix(r: &SunkenRelic, time: f32) -> Mat4 {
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

pub(crate) fn env_prop_model_matrix(p: &EnvProp) -> Mat4 {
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

pub(crate) fn mote_model_matrix(m: &WaterMote, dist_sq: f32, time: f32) -> Option<Mat4> {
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

pub(crate) fn creature_model_matrix(c: &CreatureSnapshot) -> Mat4 {
    let ease = ease_out_back(c.emerge);
    let s = (c.base_scale * c.growth * ease.max(0.05)).max(0.02);
    let chub = 1.0 + (c.growth - 1.0) * 0.45;
    let scale_vec = Vec3::new(s, s * chub, s * chub);
    let rot = Quat::from_rotation_y(c.heading)
        * Quat::from_rotation_z(c.pitch)
        * Quat::from_rotation_x(c.bank);
    Mat4::from_scale_rotation_translation(scale_vec, rot, c.pos)
}

pub(crate) const fn creature_anim_params(c: &CreatureSnapshot) -> AnimParams {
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

pub(crate) fn compute_surface_dimple(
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

pub(crate) fn lily_model_matrix(h: &HabitatSnapshot, time: f32) -> Mat4 {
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

pub(crate) fn duckweed_model_matrix(h: &HabitatSnapshot, time: f32) -> Mat4 {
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

pub(crate) fn flora_model_matrix(h: &HabitatSnapshot) -> Mat4 {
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

pub(crate) fn flora_anim_params(h: &HabitatSnapshot, time: f32) -> AnimParams {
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

pub(crate) fn pellet_model_matrix(p: &FoodPellet, time: f32) -> Mat4 {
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

pub(crate) fn bubble_model_matrix(b: &PondBubble, time: f32) -> Mat4 {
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
