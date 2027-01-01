//! Pond bounded context: the autonomous ecosystem and portal/mystery rules beneath the water-skin.
//!
//! Other contexts drive the pond through [`WorldState`]'s methods, hear it through
//! [`WorldEvent`]s, and read it only through the immutable [`WorldSnapshot`]; the live state
//! itself is private. The pond never depends on `one-die-die`: `one-die-sim` mediates.
//!
//! Internally the aggregate is one [`WorldState`] whose passes live in separate modules:
//! `portal` (die impacts/settles), `behavior` (`15 Hz` decisions), `kinematics` (`60 Hz`
//! integration), `creatures`, `ambient`, and `population` (macro-cell streaming).

mod ambient;
mod behavior;
mod creatures;
mod entities;
mod events;
mod kinematics;
mod population;
mod portal;
mod snapshot;
mod state;
#[cfg(test)]
mod tests;

pub use entities::{
    CreatureKind, CreatureMood, DeepDrifter, EnvProp, EnvPropKind, FloraKind, FoodPellet, MoteKind,
    PondBubble, PondRipple, RelicKind, SunkenRelic, WaterMote, GLASS_PANE_Y, LILY_PAD_Y,
    MAX_BUBBLES, MAX_CREATURES, MAX_ENV_PROPS, MAX_HABITATS, MAX_MOTES, MAX_PELLETS,
    MAX_POND_RIPPLES, MAX_RELICS, POND_BED_Y, POND_CALL_MAX_AGE, POND_CALL_SPEED, RAIN_DURATION,
};
pub use events::WorldEvent;
pub use snapshot::{CreatureSnapshot, HabitatSnapshot, WorldSnapshot};
pub use state::WorldState;
