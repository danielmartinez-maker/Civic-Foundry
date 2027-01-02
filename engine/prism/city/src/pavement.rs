//! How traffic wears streets down.

use crate::Invalid;
use std::collections::BTreeMap;

use prism_domain::js_math::round;
use prism_domain::obstructions::SavedWear;
use serde::Serialize;

use crate::congestion::Congestion;
use crate::network::Network;
use crate::weather::wetness;

const TICKS_PER_WEAR: u64 = 50;
/// Wear counts in this many parts.
const WHOLE: f64 = 10_000.0;
const MOST_WEAR: u32 = 6_000;
const MOST_WEAR_AT_ONCE: f64 = 120.0;

/// What it would take to make the streets at a cell as new.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resurfacing {
    /// Of the worst one, up to 1.
    pub condition: f64,
    pub linked_segments: usize,
    pub worn_segments: usize,
    pub cost: u32,
}

/// The wear of streets by the cells at their ends, the lower one first. The others are
/// as new.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pavement(BTreeMap<[usize; 2], u32>);

impl Pavement {
    pub fn load(saved: &[SavedWear], network: &Network) -> Result<Self, Invalid> {
        let mut wear = BTreeMap::new();
        for row in saved {
            let way = network.segment_way(&row.segment_id);
            let street = street(network, way.ok_or(Invalid("obstructions"))?);
            let is_possible = (1..=MOST_WEAR).contains(&row.wear_basis_points);
            if !is_possible || wear.insert(street, row.wear_basis_points).is_some() {
                return Err(Invalid("obstructions"));
            }
        }
        Ok(Self(wear))
    }

    /// As a save has it, in the order of the names.
    pub fn saved(&self, network: &Network) -> Vec<SavedWear> {
        let row = |(&street, &wear): (&[usize; 2], &u32)| {
            Some(SavedWear {
                segment_id: network.segment_name(network.way_through(street)?),
                wear_basis_points: wear,
            })
        };
        let mut rows: Vec<_> = self.0.iter().filter_map(row).collect();
        rows.sort_by(|a, b| a.segment_id.cmp(&b.segment_id));
        rows
    }

    pub(crate) fn is_wear_due(tick: u64) -> bool {
        tick != 0 && tick.is_multiple_of(TICKS_PER_WEAR)
    }

    /// Lets the traffic on each carriageway wear the streets, when `is_wear_due`. Rain makes it
    /// worse.
    pub(crate) fn wear(&mut self, network: &Network, traffic: &[Congestion], seed: u32, tick: u64) {
        let rain = 1.0 + wetness(seed, tick) * 0.75;
        for (at, ways) in traffic.chunks(2).enumerate() {
            let loads = ways
                .iter()
                .map(|way| round(f64::min(200.0, way.weighted_vehicles) * 10.0));
            let load: f64 = loads.sum();
            if load > 0.0 {
                let more = round(load * rain / 10.0).clamp(1.0, MOST_WEAR_AT_ONCE);
                let wear = self.0.entry(street(network, at * 2)).or_default();
                *wear = MOST_WEAR.min(*wear + more as u32);
            }
        }
    }

    /// The state of the street of a carriageway, up to 1.
    pub fn condition(&self, network: &Network, way: usize) -> f64 {
        condition(self.0.get(&street(network, way)).copied().unwrap_or(0))
    }

    /// `None` if no streets begin at the cell.
    pub fn resurfacing(&self, network: &Network, cell: usize) -> Option<Resurfacing> {
        let leaving = network.leaving(network.junction_at(cell)?);
        let wear = leaving
            .iter()
            .filter_map(|&way| self.0.get(&street(network, way)));
        let worst = wear.clone().max().copied().unwrap_or(0);
        (!leaving.is_empty()).then(|| Resurfacing {
            condition: condition(worst),
            linked_segments: leaving.len(),
            worn_segments: wear.clone().count(),
            cost: wear.map(|wear| wear.div_ceil(10)).sum(),
        })
    }

    /// Makes the streets at a cell as new.
    pub(crate) fn resurface(&mut self, cell: usize) {
        self.0.retain(|ends, _| !ends.contains(&cell));
    }

    /// Forgets streets that are gone.
    pub(crate) fn follow_roads(&mut self, network: &Network) {
        self.0
            .retain(|&ends, _| network.way_through(ends).is_some());
    }
}

fn street(network: &Network, way: usize) -> [usize; 2] {
    let mut ends = network.ends_of(way);
    ends.sort_unstable();
    ends
}

fn condition(wear: u32) -> f64 {
    (WHOLE - f64::from(wear)) / WHOLE
}

#[cfg(test)]
mod bridge_upkeep_tests {
    use super::*;
    use crate::roads::{RoadKind, Roads};

    #[test]
    fn bridge_span_repairs_unique_deck_and_ramps_only() {
        // Four connected links: 0--1--2--3--4. Cells 1 and 2 are bridge deck.
        let roads = Roads::from_cells(vec![Some(RoadKind::Local); 5]);
        let network = Network::build(&roads, 5);
        let mut pavement = Pavement(BTreeMap::from([
            ([0, 1], 101),
            ([1, 2], 200),
            ([2, 3], 349),
            ([3, 4], 700),
        ]));
        let water = |at| matches!(at, 1 | 2);
        let quote = pavement.bridge_span(&network, 1, water).unwrap();
        assert_eq!(quote.deck_cells, 2);
        assert_eq!(quote.linked_segments, 3);
        assert_eq!(quote.worn_segments, 3);
        assert_eq!(quote.cost, 66);
        assert_eq!(quote.condition, condition(349));
        assert_eq!(pavement.bridge_span(&network, 2, water), Ok(quote.clone()));
        assert!(pavement.bridge_span(&network, 3, water).is_err());
        pavement.resurface_bridge_span(&quote);
        assert_eq!(pavement.0, BTreeMap::from([([3, 4], 700)]));
        assert_eq!(pavement.bridge_span(&network, 1, water).unwrap().cost, 0);
    }

    #[test]
    fn bridge_span_is_bounded() {
        let roads = Roads::from_cells(vec![Some(RoadKind::Local); 33]);
        let network = Network::build(&roads, 33);
        let pavement = Pavement::default();
        assert!(pavement.bridge_span(&network, 0, |_| true).is_err());
    }
}
