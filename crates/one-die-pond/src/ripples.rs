//! Ripples spreading beneath the water-skin, in a fixed ring of slots.

use alloc::vec::Vec;

use crate::entities::{PondRipple, MAX_POND_RIPPLES};
use crate::waters::{RippleSeed, Sweep};

/// The pond's ripples, Deep Bell call waves included.
#[derive(Clone, Debug, PartialEq)]
pub struct Ripples {
    pub slots: [PondRipple; MAX_POND_RIPPLES],
    /// Slot the next ripple is written to; the oldest is overwritten.
    pub cursor: usize,
}

impl Ripples {
    /// Still water.
    #[must_use]
    pub fn none() -> Self {
        Self {
            slots: [PondRipple::default(); MAX_POND_RIPPLES],
            cursor: 0,
        }
    }
}

/// One ripple's advance through a single step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleFront {
    /// Which slot the ripple occupies.
    pub slot: usize,
    /// `0` plain ring, `1` feeding ring, `2` Deep Bell call wave.
    pub kind: u8,
    /// The ring it swept through during the step.
    pub sweep: Sweep,
}

impl Ripples {
    /// Starts a ripple in the next slot.
    pub(crate) const fn spawn(&mut self, seed: RippleSeed) {
        let slot = self.cursor;
        self.cursor = (self.cursor + 1) % MAX_POND_RIPPLES;
        self.slots[slot] = PondRipple {
            origin_xz: seed.origin_xz,
            age: 0.0,
            max_age: seed.max_age,
            speed: seed.speed,
            strength: seed.strength,
            kind: seed.kind,
            prev_radius: 0.0,
            echo_count: 0,
            active: true,
        };
    }

    /// The ripples after starting one more.
    #[must_use]
    pub const fn with_ripple(mut self, seed: RippleSeed) -> Self {
        self.spawn(seed);
        self
    }

    /// Lets every ripple spread for `dt` seconds, retiring those that have run their course.
    /// Returns the ring each live ripple swept through, in slot order.
    #[must_use]
    pub fn spread(mut self, dt: f32) -> (Self, Vec<RippleFront>) {
        let mut fronts = Vec::new();
        for (slot, rip) in self.slots.iter_mut().enumerate() {
            if !rip.active {
                continue;
            }
            rip.age += dt;
            let cur_r = rip.age * rip.speed;
            let prev_r = rip.prev_radius;
            rip.prev_radius = cur_r;
            fronts.push(RippleFront {
                slot,
                kind: rip.kind,
                sweep: Sweep {
                    origin_xz: rip.origin_xz,
                    from_radius: prev_r,
                    to_radius: cur_r,
                },
            });
            if rip.age >= rip.max_age {
                rip.active = false;
            }
        }
        (self, fronts)
    }

    /// Counts one more echo answering the call wave in `slot`, up to eight. Returns the
    /// ripples and the echo's ordinal, or `None` once the wave has had its eight.
    #[must_use]
    pub const fn echoed(mut self, slot: usize) -> (Self, Option<u8>) {
        let rip = &mut self.slots[slot];
        if rip.echo_count < 8 {
            rip.echo_count += 1;
            let step = rip.echo_count;
            (self, Some(step))
        } else {
            (self, None)
        }
    }
}
