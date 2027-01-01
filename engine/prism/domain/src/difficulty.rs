//! How hard a city is, as saves have it: `difficulty`, absent at the usual level. `nextDifficulty` is
//! the level that a player chose, absent as long as the city stays at its level.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    /// Money does not run out, and nothing goes wrong by itself.
    Sandbox,
    Easy,
    #[default]
    Usual,
    Hard,
}

impl Difficulty {
    /// From the easiest to the hardest.
    pub const ALL: [Self; 4] = [Self::Sandbox, Self::Easy, Self::Usual, Self::Hard];

    pub fn is_usual(&self) -> bool {
        *self == Self::Usual
    }
}
