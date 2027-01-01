//! Pure, natively testable foley and musical audio synthesis planner (Sim -> Audio ACL).
//!
//! Translates domain [`SimEvent`]s into backend-agnostic [`AudioCommand`] batches consumed by
//! `one-die-audio-webaudio` (or any future audio backend) with zero `web_sys` coupling.

use one_die_sim::{CreatureKind, SimEvent, WorldEvent};

/// Oscillator waveform shape for procedural synthesis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Triangle,
}

/// Biquad filter topology applied to a synthesized voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterKind {
    Lowpass,
    Bandpass,
}

/// Optional frequency filter attached to a synthesized pitch-sweep voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSpec {
    pub kind: FilterKind,
    pub cutoff_hz: f32,
    pub q: Option<f32>,
}

/// Fixed-pitch filtered harmonic tone with linear attack and exponential decay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneSpec {
    pub delay_sec: f64,
    pub freq_hz: f32,
    pub peak_gain: f32,
    pub decay_sec: f64,
    pub waveform: Waveform,
    pub lowpass_cutoff_hz: f32,
}

/// Pitch-sweeping oscillator voice (water bloops, contact clicks, toss flicks, deep thumps).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchSweepSpec {
    pub delay_sec: f64,
    pub start_freq_hz: f32,
    pub end_freq_hz: f32,
    pub freq_ramp_sec: f64,
    pub peak_gain: f32,
    pub attack_sec: f64,
    pub decay_sec: f64,
    pub tail_pad_sec: f64,
    pub waveform: Waveform,
    pub filter: Option<FilterSpec>,
}

/// Filtered procedural white-noise aquatic swish burst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterSwishSpec {
    pub delay_sec: f64,
    pub duration_sec: f32,
    pub peak_gain: f32,
    pub seed: u32,
}

/// Backend-agnostic procedural audio synthesis instruction scheduled relative to "now".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AudioCommand {
    Tone(ToneSpec),
    PitchSweep(PitchSweepSpec),
    WaterSwish(WaterSwishSpec),
}

/// Translates domain simulation events into deterministic procedural foley commands.
#[derive(Clone, Debug)]
pub struct AudioPlanner {
    noise_phase: u32,
}

impl AudioPlanner {
    /// Creates a new audio planner with a deterministic initial jitter phase.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            noise_phase: 0x1357_9BDF,
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.noise_phase = self
            .noise_phase
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        ((self.noise_phase >> 9) as f32) / ((1u32 << 23) as f32)
    }

    /// Converts a batch of domain [`SimEvent`]s into backend-agnostic [`AudioCommand`]s.
    pub fn plan_events(&mut self, events: &[SimEvent]) -> Vec<AudioCommand> {
        let mut out = Vec::new();
        for &event in events {
            match event {
                SimEvent::Toss(fb) => self.push_toss(fb.intensity, fb.spininess, &mut out),
                SimEvent::TableTap { depth_norm } => self.push_table_tap(depth_norm, &mut out),
                SimEvent::Impact(ev) => self.push_impact(ev.intensity, ev.depth_norm, &mut out),
                SimEvent::Settled(_) => {}
                SimEvent::World(wev) => match wev {
                    WorldEvent::FaceSettled { face, .. } => self.push_face_settle(face, &mut out),
                    WorldEvent::FoodEaten { kind, meals_eaten } => {
                        self.push_food_eaten(kind, meals_eaten, &mut out);
                    }
                    WorldEvent::CreatureStartled { count } => {
                        self.push_creature_startled(count, &mut out);
                    }
                    WorldEvent::PondCallEcho { step } => {
                        Self::push_pond_call_echo(step, &mut out);
                    }
                    WorldEvent::RainDrop { pitch_norm } => {
                        Self::push_rain_drop(pitch_norm, &mut out);
                    }
                    WorldEvent::PortalResonance { axis } => {
                        Self::push_portal_resonance(axis, &mut out);
                    }
                    WorldEvent::UnderSurfaceNudge { is_leviathan } => {
                        self.push_under_surface_nudge(is_leviathan, &mut out);
                    }
                    WorldEvent::BasinAwakened => Self::push_basin_awakened(&mut out),
                    WorldEvent::RelicSonarReply { attuned_face } => {
                        Self::push_relic_sonar_reply(attuned_face, &mut out);
                    }
                    WorldEvent::RelicAwakened { total_awakened } => {
                        Self::push_relic_awakened(total_awakened, &mut out);
                    }
                    WorldEvent::DeepPresence => {
                        self.push_deep_presence(&mut out);
                    }
                },
            }
        }
        out
    }

    fn push_bloop(
        out: &mut Vec<AudioCommand>,
        delay_sec: f64,
        start_freq_hz: f32,
        end_freq_hz: f32,
        peak_gain: f32,
        dur_sec: f64,
    ) {
        out.push(AudioCommand::PitchSweep(PitchSweepSpec {
            delay_sec,
            start_freq_hz,
            end_freq_hz,
            freq_ramp_sec: dur_sec,
            peak_gain,
            attack_sec: 0.006,
            decay_sec: dur_sec,
            tail_pad_sec: 0.02,
            waveform: Waveform::Sine,
            filter: None,
        }));
    }

    fn push_tone(
        out: &mut Vec<AudioCommand>,
        start_offset_sec: f64,
        freq_hz: f32,
        peak_gain: f32,
        decay_sec: f64,
        waveform: Waveform,
        lowpass_cutoff_hz: f32,
    ) {
        out.push(AudioCommand::Tone(ToneSpec {
            delay_sec: start_offset_sec,
            freq_hz,
            peak_gain,
            decay_sec,
            waveform,
            lowpass_cutoff_hz,
        }));
    }

    fn push_water_swish(
        &mut self,
        out: &mut Vec<AudioCommand>,
        delay_sec: f64,
        duration_sec: f32,
        peak_gain: f32,
    ) {
        let seed = self.noise_phase ^ 0x5C5C_7891;
        let _ = self.next_rand();
        out.push(AudioCommand::WaterSwish(WaterSwishSpec {
            delay_sec,
            duration_sec,
            peak_gain,
            seed,
        }));
    }

    fn push_toss(&mut self, intensity: f32, spininess: f32, out: &mut Vec<AudioCommand>) {
        let intensity = intensity.clamp(0.25, 1.0);
        let spininess = spininess.clamp(0.0, 1.0);
        let pitch_jitter = 0.92 + self.next_rand() * 0.16;

        out.push(AudioCommand::PitchSweep(PitchSweepSpec {
            delay_sec: 0.0,
            start_freq_hz: (140.0 + spininess * 75.0) * pitch_jitter,
            end_freq_hz: (280.0 + spininess * 170.0) * pitch_jitter,
            freq_ramp_sec: 0.055,
            peak_gain: 0.04 + intensity * 0.045,
            attack_sec: 0.007,
            decay_sec: 0.078,
            tail_pad_sec: 0.010,
            waveform: Waveform::Triangle,
            filter: Some(FilterSpec {
                kind: FilterKind::Lowpass,
                cutoff_hz: 680.0 + spininess * 520.0,
                q: None,
            }),
        }));

        if spininess > 0.35 {
            let f = (820.0 + spininess * 440.0) * pitch_jitter;
            out.push(AudioCommand::PitchSweep(PitchSweepSpec {
                delay_sec: 0.0,
                start_freq_hz: f,
                end_freq_hz: f * 0.48,
                freq_ramp_sec: 0.022,
                peak_gain: (0.015 + (spininess - 0.35) * 0.065) * intensity,
                attack_sec: 0.002,
                decay_sec: 0.026,
                tail_pad_sec: 0.006,
                waveform: Waveform::Triangle,
                filter: Some(FilterSpec {
                    kind: FilterKind::Bandpass,
                    cutoff_hz: f * 1.25,
                    q: Some(2.5),
                }),
            }));
        }
    }

    fn push_table_tap(&mut self, depth_norm: f32, out: &mut Vec<AudioCommand>) {
        let depth = depth_norm.clamp(0.0, 1.0);
        let pitch_jitter = 0.94 + self.next_rand() * 0.12;
        let depth_pitch = 1.0 - depth * 0.34;
        let decay = 0.10 + f64::from(depth) * 0.09;

        out.push(AudioCommand::PitchSweep(PitchSweepSpec {
            delay_sec: 0.0,
            start_freq_hz: 215.0 * depth_pitch * pitch_jitter,
            end_freq_hz: 86.0 * depth_pitch * pitch_jitter,
            freq_ramp_sec: 0.095,
            peak_gain: 0.068,
            attack_sec: 0.004,
            decay_sec: decay,
            tail_pad_sec: 0.02,
            waveform: Waveform::Sine,
            filter: None,
        }));

        Self::push_tone(
            out,
            0.0,
            (1380.0 - depth * 460.0) * pitch_jitter,
            0.020,
            0.075 + f64::from(depth) * 0.08,
            Waveform::Sine,
            3000.0 - depth * 1200.0,
        );

        Self::push_bloop(
            out,
            0.015,
            (325.0 - depth * 95.0) * pitch_jitter,
            (545.0 - depth * 140.0) * pitch_jitter,
            0.026,
            0.09 + f64::from(depth) * 0.04,
        );
    }

    fn push_impact(&mut self, intensity: f32, depth_norm: f32, out: &mut Vec<AudioCommand>) {
        let intensity = intensity.clamp(0.08, 1.0);
        let depth = depth_norm.clamp(0.0, 1.0);
        let pitch_var = 0.88 + self.next_rand() * 0.26;
        let body_var = 0.90 + self.next_rand() * 0.20;
        let depth_pitch = 1.0 - depth * 0.32;

        let base_freq = (660.0 + intensity * 350.0) * depth_pitch * pitch_var;
        let click_decay = 0.040 + f64::from(depth) * 0.02;
        out.push(AudioCommand::PitchSweep(PitchSweepSpec {
            delay_sec: 0.0,
            start_freq_hz: base_freq,
            end_freq_hz: base_freq * 0.45,
            freq_ramp_sec: 0.032,
            peak_gain: ((0.04 + intensity * 0.145) * (1.0 - depth * 0.22)).min(0.20),
            attack_sec: 0.002,
            decay_sec: click_decay,
            tail_pad_sec: (0.07 - click_decay).max(0.01),
            waveform: Waveform::Triangle,
            filter: Some(FilterSpec {
                kind: FilterKind::Bandpass,
                cutoff_hz: base_freq * (1.45 - depth * 0.30),
                q: Some(2.5 + depth * 0.6),
            }),
        }));

        Self::push_tone(
            out,
            0.0,
            (1560.0 - depth * 560.0 + intensity * 420.0) * pitch_var,
            (0.011 + intensity * 0.024).min(0.036),
            0.055 + f64::from(depth) * 0.095,
            Waveform::Sine,
            3600.0 - depth * 1500.0,
        );

        let body_decay = 0.075 + f64::from(depth) * 0.14;
        out.push(AudioCommand::PitchSweep(PitchSweepSpec {
            delay_sec: 0.0,
            start_freq_hz: (150.0 - depth * 46.0) * body_var,
            end_freq_hz: (60.0 - depth * 18.0) * body_var,
            freq_ramp_sec: body_decay * 0.9,
            peak_gain: ((0.028 + intensity * 0.12) * (1.0 + depth * 0.25)).min(0.18),
            attack_sec: 0.004,
            decay_sec: body_decay,
            tail_pad_sec: 0.02,
            waveform: Waveform::Sine,
            filter: None,
        }));
    }

    fn push_face_settle(&mut self, face: u8, out: &mut Vec<AudioCommand>) {
        match face {
            1 => {
                let drops = [
                    (0.00, 380.0, 740.0),
                    (0.045, 440.0, 860.0),
                    (0.085, 340.0, 680.0),
                    (0.130, 520.0, 980.0),
                    (0.175, 480.0, 920.0),
                ];
                for &(dt, f0, f1) in &drops {
                    Self::push_bloop(out, dt, f0, f1, 0.042, 0.085);
                }
            }
            2 => {
                self.push_water_swish(out, 0.0, 0.34, 0.028);
                Self::push_bloop(out, 0.01, 250.0, 500.0, 0.046, 0.12);
                Self::push_bloop(out, 0.08, 340.0, 660.0, 0.042, 0.12);
                Self::push_tone(out, 0.03, 329.63, 0.034, 0.42, Waveform::Sine, 1500.0);
                Self::push_tone(out, 0.10, 493.88, 0.030, 0.46, Waveform::Sine, 1750.0);
            }
            3 => {
                let notes = [587.33, 659.25, 880.00];
                for (i, &f) in notes.iter().enumerate() {
                    let t = (i as f64) * 0.046;
                    Self::push_bloop(out, t, f * 0.76, f * 1.22, 0.034, 0.072);
                }
            }
            4 => {
                let notes = [293.66, 369.99, 440.00, 587.33];
                for (i, &f) in notes.iter().enumerate() {
                    Self::push_tone(
                        out,
                        (i as f64) * 0.045,
                        f,
                        0.038,
                        0.52,
                        Waveform::Triangle,
                        1400.0,
                    );
                }
            }
            5 => {
                Self::push_tone(out, 0.0, 196.00, 0.052, 0.85, Waveform::Sine, 720.0);
                Self::push_tone(out, 0.05, 587.33, 0.026, 0.95, Waveform::Sine, 2200.0);
                Self::push_tone(out, 0.11, 880.00, 0.018, 1.05, Waveform::Sine, 2800.0);
            }
            6 => {
                self.push_water_swish(out, 0.0, 0.38, 0.030);
                Self::push_tone(out, 0.0, 146.83, 0.086, 1.45, Waveform::Sine, 580.0);
                Self::push_tone(out, 0.025, 220.00, 0.052, 1.25, Waveform::Triangle, 800.0);
                Self::push_tone(out, 0.07, 293.66, 0.040, 1.15, Waveform::Sine, 1250.0);
            }
            _ => {}
        }
    }

    fn push_rain_drop(pitch_norm: f32, out: &mut Vec<AudioCommand>) {
        const SCALE: [f32; 5] = [587.33, 659.25, 739.99, 880.00, 987.77];
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "pitch_norm is clamped to [0.0, 0.999], yielding an index in 0..SCALE.len()"
        )]
        let idx =
            ((pitch_norm.clamp(0.0, 0.999) * SCALE.len() as f32) as usize).min(SCALE.len() - 1);
        let base = SCALE[idx];
        Self::push_bloop(out, 0.0, base * 0.82, base * 1.18, 0.017, 0.062);
    }

    fn push_portal_resonance(axis: u8, out: &mut Vec<AudioCommand>) {
        let (f1, f2) = match axis {
            1 => (440.00, 659.25),
            2 => (493.88, 739.99),
            _ => (587.33, 880.00),
        };
        Self::push_tone(out, 0.14, f1, 0.022, 0.85, Waveform::Sine, 2100.0);
        Self::push_tone(out, 0.22, f2, 0.018, 0.95, Waveform::Sine, 2500.0);
    }

    fn push_under_surface_nudge(&mut self, is_leviathan: bool, out: &mut Vec<AudioCommand>) {
        let jitter = 0.94 + self.next_rand() * 0.12;
        if is_leviathan {
            Self::push_bloop(out, 0.0, 88.0 * jitter, 142.0 * jitter, 0.042, 0.22);
            Self::push_tone(out, 0.0, 110.0 * jitter, 0.026, 0.45, Waveform::Sine, 420.0);
        } else {
            Self::push_bloop(out, 0.0, 230.0 * jitter, 345.0 * jitter, 0.022, 0.095);
        }
    }

    fn push_food_eaten(
        &mut self,
        kind: CreatureKind,
        meals_eaten: u8,
        out: &mut Vec<AudioCommand>,
    ) {
        let jitter = 0.93 + self.next_rand() * 0.14;
        let (f0, f1, vol) = match kind {
            CreatureKind::Minnow => (560.0, 1080.0, 0.028),
            CreatureKind::Lantern => (480.0, 960.0, 0.034),
            CreatureKind::Koi => (360.0, 760.0, 0.036),
            CreatureKind::Turtle => (260.0, 560.0, 0.040),
            CreatureKind::Leviathan => (185.0, 420.0, 0.052),
        };
        let plump_shift = (1.0 - f32::from(meals_eaten.min(6)) * 0.03).max(0.82);
        Self::push_bloop(
            out,
            0.0,
            f0 * jitter * plump_shift,
            f1 * jitter * plump_shift,
            vol,
            0.085,
        );
    }

    fn push_creature_startled(&mut self, count: u8, out: &mut Vec<AudioCommand>) {
        let vol = (0.014 + f32::from(count.min(4)) * 0.004).min(0.030);
        self.push_water_swish(out, 0.0, 0.18, vol);
    }

    fn push_pond_call_echo(step: u8, out: &mut Vec<AudioCommand>) {
        const NOTES: [f32; 8] = [
            440.00, 493.88, 587.33, 659.25, 739.99, 880.00, 987.77, 1174.66,
        ];
        let idx = (step.saturating_sub(1) as usize) % NOTES.len();
        Self::push_tone(out, 0.0, NOTES[idx], 0.024, 0.44, Waveform::Sine, 2400.0);
    }

    fn push_basin_awakened(out: &mut Vec<AudioCommand>) {
        Self::push_tone(out, 0.0, 146.83, 0.068, 2.2, Waveform::Sine, 520.0);
        Self::push_tone(out, 0.09, 220.00, 0.048, 1.9, Waveform::Sine, 780.0);
        Self::push_tone(out, 0.22, 293.66, 0.036, 1.7, Waveform::Triangle, 1100.0);
        Self::push_tone(out, 0.38, 369.99, 0.026, 1.5, Waveform::Sine, 1450.0);

        for (i, &(f0, f1)) in [
            (290.0, 560.0),
            (340.0, 680.0),
            (410.0, 820.0),
            (480.0, 960.0),
        ]
        .iter()
        .enumerate()
        {
            let delay = 0.14 + (i as f64) * 0.17;
            Self::push_bloop(out, delay, f0, f1, 0.026, 0.12);
        }
    }

    fn push_relic_sonar_reply(attuned_face: u8, out: &mut Vec<AudioCommand>) {
        // Pentatonic stone-chime voices corresponding subtly to attuned faces 1..=6.
        const ROOTS: [f32; 6] = [293.66, 329.63, 369.99, 440.00, 493.88, 587.33];
        let idx = usize::from(attuned_face.saturating_sub(1)) % ROOTS.len();
        let root = ROOTS[idx];
        Self::push_tone(out, 0.0, root, 0.028, 0.85, Waveform::Sine, 1650.0);
        Self::push_tone(
            out,
            0.055,
            root * 1.5,
            0.017,
            0.78,
            Waveform::Triangle,
            2100.0,
        );
    }

    fn push_relic_awakened(total_awakened: u8, out: &mut Vec<AudioCommand>) {
        // Warm, luminous temple-stone chord that brightens gently as more relics awaken.
        let shimmer_shift = 1.0 + f32::from(total_awakened.saturating_sub(1).min(4)) * 0.03;
        Self::push_tone(out, 0.0, 146.83, 0.062, 2.0, Waveform::Sine, 540.0);
        Self::push_tone(out, 0.07, 220.00, 0.044, 1.85, Waveform::Sine, 880.0);
        Self::push_tone(
            out,
            0.16,
            293.66 * shimmer_shift,
            0.036,
            1.65,
            Waveform::Triangle,
            1350.0,
        );
        Self::push_tone(
            out,
            0.28,
            440.00 * shimmer_shift,
            0.026,
            1.45,
            Waveform::Sine,
            1900.0,
        );
        Self::push_tone(
            out,
            0.40,
            587.33 * shimmer_shift,
            0.019,
            1.35,
            Waveform::Sine,
            2400.0,
        );

        for (i, &(f0, f1)) in [(320.0, 640.0), (410.0, 820.0), (520.0, 1020.0)]
            .iter()
            .enumerate()
        {
            Self::push_bloop(out, 0.18 + (i as f64) * 0.14, f0, f1, 0.022, 0.11);
        }
    }

    fn push_deep_presence(&mut self, out: &mut Vec<AudioCommand>) {
        // Hushed, velvety sub-aquatic presence swell as the unseen shadow passes far below.
        out.push(AudioCommand::PitchSweep(PitchSweepSpec {
            delay_sec: 0.0,
            start_freq_hz: 73.42,
            end_freq_hz: 58.27,
            freq_ramp_sec: 1.75,
            peak_gain: 0.048,
            attack_sec: 0.32,
            decay_sec: 1.95,
            tail_pad_sec: 0.08,
            waveform: Waveform::Sine,
            filter: Some(FilterSpec {
                kind: FilterKind::Lowpass,
                cutoff_hz: 240.0,
                q: None,
            }),
        }));
        Self::push_tone(out, 0.18, 110.0, 0.018, 1.65, Waveform::Sine, 320.0);
        self.push_water_swish(out, 0.08, 0.62, 0.016);
    }
}

impl Default for AudioPlanner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use one_die_sim::{ImpactEvent, TossFeedback};

    #[test]
    fn all_six_faces_and_domain_events_produce_valid_audio_commands() {
        let mut planner = AudioPlanner::new();
        let mut events = vec![
            SimEvent::Toss(TossFeedback {
                intensity: 0.8,
                spininess: 0.7,
            }),
            SimEvent::TableTap { depth_norm: 0.5 },
            SimEvent::Impact(ImpactEvent {
                position: Vec3::ZERO,
                intensity: 0.75,
                depth_norm: 0.3,
            }),
            SimEvent::World(WorldEvent::FoodEaten {
                kind: CreatureKind::Leviathan,
                meals_eaten: 2,
            }),
            SimEvent::World(WorldEvent::CreatureStartled { count: 3 }),
            SimEvent::World(WorldEvent::PondCallEcho { step: 2 }),
            SimEvent::World(WorldEvent::RainDrop { pitch_norm: 0.4 }),
            SimEvent::World(WorldEvent::PortalResonance { axis: 1 }),
            SimEvent::World(WorldEvent::UnderSurfaceNudge { is_leviathan: true }),
            SimEvent::World(WorldEvent::BasinAwakened),
            SimEvent::World(WorldEvent::RelicSonarReply { attuned_face: 4 }),
            SimEvent::World(WorldEvent::RelicAwakened { total_awakened: 2 }),
            SimEvent::World(WorldEvent::DeepPresence),
        ];
        for face in 1..=6u8 {
            events.push(SimEvent::World(WorldEvent::FaceSettled {
                face,
                effect_count: 3,
            }));
        }

        let cmds = planner.plan_events(&events);
        assert!(cmds.len() >= 40);
        for cmd in cmds {
            match cmd {
                AudioCommand::Tone(t) => {
                    assert!(t.freq_hz > 20.0 && t.freq_hz.is_finite());
                    assert!(t.peak_gain > 0.0 && t.decay_sec > 0.0);
                }
                AudioCommand::PitchSweep(p) => {
                    assert!(p.start_freq_hz > 20.0 && p.end_freq_hz > 20.0);
                    assert!(p.peak_gain > 0.0 && p.decay_sec > 0.0);
                }
                AudioCommand::WaterSwish(w) => {
                    assert!(w.duration_sec > 0.0 && w.peak_gain > 0.0);
                }
            }
        }
    }
}
