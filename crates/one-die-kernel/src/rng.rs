//! Deterministic, explicitly seeded pseudo-random number generator.

/// Deterministic `SplitMix64` PRNG seeded explicitly by the caller (never pulls host entropy).
///
/// The generator is a plain value: every draw consumes it and returns the draw together with
/// the generator to use next, so randomness is threaded through state like any other datum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Creates a deterministic PRNG from a caller-provided 64-bit seed.
    #[must_use]
    pub const fn from_seed(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    /// Draws 64 uniform bits.
    #[must_use]
    pub const fn next_u64(self) -> (u64, Self) {
        let state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31), Self { state })
    }

    /// Draws a uniform float in `[0.0, 1.0)`.
    #[must_use]
    pub const fn next_f32(self) -> (f32, Self) {
        let (bits, next) = self.next_u64();
        (((bits >> 40) as f32) / ((1u32 << 24) as f32), next)
    }

    /// Draws a uniform float in `[min, max)`.
    #[must_use]
    pub const fn range(self, min: f32, max: f32) -> (f32, Self) {
        let (unit, next) = self.next_f32();
        (min + (max - min) * unit, next)
    }
}
