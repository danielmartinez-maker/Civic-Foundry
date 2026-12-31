//! What people say about districts, as saves have it: `reputations`, absent as long as
//! nobody says anything.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// By the names of the districts, from -1 to 1. Those with 0 are left out. Nothing is
/// checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SavedReputations(pub BTreeMap<String, f64>);
