//! Golden end-to-end trace: a characterization falsifier for behavior-preserving refactors.
//!
//! Drives the headless [`App`] exactly as the browser host does (scripted inputs -> fixed-step
//! sim -> audio plan + camera + render-frame extraction) and hashes every observable output:
//! sim events and snapshots, planned audio commands, and extracted render frames.
//!
//! The domain crates take their float math from `libm`, but camera, scene and audio planning
//! still use the host math library, whose `sin`/`cos` are not bit-identical across platforms.
//! The trace is therefore deterministic on a given machine and toolchain but is not a
//! hard-coded constant. Instead:
//!
//! - this test always asserts that two runs in one process agree (determinism), and prints
//!   `GOLDEN_TRACE=<sim>:<audio>:<frames>` and `GOLDEN_VALUES=<sim>:<audio>:<frames>`;
//! - when `ONE_DIE_GOLDEN_TRACE` is set it additionally asserts the trace equals that value;
//! - when `ONE_DIE_GOLDEN_VALUES` is set it asserts the values trace equals that value.
//!
//! The *trace* hashes the full `Debug` rendering, so it also changes when a published type,
//! field, or data-carrying variant is merely renamed. The *values* trace hashes the same
//! rendering with those names removed (see [`strip_names`]): it survives a rename and still
//! changes when any published value, its order, or a unit variant does.
//!
//! `make golden BASE=<git-ref>` (`scripts/golden.sh`) records the trace of `BASE` on this
//! machine and then requires the working tree to reproduce it. A pure refactor must pass;
//! a change that is meant to alter behavior will, and should, fail it. A refactor that renames
//! published vocabulary must pass `make golden BASE=<git-ref> MODE=values` instead.

use std::fmt::Debug;

use glam::Vec2;
use one_die_app::{App, HostInput};

/// Environment variable carrying the expected trace recorded from a baseline commit.
const EXPECTED_ENV: &str = "ONE_DIE_GOLDEN_TRACE";
/// Environment variable carrying the expected name-blind values trace of a baseline commit.
const EXPECTED_VALUES_ENV: &str = "ONE_DIE_GOLDEN_VALUES";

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

    fn feed_str(&mut self, text: &str) {
        for byte in text.bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// One observable output channel, hashed both verbatim and with names stripped.
#[derive(Clone, Copy)]
struct Channel {
    exact: Fnv,
    values: Fnv,
}

impl Channel {
    const fn new() -> Self {
        Self {
            exact: Fnv::new(),
            values: Fnv::new(),
        }
    }

    fn feed(&mut self, value: &impl Debug) {
        let text = format!("{value:?}");
        self.exact.feed_str(&text);
        self.values.feed_str(&strip_names(&text));
    }
}

/// Removes every identifier that names a container rather than being a value: struct and
/// tuple-variant names (followed by `{` or `(`) and field names (followed by `:`).
///
/// Numbers, punctuation, and bare identifiers (unit variants, `true`, `None`, `NaN`) are kept,
/// so the result still pins down every published value and the order they appear in.
fn strip_names(debug: &str) -> String {
    let chars: Vec<char> = debug.chars().collect();
    let mut out = String::with_capacity(debug.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let continues_number =
            i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '.');
        if (c.is_ascii_alphabetic() || c == '_') && !continues_number {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let mut next = i;
            while next < chars.len() && chars[next] == ' ' {
                next += 1;
            }
            if !matches!(chars.get(next), Some('{' | '(' | ':')) {
                out.extend(&chars[start..i]);
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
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

/// The `sim:audio:frames` traces of one scripted session.
#[derive(Debug, PartialEq, Eq)]
struct Traces {
    exact: String,
    values: String,
}

/// Runs the scripted session and returns its traces.
fn run_session() -> Traces {
    let mut app = App::with_seeds(0x00D1_E5EE_D001, 0x0000_90D0_5EED);
    let (mut h_sim, mut h_audio, mut h_frames) = (Channel::new(), Channel::new(), Channel::new());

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

    let join = |pick: fn(&Channel) -> u64| {
        format!(
            "{:016x}:{:016x}:{:016x}",
            pick(&h_sim),
            pick(&h_audio),
            pick(&h_frames)
        )
    };
    Traces {
        exact: join(|c| c.exact.0),
        values: join(|c| c.values.0),
    }
}

#[test]
fn strip_names_drops_container_and_field_names_but_keeps_values() {
    assert_eq!(
        strip_names("Toss(Feedback { intensity: 1e-5, kind: Koi, on: true, at: Vec2(1.0, NaN) })"),
        "( { : 1e-5, : Koi, : true, : (1.0, NaN) })"
    );
}

#[test]
fn scripted_session_is_deterministic_and_matches_recorded_baseline() {
    let traces = run_session();
    println!("GOLDEN_TRACE={}", traces.exact);
    println!("GOLDEN_VALUES={}", traces.values);

    assert_eq!(
        traces,
        run_session(),
        "two identical scripted sessions diverged: the pipeline is not deterministic"
    );

    if let Ok(expected) = std::env::var(EXPECTED_ENV) {
        assert_eq!(
            traces.exact, expected,
            "sim:audio:frames trace differs from the recorded baseline: observable behavior changed"
        );
    }
    if let Ok(expected) = std::env::var(EXPECTED_VALUES_ENV) {
        assert_eq!(
            traces.values, expected,
            "sim:audio:frames values trace differs from the recorded baseline: a published value changed"
        );
    }
}
