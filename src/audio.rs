use web_sys::{AudioContext, BiquadFilterType, OscillatorType};

/// Pure-Rust procedural Web Audio synthesizer for warm, organic wooden/ivory die foley.
/// Lazily initializes on the first user gesture so browsers never complain about autoplay.
pub struct DieAudio {
    ctx: Option<AudioContext>,
    noise_phase: u32,
}

impl DieAudio {
    pub fn new() -> Self {
        Self {
            ctx: None,
            noise_phase: 0x1357_9BDF,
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

    fn next_rand(&mut self) -> f32 {
        self.noise_phase = self
            .noise_phase
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        ((self.noise_phase >> 9) as f32) / ((1u32 << 23) as f32)
    }

    /// Subtle papery lift/flick sound when the user taps to roll.
    pub fn play_toss(&mut self) {
        let pitch_jitter = 0.92 + self.next_rand() * 0.16;
        let Some(ctx) = self.ensure_context() else {
            return;
        };
        let now = ctx.current_time();

        if let (Ok(osc), Ok(gain), Ok(filter)) = (
            ctx.create_oscillator(),
            ctx.create_gain(),
            ctx.create_biquad_filter(),
        ) {
            osc.set_type(OscillatorType::Triangle);
            let _ = osc.frequency().set_value_at_time(145.0 * pitch_jitter, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(295.0 * pitch_jitter, now + 0.055);

            filter.set_type(BiquadFilterType::Lowpass);
            let _ = filter.frequency().set_value_at_time(680.0, now);

            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(0.065, now + 0.008);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.075);

            let _ = osc.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.085);
        }
    }

    /// Crisp, warm wooden/resin clack + soft cotton-paper thud scaled by impact velocity.
    pub fn play_impact(&mut self, intensity: f32) {
        let intensity = intensity.clamp(0.08, 1.0);
        let pitch_var = 0.88 + self.next_rand() * 0.28;
        let body_var = 0.90 + self.next_rand() * 0.20;
        let noise_seed = self.noise_phase ^ 0xA5A5_1234;

        let Some(ctx) = self.ensure_context() else {
            return;
        };
        let now = ctx.current_time();

        // 1. Resonant woody click (short high-mid pitched tap).
        if let (Ok(osc), Ok(gain), Ok(filter)) = (
            ctx.create_oscillator(),
            ctx.create_gain(),
            ctx.create_biquad_filter(),
        ) {
            osc.set_type(OscillatorType::Triangle);
            let base_freq = (540.0 + intensity * 310.0) * pitch_var;
            let _ = osc.frequency().set_value_at_time(base_freq, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(base_freq * 0.42, now + 0.032);

            filter.set_type(BiquadFilterType::Bandpass);
            let _ = filter.frequency().set_value_at_time(base_freq * 1.4, now);
            let _ = filter.q().set_value_at_time(2.2, now);

            let vol = (0.04 + intensity * 0.16).min(0.22);
            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(vol, now + 0.002);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.042);

            let _ = osc.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.05);
        }

        // 2. Warm low-end paper/table thump.
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sine);
            let _ = osc.frequency().set_value_at_time(135.0 * body_var, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(52.0 * body_var, now + 0.065);

            let vol = (0.03 + intensity * 0.14).min(0.18);
            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(vol, now + 0.003);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.072);

            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.08);
        }

        // 3. Tiny crisp paper-grain transient burst.
        let sample_rate = ctx.sample_rate();
        let len = (sample_rate * 0.018) as u32;
        if let Ok(buf) = ctx.create_buffer(1, len.max(64), sample_rate) {
            let mut data = vec![0.0_f32; len.max(64) as usize];
            let mut seed = noise_seed;
            for (i, sample) in data.iter_mut().enumerate() {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let white = ((seed >> 9) as f32 / ((1u32 << 23) as f32)) * 2.0 - 1.0;
                let env = (1.0 - (i as f32 / len.max(64) as f32)).powi(3);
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
                let _ = filter
                    .frequency()
                    .set_value_at_time(1700.0 * pitch_var, now);
                let _ = filter.q().set_value_at_time(1.4, now);

                let _ = gain
                    .gain()
                    .set_value_at_time((0.02 + intensity * 0.09).min(0.11), now);

                let _ = src.connect_with_audio_node(&filter);
                let _ = filter.connect_with_audio_node(&gain);
                let _ = gain.connect_with_audio_node(&ctx.destination());

                let _ = src.start_with_when(now);
            }
        }
    }
}
