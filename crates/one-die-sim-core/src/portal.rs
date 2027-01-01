//! The portal: the rule by which the die above speaks to the pond below.
//!
//! Neither context knows this rule. The die only reports which face it settled on; the pond
//! only knows how to perform a [`Rite`]. Which face calls for which rite, which rites resonate
//! with each other, and how hard the pond pushes back on the die all live here.

use one_die_pond::Rite;

/// A pair of rites carried by opposite die faces, which resonate when performed back to back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResonanceAxis {
    /// Faces `1` and `6`.
    OfferingDeepBell,
    /// Faces `2` and `5`.
    CurrentWindow,
    /// Faces `3` and `4`.
    RainHearth,
}

/// The rite called for by settling on die `face`, or `None` if `face` is not in `1..=6`.
#[must_use]
pub const fn rite_of_face(face: u8) -> Option<Rite> {
    match face {
        1 => Some(Rite::Offering),
        2 => Some(Rite::Current),
        3 => Some(Rite::Rain),
        4 => Some(Rite::Hearth),
        5 => Some(Rite::Window),
        6 => Some(Rite::DeepBell),
        _ => None,
    }
}

/// The die face (`1..=6`) whose settling calls for `rite`.
#[must_use]
pub const fn face_of_rite(rite: Rite) -> u8 {
    match rite {
        Rite::Offering => 1,
        Rite::Current => 2,
        Rite::Rain => 3,
        Rite::Hearth => 4,
        Rite::Window => 5,
        Rite::DeepBell => 6,
    }
}

/// The resonance axis `rite` lies on.
const fn axis_of(rite: Rite) -> ResonanceAxis {
    match rite {
        Rite::Offering | Rite::DeepBell => ResonanceAxis::OfferingDeepBell,
        Rite::Current | Rite::Window => ResonanceAxis::CurrentWindow,
        Rite::Rain | Rite::Hearth => ResonanceAxis::RainHearth,
    }
}

/// Immutable published view of the portal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalSnapshot {
    /// The rite most recently transmitted, or `None` before the first settle.
    pub last_rite: Option<Rite>,
}

/// What one settled face sends through the portal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transmission {
    /// The rite the pond is asked to perform.
    pub rite: Rite,
    /// Set when this rite lies opposite the previous one on the die.
    pub resonance: Option<ResonanceAxis>,
    /// Momentary jolt the pond's answer sends back up into the die.
    pub pushback_jolt: f32,
}

/// Portal state: remembers the last rite so opposite faces can resonate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Portal {
    /// The rite most recently transmitted, or `None` before the first settle.
    pub last_rite: Option<Rite>,
}

impl Portal {
    /// Translates a settled die `face` into what crosses the portal, returning the portal that
    /// remembers it for the next settle. A face outside `1..=6` transmits nothing and leaves
    /// the portal as it was.
    #[must_use]
    pub fn transmit(self, face: u8) -> (Self, Option<Transmission>) {
        let Some(rite) = rite_of_face(face) else {
            return (self, None);
        };
        let opposite = rite_of_face(7 - face);
        let resonance =
            (self.last_rite.is_some() && self.last_rite == opposite).then(|| axis_of(rite));
        (
            Self {
                last_rite: Some(rite),
            },
            Some(Transmission {
                rite,
                resonance,
                pushback_jolt: if rite == Rite::DeepBell { 0.55 } else { 0.22 },
            }),
        )
    }

    /// Captures the published, immutable view of the portal.
    #[must_use]
    pub const fn snapshot(self) -> PortalSnapshot {
        PortalSnapshot {
            last_rite: self.last_rite,
        }
    }
}
