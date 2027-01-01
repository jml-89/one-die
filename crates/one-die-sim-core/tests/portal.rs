//! The portal rule: which face calls for which rite, and when two settles resonate.

use one_die_sim_core::{face_of_rite, rite_of_face, Portal, ResonanceAxis, Rite, Transmission};

/// Settles `face` through `portal`, expecting a transmission.
#[expect(
    clippy::expect_used,
    reason = "test helper: every caller passes a face in 1..=6"
)]
fn settle(portal: Portal, face: u8) -> (Portal, Transmission) {
    let (portal, sent) = portal.transmit(face);
    (portal, sent.expect("faces 1..=6 always transmit"))
}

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
    let (portal, first) = settle(Portal::default(), 3);
    assert_eq!(
        first.resonance, None,
        "the first settle has nothing to resonate with"
    );

    let (portal, second) = settle(portal, 4);
    assert_eq!(second.rite, Rite::Hearth);
    assert_eq!(second.resonance, Some(ResonanceAxis::RainHearth));

    let (portal, repeat) = settle(portal, 4);
    assert_eq!(repeat.resonance, None);
    let (portal, offering) = settle(portal, 1);
    assert_eq!(offering.resonance, None);
    let (portal, bell) = settle(portal, 6);
    assert_eq!(bell.resonance, Some(ResonanceAxis::OfferingDeepBell));
    assert!(bell.pushback_jolt > first.pushback_jolt);
    assert_eq!(portal.snapshot().last_rite, Some(Rite::DeepBell));
}

#[test]
fn an_invalid_face_transmits_nothing_and_is_not_remembered() {
    let remembering = Portal {
        last_rite: Some(Rite::Rain),
    };
    assert_eq!(remembering.transmit(0), (remembering, None));
    assert_eq!(remembering.transmit(7), (remembering, None));
}

#[test]
fn resonance_can_be_set_up_by_writing_the_portal_down() {
    // No need to settle a Rain first: the remembered rite is just a field.
    let primed = Portal {
        last_rite: Some(Rite::Rain),
    };
    let (_, sent) = settle(primed, 4);
    assert_eq!(sent.resonance, Some(ResonanceAxis::RainHearth));
}
