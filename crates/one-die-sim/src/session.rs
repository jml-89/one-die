//! Simulation aggregate coordinator: commands in, domain events + double-buffered snapshots out.
//!
//! [`Simulation`] owns [`DiePhysics`], [`PondState`], and [`SimClock`], providing:
//! - Deterministic single-tick & multi-tick stepping (`step_tick`, `advance_ticks`, `advance_seconds`)
//!   for zero-overhead mock-clock time zooming in headless tests.
//! - Real-time fixed-timestep integration via [`Simulation::step_realtime`] + [`FixedStepDriver`].
//! - Immutable double-buffered [`SimSnapshot`]s (`prev_snapshot`, `curr_snapshot`) for clean
//!   presentation interpolation across the Sim <-> Presentation ACL.

use std::collections::VecDeque;

use glam::{Vec2, Vec3};

use one_die_die::{
    DiePhysics, DieSnapshot, DieStepOutcome, ImpactEvent, SettleEvent, TossFeedback, WaterSkinEnv,
    WaveStrike, DIE_FOOTPRINT_RADIUS,
};
use one_die_kernel::time::{
    FixedStepDriver, RenderAlpha, SimClock, SimTick, KINEMATICS_DT, PHYSICS_DT,
};
use one_die_pond::{Floater, PassingWave, PondEvent, PondSnapshot, PondState, RiteCall};
use one_die_surface::{Footprint, Splash, WaterSkin, WaterSkinSnapshot};
use one_die_terrain::depth_norm;

use crate::portal::{Portal, PortalSnapshot, ResonanceAxis};

/// World-space domain commands accepted by [`Simulation`].
///
/// Screen coordinates, aspect ratios, and DOM events are translated out before crossing this boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimCommand {
    /// Launch a standard 3D roll with an optional pond-space horizontal nudge.
    Roll { tap_world_dir: Option<Vec2> },
    /// Apply a hit-point torque impulse directly to the 3D die in pond space.
    TapDie {
        world_point: Vec3,
        world_normal: Vec3,
    },
    /// Spawn an expanding water-skin wave from `world_xz` that rolls the die upon arrival.
    TapWaterSkin { world_xz: Vec2 },
}

/// Domain events emitted during simulation ticks (consumed by presentation & audio planners).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimEvent {
    /// Die was launched by a direct tap, keyboard roll, or arriving surface wave.
    Toss(TossFeedback),
    /// User tapped the water-skin at a location with normalized pond depth `depth_norm`.
    WaterSkinTap { depth_norm: f32 },
    /// Die struck the living water-skin.
    Impact(ImpactEvent),
    /// Die came cleanly to rest on a face.
    Settled(SettleEvent),
    /// The settled face lies opposite the previous one, so its rite resonates across the portal.
    Resonance(ResonanceAxis),
    /// Ecosystem or portal event emitted beneath the water-skin.
    Pond(PondEvent),
}

/// Complete immutable snapshot of the simulation at a discrete [`SimTick`].
#[derive(Clone, Debug)]
pub struct SimSnapshot {
    pub tick: SimTick,
    pub sim_time_sec: f64,
    pub die: DieSnapshot,
    pub surface: WaterSkinSnapshot,
    pub portal: PortalSnapshot,
    pub pond: PondSnapshot,
}

impl SimSnapshot {
    fn capture(
        tick: SimTick,
        die: &DiePhysics,
        surface: &WaterSkin,
        portal: Portal,
        pond: &PondState,
    ) -> Self {
        let die_pos = die.position();
        Self {
            tick,
            sim_time_sec: tick.elapsed_sec_f64(),
            die: die.snapshot(),
            surface: surface.snapshot(),
            portal: portal.snapshot(),
            pond: pond.snapshot(Vec2::new(die_pos.x, die_pos.z)),
        }
    }
}

/// Momentary jolt a tap on the water-skin sends through the die resting on it.
const TAP_JOLT: f32 = 0.06;

/// Translates a mark the die reports into the water-skin's own vocabulary.
const fn splash_on_skin(splash: one_die_die::Splash) -> Splash {
    Splash {
        pos_xz: splash.pos_xz,
        strength: splash.strength,
        seed: splash.seed,
    }
}

/// Output of advancing [`Simulation`] for a single real-time display frame.
#[derive(Clone, Debug)]
pub struct RealtimeStep {
    /// Sanitized host delta accepted by the accumulator.
    pub clamped_dt_sec: f64,
    /// Number of discrete `120 Hz` physics ticks executed this frame.
    pub ticks_run: u32,
    /// Remainder interpolation alpha in `[0.0, 1.0]` between `prev_snapshot` and `curr_snapshot`.
    pub alpha: RenderAlpha,
    /// All domain events emitted across the ticks executed this frame.
    pub events: Vec<SimEvent>,
}

/// Root simulation aggregate coordinating deterministic multi-rate stepping and snapshots.
#[derive(Debug)]
pub struct Simulation {
    clock: SimClock,
    die: DiePhysics,
    surface: WaterSkin,
    portal: Portal,
    pond: PondState,
    pending_commands: VecDeque<SimCommand>,
    prev_snapshot: SimSnapshot,
    curr_snapshot: SimSnapshot,
    /// Scratch buffer for handing the water-skin's wave fronts to the pond.
    passing_waves: Vec<PassingWave>,
}

impl Simulation {
    /// Creates a new deterministic simulation from explicit die & pond seeds.
    #[must_use]
    pub fn with_seeds(die_seed: u64, pond_seed: u64) -> Self {
        let clock = SimClock::new();
        let die = DiePhysics::with_seed(die_seed);
        let pond = PondState::with_seed(pond_seed);
        let surface = WaterSkin::new();
        let portal = Portal::default();
        let initial = SimSnapshot::capture(clock.tick(), &die, &surface, portal, &pond);
        Self {
            clock,
            die,
            surface,
            portal,
            pond,
            pending_commands: VecDeque::new(),
            prev_snapshot: initial.clone(),
            curr_snapshot: initial,
            passing_waves: Vec::new(),
        }
    }

    /// Creates a new deterministic simulation from a single 64-bit master seed.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        let pond_seed = seed.rotate_left(29) ^ 0x51A7_9E37_4B2C_1D0F;
        Self::with_seeds(seed, pond_seed)
    }

    /// Enqueues a pond-space command to be applied deterministically on the next simulation tick.
    pub fn enqueue(&mut self, command: SimCommand) {
        self.pending_commands.push_back(command);
    }

    /// Current discrete physics tick index (`120 Hz`).
    #[must_use]
    pub const fn tick(&self) -> SimTick {
        self.clock.tick()
    }

    /// Exact elapsed simulation seconds as `f64`.
    #[must_use]
    pub const fn sim_time_sec(&self) -> f64 {
        self.clock.elapsed_sec_f64()
    }

    /// Snapshot captured immediately before the most recent simulation tick.
    #[must_use]
    pub const fn prev_snapshot(&self) -> &SimSnapshot {
        &self.prev_snapshot
    }

    /// Snapshot captured immediately after the most recent simulation tick.
    #[must_use]
    pub const fn curr_snapshot(&self) -> &SimSnapshot {
        &self.curr_snapshot
    }

    /// Advances the simulation by exactly one `120 Hz` base tick and returns emitted [`SimEvent`]s.
    pub fn step_tick(&mut self) -> Vec<SimEvent> {
        self.prev_snapshot = self.curr_snapshot.clone();
        let mut events = Vec::new();

        // Advance the canonical tick clock first so all timestamps inside this tick share one value.
        self.clock = self.clock.advanced();
        let tick = self.clock.tick();
        let sim_time_f64 = tick.elapsed_sec_f64();
        let sim_time_f32 = tick.elapsed_sec_f32();

        // 1. Drain queued inbound domain commands deterministically at the start of the tick.
        self.apply_commands(sim_time_f64, &mut events);

        // 2. 120 Hz under-surface nudge spring, water-skin, and rigid-body die physics
        //    (fixed 3 substeps = 360 Hz), then whatever the die's step sends through the portal.
        let die_out = self.step_die_on_skin(sim_time_f32);
        self.relay_die_outcome(die_out, sim_time_f32, &mut events);

        // 3. 15 Hz AI behavior & ecology pass (or immediate refresh when a discrete event hit).
        if tick.runs_behavior() || self.pond.take_behavior_dirty() {
            self.pond.step_behavior(self.floater(), sim_time_f32);
        }

        // 4. 60 Hz continuous pond kinematics & timers pass.
        if tick.runs_kinematics() {
            self.step_pond_kinematics(sim_time_f32, &mut events);
        }

        self.curr_snapshot =
            SimSnapshot::capture(tick, &self.die, &self.surface, self.portal, &self.pond);
        events
    }

    /// Applies every queued command, in arrival order.
    fn apply_commands(&mut self, sim_time_sec: f64, events: &mut Vec<SimEvent>) {
        while let Some(cmd) = self.pending_commands.pop_front() {
            self.pond.on_tap(sim_time_sec);
            match cmd {
                SimCommand::Roll { tap_world_dir } => {
                    let (die, launch) = self.die.clone().roll(tap_world_dir);
                    self.die = die;
                    self.surface = self.surface.clone().splash(splash_on_skin(launch.splash));
                    events.push(SimEvent::Toss(launch.feedback));
                }
                SimCommand::TapDie {
                    world_point,
                    world_normal,
                } => {
                    let (die, launch) = self.die.clone().tap_die(world_point, world_normal);
                    self.die = die;
                    self.surface = self.surface.clone().splash(splash_on_skin(launch.splash));
                    events.push(SimEvent::Toss(launch.feedback));
                }
                SimCommand::TapWaterSkin { world_xz } => {
                    self.surface = self.surface.clone().tap(world_xz);
                    self.die = self.die.clone().with_impact_jolt(TAP_JOLT);
                    events.push(SimEvent::WaterSkinTap {
                        depth_norm: depth_norm(world_xz),
                    });
                }
            }
        }
    }

    /// Advances the water-skin and the die resting on it by one physics tick.
    fn step_die_on_skin(&mut self, sim_time_f32: f32) -> DieStepOutcome {
        self.pond.step_under_nudge_spring(PHYSICS_DT);
        let die_pos = self.die.position();
        let die_xz = Vec2::new(die_pos.x, die_pos.z);
        let env = WaterSkinEnv {
            sim_time_sec: sim_time_f32,
            calmness: self.pond.calmness(),
            portal_drift_xz: self.pond.floater_drift(die_xz),
            under_nudge_lift: self.pond.under_nudge_lift(),
            under_nudge_tilt: self.pond.under_nudge_tilt(),
        };
        let (surface, arrivals) = self.surface.clone().step(
            PHYSICS_DT,
            Footprint {
                center_xz: die_xz,
                radius: DIE_FOOTPRINT_RADIUS,
            },
        );
        self.surface = surface;
        let strikes: Vec<WaveStrike> = arrivals
            .into_iter()
            .map(|arrival| WaveStrike {
                origin_xz: arrival.origin_xz,
                strength: arrival.strength,
            })
            .collect();
        let (die, die_out) = self.die.clone().step_fixed(PHYSICS_DT, env, &strikes);
        self.die = die;
        for &splash in &die_out.splashes {
            self.surface = self.surface.clone().splash(splash_on_skin(splash));
        }
        die_out
    }

    /// Publishes what the die's step produced and carries it across the portal to the pond.
    fn relay_die_outcome(
        &mut self,
        die_out: DieStepOutcome,
        sim_time_f32: f32,
        events: &mut Vec<SimEvent>,
    ) {
        for toss in die_out.wave_tosses {
            events.push(SimEvent::Toss(toss));
        }
        for impact in die_out.impacts {
            events.push(SimEvent::Impact(impact));
            for wev in self
                .pond
                .on_surface_impact(impact.position, impact.intensity)
            {
                events.push(SimEvent::Pond(wev));
            }
        }
        if let Some(settled) = die_out.settled {
            events.push(SimEvent::Settled(settled));
            if let Some(sent) = self.portal.transmit(settled.face) {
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
                let w_evs = self.pond.perform_rite(call, sim_time_f32);
                self.die = self.die.clone().with_impact_jolt(sent.pushback_jolt);
                for wev in w_evs {
                    events.push(SimEvent::Pond(wev));
                }
            }
        }
    }

    /// Runs the pond's `60 Hz` pass, showing it the tap waves travelling overhead.
    fn step_pond_kinematics(&mut self, sim_time_f32: f32, events: &mut Vec<SimEvent>) {
        self.passing_waves.clear();
        self.passing_waves
            .extend(self.surface.wave_fronts().iter().map(|front| PassingWave {
                origin_xz: front.origin_xz,
                age: front.age,
                speed: front.speed,
            }));
        let w_evs = self.pond.step_kinematics(
            KINEMATICS_DT,
            self.floater(),
            sim_time_f32,
            &self.passing_waves,
        );
        for wev in w_evs {
            events.push(SimEvent::Pond(wev));
        }
    }

    /// The die as the pond sees it: something resting on, or tumbling over, its water-skin.
    fn floater(&self) -> Floater {
        Floater {
            position: self.die.position(),
            resting: self.die.is_resting(),
            speed: self.die.speed(),
        }
    }

    /// Mock-clock time zooming: advances `ticks` base ticks deterministically and collects all events.
    pub fn advance_ticks(&mut self, ticks: u64) -> Vec<SimEvent> {
        let mut all_events = Vec::new();
        for _ in 0..ticks {
            all_events.extend(self.step_tick());
        }
        all_events
    }

    /// Mock-clock time zooming: advances `seconds` of simulated time deterministically.
    pub fn advance_seconds(&mut self, seconds: f64) -> Vec<SimEvent> {
        self.advance_ticks(SimClock::ticks_for_seconds(seconds))
    }

    /// Drives the simulation for one host render frame using a [`FixedStepDriver`] accumulator.
    pub fn step_realtime(&mut self, driver: &mut FixedStepDriver, raw_dt_sec: f64) -> RealtimeStep {
        let (next_driver, plan) = driver.consume_frame(raw_dt_sec);
        *driver = next_driver;
        let mut events = Vec::new();
        for _ in 0..plan.ticks_to_run {
            events.extend(self.step_tick());
        }
        RealtimeStep {
            clamped_dt_sec: plan.clamped_dt_sec,
            ticks_run: plan.ticks_to_run,
            alpha: plan.alpha,
            events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use one_die_kernel::DIE_HALF_SIZE;

    #[test]
    fn mock_clock_time_zooming_runs_ten_minutes_deterministically() {
        let mut sim = Simulation::with_seed(4242);
        sim.enqueue(SimCommand::Roll {
            tap_world_dir: Some(Vec2::new(0.8, -0.6)),
        });

        // Fast-forward 10 full simulated minutes (72,000 physics ticks) with zero presentation involved!
        let events = sim.advance_seconds(600.0);

        assert_eq!(sim.tick(), SimTick(72_000));
        assert!((sim.sim_time_sec() - 600.0).abs() < 1e-9);
        assert!(sim.curr_snapshot().die.is_resting);
        assert!(sim.curr_snapshot().die.position.is_finite());
        assert!(sim.curr_snapshot().die.position.y >= DIE_HALF_SIZE - 0.06);
        assert!(events.iter().any(|e| matches!(e, SimEvent::Settled(_))));
        assert!(sim
            .curr_snapshot()
            .pond
            .creatures
            .iter()
            .all(|c| c.pos.is_finite()));
    }

    #[test]
    fn refresh_rate_determinism_matches_at_30hz_60hz_and_144hz() {
        fn run_at_hz(hz: u32) -> SimSnapshot {
            let mut sim = Simulation::with_seed(9001);
            let mut driver = FixedStepDriver::default();
            sim.enqueue(SimCommand::Roll {
                tap_world_dir: Some(Vec2::new(1.0, 0.3)),
            });
            let dt = 1.0 / f64::from(hz);
            // Simulate exactly 3.0 seconds of host frames (exact integer frames at 30, 60, 144 Hz).
            for _ in 0..(hz * 3) {
                let _ = sim.step_realtime(&mut driver, dt);
            }
            sim.curr_snapshot().clone()
        }

        let s30 = run_at_hz(30);
        let s60 = run_at_hz(60);
        let s144 = run_at_hz(144);

        assert_eq!(s30.tick, SimTick(360));
        assert_eq!(s60.tick, SimTick(360));
        assert_eq!(s144.tick, SimTick(360));

        assert_eq!(s30.die.position, s60.die.position);
        assert_eq!(s60.die.position, s144.die.position);
        assert_eq!(s30.die.orientation, s60.die.orientation);
        assert_eq!(s60.die.orientation, s144.die.orientation);
        assert_eq!(s30.pond.total_creations, s60.pond.total_creations);
        assert_eq!(s60.pond.total_creations, s144.pond.total_creations);
        assert_eq!(s30.pond.calmness, s144.pond.calmness);
    }

    #[test]
    fn rolls_enrich_world_and_always_settle_cleanly() {
        let mut sim = Simulation::with_seed(9001);

        for i in 0..20 {
            let dir = Vec2::new(((i as f32) * 1.1).cos(), ((i as f32) * 1.1).sin());
            sim.enqueue(SimCommand::Roll {
                tap_world_dir: Some(dir),
            });

            let mut settled_this_roll = false;
            for _ in 0..1440 {
                let evs = sim.step_tick();
                assert!(
                    sim.curr_snapshot().die.position.y >= DIE_HALF_SIZE - 0.06,
                    "die tunneled on roll {i}: y={}",
                    sim.curr_snapshot().die.position.y
                );
                assert!(sim.curr_snapshot().die.position.is_finite());
                if evs.iter().any(|e| matches!(e, SimEvent::Settled(_))) {
                    settled_this_roll = true;
                    break;
                }
            }
            assert!(
                settled_this_roll && sim.curr_snapshot().die.is_resting,
                "roll {i} failed to settle"
            );
        }

        assert_eq!(sim.curr_snapshot().pond.total_creations, 20);
        assert!(sim.curr_snapshot().pond.creatures.len() > 3);
    }

    #[test]
    fn low_framerate_20fps_recovers_and_settles_cleanly() {
        let mut sim = Simulation::with_seed(4242);
        let mut driver = FixedStepDriver::default();

        for i in 0..6 {
            sim.enqueue(SimCommand::Roll {
                tap_world_dir: None,
            });
            let mut settled = false;
            for _ in 0..200 {
                let step = sim.step_realtime(&mut driver, 0.05);
                if step
                    .events
                    .iter()
                    .any(|e| matches!(e, SimEvent::Settled(_)))
                {
                    settled = true;
                    break;
                }
            }
            assert!(
                settled && sim.curr_snapshot().die.is_resting,
                "roll {i} failed to settle at 20fps"
            );
        }
        assert_eq!(sim.curr_snapshot().pond.total_creations, 6);
    }
}
