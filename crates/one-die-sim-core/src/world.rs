//! The world value and the one pure step that advances it.
//!
//! A tick runs four phases, each a function from a world to the next world and what that
//! phase emitted:
//!
//! 1. apply the commands that arrived since the last tick, in arrival order;
//! 2. advance the water-skin and the die resting on it (`120 Hz`, fixed `360 Hz` substeps);
//! 3. publish what the die's step produced and carry it across the portal to the pond;
//! 4. run the pond passes due on this tick (`15 Hz` behavior, `60 Hz` kinematics).

use alloc::vec::Vec;

use glam::{Vec2, Vec3};
use one_die_die::{
    Current, DiePhysics, DieStepOutcome, Footing, WaterSkinEnv, WaveStrike, DIE_FOOTPRINT_RADIUS,
};
use one_die_kernel::time::{SimTick, PHYSICS_DT};
use one_die_pond::{Floater, PassingWave, PondState, RiteCall};
use one_die_surface::{Footprint, Splash, WaterSkin};
use one_die_terrain::{attractor_flow, depth_norm};

use crate::language::{SimCommand, SimEvent, SimSnapshot};
use crate::portal::Portal;
use crate::waters::{surface_height, surface_normal};

/// Momentary jolt a tap on the water-skin sends through the die resting on it.
const TAP_JOLT: f32 = 0.06;

/// The whole simulated domain at one discrete tick, as a plain value.
#[derive(Clone, Debug, PartialEq)]
pub struct World {
    /// The tick this world stands at; [`World::step`] advances it by one.
    pub tick: SimTick,
    pub die: DiePhysics,
    pub surface: WaterSkin,
    pub portal: Portal,
    pub pond: PondState,
}

impl World {
    /// Creates the world at tick zero from explicit die & pond seeds.
    #[must_use]
    pub fn with_seeds(die_seed: u64, pond_seed: u64) -> Self {
        Self {
            tick: SimTick(0),
            die: DiePhysics::with_seed(die_seed),
            surface: WaterSkin::new(),
            portal: Portal::default(),
            pond: PondState::with_seed(pond_seed),
        }
    }

    /// Creates the world at tick zero from a single 64-bit master seed.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        let pond_seed = seed.rotate_left(29) ^ 0x51A7_9E37_4B2C_1D0F;
        Self::with_seeds(seed, pond_seed)
    }

    /// Advances the world by exactly one `120 Hz` base tick.
    ///
    /// `commands` are the inbound commands that arrived since the previous tick, in arrival
    /// order. Returns the next world and every [`SimEvent`] the tick emitted, in order.
    #[must_use]
    pub fn step(self, commands: &[SimCommand]) -> (Self, Vec<SimEvent>) {
        // Advance the tick first so every timestamp inside this step shares one value.
        let world = Self {
            tick: self.tick.next(),
            ..self
        };
        let (world, mut events) = apply_commands(world, commands);
        let (world, die_out) = step_die_on_skin(world);
        let (world, relayed) = relay_die_outcome(world, die_out);
        events.extend(relayed);
        let (world, stirred) = step_pond_passes(world);
        events.extend(stirred);
        (world, events)
    }

    /// Captures the published, immutable view of the world.
    #[must_use]
    pub fn snapshot(&self) -> SimSnapshot {
        let die_pos = self.die.position;
        SimSnapshot {
            tick: self.tick,
            sim_time_sec: self.tick.elapsed_sec_f64(),
            die: self.die.snapshot(),
            surface: self.surface.snapshot(),
            portal: self.portal.snapshot(),
            pond: self.pond.snapshot(Vec2::new(die_pos.x, die_pos.z)),
        }
    }

    /// The die as the pond sees it: something resting on, or tumbling over, its water-skin.
    #[must_use]
    pub fn floater(&self) -> Floater {
        Floater {
            position: self.die.position,
            resting: self.die.is_resting,
            speed: self.die.speed(),
        }
    }
}

/// The living water-skin over the pond bed at one instant, as the footing the die asks for.
///
/// The die declares [`Footing`] without knowing what fills it; this is where the skin's swell
/// and the terrain's depth and basin flow are fitted to that shape.
#[derive(Clone, Copy)]
struct SkinBeneathDie {
    sim_time_sec: f32,
    calmness: f32,
}

impl Footing for SkinBeneathDie {
    fn height(&self, xz: Vec2) -> f32 {
        surface_height(xz, self.sim_time_sec, self.calmness)
    }

    fn normal(&self, xz: Vec2) -> Vec3 {
        surface_normal(xz, self.sim_time_sec, self.calmness)
    }

    fn softness(&self, xz: Vec2) -> f32 {
        depth_norm(xz)
    }

    fn current(&self, xz: Vec2) -> Current {
        let flow = attractor_flow(xz, self.sim_time_sec);
        Current {
            flow_xz: flow.flow_xz,
            whirl_center: flow.basin.center,
            whirl_spin: flow.basin.spin,
            rim_push: flow.rim_push,
            in_eye: flow.in_eye,
        }
    }
}

/// Translates a mark the die reports into the water-skin's own vocabulary.
const fn splash_on_skin(splash: one_die_die::Splash) -> Splash {
    Splash {
        pos_xz: splash.pos_xz,
        strength: splash.strength,
        seed: splash.seed,
    }
}

/// Phase 1: applies every command, in arrival order.
fn apply_commands(world: World, commands: &[SimCommand]) -> (World, Vec<SimEvent>) {
    let sim_time_sec = world.tick.elapsed_sec_f64();
    let World {
        tick,
        mut die,
        mut surface,
        portal,
        mut pond,
    } = world;
    let mut events = Vec::new();
    for &command in commands {
        pond = pond.on_tap(sim_time_sec);
        match command {
            SimCommand::Roll { tap_world_dir } => {
                let (rolled, launch) = die.roll(tap_world_dir);
                die = rolled;
                surface = surface.splash(splash_on_skin(launch.splash));
                events.push(SimEvent::Toss(launch.feedback));
            }
            SimCommand::TapDie {
                world_point,
                world_normal,
            } => {
                let (tapped, launch) = die.tap_die(world_point, world_normal);
                die = tapped;
                surface = surface.splash(splash_on_skin(launch.splash));
                events.push(SimEvent::Toss(launch.feedback));
            }
            SimCommand::TapWaterSkin { world_xz } => {
                surface = surface.tap(world_xz);
                die = die.with_impact_jolt(TAP_JOLT);
                events.push(SimEvent::WaterSkinTap {
                    depth_norm: depth_norm(world_xz),
                });
            }
        }
    }
    (
        World {
            tick,
            die,
            surface,
            portal,
            pond,
        },
        events,
    )
}

/// Phase 2: advances the water-skin and the die resting on it by one physics tick.
fn step_die_on_skin(world: World) -> (World, DieStepOutcome) {
    let World {
        tick,
        die,
        surface,
        portal,
        pond,
    } = world;
    let pond = pond.step_under_nudge_spring(PHYSICS_DT);
    let die_xz = Vec2::new(die.position.x, die.position.z);
    let footing = SkinBeneathDie {
        sim_time_sec: tick.elapsed_sec_f32(),
        calmness: pond.calmness(),
    };
    let env = WaterSkinEnv {
        calmness: pond.calmness(),
        portal_drift_xz: pond.floater_drift(die_xz),
        under_nudge_lift: pond.under_nudge_lift(),
        under_nudge_tilt: pond.under_nudge_tilt(),
    };
    let (surface, arrivals) = surface.step(
        PHYSICS_DT,
        Footprint {
            center_xz: die_xz,
            radius: DIE_FOOTPRINT_RADIUS,
        },
    );
    let strikes: Vec<WaveStrike> = arrivals
        .into_iter()
        .map(|arrival| WaveStrike {
            origin_xz: arrival.origin_xz,
            strength: arrival.strength,
        })
        .collect();
    let (die, die_out) = die.step_fixed(PHYSICS_DT, env, &footing, &strikes);
    let surface = die_out
        .splashes
        .iter()
        .fold(surface, |skin, &splash| skin.splash(splash_on_skin(splash)));
    (
        World {
            tick,
            die,
            surface,
            portal,
            pond,
        },
        die_out,
    )
}

/// Phase 3: publishes what the die's step produced and carries it across the portal to the pond.
fn relay_die_outcome(world: World, die_out: DieStepOutcome) -> (World, Vec<SimEvent>) {
    let sim_time_sec = world.tick.elapsed_sec_f32();
    let World {
        tick,
        mut die,
        surface,
        mut portal,
        mut pond,
    } = world;
    let mut events: Vec<SimEvent> = die_out
        .wave_tosses
        .into_iter()
        .map(SimEvent::Toss)
        .collect();
    for impact in die_out.impacts {
        events.push(SimEvent::Impact(impact));
        let (shaken, stirred) = pond.on_surface_impact(impact.position, impact.intensity);
        pond = shaken;
        events.extend(stirred.into_iter().map(SimEvent::Pond));
    }
    if let Some(settled) = die_out.settled {
        events.push(SimEvent::Settled(settled));
        let (remembering, transmission) = portal.transmit(settled.face);
        portal = remembering;
        if let Some(sent) = transmission {
            if let Some(axis) = sent.resonance {
                events.push(SimEvent::Resonance(axis));
            }
            let call = RiteCall {
                rite: sent.rite,
                resonant: sent.resonance.is_some(),
                at: settled.position,
                yaw: settled.yaw,
                heading: settled.travel_dir,
            };
            let (answered, stirred) = pond.perform_rite(call, sim_time_sec);
            pond = answered;
            die = die.with_impact_jolt(sent.pushback_jolt);
            events.extend(stirred.into_iter().map(SimEvent::Pond));
        }
    }
    (
        World {
            tick,
            die,
            surface,
            portal,
            pond,
        },
        events,
    )
}

/// Phase 4: runs the pond passes due on this tick, showing the pond the tap waves overhead.
fn step_pond_passes(world: World) -> (World, Vec<SimEvent>) {
    let floater = world.floater();
    let passing_waves: Vec<PassingWave> = world
        .surface
        .wave_fronts()
        .iter()
        .map(|front| PassingWave {
            origin_xz: front.origin_xz,
            age: front.age,
            speed: front.speed,
        })
        .collect();
    let (pond, stirred) = world.pond.step_passes(world.tick, floater, &passing_waves);
    (
        World {
            tick: world.tick,
            die: world.die,
            surface: world.surface,
            portal: world.portal,
            pond,
        },
        stirred.into_iter().map(SimEvent::Pond).collect(),
    )
}
