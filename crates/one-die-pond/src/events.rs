//! Events the pond publishes to the rest of the simulation.

use crate::entities::CreatureKind;
use crate::rite::Rite;

/// Pond ecosystem & portal events emitted for presentation and audio synthesis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PondEvent {
    /// A rite called for through the portal has been performed.
    RitePerformed {
        rite: Rite,
        /// Context-sensitive count (e.g. pellets dropped, bloomed habitats, echoed/stirred neighbors).
        effect_count: u8,
    },
    /// A creature ate a pellet. Emitted for every meal; listeners throttle as they see fit.
    FoodEaten {
        kind: CreatureKind,
        meals_eaten: u8,
    },
    /// A surface impact startled `count` creatures.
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
    /// Emitted every time a curious creature or rising Leviathan brushes the underside of the
    /// resting floater, which can be many times a second while it lingers.
    UnderSurfaceNudge {
        is_leviathan: bool,
    },
    /// Emitted when the player lets the die rest calmly inside a Spiral Basin's Quiet Eye.
    BasinAwakened,
    /// Emitted when the Deep Bell sonar sweeps across a Sunken Relic and receives a hollow stone chime reply.
    RelicSonarReply {
        attuned_rite: Rite,
    },
    /// Emitted when a dormant Sunken Relic awakens through portal harmony or calm vigil.
    RelicAwakened {
        total_awakened: u8,
    },
    /// Emitted softly when an unseen colossal Deep Drifter glides silently across the abyssal bed beneath a calm die.
    DeepPresence,
}
