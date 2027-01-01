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
pub(crate) struct Transmission {
    /// The rite the pond is asked to perform.
    pub(crate) rite: Rite,
    /// Set when this rite lies opposite the previous one on the die.
    pub(crate) resonance: Option<ResonanceAxis>,
    /// Momentary jolt the pond's answer sends back up into the die.
    pub(crate) pushback_jolt: f32,
}

/// Live portal state: remembers the last rite so opposite faces can resonate.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Portal {
    last_rite: Option<Rite>,
}

impl Portal {
    /// Translates a settled die `face` into what crosses the portal, remembering it for the
    /// next settle. Returns `None` (and remembers nothing) for a face outside `1..=6`.
    pub(crate) fn transmit(&mut self, face: u8) -> Option<Transmission> {
        let rite = rite_of_face(face)?;
        let opposite = rite_of_face(7 - face);
        let resonance =
            (self.last_rite.is_some() && self.last_rite == opposite).then(|| axis_of(rite));
        self.last_rite = Some(rite);
        Some(Transmission {
            rite,
            resonance,
            pushback_jolt: if rite == Rite::DeepBell { 0.55 } else { 0.22 },
        })
    }

    /// Captures the published, immutable view of the portal.
    pub(crate) const fn snapshot(self) -> PortalSnapshot {
        PortalSnapshot {
            last_rite: self.last_rite,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_and_rites_map_one_to_one() {
        for face in 1..=6u8 {
            let rite = rite_of_face(face).expect("faces 1..=6 each call for a rite");
            assert_eq!(face_of_rite(rite), face);
        }
        assert_eq!(rite_of_face(0), None);
        assert_eq!(rite_of_face(7), None);
    }

    #[test]
    fn only_opposite_faces_back_to_back_resonate() {
        let mut portal = Portal::default();
        let first = portal.transmit(3).expect("valid face");
        assert_eq!(
            first.resonance, None,
            "the first settle has nothing to resonate with"
        );

        let second = portal.transmit(4).expect("valid face");
        assert_eq!(second.rite, Rite::Hearth);
        assert_eq!(second.resonance, Some(ResonanceAxis::RainHearth));

        assert_eq!(portal.transmit(4).expect("valid face").resonance, None);
        assert_eq!(portal.transmit(1).expect("valid face").resonance, None);
        let bell = portal.transmit(6).expect("valid face");
        assert_eq!(bell.resonance, Some(ResonanceAxis::OfferingDeepBell));
        assert!(bell.pushback_jolt > first.pushback_jolt);
        assert_eq!(portal.snapshot().last_rite, Some(Rite::DeepBell));
    }
}
