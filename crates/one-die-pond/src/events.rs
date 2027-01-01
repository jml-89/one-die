//! Events the pond publishes to the rest of the simulation.

use crate::entities::CreatureKind;

/// Pond ecosystem & portal events emitted for presentation and audio synthesis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WorldEvent {
    FaceSettled {
        face: u8,
        /// Context-sensitive count (e.g. pellets dropped, bloomed habitats, echoed/stirred neighbors).
        effect_count: u8,
    },
    FoodEaten {
        kind: CreatureKind,
        meals_eaten: u8,
    },
    CreatureStartled {
        count: u8,
    },
    PondCallEcho {
        step: u8,
    },
    /// Emitted when a delicate Face-3 Ink Rain droplet strikes the water-skin.
    RainDrop {
        pitch_norm: f32,
    },
    /// Emitted when rolling the opposite face (`prev + face == 7`) sparks cross-portal harmony:
    /// `axis`: `1` = Offering<->Deep Bell (`1<->6`), `2` = Current<->Window (`2<->5`),
    /// `3` = Rain<->Hearth (`3<->4`).
    PortalResonance {
        axis: u8,
    },
    /// Emitted when a curious creature or rising Leviathan gently brushes the underside of the resting die.
    UnderSurfaceNudge {
        is_leviathan: bool,
    },
    /// Emitted when the player lets the die rest calmly inside a Spiral Basin's Quiet Eye.
    BasinAwakened,
    /// Emitted when Face-6's Deep Bell sonar sweeps across a Sunken Relic and receives a hollow stone chime reply.
    RelicSonarReply {
        attuned_face: u8,
    },
    /// Emitted when a dormant Sunken Relic awakens through die harmony or calm vigil.
    RelicAwakened {
        total_awakened: u8,
    },
    /// Emitted softly when an unseen colossal Deep Drifter glides silently across the abyssal bed beneath a calm die.
    DeepPresence,
}
