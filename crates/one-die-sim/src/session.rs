//! The stateful shell around the pure simulation core.
//!
//! [`Simulation`] is the one place in the domain that keeps something between calls: the
//! current [`World`], the queue of commands waiting for the next tick, and the two most recent
//! [`SimSnapshot`]s for presentation to interpolate between. It decides nothing. Every tick it
//! hands the world and the queued commands to [`World::step`] and stores what comes back.

use one_die_kernel::time::SimClock;
use one_die_sim_core::{
    FixedStepDriver, RenderAlpha, SimCommand, SimEvent, SimSnapshot, SimTick, World,
};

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

/// Holder of the simulated world: queues commands, steps the pure core, buffers snapshots.
#[derive(Debug)]
pub struct Simulation {
    world: World,
    pending_commands: Vec<SimCommand>,
    prev_snapshot: SimSnapshot,
    curr_snapshot: SimSnapshot,
}

impl Simulation {
    /// Creates a new deterministic simulation from explicit die & pond seeds.
    #[must_use]
    pub fn with_seeds(die_seed: u64, pond_seed: u64) -> Self {
        Self::from_world(World::with_seeds(die_seed, pond_seed))
    }

    /// Creates a new deterministic simulation from a single 64-bit master seed.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        Self::from_world(World::with_seed(seed))
    }

    /// Starts a simulation from any world value.
    #[must_use]
    pub fn from_world(world: World) -> Self {
        let initial = world.snapshot();
        Self {
            world,
            pending_commands: Vec::new(),
            prev_snapshot: initial.clone(),
            curr_snapshot: initial,
        }
    }

    /// Enqueues a pond-space command to be applied deterministically on the next simulation tick.
    pub fn enqueue(&mut self, command: SimCommand) {
        self.pending_commands.push(command);
    }

    /// Current discrete physics tick index (`120 Hz`).
    #[must_use]
    pub const fn tick(&self) -> SimTick {
        self.world.tick
    }

    /// Exact elapsed simulation seconds as `f64`.
    #[must_use]
    pub const fn sim_time_sec(&self) -> f64 {
        self.world.tick.elapsed_sec_f64()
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
        let commands = core::mem::take(&mut self.pending_commands);
        // The core consumes the world it steps. This shell only holds a borrow of its own
        // field, so it hands the core a copy; the previous snapshot is moved, not cloned.
        let (world, events) = self.world.clone().step(&commands);
        let snapshot = world.snapshot();
        self.world = world;
        self.prev_snapshot = core::mem::replace(&mut self.curr_snapshot, snapshot);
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
