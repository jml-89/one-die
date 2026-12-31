use glam::{Mat4, Quat, Vec2, Vec3};

use crate::physics::TABLE_WAVE_SPEED;
use crate::pond_field::{
    attractor_flow, basin_in_cell, bed_gradient, bed_y, cell_coords, depth_norm, nearest_basin,
    region_hash, SpiralBasin, BASIN_CELL_SIZE,
};

/// Nominal shallow pond floor depth constant (kept for compatibility; actual depth varies via `pond_field::bed_y`).
pub const POND_BED_Y: f32 = -2.4;
/// Vertical placement of the living water-skin plane just beneath the die's resting contact.
pub const GLASS_PANE_Y: f32 = -0.002;
/// Vertical placement of floating lily pads just beneath the underside of the water-skin.
pub const LILY_PAD_Y: f32 = -0.14;

pub const MAX_CREATURES: usize = 40;
pub const MAX_PELLETS: usize = 24;
pub const MAX_HABITATS: usize = 24;
pub const MAX_BUBBLES: usize = 56;
pub const MAX_POND_RIPPLES: usize = 16;
pub const MAX_SURFACE_DIMPLES: usize = 8;

/// Expansion speed of a Face-6 Deep Bell Call Wave in world units per second.
pub const POND_CALL_SPEED: f32 = 4.2;
pub const POND_CALL_MAX_AGE: f32 = 3.4;

/// Duration of Face 3's delicate Ink Rain shower in seconds.
const RAIN_DURATION: f32 = 3.2;

/// Pond ecosystem & portal events emitted for audio and tactile feedback.
#[derive(Clone, Copy, Debug)]
pub enum WorldEvent {
    FaceSettled {
        face: u8,
        /// Context-sensitive count (e.g. pellets dropped, bloomed habitats, echoed/stirred neighbors).
        effect_count: u8,
    },
    FoodEaten {
        kind: CreatureKind,
        meals_eaten: u8,
    },
    CreatureStartled {
        count: u8,
    },
    PondCallEcho {
        step: u8,
    },
    /// Emitted when a delicate Face-3 Ink Rain droplet strikes the water-skin.
    RainDrop {
        pitch_norm: f32,
    },
    /// Emitted when rolling the opposite face (`prev + face == 7`) sparks cross-portal harmony:
    /// `axis`: `1` = Offering↔Deep Bell (`1↔6`), `2` = Current↔Window (`2↔5`), `3` = Rain↔Hearth (`3↔4`).
    PortalResonance {
        axis: u8,
    },
    /// Emitted when a curious creature or rising Leviathan gently brushes the underside of the resting die.
    UnderSurfaceNudge {
        is_leviathan: bool,
    },
    /// Emitted when the player lets the die rest calmly inside a Spiral Basin's Quiet Eye.
    BasinAwakened,
}

/// Autonomous native species inhabiting the mystery pond beneath the water-skin.
///
/// The die is a portal between above and below and never spawns creatures out of thin air;
/// every inhabitant belongs to its own shoal, drop-off shelf, or deep Spiral Basin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatureKind {
    /// Graceful calico Koi patrolling sunlit shoals and steep drop-off edges.
    Koi,
    /// Zippy schooling minnows / tadpoles thriving in bright shallow waters and chasing rain glints.
    Minnow,
    /// Plump paddling pond turtle frequenting shelf approaches and orbiting Quiet Eyes in reverence.
    Turtle,
    /// Solitary ancient whiskered royal carp dwelling deep inside Spiral Basins until called or discovered.
    Leviathan,
}

/// Current behavioral mood of a pond creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatureMood {
    Cruise,
    Curious,
    Feeding,
    Startled,
    HappyWiggle,
    /// Minnow darting briefly toward a nearby Spiral Basin and looping back to guide the player.
    Scouting,
    /// Calm, hypnotic slow circular orbit near a Spiral Basin's Quiet Eye.
    Reverence,
    /// Shy Koi or Turtle tucking calmly beneath a nearby Lily Pad & Kelp sanctuary during Ink Rain.
    Sheltering,
    /// Sprightly Minnow darting beneath Face-3 Ink Rain droplets to chase refracted light glints.
    Playful,
    /// Creature drifting peacefully into Face-4's warm Sunbeam Hearth pool beneath the portal.
    Basking,
    /// Deep inhabitant (especially a solitary Leviathan) rising from the indigo floor in answer to Face-6's Deep Bell.
    Summoned,
}

/// A living 3D creature natively dwelling in the mystery pond beneath the water-skin.
#[derive(Clone, Copy, Debug)]
pub struct PondCreature {
    pub id: u64,
    pub kind: CreatureKind,
    pub mood: CreatureMood,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Native ecological home territory (shoal, drop-off, or Spiral Basin).
    pub home_xz: Vec2,
    /// Macro-region cell `(cx, cz)` where this inhabitant belongs.
    pub home_cell: (i32, i32),
    /// Heading yaw in radians (`0` = `+X`, world forward = `(cos h, 0, -sin h)`).
    pub heading: f32,
    /// Pitch angle in radians (`> 0` tilts nose upward toward the water-skin).
    pub pitch: f32,
    /// Roll bank angle in radians when carving turns.
    pub bank: f32,
    pub base_scale: f32,
    /// Smooth plumpness/size multiplier earned by gobbling food pellets (`1.0..=1.48`).
    pub growth: f32,
    pub meals_eaten: u8,
    pub swim_phase: f32,
    pub age: f32,
    /// 0..1 smooth visual presence fade-in when entering active range from the deep/mist.
    pub emerge: f32,
    /// Decaying 0..1 reactive highlight pulse (eating, warmed by hearth, echoing a call wave).
    pub pulse: f32,
    pub mood_timer: f32,
    pub wander_seed: f32,
    pub preferred_depth: f32,
    /// 0..1 trust/attachment to the die (grows when fed, called, or met calmly, drawing friends to follow!).
    pub die_affinity: f32,
    /// 0..1 subtle per-creature risograph color variation.
    pub color_variant: f32,
    /// Cooldown preventing rapid repeat startles from consecutive bounces.
    pub startle_cooldown: f32,
    /// Cooldown preventing repeated under-surface nudges against the resting die.
    pub nudge_cooldown: f32,
}

impl PondCreature {
    /// Unit horizontal forward direction matching `Quat::from_rotation_y(self.heading) * Vec3::X`.
    #[must_use]
    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.heading.cos(), -self.heading.sin())
    }

    /// World transform matrix for rendering this creature.
    #[must_use]
    pub fn model_matrix(&self) -> Mat4 {
        let ease = ease_out_back(self.emerge);
        let s = (self.base_scale * self.growth * ease.max(0.05)).max(0.02);
        // Well-fed creatures get slightly rounder/chubbier across width & height!
        let chub = 1.0 + (self.growth - 1.0) * 0.45;
        let scale_vec = Vec3::new(s, s * chub, s * chub);

        let rot = Quat::from_rotation_y(self.heading)
            * Quat::from_rotation_z(self.pitch)
            * Quat::from_rotation_x(self.bank);
        Mat4::from_scale_rotation_translation(scale_vec, rot, self.pos)
    }

    /// Vertex-shader animation parameters `[phase, amp, freq, mode]`.
    #[must_use]
    pub fn anim_params(&self) -> [f32; 4] {
        let excited = match self.mood {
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
        match self.kind {
            CreatureKind::Koi => [self.swim_phase, 0.14 * excited, 5.2, 1.0],
            CreatureKind::Minnow => [self.swim_phase, 0.18 * excited, 7.6, 1.0],
            CreatureKind::Turtle => [self.swim_phase, 0.12 * excited, 2.0, 2.0],
            CreatureKind::Leviathan => [self.swim_phase, 0.16 * excited, 3.6, 1.0],
        }
    }

    const fn base_cruise_speed(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 0.92,
            CreatureKind::Minnow => 1.38,
            CreatureKind::Turtle => 0.56,
            CreatureKind::Leviathan => 0.72,
        }
    }

    const fn turn_rate(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 3.5,
            CreatureKind::Minnow => 6.4,
            CreatureKind::Turtle => 2.1,
            CreatureKind::Leviathan => 1.55,
        }
    }

    fn eat_radius(&self) -> f32 {
        let base = match self.kind {
            CreatureKind::Koi => 0.34,
            CreatureKind::Minnow => 0.28,
            CreatureKind::Turtle => 0.36,
            CreatureKind::Leviathan => 0.58,
        };
        base * self.growth.sqrt()
    }

    const fn personal_radius(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 0.62,
            CreatureKind::Minnow => 0.34,
            CreatureKind::Turtle => 0.68,
            CreatureKind::Leviathan => 1.15,
        }
    }
}

/// A buoyant vermilion pond food offering dropped through the portal by Face 1.
#[derive(Clone, Copy, Debug)]
pub struct FoodPellet {
    pub pos: Vec3,
    pub vel: Vec3,
    pub target_depth: f32,
    pub age: f32,
    pub max_age: f32,
    pub pulse: f32,
    pub spin_seed: f32,
    pub active: bool,
}

impl Default for FoodPellet {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            target_depth: -0.26,
            age: 0.0,
            max_age: 28.0,
            pulse: 0.0,
            spin_seed: 0.0,
            active: false,
        }
    }
}

impl FoodPellet {
    #[must_use]
    pub fn model_matrix(&self, time: f32) -> Mat4 {
        let appear = (self.age / 0.18).clamp(0.0, 1.0);
        let fade_out = ((self.max_age - self.age) / 1.5).clamp(0.0, 1.0);
        let s = (0.105 + self.pulse * 0.025) * ease_out_back(appear) * fade_out;
        let bob_y = (time * 3.1 + self.spin_seed * 6.0).sin() * 0.025;
        let rot = Quat::from_rotation_y(time * 0.9 + self.spin_seed * 4.0)
            * Quat::from_rotation_x((time * 1.4 + self.spin_seed).sin() * 0.35);
        Mat4::from_scale_rotation_translation(
            Vec3::splat(s.max(0.004)),
            rot,
            self.pos + Vec3::new(0.0, bob_y, 0.0),
        )
    }
}

/// A native pond sanctuary: floating notched lotus lily pad beneath the water-skin + swaying kelp grove.
///
/// Native pads grow across shallow regions and bloom radiantly when warmed by Face 4's Sunbeam Hearth.
#[derive(Clone, Copy, Debug)]
pub struct PondHabitat {
    pub pos_xz: Vec2,
    pub kelp_offset_xz: Vec2,
    pub cell: (i32, i32),
    pub yaw: f32,
    pub scale: f32,
    pub rise: f32,
    pub age: f32,
    /// Vertical bob displacement when waves, rain, or sheltering fish nudge the lily pad.
    pub bob: f32,
    pub bob_vel: f32,
    pub pulse: f32,
    /// 0..1 lotus fullness awakened by Face 4's Sunbeam Hearth.
    pub bloom: f32,
    pub has_lily_pad: bool,
}

impl PondHabitat {
    #[must_use]
    pub fn lily_model_matrix(&self, time: f32) -> Mat4 {
        let ease = ease_out_back(self.rise);
        let bloom_scale = 0.92 + self.bloom * 0.22;
        let s = (self.scale * bloom_scale * ease.max(0.02)).max(0.02);
        let phase = self.pos_xz.x * 1.3 + self.pos_xz.y * 1.9;
        let gentle_bob = (time * 1.45 + phase).sin() * 0.015;
        let tilt_x = (time * 1.1 + phase).sin() * 0.035 + self.bob * 0.18;
        let tilt_z = (time * 0.9 + phase * 1.4).cos() * 0.035;
        let rot = Quat::from_rotation_y(self.yaw + (time * 0.18 + phase).sin() * 0.08)
            * Quat::from_rotation_x(tilt_x)
            * Quat::from_rotation_z(tilt_z);
        // Emerge smoothly from just below into its floating rest beneath the water-skin.
        let emerge_y = (1.0 - self.rise.clamp(0.0, 1.0)) * -0.45;
        Mat4::from_scale_rotation_translation(
            Vec3::splat(s),
            rot,
            Vec3::new(
                self.pos_xz.x,
                (LILY_PAD_Y + gentle_bob + self.bob + emerge_y).min(-0.07),
                self.pos_xz.y,
            ),
        )
    }

    #[must_use]
    pub fn kelp_model_matrix(&self) -> Mat4 {
        let ease = ease_out_back(self.rise);
        let s = (self.scale * ease.max(0.02)).max(0.02);
        let rot = Quat::from_rotation_y(self.yaw + 0.7);
        let kelp_xz = self.pos_xz + self.kelp_offset_xz;
        let floor_y = bed_y(kelp_xz);
        // Stretch kelp gracefully in deeper water so reeds still sway up visibly from the bed.
        let depth_stretch = ((-floor_y) / 2.4).clamp(0.85, 1.85);
        Mat4::from_scale_rotation_translation(
            Vec3::new(s, s * depth_stretch * (0.35 + 0.65 * self.rise), s),
            rot,
            Vec3::new(kelp_xz.x, floor_y, kelp_xz.y),
        )
    }

    #[must_use]
    pub fn kelp_anim_params(&self, time: f32, extra_current: f32) -> [f32; 4] {
        let phase = time * (1.45 + extra_current * 1.1) + self.pos_xz.x * 0.9 + self.pos_xz.y * 1.3;
        let amp = 0.075 + self.pulse * 0.065 + extra_current * 0.095;
        [phase, amp, 2.2, 3.0]
    }
}

/// Tiny faceted air bubble rising through the pond until it clings briefly and pops under the surface.
#[derive(Clone, Copy, Debug, Default)]
pub struct PondBubble {
    pub pos: Vec3,
    pub rise_speed: f32,
    pub radius: f32,
    pub wobble_seed: f32,
    pub age: f32,
    pub glass_cling: f32,
    pub active: bool,
}

impl PondBubble {
    #[must_use]
    pub fn model_matrix(&self, time: f32) -> Mat4 {
        let appear = (self.age / 0.10).clamp(0.0, 1.0);
        let flatten = if self.glass_cling > 0.0 {
            1.0 + self.glass_cling * 2.2
        } else {
            1.0
        };
        let r = self.radius * appear;
        let rot = Quat::from_rotation_y(time * 1.2 + self.wobble_seed * 6.0);
        Mat4::from_scale_rotation_translation(
            Vec3::new(r * flatten, r / flatten.sqrt(), r * flatten),
            rot,
            self.pos,
        )
    }
}

/// Expanding underwater/under-surface ripple ring.
///
/// `kind`: `0` = splash / rain / current / sonar reply (cobalt), `1` = food dinner-bell / hearth (vermilion),
/// `2` = Face-6 Deep Bell / Spiral Basin call wave (double-plate).
#[derive(Clone, Copy, Debug, Default)]
pub struct PondRipple {
    pub origin_xz: Vec2,
    pub age: f32,
    pub max_age: f32,
    pub speed: f32,
    pub strength: f32,
    pub kind: u8,
    pub prev_radius: f32,
    pub echo_count: u8,
    pub active: bool,
}

/// Complete autonomous mystery pond ecosystem beneath the water-skin, mediated by the Portal Die.
#[derive(Debug)]
pub struct WorldState {
    pub creatures: Vec<PondCreature>,
    pub pellets: [FoodPellet; MAX_PELLETS],
    pellet_cursor: usize,
    pub habitats: Vec<PondHabitat>,
    pub bubbles: [PondBubble; MAX_BUBBLES],
    bubble_cursor: usize,
    pub pond_ripples: [PondRipple; MAX_POND_RIPPLES],
    ripple_cursor: usize,
    /// Last settled face (1..=6, or 0 before first roll) used to tint the settle halo & detect opposite-face harmony.
    pub last_settled_face: u8,
    /// Decaying 0..1 celebratory camera breath when the Deep Bell rings, Mirror Window opens, or a Spiral Basin awakens.
    pub camera_awe: f32,
    /// Decaying 0..1 excitement across the pond right after food is offered.
    pub feeding_excitement: f32,
    /// Invisible water calmness (`0.0` agitated by frantic tapping .. `1.0` crystal-clear stillness).
    pub calmness: f32,
    /// Nearest Spiral Basin weird attractor to the die.
    pub active_basin: SpiralBasin,
    /// Smooth `0..1` stillness accumulation while the die rests inside `active_basin`'s Quiet Eye.
    pub basin_eye_charge: f32,
    /// Decaying `0..1` luminous bloom emitted when a Spiral Basin awakens.
    pub basin_awakening_pulse: f32,

    // === PORTAL FIELD STATES (TRANSMITTED ACROSS THE WATER-SKIN BY FACES 2..5 & OPPOSITE HARMONY) ===
    /// Face 2: Active Twin Current portal eddy (`0..1` decaying strength).
    pub current_center_xz: Vec2,
    pub current_dir: Vec2,
    pub current_strength: f32,
    /// Face 3: Active Ink Rain shower timer (`> 0` while droplets patter onto the surface).
    pub rain_center_xz: Vec2,
    pub rain_timer: f32,
    rain_drop_accum: f32,
    /// Face 4: Active Sunbeam Hearth warm caustic pool (`0..1` decaying glow).
    pub hearth_center_xz: Vec2,
    pub hearth_glow: f32,
    /// Face 5: Active Mirror Window clarity aperture (`0..1` decaying glass-clarity window).
    pub clarity_center_xz: Vec2,
    pub clarity_window: f32,
    /// Decaying `0..1` shimmer when opposite faces (`prev + face == 7`) land in sequence.
    pub resonance_pulse: f32,

    // === TWO-WAY PORTAL PUSHBACK (CREATURES BRUSHING THE UNDERSIDE OF THE RESTING DIE) ===
    under_nudge_y: f32,
    under_nudge_vel_y: f32,
    under_nudge_tilt: Vec2,
    under_nudge_tilt_vel: Vec2,
    under_nudge_audio_cooldown: f32,

    /// Total settled rolls that have resonated through the portal.
    pub total_creations: u64,
    next_creature_id: u64,
    elapsed_time: f32,
    last_tap_time: f32,
    basin_bubble_timer: f32,
    awakened_basins: Vec<u64>,
    populated_cells: Vec<(i32, i32)>,
    prng_state: u64,
    eat_audio_cooldown: f32,
    startle_audio_cooldown: f32,
}

impl WorldState {
    #[must_use]
    pub fn new() -> Self {
        let mut world = Self {
            creatures: Vec::with_capacity(MAX_CREATURES),
            pellets: [FoodPellet::default(); MAX_PELLETS],
            pellet_cursor: 0,
            habitats: Vec::with_capacity(MAX_HABITATS),
            bubbles: [PondBubble::default(); MAX_BUBBLES],
            bubble_cursor: 0,
            pond_ripples: [PondRipple::default(); MAX_POND_RIPPLES],
            ripple_cursor: 0,
            last_settled_face: 0,
            camera_awe: 0.0,
            feeding_excitement: 0.0,
            calmness: 0.68,
            active_basin: nearest_basin(Vec2::ZERO),
            basin_eye_charge: 0.0,
            basin_awakening_pulse: 0.0,
            current_center_xz: Vec2::ZERO,
            current_dir: Vec2::X,
            current_strength: 0.0,
            rain_center_xz: Vec2::ZERO,
            rain_timer: 0.0,
            rain_drop_accum: 0.0,
            hearth_center_xz: Vec2::ZERO,
            hearth_glow: 0.0,
            clarity_center_xz: Vec2::ZERO,
            clarity_window: 0.0,
            resonance_pulse: 0.0,
            under_nudge_y: 0.0,
            under_nudge_vel_y: 0.0,
            under_nudge_tilt: Vec2::ZERO,
            under_nudge_tilt_vel: Vec2::ZERO,
            under_nudge_audio_cooldown: 0.0,
            total_creations: 0,
            next_creature_id: 1,
            elapsed_time: 0.0,
            last_tap_time: -10.0,
            basin_bubble_timer: 0.0,
            awakened_basins: Vec::new(),
            populated_cells: Vec::new(),
            prng_state: 0x51A7_9E37_4B2C_1D0F,
            eat_audio_cooldown: 0.0,
            startle_audio_cooldown: 0.0,
        };
        world.sync_native_ecology(Vec2::ZERO);
        world
    }

    /// Packed Mirror Window & Resonance shader uniform: `[clarity_x, clarity_z, clarity_window, resonance_pulse]`.
    #[must_use]
    pub const fn portal_clarity_uniform(&self) -> [f32; 4] {
        [
            self.clarity_center_xz.x,
            self.clarity_center_xz.y,
            self.clarity_window,
            self.resonance_pulse,
        ]
    }

    /// Packed Sunbeam Hearth & Ink Rain shader uniform: `[hearth_x, hearth_z, hearth_glow, rain_norm]`.
    #[must_use]
    pub fn portal_hearth_uniform(&self) -> [f32; 4] {
        [
            self.hearth_center_xz.x,
            self.hearth_center_xz.y,
            self.hearth_glow,
            (self.rain_timer / RAIN_DURATION).clamp(0.0, 1.0),
        ]
    }

    /// Packed Twin Current shader uniform: `[current_x, current_z, dir_x * strength, dir_z * strength]`.
    #[must_use]
    pub fn portal_current_uniform(&self) -> [f32; 4] {
        [
            self.current_center_xz.x,
            self.current_center_xz.y,
            self.current_dir.x * self.current_strength,
            self.current_dir.y * self.current_strength,
        ]
    }

    /// Vertical meniscus lift imparted to the resting die by creatures brushing beneath the water-skin.
    #[must_use]
    pub const fn under_nudge_lift(&self) -> f32 {
        self.under_nudge_y
    }

    /// Gentle surface-normal tilt `(nx, nz)` imparted to the resting die by creatures brushing beneath it.
    #[must_use]
    pub const fn under_nudge_tilt(&self) -> Vec2 {
        self.under_nudge_tilt
    }

    /// Gentle horizontal portal current velocity at `pos_xz` (from Face 2's Twin Current).
    #[must_use]
    pub fn portal_current_flow(&self, pos_xz: Vec2) -> Vec2 {
        if self.current_strength < 0.01 {
            return Vec2::ZERO;
        }
        let rel = pos_xz - self.current_center_xz;
        let d = rel.length();
        let falloff = (-(d * d) / (7.5 * 7.5)).exp() * self.current_strength;
        if falloff < 0.005 {
            return Vec2::ZERO;
        }
        // Twin-vortex swirl combined with a directional silk-stream along the 2-pip diagonal!
        let perp = Vec2::new(-self.current_dir.y, self.current_dir.x);
        let side = if rel.dot(perp) >= 0.0 { 1.0 } else { -1.0 };
        let tang = if d > 0.15 {
            Vec2::new(-rel.y, rel.x) / d * side
        } else {
            Vec2::ZERO
        };
        (self.current_dir * 1.15 + tang * 0.65) * falloff
    }

    /// Subtle silk-drift applied to the resting die itself when riding Face 2's Twin Current.
    #[must_use]
    pub fn portal_die_drift(&self, die_xz: Vec2) -> Vec2 {
        self.portal_current_flow(die_xz) * 0.18
    }

    /// Local current intensity around a habitat for expressive swaying kelp reeds.
    #[must_use]
    pub fn habitat_current_boost(&self, pos_xz: Vec2) -> f32 {
        self.portal_current_flow(pos_xz).length().clamp(0.0, 1.0)
    }

    /// Records a user tap/roll cadence event: rapid impatient tapping briefly stirs the water,
    /// while unhurried single rolls leave the water-skin serene and receptive.
    pub fn on_user_tap(&mut self) {
        let since_last = self.elapsed_time - self.last_tap_time;
        self.last_tap_time = self.elapsed_time;
        let agitation = if since_last < 0.55 {
            0.24
        } else if since_last < 1.35 {
            0.12
        } else {
            0.05
        };
        self.calmness = (self.calmness - agitation).clamp(0.08, 1.0);
        // Rapid taps interrupt stillness accumulation inside a Quiet Eye.
        if since_last < 0.85 {
            self.basin_eye_charge *= 0.45;
        }
    }

    /// Collects up to `MAX_SURFACE_DIMPLES` creatures currently brushing near the underside of the
    /// water-skin so the surface shader can render delicate meniscus bulges right above their backs.
    /// Each entry is `[world_x, world_z, strength (0..1), radius]`.
    #[must_use]
    pub fn surface_dimples(&self, focus_xz: Vec2) -> [[f32; 4]; MAX_SURFACE_DIMPLES] {
        let mut out = [[0.0_f32; 4]; MAX_SURFACE_DIMPLES];
        let mut candidates: Vec<(f32, [f32; 4])> = Vec::new();
        for c in &self.creatures {
            // Only near-surface swimmers visibly dimple the underside of the water-skin.
            let depth_cutoff = if c.kind == CreatureKind::Leviathan {
                -1.15
            } else {
                -0.82
            };
            if c.pos.y < depth_cutoff {
                continue;
            }
            let cxz = Vec2::new(c.pos.x, c.pos.z);
            let dist_sq = cxz.distance_squared(focus_xz);
            if dist_sq > 144.0 {
                continue;
            }
            let span = (-depth_cutoff - 0.22).max(0.35);
            let proximity = ((c.pos.y - depth_cutoff) / span).clamp(0.0, 1.0);
            let calm_boost = 0.65 + self.calmness * 0.45 + self.clarity_window * 0.25;
            let strength = (proximity * proximity * calm_boost * c.emerge).clamp(0.0, 1.0);
            if strength < 0.04 {
                continue;
            }
            let radius = match c.kind {
                CreatureKind::Leviathan => 1.05 * c.growth,
                CreatureKind::Turtle => 0.56 * c.growth,
                CreatureKind::Koi => 0.52 * c.growth,
                CreatureKind::Minnow => 0.34 * c.growth,
            };
            candidates.push((strength, [cxz.x, cxz.y, strength, radius]));
        }
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (slot, (_, item)) in candidates.into_iter().take(MAX_SURFACE_DIMPLES).enumerate() {
            out[slot] = item;
        }
        out
    }

    /// Streams autonomous native pond regions around `die_xz` so every sunlit shelf, drop-off,
    /// and deep Spiral Basin already belongs to its own inhabitants before the die ever arrives.
    fn sync_native_ecology(&mut self, die_xz: Vec2) {
        let (cell_x, cell_z) = cell_coords(die_xz);

        // Hydrate the die's current macro-cell and any adjacent cell whose center/basin is approaching.
        for dz in -1..=1 {
            for dx in -1..=1 {
                let cell = (cell_x + dx, cell_z + dz);
                if self.populated_cells.contains(&cell) {
                    continue;
                }
                let basin = basin_in_cell(cell.0, cell.1);
                let cell_center = Vec2::new(
                    cell.0 as f32 * BASIN_CELL_SIZE,
                    cell.1 as f32 * BASIN_CELL_SIZE,
                );
                let near_cell = (dx == 0 && dz == 0)
                    || die_xz.distance(basin.center) < 23.5
                    || die_xz.distance(cell_center) < 24.5;
                if near_cell {
                    self.hydrate_region(cell);
                }
            }
        }

        // Gently retire distant unbonded creatures (> 30 units away) when approaching population cap
        // so wandering infinitely never freezes out fresh regions, while bonded companions stay loyal!
        if self.creatures.len() > MAX_CREATURES - 10 {
            self.creatures.retain(|c| {
                let d = Vec2::new(c.pos.x, c.pos.z).distance(die_xz);
                d < 30.0 || c.die_affinity >= 0.62
            });
            self.populated_cells.retain(|&cell| {
                self.creatures.iter().any(|c| c.home_cell == cell)
                    || self.habitats.iter().any(|h| h.cell == cell)
            });
        }
        if self.habitats.len() > MAX_HABITATS - 4 {
            self.habitats
                .retain(|h| h.pos_xz.distance(die_xz) < 32.0 || h.bloom > 0.72);
        }
    }

    /// Deterministically populates one autonomous pond region `(cx, cz)` according to its bathymetry.
    #[expect(
        clippy::too_many_lines,
        reason = "pre-existing regional ecology hydration; slated for decomposition"
    )]
    fn hydrate_region(&mut self, cell: (i32, i32)) {
        self.populated_cells.push(cell);
        let (cx, cz) = cell;
        let basin = basin_in_cell(cx, cz);

        if cx == 0 && cz == 0 {
            // === STARTING SUNLIT SHALLOWS + FIRST SPIRAL BASIN (8.6, -7.8) ===
            // Native starter Koi cruising the sunlit shelf right beneath the opening camera.
            self.spawn_native_creature(
                CreatureKind::Koi,
                Vec3::new(-1.35, -0.88, 0.72),
                Vec2::new(-0.8, 0.4),
                cell,
                0.35,
                0.96,
                1.0,
            );
            self.spawn_native_creature(
                CreatureKind::Koi,
                Vec3::new(1.95, -0.96, 1.35),
                Vec2::new(1.2, 0.8),
                cell,
                2.75,
                1.04,
                1.0,
            );
            // Drop-off patrolling Koi near the transition toward the first Spiral Basin.
            self.spawn_native_creature(
                CreatureKind::Koi,
                Vec3::new(4.95, -1.12, -4.45),
                Vec2::new(5.2, -4.8),
                cell,
                -0.65,
                1.02,
                1.0,
            );

            // Cohesive native Minnow school darting through the bright shallow quadrant.
            for (k, &(mx, my, mz, mh, ms)) in [
                (1.15, -0.74, -0.82, 2.45, 1.12),
                (1.48, -0.82, -0.52, 2.65, 1.04),
                (0.88, -0.68, -1.15, 2.25, 1.16),
                (1.72, -0.78, -0.96, 2.55, 1.08),
            ]
            .iter()
            .enumerate()
            {
                let _ = k;
                self.spawn_native_creature(
                    CreatureKind::Minnow,
                    Vec3::new(mx, my, mz),
                    Vec2::new(1.2, -0.9),
                    cell,
                    mh,
                    ms,
                    1.0,
                );
            }

            // Two native Pond Turtles: one wandering the drop-off approach, one guarding the Spiral Basin eye.
            self.spawn_native_creature(
                CreatureKind::Turtle,
                Vec3::new(3.65, -0.92, -2.85),
                Vec2::new(4.0, -3.2),
                cell,
                -0.45,
                0.98,
                1.0,
            );
            self.spawn_native_creature(
                CreatureKind::Turtle,
                Vec3::new(basin.center.x - 1.35, -1.15, basin.center.y + 1.10),
                basin.center,
                cell,
                0.85,
                1.06,
                1.0,
            );

            // Solitary ancient Leviathan already dwelling deep inside the first Spiral Basin!
            let deep_y = (bed_y(basin.center) + 1.15).clamp(-4.8, -2.6);
            self.spawn_native_creature(
                CreatureKind::Leviathan,
                Vec3::new(basin.center.x + 0.85, deep_y, basin.center.y - 0.55),
                basin.center,
                cell,
                1.2,
                1.08,
                1.0,
            );

            // Native Lily Pad & Kelp sanctuaries framing the sunlit shelf and basin rim collar.
            for &(hx, hz, kx, kz, yaw, scale, bloom) in &[
                (
                    -1.75_f32, -1.35_f32, 0.42_f32, 0.35_f32, 0.65_f32, 0.94_f32, 0.32_f32,
                ),
                (2.25, 1.85, -0.38, 0.34, 2.25, 1.02, 0.26),
                (3.85, -5.85, 0.45, -0.30, -0.85, 0.96, 0.24),
            ] {
                self.push_habitat_capped(
                    PondHabitat {
                        pos_xz: Vec2::new(hx, hz),
                        kelp_offset_xz: Vec2::new(kx, kz),
                        cell,
                        yaw,
                        scale,
                        rise: 1.0,
                        age: 5.0,
                        bob: 0.0,
                        bob_vel: 0.0,
                        pulse: 0.0,
                        bloom,
                        has_lily_pad: true,
                    },
                    Vec2::ZERO,
                );
            }
            return;
        }

        // === PROCEDURAL INFINITE POND MACRO-REGION (cx, cz) ===
        // 1. Solitary ancient Leviathan natively dwelling deep inside this region's Spiral Basin.
        let lev_ang = region_hash(cx, cz, 11) * std::f32::consts::TAU;
        let lev_xz = basin.center + Vec2::new(lev_ang.cos(), -lev_ang.sin()) * 1.1;
        let lev_y = (bed_y(lev_xz) + 1.15).clamp(-5.0, -2.5);
        self.spawn_native_creature(
            CreatureKind::Leviathan,
            Vec3::new(lev_xz.x, lev_y, lev_xz.y),
            basin.center,
            cell,
            lev_ang + 1.4,
            0.98 + region_hash(cx, cz, 12) * 0.16,
            0.0,
        );

        // 2. Guardian Pond Turtle near the Spiral Basin's rim.
        let turt_ang = region_hash(cx, cz, 21) * std::f32::consts::TAU;
        let turt_r = basin.eye_radius * (1.1 + region_hash(cx, cz, 22) * 1.2);
        let turt_xz = basin.center + Vec2::new(turt_ang.cos(), -turt_ang.sin()) * turt_r;
        self.spawn_native_creature(
            CreatureKind::Turtle,
            Vec3::new(turt_xz.x, -0.95, turt_xz.y),
            basin.center,
            cell,
            turt_ang + 0.9,
            0.92 + region_hash(cx, cz, 23) * 0.16,
            0.0,
        );

        // 3. Pair of regional Calico Koi cruising the shelf rim outside the basin.
        for k in 0..2u32 {
            let a = region_hash(cx, cz, 30 + k * 3) * std::f32::consts::TAU;
            let r = basin.eye_radius * (2.6 + region_hash(cx, cz, 31 + k * 3) * 1.9);
            let k_xz = basin.center + Vec2::new(a.cos(), -a.sin()) * r;
            self.spawn_native_creature(
                CreatureKind::Koi,
                Vec3::new(k_xz.x, -0.92, k_xz.y),
                k_xz,
                cell,
                a + 1.5,
                0.90 + region_hash(cx, cz, 32 + k * 3) * 0.18,
                0.0,
            );
        }

        // 4. Native school of 3 Minnows in the region's sunlit shallow flank.
        let shoal_ang = region_hash(cx, cz, 40) * std::f32::consts::TAU;
        let shoal_center =
            basin.center + Vec2::new(shoal_ang.cos(), -shoal_ang.sin()) * (basin.eye_radius * 3.9);
        for m in 0..3u32 {
            let ma = shoal_ang + (m as f32 - 1.0) * 0.65;
            let m_xz = shoal_center + Vec2::new(ma.cos(), -ma.sin()) * (0.45 + m as f32 * 0.25);
            self.spawn_native_creature(
                CreatureKind::Minnow,
                Vec3::new(m_xz.x, -0.74 - m as f32 * 0.05, m_xz.y),
                shoal_center,
                cell,
                ma,
                1.05 + region_hash(cx, cz, 42 + m) * 0.18,
                0.0,
            );
        }

        // 5. Two native Lily Pad & Kelp sanctuaries anchored on the shallower rim collar.
        for h in 0..2u32 {
            let ha = region_hash(cx, cz, 50 + h * 4) * std::f32::consts::TAU;
            let hr = basin.eye_radius * (3.0 + region_hash(cx, cz, 51 + h * 4) * 1.4);
            let spot = basin.center + Vec2::new(ha.cos(), -ha.sin()) * hr;
            if depth_norm(spot) < 0.56 {
                let ka = region_hash(cx, cz, 52 + h * 4) * std::f32::consts::TAU;
                self.push_habitat_capped(
                    PondHabitat {
                        pos_xz: spot,
                        kelp_offset_xz: Vec2::new(ka.cos(), -ka.sin()) * 0.44,
                        cell,
                        yaw: region_hash(cx, cz, 53 + h * 4) * std::f32::consts::TAU,
                        scale: 0.88 + region_hash(cx, cz, 54 + h * 4) * 0.24,
                        rise: 1.0,
                        age: 4.0,
                        bob: 0.0,
                        bob_vel: 0.0,
                        pulse: 0.0,
                        bloom: 0.20 + region_hash(cx, cz, 55 + h * 4) * 0.20,
                        has_lily_pad: true,
                    },
                    basin.center,
                );
            }
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.prng_state = self
            .prng_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.prng_state >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn rand_range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_rand()
    }

    /// Number of currently active uneaten food pellets in the pond.
    #[must_use]
    pub fn active_pellet_count(&self) -> usize {
        self.pellets.iter().filter(|p| p.active).count()
    }

    /// Local pond life richness around `pos_xz` (0..1) so the camera breathes out gently
    /// as native creatures gather around the portal.
    #[must_use]
    pub fn local_richness(&self, pos_xz: Vec2) -> f32 {
        let mut score = 0.0_f32;
        for c in &self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
            if d < 5.8 {
                let w = match c.kind {
                    CreatureKind::Leviathan => 0.28,
                    CreatureKind::Turtle => 0.14,
                    CreatureKind::Koi => 0.12,
                    CreatureKind::Minnow => 0.06,
                };
                score += (1.0 - d / 5.8) * w;
            }
        }
        for h in &self.habitats {
            let d = h.pos_xz.distance(pos_xz);
            if d < 5.5 {
                score += (1.0 - d / 5.5) * 0.11;
            }
        }
        let pellet_bonus = (self.active_pellet_count() as f32 * 0.05).min(0.24);
        let portal_bonus = (self.clarity_window * 0.16 + self.hearth_glow * 0.12).min(0.22);
        (score + pellet_bonus + portal_bonus).clamp(0.0, 1.0)
    }

    /// Called whenever the die bounces onto the water-skin; vibrates the pond underneath!
    pub fn on_die_impact(&mut self, impact_pos: Vec3, intensity: f32) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let hit_xz = Vec2::new(impact_pos.x, impact_pos.z);

        if intensity > 0.24 {
            self.spawn_pond_ripple(hit_xz, 0, 2.3 + intensity * 1.1, 1.1, intensity * 0.72);
            if intensity > 0.45 {
                let r = self.rand_range(0.04, 0.065);
                self.spawn_bubble(Vec3::new(hit_xz.x, -0.35, hit_xz.y), r);
            }
        }

        // Bob nearby lily pads gently when the water-skin vibrates.
        for h in &mut self.habitats {
            let d = h.pos_xz.distance(hit_xz);
            if d < 3.2 {
                let falloff = 1.0 - d / 3.2;
                h.bob_vel -= falloff * intensity * 0.95;
                h.pulse = h.pulse.max(falloff * intensity * 0.65);
            }
        }

        // Briefly startle very close non-feeding creatures so they twitch/dart,
        // then circle back curiously to see what crossed the surface!
        let mut startled = 0u8;
        if intensity > 0.30 {
            for c in &mut self.creatures {
                if c.mood == CreatureMood::Feeding
                    || c.mood == CreatureMood::Summoned
                    || c.startle_cooldown > 0.0
                {
                    continue;
                }
                let c_xz = Vec2::new(c.pos.x, c.pos.z);
                let delta = c_xz - hit_xz;
                let dist = delta.length();
                let startle_r = if c.kind == CreatureKind::Leviathan {
                    0.95
                } else {
                    1.65
                };
                if dist < startle_r {
                    let away = if dist > 1e-3 { delta / dist } else { Vec2::X };
                    let burst = match c.kind {
                        CreatureKind::Minnow => 2.5,
                        CreatureKind::Koi => 1.8,
                        CreatureKind::Turtle => 0.85,
                        CreatureKind::Leviathan => 0.75,
                    };
                    c.vel.x += away.x * burst * intensity;
                    c.vel.z += away.y * burst * intensity;
                    c.vel.y -= 0.45 * intensity;
                    c.mood = CreatureMood::Startled;
                    c.mood_timer = 0.36;
                    c.startle_cooldown = 0.85;
                    startled = startled.saturating_add(1);
                }
            }
        }

        if startled > 0 && self.startle_audio_cooldown <= 0.0 {
            self.startle_audio_cooldown = 0.45;
            events.push(WorldEvent::CreatureStartled { count: startled });
        }

        events
    }

    /// Invoked whenever the die finishes rolling and settles flat on `face` (1..=6).
    ///
    /// **Portal Law:** The die never spawns creatures. Instead, each face opens a distinct
    /// transmission across the membrane between our world above and theirs below, paired along
    /// opposite faces summing to 7:
    /// - `1 ↔ 6`: Vermilion Offering ↔ The Deep Bell (Sonar & Summons)
    /// - `2 ↔ 5`: Twin Current (Vortex/Drift) ↔ Mirror Window (Clarity & Stillness)
    /// - `3 ↔ 4`: Ink Rain (Play/Shelter) ↔ Sunbeam Hearth (Warmth/Lotus Bloom)
    #[expect(
        clippy::too_many_lines,
        reason = "pre-existing 6-face portal settlement dispatcher; slated for decomposition"
    )]
    pub fn on_die_settled(
        &mut self,
        face: u8,
        die_pos: Vec3,
        yaw: f32,
        travel_dir: Vec2,
    ) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let pos_xz = Vec2::new(die_pos.x, die_pos.z);
        let prev_face = self.last_settled_face;
        self.last_settled_face = face;
        self.total_creations += 1;

        // Detect opposite-face cross-portal harmony (`1↔6`, `2↔5`, `3↔4`).
        let opposite_axis: Option<u8> = if prev_face != 0 && prev_face + face == 7 {
            let low = prev_face.min(face);
            Some(low)
        } else {
            None
        };
        if let Some(axis) = opposite_axis {
            self.resonance_pulse = 1.0;
            events.push(WorldEvent::PortalResonance { axis });
        }

        let local_depth = depth_norm(pos_xz);

        let effect_count: u8 = match face {
            // === FACE 1 (VERMILION ACE): VERMILION OFFERING ===
            // Drops 7 buoyant vermilion crumbs through the meniscus; in deep water a few sink
            // deeper so abyssal inhabitants can sense the offering too.
            1 => {
                self.drop_food_cluster(pos_xz, 7, yaw, local_depth);
                self.spawn_pond_ripple(pos_xz, 1, 3.2, 2.0, 1.0);
                if opposite_axis == Some(1) {
                    // Bell -> Offering harmony: wider vermilion scent wave!
                    self.spawn_pond_ripple(pos_xz, 1, 4.4, 2.4, 1.05);
                }
                self.feeding_excitement = 1.0;
                self.camera_awe = (self.camera_awe + 0.34).min(1.0);
                for _ in 0..5 {
                    let ox = self.rand_range(-0.45, 0.45);
                    let oz = self.rand_range(-0.45, 0.45);
                    let r = self.rand_range(0.045, 0.075);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, -0.45, pos_xz.y + oz), r);
                }
                let wake_r = if opposite_axis == Some(1) { 14.5 } else { 10.5 };
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < wake_r {
                        c.die_affinity = (c.die_affinity + 0.16).min(1.0);
                        c.pulse = c.pulse.max(0.65);
                        if c.mood == CreatureMood::Startled || c.mood == CreatureMood::Sheltering {
                            c.mood = CreatureMood::Cruise;
                            c.mood_timer = 0.0;
                        }
                    }
                }
                7
            }

            // === FACE 2: TWIN CURRENT (PORTAL VORTEX & SILK STREAM) ===
            // Presses a swirling directional eddy along the 2-pip diagonal, sweeping petals,
            // bubbles, and distant swimmers into graceful currents past the portal.
            2 => {
                let diag = yaw + std::f32::consts::FRAC_PI_4;
                let diag_dir = Vec2::new(diag.cos(), -diag.sin());
                let stream_dir = if travel_dir.length_squared() > 0.04 {
                    (diag_dir * 0.62 + travel_dir.normalize() * 0.38).normalize_or(diag_dir)
                } else {
                    diag_dir
                };
                self.current_center_xz = pos_xz;
                self.current_dir = stream_dir;
                self.current_strength = if opposite_axis == Some(2) { 1.15 } else { 1.0 };

                // Twin opposing cobalt swirl ripples anchored on the 2-pip diagonal.
                for side in [-1.0_f32, 1.0] {
                    let off = diag_dir * (side * 0.42);
                    self.spawn_pond_ripple(pos_xz + off, 0, 2.9, 1.75, 0.92);
                }
                for i in 0..6 {
                    let a = diag + (i as f32) * (std::f32::consts::TAU / 6.0);
                    let r_off = 0.35 + (i as f32) * 0.08;
                    let r = self.rand_range(0.038, 0.068);
                    self.spawn_bubble(
                        Vec3::new(
                            pos_xz.x + a.cos() * r_off,
                            -0.68,
                            pos_xz.y - a.sin() * r_off,
                        ),
                        r,
                    );
                }
                // Gently stir nearby habitats & draw distant swimmers into the sweeping current.
                let mut stirred = 0u8;
                for h in &mut self.habitats {
                    let d = h.pos_xz.distance(pos_xz);
                    if d < 6.5 {
                        h.bob_vel -= (1.0 - d / 6.5) * 0.72;
                        h.pulse = h.pulse.max(0.55);
                    }
                }
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < 13.0 {
                        let boost = (1.0 - d / 13.0) * 1.15;
                        c.vel.x += stream_dir.x * boost;
                        c.vel.z += stream_dir.y * boost;
                        c.pulse = c.pulse.max(0.45);
                        if d > 3.2 && c.mood == CreatureMood::Cruise {
                            c.die_affinity = (c.die_affinity + 0.08).min(1.0);
                        }
                        stirred = stirred.saturating_add(1);
                    }
                }
                stirred.max(2)
            }

            // === FACE 3: INK RAIN (PLAYFUL SURFACE SHOWER) ===
            // Patters delicate droplets across the water-skin for ~3.2s: sprightly minnows
            // dart up to chase refracted light glints while shy koi & turtles shelter under lily pads!
            3 => {
                self.rain_center_xz = pos_xz;
                self.rain_timer = RAIN_DURATION;
                self.rain_drop_accum = 0.0;
                // Three crisp opening droplet ripples along the 3-pip diagonal.
                let diag = yaw + std::f32::consts::FRAC_PI_4;
                let diag_dir = Vec2::new(diag.cos(), -diag.sin());
                for step in [-1.0_f32, 0.0, 1.0] {
                    let drop_xz = pos_xz + diag_dir * (step * 0.62);
                    self.spawn_pond_ripple(drop_xz, 0, 2.5, 1.05, 0.78);
                    let r = self.rand_range(0.035, 0.055);
                    self.spawn_bubble(Vec3::new(drop_xz.x, -0.32, drop_xz.y), r);
                }

                let mut reacted = 0u8;
                for c in &mut self.creatures {
                    let cxz = Vec2::new(c.pos.x, c.pos.z);
                    let d = cxz.distance(pos_xz);
                    if c.mood == CreatureMood::Feeding || c.mood == CreatureMood::Summoned {
                        continue;
                    }
                    if c.kind == CreatureKind::Minnow && d < 11.0 {
                        c.mood = CreatureMood::Playful;
                        c.mood_timer = RAIN_DURATION + 0.8;
                        c.pulse = c.pulse.max(0.70);
                        reacted = reacted.saturating_add(1);
                    } else if (c.kind == CreatureKind::Koi || c.kind == CreatureKind::Turtle)
                        && d < 9.5
                    {
                        let has_shelter = self
                            .habitats
                            .iter()
                            .any(|h| h.has_lily_pad && h.pos_xz.distance(cxz) < 8.5);
                        if has_shelter {
                            c.mood = CreatureMood::Sheltering;
                            c.mood_timer = RAIN_DURATION + 1.0;
                            c.pulse = c.pulse.max(0.45);
                            reacted = reacted.saturating_add(1);
                        }
                    }
                }
                reacted.max(3)
            }

            // === FACE 4: SUNBEAM HEARTH (WARMTH, LOTUS BLOOM & BASKING) ===
            // Pours a warm four-cornered pool of sunlit caustics through the portal. Native lily pads
            // bloom open, basking creatures gather peacefully below, and bare sunlit shallows can
            // awaken a dormant native lotus seed in the silt.
            4 => {
                self.hearth_center_xz = pos_xz;
                self.hearth_glow = 1.0;
                // Warm sunlight softly breaks any lingering rain shower.
                self.rain_timer *= 0.25;
                self.spawn_pond_ripple(pos_xz, 1, 2.5, 1.95, 0.82);

                let bloom_boost = if opposite_axis == Some(3) { 0.65 } else { 0.42 };
                let mut bloomed = 0u8;
                let mut nearest_hab_dist = f32::INFINITY;
                let mut pollen_spots: Vec<Vec2> = Vec::new();
                for h in &mut self.habitats {
                    let d = h.pos_xz.distance(pos_xz);
                    nearest_hab_dist = nearest_hab_dist.min(d);
                    if d < 7.8 {
                        h.bloom = (h.bloom + bloom_boost).min(1.0);
                        h.pulse = 1.0;
                        h.bob_vel += 0.35;
                        pollen_spots.push(h.pos_xz);
                        bloomed = bloomed.saturating_add(1);
                    }
                }
                for spot in pollen_spots {
                    for _ in 0..2 {
                        let ox = self.rand_range(-0.35, 0.35);
                        let oz = self.rand_range(-0.35, 0.35);
                        let r = self.rand_range(0.038, 0.062);
                        self.spawn_bubble(Vec3::new(spot.x + ox, -0.52, spot.y + oz), r);
                    }
                }

                // In bare sunlit shallows with no nearby lily pad, warmth awakens a dormant native lotus seed.
                if nearest_hab_dist > 3.1 && local_depth < 0.46 {
                    let spot = self.find_habitat_spot(pos_xz, yaw);
                    let kelp_angle = yaw + self.rand_range(0.8, 2.2);
                    let kelp_offset = Vec2::new(kelp_angle.cos(), -kelp_angle.sin()) * 0.45;
                    let hab_yaw = yaw + self.rand_range(-0.4, 0.4);
                    let hab_scale = self.rand_range(0.90, 1.12);
                    self.push_habitat_capped(
                        PondHabitat {
                            pos_xz: spot,
                            kelp_offset_xz: kelp_offset,
                            cell: cell_coords(spot),
                            yaw: hab_yaw,
                            scale: hab_scale,
                            rise: 0.0,
                            age: 0.0,
                            bob: -0.10,
                            bob_vel: 0.45,
                            pulse: 1.0,
                            bloom: 0.72,
                            has_lily_pad: true,
                        },
                        pos_xz,
                    );
                    bloomed = bloomed.saturating_add(1);
                }

                // Nearby creatures bask warmly in the sunlit portal pool (emerging from rain shelter!).
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < 8.5
                        && c.mood != CreatureMood::Feeding
                        && c.mood != CreatureMood::Summoned
                    {
                        c.mood = CreatureMood::Basking;
                        c.mood_timer = if opposite_axis == Some(3) { 7.5 } else { 5.8 };
                        c.die_affinity = (c.die_affinity + 0.12).min(1.0);
                        c.pulse = c.pulse.max(0.72);
                    }
                }
                if opposite_axis == Some(3) {
                    self.camera_awe = (self.camera_awe + 0.35).min(1.0);
                }
                bloomed.max(1)
            }

            // === FACE 5: MIRROR WINDOW (STILLNESS & DEEP CLARITY) ===
            // Opens a crystal-clear aperture in the water-skin: instantly calms chop, dissolves
            // deep indigo fog beneath the die, and invites shy inhabitants up to dimple the glass.
            5 => {
                self.clarity_center_xz = pos_xz;
                self.clarity_window = 1.0;
                self.calmness = (self.calmness + 0.55).min(1.0);
                self.camera_awe =
                    (self.camera_awe + if opposite_axis == Some(2) { 0.52 } else { 0.30 }).min(1.0);
                self.spawn_pond_ripple(pos_xz, 0, 2.2, 2.1, 0.75);

                // If resting inside a Spiral Basin's Quiet Eye, stillness helps open the threshold.
                let attr = attractor_flow(pos_xz, self.elapsed_time);
                if attr.in_eye > 0.45 {
                    self.basin_eye_charge = (self.basin_eye_charge + 0.36).min(0.96);
                }

                // Ring of delicate slow mineral bubbles rising cleanly around the clear window.
                for i in 0..5 {
                    let a = yaw + (i as f32) * (std::f32::consts::TAU / 5.0);
                    let r = self.rand_range(0.042, 0.066);
                    self.spawn_bubble(
                        Vec3::new(pos_xz.x + a.cos() * 0.55, -0.78, pos_xz.y - a.sin() * 0.55),
                        r,
                    );
                }

                let mut revealed = 0u8;
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < 10.5 && c.mood != CreatureMood::Feeding {
                        c.die_affinity = (c.die_affinity + 0.10).min(1.0);
                        c.pulse = c.pulse.max(0.55);
                        if c.mood == CreatureMood::Cruise || c.mood == CreatureMood::Startled {
                            c.mood = CreatureMood::Curious;
                            c.mood_timer = 4.6;
                        }
                        revealed = revealed.saturating_add(1);
                    }
                }
                revealed.max(1)
            }

            // === FACE 6: THE DEEP BELL (RESONANT SONAR & ANCIENT SUMMONS) ===
            // Strikes a solemn underwater temple-bell through the surface, launching a sweeping
            // double-plate Call Wave. Never spawns a Leviathan—instead echoes back from whoever
            // is already out there in the pond and calls any dwelling Leviathan up from the deep!
            6 => {
                self.spawn_pond_ripple(pos_xz, 2, POND_CALL_SPEED, POND_CALL_MAX_AGE, 1.25);
                self.camera_awe = 1.0;

                let deep_y = (bed_y(pos_xz) + 0.65).clamp(-4.8, -1.65);
                for _ in 0..7 {
                    let ox = self.rand_range(-0.65, 0.65);
                    let oz = self.rand_range(-0.65, 0.65);
                    let y = self.rand_range(deep_y, -0.75);
                    let r = self.rand_range(0.052, 0.088);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, y, pos_xz.y + oz), r);
                }

                // Call any already-dwelling Leviathan (and nearby Turtles) upward toward the portal!
                let summon_r = if opposite_axis == Some(1) { 26.0 } else { 20.0 };
                let mut summoned = 0u8;
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if c.kind == CreatureKind::Leviathan && d < summon_r {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 12.0;
                        c.die_affinity = (c.die_affinity + 0.28).min(1.0);
                        c.pulse = 1.0;
                        summoned = summoned.saturating_add(1);
                    } else if c.kind == CreatureKind::Turtle
                        && d < 12.5
                        && c.mood != CreatureMood::Feeding
                    {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 7.5;
                        c.die_affinity = (c.die_affinity + 0.18).min(1.0);
                        c.pulse = c.pulse.max(0.85);
                        summoned = summoned.saturating_add(1);
                    }
                }
                summoned.max(1)
            }

            _ => 0,
        };

        events.push(WorldEvent::FaceSettled { face, effect_count });
        events
    }

    /// Advances autonomous regional ecology, portal fields, pond creatures, food pellets,
    /// habitats, bubbles, Spiral Basin resonance, two-way nudges, and underwater ripples.
    #[expect(
        clippy::too_many_lines,
        reason = "pre-existing world tick orchestrator; slated for decomposition"
    )]
    pub fn update(
        &mut self,
        dt: f32,
        die_pos: Vec3,
        die_is_resting: bool,
        die_speed: f32,
        table_waves: &[(Vec2, f32, bool)],
    ) -> Vec<WorldEvent> {
        let dt = dt.clamp(0.0, 0.05);
        self.elapsed_time += dt;
        let mut events = Vec::new();
        let die_xz = Vec2::new(die_pos.x, die_pos.z);

        // Keep native regional pond life hydrated seamlessly as the die travels across the pond.
        self.sync_native_ecology(die_xz);

        // Update active Spiral Basin weird attractor & decaying portal fields.
        let die_attr = attractor_flow(die_xz, self.elapsed_time);
        self.active_basin = die_attr.basin;

        self.camera_awe *= (-0.95 * dt).exp();
        if self.camera_awe < 0.004 {
            self.camera_awe = 0.0;
        }
        self.feeding_excitement *= (-0.08 * dt).exp();
        if self.feeding_excitement < 0.004 {
            self.feeding_excitement = 0.0;
        }
        self.basin_awakening_pulse *= (-0.65 * dt).exp();
        if self.basin_awakening_pulse < 0.004 {
            self.basin_awakening_pulse = 0.0;
        }
        self.current_strength *= (-0.28 * dt).exp();
        if self.current_strength < 0.004 {
            self.current_strength = 0.0;
        }
        self.hearth_glow *= (-0.18 * dt).exp();
        if self.hearth_glow < 0.004 {
            self.hearth_glow = 0.0;
        }
        self.clarity_window *= (-0.17 * dt).exp();
        if self.clarity_window < 0.004 {
            self.clarity_window = 0.0;
        }
        self.resonance_pulse *= (-0.55 * dt).exp();
        if self.resonance_pulse < 0.004 {
            self.resonance_pulse = 0.0;
        }

        self.eat_audio_cooldown = (self.eat_audio_cooldown - dt).max(0.0);
        self.startle_audio_cooldown = (self.startle_audio_cooldown - dt).max(0.0);
        self.under_nudge_audio_cooldown = (self.under_nudge_audio_cooldown - dt).max(0.0);

        // Step the damped two-way portal under-surface nudge spring (creatures gently rocking the die).
        let lift_acc = -self.under_nudge_y * 28.0 - self.under_nudge_vel_y * 6.8;
        self.under_nudge_vel_y += lift_acc * dt;
        self.under_nudge_y =
            (self.under_nudge_y + self.under_nudge_vel_y * dt).clamp(-0.025, 0.055);

        let tilt_acc = -self.under_nudge_tilt * 22.0 - self.under_nudge_tilt_vel * 5.8;
        self.under_nudge_tilt_vel += tilt_acc * dt;
        self.under_nudge_tilt += self.under_nudge_tilt_vel * dt;
        if self.under_nudge_tilt.length() > 0.10 {
            self.under_nudge_tilt = self.under_nudge_tilt.normalize() * 0.10;
        }

        // Advance Face-3 Ink Rain droplets pattering onto the water-skin!
        if self.rain_timer > 0.0 {
            self.rain_timer = (self.rain_timer - dt).max(0.0);
            self.rain_drop_accum += dt;
            let drop_interval = 0.19;
            if self.rain_drop_accum >= drop_interval {
                self.rain_drop_accum -= drop_interval;
                let ang = self.rand_range(0.0, std::f32::consts::TAU);
                let rad = self.rand_range(0.45, 3.6);
                let drop_xz = self.rain_center_xz + Vec2::new(ang.cos(), -ang.sin()) * rad;
                self.spawn_pond_ripple(drop_xz, 0, 2.15, 0.78, 0.56);
                let br = self.rand_range(0.030, 0.048);
                self.spawn_bubble(Vec3::new(drop_xz.x, -0.24, drop_xz.y), br);
                // Gently patter nearby lily pads.
                for h in &mut self.habitats {
                    if h.pos_xz.distance(drop_xz) < 1.1 {
                        h.bob_vel -= 0.28;
                    }
                }
                let pitch_norm = self.next_rand();
                events.push(WorldEvent::RainDrop { pitch_norm });
            }
        }

        // Water naturally clarifies when the player slows down and lets rolls breathe.
        let calm_rate = if die_is_resting {
            0.14 + die_attr.in_eye * 0.14 + self.clarity_window * 0.20
        } else {
            0.035
        };
        self.calmness = (self.calmness + calm_rate * dt).clamp(0.08, 1.0);

        // Spiral Basin Quiet Eye stillness awakening & slow mineral-spring bubble columns!
        if die_attr.dist_to_basin < self.active_basin.eye_radius * 2.8 {
            self.basin_bubble_timer -= dt;
            if self.basin_bubble_timer <= 0.0 {
                let rate = if die_attr.in_eye > 0.35 { 0.42 } else { 0.95 };
                self.basin_bubble_timer = rate + self.next_rand() * 0.45;
                let ang = self.next_rand() * std::f32::consts::TAU;
                let ring_r = self.active_basin.eye_radius * (0.55 + self.next_rand() * 0.35);
                let bx = self.active_basin.center.x + ang.cos() * ring_r;
                let bz = self.active_basin.center.y + ang.sin() * ring_r;
                let by = bed_y(Vec2::new(bx, bz)) + 0.25;
                let br = self.rand_range(0.042, 0.072);
                self.spawn_bubble(Vec3::new(bx, by, bz), br);
            }
        }

        let basin_id = self.active_basin.id();
        let already_awakened = self.awakened_basins.contains(&basin_id);
        if die_is_resting && die_attr.in_eye > 0.55 && self.calmness > 0.52 {
            let charge_rate = if already_awakened { 0.16 } else { 0.44 };
            let prev_charge = self.basin_eye_charge;
            self.basin_eye_charge = (self.basin_eye_charge + charge_rate * dt).min(1.0);

            if !already_awakened && prev_charge < 1.0 && self.basin_eye_charge >= 1.0 {
                if self.awakened_basins.len() >= 24 {
                    self.awakened_basins.remove(0);
                }
                self.awakened_basins.push(basin_id);
                self.basin_awakening_pulse = 1.0;
                self.camera_awe = 1.0;
                events.push(WorldEvent::BasinAwakened);

                // Luminous double-plate shimmer bloom from the sunken stone ring!
                self.spawn_pond_ripple(
                    self.active_basin.center,
                    2,
                    POND_CALL_SPEED * 0.85,
                    POND_CALL_MAX_AGE * 1.10,
                    1.15,
                );

                // Ring of rising paper-white bubbles climbing up out of the deep eye.
                let ring_y = bed_y(self.active_basin.center) + 0.30;
                for k in 0..10 {
                    let a = (k as f32 / 10.0) * std::f32::consts::TAU;
                    let r = self.active_basin.eye_radius * 0.72;
                    let bpos = Vec3::new(
                        self.active_basin.center.x + a.cos() * r,
                        ring_y + (k as f32 * 0.14),
                        self.active_basin.center.y + a.sin() * r,
                    );
                    self.spawn_bubble(bpos, 0.068);
                }

                // Awaken and summon this basin's already-dwelling ancient Leviathan up out of the deep!
                // (No spawning out of thin air — it was already waiting below.)
                for c in &mut self.creatures {
                    if c.kind == CreatureKind::Leviathan
                        && Vec2::new(c.pos.x, c.pos.z).distance(self.active_basin.center) < 16.0
                    {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 15.0;
                        c.die_affinity = (c.die_affinity + 0.38).min(1.0);
                        c.pulse = 1.0;
                    }
                }
            }
        } else {
            self.basin_eye_charge = (self.basin_eye_charge - dt * 0.35).max(0.0);
        }

        // 1. Update floating food offerings (drifting softly with spiral & Face-2 portal currents!).
        for i in 0..MAX_PELLETS {
            if !self.pellets[i].active {
                continue;
            }
            let pxz = Vec2::new(self.pellets[i].pos.x, self.pellets[i].pos.z);
            let p_flow = attractor_flow(pxz, self.elapsed_time).flow_xz
                + self.portal_current_flow(pxz) * 1.45;
            let pellet = &mut self.pellets[i];
            pellet.age += dt;
            pellet.pulse *= (-2.8 * dt).exp();
            // Gentle drag in water & buoyancy spring toward `target_depth`.
            let buoy_acc = (pellet.target_depth - pellet.pos.y) * 9.5 - pellet.vel.y * 5.0;
            pellet.vel.y += buoy_acc * dt;
            pellet.vel.x += p_flow.x * 0.85 * dt;
            pellet.vel.z += p_flow.y * 0.85 * dt;
            pellet.vel.x *= (-2.6 * dt).exp();
            pellet.vel.z *= (-2.6 * dt).exp();
            pellet.pos += pellet.vel * dt;
            pellet.pos.y = pellet.pos.y.clamp(bed_y(pxz) + 0.25, -0.14);

            if pellet.age >= pellet.max_age {
                pellet.active = false;
            }
        }

        // 2. Update native habitats (lily pads & swaying kelp) + react to water-skin tap waves.
        for h in &mut self.habitats {
            h.age += dt;
            h.rise = (h.rise + dt * 1.65).min(1.0);
            h.pulse *= (-2.2 * dt).exp();
            // Bloom lingers long after a Sunbeam Hearth warms it, fading only very gently over minutes.
            h.bloom = (h.bloom - dt * 0.004).max(0.20);
            let spring_acc = -h.bob * 22.0 - h.bob_vel * 4.5;
            h.bob_vel += spring_acc * dt;
            h.bob = (h.bob + h.bob_vel * dt).clamp(-0.22, 0.08);
        }

        for &(origin_xz, age, active) in table_waves {
            if !active || age < 0.0 {
                continue;
            }
            let r_now = age * TABLE_WAVE_SPEED;
            let r_prev = ((age - dt).max(0.0)) * TABLE_WAVE_SPEED;
            for h in &mut self.habitats {
                let d = h.pos_xz.distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    h.bob_vel -= 0.65;
                    h.pulse = h.pulse.max(0.70);
                }
            }
            for c in &mut self.creatures {
                let d = Vec2::new(c.pos.x, c.pos.z).distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    c.pulse = c.pulse.max(0.42);
                    // Tapping the water-skin gently grabs curious creatures' attention!
                    c.die_affinity = (c.die_affinity + 0.04).min(1.0);
                }
            }
        }

        // 3. Advance pond ripples & Face-6 Deep Bell living sonar echoes!
        let mut sonar_replies: Vec<Vec2> = Vec::new();
        for rip in &mut self.pond_ripples {
            if !rip.active {
                continue;
            }
            rip.age += dt;
            let cur_r = rip.age * rip.speed;
            let prev_r = rip.prev_radius;
            rip.prev_radius = cur_r;

            if rip.kind == 2 {
                for h in &mut self.habitats {
                    if h.age < 0.25 {
                        continue;
                    }
                    let d = h.pos_xz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        h.pulse = 1.0;
                        h.bob_vel -= 0.55;
                        if rip.echo_count < 8 {
                            rip.echo_count += 1;
                            events.push(WorldEvent::PondCallEcho {
                                step: rip.echo_count,
                            });
                        }
                    }
                }
                for c in &mut self.creatures {
                    let cxz = Vec2::new(c.pos.x, c.pos.z);
                    let d = cxz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        c.pulse = 1.0;
                        c.die_affinity = (c.die_affinity + 0.22).min(1.0);
                        if d > 1.8 {
                            sonar_replies.push(cxz);
                        }
                        if c.kind == CreatureKind::Leviathan {
                            c.mood = CreatureMood::Summoned;
                            c.mood_timer = 12.0;
                        }
                        if rip.echo_count < 8 {
                            rip.echo_count += 1;
                            events.push(WorldEvent::PondCallEcho {
                                step: rip.echo_count,
                            });
                        }
                    }
                }
            }

            if rip.age >= rip.max_age {
                rip.active = false;
            }
        }
        // Emit subtle sonar reply ripples right where creatures answered the Deep Bell!
        for spot in sonar_replies.into_iter().take(4) {
            self.spawn_pond_ripple(spot, 0, 1.9, 0.95, 0.62);
        }

        // 4. Steer & animate all living pond creatures!
        self.update_creatures(dt, die_pos, die_xz, die_is_resting, die_speed, &mut events);

        // 5. Update rising bubbles (drifting with spiral & Face-2 portal currents).
        let mut pop_spots: Vec<Vec2> = Vec::new();
        for i in 0..MAX_BUBBLES {
            if !self.bubbles[i].active {
                continue;
            }
            let bxz = Vec2::new(self.bubbles[i].pos.x, self.bubbles[i].pos.z);
            let b_flow = attractor_flow(bxz, self.elapsed_time).flow_xz
                + self.portal_current_flow(bxz) * 1.25;
            let b = &mut self.bubbles[i];
            b.age += dt;
            let wobble = Vec2::new(
                (self.elapsed_time * 3.4 + b.wobble_seed * 11.0).sin(),
                (self.elapsed_time * 2.9 + b.wobble_seed * 7.3).cos(),
            ) * 0.14;
            if b.pos.y < -0.06 {
                b.pos.y += b.rise_speed * dt;
                b.pos.x += (wobble.x + b_flow.x * 0.55) * dt;
                b.pos.z += (wobble.y + b_flow.y * 0.55) * dt;
            } else {
                b.pos.y = -0.055;
                b.glass_cling += dt;
                if b.glass_cling > 0.16 {
                    b.active = false;
                    pop_spots.push(Vec2::new(b.pos.x, b.pos.z));
                }
            }
        }
        for spot in pop_spots {
            self.spawn_pond_ripple(spot, 0, 1.35, 0.55, 0.28);
        }

        events
    }

    #[expect(
        clippy::too_many_lines,
        reason = "pre-existing creature steering and mood state machine; slated for decomposition"
    )]
    fn update_creatures(
        &mut self,
        dt: f32,
        die_pos: Vec3,
        die_xz: Vec2,
        die_is_resting: bool,
        die_speed: f32,
        events: &mut Vec<WorldEvent>,
    ) {
        let count = self.creatures.len();
        if count == 0 {
            return;
        }

        // Snapshot positions/velocities/kinds for clean O(N^2) separation, minnow schooling, and Leviathan parting.
        let mut snap_pos = [Vec3::ZERO; MAX_CREATURES];
        let mut snap_vel = [Vec3::ZERO; MAX_CREATURES];
        let mut snap_kind = [CreatureKind::Koi; MAX_CREATURES];
        let mut snap_rad = [0.5_f32; MAX_CREATURES];
        let n = count.min(MAX_CREATURES);
        for i in 0..n {
            snap_pos[i] = self.creatures[i].pos;
            snap_vel[i] = self.creatures[i].vel;
            snap_kind[i] = self.creatures[i].kind;
            snap_rad[i] = self.creatures[i].personal_radius();
        }

        let mut new_bubbles: Vec<(Vec3, f32)> = Vec::new();
        let mut new_ripples: Vec<(Vec2, u8, f32, f32, f32)> = Vec::new();
        let mut pending_nudges: Vec<(Vec2, f32, bool)> = Vec::new();

        let elapsed = self.elapsed_time;
        let excitement = self.feeding_excitement;
        let calmness = self.calmness;
        let clarity = self.clarity_window;
        let hearth_glow = self.hearth_glow;
        let hearth_center = self.hearth_center_xz;
        let rain_active = self.rain_timer > 0.0;
        let rain_center = self.rain_center_xz;
        let current_center = self.current_center_xz;
        let current_dir = self.current_dir;
        let current_strength = self.current_strength;
        let basin = self.active_basin;
        let dist_die_to_basin = die_xz.distance(basin.center);

        // Calmness + Mirror Window lift shy creatures closer to the water-skin!
        let calm_depth_shift = (calmness - 0.55) * 0.58 + clarity * 0.24;

        for i in 0..n {
            let c = &mut self.creatures[i];
            c.age += dt;
            c.emerge = (c.emerge + dt * 1.8).min(1.0);
            c.pulse *= (-2.5 * dt).exp();
            if c.pulse < 0.003 {
                c.pulse = 0.0;
            }
            c.startle_cooldown = (c.startle_cooldown - dt).max(0.0);
            c.nudge_cooldown = (c.nudge_cooldown - dt).max(0.0);
            c.mood_timer = (c.mood_timer - dt).max(0.0);

            // Find nearest active food offering within detection radius.
            let detect_r = match c.kind {
                CreatureKind::Leviathan => 12.5,
                CreatureKind::Turtle => 10.5,
                CreatureKind::Koi | CreatureKind::Minnow => 9.8,
            };
            let mut best_pellet: Option<(usize, f32)> = None;
            for (p_idx, p) in self.pellets.iter().enumerate() {
                if !p.active || p.age < 0.08 {
                    continue;
                }
                let d = c.pos.distance(p.pos);
                let score = d + ((p_idx as f32 * 1.73 + c.wander_seed * 9.0).sin() * 0.16);
                if d < detect_r && best_pellet.is_none_or(|(_, bd)| score < bd) {
                    best_pellet = Some((p_idx, score));
                }
            }

            // Transition timed moods cleanly.
            if c.mood_timer <= 0.0 {
                match c.mood {
                    CreatureMood::Startled
                    | CreatureMood::Scouting
                    | CreatureMood::Sheltering
                    | CreatureMood::Playful
                    | CreatureMood::Basking
                    | CreatureMood::Summoned => {
                        c.mood = CreatureMood::Cruise;
                    }
                    CreatureMood::HappyWiggle => {
                        c.mood = CreatureMood::Curious;
                        c.mood_timer = 3.2;
                    }
                    _ => {}
                }
            }

            if best_pellet.is_some()
                && c.mood != CreatureMood::Startled
                && c.mood != CreatureMood::HappyWiggle
            {
                c.mood = CreatureMood::Feeding;
            } else if best_pellet.is_none() && c.mood == CreatureMood::Feeding {
                c.mood = CreatureMood::Curious;
                c.mood_timer = 3.8;
            }

            let mut steer_xz = Vec2::ZERO;
            let mut target_y = c.preferred_depth + calm_depth_shift;
            let mut desired_speed = c.base_cruise_speed();

            let c_xz = Vec2::new(c.pos.x, c.pos.z);
            let local_bed = bed_y(c_xz);
            let to_die_xz = die_xz - c_xz;
            let dist_to_die = to_die_xz.length();
            let to_basin_xz = basin.center - c_xz;
            let dist_to_basin = to_basin_xz.length();

            // Check Reverence trigger near a Spiral Basin's Quiet Eye (especially Turtles & calm Koi).
            let near_eye = dist_to_basin < basin.eye_radius * 1.45 && dist_to_die < 5.8;
            if near_eye
                && best_pellet.is_none()
                && !matches!(
                    c.mood,
                    CreatureMood::Startled
                        | CreatureMood::HappyWiggle
                        | CreatureMood::Sheltering
                        | CreatureMood::Summoned
                )
                && (c.kind == CreatureKind::Turtle
                    || (c.kind == CreatureKind::Koi && calmness > 0.58))
            {
                c.mood = CreatureMood::Reverence;
                c.mood_timer = 1.4;
            } else if c.mood == CreatureMood::Reverence && (!near_eye || c.mood_timer <= 0.0) {
                c.mood = CreatureMood::Cruise;
            }

            match c.mood {
                CreatureMood::Feeding => {
                    if let Some((p_idx, _)) = best_pellet {
                        let p_pos = self.pellets[p_idx].pos;
                        let to_food_xz = Vec2::new(p_pos.x - c.pos.x, p_pos.z - c.pos.z);
                        let food_dir = to_food_xz.normalize_or_zero();
                        steer_xz += food_dir * 2.6;
                        target_y = p_pos.y;
                        desired_speed *= match c.kind {
                            CreatureKind::Koi => 1.85,
                            CreatureKind::Minnow => 1.80,
                            CreatureKind::Turtle => 1.75,
                            CreatureKind::Leviathan => 1.55,
                        };

                        if c.pos.distance(p_pos) <= c.eat_radius() {
                            self.pellets[p_idx].active = false;
                            c.meals_eaten = c.meals_eaten.saturating_add(1);
                            c.growth = (c.growth + 0.085).min(1.48);
                            c.die_affinity = (c.die_affinity + 0.20).min(1.0);
                            c.pulse = 1.0;
                            c.mood = CreatureMood::HappyWiggle;
                            c.mood_timer = 0.65;

                            new_ripples.push((Vec2::new(p_pos.x, p_pos.z), 1, 2.1, 0.85, 0.62));
                            new_bubbles.push((p_pos + Vec3::new(0.05, 0.02, 0.0), 0.058));
                            new_bubbles.push((p_pos + Vec3::new(-0.06, -0.02, 0.05), 0.042));

                            if self.eat_audio_cooldown <= 0.0 {
                                self.eat_audio_cooldown = 0.095;
                                events.push(WorldEvent::FoodEaten {
                                    kind: c.kind,
                                    meals_eaten: c.meals_eaten,
                                });
                            }
                        }
                    }
                }
                CreatureMood::Startled => {
                    let fwd = c.forward_xz();
                    steer_xz += fwd * 1.4;
                    target_y = (c.preferred_depth - 0.55).max(local_bed + 0.42);
                    desired_speed *= 1.65;
                }
                CreatureMood::HappyWiggle => {
                    let fwd = c.forward_xz();
                    let perp = Vec2::new(-fwd.y, fwd.x);
                    steer_xz += fwd * 0.9 + perp * 1.3;
                    target_y = -0.32;
                    desired_speed *= 1.15;
                }
                CreatureMood::Sheltering => {
                    // Shy Koi & Turtles tuck peacefully underneath the nearest floating Lily Pad!
                    if let Some(h) =
                        self.habitats
                            .iter()
                            .filter(|h| h.has_lily_pad)
                            .min_by(|a, b| {
                                a.pos_xz
                                    .distance_squared(c_xz)
                                    .total_cmp(&b.pos_xz.distance_squared(c_xz))
                            })
                    {
                        let to_pad = h.pos_xz - c_xz;
                        let dp = to_pad.length();
                        if dp > 0.48 {
                            steer_xz += (to_pad / dp) * 2.1;
                            desired_speed *= 1.25;
                        } else {
                            // Slow cozy circle sheltered directly beneath the lily pad's canopy.
                            let tang = if dp > 0.05 {
                                Vec2::new(-to_pad.y, to_pad.x) / dp
                            } else {
                                c.forward_xz()
                            };
                            steer_xz += tang * 0.95 + to_pad * 0.8;
                            desired_speed *= 0.48;
                        }
                        target_y = -0.62;
                    } else {
                        c.mood = CreatureMood::Cruise;
                    }
                    if !rain_active && c.mood_timer > 0.9 {
                        c.mood_timer = 0.9;
                    }
                }
                CreatureMood::Playful => {
                    // Sprightly Minnows dart joyfully through Face-3's Ink Rain glints!
                    let dart_a = elapsed * 2.4 + c.wander_seed * 19.0;
                    let target_spot = rain_center
                        + Vec2::new(dart_a.cos(), dart_a.sin())
                            * (1.1 + (dart_a * 0.7).sin().abs() * 1.6);
                    let to_t = target_spot - c_xz;
                    if to_t.length_squared() > 0.04 {
                        steer_xz += to_t.normalize() * 2.2;
                    }
                    target_y = -0.28;
                    desired_speed *= 1.48;
                }
                CreatureMood::Basking => {
                    // Drift peacefully in slow warm circles inside Face-4's Sunbeam Hearth pool!
                    let to_hearth = hearth_center - c_xz;
                    let dh = to_hearth.length();
                    let orbit_r = match c.kind {
                        CreatureKind::Leviathan => 1.85,
                        CreatureKind::Turtle => 1.15,
                        CreatureKind::Koi => 1.25,
                        CreatureKind::Minnow => 0.95,
                    };
                    let sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if dh > 0.05 {
                        let rad = to_hearth / dh;
                        let tang = Vec2::new(-rad.y, rad.x) * sign;
                        let pull = ((dh - orbit_r) * 0.85).clamp(-1.0, 1.8);
                        steer_xz += tang * 1.05 + rad * pull;
                    }
                    target_y = match c.kind {
                        CreatureKind::Leviathan => -0.88,
                        CreatureKind::Turtle => -0.34,
                        CreatureKind::Koi => -0.36,
                        CreatureKind::Minnow => -0.30,
                    };
                    desired_speed *= 0.76;
                    if hearth_glow < 0.08 && c.mood_timer > 0.8 {
                        c.mood_timer = 0.8;
                    }
                }
                CreatureMood::Summoned => {
                    // Answering Face-6's Deep Bell or Quiet Eye Awakening: glide majestically up
                    // from the indigo floor to circle and inspect the portal!
                    let orbit_r = match c.kind {
                        CreatureKind::Leviathan => 1.45,
                        _ => 1.05,
                    };
                    let sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if dist_to_die > 0.08 {
                        let rad = to_die_xz / dist_to_die;
                        let tang = Vec2::new(-rad.y, rad.x) * sign;
                        let approach = ((dist_to_die - orbit_r) * 0.82).clamp(-0.6, 2.2);
                        steer_xz += rad * approach + tang * 1.15;
                    }
                    target_y = match c.kind {
                        CreatureKind::Leviathan => {
                            // Rise high into the clear sunlit layer once near the portal!
                            let near = (1.0 - (dist_to_die / 6.5).clamp(0.0, 1.0)).powi(2);
                            -1.65 + near * 0.88
                        }
                        _ => -0.38,
                    };
                    desired_speed *= if dist_to_die > 5.0 { 1.55 } else { 1.05 };
                }
                CreatureMood::Scouting => {
                    let basin_dir = (basin.center - die_xz).normalize_or_zero();
                    let scout_target = if c.mood_timer > 1.35 {
                        die_xz + basin_dir * 3.35
                    } else {
                        die_xz + basin_dir * 0.85
                    };
                    let to_scout = scout_target - c_xz;
                    let sd = to_scout.length();
                    if sd > 0.2 {
                        steer_xz += (to_scout / sd) * 2.1;
                    } else {
                        let perp = Vec2::new(-basin_dir.y, basin_dir.x);
                        steer_xz += perp * (elapsed * 3.0 + c.wander_seed * 6.0).sin() * 1.2;
                    }
                    target_y = (-0.42 + calm_depth_shift * 0.5).clamp(-0.75, -0.26);
                    desired_speed *= if c.mood_timer > 1.35 { 1.42 } else { 1.05 };
                }
                CreatureMood::Reverence => {
                    let anchor = if dist_die_to_basin < basin.eye_radius * 1.35 {
                        basin.center.lerp(die_xz, 0.35)
                    } else {
                        basin.center
                    };
                    let to_a = anchor - c_xz;
                    let da = to_a.length().max(0.05);
                    let radial = to_a / da;
                    let tangent = Vec2::new(-radial.y, radial.x) * basin.spin;
                    let ring_r = match c.kind {
                        CreatureKind::Turtle => 0.92,
                        CreatureKind::Koi => 1.35,
                        _ => 1.15,
                    };
                    let pull = ((da - ring_r) * 1.1).clamp(-1.0, 1.5);
                    steer_xz += tangent * 1.25 + radial * pull;
                    target_y = match c.kind {
                        CreatureKind::Turtle => -0.44,
                        _ => -0.58,
                    };
                    desired_speed *= 0.58;
                }
                CreatureMood::Curious => {
                    // Circle slowly right underneath the die, rising close to dimple & nudge the water-skin!
                    let orbit_r = match c.kind {
                        CreatureKind::Leviathan => 1.35,
                        CreatureKind::Turtle => 0.88,
                        CreatureKind::Koi => 0.95,
                        CreatureKind::Minnow => 0.82,
                    };
                    let orbit_sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if dist_to_die > 0.05 {
                        let radial = to_die_xz / dist_to_die;
                        let tangent = Vec2::new(-radial.y, radial.x) * orbit_sign;
                        let pull = ((dist_to_die - orbit_r) * 0.95).clamp(-1.2, 2.0);
                        steer_xz += tangent * 1.15 + radial * pull;
                    }
                    let rise_bonus = (calmness - 0.45).max(0.0) * 0.14 + clarity * 0.12;
                    target_y = match c.kind {
                        CreatureKind::Leviathan => -0.78 + rise_bonus,
                        CreatureKind::Turtle => -0.32 + rise_bonus * 0.6,
                        CreatureKind::Koi => -0.34 + rise_bonus * 0.6,
                        CreatureKind::Minnow => -0.28 + rise_bonus * 0.5,
                    };
                    desired_speed *= 0.92;

                    if c.mood_timer <= 0.0 {
                        c.mood = CreatureMood::Cruise;
                    }
                }
                CreatureMood::Cruise => {
                    // Organic meandering figure-8 wander.
                    let t = elapsed * 0.42 + c.wander_seed * 17.3;
                    let wander_angle =
                        c.wander_seed * std::f32::consts::TAU + (t * 0.7).sin() * 1.6 + t * 0.28;
                    steer_xz += Vec2::new(wander_angle.cos(), wander_angle.sin()) * 0.85;

                    // Subtle drift along the pond's living weird-attractor current.
                    let local_flow = attractor_flow(c_xz, elapsed);
                    steer_xz += local_flow.flow_xz * 0.55;

                    // Ecological autonomy:
                    // - Unbonded creatures loosely belong to their native `home_xz` territory
                    //   (especially solitary Leviathans staying deep in their Spiral Basins!).
                    // - Bonded creatures (`die_affinity > 0.55`, earned by feeding/calling/warming)
                    //   follow the portal die across the pond as true companions!
                    let bond = ((c.die_affinity - 0.44) / 0.56).clamp(0.0, 1.0);
                    let home_anchor = if c.kind == CreatureKind::Leviathan && bond < 0.45 {
                        c.home_xz
                    } else {
                        c.home_xz.lerp(die_xz, bond * 0.92)
                    };
                    let to_anchor = home_anchor - c_xz;
                    let dist_anchor = to_anchor.length();
                    let home_radius = match c.kind {
                        CreatureKind::Leviathan => 4.2,
                        CreatureKind::Turtle => 4.8,
                        CreatureKind::Koi => 5.2,
                        CreatureKind::Minnow => 4.6,
                    };
                    if dist_anchor > home_radius {
                        let pull = ((dist_anchor - home_radius) * 0.34).clamp(0.0, 1.8);
                        steer_xz += (to_anchor / dist_anchor) * pull;
                    }

                    // Gentle curiosity toward the die when already nearby (or strongly bonded!).
                    let comfort_r = (3.6 - c.die_affinity * 1.4 - excitement * 0.8).clamp(1.2, 3.8);
                    let notice_r = if c.kind == CreatureKind::Leviathan {
                        5.2 + bond * 8.0
                    } else {
                        6.8 + bond * 12.0
                    };
                    if dist_to_die < notice_r && dist_to_die > comfort_r {
                        let pull_strength =
                            ((dist_to_die - comfort_r) * 0.36 * (0.45 + c.die_affinity))
                                .clamp(0.0, 2.0);
                        steer_xz += (to_die_xz / dist_to_die) * pull_strength;
                        if bond > 0.5 && dist_to_die > 6.5 {
                            desired_speed *= 1.42;
                        }
                    } else if dist_to_die < 2.3
                        && die_is_resting
                        && ((elapsed * 0.5 + c.wander_seed * 13.0).sin() > 0.76
                            || excitement > 0.35
                            || calmness > 0.82
                            || clarity > 0.35)
                    {
                        c.mood = CreatureMood::Curious;
                        c.mood_timer = 2.8 + c.die_affinity * 2.2;
                    }

                    // Minnow Scouting trigger: periodically beckon toward an approaching Spiral Basin!
                    if c.kind == CreatureKind::Minnow
                        && (3.2..=18.0).contains(&dist_die_to_basin)
                        && dist_to_die < 4.8
                        && c.id.is_multiple_of(2)
                        && (elapsed * 0.42 + c.wander_seed * 19.0).sin() > 0.86
                    {
                        c.mood = CreatureMood::Scouting;
                        c.mood_timer = 3.2;
                    }

                    // Koi Drop-Off Hesitation: pace sideways along steep underwater shelf cliffs.
                    if c.kind == CreatureKind::Koi {
                        let grad = bed_gradient(c_xz);
                        let grad_mag = grad.length();
                        if grad_mag > 0.28 {
                            let shallow_dir = grad / grad_mag;
                            let heading_deeper = -c.forward_xz().dot(shallow_dir);
                            if heading_deeper > 0.15 {
                                let seam_tangent = Vec2::new(-shallow_dir.y, shallow_dir.x)
                                    * if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                                let caution = ((grad_mag - 0.28) * 2.2).clamp(0.0, 1.0)
                                    * (1.0 - c.die_affinity * 0.35);
                                steer_xz += (seam_tangent * 1.15 + shallow_dir * 0.45) * caution;
                                desired_speed *= 1.0 - caution * 0.32;
                            }
                        }
                    }

                    // Gentle cozy drift around nearby lily pads & kelp sanctuaries!
                    if let Some(h) = self.habitats.iter().min_by(|a, b| {
                        a.pos_xz
                            .distance_squared(c_xz)
                            .total_cmp(&b.pos_xz.distance_squared(c_xz))
                    }) {
                        let to_h = h.pos_xz - c_xz;
                        let dh = to_h.length();
                        if dh > 0.65 && dh < 3.4 && dist_to_die < 5.5 {
                            let tang = Vec2::new(-to_h.y, to_h.x) / dh;
                            steer_xz += tang * 0.32 + (to_h / dh) * 0.16;
                        }
                    }

                    if !die_is_resting && die_speed > 1.2 && dist_to_die < 4.5 {
                        target_y = (c.preferred_depth + 0.18 + calm_depth_shift * 0.4).min(-0.34);
                    } else {
                        target_y = c.preferred_depth
                            + calm_depth_shift
                            + (elapsed * 0.8 + c.wander_seed * 9.0).sin() * 0.14;
                    }
                    // In deep basins, un-summoned Leviathans cruise majestically down in the indigo veil.
                    if c.kind == CreatureKind::Leviathan && local_bed < -3.6 {
                        let deep_bias = ((-local_bed - 3.6) * 0.62).min(1.85);
                        target_y -= deep_bias * (1.0 - clarity * 0.45);
                    }
                }
            }

            // Apply Face-2 Twin Current portal flow across all nearby swimmers!
            if current_strength > 0.02 {
                let rel = c_xz - current_center;
                let d_cur = rel.length();
                let cur_w = (-(d_cur * d_cur) / (7.5 * 7.5)).exp() * current_strength;
                if cur_w > 0.02 {
                    let perp = Vec2::new(-current_dir.y, current_dir.x);
                    let side = if rel.dot(perp) >= 0.0 { 1.0 } else { -1.0 };
                    let tang = if d_cur > 0.15 {
                        Vec2::new(-rel.y, rel.x) / d_cur * side
                    } else {
                        Vec2::ZERO
                    };
                    steer_xz += (current_dir * 1.15 + tang * 0.72) * (cur_w * 1.35);
                    desired_speed *= 1.0 + cur_w * 0.32;
                }
            }

            // Personal-space separation + Minnow schooling boids + Parting for the Leviathan!
            let mut sep = Vec2::ZERO;
            let mut align = Vec2::ZERO;
            let mut coh_sum = Vec2::ZERO;
            let mut school_neighbors = 0usize;
            let mut parted_by_deep = false;

            for j in 0..n {
                if i == j {
                    continue;
                }
                let diff = c_xz - Vec2::new(snap_pos[j].x, snap_pos[j].z);
                let dist_sq = diff.length_squared();
                let min_sep = (snap_rad[i] + snap_rad[j]) * 0.72;
                if dist_sq > 1e-5 && dist_sq < min_sep * min_sep {
                    let dist = dist_sq.sqrt();
                    sep += (diff / dist) * ((min_sep - dist) / min_sep) * 2.1;
                }

                if c.kind != CreatureKind::Leviathan
                    && snap_kind[j] == CreatureKind::Leviathan
                    && dist_sq > 1e-4
                    && dist_sq < 3.1 * 3.1
                {
                    let dist = dist_sq.sqrt();
                    let away = diff / dist;
                    let part_w = ((3.1 - dist) / 3.1).powi(2);
                    sep += away * (part_w * 2.6);
                    parted_by_deep = true;
                }

                if c.kind == CreatureKind::Minnow
                    && snap_kind[j] == CreatureKind::Minnow
                    && dist_sq < 2.6 * 2.6
                {
                    align += Vec2::new(snap_vel[j].x, snap_vel[j].z);
                    coh_sum += Vec2::new(snap_pos[j].x, snap_pos[j].z);
                    school_neighbors += 1;
                }
            }

            if parted_by_deep && c.mood != CreatureMood::Feeding {
                target_y -= 0.28;
            }

            steer_xz += sep;
            if school_neighbors > 0
                && c.mood != CreatureMood::Feeding
                && c.mood != CreatureMood::Scouting
            {
                let inv = 1.0 / school_neighbors as f32;
                let align_dir = (align * inv).normalize_or_zero();
                let coh_dir = ((coh_sum * inv) - c_xz).normalize_or_zero();
                steer_xz += align_dir * 0.65 + coh_dir * 0.48;
            }

            let desired_dir = if steer_xz.length_squared() > 1e-4 {
                steer_xz.normalize()
            } else {
                c.forward_xz()
            };
            let desired_heading = (-desired_dir.y).atan2(desired_dir.x);
            let angle_diff = wrap_angle(desired_heading - c.heading);
            let max_turn = c.turn_rate() * dt;
            let turn_step = angle_diff.clamp(-max_turn, max_turn);
            c.heading = wrap_angle(c.heading + turn_step);

            let target_bank = (angle_diff * 0.35).clamp(-0.32, 0.32);
            c.bank += (target_bank - c.bank) * (6.0 * dt).min(1.0);

            let fwd = c.forward_xz();
            let desired_vel = Vec3::new(
                fwd.x * desired_speed,
                ((target_y - c.pos.y) * 2.4).clamp(-1.35, 1.35),
                fwd.y * desired_speed,
            );

            let blend = (4.6 * dt).min(1.0);
            c.vel += (desired_vel - c.vel) * blend;

            c.pos += c.vel * dt;
            let floor_limit = (bed_y(Vec2::new(c.pos.x, c.pos.z)) + 0.36).min(-0.85);
            c.pos.y = c.pos.y.clamp(floor_limit, -0.22);

            let horiz_spd = Vec2::new(c.vel.x, c.vel.z).length().max(0.25);
            let target_pitch = (c.vel.y / horiz_spd).atan().clamp(-0.42, 0.42);
            c.pitch += (target_pitch - c.pitch) * (7.0 * dt).min(1.0);

            let speed_mag = c.vel.length();
            let phase_rate = match c.kind {
                CreatureKind::Koi => 4.2 + speed_mag * 4.8,
                CreatureKind::Minnow => 6.8 + speed_mag * 6.5,
                CreatureKind::Turtle => 2.8 + speed_mag * 5.2,
                CreatureKind::Leviathan => 2.8 + speed_mag * 3.4,
            };
            let wiggle_boost = if c.mood == CreatureMood::HappyWiggle {
                2.2
            } else {
                1.0
            };
            c.swim_phase += dt * phase_rate * wiggle_boost;

            // Two-way portal touch: when a curious/basking friend or rising Leviathan glides right
            // underneath the resting die near the surface, it gently rocks the die from below!
            if die_is_resting && c.nudge_cooldown <= 0.0 {
                let new_xz = Vec2::new(c.pos.x, c.pos.z);
                let d_now = new_xz.distance(die_xz);
                let (nudge_r, nudge_y_min, strength) = match c.kind {
                    CreatureKind::Leviathan => (1.45, -1.12, 1.0),
                    CreatureKind::Turtle => (0.85, -0.52, 0.58),
                    CreatureKind::Koi => (0.82, -0.48, 0.52),
                    CreatureKind::Minnow => (0.68, -0.40, 0.28),
                };
                if d_now < nudge_r && c.pos.y > nudge_y_min {
                    c.nudge_cooldown = if c.kind == CreatureKind::Leviathan {
                        4.2
                    } else {
                        3.6
                    };
                    let off = (new_xz - die_xz).normalize_or_zero();
                    pending_nudges.push((off, strength, c.kind == CreatureKind::Leviathan));
                    new_ripples.push((new_xz, 0, 1.85, 0.85, 0.48 * strength));
                }
            }

            // Occasional cute ambient bubble when curious/basking right under the water-skin!
            let bubble_chance = if matches!(c.mood, CreatureMood::Curious | CreatureMood::Basking)
                && c.pos.y > -0.48
            {
                0.28
            } else if c.kind == CreatureKind::Turtle || c.kind == CreatureKind::Leviathan {
                0.14
            } else {
                0.04
            };
            let tick = ((elapsed * 10.0 + c.wander_seed * 97.0).sin() * 43758.547).fract();
            if tick.abs() < bubble_chance * dt * 2.5 {
                let mouth = c.pos + Vec3::new(fwd.x * 0.25, 0.05, fwd.y * 0.25);
                new_bubbles.push((mouth, 0.036 + (c.base_scale * 0.015)));
            }

            // Softly nudge lily pads if a creature brushes or shelters beneath one.
            if c.pos.y > -0.68 {
                for h in &mut self.habitats {
                    if h.has_lily_pad && h.pos_xz.distance_squared(c_xz) < 0.48 * 0.48 {
                        h.bob_vel += 0.35 * dt;
                    }
                }
            }
        }

        // Apply two-way under-surface nudges from curious creatures onto the resting die spring!
        for (off_dir, strength, is_leviathan) in pending_nudges {
            self.under_nudge_vel_y += 0.22 * strength;
            // Tilt slightly away from the creature's back pushing up under that side.
            self.under_nudge_tilt_vel += Vec2::new(-off_dir.x, -off_dir.y) * (0.42 * strength);
            if self.under_nudge_audio_cooldown <= 0.0 {
                self.under_nudge_audio_cooldown = 1.1;
                events.push(WorldEvent::UnderSurfaceNudge { is_leviathan });
            }
        }

        for (bpos, br) in new_bubbles {
            self.spawn_bubble(bpos, br);
        }
        for (origin, kind, speed, max_age, strength) in new_ripples {
            self.spawn_pond_ripple(origin, kind, speed, max_age, strength);
        }
        let _ = die_pos;
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "pre-existing native creature constructor helper; slated for config struct"
    )]
    fn spawn_native_creature(
        &mut self,
        kind: CreatureKind,
        pos: Vec3,
        home_xz: Vec2,
        home_cell: (i32, i32),
        heading: f32,
        base_scale: f32,
        emerge: f32,
    ) {
        if self.creatures.len() >= MAX_CREATURES {
            // Retire the farthest unbonded non-leviathan (or farthest overall) if at cap.
            let pos_xz = Vec2::new(pos.x, pos.z);
            let victim = self
                .creatures
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    (c.kind != CreatureKind::Leviathan || kind == CreatureKind::Leviathan)
                        && c.die_affinity < 0.72
                })
                .max_by(|(_, a), (_, b)| {
                    let da = Vec2::new(a.pos.x, a.pos.z).distance_squared(pos_xz);
                    let db = Vec2::new(b.pos.x, b.pos.z).distance_squared(pos_xz);
                    da.total_cmp(&db)
                })
                .map_or(0, |(idx, _)| idx);
            self.creatures.remove(victim);
        }

        let id = self.next_creature_id;
        self.next_creature_id += 1;
        let preferred_depth = match kind {
            CreatureKind::Koi => self.rand_range(-0.68, -1.12),
            CreatureKind::Minnow => self.rand_range(-0.52, -0.96),
            CreatureKind::Turtle => self.rand_range(-0.58, -1.04),
            CreatureKind::Leviathan => self.rand_range(-1.65, -2.35),
        };
        let wander_seed = self.next_rand();
        let color_variant = self.next_rand();
        let fwd = Vec2::new(heading.cos(), -heading.sin());
        let init_spd = match kind {
            CreatureKind::Koi => 0.95,
            CreatureKind::Minnow => 1.45,
            CreatureKind::Turtle => 0.58,
            CreatureKind::Leviathan => 0.70,
        };

        self.creatures.push(PondCreature {
            id,
            kind,
            mood: CreatureMood::Cruise,
            pos,
            vel: Vec3::new(fwd.x * init_spd, 0.0, fwd.y * init_spd),
            home_xz,
            home_cell,
            heading,
            pitch: 0.0,
            bank: 0.0,
            base_scale,
            growth: 1.0,
            meals_eaten: 0,
            swim_phase: wander_seed * std::f32::consts::TAU,
            age: 0.0,
            emerge,
            pulse: 0.0,
            mood_timer: 0.0,
            wander_seed,
            preferred_depth,
            die_affinity: 0.36,
            color_variant,
            startle_cooldown: 0.6,
            nudge_cooldown: 1.8,
        });
    }

    fn push_habitat_capped(&mut self, hab: PondHabitat, focus_xz: Vec2) {
        if self.habitats.len() >= MAX_HABITATS {
            if let Some((far_idx, _)) = self.habitats.iter().enumerate().max_by(|(_, a), (_, b)| {
                a.pos_xz
                    .distance_squared(focus_xz)
                    .total_cmp(&b.pos_xz.distance_squared(focus_xz))
            }) {
                self.habitats.remove(far_idx);
            }
        }
        self.habitats.push(hab);
    }

    fn drop_food_cluster(&mut self, center_xz: Vec2, count: usize, yaw: f32, local_depth: f32) {
        for i in 0..count {
            let slot = self.alloc_pellet_slot();
            let ang = yaw
                + (i as f32) * (std::f32::consts::TAU / count.max(1) as f32)
                + self.rand_range(-0.28, 0.28);
            let spread = if i == 0 {
                self.rand_range(0.05, 0.18)
            } else {
                self.rand_range(0.28, 0.88)
            };
            let dir = Vec2::new(ang.cos(), -ang.sin());
            // In deeper water, a couple of heavier vermilion crumbs drift deeper to reach abyssal life.
            let sink_deep = local_depth > 0.35 && i % 3 == 0;
            let target_depth = if sink_deep {
                self.rand_range(-1.15, -0.68)
            } else {
                self.rand_range(-0.36, -0.22)
            };
            let spin_seed = self.next_rand();
            let out_spd = self.rand_range(0.55, 1.35);

            self.pellets[slot] = FoodPellet {
                pos: Vec3::new(
                    center_xz.x + dir.x * (spread * 0.45),
                    -0.16,
                    center_xz.y + dir.y * (spread * 0.45),
                ),
                vel: Vec3::new(dir.x * out_spd, -1.15, dir.y * out_spd),
                target_depth,
                age: 0.0,
                max_age: 28.0,
                pulse: 1.0,
                spin_seed,
                active: true,
            };
        }
    }

    fn alloc_pellet_slot(&mut self) -> usize {
        for i in 0..MAX_PELLETS {
            let idx = (self.pellet_cursor + i) % MAX_PELLETS;
            if !self.pellets[idx].active {
                self.pellet_cursor = (idx + 1) % MAX_PELLETS;
                return idx;
            }
        }
        let idx = self.pellet_cursor;
        self.pellet_cursor = (idx + 1) % MAX_PELLETS;
        idx
    }

    fn spawn_bubble(&mut self, pos: Vec3, radius: f32) {
        let slot = self.bubble_cursor;
        self.bubble_cursor = (self.bubble_cursor + 1) % MAX_BUBBLES;
        let wobble_seed = self.next_rand();
        let rise_speed = self.rand_range(0.42, 0.78);
        self.bubbles[slot] = PondBubble {
            pos,
            rise_speed,
            radius,
            wobble_seed,
            age: 0.0,
            glass_cling: 0.0,
            active: true,
        };
    }

    const fn spawn_pond_ripple(
        &mut self,
        origin_xz: Vec2,
        kind: u8,
        speed: f32,
        max_age: f32,
        strength: f32,
    ) {
        let slot = self.ripple_cursor;
        self.ripple_cursor = (self.ripple_cursor + 1) % MAX_POND_RIPPLES;
        self.pond_ripples[slot] = PondRipple {
            origin_xz,
            age: 0.0,
            max_age,
            speed,
            strength,
            kind,
            prev_radius: 0.0,
            echo_count: 0,
            active: true,
        };
    }

    fn find_habitat_spot(&self, center: Vec2, preferred_angle: f32) -> Vec2 {
        let offsets = [0.0, 0.45, -0.45, 0.95, -0.95, 1.5, -1.5, 2.2];
        for r in [0.95_f32, 1.35, 1.75] {
            for &da in &offsets {
                let a = preferred_angle + da;
                let candidate = center + Vec2::new(a.cos(), -a.sin()) * r;
                let clear = self
                    .habitats
                    .iter()
                    .all(|h| h.pos_xz.distance(candidate) >= 1.05);
                if clear {
                    return candidate;
                }
            }
        }
        center + Vec2::new(preferred_angle.cos(), -preferred_angle.sin()) * 1.4
    }
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

fn wrap_angle(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_pond_is_autonomously_inhabited_across_depths() {
        let world = WorldState::new();
        assert!(
            world.creatures.iter().any(|c| c.kind == CreatureKind::Koi),
            "starting sunlit shelf should already hold native koi"
        );
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.kind == CreatureKind::Minnow),
            "starting sunlit shelf should already hold native minnows"
        );
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.kind == CreatureKind::Turtle),
            "approach & basin should already hold native turtles"
        );
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.kind == CreatureKind::Leviathan),
            "first Spiral Basin should already hold its solitary deep Leviathan"
        );
        assert!(
            world.creatures.iter().all(|c| c.pos.y < -0.2),
            "all pond creatures must swim beneath the water-skin"
        );
        assert!(
            world.habitats.len() >= 2,
            "pond should start with native lily pads and kelp sanctuaries"
        );
    }

    #[test]
    fn portal_die_never_spawns_creatures_on_any_face() {
        let mut world = WorldState::new();
        let initial_ids: Vec<u64> = world.creatures.iter().map(|c| c.id).collect();

        for face in 1..=6u8 {
            world.on_die_settled(face, Vec3::new(0.0, 0.5, 0.0), 0.3, Vec2::X);
        }

        let after_ids: Vec<u64> = world.creatures.iter().map(|c| c.id).collect();
        assert_eq!(
            initial_ids, after_ids,
            "portal die must never spawn creatures on any settled face"
        );
    }

    #[test]
    fn all_six_portal_faces_activate_distinct_transmissions() {
        let mut world = WorldState::new();

        // Face 1: Vermilion Offering drops 7 food pellets.
        world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert_eq!(world.active_pellet_count(), 7);

        // Face 2: Twin Current activates portal flow along diagonal.
        world.on_die_settled(2, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert!(world.current_strength >= 0.95);
        assert!(world.portal_current_flow(Vec2::ZERO).length() > 0.5);

        // Face 3: Ink Rain starts droplet shower, sending minnows playful and koi sheltering!
        world.on_die_settled(3, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert!(world.rain_timer > 2.5);
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.mood == CreatureMood::Playful),
            "minnows should dart playfully under Ink Rain"
        );
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.mood == CreatureMood::Sheltering),
            "shy koi/turtles should shelter beneath lily pads during Ink Rain"
        );

        // Face 4: Sunbeam Hearth warms native flora to bloom & invites basking!
        let prev_bloom: f32 = world.habitats.iter().map(|h| h.bloom).sum();
        let evs = world.on_die_settled(4, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert!(world.hearth_glow >= 0.99);
        assert!(
            world.habitats.iter().map(|h| h.bloom).sum::<f32>() > prev_bloom + 0.5,
            "Face 4 Sunbeam Hearth should bloom nearby native lily pads"
        );
        assert!(
            evs.iter()
                .any(|e| matches!(e, WorldEvent::PortalResonance { axis: 3 })),
            "rolling Face 4 right after Face 3 (3+4=7) should trigger opposite-face resonance"
        );

        // Face 5: Mirror Window opens clarity aperture & restores calmness.
        world.calmness = 0.25;
        world.on_die_settled(5, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert!(world.clarity_window >= 0.99);
        assert!(world.calmness >= 0.75);

        // Face 6: Deep Bell launches Call Wave & summons the existing native Leviathan!
        world.on_die_settled(6, Vec3::new(2.0, 0.5, -2.0), 0.0, Vec2::X);
        assert!(world.pond_ripples.iter().any(|r| r.active && r.kind == 2));
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.kind == CreatureKind::Leviathan && c.mood == CreatureMood::Summoned),
            "Face 6 Deep Bell should summon the native basin Leviathan upward"
        );
    }

    #[test]
    fn fish_swarm_to_dropped_food_and_grow_plumper() {
        let mut world = WorldState::new();
        world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);
        assert_eq!(world.active_pellet_count(), 7);

        let mut eaten_events = 0usize;
        for _ in 0..360 {
            let evs = world.update(1.0 / 60.0, Vec3::new(0.0, 0.5, 0.0), true, 0.0, &[]);
            for ev in evs {
                if matches!(ev, WorldEvent::FoodEaten { .. }) {
                    eaten_events += 1;
                }
            }
        }

        assert!(
            world.active_pellet_count() < 7,
            "native creatures should swarm and eat offered food pellets"
        );
        assert!(eaten_events > 0, "eating food should emit FoodEaten events");
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.meals_eaten > 0 && c.growth > 1.05),
            "fed creatures should grow visibly plumper"
        );
    }

    #[test]
    fn wandering_to_distant_cell_hydrates_new_native_inhabitants() {
        let mut world = WorldState::new();
        let initial_cells = world.populated_cells.len();
        let far_die = Vec3::new(BASIN_CELL_SIZE, 0.5, 0.0);
        world.update(1.0 / 60.0, far_die, true, 0.0, &[]);
        assert!(
            world.populated_cells.len() > initial_cells,
            "traveling into a new region should hydrate its native pond inhabitants"
        );
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.home_cell == (1, 0) && c.kind == CreatureKind::Leviathan),
            "distant Spiral Basin should hold its own native Leviathan"
        );
    }

    #[test]
    fn face_six_deep_bell_echoes_across_existing_pond_life() {
        let mut world = WorldState::new();
        world.on_die_settled(6, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X);

        let mut echoes = 0usize;
        for _ in 0..160 {
            let evs = world.update(1.0 / 60.0, Vec3::new(0.0, 0.5, 0.0), true, 0.0, &[]);
            for ev in evs {
                if matches!(ev, WorldEvent::PondCallEcho { .. }) {
                    echoes += 1;
                }
            }
        }
        assert!(
            echoes >= 3,
            "Face-6 Deep Bell should echo across existing pond inhabitants, got {echoes}"
        );
    }

    #[test]
    fn creature_brushing_under_resting_die_nudges_surface_back() {
        let mut world = WorldState::new();
        world.creatures[0].pos = Vec3::new(0.12, -0.32, 0.08);
        world.creatures[0].nudge_cooldown = 0.0;

        let mut saw_nudge = false;
        for _ in 0..15 {
            let evs = world.update(1.0 / 60.0, Vec3::new(0.0, 0.5, 0.0), true, 0.0, &[]);
            if evs
                .iter()
                .any(|e| matches!(e, WorldEvent::UnderSurfaceNudge { .. }))
            {
                saw_nudge = true;
            }
        }
        assert!(
            saw_nudge && world.under_nudge_lift().abs() > 0.001,
            "creature passing directly beneath resting die should gently nudge the surface"
        );
    }

    #[test]
    fn rapid_taps_agitate_water_and_stillness_restores_calmness() {
        let mut world = WorldState::new();
        let start = world.calmness;
        for _ in 0..4 {
            world.on_user_tap();
            world.update(0.10, Vec3::new(0.0, 0.5, 0.0), false, 2.0, &[]);
        }
        let agitated = world.calmness;
        assert!(
            agitated < start - 0.30,
            "rapid taps should agitate water calmness ({start} -> {agitated})"
        );

        for _ in 0..240 {
            world.update(1.0 / 60.0, Vec3::new(0.0, 0.5, 0.0), true, 0.0, &[]);
        }
        assert!(
            world.calmness > agitated + 0.35,
            "letting the die rest should clarify calmness ({agitated} -> {})",
            world.calmness
        );
    }

    #[test]
    fn resting_calmly_in_spiral_basin_eye_awakens_deep_presence_without_spawning() {
        let mut world = WorldState::new();
        let basin = basin_in_cell(0, 0);
        let eye_die = Vec3::new(basin.center.x, 0.5, basin.center.y);
        world.calmness = 0.85;

        // First step arrives in the Quiet Eye (hydrating any adjacent macro-cells in range).
        world.update(1.0 / 60.0, eye_die, true, 0.0, &[]);
        let count_on_arrival = world.creatures.len();
        let basin_leviathan_id = world
            .creatures
            .iter()
            .find(|c| c.home_cell == (0, 0) && c.kind == CreatureKind::Leviathan)
            .expect("cell (0, 0) should already have its native Leviathan")
            .id;

        let mut awakened = false;
        let mut saw_reverence = false;
        for _ in 0..220 {
            let evs = world.update(1.0 / 60.0, eye_die, true, 0.0, &[]);
            if evs.iter().any(|e| matches!(e, WorldEvent::BasinAwakened)) {
                awakened = true;
            }
            if world
                .creatures
                .iter()
                .any(|c| c.kind == CreatureKind::Turtle && c.mood == CreatureMood::Reverence)
            {
                saw_reverence = true;
            }
        }

        assert!(
            awakened,
            "calm stillness inside the Quiet Eye should awaken the Spiral Basin"
        );
        assert!(
            saw_reverence,
            "native turtle inside Quiet Eye should enter Reverence orbit"
        );
        assert_eq!(
            world.creatures.len(),
            count_on_arrival,
            "basin awakening should summon the native Leviathan rather than spawning a new creature"
        );
        assert!(
            world
                .creatures
                .iter()
                .any(|c| c.id == basin_leviathan_id && c.mood == CreatureMood::Summoned),
            "awakening the Spiral Basin should summon its dwelling deep Leviathan"
        );
    }

    #[test]
    fn near_surface_creatures_produce_water_skin_dimples() {
        let mut world = WorldState::new();
        world.creatures[0].pos = Vec3::new(0.4, -0.30, -0.2);
        world.creatures[0].emerge = 1.0;
        let dimples = world.surface_dimples(Vec2::ZERO);
        assert!(
            dimples[0][2] > 0.35,
            "near-surface creature should produce a visible water-skin dimple: {:?}",
            dimples[0]
        );
    }
}
