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

    /// Tactile lift/flick sound when the die is tapped directly or launched by an arriving table wave.
    /// Higher `spininess` shifts the pitch crisper and adds a delicate fingernail/ivory edge flick.
    pub fn play_toss(&mut self, intensity: f32, spininess: f32) {
        let intensity = intensity.clamp(0.25, 1.0);
        let spininess = spininess.clamp(0.0, 1.0);
        let pitch_jitter = 0.92 + self.next_rand() * 0.16;
        let Some(ctx) = self.ensure_context() else {
            return;
        };
        let now = ctx.current_time();

        // 1. Primary papery lift / sweep tone.
        if let (Ok(osc), Ok(gain), Ok(filter)) = (
            ctx.create_oscillator(),
            ctx.create_gain(),
            ctx.create_biquad_filter(),
        ) {
            osc.set_type(OscillatorType::Triangle);
            let start_f = (130.0 + spininess * 75.0) * pitch_jitter;
            let end_f = (260.0 + spininess * 165.0) * pitch_jitter;
            let _ = osc.frequency().set_value_at_time(start_f, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(end_f, now + 0.055);

            filter.set_type(BiquadFilterType::Lowpass);
            let _ = filter
                .frequency()
                .set_value_at_time(620.0 + spininess * 520.0, now);

            let peak_gain = 0.04 + intensity * 0.045;
            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain
                .gain()
                .linear_ramp_to_value_at_time(peak_gain, now + 0.007);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.078);

            let _ = osc.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.088);
        }

        // 2. Crisp tactile flick transient for corner/side hits.
        if spininess > 0.35 {
            if let (Ok(osc), Ok(gain), Ok(filter)) = (
                ctx.create_oscillator(),
                ctx.create_gain(),
                ctx.create_biquad_filter(),
            ) {
                osc.set_type(OscillatorType::Triangle);
                let f = (780.0 + spininess * 420.0) * pitch_jitter;
                let _ = osc.frequency().set_value_at_time(f, now);
                let _ = osc
                    .frequency()
                    .exponential_ramp_to_value_at_time(f * 0.45, now + 0.022);

                filter.set_type(BiquadFilterType::Bandpass);
                let _ = filter.frequency().set_value_at_time(f * 1.25, now);
                let _ = filter.q().set_value_at_time(2.5, now);

                let vol = (0.015 + (spininess - 0.35) * 0.065) * intensity;
                let _ = gain.gain().set_value_at_time(0.0001, now);
                let _ = gain.gain().linear_ramp_to_value_at_time(vol, now + 0.002);
                let _ = gain
                    .gain()
                    .exponential_ramp_to_value_at_time(0.0001, now + 0.026);

                let _ = osc.connect_with_audio_node(&filter);
                let _ = filter.connect_with_audio_node(&gain);
                let _ = gain.connect_with_audio_node(&ctx.destination());

                let _ = osc.start_with_when(now);
                let _ = osc.stop_with_when(now + 0.032);
            }
        }
    }

    /// Warm, resonant paper-drum / ripple pulse played immediately when the user taps the tabletop.
    pub fn play_table_tap(&mut self) {
        let pitch_jitter = 0.94 + self.next_rand() * 0.12;
        let Some(ctx) = self.ensure_context() else {
            return;
        };
        let now = ctx.current_time();

        // Soft low cotton-paper drum thump.
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sine);
            let _ = osc.frequency().set_value_at_time(175.0 * pitch_jitter, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(74.0 * pitch_jitter, now + 0.095);

            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(0.075, now + 0.005);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.11);

            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.12);
        }

        // Delicate rising ripple shimmer.
        if let (Ok(osc), Ok(gain), Ok(filter)) = (
            ctx.create_oscillator(),
            ctx.create_gain(),
            ctx.create_biquad_filter(),
        ) {
            osc.set_type(OscillatorType::Sine);
            let _ = osc.frequency().set_value_at_time(310.0 * pitch_jitter, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(510.0 * pitch_jitter, now + 0.09);

            filter.set_type(BiquadFilterType::Bandpass);
            let _ = filter
                .frequency()
                .set_value_at_time(440.0 * pitch_jitter, now);
            let _ = filter.q().set_value_at_time(2.0, now);

            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(0.028, now + 0.010);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.115);

            let _ = osc.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.125);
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
