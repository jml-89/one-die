//! Backend-agnostic audio synthesis instructions.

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
