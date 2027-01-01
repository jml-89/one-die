//! Golden end-to-end trace: a characterization falsifier for behavior-preserving refactors.
//!
//! Drives the headless [`App`] exactly as the browser host does (scripted inputs -> fixed-step
//! sim -> audio plan + camera + render-frame extraction) and hashes every observable output.
//!
//! - A pure refactor (moving code between modules or crates) must leave every hash untouched.
//! - An intentional behavior change must re-bless the constants in the same commit: run
//!   `cargo test -p one-die-app --test golden_trace -- --nocapture` and copy the
//!   printed values, so the diff records that observable behavior moved on purpose.

use std::fmt::Debug;

use glam::Vec2;
use one_die_app::{App, HostInput};

const GOLDEN_SIM: u64 = 0xd7c2_619d_c328_e96c;
const GOLDEN_AUDIO: u64 = 0x9ea3_82a0_1cbc_385f;
const GOLDEN_FRAMES: u64 = 0xa3d4_2990_a242_5a6f;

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

#[test]
fn scripted_session_matches_golden_hashes() {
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

    println!("const GOLDEN_SIM: u64 = {:#018x};", h_sim.0);
    println!("const GOLDEN_AUDIO: u64 = {:#018x};", h_audio.0);
    println!("const GOLDEN_FRAMES: u64 = {:#018x};", h_frames.0);
    assert_eq!(h_sim.0, GOLDEN_SIM, "simulation events/snapshots diverged");
    assert_eq!(h_audio.0, GOLDEN_AUDIO, "planned audio commands diverged");
    assert_eq!(
        h_frames.0, GOLDEN_FRAMES,
        "extracted render frames diverged"
    );
}
