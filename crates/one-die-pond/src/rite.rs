//! Rites: the pond's inbound command vocabulary for what the portal above can ask of it.

use glam::{Vec2, Vec3};

/// One of the six things the portal can ask of the pond.
///
/// The pond does not know which die face calls for which rite, nor which rites resonate with
/// each other: those rules belong to whoever mediates between the pond and the die.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rite {
    /// Drop a cluster of food and wake nearby creatures.
    Offering,
    /// Open a twin current that carries creatures, flora, and the floater along a heading.
    Current,
    /// Begin a shower of ink rain on the water-skin.
    Rain,
    /// Light a warm lantern hearth that flora and swimmers bask in.
    Hearth,
    /// Open a calm mirror window that invites a few curious observers.
    Window,
    /// Ring the deep bell: a sonar call that summons the deep and sounds out relics.
    DeepBell,
}

impl Rite {
    /// Every rite, in a stable order.
    pub const ALL: [Self; 6] = [
        Self::Offering,
        Self::Current,
        Self::Rain,
        Self::Hearth,
        Self::Window,
        Self::DeepBell,
    ];
}

/// A request to perform one [`Rite`] at a place on the water-skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiteCall {
    /// Which rite to perform.
    pub rite: Rite,
    /// Whether this rite resonates with the one performed before it, which strengthens its
    /// effect and can awaken a nearby relic regardless of its attunement.
    pub resonant: bool,
    /// World-space position of the floater the rite is performed through.
    pub at: Vec3,
    /// Yaw of the floater in radians, used to orient directional effects.
    pub yaw: f32,
    /// Last significant horizontal heading of the floater (need not be normalized).
    pub heading: Vec2,
}

/// The pond's view of whatever rests on, or tumbles over, the water-skin above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floater {
    /// World-space center of the floater.
    pub position: Vec3,
    /// Whether it has come to rest on the water-skin.
    pub resting: bool,
    /// Linear speed in world units per second.
    pub speed: f32,
}

/// The crest of a wave travelling across the water-skin above the pond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassingWave {
    /// Where on the water-skin the wave was launched from.
    pub origin_xz: Vec2,
    /// Seconds since launch.
    pub age: f32,
    /// Crest speed in world units per second; the crest radius is `age * speed`.
    pub speed: f32,
}

impl Floater {
    /// Horizontal position of the floater on the water-skin.
    #[must_use]
    pub const fn xz(self) -> Vec2 {
        Vec2::new(self.position.x, self.position.z)
    }
}
