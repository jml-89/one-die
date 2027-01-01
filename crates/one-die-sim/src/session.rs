//! Simulation aggregate coordinator: commands in, domain events + double-buffered snapshots out.
//!
//! [`Simulation`] owns [`DiePhysics`], [`WorldState`], and [`SimClock`], providing:
//! - Deterministic single-tick & multi-tick stepping (`step_tick`, `advance_ticks`, `advance_seconds`)
//!   for zero-overhead mock-clock time zooming in headless tests.
//! - Real-time fixed-timestep integration via [`Simulation::step_realtime`] + [`FixedStepDriver`].
//! - Immutable double-buffered [`SimSnapshot`]s (`prev_snapshot`, `curr_snapshot`) for clean
//!   presentation interpolation across the Sim <-> Presentation ACL.

use std::collections::VecDeque;

use glam::{Quat, Vec2, Vec3};

use crate::die::{
    DiePhysics, ImpactEvent, InkRipple, SettleEvent, TableWave, TossFeedback, WaterSkinEnv,
    MAX_RIPPLES, MAX_TABLE_WAVES,
};
use crate::pond_field::{depth_norm, BiomeKind, SpiralBasin};
use crate::time::{FixedStepDriver, RenderAlpha, SimClock, SimTick, KINEMATICS_DT, PHYSICS_DT};
use crate::world::{
    CreatureKind, CreatureMood, DeepDrifter, EnvProp, FloraKind, FoodPellet, PondBubble,
    PondCreature, PondHabitat, PondRipple, SunkenRelic, WaterMote, WorldEvent, WorldState,
    MAX_BUBBLES, MAX_MOTES, MAX_PELLETS, MAX_POND_RIPPLES,
};

/// World-space domain commands accepted by [`Simulation`].
///
/// Screen coordinates, aspect ratios, and DOM events are translated out before crossing this boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimCommand {
    /// Launch a standard 3D roll with an optional world-space horizontal nudge.
    Roll { tap_world_dir: Option<Vec2> },
    /// Apply a hit-point torque impulse directly to the 3D die in world space.
    TapDie {
        world_point: Vec3,
        world_normal: Vec3,
    },
    /// Spawn an expanding water-skin wave from `world_xz` that rolls the die upon arrival.
    TapTable { world_xz: Vec2 },
}

/// Domain events emitted during simulation ticks (consumed by presentation & audio planners).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimEvent {
    /// Die was launched by a direct tap, keyboard roll, or arriving surface wave.
    Toss(TossFeedback),
    /// User tapped the water-skin at a location with normalized pond depth `depth_norm`.
    TableTap { depth_norm: f32 },
    /// Die struck the living water-skin.
    Impact(ImpactEvent),
    /// Die came cleanly to rest on a face.
    Settled(SettleEvent),
    /// Ecosystem or portal event emitted beneath the water-skin.
    World(WorldEvent),
}

/// Immutable die state captured at a discrete [`SimTick`].
#[derive(Clone, Debug)]
pub struct DieSnapshot {
    pub position: Vec3,
    pub velocity: Vec3,
    pub orientation: Quat,
    pub is_resting: bool,
    pub roll_count: u64,
    pub impact_jolt: f32,
    pub settle_pulse: f32,
    pub ripples: [InkRipple; MAX_RIPPLES],
    pub table_waves: [TableWave; MAX_TABLE_WAVES],
}

impl DieSnapshot {
    const fn capture(die: &DiePhysics) -> Self {
        Self {
            position: die.position,
            velocity: die.velocity,
            orientation: die.orientation,
            is_resting: die.is_resting,
            roll_count: die.roll_count,
            impact_jolt: die.impact_jolt,
            settle_pulse: die.settle_pulse,
            ripples: die.ripples,
            table_waves: die.table_waves,
        }
    }
}

/// Immutable creature state captured at a discrete [`SimTick`].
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

/// Immutable habitat state captured at a discrete [`SimTick`].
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

/// Immutable pond world state captured at a discrete [`SimTick`].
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

impl WorldSnapshot {
    fn capture(world: &WorldState, die_xz: Vec2) -> Self {
        Self {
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

/// Complete immutable snapshot of the simulation at a discrete [`SimTick`].
#[derive(Clone, Debug)]
pub struct SimSnapshot {
    pub tick: SimTick,
    pub sim_time_sec: f64,
    pub die: DieSnapshot,
    pub world: WorldSnapshot,
}

impl SimSnapshot {
    fn capture(tick: SimTick, die: &DiePhysics, world: &WorldState) -> Self {
        let die_xz = Vec2::new(die.position.x, die.position.z);
        Self {
            tick,
            sim_time_sec: tick.elapsed_sec_f64(),
            die: DieSnapshot::capture(die),
            world: WorldSnapshot::capture(world, die_xz),
        }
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
    world: WorldState,
    pending_commands: VecDeque<SimCommand>,
    prev_snapshot: SimSnapshot,
    curr_snapshot: SimSnapshot,
    latest_waves: [(Vec2, f32, bool); MAX_TABLE_WAVES],
}

impl Simulation {
    /// Creates a new deterministic simulation from explicit die & pond seeds.
    #[must_use]
    pub fn with_seeds(die_seed: u64, world_seed: u64) -> Self {
        let clock = SimClock::new();
        let die = DiePhysics::with_seed(die_seed);
        let world = WorldState::with_seed(world_seed);
        let initial = SimSnapshot::capture(clock.tick(), &die, &world);
        Self {
            clock,
            die,
            world,
            pending_commands: VecDeque::new(),
            prev_snapshot: initial.clone(),
            curr_snapshot: initial,
            latest_waves: [(Vec2::ZERO, -1.0, false); MAX_TABLE_WAVES],
        }
    }

    /// Creates a new deterministic simulation from a single 64-bit master seed.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        let world_seed = seed.rotate_left(29) ^ 0x51A7_9E37_4B2C_1D0F;
        Self::with_seeds(seed, world_seed)
    }

    /// Enqueues a world-space command to be applied deterministically on the next simulation tick.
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

    /// Read-only access to the underlying rigid-body die state.
    #[must_use]
    pub const fn die(&self) -> &DiePhysics {
        &self.die
    }

    /// Read-only access to the underlying pond ecosystem state.
    #[must_use]
    pub const fn world(&self) -> &WorldState {
        &self.world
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
        let tick = self.clock.advance_tick();
        let sim_time_f64 = tick.elapsed_sec_f64();
        let sim_time_f32 = tick.elapsed_sec_f32();

        // 1. Drain queued inbound domain commands deterministically at the start of the tick.
        while let Some(cmd) = self.pending_commands.pop_front() {
            self.world.on_user_tap(sim_time_f64);
            match cmd {
                SimCommand::Roll { tap_world_dir } => {
                    let fb = self.die.roll(tap_world_dir);
                    events.push(SimEvent::Toss(fb));
                }
                SimCommand::TapDie {
                    world_point,
                    world_normal,
                } => {
                    let fb = self.die.tap_die(world_point, world_normal);
                    events.push(SimEvent::Toss(fb));
                }
                SimCommand::TapTable { world_xz } => {
                    self.die.tap_table(world_xz);
                    events.push(SimEvent::TableTap {
                        depth_norm: depth_norm(world_xz),
                    });
                }
            }
        }

        // 2. 120 Hz under-surface nudge spring + rigid-body die physics (fixed 3 substeps = 360 Hz).
        self.world.step_under_nudge_spring(PHYSICS_DT);
        let die_xz = Vec2::new(self.die.position.x, self.die.position.z);
        let env = WaterSkinEnv {
            sim_time_sec: sim_time_f32,
            calmness: self.world.calmness,
            portal_drift_xz: self.world.portal_die_drift(die_xz),
            under_nudge_lift: self.world.under_nudge_lift(),
            under_nudge_tilt: self.world.under_nudge_tilt(),
        };
        let die_out = self.die.step_fixed(PHYSICS_DT, env);
        self.latest_waves = die_out.active_waves;

        for toss in die_out.wave_tosses {
            events.push(SimEvent::Toss(toss));
        }
        for impact in die_out.impacts {
            events.push(SimEvent::Impact(impact));
            for wev in self.world.on_die_impact(impact.position, impact.intensity) {
                events.push(SimEvent::World(wev));
            }
        }
        if let Some(settled) = die_out.settled {
            events.push(SimEvent::Settled(settled));
            let w_evs = self.world.on_die_settled(
                settled.face,
                settled.position,
                settled.yaw,
                settled.travel_dir,
                sim_time_f32,
            );
            if settled.face == 6 {
                self.die.add_impact_jolt(0.55);
            } else {
                self.die.add_impact_jolt(0.22);
            }
            for wev in w_evs {
                events.push(SimEvent::World(wev));
            }
        }

        // 3. 15 Hz AI behavior & ecology pass (or immediate refresh when a discrete event hit).
        if tick.runs_behavior() || self.world.take_behavior_dirty() {
            self.world.step_behavior(
                self.die.position,
                self.die.is_resting,
                self.die.velocity.length(),
                sim_time_f32,
            );
        }

        // 4. 60 Hz continuous pond kinematics & timers pass.
        if tick.runs_kinematics() {
            let w_evs = self.world.step_kinematics(
                KINEMATICS_DT,
                self.die.position,
                self.die.is_resting,
                sim_time_f32,
                &self.latest_waves,
            );
            for wev in w_evs {
                events.push(SimEvent::World(wev));
            }
        }

        self.curr_snapshot = SimSnapshot::capture(tick, &self.die, &self.world);
        events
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
        let plan = driver.consume_frame(raw_dt_sec);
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
    use crate::die::DIE_HALF_SIZE;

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
        assert!(sim.die().is_resting);
        assert!(sim.die().position.is_finite());
        assert!(sim.die().position.y >= DIE_HALF_SIZE - 0.06);
        assert!(events.iter().any(|e| matches!(e, SimEvent::Settled(_))));
        assert!(sim.world().creatures.iter().all(|c| c.pos.is_finite()));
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
        assert_eq!(s30.world.total_creations, s60.world.total_creations);
        assert_eq!(s60.world.total_creations, s144.world.total_creations);
        assert_eq!(s30.world.calmness, s144.world.calmness);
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
                    sim.die().position.y >= DIE_HALF_SIZE - 0.06,
                    "die tunneled on roll {i}: y={}",
                    sim.die().position.y
                );
                assert!(sim.die().position.is_finite());
                if evs.iter().any(|e| matches!(e, SimEvent::Settled(_))) {
                    settled_this_roll = true;
                    break;
                }
            }
            assert!(
                settled_this_roll && sim.die().is_resting,
                "roll {i} failed to settle"
            );
        }

        assert_eq!(sim.world().total_creations, 20);
        assert!(sim.world().creatures.len() > 3);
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
                settled && sim.die().is_resting,
                "roll {i} failed to settle at 20fps"
            );
        }
        assert_eq!(sim.world().total_creations, 6);
    }
}
