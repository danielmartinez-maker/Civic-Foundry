//! Places on roads where cars pay.
//!
//! Private cars pay each time they leave a road cell with a toll point. Trucks, transit and
//! service vehicles do not.

use crate::Invalid;
use std::collections::{BTreeMap, BTreeSet};

use prism_domain::tolls::{SavedTollCap, SavedTolls};
use prism_world::drainage::Grid;

use crate::congestion::Congestion;
use crate::lots::{lot_cell, lot_id};
use crate::network::Network;
use crate::roads::RoadKind;

/// What it costs to set up a toll point.
pub const TOLL_POINT_COST: f64 = 1_500.0;
const USUAL_RATE: f64 = 2.0;
const MOST_RATE: f64 = 20.0;
/// A busy street can cost twice the highest ordinary rate.
pub const MAX_POINT_CAP_CENTS: u32 = 4_000;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TollCapRefusal {
    NoPoint,
    AboveMaximum,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tolls {
    /// Cells.
    points: BTreeSet<usize>,
    /// Explicit caps by existing toll point, absent means uncapped.
    point_caps: BTreeMap<usize, u32>,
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
            point_caps: BTreeMap::new(),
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
        for cap in saved.point_caps {
            let cell = lot_cell(&format!("lot:{}", cap.point), grid).ok_or(Invalid("tolls"))?;
            if !tolls.is_at(cell)
                || cap.max_cents > MAX_POINT_CAP_CENTS
                || tolls.point_caps.insert(cell, cap.max_cents).is_some()
            {
                return Err(Invalid("tolls"));
            }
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
            point_caps: self
                .point_caps
                .iter()
                .map(|(&cell, &max_cents)| SavedTollCap {
                    point: lot_id(cell, map_width)["lot:".len()..].to_owned(),
                    max_cents,
                })
                .collect(),
        })
    }

    pub fn is_at(&self, cell: usize) -> bool {
        self.points.contains(&cell)
    }

    /// The cells with toll points, in their order.
    pub fn points(&self) -> impl Iterator<Item = usize> {
        self.points.iter().copied()
    }

    /// Absolute maximum price, in cents, after the existing traffic adjustment.
    pub fn point_cap(&self, cell: usize) -> Option<u32> {
        self.point_caps.get(&cell).copied()
    }

    pub fn capped_points(&self) -> usize {
        self.point_caps.len()
    }

    pub(crate) fn set_point_cap(
        &mut self,
        cell: usize,
        max_cents: Option<u32>,
    ) -> Result<(), TollCapRefusal> {
        if !self.is_at(cell) {
            return Err(TollCapRefusal::NoPoint);
        }
        if let Some(max_cents) = max_cents {
            if max_cents > MAX_POINT_CAP_CENTS {
                return Err(TollCapRefusal::AboveMaximum);
            }
            self.point_caps.insert(cell, max_cents);
        } else {
            self.point_caps.remove(&cell);
        }
        Ok(())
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
        if self.points.remove(&cell) {
            self.point_caps.remove(&cell);
            false
        } else {
            self.points.insert(cell)
        }
    }

    /// Forgets points whose road is gone.
    pub(crate) fn follow_roads(&mut self, roads: &[Option<RoadKind>]) {
        self.points.retain(|&cell| roads[cell].is_some());
        self.point_caps.retain(|cell, _| self.points.contains(cell));
    }

    /// What each traveler pays at the end of each carriageway, with the traffic on them. Empty
    /// without tolls.
    pub(crate) fn prices(&self, network: &Network, traffic: &[Congestion]) -> Vec<f64> {
        if self.points.is_empty() {
            return Vec::new();
        }
        let ways = 0..network.carriageways().len();
        let price = |way| {
            let cell = network.ends_of(way)[1];
            if self.is_at(cell) {
                self.price_with(cell, traffic.get(way))
            } else {
                0.0
            }
        };
        ways.map(price).collect()
    }

    /// What a point asks at the end of a street with this traffic.
    fn price_with(&self, cell: usize, traffic: Option<&Congestion>) -> f64 {
        let traffic = traffic.filter(|_| self.follows_traffic);
        let usual = self.rate * traffic.map_or(1.0, |it| factor(it.utilization));
        self.point_cap(cell)
            .map_or(usual, |cents| usual.min(f64::from(cents) / 100.0))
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
        let prices = here.map(|way| self.price_with(cell, traffic.get(way)));
        let range = prices.fold(None, |range: Option<[f64; 2]>, it| {
            let [least, most] = range.unwrap_or([it; 2]);
            Some([least.min(it), most.max(it)])
        });
        range.unwrap_or([self.price_with(cell, None); 2])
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
                point_caps: vec![],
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
    fn point_caps_limit_actual_directional_prices_only_at_the_named_point() {
        let mut city = town();
        city.let_tolls_follow_traffic(true);
        let points: Vec<_> = city.tolls().points().collect();
        let uncapped = city.toll_prices();
        let selected = city.network().ends_of(0)[1];
        assert!(points.contains(&selected));
        city.set_toll_point_cap(selected, Some(50)).unwrap();
        let changed = city.toll_prices();
        for (way, (&before, &after)) in uncapped.iter().zip(&changed).enumerate() {
            let expected = if city.network().ends_of(way)[1] == selected {
                before.min(0.5)
            } else {
                before
            };
            assert_eq!(after, expected, "way {way}");
        }
        assert_eq!(city.toll_at(selected), Some([0.5, 0.5]));
        city.set_toll_point_cap(selected, Some(0)).unwrap();
        assert_eq!(city.toll_at(selected), Some([0.0, 0.0]));
        assert_eq!(city.tolls().point_cap(selected), Some(0));
        city.set_toll_point_cap(selected, None).unwrap();
        assert_eq!(city.tolls().point_cap(selected), None);
        assert_eq!(city.toll_prices(), uncapped);
        let invalid = city
            .roads()
            .cells()
            .iter()
            .position(Option::is_none)
            .unwrap();
        let before = serde_json::to_vec(&city.saved()).unwrap();
        assert!(city.set_toll_point_cap(invalid, Some(50)).is_err());
        assert!(city.set_toll_point_cap(selected, Some(4001)).is_err());
        assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), before);
    }

    #[test]
    fn point_caps_charge_real_cars_and_settle_the_same_ledger() {
        let mut city = town();
        let points: Vec<_> = city.tolls().points().collect();
        let mut reference = city.clone();
        reference.set_toll_rate(0.5).unwrap();
        city.let_tolls_follow_traffic(true);
        for cell in points.iter().copied() {
            city.set_toll_point_cap(cell, Some(50)).unwrap();
        }
        assert_eq!(city.toll_prices(), reference.toll_prices());
        let mut continuation = city.clone();
        let paid = |city: &mut City| {
            let before = city.tolls().collected();
            city.step_traffic(city.tick + 1, &[], &Default::default());
            city.tolls().collected() - before
        };
        let from_reference = paid(&mut reference);
        let from_cap = paid(&mut city);
        assert!(from_reference > 0.0, "real cars must cross tolls");
        assert!(
            (from_cap - from_reference).abs() < 1e-7,
            "{from_cap} != {from_reference}"
        );
        let mut free = city.clone();
        for cell in points {
            free.set_toll_point_cap(cell, Some(0)).unwrap();
        }
        assert_eq!(free.toll_prices().iter().copied().sum::<f64>(), 0.0);
        assert_eq!(paid(&mut free), 0.0);
        let saved = serde_json::to_vec(&continuation.saved()).unwrap();
        let mut loaded = City::load(&saved).unwrap();
        let mut settlements = 0;
        for _ in 0..100 {
            let pending = continuation.tolls().collected();
            continuation.step().unwrap();
            loaded.step().unwrap();
            if continuation.tick.is_multiple_of(50) {
                let paid = continuation.last_settlement().toll_revenue;
                assert!(paid >= pending);
                assert_eq!(continuation.tolls().collected(), 0.0);
                assert!(
                    continuation
                        .treasury
                        .audit()
                        .postings
                        .iter()
                        .any(|it| it.posting.reason == "Road toll revenue"
                            && it.posting.amount == paid)
                        || paid == 0.0
                );
                settlements += usize::from(paid > 0.0);
            }
        }
        assert!(
            settlements > 0,
            "the capped city must settle actual revenue"
        );
        assert_eq!(
            serde_json::to_vec(&continuation.saved()).unwrap(),
            serde_json::to_vec(&loaded.saved()).unwrap()
        );
    }

    #[test]
    fn point_caps_save_validation_removal_and_zero_are_distinct() {
        let mut city = town();
        let cell = city.tolls().points().next().unwrap();
        let width = city.world.terrain().grid.width;
        let name = format!("{},{}", cell % width, cell / width);
        let mut cap = city.clone();
        cap.set_toll_point_cap(cell, Some(0)).unwrap();
        let save = serde_json::to_value(cap.saved()).unwrap();
        assert_eq!(
            save["transportation3R"]["tolls"]["pointCaps"],
            serde_json::json!([{"point":name,"maxCents":0}])
        );
        let loaded = City::load(&serde_json::to_vec(&save).unwrap()).unwrap();
        assert_eq!(loaded.tolls().point_cap(cell), Some(0));
        assert!(
            !serde_json::to_string(&city.saved())
                .unwrap()
                .contains("pointCaps")
        );
        for bad in [
            serde_json::json!([{"point":name,"maxCents":4001}]),
            serde_json::json!([{"point":name,"maxCents":-1}]),
            serde_json::json!([{"point":name,"maxCents":0.5}]),
            serde_json::json!([{"point":name,"maxCents":0},{"point":name,"maxCents":50}]),
            serde_json::json!([{"point":"999999,999999","maxCents":50}]),
        ] {
            let mut broken = save.clone();
            broken["transportation3R"]["tolls"]["pointCaps"] = bad;
            assert!(City::load(&serde_json::to_vec(&broken).unwrap()).is_err());
        }
        let mut dangling = save.clone();
        dangling["transportation3R"]["tolls"]["points"]
            .as_array_mut()
            .unwrap()
            .retain(|point| point.as_str() != Some(&name));
        assert!(City::load(&serde_json::to_vec(&dangling).unwrap()).is_err());
        cap.toggle_toll_point(cell).unwrap();
        assert_eq!(cap.tolls().point_cap(cell), None);
        cap.toggle_toll_point(cell).unwrap();
        assert_eq!(cap.tolls().point_cap(cell), None);
        let mut tolls = Tolls::default();
        tolls.toggle(0);
        tolls.set_point_cap(0, Some(0)).unwrap();
        tolls.follow_roads(&[None]);
        assert_eq!(tolls, Tolls::default());
        city.set_toll_point_cap(cell, Some(120)).unwrap();
        assert_eq!(city.tolls().point_cap(cell), Some(120));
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
