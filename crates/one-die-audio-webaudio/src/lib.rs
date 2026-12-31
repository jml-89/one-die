//! Web Audio execution adapter for `one-die`.
//!
//! Enforces the Sim <-> Audio ACL at the Cargo dependency level: this crate depends strictly on
//! `one-die-presentation` and plays backend-agnostic [`AudioCommand`] batches on `AudioContext`.

use std::fmt;

use one_die_presentation::{
    AudioCommand, FilterKind, PitchSweepSpec, ToneSpec, WaterSwishSpec, Waveform,
};
use web_sys::{AudioContext, BiquadFilterType, OscillatorType};

/// Thin `web_sys::AudioContext` executor for procedural foley batches.
///
/// Lazily initializes on the first user gesture so browsers never complain about autoplay.
pub struct WebAudioPlayer {
    ctx: Option<AudioContext>,
}

impl fmt::Debug for WebAudioPlayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebAudioPlayer")
            .field("initialized", &self.ctx.is_some())
            .finish()
    }
}

impl WebAudioPlayer {
    /// Creates an uninitialized player (will open `AudioContext` on first gesture/playback).
    #[must_use]
    pub const fn new() -> Self {
        Self { ctx: None }
    }

    /// Explicitly wakes/resumes the browser `AudioContext` inside a user gesture handler.
    pub fn unlock(&mut self) {
        let _ = self.ensure_context();
    }

    /// Executes a batch of backend-agnostic [`AudioCommand`]s scheduled relative to `ctx.current_time()`.
    pub fn play_batch(&mut self, commands: &[AudioCommand]) {
        if commands.is_empty() {
            return;
        }
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
        for &cmd in commands {
            match cmd {
                AudioCommand::Tone(spec) => Self::play_tone(&ctx, now, spec),
                AudioCommand::PitchSweep(spec) => Self::play_pitch_sweep(&ctx, now, spec),
                AudioCommand::WaterSwish(spec) => Self::play_water_swish(&ctx, now, spec),
            }
        }
    }

    fn ensure_context(&mut self) -> Option<&AudioContext> {
        if self.ctx.is_none() {
            if let Ok(ctx) = AudioContext::new() {
                self.ctx = Some(ctx);
            }
        }
        if let Some(ctx) = &self.ctx {
            let _ = ctx.resume();
        }
        self.ctx.as_ref()
    }

    const fn osc_type(waveform: Waveform) -> OscillatorType {
        match waveform {
            Waveform::Sine => OscillatorType::Sine,
            Waveform::Triangle => OscillatorType::Triangle,
        }
    }

    const fn filter_type(kind: FilterKind) -> BiquadFilterType {
        match kind {
            FilterKind::Lowpass => BiquadFilterType::Lowpass,
            FilterKind::Bandpass => BiquadFilterType::Bandpass,
        }
    }

    fn play_tone(ctx: &AudioContext, now: f64, spec: ToneSpec) {
        let when = now + spec.delay_sec;
        if let (Ok(osc), Ok(gain), Ok(filter)) = (
            ctx.create_oscillator(),
            ctx.create_gain(),
            ctx.create_biquad_filter(),
        ) {
            osc.set_type(Self::osc_type(spec.waveform));
            let _ = osc.frequency().set_value_at_time(spec.freq_hz, when);

            filter.set_type(BiquadFilterType::Lowpass);
            let _ = filter
                .frequency()
                .set_value_at_time(spec.lowpass_cutoff_hz, when);

            let _ = gain.gain().set_value_at_time(0.0001, when);
            let _ = gain
                .gain()
                .linear_ramp_to_value_at_time(spec.peak_gain, when + 0.007);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, when + spec.decay_sec);

            let _ = osc.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(when);
            let _ = osc.stop_with_when(when + spec.decay_sec + 0.03);
        }
    }

    fn play_pitch_sweep(ctx: &AudioContext, now: f64, spec: PitchSweepSpec) {
        let when = now + spec.delay_sec;
        let Ok(osc) = ctx.create_oscillator() else {
            return;
        };
        let Ok(gain) = ctx.create_gain() else {
            return;
        };

        osc.set_type(Self::osc_type(spec.waveform));
        let _ = osc.frequency().set_value_at_time(spec.start_freq_hz, when);
        let _ = osc
            .frequency()
            .exponential_ramp_to_value_at_time(spec.end_freq_hz, when + spec.freq_ramp_sec);

        let _ = gain.gain().set_value_at_time(0.0001, when);
        let _ = gain
            .gain()
            .linear_ramp_to_value_at_time(spec.peak_gain, when + spec.attack_sec);
        let _ = gain
            .gain()
            .exponential_ramp_to_value_at_time(0.0001, when + spec.decay_sec);

        if let Some(fspec) = spec.filter {
            if let Ok(filter) = ctx.create_biquad_filter() {
                filter.set_type(Self::filter_type(fspec.kind));
                let _ = filter.frequency().set_value_at_time(fspec.cutoff_hz, when);
                if let Some(q) = fspec.q {
                    let _ = filter.q().set_value_at_time(q, when);
                }
                let _ = osc.connect_with_audio_node(&filter);
                let _ = filter.connect_with_audio_node(&gain);
            } else {
                let _ = osc.connect_with_audio_node(&gain);
            }
        } else {
            let _ = osc.connect_with_audio_node(&gain);
        }

        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start_with_when(when);
        let _ = osc.stop_with_when(when + spec.decay_sec + spec.tail_pad_sec);
    }

    fn play_water_swish(ctx: &AudioContext, now: f64, spec: WaterSwishSpec) {
        let when = now + spec.delay_sec;
        let sample_rate = ctx.sample_rate();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "short foley buffer duration at audio sample rate is positive and bounded well under u32::MAX"
        )]
        let len = (sample_rate * spec.duration_sec).max(256.0) as u32;

        if let Ok(buf) = ctx.create_buffer(1, len, sample_rate) {
            let mut data = vec![0.0_f32; len as usize];
            let mut seed = spec.seed;
            for (i, sample) in data.iter_mut().enumerate() {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let white = ((seed >> 9) as f32 / ((1u32 << 23) as f32)) * 2.0 - 1.0;
                let t = i as f32 / len as f32;
                let env = (t * std::f32::consts::PI).sin().powf(1.8);
                *sample = white * env;
            }
            let _ = buf.copy_to_channel(&data, 0);

            if let (Ok(src), Ok(filter), Ok(gain)) = (
                ctx.create_buffer_source(),
                ctx.create_biquad_filter(),
                ctx.create_gain(),
            ) {
                src.set_buffer(Some(&buf));
                filter.set_type(BiquadFilterType::Bandpass);
                let _ = filter.frequency().set_value_at_time(520.0, when);
                let _ = filter.frequency().exponential_ramp_to_value_at_time(
                    1100.0,
                    when + f64::from(spec.duration_sec) * 0.65,
                );
                let _ = filter.q().set_value_at_time(1.8, when);

                let _ = gain.gain().set_value_at_time(spec.peak_gain, when);

                let _ = src.connect_with_audio_node(&filter);
                let _ = filter.connect_with_audio_node(&gain);
                let _ = gain.connect_with_audio_node(&ctx.destination());
                let _ = src.start_with_when(when);
            }
        }
    }
}

impl Default for WebAudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}
