//! The shoal: every native creature alive in the pond, what each decides to do, and how it swims.
//!
//! A creature knows the rest of the pond only as the [`Surroundings`] it is shown when it
//! decides, and as the pellets and pads it is shown when it swims. What it does to anything
//! but itself comes back as a [`Swim`] for the pond to carry out.

use alloc::vec::Vec;
use num_traits::Float;

use glam::{Vec2, Vec3};
use one_die_terrain::SpiralBasin;

use crate::chance::Lcg;
use crate::entities::{
    CreatureKind, CreatureMood, DeepDrifter, FoodPellet, PondCreature, PondHabitat, SteeringIntent,
    SunkenRelic, MAX_CREATURES,
};
use crate::events::PondEvent;
use crate::rite::Floater;
use crate::waters::{BubbleSeed, Glow, RippleSeed};

mod decide;
mod react;
mod swim;

pub use react::CallAnswer;

/// The pond's living creatures.
#[derive(Clone, Debug, PartialEq)]
pub struct Shoal {
    pub creatures: Vec<PondCreature>,
    /// Identifier the next spawned creature will carry.
    pub next_id: u64,
}

/// Everything a creature can sense when it decides what to do next.
#[derive(Clone, Copy, Debug)]
pub struct Surroundings<'a> {
    /// Whatever rests on, or tumbles over, the water-skin above.
    pub floater: Floater,
    pub sim_time_sec: f32,
    /// The Spiral Basin nearest the floater.
    pub basin: SpiralBasin,
    /// Pond-wide eagerness after food is offered (`0..1`).
    pub excitement: f32,
    /// Water stillness (`0..1`).
    pub calmness: f32,
    /// Seconds the floater has rested undisturbed.
    pub floater_still_time: f32,
    /// Light standing in the water: the clear window and the warm hearth.
    pub glow: Glow,
    pub rain_active: bool,
    pub rain_center_xz: Vec2,
    pub current_center_xz: Vec2,
    pub current_dir: Vec2,
    pub current_strength: f32,
    pub pellets: &'a [FoodPellet],
    pub habitats: &'a [PondHabitat],
    pub relics: &'a [SunkenRelic],
    pub drifter: DeepDrifter,
}

/// A creature brushing the underside of the resting floater.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nudge {
    /// Unit direction from the floater's center to the creature (zero if directly beneath).
    pub off_dir: Vec2,
    /// How hard it pushes (`0..1`).
    pub strength: f32,
    pub is_leviathan: bool,
}

/// What a step of swimming did to the pond beyond the shoal itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swim {
    /// Slots of the pellets that were eaten, in the order they were eaten.
    pub eaten: Vec<usize>,
    /// One [`PondEvent::FoodEaten`] per meal, in order.
    pub events: Vec<PondEvent>,
    /// Brushes against the underside of the floater, in order.
    pub nudges: Vec<Nudge>,
    /// Bubbles released, in order.
    pub bubbles: Vec<BubbleSeed>,
    /// Ripples raised, in order.
    pub ripples: Vec<RippleSeed>,
    /// Indices of the pads swimmers brushed against, one entry per brush, in order.
    pub brushed_pads: Vec<usize>,
    /// Whether something happened that creatures should reconsider their decisions over
    /// before the next scheduled behavior pass.
    pub refresh: bool,
}

impl Shoal {
    /// An empty shoal.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            creatures: Vec::with_capacity(MAX_CREATURES),
            next_id: 1,
        }
    }

    /// Adds a native creature, first letting go of the one farthest from where it appears (and
    /// not yet bonded with the floater) if the pond is full. Its depth, wander and colour are
    /// drawn from `rng`.
    #[expect(
        clippy::too_many_arguments,
        reason = "one argument per trait a native creature is born with"
    )]
    pub(crate) fn spawn_native(
        &mut self,
        rng: &mut Lcg,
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
                        && c.floater_affinity < 0.72
                })
                .max_by(|(_, a), (_, b)| {
                    let da = Vec2::new(a.pos.x, a.pos.z).distance_squared(pos_xz);
                    let db = Vec2::new(b.pos.x, b.pos.z).distance_squared(pos_xz);
                    da.total_cmp(&db)
                })
                .map_or(0, |(idx, _)| idx);
            self.creatures.remove(victim);
        }

        let id = self.next_id;
        self.next_id += 1;
        let preferred_depth = match kind {
            CreatureKind::Koi => rng.range(-0.68, -1.12),
            CreatureKind::Minnow => rng.range(-0.52, -0.96),
            CreatureKind::Turtle => rng.range(-0.58, -1.04),
            CreatureKind::Lantern => rng.range(-1.45, -2.35),
            CreatureKind::Leviathan => rng.range(-2.15, -3.05),
        };
        let wander_seed = rng.next_f32();
        let color_variant = rng.next_f32();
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
            swim_phase: wander_seed * core::f32::consts::TAU,
            age: 0.0,
            emerge,
            pulse: 0.0,
            mood_timer: 0.0,
            wander_seed,
            preferred_depth,
            floater_affinity: 0.30,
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
}
