//! Places on roads where cars pay.
//!
//! Private cars pay each time they leave a road cell with a toll point. Trucks, transit and
//! service vehicles do not.

use std::collections::BTreeSet;

use prism_domain::tolls::SavedTolls;
use prism_world::drainage::Grid;

use crate::lots::{lot_cell, lot_id};
use crate::network::Network;
use crate::roads::RoadKind;

/// What it costs to set up a toll point.
pub const TOLL_POINT_COST: f64 = 1_500.0;
const USUAL_RATE: f64 = 2.0;
const MOST_RATE: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TollRefusal {
    NoRoad,
    InsufficientFunds,
}

/// A rate that is not above zero, or too high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTollRate;

/// Saved points that are not on roads or are there twice, or amounts that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTolls;

#[derive(Clone, Debug, PartialEq)]
pub struct Tolls {
    /// Cells.
    points: BTreeSet<usize>,
    /// What each traveler in a car pays at a point.
    rate: f64,
    /// What the treasury has not got yet.
    collected: f64,
}

impl Default for Tolls {
    fn default() -> Self {
        Self {
            points: BTreeSet::new(),
            rate: USUAL_RATE,
            collected: 0.0,
        }
    }
}

impl Tolls {
    pub(crate) fn load(
        saved: Option<SavedTolls>,
        grid: &Grid,
        roads: &[Option<RoadKind>],
    ) -> Result<Self, InvalidTolls> {
        let mut tolls = Self::default();
        let Some(saved) = saved else {
            return Ok(tolls);
        };
        tolls.set_rate(saved.rate).map_err(|_| InvalidTolls)?;
        for name in saved.points {
            let cell = lot_cell(&format!("lot:{name}"), grid).ok_or(InvalidTolls)?;
            if roads[cell].is_none() || !tolls.points.insert(cell) {
                return Err(InvalidTolls);
            }
        }
        if !saved.collected.is_finite() || saved.collected < 0.0 {
            return Err(InvalidTolls);
        }
        tolls.collected = saved.collected;
        Ok(tolls)
    }

    /// Nothing if the city never had tolls.
    pub(crate) fn saved(&self, map_width: usize) -> Option<SavedTolls> {
        if *self == Self::default() {
            return None;
        }
        let points = self.points.iter();
        let points = points.map(|&cell| lot_id(cell, map_width)["lot:".len()..].to_owned());
        Some(SavedTolls {
            points: points.collect(),
            rate: self.rate,
            collected: self.collected,
        })
    }

    pub fn is_at(&self, cell: usize) -> bool {
        self.points.contains(&cell)
    }

    /// The cells with toll points, in their order.
    pub fn points(&self) -> impl Iterator<Item = usize> {
        self.points.iter().copied()
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// What cars paid since the treasury last got it.
    pub fn collected(&self) -> f64 {
        self.collected
    }

    pub(crate) fn set_rate(&mut self, rate: f64) -> Result<(), InvalidTollRate> {
        if !(rate > 0.0 && rate <= MOST_RATE) {
            return Err(InvalidTollRate);
        }
        self.rate = rate;
        Ok(())
    }

    /// Adds a point, or removes the one that is there. Returns whether there is one now.
    pub(crate) fn toggle(&mut self, cell: usize) -> bool {
        !self.points.remove(&cell) && self.points.insert(cell)
    }

    /// Forgets points whose road is gone.
    pub(crate) fn follow_roads(&mut self, roads: &[Option<RoadKind>]) {
        self.points.retain(|&cell| roads[cell].is_some());
    }

    /// What each traveler pays at the end of each carriageway. Empty without tolls.
    pub(crate) fn prices(&self, network: &Network) -> Vec<f64> {
        if self.points.is_empty() {
            return Vec::new();
        }
        let ways = 0..network.carriageways().len();
        let price = |way| f64::from(u8::from(self.is_at(network.ends_of(way)[1]))) * self.rate;
        ways.map(price).collect()
    }

    pub(crate) fn collect(&mut self, amount: f64) {
        self.collected += amount;
    }

    /// Hands over what cars paid.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.collected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;

    #[test]
    fn saves_only_have_tolls_that_can_be() {
        let grid = Grid {
            width: 3,
            height: 1,
        };
        let roads = [Some(RoadKind::Local), Some(RoadKind::Local), None];
        let load = |points: &[&str], rate, collected| {
            let points = points.iter().map(|&it| it.to_owned()).collect();
            let saved = SavedTolls {
                points,
                rate,
                collected,
            };
            Tolls::load(Some(saved.clone()), &grid, &roads).map(|tolls| (tolls, saved))
        };
        let (tolls, saved) = load(&["0,0", "1,0"], 3.0, 4.5).unwrap();
        assert_eq!(tolls.saved(3), Some(saved));
        assert_eq!(Tolls::default().saved(3), None);
        for points in [&["2,0"][..], &["3,0"], &["0,0", "0,0"], &["00,0"], &["x"]] {
            assert_eq!(load(points, 3.0, 0.0), Err(InvalidTolls), "{points:?}");
        }
        for (rate, collected) in [(0.0, 0.0), (21.0, 0.0), (f64::NAN, 0.0), (1.0, -1.0)] {
            assert_eq!(load(&[], rate, collected), Err(InvalidTolls));
        }
    }

    #[test]
    fn points_go_with_their_road() {
        let mut tolls = Tolls::default();
        assert!(tolls.toggle(0) && tolls.toggle(1));
        assert!(!tolls.toggle(0));
        tolls.follow_roads(&[None, Some(RoadKind::Local)]);
        assert_eq!(tolls.points().collect::<Vec<_>>(), [1]);
        tolls.follow_roads(&[None, None]);
        assert_eq!(tolls, Tolls::default());
    }

    /// What cars pay in a city reaches the treasury, and nothing gets lost in a save.
    #[test]
    fn a_city_earns_what_cars_pay() {
        let Ok(mut city) = City::living() else {
            panic!("no city");
        };
        let roads = city.roads().cells().iter().enumerate();
        let roads: Vec<_> = roads
            .filter_map(|(cell, road)| road.map(|_| cell))
            .collect();
        for &cell in roads.iter().step_by(3) {
            assert_eq!(city.toggle_toll_point(cell), Ok(true));
        }
        let free = city.roads().cells().iter().position(Option::is_none);
        assert_eq!(
            city.toggle_toll_point(free.unwrap()),
            Err(TollRefusal::NoRoad)
        );
        let (mut paid, mut earned) = (0.0, 0.0);
        for _ in 0..400 {
            let before = city.tolls().collected();
            city.step().unwrap();
            let settled = city.tick.is_multiple_of(50);
            let after = city.tolls().collected();
            if settled {
                let revenue = city.conditions().settlement.toll_revenue;
                assert_eq!(after, 0.0);
                assert!(revenue >= before);
                paid += revenue;
                let postings = city.treasury.audit().postings;
                let tolls = postings.iter().map(|it| it.posting);
                let tolls = tolls.filter(|it| it.reason == "Road toll revenue");
                earned = f64::max(earned, tolls.map(|it| it.amount).sum());
            } else {
                assert!(after >= before);
            }
        }
        assert!(paid > 0.0);
        assert!((paid - earned).abs() < 1e-6, "{paid} {earned}");
        for _ in 0..25 {
            city.step().unwrap();
        }
        let saved = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(loaded.tolls(), city.tolls());
        for _ in 0..100 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(
            serde_json::to_string(&loaded.saved()).unwrap(),
            serde_json::to_string(&city.saved()).unwrap()
        );
    }
}
