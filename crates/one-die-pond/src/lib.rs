//! Pond bounded context: the autonomous ecosystem and portal/mystery rules beneath the water-skin.
//!
//! The pond never depends on `one-die-die`, and does not know what a die face is: it sees a
//! [`Floater`] on its water-skin and is asked to perform [`Rite`]s. `one-die-sim` mediates, and
//! owns the rule that turns a settled face into a rite.
//!
//! This crate is a functional core. [`PondState`] is the pond's whole state as a plain value
//! with public fields, and every operation consumes a pond and returns the resulting pond
//! together with the [`PondEvent`]s it emitted. Nothing here holds state between calls.
//! Presentation still reads the pond only through the [`PondSnapshot`] that `one-die-sim`
//! publishes.
//!
//! The passes live in separate modules: `portal` (surface impacts and rites), `behavior`
//! (`15 Hz` decisions), `kinematics` (`60 Hz` integration), `tick` (which passes are due on a
//! given tick), `creatures`, `ambient`, and `population` (macro-cell streaming).

#![no_std]
#![forbid(unsafe_code)]
// `cargo clippy --all-targets` also builds this crate under the unit-test harness, which links
// `std`; its inherent float methods then shadow the `num_traits` ones imported for `no_std`.
#![cfg_attr(
    test,
    expect(
        unused_imports,
        reason = "std's inherent float methods shadow num_traits under the test harness"
    )
)]

extern crate alloc;

mod ambient;
mod behavior;
mod bubbles;
mod creatures;
mod entities;
mod events;
mod eye;
mod fields;
mod flora;
mod kinematics;
mod larder;
mod mood;
mod motes;
mod nudge;
mod population;
mod portal;
mod reliquary;
mod ripples;
mod rite;
mod shoal;
mod snapshot;
mod state;
mod tick;

pub use bubbles::Bubbles;
pub use entities::{
    CreatureKind, CreatureMood, DeepDrifter, EnvProp, EnvPropKind, FloraKind, FoodPellet, MoteKind,
    PondBubble, PondCreature, PondHabitat, PondRipple, RelicKind, SteeringIntent, SunkenRelic,
    WaterMote, GLASS_PANE_Y, LILY_PAD_Y, MAX_BUBBLES, MAX_CREATURES, MAX_CURIOUS_VISITORS,
    MAX_ENV_PROPS, MAX_HABITATS, MAX_MOTES, MAX_PELLETS, MAX_POND_RIPPLES, MAX_RELICS, POND_BED_Y,
    POND_CALL_MAX_AGE, POND_CALL_SPEED, RAIN_DURATION,
};
pub use events::PondEvent;
pub use eye::QuietEye;
pub use fields::RiteFields;
pub use flora::Flora;
pub use larder::Larder;
pub use mood::Mood;
pub use motes::Motes;
pub use nudge::UnderNudge;
pub use reliquary::Reliquary;
pub use ripples::Ripples;
pub use rite::{Floater, PassingWave, Rite, RiteCall};
pub use shoal::Shoal;
pub use snapshot::{CreatureSnapshot, HabitatSnapshot, PondSnapshot};
pub use state::PondState;
