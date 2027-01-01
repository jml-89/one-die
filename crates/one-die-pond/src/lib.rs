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
//! # How the pond is divided
//!
//! The pond is one bounded context made of small parts, and each module is one of three kinds
//! (declared in `architecture.toml` and checked by `make arch`):
//!
//! - **Vocabulary** (`entities`, `events`, `rite`, `waters`, `chance`, `math`): the words the
//!   whole pond shares. `waters` holds what parts hand to one another: a [`Stir`] of the
//!   water, a [`Glow`], the [`Sweep`] of a passing wave, a [`BubbleSeed`] or [`RippleSeed`]
//!   to be released.
//! - **Bounded parts** (`shoal`, `larder`, `flora`, `reliquary`, `eye`, `drifter`, `fields`,
//!   `mood`, `bubbles`, `ripples`, `motes`, `nudge`): each owns one piece of [`PondState`]
//!   and every rule about it, as operations that take the value and return the next one. A
//!   part may name vocabulary and nothing else; it cannot see a sibling. What it needs from
//!   the rest of the pond it asks for itself, as a value or closure in its own signature (the
//!   shoal's [`Surroundings`], the motes' `stir_at`), and what it wants done elsewhere it
//!   returns (the shoal's [`Swim`]).
//! - **Mediators** (`state`, `tick`, `behavior`, `kinematics`, `rites`, `population`,
//!   `snapshot`): the only modules that see more than one part. They hold no rules about any
//!   single part; they carry one part's output to the parts it concerns, in a fixed order.
//!
//! Two parts that turn out to be one thing can be melted together by making one a submodule
//! of the other. A part that grows too heavy shows it in its own file.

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

mod behavior;
mod bubbles;
mod chance;
mod drifter;
mod entities;
mod events;
mod eye;
mod fields;
mod flora;
mod kinematics;
mod larder;
mod math;
mod mood;
mod motes;
mod nudge;
mod population;
mod reliquary;
mod ripples;
mod rite;
mod rites;
mod shoal;
mod snapshot;
mod state;
mod tick;
mod waters;

pub use bubbles::Bubbles;
pub use chance::Lcg;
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
pub use reliquary::{Reliquary, SonarReply};
pub use ripples::{RippleFront, Ripples};
pub use rite::{Floater, PassingWave, Rite, RiteCall};
pub use shoal::{CallAnswer, Nudge, Shoal, Surroundings, Swim};
pub use snapshot::{CreatureSnapshot, HabitatSnapshot, PondSnapshot};
pub use state::PondState;
pub use waters::{BubbleSeed, Glow, RippleSeed, Stir, Sweep};
