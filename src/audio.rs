use web_sys::{AudioContext, BiquadFilterType, OscillatorType};

use crate::world::CreatureKind;

/// Pure-Rust procedural Web Audio synthesizer for warm tactile glass-and-pond foley.
/// Lazily initializes on the first user gesture so browsers never complain about autoplay.
pub(crate) struct DieAudio {
    ctx: Option<AudioContext>,
    noise_phase: u32,
}

impl DieAudio {
    pub(crate) const fn new() -> Self {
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
    pub(crate) fn play_toss(&mut self, intensity: f32, spininess: f32) {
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

    /// Living water-skin tap knock + expanding ripple shimmer modulated by pond depth beneath the tap.
    pub(crate) fn play_table_tap(&mut self, depth_norm: f32) {
        let depth = depth_norm.clamp(0.0, 1.0);
        let pitch_jitter = 0.94 + self.next_rand() * 0.12;
        let depth_pitch = 1.0 - depth * 0.34;
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();

        // Warm hollow water-skin knock: higher over shallow pebbles, deeper cavern-ring over basins.
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sine);
            let _ = osc
                .frequency()
                .set_value_at_time(215.0 * depth_pitch * pitch_jitter, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(86.0 * depth_pitch * pitch_jitter, now + 0.095);

            let decay = 0.10 + f64::from(depth) * 0.09;
            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(0.068, now + 0.004);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + decay);

            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());
            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + decay + 0.02);
        }

        // Crisp subtle surface-tension shimmer overtone (softens & lowers in deep water).
        Self::schedule_tone(
            &ctx,
            now,
            (1380.0 - depth * 460.0) * pitch_jitter,
            0.020,
            0.075 + f64::from(depth) * 0.08,
            OscillatorType::Sine,
            3000.0 - depth * 1200.0,
        );

        // Delicate rising water-ripple bloop.
        Self::schedule_bloop(
            &ctx,
            now + 0.015,
            (325.0 - depth * 95.0) * pitch_jitter,
            (545.0 - depth * 140.0) * pitch_jitter,
            0.026,
            0.09 + f64::from(depth) * 0.04,
        );
    }

    /// Crisp skip in sunlit shallows morphing into a rounder, hollow resonant thrum over deep basins.
    pub(crate) fn play_impact(&mut self, intensity: f32, depth_norm: f32) {
        let intensity = intensity.clamp(0.08, 1.0);
        let depth = depth_norm.clamp(0.0, 1.0);
        let pitch_var = 0.88 + self.next_rand() * 0.26;
        let body_var = 0.90 + self.next_rand() * 0.20;
        let depth_pitch = 1.0 - depth * 0.32;

        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();

        // 1. Tactile die-on-water-skin contact click (crisp in shallows, silkier in deep basins).
        if let (Ok(osc), Ok(gain), Ok(filter)) = (
            ctx.create_oscillator(),
            ctx.create_gain(),
            ctx.create_biquad_filter(),
        ) {
            osc.set_type(OscillatorType::Triangle);
            let base_freq = (660.0 + intensity * 350.0) * depth_pitch * pitch_var;
            let _ = osc.frequency().set_value_at_time(base_freq, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(base_freq * 0.45, now + 0.032);

            filter.set_type(BiquadFilterType::Bandpass);
            let _ = filter
                .frequency()
                .set_value_at_time(base_freq * (1.45 - depth * 0.30), now);
            let _ = filter.q().set_value_at_time(2.5 + depth * 0.6, now);

            let vol = ((0.04 + intensity * 0.145) * (1.0 - depth * 0.22)).min(0.20);
            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(vol, now + 0.002);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + 0.040 + f64::from(depth) * 0.02);

            let _ = osc.connect_with_audio_node(&filter);
            let _ = filter.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + 0.07);
        }

        // 2. Delicate crystalline droplet overtone (warmer & longer resonance over deep basins).
        Self::schedule_tone(
            &ctx,
            now,
            (1560.0 - depth * 560.0 + intensity * 420.0) * pitch_var,
            (0.011 + intensity * 0.024).min(0.036),
            0.055 + f64::from(depth) * 0.095,
            OscillatorType::Sine,
            3600.0 - depth * 1500.0,
        );

        // 3. Resonant aqueous body thump (hollow cavern depth bloom when rolling over deep water!).
        if let (Ok(osc), Ok(gain)) = (ctx.create_oscillator(), ctx.create_gain()) {
            osc.set_type(OscillatorType::Sine);
            let start_f = (150.0 - depth * 46.0) * body_var;
            let end_f = (60.0 - depth * 18.0) * body_var;
            let decay = 0.075 + f64::from(depth) * 0.14;
            let _ = osc.frequency().set_value_at_time(start_f, now);
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(end_f, now + decay * 0.9);

            let vol = ((0.028 + intensity * 0.12) * (1.0 + depth * 0.25)).min(0.18);
            let _ = gain.gain().set_value_at_time(0.0001, now);
            let _ = gain.gain().linear_ramp_to_value_at_time(vol, now + 0.004);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, now + decay);

            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&ctx.destination());

            let _ = osc.start_with_when(now);
            let _ = osc.stop_with_when(now + decay + 0.02);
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
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "short foley buffer duration at audio sample rate is positive and bounded well under u32::MAX"
        )]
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
                    .exponential_ramp_to_value_at_time(1100.0, when + f64::from(duration) * 0.65);
                let _ = filter.q().set_value_at_time(1.8, when);

                let _ = gain.gain().set_value_at_time(peak_gain, when);

                let _ = src.connect_with_audio_node(&filter);
                let _ = filter.connect_with_audio_node(&gain);
                let _ = gain.connect_with_audio_node(&ctx.destination());
                let _ = src.start_with_when(when);
            }
        }
    }

    /// Distinct aquatic signature when the die settles on face 1..=6 and opens a portal transmission.
    #[expect(
        clippy::too_many_lines,
        reason = "pre-existing 6-face audio synthesizer dispatcher; slated for decomposition"
    )]
    pub(crate) fn play_face_settle(&mut self, face: u8, _effect_count: u8) {
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();

        match face {
            // Face 1 (Vermilion Offering): Playful plip-plop cascade of crumbs crossing the meniscus!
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
            // Face 2 (Twin Current): Flowing aquatic swish + twin opposing swirl bloops + breezy fifth.
            2 => {
                self.schedule_water_swish(&ctx, now, 0.34, 0.028);
                Self::schedule_bloop(&ctx, now + 0.01, 250.0, 500.0, 0.046, 0.12);
                Self::schedule_bloop(&ctx, now + 0.08, 340.0, 660.0, 0.042, 0.12);
                Self::schedule_tone(
                    &ctx,
                    now + 0.03,
                    329.63,
                    0.034,
                    0.42,
                    OscillatorType::Sine,
                    1500.0,
                );
                Self::schedule_tone(
                    &ctx,
                    now + 0.10,
                    493.88,
                    0.030,
                    0.46,
                    OscillatorType::Sine,
                    1750.0,
                );
            }
            // Face 3 (Ink Rain): Three sprightly glassy opening raindrops pattering onto the surface!
            3 => {
                let notes = [587.33, 659.25, 880.00];
                for (i, &f) in notes.iter().enumerate() {
                    let t = now + (i as f64) * 0.046;
                    Self::schedule_bloop(&ctx, t, f * 0.76, f * 1.22, 0.034, 0.072);
                }
            }
            // Face 4 (Sunbeam Hearth): Warm hollow bamboo & blooming water-lily harmonic chord.
            4 => {
                let notes = [293.66, 369.99, 440.00, 587.33];
                for (i, &f) in notes.iter().enumerate() {
                    Self::schedule_tone(
                        &ctx,
                        now + (i as f64) * 0.045,
                        f,
                        0.038,
                        0.52,
                        OscillatorType::Triangle,
                        1400.0,
                    );
                }
            }
            // Face 5 (Mirror Window): Glass-still crystalline harmonic breath clearing the deep!
            5 => {
                Self::schedule_tone(&ctx, now, 196.00, 0.052, 0.85, OscillatorType::Sine, 720.0);
                Self::schedule_tone(
                    &ctx,
                    now + 0.05,
                    587.33,
                    0.026,
                    0.95,
                    OscillatorType::Sine,
                    2200.0,
                );
                Self::schedule_tone(
                    &ctx,
                    now + 0.11,
                    880.00,
                    0.018,
                    1.05,
                    OscillatorType::Sine,
                    2800.0,
                );
            }
            // Face 6 (The Deep Bell): Deep solemn underwater temple-bell voice ringing into the abyss!
            6 => {
                self.schedule_water_swish(&ctx, now, 0.38, 0.030);
                Self::schedule_tone(&ctx, now, 146.83, 0.086, 1.45, OscillatorType::Sine, 580.0);
                Self::schedule_tone(
                    &ctx,
                    now + 0.025,
                    220.00,
                    0.052,
                    1.25,
                    OscillatorType::Triangle,
                    800.0,
                );
                Self::schedule_tone(
                    &ctx,
                    now + 0.07,
                    293.66,
                    0.040,
                    1.15,
                    OscillatorType::Sine,
                    1250.0,
                );
            }
            _ => {}
        }
    }

    /// Delicate glassy water-droplet plink during Face-3 Ink Rain.
    pub(crate) fn play_rain_drop(&mut self, pitch_norm: f32) {
        const SCALE: [f32; 5] = [587.33, 659.25, 739.99, 880.00, 987.77];
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "pitch_norm is clamped to [0.0, 0.999], yielding an index in 0..SCALE.len()"
        )]
        let idx =
            ((pitch_norm.clamp(0.0, 0.999) * SCALE.len() as f32) as usize).min(SCALE.len() - 1);
        let base = SCALE[idx];
        Self::schedule_bloop(&ctx, now, base * 0.82, base * 1.18, 0.017, 0.062);
    }

    /// Subtle cross-portal harmonic shimmer when rolling opposite faces (`1↔6`, `2↔5`, `3↔4`) in sequence.
    pub(crate) fn play_portal_resonance(&mut self, axis: u8) {
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
        let (f1, f2) = match axis {
            1 => (440.00, 659.25), // Offering ↔ Deep Bell: warm open fifth
            2 => (493.88, 739.99), // Twin Current ↔ Mirror Window: crystalline fifth
            _ => (587.33, 880.00), // Ink Rain ↔ Sunbeam Hearth: sunlit octave-fifth
        };
        Self::schedule_tone(
            &ctx,
            now + 0.14,
            f1,
            0.022,
            0.85,
            OscillatorType::Sine,
            2100.0,
        );
        Self::schedule_tone(
            &ctx,
            now + 0.22,
            f2,
            0.018,
            0.95,
            OscillatorType::Sine,
            2500.0,
        );
    }

    /// Soft liquid swell when a curious creature or rising Leviathan brushes beneath the resting die.
    pub(crate) fn play_under_surface_nudge(&mut self, is_leviathan: bool) {
        let jitter = 0.94 + self.next_rand() * 0.12;
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
        if is_leviathan {
            Self::schedule_bloop(&ctx, now, 88.0 * jitter, 142.0 * jitter, 0.042, 0.22);
            Self::schedule_tone(
                &ctx,
                now,
                110.0 * jitter,
                0.026,
                0.45,
                OscillatorType::Sine,
                420.0,
            );
        } else {
            Self::schedule_bloop(&ctx, now, 230.0 * jitter, 345.0 * jitter, 0.022, 0.095);
        }
    }

    /// Adorable bubbly water-chomp bloop when a pond creature snaps up a food pellet!
    pub(crate) fn play_food_eaten(&mut self, kind: CreatureKind, meals_eaten: u8) {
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
        let plump_shift = (1.0 - f32::from(meals_eaten.min(6)) * 0.03).max(0.82);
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
    pub(crate) fn play_creature_startled(&mut self, count: u8) {
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
        let vol = (0.014 + f32::from(count.min(4)) * 0.004).min(0.030);
        self.schedule_water_swish(&ctx, now, 0.18, vol);
    }

    /// Gentle shimmering aquatic chime as a Face-6 Deep Bell wave echoes back from pond inhabitants.
    pub(crate) fn play_pond_call_echo(&mut self, step: u8) {
        const NOTES: [f32; 8] = [
            440.00, 493.88, 587.33, 659.25, 739.99, 880.00, 987.77, 1174.66,
        ];
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();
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

    /// Deep serene harmonic chord + rising bubble cascade when a Spiral Basin Quiet Eye awakens.
    pub(crate) fn play_basin_awakened(&mut self) {
        let Some(ctx) = self.ensure_context().cloned() else {
            return;
        };
        let now = ctx.current_time();

        // Warm resonant underwater bell fifth + octave bloom (D3, A3, D4, F#4).
        Self::schedule_tone(&ctx, now, 146.83, 0.068, 2.2, OscillatorType::Sine, 520.0);
        Self::schedule_tone(
            &ctx,
            now + 0.09,
            220.00,
            0.048,
            1.9,
            OscillatorType::Sine,
            780.0,
        );
        Self::schedule_tone(
            &ctx,
            now + 0.22,
            293.66,
            0.036,
            1.7,
            OscillatorType::Triangle,
            1100.0,
        );
        Self::schedule_tone(
            &ctx,
            now + 0.38,
            369.99,
            0.026,
            1.5,
            OscillatorType::Sine,
            1450.0,
        );

        // Slow rising ring of crystal mineral bubbles from the sunken stone ring.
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
            Self::schedule_bloop(&ctx, now + delay, f0, f1, 0.026, 0.12);
        }
    }
}
