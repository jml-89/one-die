//! Pond vocabulary: limits, kinds, and the value records that live beneath the water-skin.

use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::BiomeKind;

use crate::rite::Rite;

/// Nominal shallow pond floor depth constant (actual depth varies continuously via `one_die_terrain::bed_y`).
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
pub const MAX_CURIOUS_VISITORS: usize = 3;

/// Expansion speed of a Face-6 Deep Bell Call Wave in world units per second.
pub const POND_CALL_SPEED: f32 = 4.2;
pub const POND_CALL_MAX_AGE: f32 = 3.4;

/// Duration of Face 3's delicate Ink Rain shower in seconds.
pub const RAIN_DURATION: f32 = 3.2;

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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteeringIntent {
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
#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// 0..1 trust/attachment to the die (grows when fed, called, or met calmly, then decays gently).
    pub floater_affinity: f32,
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
    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.heading.cos(), -self.heading.sin())
    }

    #[must_use]
    pub const fn base_cruise_speed(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 0.92,
            CreatureKind::Minnow => 1.38,
            CreatureKind::Turtle => 0.56,
            CreatureKind::Leviathan => 0.72,
            CreatureKind::Lantern => 0.86,
        }
    }

    #[must_use]
    pub const fn turn_rate(&self) -> f32 {
        match self.kind {
            CreatureKind::Koi => 3.5,
            CreatureKind::Minnow => 6.4,
            CreatureKind::Turtle => 2.1,
            CreatureKind::Leviathan => 1.55,
            CreatureKind::Lantern => 4.2,
        }
    }

    #[must_use]
    pub fn eat_radius(&self) -> f32 {
        let base = match self.kind {
            CreatureKind::Koi => 0.34,
            CreatureKind::Minnow => 0.28,
            CreatureKind::Turtle => 0.36,
            CreatureKind::Leviathan => 0.58,
            CreatureKind::Lantern => 0.32,
        };
        base * self.growth.sqrt()
    }

    #[must_use]
    pub const fn personal_radius(&self) -> f32 {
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
    #[must_use]
    pub const fn min_stillness_for_curiosity(&self) -> f32 {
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
    #[must_use]
    pub fn curious_visit_duration(&self) -> f32 {
        match self.kind {
            CreatureKind::Minnow => 1.5 + self.wander_seed * 0.9,
            CreatureKind::Koi => 5.2 + self.wander_seed * 1.6 + self.floater_affinity * 1.0,
            CreatureKind::Lantern => 5.8 + self.wander_seed * 1.6 + self.floater_affinity * 1.0,
            CreatureKind::Turtle => 10.5 + self.wander_seed * 2.5 + self.floater_affinity * 1.5,
            CreatureKind::Leviathan => 12.5 + self.wander_seed * 2.5 + self.floater_affinity * 2.0,
        }
    }

    /// Cooldown duration (seconds) after boredom or a satisfying nudge before revisiting the die.
    #[must_use]
    pub fn curiosity_cooldown_duration(&self) -> f32 {
        match self.kind {
            CreatureKind::Minnow => 11.0 + self.wander_seed * 6.0,
            CreatureKind::Koi => 15.0 + self.wander_seed * 7.0,
            CreatureKind::Lantern => 16.0 + self.wander_seed * 7.0,
            CreatureKind::Turtle => 19.0 + self.wander_seed * 8.0,
            CreatureKind::Leviathan => 26.0 + self.wander_seed * 10.0,
        }
    }

    /// Max fraction that `floater_affinity` can shift a creature's home territory toward the die,
    /// keeping native species rooted in their shoals, drop-offs, and Spiral Basins.
    #[must_use]
    pub const fn home_leash_weight(&self) -> f32 {
        match self.kind {
            CreatureKind::Minnow => 0.20,
            CreatureKind::Koi => 0.32,
            CreatureKind::Lantern => 0.26,
            CreatureKind::Turtle => 0.24,
            CreatureKind::Leviathan => 0.16,
        }
    }

    /// Baseline breathing room (world units) a cruising creature keeps around the die.
    #[must_use]
    pub const fn cruise_comfort_radius(&self) -> f32 {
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
#[derive(Clone, Copy, Debug, PartialEq)]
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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PondHabitat {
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
#[derive(Clone, Copy, Debug, PartialEq)]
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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunkenRelic {
    pub id: u64,
    pub pos_xz: Vec2,
    pub cell: (i32, i32),
    pub kind: RelicKind,
    pub yaw: f32,
    pub scale: f32,
    /// Rite that harmonizes and awakens this relic when performed nearby.
    pub attuned_rite: Rite,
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
#[derive(Clone, Copy, Debug, PartialEq)]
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
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
#[derive(Clone, Copy, Debug, PartialEq)]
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
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
