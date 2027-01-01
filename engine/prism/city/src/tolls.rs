//! Places on roads where cars pay.
//!
//! Private cars pay each time they leave a road cell with a toll point. Trucks, transit and
//! service vehicles do not.

use crate::Invalid;
use std::collections::BTreeSet;

use prism_domain::tolls::SavedTolls;
use prism_world::drainage::Grid;

use crate::congestion::Congestion;
use crate::lots::{lot_cell, lot_id};
use crate::network::Network;
use crate::roads::RoadKind;

/// What it costs to set up a toll point.
pub const TOLL_POINT_COST: f64 = 1_500.0;
const USUAL_RATE: f64 = 2.0;
const MOST_RATE: f64 = 20.0;
/// A street that is less full than this is quiet, as a share of what fits.
pub const QUIET: f64 = 0.25;
/// A street that is at least this full is busy.
pub const BUSY: f64 = 0.75;

/// How many times the usual rate a toll point asks on a street that is so full, if its price
/// follows traffic.
pub fn factor(utilization: f64) -> f64 {
    if utilization < QUIET {
        0.5
    } else if utilization < BUSY {
        1.0
    } else {
        2.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TollRefusal {
    NoRoad,
    InsufficientFunds,
}

/// A rate that is not above zero, or too high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTollRate;

#[derive(Clone, Debug, PartialEq)]
pub struct Tolls {
    /// Cells.
    points: BTreeSet<usize>,
    /// What each traveler in a car pays at a point.
    rate: f64,
    /// What the treasury has not got yet.
    collected: f64,
    follows_traffic: bool,
}

impl Default for Tolls {
    fn default() -> Self {
        Self {
            points: BTreeSet::new(),
            rate: USUAL_RATE,
            collected: 0.0,
            follows_traffic: false,
        }
    }
}

impl Tolls {
    pub(crate) fn load(
        saved: Option<SavedTolls>,
        grid: &Grid,
        roads: &[Option<RoadKind>],
    ) -> Result<Self, Invalid> {
        let mut tolls = Self::default();
        let Some(saved) = saved else {
            return Ok(tolls);
        };
        tolls.set_rate(saved.rate).map_err(|_| Invalid("tolls"))?;
        for name in saved.points {
            let cell = lot_cell(&format!("lot:{name}"), grid).ok_or(Invalid("tolls"))?;
            if roads[cell].is_none() || !tolls.points.insert(cell) {
                return Err(Invalid("tolls"));
            }
        }
        if !saved.collected.is_finite() || saved.collected < 0.0 {
            return Err(Invalid("tolls"));
        }
        tolls.collected = saved.collected;
        tolls.follows_traffic = saved.follows_traffic;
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
            follows_traffic: self.follows_traffic,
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

    /// Whether points ask less on quiet streets and more on busy ones.
    pub fn follows_traffic(&self) -> bool {
        self.follows_traffic
    }

    pub(crate) fn follow_traffic(&mut self, follows: bool) {
        self.follows_traffic = follows;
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

    /// What each traveler pays at the end of each carriageway, with the traffic on them. Empty
    /// without tolls.
    pub(crate) fn prices(&self, network: &Network, traffic: &[Congestion]) -> Vec<f64> {
        if self.points.is_empty() {
            return Vec::new();
        }
        let ways = 0..network.carriageways().len();
        let price = |way| {
            if self.is_at(network.ends_of(way)[1]) {
                self.price_with(traffic.get(way))
            } else {
                0.0
            }
        };
        ways.map(price).collect()
    }

    /// What a point asks at the end of a street with this traffic.
    fn price_with(&self, traffic: Option<&Congestion>) -> f64 {
        let traffic = traffic.filter(|_| self.follows_traffic);
        self.rate * traffic.map_or(1.0, |it| factor(it.utilization))
    }

    /// The least and the most that a point asks now, as its streets can be quiet in one
    /// direction and busy in the other.
    pub(crate) fn range_at(
        &self,
        cell: usize,
        network: &Network,
        traffic: &[Congestion],
    ) -> [f64; 2] {
        let ways = 0..network.carriageways().len();
        let here = ways.filter(|&way| network.ends_of(way)[1] == cell);
        let prices = here.map(|way| self.price_with(traffic.get(way)));
        let range = prices.fold(None, |range: Option<[f64; 2]>, it| {
            let [least, most] = range.unwrap_or([it; 2]);
            Some([least.min(it), most.max(it)])
        });
        range.unwrap_or([self.rate; 2])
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
                follows_traffic: false,
            };
            Tolls::load(Some(saved.clone()), &grid, &roads).map(|tolls| (tolls, saved))
        };
        let (tolls, saved) = load(&["0,0", "1,0"], 3.0, 4.5).unwrap();
        assert_eq!(tolls.saved(3), Some(saved));
        assert_eq!(Tolls::default().saved(3), None);
        for points in [&["2,0"][..], &["3,0"], &["0,0", "0,0"], &["00,0"], &["x"]] {
            assert_eq!(load(points, 3.0, 0.0), Err(Invalid("tolls")), "{points:?}");
        }
        for (rate, collected) in [(0.0, 0.0), (21.0, 0.0), (f64::NAN, 0.0), (1.0, -1.0)] {
            assert_eq!(load(&[], rate, collected), Err(Invalid("tolls")));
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

    #[test]
    fn busy_streets_cost_more_and_quiet_ones_less() {
        for (full, times) in [(0.0, 0.5), (0.24, 0.5), (0.25, 1.0), (0.74, 1.0)] {
            assert_eq!(factor(full), times, "{full}");
        }
        assert_eq!((factor(0.75), factor(3.0)), (2.0, 2.0));
    }

    /// A town with a point on every road, where many drive.
    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        let roads = city.roads().cells().iter().enumerate();
        let roads: Vec<_> = roads.filter_map(|(cell, it)| it.map(|_| cell)).collect();
        for cell in roads {
            city.toggle_toll_point(cell).unwrap();
        }
        for _ in 0..125 {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn each_direction_has_the_price_of_its_traffic() {
        let mut city = town();
        let usual = city.tolls().rate();
        assert!(city.toll_prices().iter().all(|it| *it == usual));
        city.let_tolls_follow_traffic(true);
        let prices = city.toll_prices();
        let traffic = city.traffic().streets();
        assert_eq!(prices.len(), traffic.len());
        for (price, street) in prices.iter().zip(traffic) {
            assert_eq!(*price, usual * factor(street.utilization));
        }
        assert!(prices.iter().any(|it| *it < usual));
        assert!(prices.iter().any(|it| *it >= usual));
        // What the Inspector says holds for all directions.
        for (way, price) in prices.iter().enumerate() {
            let [least, most] = city.toll_at(city.network().ends_of(way)[1]).unwrap();
            assert!((least..=most).contains(price));
        }
        let free = city.roads().cells().iter().position(Option::is_none);
        assert_eq!(city.toll_at(free.unwrap()), None);
    }

    /// Cars pay what the points ask at that moment.
    #[test]
    fn cars_on_quiet_streets_pay_half() {
        let same = town();
        let mut city = same.clone();
        city.let_tolls_follow_traffic(true);
        let paid = |mut city: City| {
            let before = city.tolls().collected();
            let streets = city.traffic().streets().to_vec();
            city.step_traffic(city.tick + 1, &[], &Default::default());
            (city.tolls().collected() - before, streets)
        };
        let ((usual, streets), (now, _)) = (paid(same), paid(city));
        let most = streets.iter().map(|it| it.utilization).fold(0.0, f64::max);
        assert!(usual > 0.0 && most > 0.0);
        assert!(now >= usual * 0.5 && now <= usual * factor(most));
        assert_ne!(now, usual);
    }

    #[test]
    fn prices_that_follow_traffic_are_saved() {
        let mut city = town();
        let save = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        assert!(!save(&city).contains("followsTraffic"));
        city.let_tolls_follow_traffic(true);
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert!(loaded.tolls().follows_traffic());
        assert_eq!(loaded.toll_prices(), city.toll_prices());
        for _ in 0..200 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(save(&loaded), save(&city));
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
