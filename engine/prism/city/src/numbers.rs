//! What facilities, streets and vehicles cost and can do, from `content/numbers.json`. Mods
//! cannot change it.

use std::sync::LazyLock;

use serde::Deserialize;

use crate::roads::RoadKind;
use crate::services::ServiceType;
use crate::transit::modes::{DepotDefinition, ModeDefinition, StopDefinition};
use crate::utilities::UtilityKind;

/// Each list has all kinds, in the order in which the code has them.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(bound(deserialize = "'de: 'static"))]
pub(crate) struct Numbers {
    pub services: [ServiceType; 8],
    pub utilities: [UtilityNumbers; 3],
    pub roads: [RoadNumbers; 3],
    pub modes: [ModeDefinition; 4],
    pub stops: [StopDefinition; 2],
    pub depots: [DepotDefinition; 2],
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct UtilityNumbers {
    kind: UtilityKind,
    pub construction_cost: f64,
    pub operating_cost: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RoadNumbers {
    kind: RoadKind,
    pub cells_per_second: f64,
    /// Going one way.
    pub lanes: u32,
    /// Travelers that one lets through in a minute.
    pub lane_capacity: f64,
    pub cost_per_cell: f64,
}

impl Numbers {
    pub fn get() -> &'static Self {
        static NUMBERS: LazyLock<Numbers> = LazyLock::new(|| {
            let numbers = serde_json::from_str(include_str!("../content/numbers.json"));
            let numbers: Numbers = numbers.expect("the game's own file can be read");
            assert!(numbers.is_in_order(), "a kind is missing or misplaced");
            numbers
        });
        &NUMBERS
    }

    fn is_in_order(&self) -> bool {
        let services = self.services.iter().map(|it| it.kind as usize - 1);
        let utilities = self.utilities.iter().map(|it| it.kind as usize - 1);
        let roads = self.roads.iter().map(|it| it.kind as usize - 1);
        let modes = self.modes.iter().map(|it| it.mode as usize);
        let stops = self.stops.iter().map(|it| it.kind as usize);
        let depots = self.depots.iter().map(|it| it.kind as usize);
        services.eq(0..8)
            && utilities.eq(0..3)
            && roads.eq(0..3)
            && modes.eq(0..4)
            && stops.eq(0..2)
            && depots.eq(0..2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balance_constants_come_from_definition_files() {
        let text = include_str!("../content/numbers.json");
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let clinic = crate::services::ServiceKind::Clinic.definition();
        assert_eq!(file["services"][2]["capacity"], clinic.capacity);
        let metro = file["modes"][3]["capacity"].as_u64();
        let mode = crate::transit::modes::mode(prism_domain::transit::TransitMode::Metro);
        assert_eq!(metro, Some(mode.capacity));
        assert_eq!(file["roads"][1]["lanes"], RoadKind::Collector.lanes());
        let water = UtilityKind::Water.operating_cost();
        assert_eq!(file["utilities"][1]["operatingCost"], water);
    }
}
