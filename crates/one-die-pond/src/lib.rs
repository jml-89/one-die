//! Pond bounded context: the autonomous ecosystem and portal/mystery rules beneath the water-skin.
//!
//! Other contexts drive the pond through [`PondState`]'s methods, hear it through
//! [`PondEvent`]s, and read it only through the immutable [`PondSnapshot`]; the live state
//! itself is private. The pond never depends on `one-die-die`, and does not know what a die
//! face is: it sees a [`Floater`] on its water-skin and is asked to perform [`Rite`]s.
//! `one-die-sim` mediates, and owns the rule that turns a settled face into a rite.
//!
//! Internally the aggregate is one [`PondState`] whose passes live in separate modules:
//! `portal` (surface impacts and rites), `behavior` (`15 Hz` decisions), `kinematics` (`60 Hz`
//! integration), `creatures`, `ambient`, and `population` (macro-cell streaming).

mod ambient;
mod behavior;
mod creatures;
mod entities;
mod events;
mod kinematics;
mod population;
mod portal;
mod rite;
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
pub use events::PondEvent;
pub use rite::{Floater, PassingWave, Rite, RiteCall};
pub use snapshot::{CreatureSnapshot, HabitatSnapshot, PondSnapshot};
pub use state::PondState;
