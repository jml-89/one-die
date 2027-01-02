//! The pond's own deterministic generator, carried in the pond's state as a plain value.

/// A linear congruential generator: the pond's single stream of chance.
///
/// Every draw anywhere beneath the water-skin advances this one stream, so the order in which
/// the pond's parts draw from it is part of the pond's behaviour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lcg {
    pub state: u64,
}

impl Lcg {
    /// Seed used when a pond is created without one, or with a seed of zero.
    pub const DEFAULT_SEED: u64 = 0x51A7_9E37_4B2C_1D0F;

    /// A generator started from `seed` (zero selects [`Self::DEFAULT_SEED`]).
    #[must_use]
    pub const fn from_seed(seed: u64) -> Self {
        Self {
            state: if seed == 0 { Self::DEFAULT_SEED } else { seed },
        }
    }

    /// Draws a float in `[0, 1)` and the generator that follows.
    #[must_use]
    pub const fn drawn(self) -> (f32, Self) {
        let state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (
            ((state >> 40) as f32) / ((1u32 << 24) as f32),
            Self { state },
        )
    }

    /// Draws a float in `[0, 1)`, advancing this generator in place.
    pub(crate) const fn next_f32(&mut self) -> f32 {
        let (value, next) = self.drawn();
        *self = next;
        value
    }

    /// Draws a float in `[min, max)`, advancing this generator in place.
    pub(crate) const fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}
