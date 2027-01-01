//! Public buildings that take in those who live nearby while a heat wave lasts.

use std::collections::{BTreeMap, BTreeSet};

use prism_domain::cooling_centers::SavedCoolingCenters;
use prism_world::js_math::clamp01;

use crate::coverage::Streets;
use crate::parks::within;
use crate::services::ServiceKind;

/// How many road cells people walk to one in the heat.
pub const REACH: usize = 10;
/// The share of the risk from the heat that is gone for those who find a place.
pub const RELIEF: f64 = 0.7;
/// What a center costs for each of its places, each time that services are measured.
const COST_PER_PLACE: f64 = 0.5;
/// Services are measured this often in a month.
pub const ROUNDS_PER_MONTH: f64 = 5.0;

/// Saved cooling centers that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCoolingCenters;

/// Whether the city opens its buildings, and what it owes for that.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CoolingCenters {
    open: bool,
    owed: f64,
}

/// A building that people can go to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoolingCenter {
    pub cell: usize,
    pub kind: ServiceKind,
    /// How many it has room for if it is cooled as it should be.
    pub places: f64,
    /// How many of them come.
    pub visitors: f64,
}

/// Those who live in a building and may need a cool place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Home {
    pub cell: usize,
    pub people: f64,
    pub risk: f64,
}

/// Who goes where.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refuge {
    /// In the order of the services.
    pub centers: Vec<CoolingCenter>,
    /// The share of those in each home that find a place, by cell. Zero if not named.
    pub sheltered: BTreeMap<usize, f64>,
}

impl CoolingCenters {
    pub(crate) fn load(saved: Option<SavedCoolingCenters>) -> Result<Self, InvalidCoolingCenters> {
        let Some(SavedCoolingCenters { open, owed }) = saved else {
            return Ok(Self::default());
        };
        if !owed.is_finite() || owed < 0.0 {
            return Err(InvalidCoolingCenters);
        }
        Ok(Self { open, owed })
    }

    /// Nothing if they are closed and all is paid.
    pub(crate) fn saved(&self) -> Option<SavedCoolingCenters> {
        let Self { open, owed } = *self;
        (*self != Self::default()).then_some(SavedCoolingCenters { open, owed })
    }

    /// Whether they open in heat waves.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    pub(crate) fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub(crate) fn run(&mut self, cost: f64) {
        self.owed += cost;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

/// How many people a building has room for besides its own work. Nobody waits in a
/// hospital, which needs its beds, or at a landfill.
pub fn places(kind: ServiceKind) -> f64 {
    match kind {
        ServiceKind::ElementarySchool => 60.0,
        ServiceKind::HighSchool => 90.0,
        ServiceKind::FireStation | ServiceKind::PoliceStation => 20.0,
        ServiceKind::Clinic
        | ServiceKind::Hospital
        | ServiceKind::Landfill
        | ServiceKind::RecyclingCenter => 0.0,
    }
}

impl CoolingCenter {
    /// What it costs in each round that it is open. Those that nobody needs stay closed.
    pub fn cost(&self) -> f64 {
        if self.visitors > 0.0 {
            places(self.kind) * COST_PER_PLACE
        } else {
            0.0
        }
    }
}

impl Refuge {
    /// Those at the highest risk go first, each to the centers that are open to them in the
    /// order of the list. Each service comes with the share of its power that it gets.
    pub(crate) fn find(
        services: impl Iterator<Item = (usize, ServiceKind, f64)>,
        homes: &[Home],
        streets: Streets,
    ) -> Self {
        let mut refuge = Self::default();
        // The centers that can be reached from each junction, by their positions.
        let mut near: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (cell, kind, power) in services.filter(|&(_, kind, _)| places(kind) > 0.0) {
            for junction in within(streets, cell, REACH) {
                near.entry(junction).or_default().push(refuge.centers.len());
            }
            refuge.centers.push(CoolingCenter {
                cell,
                kind,
                places: places(kind) * clamp01(power),
                visitors: 0.0,
            });
        }
        let mut homes: Vec<_> = homes
            .iter()
            .filter(|home| home.risk > 0.0 && home.people > 0.0)
            .collect();
        homes.sort_by(|a, b| b.risk.total_cmp(&a.risk).then(a.cell.cmp(&b.cell)));
        for home in homes {
            let doors = streets.doors(home.cell);
            let open: BTreeSet<_> = doors
                .iter()
                .filter_map(|it| near.get(it))
                .flatten()
                .collect();
            let mut waiting = home.people;
            for &at in open {
                let center = &mut refuge.centers[at];
                let taken = f64::min(waiting, center.places - center.visitors);
                center.visitors += taken;
                waiting -= taken;
            }
            if waiting < home.people {
                let share = (home.people - waiting) / home.people;
                refuge.sheltered.insert(home.cell, share);
            }
        }
        refuge
    }

    /// How many people find a place.
    pub fn visitors(&self) -> f64 {
        self.centers.iter().map(|it| it.visitors).sum()
    }

    /// What a round costs.
    pub fn cost(&self) -> f64 {
        self.centers.iter().map(CoolingCenter::cost).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError};

    fn run_until(city: &mut City, is_there: impl Fn(&City) -> bool) {
        while !is_there(city) {
            city.step().unwrap();
            assert!(city.tick < 5_000, "it never came");
        }
    }

    fn total(city: &City) -> f64 {
        city.heat_risks().values().map(|it| it.score).sum()
    }

    #[test]
    fn those_at_risk_go_first_and_only_as_many_as_there_is_room_for() {
        let city = City::living().ok().unwrap();
        let services = city.services().list();
        let school = services
            .iter()
            .find(|it| it.definition.is_school)
            .expect("the town has a school");
        let everyone: Vec<_> = city.heat_risks().keys().copied().collect();
        let homes = |risk: fn(usize) -> f64| -> Vec<_> {
            let homes = everyone.iter().enumerate();
            homes
                .map(|(at, &cell)| Home {
                    cell,
                    people: 50.0,
                    risk: risk(at),
                })
                .collect()
        };
        let find = |homes: &[Home], power| {
            let at = [(school.cell, school.definition.kind, power)];
            Refuge::find(at.into_iter(), homes, city.streets())
        };
        let first = find(&homes(|at| 1.0 / (at + 1) as f64), 1.0);
        assert_eq!(first.visitors(), 60.0);
        assert_eq!(first.cost(), 30.0);
        let shares: Vec<_> = first.sheltered.values().copied().collect();
        assert_eq!(shares, [1.0, 0.2]);
        // Those who were last now are first.
        let last = find(&homes(|at| (at + 1) as f64), 1.0);
        assert_eq!(last.visitors(), 60.0);
        assert_ne!(last.sheltered, first.sheltered);
        // Half of the power cools half of the room, and none cools nothing.
        assert_eq!(find(&homes(|_| 1.0), 0.5).visitors(), 30.0);
        assert_eq!(find(&homes(|_| 1.0), 0.0).cost(), 0.0);
        // Those without any risk stay at home.
        assert_eq!(find(&homes(|_| 0.0), 1.0).visitors(), 0.0);
        assert_eq!(find(&[], 1.0).cost(), 0.0);
    }

    #[test]
    fn open_centers_lower_the_risk_and_cost_money_only_in_a_heat_wave() {
        let mut city = City::living().ok().unwrap();
        let closed = total(&city);
        assert!(city.refuge().visitors() > 0.0);
        city.open_cooling_centers(true);
        assert!(total(&city) < closed * 0.95, "{closed} {}", total(&city));
        for risk in city.heat_risks().values() {
            assert!((0.0..=1.0).contains(&risk.sheltered));
        }
        run_until(&mut city, |city| city.heat_wave().is_some());
        assert_eq!(city.cooling_centers().owed(), 0.0);
        run_until(&mut city, |city| city.cooling_centers().owed() > 0.0);
        let owed = city.cooling_centers().owed();
        assert!((owed - city.refuge().cost()).abs() < 1e-9);
        let mut other = City::load(&serde_json::to_vec(&city.saved()).unwrap()).unwrap();
        other.open_cooling_centers(false);
        // Fewer people fall ill in the same round.
        let sick = |city: &City| -> f64 {
            let homes = city.heat_risks().into_keys();
            homes
                .filter_map(|cell| city.needs_at(cell))
                .map(|it| it.healthcare)
                .sum()
        };
        let mut never = City::living().ok().unwrap();
        let tick = city.tick;
        run_until(&mut never, |never| never.tick == tick);
        assert!(
            sick(&city) < sick(&never),
            "{} {}",
            sick(&city),
            sick(&never)
        );
        run_until(&mut city, |city| city.cooling_centers().owed() == 0.0);
        let tick = city.tick;
        run_until(&mut other, |other| other.tick == tick);
        // What was owed when they closed is still paid.
        let cost = |city: &City| city.last_settlement().service_operating_cost;
        let usual = city.services().total_operating_cost();
        assert!((cost(&other) - usual - owed).abs() < 1e-6);
        assert!(cost(&city) >= cost(&other));
        assert_eq!(other.cooling_centers().owed(), 0.0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        city.open_cooling_centers(true);
        run_until(&mut city, |city| city.cooling_centers().owed() > 0.0);
        let text = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        let mut loaded = City::load(text(&city).as_bytes()).unwrap();
        assert_eq!(loaded.cooling_centers(), city.cooling_centers());
        for _ in 0..200 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(text(&loaded), text(&city));
    }

    #[test]
    fn cities_with_impossible_centers_are_refused() {
        let mut save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        assert!(save.get("coolingCenters").is_none());
        save["coolingCenters"] = serde_json::json!({ "open": true, "owed": -1 });
        let refused = City::load(save.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("cooling centers")));
        save["coolingCenters"] = serde_json::json!({ "open": true, "owed": 2.5 });
        let city = City::load(save.to_string().as_bytes()).unwrap();
        assert!(city.cooling_centers().is_open());
        assert_eq!(city.cooling_centers().owed(), 2.5);
    }
}
