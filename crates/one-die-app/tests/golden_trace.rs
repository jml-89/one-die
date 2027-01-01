//! Golden end-to-end trace: a characterization falsifier for behavior-preserving refactors.
//!
//! Drives the headless [`App`] exactly as the browser host does (scripted inputs -> fixed-step
//! sim -> audio plan + camera + render-frame extraction) and hashes every observable output:
//! sim events and snapshots, planned audio commands, and extracted render frames.
//!
//! The simulation is deterministic on a given machine and toolchain, but its floats are not
//! bit-identical across platforms (`sin`/`cos` come from the host libm), so the trace is not a
//! hard-coded constant. Instead:
//!
//! - this test always asserts that two runs in one process agree (determinism), and prints
//!   `GOLDEN_TRACE=<sim>:<audio>:<frames>`;
//! - when `ONE_DIE_GOLDEN_TRACE` is set it additionally asserts the trace equals that value.
//!
//! `make golden BASE=<git-ref>` (`scripts/golden.sh`) records the trace of `BASE` on this
//! machine and then requires the working tree to reproduce it. A pure refactor must pass;
//! a change that is meant to alter behavior will, and should, fail it.

use std::fmt::Debug;

use glam::Vec2;
use one_die_app::{App, HostInput};

/// Environment variable carrying the expected trace recorded from a baseline commit.
const EXPECTED_ENV: &str = "ONE_DIE_GOLDEN_TRACE";

const FRAMES: u32 = 60 * 45;
const FRAME_DT: f64 = 1.0 / 60.0;
const ASPECT: f32 = 16.0 / 9.0;

/// FNV-1a over the `Debug` rendering, which prints floats round-trip exactly.
#[derive(Clone, Copy)]
struct Fnv(u64);

impl Fnv {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn feed(&mut self, value: &impl Debug) {
        for byte in format!("{value:?}").bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// Scripted inputs keyed by frame index (taps are in NDC, as the browser host supplies them).
const fn scripted_input(frame: u32) -> Option<HostInput> {
    match frame {
        10 | 700 | 1500 | 2100 => Some(HostInput::KeyboardRoll),
        240 => Some(HostInput::PointerTap {
            ndc: Vec2::new(0.0, 0.0),
        }),
        420 => Some(HostInput::PointerTap {
            ndc: Vec2::new(0.55, -0.35),
        }),
        430 => Some(HostInput::PointerTap {
            ndc: Vec2::new(-0.6, 0.2),
        }),
        1000 => Some(HostInput::PointerTap {
            ndc: Vec2::new(0.02, 0.05),
        }),
        1800 => Some(HostInput::PointerTap {
            ndc: Vec2::new(-0.3, -0.7),
        }),
        _ => None,
    }
}

/// Runs the scripted session and returns its `sim:audio:frames` trace.
fn run_session() -> String {
    let mut app = App::with_seeds(0x00D1_E5EE_D001, 0x0000_90D0_5EED);
    let (mut h_sim, mut h_audio, mut h_frames) = (Fnv::new(), Fnv::new(), Fnv::new());

    for frame in 0..FRAMES {
        if let Some(input) = scripted_input(frame) {
            app.push_input(input);
        }
        let out = app.frame(FRAME_DT, ASPECT);
        h_sim.feed(&out.events);
        h_sim.feed(app.snapshot());
        h_audio.feed(&out.audio);
        h_frames.feed(&out.render);
    }

    format!("{:016x}:{:016x}:{:016x}", h_sim.0, h_audio.0, h_frames.0)
}

#[test]
fn scripted_session_is_deterministic_and_matches_recorded_baseline() {
    let trace = run_session();
    println!("GOLDEN_TRACE={trace}");

    assert_eq!(
        trace,
        run_session(),
        "two identical scripted sessions diverged: the pipeline is not deterministic"
    );

    if let Ok(expected) = std::env::var(EXPECTED_ENV) {
        assert_eq!(
            trace, expected,
            "sim:audio:frames trace differs from the recorded baseline: observable behavior changed"
        );
    }
}
