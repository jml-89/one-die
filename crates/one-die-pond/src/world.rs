//! Pure autonomous pond ecology, creature behavior/kinematics, and 6-face portal state.
//!
//! Contains zero rendering matrices, shader uniform layouts, or GPU animation descriptors;
//! presentation transforms are derived downstream in `one-die-presentation`.

use glam::{Vec2, Vec3};

use one_die_terrain::{
    attractor_flow, basin_in_cell, bed_gradient, bed_y, biome_at, biome_at_with_basin, cell_coords,
    depth_norm, nearest_basin, region_hash, BiomeKind, SpiralBasin, BASIN_CELL_SIZE,
    TABLE_WAVE_SPEED,
};

/// Nominal shallow pond floor depth constant (actual depth varies continuously via `pond_field::bed_y`).
pub const POND_BED_Y: f32 = -2.4;
/// Vertical placement of the living water-skin plane just beneath the die's resting contact.
pub const GLASS_PANE_Y: f32 = -0.002;
/// Vertical placement of floating lily pads just beneath the underside of the water-skin.
pub const LILY_PAD_Y: f32 = -0.14;

pub const MAX_CREATURES: usize = 48;
pub const MAX_PELLETS: usize = 24;
pub const MAX_HABITATS: usize = 96;
pub const MAX_ENV_PROPS: usize = 48;
pub const MAX_RELICS: usize = 24;
pub const MAX_BUBBLES: usize = 56;
pub const MAX_MOTES: usize = 96;
pub const MAX_POND_RIPPLES: usize = 16;
/// Maximum number of creatures simultaneously in [`CreatureMood::Curious`] around the die.
const MAX_CURIOUS_VISITORS: usize = 3;

/// Expansion speed of a Face-6 Deep Bell Call Wave in world units per second.
pub const POND_CALL_SPEED: f32 = 4.2;
pub const POND_CALL_MAX_AGE: f32 = 3.4;

/// Duration of Face 3's delicate Ink Rain shower in seconds.
pub const RAIN_DURATION: f32 = 3.2;

/// Pond ecosystem & portal events emitted for presentation and audio synthesis.
#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// `axis`: `1` = Offering<->Deep Bell (`1<->6`), `2` = Current<->Window (`2<->5`),
    /// `3` = Rain<->Hearth (`3<->4`).
    PortalResonance {
        axis: u8,
    },
    /// Emitted when a curious creature or rising Leviathan gently brushes the underside of the resting die.
    UnderSurfaceNudge {
        is_leviathan: bool,
    },
    /// Emitted when the player lets the die rest calmly inside a Spiral Basin's Quiet Eye.
    BasinAwakened,
    /// Emitted when Face-6's Deep Bell sonar sweeps across a Sunken Relic and receives a hollow stone chime reply.
    RelicSonarReply {
        attuned_face: u8,
    },
    /// Emitted when a dormant Sunken Relic awakens through die harmony or calm vigil.
    RelicAwakened {
        total_awakened: u8,
    },
    /// Emitted softly when an unseen colossal Deep Drifter glides silently across the abyssal bed beneath a calm die.
    DeepPresence,
}

/// Autonomous native species inhabiting the mystery lake/pond beneath the water-skin.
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
    /// Luminous deep-water lantern fish gliding through murky channels and lighting unseen ledges & flora.
    Lantern,
}

/// Current behavioral mood of a pond creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatureMood {
    Cruise,
    Curious,
    Feeding,
    Startled,
    HappyWiggle,
    /// Minnow or Lantern fish darting briefly toward a nearby drop-off or Spiral Basin to guide the player.
    Scouting,
    /// Calm, hypnotic slow circular orbit near a Spiral Basin's Quiet Eye.
    Reverence,
    /// Shy Koi or Turtle tucking calmly beneath a nearby Lily Pad & Kelp sanctuary during Ink Rain.
    Sheltering,
    /// Sprightly Minnow darting beneath Face-3 Ink Rain droplets to chase refracted light glints.
    Playful,
    /// Creature drifting peacefully into Face-4's Warm Lantern Hearth cone & thermal updraft beneath the portal.
    Basking,
    /// Deep inhabitant (especially a solitary Leviathan) rising from the indigo floor in answer to Face-6's Deep Bell.
    Summoned,
}

/// Native freshwater aquaculture flora thriving across miniature underwater biomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloraKind {
    /// Rooted pond kelp / broad aquatic stems commonly paired with floating lotus lily pads.
    Kelp,
    /// Long sinuous freshwater eelgrass (`Vallisneria`) rising out of murky drop-off shelves.
    Eelgrass,
    /// Whorled feathery hornwort / water milfoil spires thriving along mid-depth terraced banks.
    Hornwort,
    /// Sunlit shallow-shoal sedge reeds & cattail flower spikes reaching close to the water-skin.
    Cattail,
    /// Low rosette water-fern (`Anubias` / Java fern) fronds hugging boulders and driftwood flats.
    WaterFern,
    /// Delicate lacy dichotomous river-fan fronds swaying across terraced drop-off currents.
    RiverFan,
    /// Curved deep-grotto stalked spore-pods tipped with softly glowing bio-luminous buds.
    SporePod,
}

/// Rigid benthic environment formations anchoring miniature underwater biomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvPropKind {
    /// Clustered smooth faceted river boulders & mossy cobbles in sunlit shallows.
    RiverBoulders,
    /// Weathered gnarled submerged driftwood branch arching over gravel bars and reed meadows.
    SunkenDriftwood,
    /// Terraced flat limestone/shale ledges jutting naturally along drop-off banks.
    SteppedStones,
    /// Mossy sunken grotto stone arch with faint luminous spore-lichen flecks in deep channels.
    GrottoArch,
}

/// Ancient submerged monument architecture waiting quietly along murky shelves and channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelicKind {
    /// Tilted carved monolithic waystone with recessed rune bands and a dormant ember diamond core.
    SunkenObelisk,
    /// Half-submerged miniature sanctuary gate with a suspended stone core beneath its lintel.
    SunkenGate,
    /// Tilted concentric stone tide-dial / astrolabe that slowly turns once harmonized.
    TideDial,
}

/// Suspended underwater mote variety shaped by the surrounding miniature biome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoteKind {
    /// Fine sunlit silt & plankton fleck suspended throughout the water column.
    SiltSpeck,
    /// Delicate drifting water-blossom pollen / tiny petal speck near lotus shallows & reed meadows.
    PollenPetal,
    /// Softly pulsing bioluminescent micro-spore rising in lantern grottos and deep basin sanctuaries.
    BioSpore,
}

/// Steering target computed at the 15 Hz AI behavior cadence and followed smoothly at 60 Hz kinematics.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SteeringIntent {
    /// Desired unit horizontal travel direction in XZ.
    pub desired_dir: Vec2,
    /// Desired swimming speed in world units per second.
    pub desired_speed: f32,
    /// Desired vertical swimming depth `y` (negative below water-skin).
    pub target_y: f32,
    /// Active food pellet slot currently being pursued, if any.
    pub target_pellet: Option<usize>,
}

/// A living 3D creature natively dwelling in the mystery pond beneath the water-skin.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PondCreature {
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
    /// 0..1 trust/attachment to the die (grows when fed, called, or met calmly, then decays gently).
    pub die_affinity: f32,
    /// 0..1 subtle per-creature color variation seed.
    pub color_variant: f32,
    /// Cooldown preventing rapid repeat startles from consecutive bounces.
    pub startle_cooldown: f32,
    /// Cooldown preventing repeated under-surface nudges against the resting die.
    pub nudge_cooldown: f32,
    /// Cooldown (seconds) after an inspection, nudge, or startle before becoming curious again.
    pub curiosity_cooldown: f32,
    /// Elapsed seconds inside the current [`CreatureMood::Curious`] visit so cautious species
    /// gradually spiral closer to a motionless die while fast feeders peel away quickly.
    pub curiosity_elapsed: f32,
    /// Most recent 15 Hz behavioral steering target followed by 60 Hz locomotion.
    pub steering: SteeringIntent,
}

impl PondCreature {
    /// Unit horizontal forward direction matching `Quat::from_rotation_y(self.heading) * Vec3::X`.
    #[must_use]
    pub(crate) fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.heading.cos(), -self.heading.sin())
    }

    const fn base_cruise_speed(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 0.92,
            CreatureKind::Minnow => 1.38,
            CreatureKind::Turtle => 0.56,
            CreatureKind::Leviathan => 0.72,
            CreatureKind::Lantern => 0.86,
        }
    }

    const fn turn_rate(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 3.5,
            CreatureKind::Minnow => 6.4,
            CreatureKind::Turtle => 2.1,
            CreatureKind::Leviathan => 1.55,
            CreatureKind::Lantern => 4.2,
        }
    }

    fn eat_radius(&self) -> f32 {
        let base = match self.kind {
            CreatureKind::Koi => 0.34,
            CreatureKind::Minnow => 0.28,
            CreatureKind::Turtle => 0.36,
            CreatureKind::Leviathan => 0.58,
            CreatureKind::Lantern => 0.32,
        };
        base * self.growth.sqrt()
    }

    const fn personal_radius(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 0.62,
            CreatureKind::Minnow => 0.34,
            CreatureKind::Turtle => 0.68,
            CreatureKind::Leviathan => 1.15,
            CreatureKind::Lantern => 0.50,
        }
    }

    /// Seconds the die must rest motionless before this species grows curious enough to approach.
    /// Fast feeders investigate almost immediately; slow cautious species wait for stillness.
    const fn min_stillness_for_curiosity(&self) -> f32 {
        match self.kind {
            CreatureKind::Minnow => 0.45,
            CreatureKind::Koi => 2.8,
            CreatureKind::Lantern => 4.2,
            CreatureKind::Turtle => 5.2,
            CreatureKind::Leviathan => 8.5,
        }
    }

    /// Duration of a single [`CreatureMood::Curious`] visit before boredom sets in.
    /// Fast feeders lose interest quickly; slow cautious species linger and creep closer.
    fn curious_visit_duration(&self) -> f32 {
        match self.kind {
            CreatureKind::Minnow => 1.5 + self.wander_seed * 0.9,
            CreatureKind::Koi => 5.2 + self.wander_seed * 1.6 + self.die_affinity * 1.0,
            CreatureKind::Lantern => 5.8 + self.wander_seed * 1.6 + self.die_affinity * 1.0,
            CreatureKind::Turtle => 10.5 + self.wander_seed * 2.5 + self.die_affinity * 1.5,
            CreatureKind::Leviathan => 12.5 + self.wander_seed * 2.5 + self.die_affinity * 2.0,
        }
    }

    /// Cooldown duration (seconds) after boredom or a satisfying nudge before revisiting the die.
    fn curiosity_cooldown_duration(&self) -> f32 {
        match self.kind {
            CreatureKind::Minnow => 11.0 + self.wander_seed * 6.0,
            CreatureKind::Koi => 15.0 + self.wander_seed * 7.0,
            CreatureKind::Lantern => 16.0 + self.wander_seed * 7.0,
            CreatureKind::Turtle => 19.0 + self.wander_seed * 8.0,
            CreatureKind::Leviathan => 26.0 + self.wander_seed * 10.0,
        }
    }

    /// Max fraction that `die_affinity` can shift a creature's home territory toward the die,
    /// keeping native species rooted in their shoals, drop-offs, and Spiral Basins.
    const fn home_leash_weight(&self) -> f32 {
        match self.kind {
            CreatureKind::Minnow => 0.20,
            CreatureKind::Koi => 0.32,
            CreatureKind::Lantern => 0.26,
            CreatureKind::Turtle => 0.24,
            CreatureKind::Leviathan => 0.16,
        }
    }

    /// Baseline breathing room (world units) a cruising creature keeps around the die.
    const fn cruise_comfort_radius(&self) -> f32 {
        match self.kind {
            CreatureKind::Minnow => 3.5,
            CreatureKind::Koi => 3.8,
            CreatureKind::Lantern => 4.5,
            CreatureKind::Turtle => 4.2,
            CreatureKind::Leviathan => 5.4,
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

/// A native freshwater flora sanctuary: rooted aquatic plant + optional floating lotus lily pad & duckweed drift.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PondHabitat {
    pub pos_xz: Vec2,
    pub kelp_offset_xz: Vec2,
    pub cell: (i32, i32),
    pub biome: BiomeKind,
    pub yaw: f32,
    pub scale: f32,
    pub rise: f32,
    pub age: f32,
    /// Vertical bob displacement when waves, rain, or sheltering fish nudge the floating canopy.
    pub bob: f32,
    pub bob_vel: f32,
    pub pulse: f32,
    /// 0..1 lotus fullness & flora vibrancy warmed by Face 4's Warm Lantern Hearth.
    pub bloom: f32,
    pub flora: FloraKind,
    pub has_lily_pad: bool,
    pub has_duckweed: bool,
}

/// A grounded rigid benthic formation (river boulders, driftwood arch, stepped stone shelf, or grotto arch).
#[derive(Clone, Copy, Debug)]
pub struct EnvProp {
    pub pos_xz: Vec2,
    pub cell: (i32, i32),
    pub kind: EnvPropKind,
    pub biome: BiomeKind,
    pub yaw: f32,
    pub scale: f32,
    /// Decaying 0..1 reactive highlight pulse (Deep Bell sonar, Warm Hearth, or impact wave).
    pub pulse: f32,
}

/// An ancient submerged monument attuned silently to one die face (`1..=6`), etched with a
/// hidden lakebed pip-constellation seal that awakens through face harmony or calm vigil.
#[derive(Clone, Copy, Debug)]
pub struct SunkenRelic {
    pub id: u64,
    pub pos_xz: Vec2,
    pub cell: (i32, i32),
    pub kind: RelicKind,
    pub yaw: f32,
    pub scale: f32,
    /// Die face (`1..=6`) that harmonizes and awakens this relic when rolled nearby.
    pub attuned_face: u8,
    /// Whether this relic has been permanently awakened.
    pub awakened: bool,
    /// Smooth `0..1` inner core glow (rises to `1.0` once awakened).
    pub awake_glow: f32,
    /// Decaying `0..1` reactive shimmer pulse (Deep Bell sonar, Hearth, Mirror Window, impact).
    pub pulse: f32,
    /// Smooth `0..1` lakebed pip-constellation visibility (revealed by Window, Hearth, sonar, or awakening).
    pub reveal: f32,
    /// Smooth `0..1` stillness accumulation while the die rests calmly over this dormant relic.
    pub stillness_charge: f32,
}

/// An unseen colossal abyssal silhouette gliding slowly across the deep lakebed below optical reach.
#[derive(Clone, Copy, Debug)]
pub struct DeepDrifter {
    pub active: bool,
    pub pos_xz: Vec2,
    /// Travel heading in radians (`0` = `+X`, forward = `(cos h, -sin h)`).
    pub heading: f32,
    pub speed: f32,
    /// Continuous undulating serpentine spine phase.
    pub phase: f32,
    /// Smooth `0..1` shadow presence (fades in slowly and recedes when water is agitated).
    pub presence: f32,
    /// Smooth `0..1` dorsal constellation reveal when illuminated by Mirror Window, Hearth, or Deep Bell.
    pub reveal: f32,
    pub age: f32,
    pub max_age: f32,
    pub cooldown: f32,
    pub announced: bool,
}

impl Default for DeepDrifter {
    fn default() -> Self {
        Self {
            active: false,
            pos_xz: Vec2::ZERO,
            heading: 0.0,
            speed: 0.68,
            phase: 0.0,
            presence: 0.0,
            reveal: 0.0,
            age: 0.0,
            max_age: 24.0,
            cooldown: 14.0,
            announced: false,
        }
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

/// Suspended 3D underwater mote (silt/plankton speck, drifting pollen petal, or luminous bio-spore).
#[derive(Clone, Copy, Debug)]
pub struct WaterMote {
    pub pos: Vec3,
    pub vel: Vec3,
    pub kind: MoteKind,
    pub base_scale: f32,
    pub drift_seed: f32,
    pub age: f32,
    pub max_age: f32,
    pub pulse: f32,
    pub active: bool,
}

impl Default for WaterMote {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            kind: MoteKind::SiltSpeck,
            base_scale: 0.025,
            drift_seed: 0.0,
            age: 0.0,
            max_age: 10.0,
            pulse: 0.0,
            active: false,
        }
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
#[derive(Clone, Debug)]
pub struct WorldState {
    pub(crate) creatures: Vec<PondCreature>,
    pub(crate) pellets: [FoodPellet; MAX_PELLETS],
    pub(crate) pellet_cursor: usize,
    pub(crate) habitats: Vec<PondHabitat>,
    pub(crate) env_props: Vec<EnvProp>,
    pub(crate) relics: Vec<SunkenRelic>,
    pub(crate) drifter: DeepDrifter,
    pub(crate) bubbles: [PondBubble; MAX_BUBBLES],
    pub(crate) bubble_cursor: usize,
    pub(crate) motes: [WaterMote; MAX_MOTES],
    pub(crate) pond_ripples: [PondRipple; MAX_POND_RIPPLES],
    pub(crate) ripple_cursor: usize,
    /// Last settled face (`1..=6`, or `0` before first roll) used to detect opposite-face harmony.
    pub(crate) last_settled_face: u8,
    /// Decaying 0..1 celebratory camera breath when Deep Bell rings, Mirror Window opens, or a Basin awakens.
    pub(crate) camera_awe: f32,
    /// Decaying 0..1 excitement across the pond right after food is offered.
    pub(crate) feeding_excitement: f32,
    /// Invisible water calmness (`0.0` agitated by frantic tapping .. `1.0` crystal-clear stillness).
    pub(crate) calmness: f32,
    /// Continuous seconds the die has rested calmly without taps or bounces, coaxing slow
    /// cautious species (`Turtle`, `Koi`, `Lantern`, `Leviathan`) to gradually approach and nudge it.
    pub(crate) die_still_time: f32,
    /// Nearest Spiral Basin weird attractor to the die.
    pub(crate) active_basin: SpiralBasin,
    /// Smooth `0..1` stillness accumulation while the die rests inside `active_basin`'s Quiet Eye.
    pub(crate) basin_eye_charge: f32,
    /// Decaying `0..1` luminous bloom emitted when a Spiral Basin awakens.
    pub(crate) basin_awakening_pulse: f32,
    /// Cumulative `0..1` pond mystery resonance deepened by awakening relics and encountering the unseen.
    pub(crate) mystery_resonance: f32,
    /// Total distinct Sunken Relics awakened during this session.
    pub(crate) awakened_relic_count: u8,

    // === PORTAL FIELD STATES (TRANSMITTED ACROSS THE WATER-SKIN BY FACES 2..5 & OPPOSITE HARMONY) ===
    pub(crate) current_center_xz: Vec2,
    pub(crate) current_dir: Vec2,
    pub(crate) current_strength: f32,
    pub(crate) rain_center_xz: Vec2,
    pub(crate) rain_timer: f32,
    pub(crate) rain_drop_accum: f32,
    pub(crate) hearth_center_xz: Vec2,
    pub(crate) hearth_glow: f32,
    pub(crate) hearth_bubble_accum: f32,
    pub(crate) clarity_center_xz: Vec2,
    pub(crate) clarity_window: f32,
    pub(crate) resonance_pulse: f32,

    // === TWO-WAY PORTAL PUSHBACK (CREATURES BRUSHING THE UNDERSIDE OF THE RESTING DIE) ===
    pub(crate) under_nudge_y: f32,
    pub(crate) under_nudge_vel_y: f32,
    pub(crate) under_nudge_tilt: Vec2,
    pub(crate) under_nudge_tilt_vel: Vec2,
    pub(crate) under_nudge_audio_cooldown: f32,

    /// Total settled rolls that have resonated through the portal.
    pub(crate) total_creations: u64,
    pub(crate) next_creature_id: u64,
    pub(crate) last_tap_time_sec: f64,
    pub(crate) basin_bubble_timer: f32,
    pub(crate) relic_bubble_timer: f32,
    pub(crate) awakened_basins: Vec<u64>,
    pub(crate) awakened_relics: Vec<u64>,
    pub(crate) populated_cells: Vec<(i32, i32)>,
    pub(crate) prng_state: u64,
    pub(crate) eat_audio_cooldown: f32,
    pub(crate) startle_audio_cooldown: f32,
    /// Marks that an immediate discrete event (impact/settle) mutated creature moods and merits
    /// a fresh steering evaluation on the next tick.
    pub(crate) behavior_dirty: bool,
}

impl WorldState {
    const DEFAULT_PRNG_SEED: u64 = 0x51A7_9E37_4B2C_1D0F;

    /// Creates a new pond world using the canonical deterministic default seed.
    #[must_use]
    pub fn new() -> Self {
        Self::with_seed(Self::DEFAULT_PRNG_SEED)
    }

    /// Creates a new pond world seeded deterministically from `seed`.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        let mut world = Self {
            creatures: Vec::with_capacity(MAX_CREATURES),
            pellets: [FoodPellet::default(); MAX_PELLETS],
            pellet_cursor: 0,
            habitats: Vec::with_capacity(MAX_HABITATS),
            env_props: Vec::with_capacity(MAX_ENV_PROPS),
            relics: Vec::with_capacity(MAX_RELICS),
            drifter: DeepDrifter::default(),
            bubbles: [PondBubble::default(); MAX_BUBBLES],
            bubble_cursor: 0,
            motes: [WaterMote::default(); MAX_MOTES],
            pond_ripples: [PondRipple::default(); MAX_POND_RIPPLES],
            ripple_cursor: 0,
            last_settled_face: 0,
            camera_awe: 0.0,
            feeding_excitement: 0.0,
            calmness: 0.68,
            die_still_time: 0.0,
            active_basin: nearest_basin(Vec2::ZERO),
            basin_eye_charge: 0.0,
            basin_awakening_pulse: 0.0,
            mystery_resonance: 0.0,
            awakened_relic_count: 0,
            current_center_xz: Vec2::ZERO,
            current_dir: Vec2::X,
            current_strength: 0.0,
            rain_center_xz: Vec2::ZERO,
            rain_timer: 0.0,
            rain_drop_accum: 0.0,
            hearth_center_xz: Vec2::ZERO,
            hearth_glow: 0.0,
            hearth_bubble_accum: 0.0,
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
            last_tap_time_sec: -10.0,
            basin_bubble_timer: 0.0,
            relic_bubble_timer: 0.0,
            awakened_basins: Vec::new(),
            awakened_relics: Vec::new(),
            populated_cells: Vec::new(),
            prng_state: if seed == 0 {
                Self::DEFAULT_PRNG_SEED
            } else {
                seed
            },
            eat_audio_cooldown: 0.0,
            startle_audio_cooldown: 0.0,
            behavior_dirty: true,
        };
        world.sync_native_ecology(Vec2::ZERO);
        world.seed_initial_motes(Vec2::ZERO);
        world
    }

    /// Consumes and clears the event-triggered behavior refresh flag.
    pub const fn take_behavior_dirty(&mut self) -> bool {
        let dirty = self.behavior_dirty;
        self.behavior_dirty = false;
        dirty
    }

    /// Invisible water calmness (`0.0` agitated .. `1.0` crystal-clear stillness).
    #[must_use]
    pub const fn calmness(&self) -> f32 {
        self.calmness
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

    /// Local current intensity around a habitat for swaying kelp reeds.
    #[must_use]
    pub fn habitat_current_boost(&self, pos_xz: Vec2) -> f32 {
        self.portal_current_flow(pos_xz).length().clamp(0.0, 1.0)
    }

    /// Smooth `0..1` rising thermal updraft strength at `pos_xz` inside Face 4's Warm Lantern Hearth.
    #[must_use]
    pub fn thermal_updraft_at(&self, pos_xz: Vec2) -> f32 {
        if self.hearth_glow < 0.01 {
            return 0.0;
        }
        let d2 = pos_xz.distance_squared(self.hearth_center_xz);
        (-d2 / (3.4 * 3.4)).exp() * self.hearth_glow.clamp(0.0, 1.0)
    }

    /// Records a user tap/roll cadence event at canonical `sim_time_sec`.
    pub fn on_user_tap(&mut self, sim_time_sec: f64) {
        let since_last = (sim_time_sec - self.last_tap_time_sec).max(0.0);
        self.last_tap_time_sec = sim_time_sec;
        self.die_still_time = 0.0;
        let agitation = if since_last < 0.55 {
            0.24
        } else if since_last < 1.35 {
            0.12
        } else {
            0.05
        };
        self.calmness = (self.calmness - agitation).clamp(0.08, 1.0);
        if since_last < 0.85 {
            self.basin_eye_charge *= 0.45;
        }
    }

    /// Number of currently active uneaten food pellets in the pond.
    #[must_use]
    pub fn active_pellet_count(&self) -> usize {
        self.pellets.iter().filter(|p| p.active).count()
    }

    /// Local pond life richness around `pos_xz` (`0..1`) so the camera breathes gently wider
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
                    CreatureKind::Lantern => 0.11,
                    CreatureKind::Minnow => 0.06,
                };
                score += (1.0 - d / 5.8) * w;
            }
        }
        for h in &self.habitats {
            let d = h.pos_xz.distance(pos_xz);
            if d < 5.5 {
                score += (1.0 - d / 5.5) * 0.065;
            }
        }
        for p in &self.env_props {
            let d = p.pos_xz.distance(pos_xz);
            if d < 5.2 {
                score += (1.0 - d / 5.2) * 0.055;
            }
        }
        let pellet_bonus = (self.active_pellet_count() as f32 * 0.05).min(0.24);
        let portal_bonus = (self.clarity_window * 0.16 + self.hearth_glow * 0.12).min(0.22);
        (score + pellet_bonus + portal_bonus).clamp(0.0, 1.0)
    }

    /// Steps the damped two-way portal under-surface nudge spring at the 120 Hz physics rate.
    pub fn step_under_nudge_spring(&mut self, dt: f32) {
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
    }

    /// Called whenever the die bounces onto the water-skin; vibrates the pond underneath!
    #[expect(
        clippy::too_many_lines,
        reason = "dispatches water-skin impact impulses across ripples, flora, props, relics, motes, and startled creatures"
    )]
    pub fn on_die_impact(&mut self, impact_pos: Vec3, intensity: f32) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let hit_xz = Vec2::new(impact_pos.x, impact_pos.z);

        if intensity > 0.20 {
            self.die_still_time = 0.0;
        }

        if intensity > 0.24 {
            self.spawn_pond_ripple(hit_xz, 0, 2.3 + intensity * 1.1, 1.1, intensity * 0.72);
            if intensity > 0.45 {
                let r = self.rand_range(0.04, 0.065);
                self.spawn_bubble(Vec3::new(hit_xz.x, -0.35, hit_xz.y), r);
            }
        }

        for h in &mut self.habitats {
            let d = h.pos_xz.distance(hit_xz);
            if d < 3.2 {
                let falloff = 1.0 - d / 3.2;
                h.bob_vel -= falloff * intensity * 0.95;
                h.pulse = h.pulse.max(falloff * intensity * 0.65);
            }
        }
        for p in &mut self.env_props {
            let d = p.pos_xz.distance(hit_xz);
            if d < 3.4 {
                let falloff = 1.0 - d / 3.4;
                p.pulse = p.pulse.max(falloff * intensity * 0.50);
            }
        }
        for r in &mut self.relics {
            let d = r.pos_xz.distance(hit_xz);
            if d < 4.2 {
                let falloff = 1.0 - d / 4.2;
                r.pulse = r.pulse.max(falloff * intensity * 0.62);
                r.reveal = r.reveal.max(falloff * intensity * 0.48);
            }
        }
        // Gently swirl nearby suspended silt & pollen motes outward/upward like a pebble splash.
        if intensity > 0.16 {
            for m in &mut self.motes {
                if !m.active {
                    continue;
                }
                let mxz = Vec2::new(m.pos.x, m.pos.z);
                let delta = mxz - hit_xz;
                let dist = delta.length();
                if dist < 3.6 {
                    let falloff = (1.0 - dist / 3.6) * intensity;
                    let away = if dist > 1e-3 { delta / dist } else { Vec2::X };
                    let swirl = Vec2::new(-away.y, away.x) * 0.45;
                    let kick = (away * 0.78 + swirl) * (falloff * 0.95);
                    m.vel.x += kick.x;
                    m.vel.z += kick.y;
                    m.vel.y += falloff * 0.24;
                    m.pulse = m.pulse.max(falloff * 0.72);
                }
            }
        }

        let mut startled = 0u8;
        if intensity > 0.30 {
            for c in &mut self.creatures {
                if c.mood == CreatureMood::Feeding || c.mood == CreatureMood::Summoned {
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
                if c.startle_cooldown <= 0.0 && dist < startle_r {
                    let away = if dist > 1e-3 { delta / dist } else { Vec2::X };
                    let burst = match c.kind {
                        CreatureKind::Minnow => 2.5,
                        CreatureKind::Koi => 1.8,
                        CreatureKind::Lantern => 1.45,
                        CreatureKind::Turtle => 0.85,
                        CreatureKind::Leviathan => 0.75,
                    };
                    c.vel.x += away.x * burst * intensity;
                    c.vel.z += away.y * burst * intensity;
                    c.vel.y -= 0.45 * intensity;
                    c.mood = CreatureMood::Startled;
                    c.mood_timer = 0.36;
                    c.startle_cooldown = 0.85;
                    c.die_affinity = (c.die_affinity - 0.08 * intensity).max(0.15);
                    c.curiosity_cooldown = c.curiosity_cooldown.max(4.5 + c.wander_seed * 3.0);
                    c.curiosity_elapsed = 0.0;
                    startled = startled.saturating_add(1);
                } else if c.mood == CreatureMood::Curious
                    && c.kind != CreatureKind::Minnow
                    && dist < 3.6
                {
                    // Cautious slower species pull back when the die bounces nearby.
                    c.mood = CreatureMood::Cruise;
                    c.mood_timer = 0.0;
                    c.curiosity_elapsed = 0.0;
                    c.curiosity_cooldown = c.curiosity_cooldown.max(3.5 + c.wander_seed * 2.5);
                    self.behavior_dirty = true;
                }
            }
        }

        if startled > 0 {
            self.behavior_dirty = true;
            if self.startle_audio_cooldown <= 0.0 {
                self.startle_audio_cooldown = 0.45;
                events.push(WorldEvent::CreatureStartled { count: startled });
            }
        }

        events
    }

    /// Invoked whenever the die finishes rolling and settles flat on `face` (`1..=6`).
    #[expect(
        clippy::too_many_lines,
        reason = "6-face portal settlement dispatcher spanning opposite-face resonance axes"
    )]
    pub fn on_die_settled(
        &mut self,
        face: u8,
        die_pos: Vec3,
        yaw: f32,
        travel_dir: Vec2,
        sim_time_sec: f32,
    ) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let pos_xz = Vec2::new(die_pos.x, die_pos.z);
        let prev_face = self.last_settled_face;
        self.last_settled_face = face;
        self.total_creations += 1;
        self.behavior_dirty = true;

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
            1 => {
                self.drop_food_cluster(pos_xz, 7, yaw, local_depth);
                self.spawn_pond_ripple(pos_xz, 1, 3.2, 2.0, 1.0);
                if opposite_axis == Some(1) {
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
                        c.die_affinity = (c.die_affinity + 0.10).min(1.0);
                        c.pulse = c.pulse.max(0.65);
                        if c.mood == CreatureMood::Startled || c.mood == CreatureMood::Sheltering {
                            c.mood = CreatureMood::Cruise;
                            c.mood_timer = 0.0;
                        }
                    }
                }
                7
            }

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
                            c.die_affinity = (c.die_affinity + 0.04).min(1.0);
                        }
                        stirred = stirred.saturating_add(1);
                    }
                }
                stirred.max(2)
            }

            3 => {
                self.rain_center_xz = pos_xz;
                self.rain_timer = RAIN_DURATION;
                self.rain_drop_accum = 0.0;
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

            4 => {
                self.hearth_center_xz = pos_xz;
                self.hearth_glow = 1.0;
                self.hearth_bubble_accum = 0.0;
                self.rain_timer *= 0.25;
                self.spawn_pond_ripple(pos_xz, 1, 2.5, 1.95, 0.82);

                // Warm existing native flora inside the lantern pool (never spawning new plants)
                // and spark initial photosynthetic oxygen pearling along their fronds.
                let bloom_boost = if opposite_axis == Some(3) { 0.65 } else { 0.42 };
                let mut warmed = 0u8;
                let mut pearling_spots: Vec<Vec2> = Vec::new();
                for h in &mut self.habitats {
                    let d = h.pos_xz.distance(pos_xz);
                    if d < 7.8 {
                        h.bloom = (h.bloom + bloom_boost).min(1.0);
                        h.pulse = 1.0;
                        h.bob_vel += 0.35;
                        pearling_spots.push(h.pos_xz);
                        warmed = warmed.saturating_add(1);
                    }
                }
                for p in &mut self.env_props {
                    let d = p.pos_xz.distance(pos_xz);
                    if d < 7.2 {
                        p.pulse = p.pulse.max((1.0 - d / 7.2) * 0.85);
                    }
                }
                for m in &mut self.motes {
                    if !m.active {
                        continue;
                    }
                    let d = Vec2::new(m.pos.x, m.pos.z).distance(pos_xz);
                    if d < 4.5 {
                        m.pulse = m.pulse.max((1.0 - d / 4.5) * 0.90);
                        m.vel.y += 0.16 * (1.0 - d / 4.5);
                    }
                }
                for spot in pearling_spots {
                    let pearl_y = (bed_y(spot) * 0.45).clamp(-1.60, -0.42);
                    for _ in 0..2 {
                        let ox = self.rand_range(-0.32, 0.32);
                        let oz = self.rand_range(-0.32, 0.32);
                        let r = self.rand_range(0.026, 0.044);
                        self.spawn_bubble(Vec3::new(spot.x + ox, pearl_y, spot.y + oz), r);
                    }
                }

                // Immediate rising thermal plume from the warmed bed / midwater beneath the portal,
                // giving tactile warmth even over bare shoals, steep drop-offs, and murky troughs.
                let plume_base_y = (bed_y(pos_xz) + 0.32).clamp(-3.10, -0.58);
                let plume_count = if opposite_axis == Some(3) { 6 } else { 4 };
                for i in 0..plume_count {
                    let a = yaw + (i as f32) * (std::f32::consts::TAU / plume_count as f32);
                    let rad = 0.24 + (i as f32) * 0.14;
                    let y = self.rand_range(plume_base_y, -0.45);
                    let r = self.rand_range(0.028, 0.048);
                    self.spawn_bubble(
                        Vec3::new(pos_xz.x + a.cos() * rad, y, pos_xz.y - a.sin() * rad),
                        r,
                    );
                }

                // Shallow swimmers gather to bask in the warm updraft, while deep Lantern fish are
                // drawn upward out of murky shelves toward the matching warm lantern cone.
                let lantern_reach = if opposite_axis == Some(3) { 16.0 } else { 13.5 };
                for c in &mut self.creatures {
                    if c.mood == CreatureMood::Feeding || c.mood == CreatureMood::Summoned {
                        continue;
                    }
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if c.kind == CreatureKind::Lantern && d < lantern_reach {
                        c.mood = CreatureMood::Basking;
                        c.mood_timer = if opposite_axis == Some(3) { 8.4 } else { 6.6 };
                        c.die_affinity = (c.die_affinity + 0.12).min(1.0);
                        c.pulse = 1.0;
                        warmed = warmed.saturating_add(1);
                    } else if c.kind == CreatureKind::Leviathan && d < 10.5 {
                        c.die_affinity = (c.die_affinity + 0.05).min(1.0);
                        c.pulse = c.pulse.max(0.60);
                    } else if d < 8.5 {
                        c.mood = CreatureMood::Basking;
                        c.mood_timer = if opposite_axis == Some(3) { 7.5 } else { 5.8 };
                        c.die_affinity = (c.die_affinity + 0.07).min(1.0);
                        c.pulse = c.pulse.max(0.72);
                        warmed = warmed.saturating_add(1);
                    }
                }
                let awe_boost = if opposite_axis == Some(3) { 0.35 } else { 0.16 };
                self.camera_awe = (self.camera_awe + awe_boost).min(1.0);
                warmed.max(1)
            }

            5 => {
                self.clarity_center_xz = pos_xz;
                self.clarity_window = 1.0;
                self.calmness = (self.calmness + 0.55).min(1.0);
                self.camera_awe =
                    (self.camera_awe + if opposite_axis == Some(2) { 0.52 } else { 0.30 }).min(1.0);
                self.spawn_pond_ripple(pos_xz, 0, 2.2, 2.1, 0.75);

                let attr = attractor_flow(pos_xz, sim_time_sec);
                if attr.in_eye > 0.45 {
                    self.basin_eye_charge = (self.basin_eye_charge + 0.36).min(0.96);
                }

                for i in 0..5 {
                    let a = yaw + (i as f32) * (std::f32::consts::TAU / 5.0);
                    let r = self.rand_range(0.042, 0.066);
                    self.spawn_bubble(
                        Vec3::new(pos_xz.x + a.cos() * 0.55, -0.78, pos_xz.y - a.sin() * 0.55),
                        r,
                    );
                }

                let mut revealed = 0u8;
                let mut candidates: Vec<(usize, f32)> = Vec::new();
                let mut existing_curious = 0usize;
                for (idx, c) in self.creatures.iter_mut().enumerate() {
                    if c.mood == CreatureMood::Curious {
                        existing_curious += 1;
                    }
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if d < 10.5 && c.mood != CreatureMood::Feeding {
                        c.die_affinity = (c.die_affinity + 0.06).min(1.0);
                        c.pulse = c.pulse.max(0.55);
                        c.curiosity_cooldown *= 0.45;
                        if c.mood == CreatureMood::Cruise || c.mood == CreatureMood::Startled {
                            candidates.push((idx, d));
                        }
                        revealed = revealed.saturating_add(1);
                    }
                }
                // Invite only the closest few observers into Curious so Mirror Window opens a
                // calm window onto the pond instead of pulling a crowd under the die.
                candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
                let slots = MAX_CURIOUS_VISITORS.saturating_sub(existing_curious);
                for (idx, _) in candidates.into_iter().take(slots) {
                    let c = &mut self.creatures[idx];
                    c.mood = CreatureMood::Curious;
                    c.mood_timer = c.curious_visit_duration();
                    c.curiosity_elapsed = 0.0;
                }
                revealed.max(1)
            }

            6 => {
                self.spawn_pond_ripple(pos_xz, 2, POND_CALL_SPEED, POND_CALL_MAX_AGE, 1.25);
                self.camera_awe = 1.0;

                let deep_y = (bed_y(pos_xz) + 0.65).clamp(-5.8, -1.65);
                for _ in 0..7 {
                    let ox = self.rand_range(-0.65, 0.65);
                    let oz = self.rand_range(-0.65, 0.65);
                    let y = self.rand_range(deep_y, -0.75);
                    let r = self.rand_range(0.052, 0.088);
                    self.spawn_bubble(Vec3::new(pos_xz.x + ox, y, pos_xz.y + oz), r);
                }

                let summon_r = if opposite_axis == Some(1) { 26.0 } else { 20.0 };
                let mut summoned = 0u8;
                for c in &mut self.creatures {
                    let d = Vec2::new(c.pos.x, c.pos.z).distance(pos_xz);
                    if c.kind == CreatureKind::Leviathan && d < summon_r {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 12.0;
                        c.die_affinity = (c.die_affinity + 0.18).min(1.0);
                        c.pulse = 1.0;
                        summoned = summoned.saturating_add(1);
                    } else if (c.kind == CreatureKind::Turtle || c.kind == CreatureKind::Lantern)
                        && d < 14.5
                        && c.mood != CreatureMood::Feeding
                    {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 7.5;
                        c.die_affinity = (c.die_affinity + 0.11).min(1.0);
                        c.pulse = 1.0;
                        summoned = summoned.saturating_add(1);
                    }
                }
                summoned.max(1)
            }

            _ => 0,
        };

        // Illuminate nearby Sunken Relics & any passing Deep Drifter under Hearth (4), Mirror Window (5), or Deep Bell (6).
        if matches!(face, 4..=6) {
            let reveal_r = if face == 6 { 12.0 } else { 8.5 };
            for r in &mut self.relics {
                let d = r.pos_xz.distance(pos_xz);
                if d < reveal_r {
                    let w = (1.0 - d / reveal_r).clamp(0.25, 1.0);
                    r.reveal = r.reveal.max(w);
                    r.pulse = r.pulse.max(w * 0.85);
                }
            }
            if self.drifter.active && self.drifter.pos_xz.distance(pos_xz) < 11.5 {
                self.drifter.reveal = self.drifter.reveal.max(0.95);
            }
        }

        // Check whether settling on a relic's attuned face (or opposite-face harmony) awakens a dormant relic.
        let mut to_awaken: Vec<usize> = Vec::new();
        for (idx, r) in self.relics.iter().enumerate() {
            if r.awakened {
                continue;
            }
            let d = r.pos_xz.distance(pos_xz);
            let face_match = face == r.attuned_face && d < 3.85;
            let harmony_match = opposite_axis.is_some() && d < 3.35;
            if face_match || harmony_match {
                to_awaken.push(idx);
            }
        }
        for idx in to_awaken {
            self.awaken_relic(idx, &mut events);
        }

        events.push(WorldEvent::FaceSettled { face, effect_count });
        events
    }

    /// **15 Hz Ecology & AI Behavior Pass:**
    /// Hydrates/retires regional ecology, evaluates creature mood transitions, nearest-pellet targets,
    /// `O(N^2)` separation/boids/Leviathan-parting, drop-off cliff sensing, and writes each creature's
    /// [`SteeringIntent`] to be followed smoothly by [`Self::step_kinematics`].
    #[expect(
        clippy::too_many_lines,
        reason = "creature AI mood state machine, neighbor boids, and terrain-sensing pass"
    )]
    pub fn step_behavior(
        &mut self,
        die_pos: Vec3,
        die_is_resting: bool,
        die_speed: f32,
        sim_time_sec: f32,
    ) {
        let die_xz = Vec2::new(die_pos.x, die_pos.z);
        self.sync_native_ecology(die_xz);

        let die_attr = attractor_flow(die_xz, sim_time_sec);
        self.active_basin = die_attr.basin;

        let count = self.creatures.len();
        if count == 0 {
            return;
        }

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

        let elapsed = sim_time_sec;
        let excitement = self.feeding_excitement;
        let calmness = self.calmness;
        let die_still = self.die_still_time;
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
        let calm_depth_shift = (calmness - 0.55) * 0.58 + clarity * 0.24;
        let max_curious = if clarity > 0.25 {
            MAX_CURIOUS_VISITORS + 1
        } else {
            MAX_CURIOUS_VISITORS
        };
        let mut curious_count = self
            .creatures
            .iter()
            .take(n)
            .filter(|c| c.mood == CreatureMood::Curious)
            .count();

        for i in 0..n {
            let c = &mut self.creatures[i];

            let detect_r = match c.kind {
                CreatureKind::Leviathan => 12.5,
                CreatureKind::Lantern => 11.2,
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

            if c.mood_timer <= 0.0 {
                match c.mood {
                    CreatureMood::Startled
                    | CreatureMood::Scouting
                    | CreatureMood::Sheltering
                    | CreatureMood::Playful => {
                        c.mood = CreatureMood::Cruise;
                    }
                    CreatureMood::Basking | CreatureMood::Summoned => {
                        c.mood = CreatureMood::Cruise;
                        c.curiosity_cooldown = c.curiosity_cooldown.max(6.0 + c.wander_seed * 4.5);
                    }
                    CreatureMood::Curious => {
                        c.mood = CreatureMood::Cruise;
                        c.curiosity_elapsed = 0.0;
                        c.curiosity_cooldown = c.curiosity_cooldown_duration();
                        curious_count = curious_count.saturating_sub(1);
                    }
                    CreatureMood::HappyWiggle => {
                        // Fast feeders zip away quickly after a bite; slower fish may briefly
                        // linger in Curious only if there is room and the die is resting.
                        if c.kind != CreatureKind::Minnow
                            && die_is_resting
                            && curious_count < max_curious
                            && c.curiosity_cooldown <= 0.0
                        {
                            c.mood = CreatureMood::Curious;
                            c.mood_timer = c.curious_visit_duration() * 0.65;
                            c.curiosity_elapsed = 0.0;
                            curious_count += 1;
                        } else {
                            c.mood = CreatureMood::Cruise;
                            c.curiosity_cooldown =
                                c.curiosity_cooldown.max(if c.kind == CreatureKind::Minnow {
                                    7.0 + c.wander_seed * 5.0
                                } else {
                                    4.5 + c.wander_seed * 3.0
                                });
                        }
                    }
                    _ => {}
                }
            }

            if best_pellet.is_some()
                && c.mood != CreatureMood::Startled
                && c.mood != CreatureMood::HappyWiggle
            {
                if c.mood == CreatureMood::Curious {
                    curious_count = curious_count.saturating_sub(1);
                    c.curiosity_elapsed = 0.0;
                }
                c.mood = CreatureMood::Feeding;
            } else if best_pellet.is_none() && c.mood == CreatureMood::Feeding {
                c.mood = CreatureMood::Cruise;
                if c.kind == CreatureKind::Minnow {
                    // Fast feeders get bored quickly once pellets are gone.
                    c.curiosity_cooldown = c.curiosity_cooldown.max(6.5 + c.wander_seed * 4.0);
                }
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
                    || c.kind == CreatureKind::Lantern
                    || (c.kind == CreatureKind::Koi && calmness > 0.58))
            {
                if c.mood == CreatureMood::Curious {
                    curious_count = curious_count.saturating_sub(1);
                    c.curiosity_elapsed = 0.0;
                }
                c.mood = CreatureMood::Reverence;
                c.mood_timer = 1.4;
            } else if c.mood == CreatureMood::Reverence && (!near_eye || c.mood_timer <= 0.0) {
                c.mood = CreatureMood::Cruise;
            }

            let mut target_pellet = None;

            match c.mood {
                CreatureMood::Feeding => {
                    if let Some((p_idx, _)) = best_pellet {
                        target_pellet = Some(p_idx);
                        let p_pos = self.pellets[p_idx].pos;
                        let to_food_xz = Vec2::new(p_pos.x - c.pos.x, p_pos.z - c.pos.z);
                        let food_dir = to_food_xz.normalize_or_zero();
                        steer_xz += food_dir * 2.6;
                        target_y = p_pos.y;
                        desired_speed *= match c.kind {
                            CreatureKind::Koi => 1.85,
                            CreatureKind::Minnow => 1.80,
                            CreatureKind::Turtle => 1.75,
                            CreatureKind::Lantern => 1.70,
                            CreatureKind::Leviathan => 1.55,
                        };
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
                    target_y = if c.kind == CreatureKind::Lantern {
                        -0.68
                    } else {
                        -0.32
                    };
                    desired_speed *= 1.15;
                }
                CreatureMood::Sheltering => {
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
                    let to_hearth = hearth_center - c_xz;
                    let dh = to_hearth.length();
                    let base_orbit = match c.kind {
                        CreatureKind::Leviathan => 2.15,
                        CreatureKind::Lantern => 1.55,
                        CreatureKind::Koi => 1.48,
                        CreatureKind::Turtle => 1.35,
                        CreatureKind::Minnow => 1.25,
                    };
                    let orbit_r = base_orbit + c.wander_seed * 0.55;
                    let sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if dh > 0.05 {
                        let rad = to_hearth / dh;
                        let tang = Vec2::new(-rad.y, rad.x) * sign;
                        let pull = ((dh - orbit_r) * 0.85).clamp(-1.2, 1.8);
                        steer_xz += tang * 1.05 + rad * pull;
                    }
                    let thermal_lift = hearth_glow * 0.09;
                    target_y = match c.kind {
                        CreatureKind::Leviathan => -0.88 + thermal_lift,
                        // Deep Lantern fish ascend out of murky channels into the warm lantern beam.
                        CreatureKind::Lantern => -0.82 + hearth_glow * 0.16,
                        CreatureKind::Turtle => -0.34 + thermal_lift,
                        CreatureKind::Koi => -0.36 + thermal_lift,
                        CreatureKind::Minnow => -0.30 + thermal_lift * 0.7,
                    };
                    desired_speed *= if c.kind == CreatureKind::Lantern && dh > 3.2 {
                        1.15
                    } else {
                        0.76
                    };
                    if hearth_glow < 0.08 && c.mood_timer > 0.8 {
                        c.mood_timer = 0.8;
                    }
                }
                CreatureMood::Summoned => {
                    let base_orbit = match c.kind {
                        CreatureKind::Leviathan => 1.75,
                        CreatureKind::Lantern => 1.55,
                        _ => 1.38,
                    };
                    let orbit_r = base_orbit + c.wander_seed * 0.45;
                    let sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if dist_to_die > 0.08 {
                        let rad = to_die_xz / dist_to_die;
                        let tang = Vec2::new(-rad.y, rad.x) * sign;
                        let approach = ((dist_to_die - orbit_r) * 0.82).clamp(-0.9, 2.2);
                        steer_xz += rad * approach + tang * 1.15;
                    }
                    target_y = match c.kind {
                        CreatureKind::Leviathan => {
                            let near = (1.0 - (dist_to_die / 6.5).clamp(0.0, 1.0)).powi(2);
                            -1.85 + near * 0.96
                        }
                        CreatureKind::Lantern => -0.95,
                        _ => -0.38,
                    };
                    desired_speed *= if dist_to_die > 5.0 { 1.55 } else { 1.05 };
                }
                CreatureMood::Scouting => {
                    let basin_dir = (basin.center - die_xz).normalize_or_zero();
                    let scout_dist = if c.kind == CreatureKind::Lantern {
                        4.25
                    } else {
                        3.35
                    };
                    let scout_target = if c.mood_timer > 1.35 {
                        die_xz + basin_dir * scout_dist
                    } else {
                        die_xz + basin_dir * 0.95
                    };
                    let to_scout = scout_target - c_xz;
                    let sd = to_scout.length();
                    if sd > 0.2 {
                        steer_xz += (to_scout / sd) * 2.1;
                    } else {
                        let perp = Vec2::new(-basin_dir.y, basin_dir.x);
                        steer_xz += perp * (elapsed * 3.0 + c.wander_seed * 6.0).sin() * 1.2;
                    }
                    target_y = if c.kind == CreatureKind::Lantern {
                        (-1.35 + calm_depth_shift * 0.4).clamp(-2.2, -0.78)
                    } else {
                        (-0.42 + calm_depth_shift * 0.5).clamp(-0.75, -0.26)
                    };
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
                        CreatureKind::Turtle => 1.05,
                        CreatureKind::Koi => 1.45,
                        CreatureKind::Lantern => 1.65,
                        _ => 1.25,
                    } + c.wander_seed * 0.35;
                    let pull = ((da - ring_r) * 1.1).clamp(-1.0, 1.5);
                    steer_xz += tangent * 1.25 + radial * pull;
                    target_y = match c.kind {
                        CreatureKind::Turtle => -0.44,
                        CreatureKind::Lantern => -1.35,
                        _ => -0.58,
                    };
                    desired_speed *= 0.58;
                }
                CreatureMood::Curious => {
                    if !die_is_resting && c.kind != CreatureKind::Minnow {
                        // Slower cautious fish break off their inspection if the die starts rolling.
                        c.mood = CreatureMood::Cruise;
                        c.mood_timer = 0.0;
                        c.curiosity_elapsed = 0.0;
                        c.curiosity_cooldown = c.curiosity_cooldown.max(3.5 + c.wander_seed * 2.5);
                        curious_count = curious_count.saturating_sub(1);
                        let away = if dist_to_die > 0.05 {
                            -to_die_xz / dist_to_die
                        } else {
                            c.forward_xz()
                        };
                        steer_xz += away * 1.4;
                    } else {
                        let visit_dur = c.curious_visit_duration().max(1.0);
                        let visit_t = (c.curiosity_elapsed / visit_dur).clamp(0.0, 1.0);
                        let still_trust = ((die_still - c.min_stillness_for_curiosity()).max(0.0)
                            / 5.5
                            + clarity * 0.35
                            + c.die_affinity * 0.30)
                            .clamp(0.0, 1.0);
                        let close_in = (visit_t * 0.78 + still_trust * 0.42).clamp(0.0, 1.0);

                        let (orbit_r, tang_w, curious_y, speed_mul) = match c.kind {
                            // Fast feeders dart in for a brief glance, then peel wider as boredom sets in.
                            CreatureKind::Minnow => {
                                let peel = ((visit_t - 0.55) / 0.45).clamp(0.0, 1.0);
                                let r = 1.30 + c.wander_seed * 0.35 + peel * 1.35;
                                (r, 1.15, -0.34 + clarity * 0.06, 1.10)
                            }
                            // Moderate explorers start cautiously and spiral in to inspect & gently boop.
                            CreatureKind::Koi => {
                                let r = (2.05 + c.wander_seed * 0.38) * (1.0 - close_in)
                                    + 0.48 * close_in;
                                let y = -0.58 + close_in * 0.25 + clarity * 0.04;
                                (r, 0.95 - close_in * 0.65, y, 0.92 - close_in * 0.16)
                            }
                            CreatureKind::Lantern => {
                                let r = (2.25 + c.wander_seed * 0.42) * (1.0 - close_in)
                                    + 0.55 * close_in;
                                let y = -1.16 + close_in * 0.64 + clarity * 0.08;
                                (r, 0.95 - close_in * 0.60, y, 0.88 - close_in * 0.14)
                            }
                            // Slow cautious Turtles wait for stillness, then creep right up to nudge the die.
                            CreatureKind::Turtle => {
                                let r = (2.25 + c.wander_seed * 0.35) * (1.0 - close_in)
                                    + 0.28 * close_in;
                                let y = -0.62 + close_in * 0.32 + clarity * 0.04;
                                (r, 0.85 - close_in * 0.65, y, 1.05 - close_in * 0.18)
                            }
                            // Solitary Leviathans rise slowly toward a long-motionless die for a solemn nudge.
                            CreatureKind::Leviathan => {
                                let r = (2.85 + c.wander_seed * 0.40) * (1.0 - close_in)
                                    + 0.75 * close_in;
                                let y = -1.65 + close_in * 0.85 + clarity * 0.12;
                                (r, 0.85 - close_in * 0.60, y, 0.96 - close_in * 0.16)
                            }
                        };

                        let orbit_sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                        if dist_to_die > 0.05 {
                            let radial = to_die_xz / dist_to_die;
                            let tangent = Vec2::new(-radial.y, radial.x) * orbit_sign;
                            let eff_tang = if dist_to_die > orbit_r + 0.40 {
                                tang_w * 0.45
                            } else {
                                tang_w
                            };
                            let pull = ((dist_to_die - orbit_r) * 1.15).clamp(-1.35, 2.0);
                            steer_xz += tangent * eff_tang + radial * pull;
                        }
                        target_y = curious_y;
                        desired_speed *= speed_mul;
                    }
                }
                CreatureMood::Cruise => {
                    let t = elapsed * 0.42 + c.wander_seed * 17.3;
                    let wander_angle =
                        c.wander_seed * std::f32::consts::TAU + (t * 0.7).sin() * 1.6 + t * 0.28;
                    steer_xz += Vec2::new(wander_angle.cos(), wander_angle.sin()) * 0.95;

                    let local_flow = attractor_flow(c_xz, elapsed);
                    steer_xz += local_flow.flow_xz * 0.55;

                    // Keep native creatures territorially rooted in their own shoals, shelves, and
                    // Spiral Basins—trust nudges their home range gently without pulling an entourage across cells.
                    let bond = ((c.die_affinity - 0.48) / 0.52).clamp(0.0, 1.0);
                    let shift = ((die_xz - c.home_xz) * (bond * c.home_leash_weight()))
                        .clamp_length_max(5.5);
                    let home_anchor = c.home_xz + shift;
                    let to_anchor = home_anchor - c_xz;
                    let dist_anchor = to_anchor.length();
                    let home_radius = match c.kind {
                        CreatureKind::Leviathan => 4.4,
                        CreatureKind::Lantern => 5.6,
                        CreatureKind::Turtle => 5.0,
                        CreatureKind::Koi => 5.4,
                        CreatureKind::Minnow => 4.8,
                    };
                    if dist_anchor > home_radius {
                        let pull = ((dist_anchor - home_radius) * 0.34).clamp(0.0, 1.8);
                        steer_xz += (to_anchor / dist_anchor) * pull;
                    }

                    let comfort_r = (c.cruise_comfort_radius() - bond * 0.85 - excitement * 0.55)
                        .clamp(2.2, 5.6);
                    let notice_r = if c.kind == CreatureKind::Leviathan {
                        6.5 + bond * 3.5
                    } else {
                        5.8 + bond * 3.8
                    };
                    if c.curiosity_cooldown <= 0.0
                        && dist_to_die < notice_r
                        && dist_to_die > comfort_r
                    {
                        let pull_strength =
                            ((dist_to_die - comfort_r) * 0.16 * (0.35 + c.die_affinity))
                                .clamp(0.0, 0.58);
                        steer_xz += (to_die_xz / dist_to_die) * pull_strength;
                    }

                    // Soft breathing-room deflection so cruising or bored fish glide smoothly past
                    // the die instead of hovering underneath it.
                    let keepout_r = if !die_is_resting {
                        2.75
                    } else if c.curiosity_cooldown > 0.0 {
                        2.55
                    } else {
                        1.85
                    };
                    if dist_to_die < keepout_r && dist_to_die > 0.01 {
                        let away = -to_die_xz / dist_to_die;
                        let orbit_sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                        let tang = Vec2::new(-away.y, away.x) * orbit_sign;
                        let deflect = (keepout_r - dist_to_die) / keepout_r;
                        steer_xz += away * (deflect * 1.35) + tang * (deflect * 0.85);
                    }

                    // Species-paced curiosity entry: fast feeders peek quickly and tire quickly,
                    // while slower fish wait cautiously for a motionless die before creeping close.
                    let req_still =
                        c.min_stillness_for_curiosity() * if clarity > 0.35 { 0.50 } else { 1.0 };
                    let curious_r = match c.kind {
                        CreatureKind::Minnow => 4.6,
                        CreatureKind::Koi => 5.2,
                        CreatureKind::Turtle => 6.2,
                        CreatureKind::Lantern => 6.4,
                        CreatureKind::Leviathan => 7.6,
                    };
                    let calm_ready = match c.kind {
                        CreatureKind::Minnow => true,
                        CreatureKind::Koi => calmness > 0.52,
                        CreatureKind::Lantern => calmness > 0.58 || clarity > 0.25,
                        CreatureKind::Turtle => calmness > 0.65,
                        CreatureKind::Leviathan => calmness > 0.76 || clarity > 0.35,
                    };
                    let turn_cadence = if c.kind == CreatureKind::Minnow {
                        (elapsed * 1.8 + c.wander_seed * 13.0).sin() > 0.15
                            || clarity > 0.35
                            || die_still > req_still + 1.0
                    } else {
                        (elapsed * 0.72 + c.wander_seed * 13.0).sin() > 0.35
                            || clarity > 0.35
                            || die_still > req_still + 2.0
                    };
                    if curious_count < max_curious
                        && c.curiosity_cooldown <= 0.0
                        && die_is_resting
                        && dist_to_die < curious_r
                        && die_still >= req_still
                        && calm_ready
                        && turn_cadence
                    {
                        c.mood = CreatureMood::Curious;
                        c.mood_timer = c.curious_visit_duration();
                        c.curiosity_elapsed = 0.0;
                        curious_count += 1;
                    }

                    if (c.kind == CreatureKind::Minnow || c.kind == CreatureKind::Lantern)
                        && (3.2..=18.0).contains(&dist_die_to_basin)
                        && dist_to_die < 5.6
                        && (c.kind == CreatureKind::Lantern || c.id.is_multiple_of(2))
                        && (elapsed * 0.42 + c.wander_seed * 19.0).sin() > 0.82
                    {
                        c.mood = CreatureMood::Scouting;
                        c.mood_timer = if c.kind == CreatureKind::Lantern {
                            3.8
                        } else {
                            3.2
                        };
                    }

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
                    } else if c.kind == CreatureKind::Lantern {
                        // Luminous Lantern fish love tracing steep underwater drop-offs & murky channels!
                        let grad = bed_gradient(c_xz);
                        let grad_mag = grad.length();
                        if grad_mag > 0.22 {
                            let shallow_dir = grad / grad_mag;
                            let shelf_tangent = Vec2::new(-shallow_dir.y, shallow_dir.x)
                                * if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                            steer_xz += shelf_tangent * 0.92;
                        } else if local_bed > -2.5 {
                            // Drift gently out of bright shallow shoals toward deeper murky channels.
                            steer_xz += to_basin_xz.normalize_or_zero() * 0.55;
                        }
                    }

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

                    if let Some(r) = self.relics.iter().filter(|r| r.awakened).min_by(|a, b| {
                        a.pos_xz
                            .distance_squared(c_xz)
                            .total_cmp(&b.pos_xz.distance_squared(c_xz))
                    }) {
                        let to_r = r.pos_xz - c_xz;
                        let dr = to_r.length();
                        if dr > 0.75
                            && dr < 4.6
                            && matches!(
                                c.kind,
                                CreatureKind::Lantern | CreatureKind::Koi | CreatureKind::Turtle
                            )
                        {
                            let orbit_sign = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                            let tang = Vec2::new(-to_r.y, to_r.x) / dr * orbit_sign;
                            let pull = ((dr - 1.55) * 0.45).clamp(-0.6, 0.75);
                            let w = if c.kind == CreatureKind::Lantern {
                                0.65
                            } else {
                                0.35
                            };
                            steer_xz += (tang * 0.85 + (to_r / dr) * pull) * w;
                        }
                    }

                    if self.drifter.active
                        && self.drifter.presence > 0.25
                        && c.kind != CreatureKind::Leviathan
                    {
                        let from_drifter = c_xz - self.drifter.pos_xz;
                        let dd = from_drifter.length();
                        if dd > 0.05 && dd < 3.6 {
                            let awe = ((3.6 - dd) / 3.6) * self.drifter.presence;
                            steer_xz += (from_drifter / dd) * (awe * 1.15);
                            desired_speed *= 1.0 - awe * 0.22;
                        }
                    }

                    if !die_is_resting && die_speed > 1.2 && dist_to_die < 4.5 {
                        target_y = (c.preferred_depth + 0.18 + calm_depth_shift * 0.4).min(-0.34);
                    } else {
                        target_y = c.preferred_depth
                            + calm_depth_shift
                            + (elapsed * 0.8 + c.wander_seed * 9.0).sin() * 0.14;
                    }
                    if c.kind == CreatureKind::Leviathan && local_bed < -3.6 {
                        let deep_bias = ((-local_bed - 3.6) * 0.62).min(2.65);
                        target_y -= deep_bias * (1.0 - clarity * 0.45);
                    } else if c.kind == CreatureKind::Lantern && local_bed < -2.8 {
                        let deep_bias = ((-local_bed - 2.8) * 0.42).min(1.45);
                        target_y -= deep_bias * (1.0 - clarity * 0.35);
                    }
                }
            }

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
                let min_sep = (snap_rad[i] + snap_rad[j]) * 1.15;
                if dist_sq > 1e-5 && dist_sq < min_sep * min_sep {
                    let dist = dist_sq.sqrt();
                    sep += (diff / dist) * ((min_sep - dist) / min_sep) * 2.8;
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

            c.steering = SteeringIntent {
                desired_dir,
                desired_speed,
                target_y,
                target_pellet,
            };
        }
    }

    /// **60 Hz Pond Kinematics & Timers Pass:**
    /// Advances portal field decays, Ink Rain droplets, basin awakening, pellets, habitats, ripples,
    /// creature locomotion toward [`SteeringIntent`], pellet eating, under-surface nudges, and bubbles.
    #[expect(
        clippy::too_many_lines,
        reason = "60 Hz fixed pond kinematics pass coordinating fields, flora, ripples, locomotion, and bubbles"
    )]
    pub fn step_kinematics(
        &mut self,
        dt: f32,
        die_pos: Vec3,
        die_is_resting: bool,
        sim_time_sec: f32,
        table_waves: &[(Vec2, f32, bool)],
    ) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        let die_xz = Vec2::new(die_pos.x, die_pos.z);

        let die_attr = attractor_flow(die_xz, sim_time_sec);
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
        self.hearth_glow *= (-0.15 * dt).exp();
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

        // Advance Face-3 Ink Rain droplets using a bounded loop so droplets are never dropped.
        if self.rain_timer > 0.0 {
            self.rain_timer = (self.rain_timer - dt).max(0.0);
            self.rain_drop_accum += dt;
            let drop_interval = 0.19;
            for _ in 0..8 {
                if self.rain_drop_accum < drop_interval {
                    break;
                }
                self.rain_drop_accum -= drop_interval;
                let ang = self.rand_range(0.0, std::f32::consts::TAU);
                let rad = self.rand_range(0.45, 3.6);
                let drop_xz = self.rain_center_xz + Vec2::new(ang.cos(), -ang.sin()) * rad;
                self.spawn_pond_ripple(drop_xz, 0, 2.15, 0.78, 0.56);
                let br = self.rand_range(0.030, 0.048);
                self.spawn_bubble(Vec3::new(drop_xz.x, -0.24, drop_xz.y), br);
                for h in &mut self.habitats {
                    if h.pos_xz.distance(drop_xz) < 1.1 {
                        h.bob_vel -= 0.28;
                    }
                }
                let pitch_norm = self.next_rand();
                events.push(WorldEvent::RainDrop { pitch_norm });
            }
        }

        // Advance Face-4 Warm Lantern Hearth sustained thermal plume & existing-flora oxygen pearling.
        if self.hearth_glow > 0.14 {
            self.hearth_bubble_accum += dt * self.hearth_glow;
            let pearl_interval = 0.24;
            for _ in 0..4 {
                if self.hearth_bubble_accum < pearl_interval {
                    break;
                }
                self.hearth_bubble_accum -= pearl_interval;

                // Fine thermal bubble rising from the warmed bed / midwater beneath the lantern cone.
                let ang = self.rand_range(0.0, std::f32::consts::TAU);
                let rad = self.rand_range(0.18, 2.05);
                let thermal_xz = self.hearth_center_xz + Vec2::new(ang.cos(), -ang.sin()) * rad;
                let bed = bed_y(thermal_xz);
                let start_y = self.rand_range((bed + 0.30).clamp(-3.20, -0.60), -0.46);
                let tr = self.rand_range(0.024, 0.042);
                self.spawn_bubble(Vec3::new(thermal_xz.x, start_y, thermal_xz.y), tr);

                // Existing native flora within the lantern cone pearls slow oxygen bead-chains.
                let nearby_flora: Vec<Vec2> = self
                    .habitats
                    .iter()
                    .filter(|h| h.pos_xz.distance_squared(self.hearth_center_xz) < 4.8 * 4.8)
                    .map(|h| h.pos_xz)
                    .collect();
                if !nearby_flora.is_empty() {
                    let _ = self.next_rand();
                    let pick = u16::try_from(self.prng_state >> 48).map_or(0, usize::from)
                        % nearby_flora.len();
                    let spot = nearby_flora[pick];
                    let ox = self.rand_range(-0.28, 0.28);
                    let oz = self.rand_range(-0.28, 0.28);
                    let py = (bed_y(spot) * 0.48).clamp(-1.45, -0.38);
                    let pr = self.rand_range(0.022, 0.036);
                    self.spawn_bubble(Vec3::new(spot.x + ox, py, spot.y + oz), pr);
                }
            }
        } else {
            self.hearth_bubble_accum = 0.0;
        }

        let calm_rate = if die_is_resting {
            0.14 + die_attr.in_eye * 0.14 + self.clarity_window * 0.20
        } else {
            0.035
        };
        self.calmness = (self.calmness + calm_rate * dt).clamp(0.08, 1.0);
        if die_is_resting {
            self.die_still_time = (self.die_still_time + dt).min(120.0);
        } else {
            self.die_still_time = 0.0;
        }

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

                self.spawn_pond_ripple(
                    self.active_basin.center,
                    2,
                    POND_CALL_SPEED * 0.85,
                    POND_CALL_MAX_AGE * 1.10,
                    1.15,
                );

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

                for c in &mut self.creatures {
                    if c.kind == CreatureKind::Leviathan
                        && Vec2::new(c.pos.x, c.pos.z).distance(self.active_basin.center) < 16.0
                    {
                        c.mood = CreatureMood::Summoned;
                        c.mood_timer = 15.0;
                        c.die_affinity = (c.die_affinity + 0.24).min(1.0);
                        c.pulse = 1.0;
                    }
                }
                self.behavior_dirty = true;
            }
        } else {
            self.basin_eye_charge = (self.basin_eye_charge - dt * 0.35).max(0.0);
        }

        // 1. Update floating food offerings.
        for i in 0..MAX_PELLETS {
            if !self.pellets[i].active {
                continue;
            }
            let pxz = Vec2::new(self.pellets[i].pos.x, self.pellets[i].pos.z);
            let p_flow =
                attractor_flow(pxz, sim_time_sec).flow_xz + self.portal_current_flow(pxz) * 1.45;
            let thermal_lift = self.thermal_updraft_at(pxz) * 0.18;
            let pellet = &mut self.pellets[i];
            pellet.age += dt;
            pellet.pulse *= (-2.8 * dt).exp();
            let desired_y = (pellet.target_depth + thermal_lift).min(-0.16);
            let buoy_acc = (desired_y - pellet.pos.y) * 9.5 - pellet.vel.y * 5.0;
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

        // 2. Update native habitats & benthic formations + react to water-skin tap waves.
        for h in &mut self.habitats {
            h.age += dt;
            h.rise = (h.rise + dt * 1.65).min(1.0);
            h.pulse *= (-2.2 * dt).exp();
            h.bloom = (h.bloom - dt * 0.004).max(0.20);
            let spring_acc = -h.bob * 22.0 - h.bob_vel * 4.5;
            h.bob_vel += spring_acc * dt;
            h.bob = (h.bob + h.bob_vel * dt).clamp(-0.22, 0.08);
        }
        for p in &mut self.env_props {
            p.pulse *= (-2.0 * dt).exp();
            if p.pulse < 0.003 {
                p.pulse = 0.0;
            }
        }
        let mut vigil_awaken: Vec<usize> = Vec::new();
        for (idx, r) in self.relics.iter_mut().enumerate() {
            r.pulse *= (-1.65 * dt).exp();
            if r.pulse < 0.003 {
                r.pulse = 0.0;
            }
            let d_die = r.pos_xz.distance(die_xz);
            let clarity_boost = if self.clarity_window > 0.05 {
                let dc = r.pos_xz.distance(self.clarity_center_xz);
                ((1.0 - dc / 5.4).clamp(0.0, 1.0)) * self.clarity_window
            } else {
                0.0
            };
            let hearth_boost = if self.hearth_glow > 0.05 {
                let dh = r.pos_xz.distance(self.hearth_center_xz);
                ((1.0 - dh / 5.0).clamp(0.0, 1.0)) * self.hearth_glow * 0.92
            } else {
                0.0
            };
            let near_still = if die_is_resting && d_die < 3.4 {
                ((1.0 - d_die / 3.4) * self.calmness * 0.65).clamp(0.0, 0.65)
            } else {
                0.0
            };

            if r.awakened {
                r.awake_glow = (r.awake_glow + dt * 0.72).min(1.0);
                r.reveal = (r.reveal + dt * 1.1).min(1.0);
                r.stillness_charge = 1.0;
            } else {
                let target_reveal = clarity_boost.max(hearth_boost).max(near_still);
                if target_reveal > r.reveal {
                    r.reveal = (r.reveal + dt * 1.35).min(target_reveal);
                } else {
                    r.reveal = (r.reveal - dt * 0.28).max(target_reveal);
                }
                if die_is_resting && d_die < 2.25 && self.calmness > 0.66 {
                    let prev_charge = r.stillness_charge;
                    let rate = 0.22 + self.clarity_window * 0.16;
                    r.stillness_charge = (r.stillness_charge + dt * rate).min(1.0);
                    r.reveal = r.reveal.max(r.stillness_charge * 0.95);
                    if prev_charge < 1.0 && r.stillness_charge >= 1.0 {
                        vigil_awaken.push(idx);
                    }
                } else {
                    r.stillness_charge = (r.stillness_charge - dt * 0.22).max(0.0);
                }
            }
        }
        for idx in vigil_awaken {
            self.awaken_relic(idx, &mut events);
        }

        // Slow mystic pearl rising occasionally from awakened Sunken Relics.
        self.relic_bubble_timer -= dt;
        if self.relic_bubble_timer <= 0.0 {
            self.relic_bubble_timer = 0.85 + self.next_rand() * 0.65;
            let awake_spots: Vec<Vec2> = self
                .relics
                .iter()
                .filter(|r| r.awakened && r.pos_xz.distance_squared(die_xz) < 16.0 * 16.0)
                .map(|r| r.pos_xz)
                .collect();
            for spot in awake_spots {
                let ox = self.rand_range(-0.22, 0.22);
                let oz = self.rand_range(-0.22, 0.22);
                let by = (bed_y(spot) + 0.55).clamp(-5.5, -0.55);
                let br = self.rand_range(0.032, 0.052);
                self.spawn_bubble(Vec3::new(spot.x + ox, by, spot.y + oz), br);
            }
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
            for p in &mut self.env_props {
                let d = p.pos_xz.distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    p.pulse = p.pulse.max(0.45);
                }
            }
            for r in &mut self.relics {
                let d = r.pos_xz.distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    r.pulse = r.pulse.max(0.68);
                    r.reveal = r.reveal.max(0.55);
                }
            }
            for c in &mut self.creatures {
                let d = Vec2::new(c.pos.x, c.pos.z).distance(origin_xz);
                if d >= r_prev && d <= r_now {
                    c.pulse = c.pulse.max(0.42);
                    c.die_affinity = (c.die_affinity + 0.02).min(1.0);
                }
            }
        }

        // 3. Advance pond ripples & Face-6 Deep Bell living sonar echoes.
        let mut sonar_replies: Vec<(Vec2, u8)> = Vec::new();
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
                for p in &mut self.env_props {
                    let d = p.pos_xz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        p.pulse = 1.0;
                    }
                }
                for r in &mut self.relics {
                    let d = r.pos_xz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        r.pulse = 1.0;
                        r.reveal = 1.0;
                        sonar_replies.push((r.pos_xz, u8::from(r.awakened)));
                        events.push(WorldEvent::RelicSonarReply {
                            attuned_face: r.attuned_face,
                        });
                    }
                }
                if self.drifter.active {
                    let d_drift = self.drifter.pos_xz.distance(rip.origin_xz);
                    if d_drift > prev_r && d_drift <= cur_r {
                        self.drifter.reveal = 1.0;
                    }
                }
                for m in &mut self.motes {
                    if !m.active {
                        continue;
                    }
                    let d = Vec2::new(m.pos.x, m.pos.z).distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        m.pulse = 1.0;
                    }
                }
                for c in &mut self.creatures {
                    let cxz = Vec2::new(c.pos.x, c.pos.z);
                    let d = cxz.distance(rip.origin_xz);
                    if d > prev_r && d <= cur_r {
                        c.pulse = 1.0;
                        c.die_affinity = (c.die_affinity + 0.10).min(1.0);
                        if d > 1.8 {
                            sonar_replies.push((cxz, 0));
                        }
                        if c.kind == CreatureKind::Leviathan {
                            c.mood = CreatureMood::Summoned;
                            c.mood_timer = 12.0;
                            self.behavior_dirty = true;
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
        for (spot, kind) in sonar_replies.into_iter().take(5) {
            self.spawn_pond_ripple(spot, kind, 1.9, 0.95, 0.65);
        }

        // 4. Integrate creature locomotion, eating, under-surface nudges, and ambient bubbles.
        self.integrate_creatures(dt, die_xz, die_is_resting, sim_time_sec, &mut events);

        // 5. Update rising bubbles.
        let mut pop_spots: Vec<Vec2> = Vec::new();
        for i in 0..MAX_BUBBLES {
            if !self.bubbles[i].active {
                continue;
            }
            let bxz = Vec2::new(self.bubbles[i].pos.x, self.bubbles[i].pos.z);
            let b_flow =
                attractor_flow(bxz, sim_time_sec).flow_xz + self.portal_current_flow(bxz) * 1.25;
            let thermal = self.thermal_updraft_at(bxz);
            let thermal_swirl = if thermal > 0.02 {
                let rel = bxz - self.hearth_center_xz;
                let r_len = rel.length();
                if r_len > 0.08 {
                    Vec2::new(-rel.y, rel.x) / r_len * (0.28 * thermal)
                } else {
                    Vec2::ZERO
                }
            } else {
                Vec2::ZERO
            };
            let b = &mut self.bubbles[i];
            b.age += dt;
            let wobble = Vec2::new(
                (sim_time_sec * 3.4 + b.wobble_seed * 11.0).sin(),
                (sim_time_sec * 2.9 + b.wobble_seed * 7.3).cos(),
            ) * 0.14;
            if b.pos.y < -0.06 {
                b.pos.y += b.rise_speed * (1.0 + thermal * 0.38) * dt;
                b.pos.x += (wobble.x + b_flow.x * 0.55 + thermal_swirl.x) * dt;
                b.pos.z += (wobble.y + b_flow.y * 0.55 + thermal_swirl.y) * dt;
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

        // 6. Advance suspended 3D underwater motes (silt specks, pollen petals, luminous bio-spores).
        self.step_motes(dt, die_xz, sim_time_sec);

        // 7. Advance the unseen abyssal Deep Drifter gliding slowly across the deep lakebed.
        self.step_deep_drifter(dt, die_xz, die_is_resting, &mut events);

        events
    }

    #[expect(
        clippy::too_many_lines,
        reason = "60 Hz creature locomotion, pellet consumption, under-surface nudges, and ambient bubbles"
    )]
    fn integrate_creatures(
        &mut self,
        dt: f32,
        die_xz: Vec2,
        die_is_resting: bool,
        sim_time_sec: f32,
        events: &mut Vec<WorldEvent>,
    ) {
        let mut new_bubbles: Vec<(Vec3, f32)> = Vec::new();
        let mut new_ripples: Vec<(Vec2, u8, f32, f32, f32)> = Vec::new();
        let mut pending_nudges: Vec<(Vec2, f32, bool)> = Vec::new();

        for c in &mut self.creatures {
            c.age += dt;
            c.emerge = (c.emerge + dt * 1.8).min(1.0);
            c.pulse *= (-2.5 * dt).exp();
            if c.pulse < 0.003 {
                c.pulse = 0.0;
            }
            c.startle_cooldown = (c.startle_cooldown - dt).max(0.0);
            c.nudge_cooldown = (c.nudge_cooldown - dt).max(0.0);
            c.curiosity_cooldown = (c.curiosity_cooldown - dt).max(0.0);
            c.mood_timer = (c.mood_timer - dt).max(0.0);
            if c.mood == CreatureMood::Curious {
                c.curiosity_elapsed += dt;
            } else {
                c.curiosity_elapsed = 0.0;
            }

            // Gently relax die_affinity toward a calm native baseline over time so creatures
            // don't stay permanently glued to the die after a few rolls.
            if c.die_affinity > 0.22 {
                let d2 = Vec2::new(c.pos.x, c.pos.z).distance_squared(die_xz);
                let decay_rate = if d2 > 36.0 { 0.008 } else { 0.0035 };
                c.die_affinity = (c.die_affinity - decay_rate * dt).max(0.22);
            }

            // Follow latest 15 Hz steering intent smoothly at 60 Hz.
            let mut desired_dir = c.steering.desired_dir;
            let mut target_y = c.steering.target_y;
            let desired_speed = c.steering.desired_speed;

            // Keep feeding approach tightly locked onto the moving food pellet at 60 Hz and snap up on contact.
            if c.mood == CreatureMood::Feeding {
                if let Some(p_idx) = c.steering.target_pellet {
                    if self.pellets[p_idx].active {
                        let p_pos = self.pellets[p_idx].pos;
                        let to_food_xz = Vec2::new(p_pos.x - c.pos.x, p_pos.z - c.pos.z);
                        if to_food_xz.length_squared() > 1e-4 {
                            desired_dir = to_food_xz.normalize();
                        }
                        target_y = p_pos.y;

                        if c.pos.distance(p_pos) <= c.eat_radius() {
                            self.pellets[p_idx].active = false;
                            c.meals_eaten = c.meals_eaten.saturating_add(1);
                            c.growth = (c.growth + 0.085).min(1.48);
                            c.die_affinity = (c.die_affinity + 0.14).min(1.0);
                            c.pulse = 1.0;
                            c.mood = CreatureMood::HappyWiggle;
                            c.mood_timer = 0.65;
                            c.steering.target_pellet = None;
                            self.behavior_dirty = true;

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
            }

            let desired_heading = (-desired_dir.y).atan2(desired_dir.x);
            let angle_diff = wrap_angle(desired_heading - c.heading);
            let max_turn = c.turn_rate() * dt;
            let turn_step = angle_diff.clamp(-max_turn, max_turn);
            c.heading = wrap_angle(c.heading + turn_step);

            let target_bank = (angle_diff * 0.35).clamp(-0.32, 0.32);
            let bank_blend = 1.0 - (-6.0 * dt).exp();
            c.bank += (target_bank - c.bank) * bank_blend;

            let fwd = c.forward_xz();
            let desired_vel = Vec3::new(
                fwd.x * desired_speed,
                ((target_y - c.pos.y) * 2.4).clamp(-1.35, 1.35),
                fwd.y * desired_speed,
            );

            let vel_blend = 1.0 - (-4.6 * dt).exp();
            c.vel += (desired_vel - c.vel) * vel_blend;

            c.pos += c.vel * dt;
            let c_xz = Vec2::new(c.pos.x, c.pos.z);
            let floor_limit = (bed_y(c_xz) + 0.36).min(-0.85);
            c.pos.y = c.pos.y.clamp(floor_limit, -0.22);

            let horiz_spd = Vec2::new(c.vel.x, c.vel.z).length().max(0.25);
            let target_pitch = (c.vel.y / horiz_spd).atan().clamp(-0.42, 0.42);
            let pitch_blend = 1.0 - (-7.0 * dt).exp();
            c.pitch += (target_pitch - c.pitch) * pitch_blend;

            let speed_mag = c.vel.length();
            let phase_rate = match c.kind {
                CreatureKind::Koi => 4.2 + speed_mag * 4.8,
                CreatureKind::Minnow => 6.8 + speed_mag * 6.5,
                CreatureKind::Turtle => 2.8 + speed_mag * 5.2,
                CreatureKind::Leviathan => 2.8 + speed_mag * 3.4,
                CreatureKind::Lantern => 5.0 + speed_mag * 5.2,
            };
            let wiggle_boost = if c.mood == CreatureMood::HappyWiggle {
                2.2
            } else {
                1.0
            };
            c.swim_phase += dt * phase_rate * wiggle_boost;

            // Two-way portal touch: creatures brushing beneath the resting die gently rock it.
            if die_is_resting && c.nudge_cooldown <= 0.0 {
                let d_now = c_xz.distance(die_xz);
                let (nudge_r, nudge_y_min, strength) = match c.kind {
                    CreatureKind::Leviathan => (1.45, -1.12, 1.0),
                    CreatureKind::Turtle => (0.85, -0.52, 0.58),
                    CreatureKind::Koi => (0.82, -0.48, 0.52),
                    CreatureKind::Lantern => (0.76, -0.62, 0.42),
                    CreatureKind::Minnow => (0.68, -0.40, 0.28),
                };
                if d_now < nudge_r && c.pos.y > nudge_y_min {
                    c.nudge_cooldown = if c.kind == CreatureKind::Leviathan {
                        4.2
                    } else {
                        3.6
                    };
                    let off = (c_xz - die_xz).normalize_or_zero();
                    pending_nudges.push((off, strength, c.kind == CreatureKind::Leviathan));
                    new_ripples.push((c_xz, 0, 1.85, 0.85, 0.48 * strength));

                    // After a curious creature gently nudges the resting die, it feels satisfied
                    // and glides back out to cruise instead of hovering underneath it.
                    if c.mood == CreatureMood::Curious {
                        let away = if off.length_squared() > 1e-4 {
                            off
                        } else {
                            -fwd
                        };
                        c.pulse = c.pulse.max(0.85);
                        c.mood = CreatureMood::Cruise;
                        c.mood_timer = 0.0;
                        c.curiosity_elapsed = 0.0;
                        c.curiosity_cooldown = c.curiosity_cooldown_duration();
                        c.vel.x += away.x * 0.35;
                        c.vel.z += away.y * 0.35;
                        self.behavior_dirty = true;
                    }
                }
            }

            let bubble_chance = if matches!(c.mood, CreatureMood::Curious | CreatureMood::Basking)
                && c.pos.y > -0.48
            {
                0.28
            } else if c.kind == CreatureKind::Turtle
                || c.kind == CreatureKind::Leviathan
                || c.kind == CreatureKind::Lantern
            {
                0.14
            } else {
                0.04
            };
            let tick_hash =
                ((sim_time_sec * 10.0 + c.wander_seed * 97.0).sin() * 43758.547).fract();
            if tick_hash.abs() < bubble_chance * dt * 2.5 {
                let mouth = c.pos + Vec3::new(fwd.x * 0.25, 0.05, fwd.y * 0.25);
                new_bubbles.push((mouth, 0.036 + (c.base_scale * 0.015)));
            }

            if c.pos.y > -0.68 {
                for h in &mut self.habitats {
                    if (h.has_lily_pad || h.has_duckweed)
                        && h.pos_xz.distance_squared(c_xz) < 0.48 * 0.48
                    {
                        h.bob_vel += 0.35 * dt;
                    }
                }
            }
        }

        for (off_dir, strength, is_leviathan) in pending_nudges {
            self.under_nudge_vel_y += 0.22 * strength;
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
    }

    fn sync_native_ecology(&mut self, die_xz: Vec2) {
        let (cell_x, cell_z) = cell_coords(die_xz);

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

        if self.creatures.len() > MAX_CREATURES - 12 {
            self.creatures.retain(|c| {
                let d = Vec2::new(c.pos.x, c.pos.z).distance(die_xz);
                d < 30.0 || (c.die_affinity >= 0.85 && d < 42.0)
            });
            self.populated_cells.retain(|&cell| {
                self.creatures.iter().any(|c| c.home_cell == cell)
                    || self.habitats.iter().any(|h| h.cell == cell)
                    || self.env_props.iter().any(|p| p.cell == cell)
                    || self.relics.iter().any(|r| r.cell == cell)
            });
        }
        if self.habitats.len() > MAX_HABITATS - 16 {
            self.habitats
                .retain(|h| h.pos_xz.distance(die_xz) < 32.0 || h.bloom > 0.72);
        }
        if self.env_props.len() > MAX_ENV_PROPS - 10 {
            self.env_props.retain(|p| p.pos_xz.distance(die_xz) < 32.0);
        }
        if self.relics.len() > MAX_RELICS - 4 {
            self.relics
                .retain(|r| r.pos_xz.distance(die_xz) < 34.0 || r.awakened);
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "deterministic regional miniature-biome ecology hydration for origin shelf and procedural macro-cells"
    )]
    fn hydrate_region(&mut self, cell: (i32, i32)) {
        struct FloraSeed {
            pos: (f32, f32),
            kelp_off: (f32, f32),
            yaw: f32,
            scale: f32,
            bloom: f32,
            flora: FloraKind,
            has_lily_pad: bool,
            has_duckweed: bool,
        }
        struct PropSeed {
            pos: (f32, f32),
            yaw: f32,
            scale: f32,
            kind: EnvPropKind,
        }

        self.populated_cells.push(cell);
        let (cx, cz) = cell;
        let basin = basin_in_cell(cx, cz);

        if cx == 0 && cz == 0 {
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
            self.spawn_native_creature(
                CreatureKind::Koi,
                Vec3::new(4.95, -1.12, -4.45),
                Vec2::new(5.2, -4.8),
                cell,
                -0.65,
                1.02,
                1.0,
            );

            for &(mx, my, mz, mh, ms) in &[
                (1.15, -0.74, -0.82, 2.45, 1.12),
                (1.48, -0.82, -0.52, 2.65, 1.04),
                (0.88, -0.68, -1.15, 2.25, 1.16),
                (1.72, -0.78, -0.96, 2.55, 1.08),
            ] {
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

            // Luminous Lantern fish gliding along drop-offs and deeper channels to intrigue the player.
            for &(lx, ly, lz, hx, hz, lh, ls) in &[
                (
                    3.95_f32, -1.65_f32, -3.35_f32, 4.4_f32, -3.8_f32, -0.72_f32, 1.04_f32,
                ),
                (-4.45, -1.92, -2.65, -4.8, -2.9, 1.15, 0.96),
                (
                    basin.center.x - 2.35,
                    -2.45,
                    basin.center.y + 1.95,
                    basin.center.x - 1.6,
                    basin.center.y + 1.4,
                    0.42,
                    1.08,
                ),
            ] {
                self.spawn_native_creature(
                    CreatureKind::Lantern,
                    Vec3::new(lx, ly, lz),
                    Vec2::new(hx, hz),
                    cell,
                    lh,
                    ls,
                    1.0,
                );
            }

            let deep_y = (bed_y(basin.center) + 1.45).clamp(-6.8, -3.4);
            self.spawn_native_creature(
                CreatureKind::Leviathan,
                Vec3::new(basin.center.x + 0.85, deep_y, basin.center.y - 0.55),
                basin.center,
                cell,
                1.2,
                1.08,
                1.0,
            );

            // Grounded miniature-biome landmarks across cell (0, 0):
            // sunlit river cobbles, driftwood arches, terraced shale ledges, and deep lantern grotto arches.
            let initial_props = [
                // LotusShallows cove framing the starting shoal
                PropSeed {
                    pos: (-2.05, 1.10),
                    yaw: 0.45,
                    scale: 0.95,
                    kind: EnvPropKind::RiverBoulders,
                },
                PropSeed {
                    pos: (2.45, -1.55),
                    yaw: -0.72,
                    scale: 1.02,
                    kind: EnvPropKind::SunkenDriftwood,
                },
                PropSeed {
                    pos: (0.85, 2.55),
                    yaw: 1.85,
                    scale: 0.88,
                    kind: EnvPropKind::RiverBoulders,
                },
                // ReedMeadow driftwood & mossy boulder flats
                PropSeed {
                    pos: (-3.55, 2.25),
                    yaw: 1.15,
                    scale: 1.08,
                    kind: EnvPropKind::SunkenDriftwood,
                },
                PropSeed {
                    pos: (3.75, 2.35),
                    yaw: 2.40,
                    scale: 1.05,
                    kind: EnvPropKind::RiverBoulders,
                },
                // EelgrassTerrace drop-off stone ledges
                PropSeed {
                    pos: (4.15, -2.65),
                    yaw: -0.55,
                    scale: 1.06,
                    kind: EnvPropKind::SteppedStones,
                },
                PropSeed {
                    pos: (6.15, -4.45),
                    yaw: 0.78,
                    scale: 1.16,
                    kind: EnvPropKind::SteppedStones,
                },
                // LanternGrotto channel stone arches (haunts of luminous Lantern fish!)
                PropSeed {
                    pos: (-4.45, -3.15),
                    yaw: 0.92,
                    scale: 1.08,
                    kind: EnvPropKind::GrottoArch,
                },
                PropSeed {
                    pos: (2.15, -6.15),
                    yaw: -1.35,
                    scale: 1.12,
                    kind: EnvPropKind::GrottoArch,
                },
                // BasinSanctuary approach waystones framing the Spiral Basin rim
                PropSeed {
                    pos: (6.85, -6.45),
                    yaw: 0.32,
                    scale: 1.14,
                    kind: EnvPropKind::SteppedStones,
                },
                PropSeed {
                    pos: (9.95, -5.65),
                    yaw: 2.15,
                    scale: 1.12,
                    kind: EnvPropKind::GrottoArch,
                },
            ];
            for prop in initial_props {
                let p_xz = Vec2::new(prop.pos.0, prop.pos.1);
                self.push_env_prop_capped(
                    EnvProp {
                        pos_xz: p_xz,
                        cell,
                        kind: prop.kind,
                        biome: biome_at_with_basin(p_xz, basin),
                        yaw: prop.yaw,
                        scale: prop.scale,
                        pulse: 0.0,
                    },
                    Vec2::ZERO,
                );
            }

            // Thriving stratified miniature-biome flora across cell (0, 0):
            // floating lotus pads + duckweed, sunlit cattails & water-fern groundcover,
            // mid-shelf hornwort, terraced river-fans & eelgrass, and deep glowing spore-pods.
            let initial_flora = [
                // LotusShallows: Lotus Lily Pads + Kelp + Duckweed drifts
                FloraSeed {
                    pos: (-1.75, -1.35),
                    kelp_off: (0.42, 0.35),
                    yaw: 0.65,
                    scale: 0.94,
                    bloom: 0.32,
                    flora: FloraKind::Kelp,
                    has_lily_pad: true,
                    has_duckweed: true,
                },
                FloraSeed {
                    pos: (2.25, 1.85),
                    kelp_off: (-0.38, 0.34),
                    yaw: 2.25,
                    scale: 1.02,
                    bloom: 0.26,
                    flora: FloraKind::Kelp,
                    has_lily_pad: true,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (3.85, -5.85),
                    kelp_off: (0.45, -0.30),
                    yaw: -0.85,
                    scale: 0.96,
                    bloom: 0.24,
                    flora: FloraKind::Kelp,
                    has_lily_pad: true,
                    has_duckweed: true,
                },
                // Sunlit shoal & driftwood groundcover: low rosette WaterFerns
                FloraSeed {
                    pos: (-1.58, 1.48),
                    kelp_off: (0.0, 0.0),
                    yaw: 0.35,
                    scale: 1.05,
                    bloom: 0.28,
                    flora: FloraKind::WaterFern,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (1.95, -1.22),
                    kelp_off: (0.0, 0.0),
                    yaw: 2.10,
                    scale: 0.96,
                    bloom: 0.26,
                    flora: FloraKind::WaterFern,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (1.32, 2.22),
                    kelp_off: (0.0, 0.0),
                    yaw: -0.95,
                    scale: 1.02,
                    bloom: 0.25,
                    flora: FloraKind::WaterFern,
                    has_lily_pad: false,
                    has_duckweed: true,
                },
                FloraSeed {
                    pos: (-3.15, 2.55),
                    kelp_off: (0.0, 0.0),
                    yaw: 1.45,
                    scale: 1.12,
                    bloom: 0.26,
                    flora: FloraKind::WaterFern,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (3.42, 2.65),
                    kelp_off: (0.0, 0.0),
                    yaw: 0.60,
                    scale: 1.08,
                    bloom: 0.24,
                    flora: FloraKind::WaterFern,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                // Sunlit shoal gravel bars: emergent Cattail / Sedge reeds
                FloraSeed {
                    pos: (-2.85, 1.55),
                    kelp_off: (0.0, 0.0),
                    yaw: 1.10,
                    scale: 1.04,
                    bloom: 0.25,
                    flora: FloraKind::Cattail,
                    has_lily_pad: false,
                    has_duckweed: true,
                },
                FloraSeed {
                    pos: (1.65, -2.55),
                    kelp_off: (0.0, 0.0),
                    yaw: -0.45,
                    scale: 0.94,
                    bloom: 0.22,
                    flora: FloraKind::Cattail,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (-0.95, 2.95),
                    kelp_off: (0.0, 0.0),
                    yaw: 2.55,
                    scale: 1.08,
                    bloom: 0.26,
                    flora: FloraKind::Cattail,
                    has_lily_pad: false,
                    has_duckweed: true,
                },
                // Mid-depth ReedMeadow & shoal transitions: feathery Hornwort spires
                FloraSeed {
                    pos: (-3.45, -0.55),
                    kelp_off: (0.0, 0.0),
                    yaw: 0.35,
                    scale: 1.02,
                    bloom: 0.28,
                    flora: FloraKind::Hornwort,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (3.15, -0.45),
                    kelp_off: (0.0, 0.0),
                    yaw: 1.95,
                    scale: 1.10,
                    bloom: 0.24,
                    flora: FloraKind::Hornwort,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (0.45, -3.95),
                    kelp_off: (0.0, 0.0),
                    yaw: -1.25,
                    scale: 0.98,
                    bloom: 0.26,
                    flora: FloraKind::Hornwort,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (-2.25, -3.65),
                    kelp_off: (0.0, 0.0),
                    yaw: 0.88,
                    scale: 1.06,
                    bloom: 0.25,
                    flora: FloraKind::Hornwort,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (-4.05, 1.85),
                    kelp_off: (0.0, 0.0),
                    yaw: 2.35,
                    scale: 1.06,
                    bloom: 0.26,
                    flora: FloraKind::Hornwort,
                    has_lily_pad: false,
                    has_duckweed: true,
                },
                // EelgrassTerrace drop-off slopes: lacy RiverFan fronds swaying in currents
                FloraSeed {
                    pos: (3.72, -3.35),
                    kelp_off: (0.0, 0.0),
                    yaw: 0.72,
                    scale: 1.05,
                    bloom: 0.25,
                    flora: FloraKind::RiverFan,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (5.45, -3.92),
                    kelp_off: (0.0, 0.0),
                    yaw: -0.92,
                    scale: 1.12,
                    bloom: 0.24,
                    flora: FloraKind::RiverFan,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (-3.75, -3.68),
                    kelp_off: (0.0, 0.0),
                    yaw: 1.65,
                    scale: 1.04,
                    bloom: 0.24,
                    flora: FloraKind::RiverFan,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (7.25, -4.15),
                    kelp_off: (0.0, 0.0),
                    yaw: 2.48,
                    scale: 1.10,
                    bloom: 0.22,
                    flora: FloraKind::RiverFan,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                // Murky drop-off terraces & basin rim: tall swaying Eelgrass rising out of indigo depth
                FloraSeed {
                    pos: (4.75, -3.15),
                    kelp_off: (0.0, 0.0),
                    yaw: 0.42,
                    scale: 1.12,
                    bloom: 0.24,
                    flora: FloraKind::Eelgrass,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (5.95, -5.05),
                    kelp_off: (0.0, 0.0),
                    yaw: 2.15,
                    scale: 1.18,
                    bloom: 0.22,
                    flora: FloraKind::Eelgrass,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (2.45, -6.25),
                    kelp_off: (0.0, 0.0),
                    yaw: -0.65,
                    scale: 1.14,
                    bloom: 0.22,
                    flora: FloraKind::Eelgrass,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (-4.85, -2.95),
                    kelp_off: (0.0, 0.0),
                    yaw: 1.48,
                    scale: 1.16,
                    bloom: 0.22,
                    flora: FloraKind::Eelgrass,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (7.85, -3.45),
                    kelp_off: (0.0, 0.0),
                    yaw: -1.85,
                    scale: 1.20,
                    bloom: 0.24,
                    flora: FloraKind::Eelgrass,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (10.85, -5.85),
                    kelp_off: (0.0, 0.0),
                    yaw: 0.95,
                    scale: 1.15,
                    bloom: 0.22,
                    flora: FloraKind::Eelgrass,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                // LanternGrotto & BasinSanctuary: bioluminescent SporePod stalks glimmering in the murk
                FloraSeed {
                    pos: (-4.05, -2.62),
                    kelp_off: (0.0, 0.0),
                    yaw: 0.55,
                    scale: 1.04,
                    bloom: 0.34,
                    flora: FloraKind::SporePod,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (-5.05, -3.55),
                    kelp_off: (0.0, 0.0),
                    yaw: 2.30,
                    scale: 1.10,
                    bloom: 0.30,
                    flora: FloraKind::SporePod,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (2.68, -5.68),
                    kelp_off: (0.0, 0.0),
                    yaw: -0.78,
                    scale: 1.08,
                    bloom: 0.32,
                    flora: FloraKind::SporePod,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (7.38, -5.92),
                    kelp_off: (0.0, 0.0),
                    yaw: 1.15,
                    scale: 1.14,
                    bloom: 0.35,
                    flora: FloraKind::SporePod,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
                FloraSeed {
                    pos: (10.32, -6.25),
                    kelp_off: (0.0, 0.0),
                    yaw: -1.95,
                    scale: 1.12,
                    bloom: 0.32,
                    flora: FloraKind::SporePod,
                    has_lily_pad: false,
                    has_duckweed: false,
                },
            ];
            for seed in initial_flora {
                let pos_xz = Vec2::new(seed.pos.0, seed.pos.1);
                self.push_habitat_capped(
                    PondHabitat {
                        pos_xz,
                        kelp_offset_xz: Vec2::new(seed.kelp_off.0, seed.kelp_off.1),
                        cell,
                        biome: biome_at_with_basin(pos_xz, basin),
                        yaw: seed.yaw,
                        scale: seed.scale,
                        rise: 1.0,
                        age: 5.0,
                        bob: 0.0,
                        bob_vel: 0.0,
                        pulse: 0.0,
                        bloom: seed.bloom,
                        flora: seed.flora,
                        has_lily_pad: seed.has_lily_pad,
                        has_duckweed: seed.has_duckweed,
                    },
                    Vec2::ZERO,
                );
            }

            // Ancient Sunken Relics half-buried along shelves and channels of cell (0, 0):
            // dormant until harmonized by their attuned die face, opposite-face resonance, or calm vigil.
            let initial_relics = [
                (
                    (-3.25_f32, -2.15_f32),
                    RelicKind::SunkenObelisk,
                    0.58_f32,
                    1.02_f32,
                    4_u8,
                ),
                ((4.85, -5.35), RelicKind::SunkenGate, -0.78, 1.08, 6),
                ((-0.85, 4.95), RelicKind::TideDial, 1.32, 1.04, 2),
            ];
            for (idx, &((rx, rz), kind, yaw, scale, attuned_face)) in
                (0u32..).zip(initial_relics.iter())
            {
                let id = Self::relic_id(cell, idx);
                let awakened = self.awakened_relics.contains(&id);
                self.push_relic_capped(
                    SunkenRelic {
                        id,
                        pos_xz: Vec2::new(rx, rz),
                        cell,
                        kind,
                        yaw,
                        scale,
                        attuned_face,
                        awakened,
                        awake_glow: if awakened { 1.0 } else { 0.0 },
                        pulse: 0.0,
                        reveal: if awakened { 1.0 } else { 0.0 },
                        stillness_charge: if awakened { 1.0 } else { 0.0 },
                    },
                    Vec2::ZERO,
                );
            }
            return;
        }

        let lev_ang = region_hash(cx, cz, 11) * std::f32::consts::TAU;
        let lev_xz = basin.center + Vec2::new(lev_ang.cos(), -lev_ang.sin()) * 1.1;
        let lev_y = (bed_y(lev_xz) + 1.45).clamp(-6.8, -3.2);
        self.spawn_native_creature(
            CreatureKind::Leviathan,
            Vec3::new(lev_xz.x, lev_y, lev_xz.y),
            basin.center,
            cell,
            lev_ang + 1.4,
            0.98 + region_hash(cx, cz, 12) * 0.16,
            0.0,
        );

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

        for l in 0..2u32 {
            let la = region_hash(cx, cz, 25 + l * 3) * std::f32::consts::TAU;
            let lr = basin.eye_radius * (1.9 + region_hash(cx, cz, 26 + l * 3) * 2.2);
            let l_xz = basin.center + Vec2::new(la.cos(), -la.sin()) * lr;
            let l_y = (bed_y(l_xz) * 0.52).clamp(-2.85, -1.25);
            self.spawn_native_creature(
                CreatureKind::Lantern,
                Vec3::new(l_xz.x, l_y, l_xz.y),
                l_xz,
                cell,
                la + 1.2,
                0.92 + region_hash(cx, cz, 27 + l * 3) * 0.18,
                0.0,
            );
        }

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

        // Populate 6 curated miniature-biome vignettes per procedural macro-cell:
        // each vignette anchors a benthic formation surrounded by 2-3 layered biome-native flora.
        for v in 0..6u32 {
            let base_salt = 50 + v * 19;
            let va = region_hash(cx, cz, base_salt) * std::f32::consts::TAU;
            let vr = basin.eye_radius * (1.75 + region_hash(cx, cz, base_salt + 1) * 3.65);
            let anchor = basin.center + Vec2::new(va.cos(), -va.sin()) * vr;
            let dn = depth_norm(anchor);
            if dn > 0.84 {
                continue;
            }
            let biome = biome_at_with_basin(anchor, basin);
            let prop_roll = region_hash(cx, cz, base_salt + 2);
            let prop_kind = match biome {
                BiomeKind::LotusShallows => {
                    if prop_roll < 0.60 {
                        EnvPropKind::RiverBoulders
                    } else {
                        EnvPropKind::SunkenDriftwood
                    }
                }
                BiomeKind::ReedMeadow => {
                    if prop_roll < 0.58 {
                        EnvPropKind::SunkenDriftwood
                    } else {
                        EnvPropKind::RiverBoulders
                    }
                }
                BiomeKind::EelgrassTerrace => {
                    if prop_roll < 0.72 {
                        EnvPropKind::SteppedStones
                    } else {
                        EnvPropKind::RiverBoulders
                    }
                }
                BiomeKind::LanternGrotto | BiomeKind::BasinSanctuary => {
                    if prop_roll < 0.64 {
                        EnvPropKind::GrottoArch
                    } else {
                        EnvPropKind::SteppedStones
                    }
                }
            };

            self.push_env_prop_capped(
                EnvProp {
                    pos_xz: anchor,
                    cell,
                    kind: prop_kind,
                    biome,
                    yaw: region_hash(cx, cz, base_salt + 3) * std::f32::consts::TAU,
                    scale: 0.90 + region_hash(cx, cz, base_salt + 4) * 0.28,
                    pulse: 0.0,
                },
                basin.center,
            );

            // Layer 2-3 companion flora species around the landmark matching its miniature biome.
            let plant_count = if prop_roll > 0.42 { 3u32 } else { 2u32 };
            for p in 0..plant_count {
                let ps = base_salt + 5 + p * 4;
                let pa = va + (p as f32) * 2.15 + region_hash(cx, cz, ps) * 0.9;
                let pr = 0.62 + region_hash(cx, cz, ps + 1) * 0.78;
                let spot = anchor + Vec2::new(pa.cos(), -pa.sin()) * pr;
                let roll = region_hash(cx, cz, ps + 2);
                let (flora, has_lily_pad, has_duckweed) = match (biome, p) {
                    (BiomeKind::LotusShallows, 0) => (FloraKind::Kelp, true, roll > 0.35),
                    (BiomeKind::LotusShallows, 1) => (FloraKind::WaterFern, false, roll > 0.60),
                    (BiomeKind::LotusShallows, _) => (FloraKind::Cattail, false, roll > 0.45),
                    (BiomeKind::ReedMeadow, 0) => (FloraKind::Hornwort, false, roll > 0.50),
                    (BiomeKind::ReedMeadow, 1) => (FloraKind::WaterFern, false, false),
                    (BiomeKind::ReedMeadow, _) => (FloraKind::Cattail, roll < 0.35, roll > 0.40),
                    (BiomeKind::EelgrassTerrace, 0)
                    | (BiomeKind::BasinSanctuary, 1)
                    | (BiomeKind::LanternGrotto, 2..) => (FloraKind::Eelgrass, false, false),
                    (BiomeKind::EelgrassTerrace | BiomeKind::LanternGrotto, 1)
                    | (BiomeKind::BasinSanctuary, 2..) => (FloraKind::RiverFan, false, false),
                    (BiomeKind::EelgrassTerrace, _) => {
                        if roll < 0.55 {
                            (FloraKind::Hornwort, false, false)
                        } else {
                            (FloraKind::Kelp, false, false)
                        }
                    }
                    (BiomeKind::LanternGrotto | BiomeKind::BasinSanctuary, 0) => {
                        (FloraKind::SporePod, false, false)
                    }
                };

                let ka = pa + 1.4;
                let kelp_off = if has_lily_pad {
                    Vec2::new(ka.cos(), -ka.sin()) * 0.42
                } else {
                    Vec2::ZERO
                };
                self.push_habitat_capped(
                    PondHabitat {
                        pos_xz: spot,
                        kelp_offset_xz: kelp_off,
                        cell,
                        biome,
                        yaw: region_hash(cx, cz, ps + 3) * std::f32::consts::TAU,
                        scale: 0.88 + roll * 0.30,
                        rise: 1.0,
                        age: 4.0,
                        bob: 0.0,
                        bob_vel: 0.0,
                        pulse: 0.0,
                        bloom: 0.22 + roll * 0.22,
                        flora,
                        has_lily_pad,
                        has_duckweed,
                    },
                    basin.center,
                );
            }
        }

        // Place 2 deterministic ancient Sunken Relics along mid-to-deep shelves of each macro-cell.
        for r_idx in 0..2u32 {
            let salt = 210 + r_idx * 17;
            let ra = region_hash(cx, cz, salt) * std::f32::consts::TAU;
            let rr = basin.eye_radius * (2.25 + region_hash(cx, cz, salt + 1) * 3.15);
            let r_xz = basin.center + Vec2::new(ra.cos(), -ra.sin()) * rr;
            let kind_pick = (u32::from(region_hash(cx, cz, salt + 2) >= 0.34)
                + u32::from(region_hash(cx, cz, salt + 2) >= 0.67))
                % 3;
            let kind = match kind_pick {
                0 => RelicKind::SunkenObelisk,
                1 => RelicKind::SunkenGate,
                _ => RelicKind::TideDial,
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "region_hash is in [0, 1), so floor(h * 6) + 1 is strictly in 1..=6"
            )]
            let attuned_face =
                ((region_hash(cx, cz, salt + 3) * 6.0).floor() as u8).clamp(0, 5) + 1;
            let id = Self::relic_id(cell, r_idx);
            let awakened = self.awakened_relics.contains(&id);
            self.push_relic_capped(
                SunkenRelic {
                    id,
                    pos_xz: r_xz,
                    cell,
                    kind,
                    yaw: region_hash(cx, cz, salt + 4) * std::f32::consts::TAU,
                    scale: 0.94 + region_hash(cx, cz, salt + 5) * 0.22,
                    attuned_face,
                    awakened,
                    awake_glow: if awakened { 1.0 } else { 0.0 },
                    pulse: 0.0,
                    reveal: if awakened { 1.0 } else { 0.0 },
                    stillness_charge: if awakened { 1.0 } else { 0.0 },
                },
                basin.center,
            );
        }
    }

    fn seed_initial_motes(&mut self, center_xz: Vec2) {
        for i in 0..MAX_MOTES {
            self.respawn_mote(i, center_xz, true);
        }
    }

    fn respawn_mote(&mut self, slot: usize, center_xz: Vec2, stagger_age: bool) {
        let ang = self.rand_range(0.0, std::f32::consts::TAU);
        // Area-uniform radial sampling across the visible pond cylinder around the die.
        let r = self.next_rand().sqrt() * 9.8 + 0.35;
        let mxz = center_xz + Vec2::new(ang.cos(), -ang.sin()) * r;
        let floor_y = bed_y(mxz);
        let biome = biome_at(mxz);
        let near_awake_relic = self
            .relics
            .iter()
            .any(|rel| rel.awakened && rel.pos_xz.distance_squared(mxz) < 3.6 * 3.6);
        let kind_roll = self.next_rand();
        let kind = if near_awake_relic && kind_roll < 0.58 {
            MoteKind::BioSpore
        } else {
            match biome {
                BiomeKind::LotusShallows => {
                    if kind_roll < 0.54 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::PollenPetal
                    }
                }
                BiomeKind::ReedMeadow => {
                    if kind_roll < 0.50 {
                        MoteKind::SiltSpeck
                    } else if kind_roll < 0.90 {
                        MoteKind::PollenPetal
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::EelgrassTerrace => {
                    if kind_roll < 0.66 {
                        MoteKind::SiltSpeck
                    } else if kind_roll < 0.84 {
                        MoteKind::PollenPetal
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::LanternGrotto => {
                    if kind_roll < 0.32 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::BioSpore
                    }
                }
                BiomeKind::BasinSanctuary => {
                    if kind_roll < 0.36 {
                        MoteKind::SiltSpeck
                    } else {
                        MoteKind::BioSpore
                    }
                }
            }
        };

        let min_y = (floor_y + 0.24).clamp(-5.2, -0.45);
        let y = match kind {
            MoteKind::PollenPetal => self.rand_range(min_y.max(-1.35), -0.14),
            MoteKind::SiltSpeck => self.rand_range(min_y.max(-3.60), -0.18),
            MoteKind::BioSpore => self.rand_range(min_y, -0.42),
        };
        let base_scale = match kind {
            MoteKind::SiltSpeck => self.rand_range(0.017, 0.030),
            MoteKind::PollenPetal => self.rand_range(0.022, 0.038),
            MoteKind::BioSpore => self.rand_range(0.020, 0.036),
        };
        let max_age = self.rand_range(7.5, 16.0);
        let age = if stagger_age {
            self.rand_range(0.0, max_age)
        } else {
            0.0
        };
        let drift_seed = self.next_rand();

        self.motes[slot] = WaterMote {
            pos: Vec3::new(mxz.x, y, mxz.y),
            vel: Vec3::ZERO,
            kind,
            base_scale,
            drift_seed,
            age,
            max_age,
            pulse: 0.0,
            active: true,
        };
    }

    fn step_motes(&mut self, dt: f32, die_xz: Vec2, sim_time_sec: f32) {
        let calm = self.calmness;
        let hearth_center = self.hearth_center_xz;

        for i in 0..MAX_MOTES {
            if !self.motes[i].active {
                self.respawn_mote(i, die_xz, false);
                continue;
            }
            let mxz = Vec2::new(self.motes[i].pos.x, self.motes[i].pos.z);
            let attr_flow = attractor_flow(mxz, sim_time_sec).flow_xz;
            let cur_flow = self.portal_current_flow(mxz);
            let thermal = self.thermal_updraft_at(mxz);
            let thermal_swirl = if thermal > 0.02 {
                let rel = mxz - hearth_center;
                let r_len = rel.length();
                if r_len > 0.08 {
                    Vec2::new(-rel.y, rel.x) / r_len * (0.24 * thermal)
                } else {
                    Vec2::ZERO
                }
            } else {
                Vec2::ZERO
            };

            let m = &mut self.motes[i];
            m.age += dt;
            m.pulse *= (-2.0 * dt).exp();
            if thermal > 0.15 {
                m.pulse = m.pulse.max(thermal * 0.72);
            }

            let seed = m.drift_seed;
            let meander = Vec2::new(
                (sim_time_sec * 0.68 + seed * 19.7 + m.pos.y * 1.4).sin(),
                (sim_time_sec * 0.54 + seed * 13.3 - m.pos.x * 0.9).cos(),
            ) * (0.09 + (1.0 - calm) * 0.06);

            let base_vy = match m.kind {
                MoteKind::SiltSpeck => (sim_time_sec * 0.75 + seed * 11.1).sin() * 0.032,
                MoteKind::PollenPetal => -0.012 + (sim_time_sec * 0.95 + seed * 15.7).cos() * 0.028,
                MoteKind::BioSpore => 0.048 + (sim_time_sec * 1.15 + seed * 17.3).sin() * 0.026,
            };

            let target_vel = Vec3::new(
                attr_flow.x * 0.58 + cur_flow.x * 1.55 + meander.x + thermal_swirl.x,
                base_vy + thermal * 0.34,
                attr_flow.y * 0.58 + cur_flow.y * 1.55 + meander.y + thermal_swirl.y,
            );

            let blend = 1.0 - (-2.8 * dt).exp();
            m.vel += (target_vel - m.vel) * blend;
            m.pos += m.vel * dt;

            let new_xz = Vec2::new(m.pos.x, m.pos.z);
            let floor_limit = bed_y(new_xz) + 0.16;
            if m.pos.y < floor_limit {
                m.pos.y = floor_limit;
                m.vel.y = m.vel.y.max(0.02);
            }

            let too_far = new_xz.distance_squared(die_xz) > 10.8 * 10.8;
            let surfaced = m.pos.y > -0.07;
            if m.age >= m.max_age || too_far || surfaced {
                self.respawn_mote(i, die_xz, false);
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

    #[expect(
        clippy::too_many_arguments,
        reason = "internal native creature constructor helper"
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
            CreatureKind::Lantern => self.rand_range(-1.45, -2.35),
            CreatureKind::Leviathan => self.rand_range(-2.15, -3.05),
        };
        let wander_seed = self.next_rand();
        let color_variant = self.next_rand();
        let fwd = Vec2::new(heading.cos(), -heading.sin());
        let init_spd = match kind {
            CreatureKind::Koi => 0.95,
            CreatureKind::Minnow => 1.45,
            CreatureKind::Turtle => 0.58,
            CreatureKind::Lantern => 0.86,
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
            die_affinity: 0.30,
            color_variant,
            startle_cooldown: 0.6,
            nudge_cooldown: 1.8,
            curiosity_cooldown: wander_seed * 2.5,
            curiosity_elapsed: 0.0,
            steering: SteeringIntent {
                desired_dir: fwd,
                desired_speed: init_spd,
                target_y: preferred_depth,
                target_pellet: None,
            },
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

    fn push_env_prop_capped(&mut self, prop: EnvProp, focus_xz: Vec2) {
        if self.env_props.len() >= MAX_ENV_PROPS {
            if let Some((far_idx, _)) =
                self.env_props.iter().enumerate().max_by(|(_, a), (_, b)| {
                    a.pos_xz
                        .distance_squared(focus_xz)
                        .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                })
            {
                self.env_props.remove(far_idx);
            }
        }
        self.env_props.push(prop);
    }

    fn relic_id(cell: (i32, i32), local_idx: u32) -> u64 {
        let a = i64::from(cell.0)
            .cast_unsigned()
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let b = i64::from(cell.1)
            .cast_unsigned()
            .wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let c = u64::from(local_idx).wrapping_mul(0x94D0_49BB_1331_11EB);
        a ^ b.rotate_left(23) ^ c.rotate_left(41) ^ 0x71E0_C0DE_51A7_9921
    }

    fn push_relic_capped(&mut self, relic: SunkenRelic, focus_xz: Vec2) {
        if self.relics.iter().any(|existing| existing.id == relic.id) {
            return;
        }
        if self.relics.len() >= MAX_RELICS {
            if let Some((far_idx, _)) = self
                .relics
                .iter()
                .enumerate()
                .filter(|(_, r)| !r.awakened)
                .max_by(|(_, a), (_, b)| {
                    a.pos_xz
                        .distance_squared(focus_xz)
                        .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                })
                .or_else(|| {
                    self.relics.iter().enumerate().max_by(|(_, a), (_, b)| {
                        a.pos_xz
                            .distance_squared(focus_xz)
                            .total_cmp(&b.pos_xz.distance_squared(focus_xz))
                    })
                })
            {
                self.relics.remove(far_idx);
            }
        }
        self.relics.push(relic);
    }

    fn awaken_relic(&mut self, idx: usize, events: &mut Vec<WorldEvent>) {
        let Some(relic) = self.relics.get_mut(idx) else {
            return;
        };
        if relic.awakened {
            return;
        }
        relic.awakened = true;
        relic.awake_glow = 0.35;
        relic.pulse = 1.0;
        relic.reveal = 1.0;
        relic.stillness_charge = 1.0;
        let relic_id = relic.id;
        let spot = relic.pos_xz;

        if !self.awakened_relics.contains(&relic_id) {
            if self.awakened_relics.len() >= 48 {
                self.awakened_relics.remove(0);
            }
            self.awakened_relics.push(relic_id);
        }
        self.awakened_relic_count = self.awakened_relic_count.saturating_add(1);
        self.mystery_resonance = (self.mystery_resonance + 0.34).min(1.0);
        self.camera_awe = (self.camera_awe + 0.68).min(1.0);
        self.resonance_pulse = self.resonance_pulse.max(0.85);
        self.behavior_dirty = true;

        events.push(WorldEvent::RelicAwakened {
            total_awakened: self.awakened_relic_count,
        });

        // Grand mystic double-plate wave radiating out from the awakened monument.
        self.spawn_pond_ripple(
            spot,
            2,
            POND_CALL_SPEED * 0.72,
            POND_CALL_MAX_AGE * 0.95,
            1.05,
        );

        // Helical column of fine air pearls ascending from the awakened relic.
        let base_y = (bed_y(spot) + 0.35).clamp(-5.8, -0.75);
        for k in 0..8u32 {
            let a = (k as f32 / 8.0) * std::f32::consts::TAU;
            let rad = 0.25 + (k as f32) * 0.045;
            let y = (base_y + (k as f32) * 0.16).min(-0.26);
            let r = self.rand_range(0.036, 0.062);
            self.spawn_bubble(
                Vec3::new(spot.x + a.cos() * rad, y, spot.y - a.sin() * rad),
                r,
            );
        }

        // Convert nearby drifting motes into rising luminous bio-spores.
        for m in &mut self.motes {
            if !m.active {
                continue;
            }
            let d = Vec2::new(m.pos.x, m.pos.z).distance(spot);
            if d < 4.5 {
                m.kind = MoteKind::BioSpore;
                m.pulse = 1.0;
                m.vel.y += 0.22 * (1.0 - d / 4.5);
            }
        }

        // Nearby Lantern fish, Koi, and Turtles sense the awakening and pulse in calm reverence.
        for c in &mut self.creatures {
            let d = Vec2::new(c.pos.x, c.pos.z).distance(spot);
            if d < 12.0 {
                c.pulse = 1.0;
                c.die_affinity = (c.die_affinity + 0.10).min(1.0);
            }
        }
    }

    fn step_deep_drifter(
        &mut self,
        dt: f32,
        die_xz: Vec2,
        die_is_resting: bool,
        events: &mut Vec<WorldEvent>,
    ) {
        if !self.drifter.active {
            let rate = 1.0 + self.mystery_resonance * 0.55 + depth_norm(die_xz) * 0.45;
            self.drifter.cooldown = (self.drifter.cooldown - dt * rate).max(0.0);
            if self.drifter.cooldown <= 0.0 && self.calmness > 0.54 {
                let approach_ang = self.rand_range(0.0, std::f32::consts::TAU);
                let forward = Vec2::new(approach_ang.cos(), -approach_ang.sin());
                let side = Vec2::new(-forward.y, forward.x);
                let lateral_offset = self.rand_range(-2.35, 2.35);
                let spawn_pos = die_xz - forward * 9.5 + side * lateral_offset;
                self.drifter = DeepDrifter {
                    active: true,
                    pos_xz: spawn_pos,
                    heading: approach_ang,
                    speed: self.rand_range(0.58, 0.80),
                    phase: self.rand_range(0.0, std::f32::consts::TAU),
                    presence: 0.0,
                    reveal: 0.0,
                    age: 0.0,
                    max_age: self.rand_range(23.0, 29.0),
                    cooldown: 0.0,
                    announced: false,
                };
            }
            return;
        }

        self.drifter.age += dt;
        self.drifter.phase += dt * 1.35;
        let drift_turn = (self.drifter.phase * 0.35).sin() * 0.045 * dt;
        self.drifter.heading = wrap_angle(self.drifter.heading + drift_turn);
        let fwd = Vec2::new(self.drifter.heading.cos(), -self.drifter.heading.sin());
        self.drifter.pos_xz += fwd * (self.drifter.speed * dt);

        // Smooth bell-shaped fade-in / fade-out across its solitary crossing; shyly dims if water is agitated.
        let life_in = (self.drifter.age / 4.2).clamp(0.0, 1.0);
        let life_out = ((self.drifter.max_age - self.drifter.age) / 4.8).clamp(0.0, 1.0);
        let calm_gate = ((self.calmness - 0.28) / 0.38).clamp(0.0, 1.0);
        let target_presence = life_in * life_out * (0.20 + 0.80 * calm_gate);
        let blend = 1.0 - (-1.4 * dt).exp();
        self.drifter.presence += (target_presence - self.drifter.presence) * blend;

        // Dorsal constellation shimmer blooms under Mirror Window, Warm Hearth, or Deep Bell sonar.
        let d_clarity = if self.clarity_window > 0.05 {
            let dc = self.drifter.pos_xz.distance(self.clarity_center_xz);
            ((1.0 - dc / 6.5).clamp(0.0, 1.0)) * self.clarity_window
        } else {
            0.0
        };
        let d_hearth = if self.hearth_glow > 0.05 {
            let dh = self.drifter.pos_xz.distance(self.hearth_center_xz);
            ((1.0 - dh / 6.0).clamp(0.0, 1.0)) * self.hearth_glow * 0.85
        } else {
            0.0
        };
        let target_reveal = d_clarity.max(d_hearth);
        if target_reveal > self.drifter.reveal {
            self.drifter.reveal = (self.drifter.reveal + dt * 1.4).min(target_reveal);
        } else {
            self.drifter.reveal = (self.drifter.reveal - dt * 0.32).max(target_reveal);
        }

        // Hushed sub-aquatic presence cue as the shadow glides beneath a calm die.
        let dist_die = self.drifter.pos_xz.distance(die_xz);
        if !self.drifter.announced
            && dist_die < 4.2
            && self.drifter.presence > 0.42
            && self.calmness > 0.54
            && die_is_resting
        {
            self.drifter.announced = true;
            self.camera_awe = (self.camera_awe + 0.22).min(1.0);
            self.mystery_resonance = (self.mystery_resonance + 0.08).min(1.0);
            events.push(WorldEvent::DeepPresence);
        }

        if self.drifter.age >= self.drifter.max_age || dist_die > 17.5 {
            self.drifter.active = false;
            self.drifter.presence = 0.0;
            self.drifter.reveal = 0.0;
            self.drifter.cooldown = self.rand_range(24.0, 38.0);
        }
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
            let sink_deep = local_depth > 0.26 && i % 3 == 0;
            let target_depth = if sink_deep {
                self.rand_range(-2.35, -1.10)
            } else {
                self.rand_range(-0.38, -0.22)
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
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

fn wrap_angle(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use one_die_kernel::time::{KINEMATICS_DT, PHYSICS_DT};

    fn step_world_60hz(
        world: &mut WorldState,
        step_idx: u64,
        die_pos: Vec3,
        die_is_resting: bool,
        die_speed: f32,
    ) -> Vec<WorldEvent> {
        let sim_t = (step_idx as f32) * KINEMATICS_DT;
        world.step_under_nudge_spring(PHYSICS_DT);
        world.step_under_nudge_spring(PHYSICS_DT);
        if step_idx.is_multiple_of(4) || world.take_behavior_dirty() {
            world.step_behavior(die_pos, die_is_resting, die_speed, sim_t);
        }
        world.step_kinematics(KINEMATICS_DT, die_pos, die_is_resting, sim_t, &[])
    }

    #[test]
    fn native_pond_is_autonomously_inhabited_across_depths() {
        let world = WorldState::new();
        assert!(world.creatures.iter().any(|c| c.kind == CreatureKind::Koi));
        assert!(world
            .creatures
            .iter()
            .any(|c| c.kind == CreatureKind::Minnow));
        assert!(world
            .creatures
            .iter()
            .any(|c| c.kind == CreatureKind::Turtle));
        assert!(world
            .creatures
            .iter()
            .any(|c| c.kind == CreatureKind::Lantern));
        assert!(world
            .creatures
            .iter()
            .any(|c| c.kind == CreatureKind::Leviathan));
        assert!(world.creatures.iter().all(|c| c.pos.y < -0.2));
        assert!(world.habitats.iter().any(|h| h.flora == FloraKind::Kelp));
        assert!(world
            .habitats
            .iter()
            .any(|h| h.flora == FloraKind::Eelgrass));
        assert!(world
            .habitats
            .iter()
            .any(|h| h.flora == FloraKind::Hornwort));
        assert!(world.habitats.iter().any(|h| h.flora == FloraKind::Cattail));
        assert!(world.habitats.iter().any(|h| h.has_duckweed));
    }

    #[test]
    fn portal_die_never_spawns_creatures_on_any_face() {
        let mut world = WorldState::new();
        let initial_ids: Vec<u64> = world.creatures.iter().map(|c| c.id).collect();
        for face in 1..=6u8 {
            world.on_die_settled(face, Vec3::new(0.0, 0.5, 0.0), 0.3, Vec2::X, 0.0);
        }
        let after_ids: Vec<u64> = world.creatures.iter().map(|c| c.id).collect();
        assert_eq!(initial_ids, after_ids);
    }

    #[test]
    fn portal_die_never_spawns_flora_on_any_face() {
        let mut world = WorldState::new();
        // Verify both populated shallows and an explicitly bare shallow patch never conjure flora.
        let initial_spots: Vec<Vec2> = world.habitats.iter().map(|h| h.pos_xz).collect();
        for face in 1..=6u8 {
            world.on_die_settled(face, Vec3::new(0.0, 0.5, 0.0), 0.3, Vec2::X, 0.0);
        }
        let after_origin: Vec<Vec2> = world.habitats.iter().map(|h| h.pos_xz).collect();
        assert_eq!(initial_spots, after_origin);

        world.habitats.clear();
        for face in 1..=6u8 {
            world.on_die_settled(face, Vec3::new(0.0, 0.5, 0.0), 0.7, Vec2::X, 0.0);
        }
        assert!(world.habitats.is_empty());
    }

    #[test]
    fn face_four_warm_lantern_hearth_pearls_and_draws_lantern_fish() {
        let mut world = WorldState::new();
        let lantern_idx = world
            .creatures
            .iter()
            .position(|c| c.kind == CreatureKind::Lantern)
            .expect("initial cell should contain a native Lantern fish");
        world.creatures[lantern_idx].pos = Vec3::new(4.2, -2.05, -2.4);
        let start_y = world.creatures[lantern_idx].pos.y;

        world.on_die_settled(4, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);
        assert!(world.thermal_updraft_at(Vec2::ZERO) > 0.95);
        assert!(world.thermal_updraft_at(Vec2::new(12.0, 0.0)) < 0.05);
        assert_eq!(world.creatures[lantern_idx].mood, CreatureMood::Basking);

        // Clear initial bubbles and step 1.5s to verify sustained pearling/thermal bubble emission
        // and upward Lantern fish ascent into the warm lantern cone.
        for b in &mut world.bubbles {
            b.active = false;
        }
        for step in 0..90u64 {
            step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        }
        let active_bubbles = world.bubbles.iter().filter(|b| b.active).count();
        assert!(
            active_bubbles >= 3,
            "expected sustained thermal/pearling bubbles, got {active_bubbles}"
        );
        assert!(
            world.creatures[lantern_idx].pos.y > start_y + 0.35,
            "expected Lantern fish to ascend toward the warm lantern cone"
        );
    }

    #[test]
    fn all_six_portal_faces_activate_distinct_transmissions() {
        let mut world = WorldState::new();

        world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);
        assert_eq!(world.active_pellet_count(), 7);

        world.on_die_settled(2, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);
        assert!(world.current_strength >= 0.95);
        assert!(world.portal_current_flow(Vec2::ZERO).length() > 0.5);

        world.on_die_settled(3, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);
        assert!(world.rain_timer > 2.5);
        assert!(world
            .creatures
            .iter()
            .any(|c| c.mood == CreatureMood::Playful));
        assert!(world
            .creatures
            .iter()
            .any(|c| c.mood == CreatureMood::Sheltering));

        let prev_bloom: f32 = world.habitats.iter().map(|h| h.bloom).sum();
        let evs = world.on_die_settled(4, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);
        assert!(world.hearth_glow >= 0.99);
        assert!(world.habitats.iter().map(|h| h.bloom).sum::<f32>() > prev_bloom + 0.5);
        assert!(evs
            .iter()
            .any(|e| matches!(e, WorldEvent::PortalResonance { axis: 3 })));

        world.calmness = 0.25;
        world.on_die_settled(5, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);
        assert!(world.clarity_window >= 0.99);
        assert!(world.calmness >= 0.75);

        world.on_die_settled(6, Vec3::new(2.0, 0.5, -2.0), 0.0, Vec2::X, 0.0);
        assert!(world.pond_ripples.iter().any(|r| r.active && r.kind == 2));
        assert!(world
            .creatures
            .iter()
            .any(|c| c.kind == CreatureKind::Leviathan && c.mood == CreatureMood::Summoned));
    }

    #[test]
    fn fish_swarm_to_dropped_food_and_grow_plumper() {
        let mut world = WorldState::new();
        world.on_die_settled(1, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);
        assert_eq!(world.active_pellet_count(), 7);

        let mut eaten_events = 0usize;
        for step in 0..360 {
            let evs = step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
            for ev in evs {
                if matches!(ev, WorldEvent::FoodEaten { .. }) {
                    eaten_events += 1;
                }
            }
        }

        assert!(world.active_pellet_count() < 7);
        assert!(eaten_events > 0);
        assert!(world
            .creatures
            .iter()
            .any(|c| c.meals_eaten > 0 && c.growth > 1.05));
    }

    #[test]
    fn wandering_to_distant_cell_hydrates_new_native_inhabitants() {
        let mut world = WorldState::new();
        let initial_cells = world.populated_cells.len();
        let far_die = Vec3::new(BASIN_CELL_SIZE, 0.5, 0.0);
        world.step_behavior(far_die, true, 0.0, 0.0);
        assert!(world.populated_cells.len() > initial_cells);
        assert!(world
            .creatures
            .iter()
            .any(|c| c.home_cell == (1, 0) && c.kind == CreatureKind::Leviathan));
    }

    #[test]
    fn face_six_deep_bell_echoes_across_existing_pond_life() {
        let mut world = WorldState::new();
        world.on_die_settled(6, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);

        let mut echoes = 0usize;
        for step in 0..160 {
            let evs = step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
            for ev in evs {
                if matches!(ev, WorldEvent::PondCallEcho { .. }) {
                    echoes += 1;
                }
            }
        }
        assert!(echoes >= 3, "expected >= 3 echoes, got {echoes}");
    }

    #[test]
    fn creature_brushing_under_resting_die_nudges_surface_back() {
        let mut world = WorldState::new();
        world.creatures[0].pos = Vec3::new(0.12, -0.32, 0.08);
        world.creatures[0].nudge_cooldown = 0.0;

        let mut saw_nudge = false;
        for step in 0..15 {
            let evs = step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
            if evs
                .iter()
                .any(|e| matches!(e, WorldEvent::UnderSurfaceNudge { .. }))
            {
                saw_nudge = true;
            }
        }
        assert!(saw_nudge && world.under_nudge_lift().abs() > 0.001);
    }

    #[test]
    fn rapid_taps_agitate_water_and_stillness_restores_calmness() {
        let mut world = WorldState::new();
        let start = world.calmness;
        for i in 0..4u64 {
            world.on_user_tap((i as f64) * 0.10);
            for sub in 0..6u64 {
                step_world_60hz(
                    &mut world,
                    i * 6 + sub,
                    Vec3::new(0.0, 0.5, 0.0),
                    false,
                    2.0,
                );
            }
        }
        let agitated = world.calmness;
        assert!(agitated < start - 0.30);

        for step in 0..240u64 {
            step_world_60hz(&mut world, 24 + step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        }
        assert!(world.calmness > agitated + 0.35);
    }

    #[test]
    fn resting_calmly_in_spiral_basin_eye_awakens_deep_presence_without_spawning() {
        let mut world = WorldState::new();
        let basin = basin_in_cell(0, 0);
        let eye_die = Vec3::new(basin.center.x, 0.5, basin.center.y);
        world.calmness = 0.85;

        step_world_60hz(&mut world, 0, eye_die, true, 0.0);
        let count_on_arrival = world.creatures.len();
        let basin_leviathan_id = world
            .creatures
            .iter()
            .find(|c| c.home_cell == (0, 0) && c.kind == CreatureKind::Leviathan)
            .expect("cell (0, 0) should already have its native Leviathan")
            .id;

        let mut awakened = false;
        let mut saw_reverence = false;
        for step in 1..220u64 {
            let evs = step_world_60hz(&mut world, step, eye_die, true, 0.0);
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

        assert!(awakened);
        assert!(saw_reverence);
        assert_eq!(world.creatures.len(), count_on_arrival);
        assert!(world
            .creatures
            .iter()
            .any(|c| c.id == basin_leviathan_id && c.mood == CreatureMood::Summoned));
    }

    #[test]
    fn fast_minnows_get_curious_and_bored_quickly() {
        let mut world = WorldState::new();
        let minnow_idx = world
            .creatures
            .iter()
            .position(|c| c.kind == CreatureKind::Minnow)
            .expect("initial cell should have a native Minnow");

        // Place a single minnow nearby with zero cooldown and push others away to isolate its cadence.
        for (idx, c) in world.creatures.iter_mut().enumerate() {
            if idx == minnow_idx {
                c.pos = Vec3::new(2.2, -0.55, 0.0);
                c.home_xz = Vec2::new(2.2, 0.0);
                c.curiosity_cooldown = 0.0;
                c.wander_seed = 0.2;
            } else {
                c.pos = Vec3::new(15.0, -1.2, 15.0);
                c.home_xz = Vec2::new(15.0, 15.0);
            }
        }

        let mut entered_curious_sec: Option<f32> = None;
        let mut left_curious_sec: Option<f32> = None;
        let mut cooldown_after_bored = 0.0_f32;

        for step in 0..480u64 {
            step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
            let t = (step as f32) * KINEMATICS_DT;
            let m = &world.creatures[minnow_idx];
            if entered_curious_sec.is_none() && m.mood == CreatureMood::Curious {
                entered_curious_sec = Some(t);
            } else if entered_curious_sec.is_some()
                && left_curious_sec.is_none()
                && m.mood == CreatureMood::Cruise
            {
                left_curious_sec = Some(t);
                cooldown_after_bored = m.curiosity_cooldown;
                break;
            }
        }

        let enter_t = entered_curious_sec.expect("minnow should become curious quickly");
        let leave_t = left_curious_sec.expect("minnow should get bored and return to Cruise");
        assert!(
            enter_t < 3.0,
            "fast minnow should become curious quickly, took {enter_t:.2}s"
        );
        assert!(
            leave_t - enter_t < 3.0,
            "fast minnow should get bored quickly, lingered {:.2}s",
            leave_t - enter_t
        );
        assert!(
            cooldown_after_bored > 8.0,
            "bored minnow should have a substantial curiosity cooldown, got {cooldown_after_bored:.2}s"
        );
    }

    #[test]
    fn cautious_turtle_waits_for_stillness_then_creeps_in_to_nudge_die() {
        let mut world = WorldState::new();
        let turtle_idx = world
            .creatures
            .iter()
            .position(|c| c.kind == CreatureKind::Turtle)
            .expect("initial cell should have a native Turtle");

        for (idx, c) in world.creatures.iter_mut().enumerate() {
            if idx == turtle_idx {
                c.pos = Vec3::new(3.1, -0.78, 0.0);
                c.home_xz = Vec2::new(2.8, 0.0);
                c.heading = std::f32::consts::PI;
                c.curiosity_cooldown = 0.0;
                c.nudge_cooldown = 0.0;
                c.wander_seed = 0.25;
            } else {
                c.pos = Vec3::new(16.0, -1.2, 16.0);
                c.home_xz = Vec2::new(16.0, 16.0);
            }
        }
        world.calmness = 0.85;

        // First 3 seconds of resting is still too brief for a cautious Turtle.
        for step in 0..180u64 {
            step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        }
        assert_eq!(
            world.creatures[turtle_idx].mood,
            CreatureMood::Cruise,
            "cautious turtle should stay in Cruise during early stillness"
        );

        // Let the die stay motionless; turtle should grow curious, spiral closer, nudge the die,
        // and then glide back to Cruise on cooldown.
        let mut saw_curious = false;
        let mut saw_nudge = false;
        let mut min_dist = f32::INFINITY;
        for step in 180..1200u64 {
            let evs = step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
            let t = &world.creatures[turtle_idx];
            if t.mood == CreatureMood::Curious {
                saw_curious = true;
            }
            let d = Vec2::new(t.pos.x, t.pos.z).length();
            min_dist = min_dist.min(d);
            if evs.iter().any(|e| {
                matches!(
                    e,
                    WorldEvent::UnderSurfaceNudge {
                        is_leviathan: false
                    }
                )
            }) {
                saw_nudge = true;
                break;
            }
        }

        assert!(
            saw_curious,
            "turtle should grow curious about a motionless die"
        );
        assert!(
            saw_nudge,
            "curious turtle should creep close enough to nudge a motionless die (min_dist={min_dist:.2})"
        );
        assert_eq!(
            world.creatures[turtle_idx].mood,
            CreatureMood::Cruise,
            "turtle should return calmly to Cruise after delivering a curious nudge"
        );
        assert!(
            world.creatures[turtle_idx].curiosity_cooldown > 15.0,
            "turtle should wait on cooldown before nudging again"
        );
    }

    #[test]
    fn curious_visitors_stay_capped_and_do_not_crowd_resting_die() {
        let mut world = WorldState::new();
        // Trigger Mirror Window and a calm rest period that previously pulled everyone into Curious.
        world.on_die_settled(5, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);

        let mut max_curious_seen = 0usize;
        for step in 0..900u64 {
            step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
            let curious_now = world
                .creatures
                .iter()
                .filter(|c| c.mood == CreatureMood::Curious)
                .count();
            max_curious_seen = max_curious_seen.max(curious_now);
        }

        assert!(
            max_curious_seen <= MAX_CURIOUS_VISITORS + 1,
            "simultaneous Curious visitors should stay capped, saw {max_curious_seen}"
        );
        let close_crowd = world
            .creatures
            .iter()
            .filter(|c| Vec2::new(c.pos.x, c.pos.z).length() < 1.8)
            .count();
        assert!(
            close_crowd <= 4,
            "creatures should not pile up directly under the resting die, found {close_crowd} within 1.8u"
        );
    }

    #[test]
    fn die_affinity_decays_gently_and_drops_when_startled() {
        let mut world = WorldState::new();
        world.creatures[0].die_affinity = 0.90;
        world.creatures[0].pos = Vec3::new(8.0, -0.8, 0.0);
        world.creatures[0].home_xz = Vec2::new(8.0, 0.0);

        for step in 0..600u64 {
            step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        }
        let after_decay = world.creatures[0].die_affinity;
        assert!(
            after_decay < 0.85,
            "die_affinity should gently decay over time instead of staying locked at 0.90, got {after_decay:.3}"
        );

        // Startling a creature near impact should lower affinity and set a curiosity cooldown.
        world.creatures[0].pos = Vec3::new(0.5, -0.5, 0.0);
        world.creatures[0].startle_cooldown = 0.0;
        world.creatures[0].curiosity_cooldown = 0.0;
        let pre_startle = world.creatures[0].die_affinity;
        world.on_die_impact(Vec3::new(0.0, 0.5, 0.0), 0.9);
        assert!(world.creatures[0].die_affinity < pre_startle);
        assert!(world.creatures[0].curiosity_cooldown >= 4.5);
    }

    #[test]
    fn miniature_biomes_populate_diverse_flora_and_benthic_landmarks() {
        let world = WorldState::new();
        for flora in [
            FloraKind::Kelp,
            FloraKind::Eelgrass,
            FloraKind::Hornwort,
            FloraKind::Cattail,
            FloraKind::WaterFern,
            FloraKind::RiverFan,
            FloraKind::SporePod,
        ] {
            assert!(
                world.habitats.iter().any(|h| h.flora == flora),
                "expected native {flora:?} in cell (0, 0)"
            );
        }
        for prop in [
            EnvPropKind::RiverBoulders,
            EnvPropKind::SunkenDriftwood,
            EnvPropKind::SteppedStones,
            EnvPropKind::GrottoArch,
        ] {
            assert!(
                world.env_props.iter().any(|p| p.kind == prop),
                "expected native benthic landmark {prop:?} in cell (0, 0)"
            );
        }
        // Portal die never spawns benthic formations either.
        let mut world = world;
        let initial_props: Vec<Vec2> = world.env_props.iter().map(|p| p.pos_xz).collect();
        for face in 1..=6u8 {
            world.on_die_settled(face, Vec3::new(0.0, 0.5, 0.0), 0.4, Vec2::X, 0.0);
        }
        let after_props: Vec<Vec2> = world.env_props.iter().map(|p| p.pos_xz).collect();
        assert_eq!(initial_props, after_props);
    }

    #[test]
    fn water_motes_drift_with_currents_thermals_and_recenter_on_wander() {
        let mut world = WorldState::new();
        assert!(world.motes.iter().all(|m| m.active));
        assert!(world.motes.iter().any(|m| m.kind == MoteKind::SiltSpeck));
        assert!(world.motes.iter().any(|m| m.kind == MoteKind::PollenPetal));
        assert!(world.motes.iter().any(|m| m.kind == MoteKind::BioSpore));

        // Face 2 Twin Current should sweep nearby motes along the stream direction.
        world.on_die_settled(2, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 0.0);
        let dir = world.current_dir;
        for step in 0..30u64 {
            step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
        }
        let aligned_count = world
            .motes
            .iter()
            .filter(|m| {
                let d = Vec2::new(m.pos.x, m.pos.z).length();
                d < 4.5 && Vec2::new(m.vel.x, m.vel.z).dot(dir) > 0.15
            })
            .count();
        assert!(
            aligned_count >= 5,
            "expected motes near Face 2 current to drift with stream, found {aligned_count}"
        );

        // Wandering far away should smoothly recenter motes into the new active pond cylinder.
        let far_die = Vec3::new(BASIN_CELL_SIZE, 0.5, 0.0);
        for step in 30..120u64 {
            step_world_60hz(&mut world, step, far_die, true, 0.0);
        }
        assert!(
            world.motes.iter().all(|m| {
                let d = Vec2::new(m.pos.x - far_die.x, m.pos.z - far_die.z).length();
                m.active && d <= 11.2 && m.pos.y < -0.05
            }),
            "all water motes should stay submerged and recentered around the wandering die"
        );
        assert!(
            world.env_props.iter().any(|p| p.cell == (1, 0)),
            "wandering into cell (1, 0) should hydrate its procedural biome landmarks"
        );
    }

    #[test]
    fn sunken_relics_exist_natively_answer_deep_bell_and_awaken_on_attuned_face() {
        let mut world = WorldState::new();
        assert!(world
            .relics
            .iter()
            .any(|r| r.kind == RelicKind::SunkenObelisk));
        assert!(world.relics.iter().any(|r| r.kind == RelicKind::SunkenGate));
        assert!(world.relics.iter().any(|r| r.kind == RelicKind::TideDial));
        let initial_ids: Vec<u64> = world.relics.iter().map(|r| r.id).collect();

        // Face-6 Deep Bell sonar sweeps across nearby relics and elicits a RelicSonarReply.
        let target_relic = world.relics[0];
        let near_pos = Vec3::new(target_relic.pos_xz.x + 1.2, 0.5, target_relic.pos_xz.y);
        world.on_die_settled(6, near_pos, 0.0, Vec2::X, 0.0);
        let mut saw_sonar_reply = false;
        for step in 0..120u64 {
            let evs = step_world_60hz(&mut world, step, near_pos, true, 0.0);
            if evs.iter().any(|e| {
                matches!(
                    e,
                    WorldEvent::RelicSonarReply { attuned_face }
                    if *attuned_face == target_relic.attuned_face
                )
            }) {
                saw_sonar_reply = true;
                break;
            }
        }
        assert!(
            saw_sonar_reply,
            "expected Face-6 Deep Bell to trigger RelicSonarReply for nearby relic"
        );

        // Rolling the relic's attuned face nearby awakens it permanently and lifts mystery_resonance.
        let awaken_evs =
            world.on_die_settled(target_relic.attuned_face, near_pos, 0.0, Vec2::X, 2.0);
        assert!(
            awaken_evs
                .iter()
                .any(|e| matches!(e, WorldEvent::RelicAwakened { total_awakened: 1 })),
            "expected RelicAwakened event on attuned face settle: {awaken_evs:?}"
        );
        assert!(world.relics[0].awakened);
        assert!(world.mystery_resonance >= 0.30);
        assert_eq!(world.awakened_relic_count, 1);

        // Portal rolls never conjure new relics out of thin air.
        let after_ids: Vec<u64> = world.relics.iter().map(|r| r.id).collect();
        assert_eq!(initial_ids, after_ids);
    }

    #[test]
    fn calm_vigil_over_dormant_relic_awakens_it_and_far_cells_hydrate_procedural_relics() {
        let mut world = WorldState::new();
        let relic_pos = world.relics[2].pos_xz;
        let die_over = Vec3::new(relic_pos.x, 0.5, relic_pos.y);
        world.calmness = 0.88;

        let mut awakened = false;
        for step in 0..360u64 {
            let evs = step_world_60hz(&mut world, step, die_over, true, 0.0);
            if evs
                .iter()
                .any(|e| matches!(e, WorldEvent::RelicAwakened { .. }))
            {
                awakened = true;
                break;
            }
        }
        assert!(awakened, "calm vigil over a dormant relic should awaken it");
        assert!(world.relics[2].awakened);

        let far_die = Vec3::new(BASIN_CELL_SIZE, 0.5, 0.0);
        world.step_behavior(far_die, true, 0.0, 6.0);
        assert!(
            world.relics.iter().any(|r| r.cell == (1, 0)),
            "wandering into cell (1, 0) should hydrate its procedural Sunken Relics"
        );
    }

    #[test]
    fn deep_drifter_glides_beneath_calm_die_emits_presence_and_reveals_under_window() {
        let mut world = WorldState::new();
        world.calmness = 0.86;
        world.drifter.cooldown = 0.1;

        let mut saw_active = false;
        let mut saw_presence = false;
        for step in 0..1200u64 {
            let evs = step_world_60hz(&mut world, step, Vec3::new(0.0, 0.5, 0.0), true, 0.0);
            if world.drifter.active {
                saw_active = true;
            }
            if evs.iter().any(|e| matches!(e, WorldEvent::DeepPresence)) {
                saw_presence = true;
                // Opening Face-5 Mirror Window while the Deep Drifter glides under should unveil it.
                world.on_die_settled(5, Vec3::new(0.0, 0.5, 0.0), 0.0, Vec2::X, 10.0);
                break;
            }
        }
        assert!(
            saw_active,
            "DeepDrifter should spawn once cooldown elapses in calm water"
        );
        assert!(
            saw_presence,
            "DeepDrifter should emit DeepPresence when gliding under calm die"
        );
        assert!(
            world.drifter.reveal > 0.5,
            "Mirror Window should reveal the Deep Drifter's dorsal markings"
        );
    }
}
