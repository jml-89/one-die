//! Flora and scenery: rooted habitats and the inert props scattered between them.

use alloc::vec::Vec;

use crate::entities::{EnvProp, PondHabitat, MAX_ENV_PROPS, MAX_HABITATS};

/// Everything rooted to the pond bed that is not a relic.
#[derive(Clone, Debug, PartialEq)]
pub struct Flora {
    pub habitats: Vec<PondHabitat>,
    pub env_props: Vec<EnvProp>,
}

impl Flora {
    /// A bare bed.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            habitats: Vec::with_capacity(MAX_HABITATS),
            env_props: Vec::with_capacity(MAX_ENV_PROPS),
        }
    }
}
