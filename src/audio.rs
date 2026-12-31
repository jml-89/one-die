use web_sys::{AudioContext, BiquadFilterType, OscillatorType};

use crate::world::CreatureKind;

/// Pure-Rust procedural Web Audio synthesizer for warm tactile glass-and-pond foley.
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

    /// Tactile lift/flick sound when the die is tapped directly or launched by a glass wave.
    pub fn play_toss(&mut self, intensity: f32, spininess: f32) {
        let intensity = intensity.clamp(0.25, 1.0);
        let spininess = spininess.clamp(0.0, 1.0);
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
            let start_f = (140.0 + spininess * 75.0) * pitch_jitter;
            let end_f = (280.0 + spininess * 170.0) * pitch_jitter;
            let _ = osc.frequency().set_value_at_time(start_f, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(end_f, now + 0.055);

            filter.set_type(BiquadFilterType::Lowpass);
            let _ = filter
                .frequency()
                .set_value_at_time(680.0 + spininess * 520.0, now);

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

        if spininess > 0.35 {
            if let (Ok(osc), Ok(gain), Ok(filter)) = (
                ctx.create_oscillator(),
                ctx.create_gain(),
                ctx.create_biquad_filter(),
            ) {
                osc.set_type(OscillatorType::Triangle);
                let f = (820.0 + spininess * 440.0) * pitch_jitter;
                let _ = osc.frequency().set_value_at_time(f, now);
                let _ = osc
                    .frequency()
                    .exponential_ramp_to_value_at_time(f * 0.48, now + 0.022);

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

    /// Clean glass-pane knock + watery expanding ripple shimmer when the user taps the glass.
    pub fn play_table_tap(&mut self) {
        let pitch_jitter = 0.94 + self.next_rand() * 0.12;
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();

        // Warm hollow aquarium-glass knock.
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sine);
            let _ = osc.frequency().set_value_at_time(210.0 * pitch_jitter, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(92.0 * pitch_jitter, now + 0.085);

            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(0.068, now + 0.004);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.098);

            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.11);
        }

        // Crisp subtle glass-ping overtone.
        Self::schedule_tone(
            &ctx,
            now,
            1380.0 * pitch_jitter,
            0.022,
            0.075,
            OscillatorType::Sine,
            3200.0,
        );

        // Delicate rising water-ripple shimmer.
        Self::schedule_bloop(
            &ctx,
            now + 0.015,
            320.0 * pitch_jitter,
            540.0 * pitch_jitter,
            0.025,
            0.09,
        );
    }

    /// Crisp ivory-on-glass clack + subtle glass overtone + soft muffled pond resonance.
    pub fn play_impact(&mut self, intensity: f32) {
        let intensity = intensity.clamp(0.08, 1.0);
        let pitch_var = 0.88 + self.next_rand() * 0.26;
        let body_var = 0.90 + self.next_rand() * 0.20;

        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();

        // 1. Crisp ivory-on-glass clack.
        if let (Ok(osc), Ok(gain), Ok(filter)) = (
            ctx.create_oscillator(),
            ctx.create_gain(),
            ctx.create_biquad_filter(),
        ) {
            osc.set_type(OscillatorType::Triangle);
            let base_freq = (640.0 + intensity * 360.0) * pitch_var;
            let _ = osc.frequency().set_value_at_time(base_freq, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(base_freq * 0.45, now + 0.028);

            filter.set_type(BiquadFilterType::Bandpass);
            let _ = filter.frequency().set_value_at_time(base_freq * 1.45, now);
            let _ = filter.q().set_value_at_time(2.6, now);

            let vol = (0.04 + intensity * 0.15).min(0.20);
            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(vol, now + 0.002);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.038);

            let _ = osc.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.045);
        }

        // 2. Subtle crystalline glass-pane tap ping.
        Self::schedule_tone(
            &ctx,
            now,
            (1580.0 + intensity * 460.0) * pitch_var,
            (0.012 + intensity * 0.028).min(0.040),
            0.055,
            OscillatorType::Sine,
            3800.0,
        );

        // 3. Soft resonant pond/glass body thump.
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sine);
            let _ = osc.frequency().set_value_at_time(145.0 * body_var, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(58.0 * body_var, now + 0.065);

            let vol = (0.028 + intensity * 0.12).min(0.16);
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
    }

    fn schedule_tone(
        ctx: &AudioContext,
        when: f64,
        freq: f32,
        peak_gain: f32,
        decay_sec: f64,
        osc_type: OscillatorType,
        cutoff: f32,
    ) {
        if let (Ok(osc), Ok(gain), Ok(filter)) = (
            ctx.create_oscillator(),
            ctx.create_gain(),
            ctx.create_biquad_filter(),
        ) {
            osc.set_type(osc_type);
            let _ = osc.frequency().set_value_at_time(freq, when);

            filter.set_type(BiquadFilterType::Lowpass);
            let _ = filter.frequency().set_value_at_time(cutoff, when);

            let _ = gain.gain().set_value_at_time(0.0001, when);
            let _ = gain
                .gain()
                .linear_ramp_to_value_at_time(peak_gain, when + 0.007);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, when + decay_sec);

            let _ = osc.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(when);
            let _ = osc.stop_with_when(when + decay_sec + 0.03);
        }
    }

    /// Liquid upward water-droplet / bubble bloop pitch sweep!
    fn schedule_bloop(
        ctx: &AudioContext,
        when: f64,
        start_f: f32,
        end_f: f32,
        peak_gain: f32,
        dur_sec: f64,
    ) {
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sine);
            let _ = osc.frequency().set_value_at_time(start_f, when);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(end_f, when + dur_sec);

            let _ = gain.gain().set_value_at_time(0.0001, when);
            let _ = gain
                .gain()
                .linear_ramp_to_value_at_time(peak_gain, when + 0.006);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, when + dur_sec);

            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(when);
            let _ = osc.stop_with_when(when + dur_sec + 0.02);
        }
    }

    /// Soft filtered aquatic swish for splashes or startled fish darts.
    fn schedule_water_swish(
        &mut self,
        ctx: &AudioContext,
        when: f64,
        duration: f32,
        peak_gain: f32,
    ) {
        let sample_rate = ctx.sample_rate();
        let len = (sample_rate * duration).max(256.0) as u32;
        let seed_init = self.noise_phase ^ 0x5C5C_7891;
        let _ = self.next_rand();

        if let Ok(buf) = ctx.create_buffer(1, len, sample_rate) {
            let mut data = vec![0.0_f32; len as usize];
            let mut seed = seed_init;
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
                let _ = filter
                    .frequency()
                    .exponential_ramp_to_value_at_time(1100.0, when + duration as f64 * 0.65);
                let _ = filter.q().set_value_at_time(1.8, when);

                let _ = gain.gain().set_value_at_time(peak_gain, when);

                let _ = src.connect_with_audio_node(&filter);
                let _ = filter.connect_with_audio_node(&gain);
                let _ = gain.connect_with_audio_node(&ctx.destination());
                let _ = src.start_with_when(when);
            }
        }
    }

    /// Distinct aquatic signature when the die settles on face 1..=6 and drops life into the pond.
    pub fn play_face_settle(&mut self, face: u8, _spawned_count: u8) {
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();

        match face {
            // Face 1: Playful plip-plop cascade of food pellets hitting the pond!
            1 => {
                let drops = [
                    (0.00, 380.0, 740.0),
                    (0.045, 440.0, 860.0),
                    (0.085, 340.0, 680.0),
                    (0.130, 520.0, 980.0),
                    (0.175, 480.0, 920.0),
                ];
                for &(dt, f0, f1) in &drops {
                    Self::schedule_bloop(&ctx, now + dt, f0, f1, 0.042, 0.085);
                }
            }
            // Face 2: Twin liquid koi splash bloops + warm marimba fifth.
            2 => {
                Self::schedule_bloop(&ctx, now, 260.0, 490.0, 0.050, 0.11);
                Self::schedule_bloop(&ctx, now + 0.065, 330.0, 620.0, 0.046, 0.11);
                Self::schedule_tone(
                    &ctx,
                    now + 0.02,
                    329.63,
                    0.036,
                    0.34,
                    OscillatorType::Sine,
                    1500.0,
                );
                Self::schedule_tone(
                    &ctx,
                    now + 0.08,
                    493.88,
                    0.032,
                    0.38,
                    OscillatorType::Sine,
                    1700.0,
                );
            }
            // Face 3: Three zippy, sprightly minnow water-drops!
            3 => {
                let notes = [587.33, 659.25, 880.00];
                for (i, &f) in notes.iter().enumerate() {
                    let t = now + (i as f64) * 0.042;
                    Self::schedule_bloop(&ctx, t, f * 0.72, f * 1.18, 0.034, 0.075);
                }
            }
            // Face 4: Warm hollow bamboo & water-lily harmonic chord.
            4 => {
                let notes = [293.66, 369.99, 440.00, 587.33];
                for (i, &f) in notes.iter().enumerate() {
                    Self::schedule_tone(
                        &ctx,
                        now + (i as f64) * 0.042,
                        f,
                        0.038,
                        0.40,
                        OscillatorType::Triangle,
                        1350.0,
                    );
                }
            }
            // Face 5: Jovial round wooden pond-turtle plunk + rising bubble bloop!
            5 => {
                Self::schedule_tone(
                    &ctx,
                    now,
                    196.00,
                    0.062,
                    0.24,
                    OscillatorType::Triangle,
                    780.0,
                );
                Self::schedule_bloop(&ctx, now + 0.045, 220.0, 440.0, 0.048, 0.12);
                Self::schedule_bloop(&ctx, now + 0.12, 360.0, 660.0, 0.032, 0.09);
            }
            // Face 6: Deep mysterious underwater temple-bell swell + royal food plops!
            6 => {
                self.schedule_water_swish(&ctx, now, 0.36, 0.032);
                Self::schedule_tone(&ctx, now, 146.83, 0.082, 1.15, OscillatorType::Sine, 620.0);
                Self::schedule_tone(
                    &ctx,
                    now + 0.02,
                    220.00,
                    0.052,
                    1.00,
                    OscillatorType::Triangle,
                    820.0,
                );
                Self::schedule_tone(
                    &ctx,
                    now + 0.06,
                    293.66,
                    0.042,
                    0.90,
                    OscillatorType::Sine,
                    1300.0,
                );
                Self::schedule_bloop(&ctx, now + 0.10, 420.0, 820.0, 0.034, 0.09);
                Self::schedule_bloop(&ctx, now + 0.16, 480.0, 920.0, 0.032, 0.09);
            }
            _ => {}
        }
    }

    /// Adorable bubbly water-chomp bloop when a pond creature snaps up a food pellet!
    pub fn play_food_eaten(&mut self, kind: CreatureKind, meals_eaten: u8) {
        let jitter = 0.93 + self.next_rand() * 0.14;
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
        let (f0, f1, vol) = match kind {
            CreatureKind::Minnow => (560.0, 1080.0, 0.028),
            CreatureKind::Koi => (360.0, 760.0, 0.036),
            CreatureKind::Turtle => (260.0, 560.0, 0.040),
            CreatureKind::Leviathan => (185.0, 420.0, 0.052),
        };
        let plump_shift = (1.0 - (meals_eaten.min(6) as f32) * 0.03).max(0.82);
        Self::schedule_bloop(
            &ctx,
            now,
            f0 * jitter * plump_shift,
            f1 * jitter * plump_shift,
            vol,
            0.085,
        );
    }

    /// Soft underwater flutter when nearby fish dart briefly away from a hard glass bounce.
    pub fn play_creature_startled(&mut self, count: u8) {
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
        let vol = (0.014 + (count.min(4) as f32) * 0.004).min(0.030);
        self.schedule_water_swish(&ctx, now, 0.18, vol);
    }

    /// Gentle shimmering aquatic chime as a Face-6 Grand Call Wave reaches pond inhabitants.
    pub fn play_pond_call_echo(&mut self, step: u8) {
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
        const NOTES: [f32; 8] = [
            440.00, 493.88, 587.33, 659.25, 739.99, 880.00, 987.77, 1174.66,
        ];
        let idx = (step.saturating_sub(1) as usize) % NOTES.len();
        Self::schedule_tone(
            &ctx,
            now,
            NOTES[idx],
            0.024,
            0.44,
            OscillatorType::Sine,
            2400.0,
        );
    }
}
