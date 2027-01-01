//! Headless application loop for `one-die`: the pure composition of sim, view, scene, and sound.
//!
//! [`App`] is everything the browser host does each frame except touching the browser:
//! queued [`HostInput`]s are translated into commands, the simulation advances on its fixed
//! clock, and the frame's [`RenderFrame`] and [`AudioCommand`]s come back as plain data. Hosts
//! only supply inputs, a frame delta, and an aspect ratio, and hand the output to their
//! rendering and audio backends, which keeps the whole pipeline natively testable.

use std::collections::VecDeque;

use glam::Vec2;
use one_die_scene::{RenderFrame, SceneExtractor};
use one_die_sim::{FixedStepDriver, RenderAlpha, SimCommand, SimEvent, SimSnapshot, Simulation};
use one_die_sound::{AudioCommand, AudioPlanner};
use one_die_view::DieCamera;

/// Normalized host input, queued as it arrives and drained deterministically on the next frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HostInput {
    /// A pointer tap in normalized device coordinates `[-1, 1]^2` (`+Y` up).
    PointerTap { ndc: Vec2 },
    /// A keyboard roll request.
    KeyboardRoll,
}

/// Everything one display frame produced, ready for rendering and audio backends.
#[derive(Clone, Debug)]
pub struct FrameOutput {
    /// Interpolated backend-agnostic scene description.
    pub render: RenderFrame,
    /// Audio synthesis commands to schedule relative to "now".
    pub audio: Vec<AudioCommand>,
    /// Domain events emitted by the simulation ticks executed this frame.
    pub events: Vec<SimEvent>,
}

/// The pure application: simulation, fixed-step driver, camera, and audio planner.
#[derive(Debug)]
pub struct App {
    sim: Simulation,
    step_driver: FixedStepDriver,
    camera: DieCamera,
    scene: SceneExtractor,
    audio_planner: AudioPlanner,
    input_queue: VecDeque<HostInput>,
    last_alpha: RenderAlpha,
    presentation_time_sec: f64,
}

impl App {
    /// Creates the application from a single host-provided seed.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self::from_simulation(Simulation::with_seed(seed))
    }

    /// Creates the application from explicit die and pond seeds.
    #[must_use]
    pub fn with_seeds(die_seed: u64, pond_seed: u64) -> Self {
        Self::from_simulation(Simulation::with_seeds(die_seed, pond_seed))
    }

    fn from_simulation(sim: Simulation) -> Self {
        let camera = DieCamera::new(sim.curr_snapshot().die.position);
        Self {
            sim,
            step_driver: FixedStepDriver::default(),
            camera,
            scene: SceneExtractor::new(),
            audio_planner: AudioPlanner::new(),
            input_queue: VecDeque::new(),
            last_alpha: RenderAlpha::ONE,
            presentation_time_sec: 0.0,
        }
    }

    /// Queues a host input to be applied at the start of the next [`App::frame`].
    pub fn push_input(&mut self, input: HostInput) {
        self.input_queue.push_back(input);
    }

    /// Latest simulation snapshot (the state the most recent frame interpolated towards).
    #[must_use]
    pub const fn snapshot(&self) -> &SimSnapshot {
        self.sim.curr_snapshot()
    }

    /// Advances one display frame: applies queued inputs, steps the simulation by the host's
    /// raw frame delta, and extracts the frame's render and audio output for `aspect`.
    pub fn frame(&mut self, raw_dt_sec: f64, aspect: f32) -> FrameOutput {
        // Translate queued inputs into world-space domain commands before stepping the sim.
        self.drain_inputs_into_sim(aspect);

        // Advance simulation on the deterministic multi-rate fixed clock (120 / 60 / 15 Hz).
        let step = self.sim.step_realtime(&mut self.step_driver, raw_dt_sec);
        self.last_alpha = step.alpha;
        self.presentation_time_sec += step.clamped_dt_sec;

        // Plan audio from this frame's domain events and the simulated time they span.
        let audio = self
            .audio_planner
            .plan_events(&step.events, step.clamped_dt_sec);

        // Update cinema camera using the sanitized host frame delta.
        self.camera.update(
            &self.sim.curr_snapshot().die,
            Some(&self.sim.curr_snapshot().pond),
            step.clamped_dt_sec,
        );

        // Extract an interpolated backend-agnostic RenderFrame.
        let render = self.scene.extract(
            self.sim.prev_snapshot(),
            self.sim.curr_snapshot(),
            step.alpha,
            &self.camera,
            aspect,
            self.presentation_time_sec,
        );

        FrameOutput {
            render,
            audio,
            events: step.events,
        }
    }

    fn drain_inputs_into_sim(&mut self, aspect: f32) {
        if self.input_queue.is_empty() {
            return;
        }
        let die_pose = SceneExtractor::interpolated_die_pose(
            self.sim.prev_snapshot(),
            self.sim.curr_snapshot(),
            self.last_alpha,
        );
        while let Some(input) = self.input_queue.pop_front() {
            let cmd = match input {
                HostInput::PointerTap { ndc } => {
                    self.camera
                        .tap_to_command(ndc, aspect, die_pose.position, die_pose.orientation)
                }
                HostInput::KeyboardRoll => SimCommand::Roll {
                    tap_world_dir: None,
                },
            };
            self.sim.enqueue(cmd);
        }
    }
}
