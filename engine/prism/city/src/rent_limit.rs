//! How much the rents of private owners may rise.

use std::collections::BTreeMap;

pub use prism_domain::rent_limit::Rise;
use prism_domain::rent_limit::{SavedFirstRent, SavedRentCovenant, SavedRentLimit};
use prism_world::drainage::Grid;

use crate::homes::Address;
use crate::kernel::BuildingId;

mod covenants;
use covenants::Covenants;
pub(crate) use covenants::valid_gross;
pub use covenants::{Covenant, CovenantQuote, CovenantRefusal, TERMS};

const TICKS_PER_MONTH: u64 = prism_domain::compat::city_save::MUNICIPAL_MONTH_TICKS;
/// Developers count with this much less rent if rents may not rise at all, and with a
/// point more for each percent that they may.
const LOST_WITHOUT_RISE: f64 = 0.1;

/// Saved rents that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidRentLimit;

/// The share by which a rent may rise in a year.
pub fn yearly(rise: Rise) -> f64 {
    match rise {
        Rise::None => 0.0,
        Rise::TwoPercent => 0.02,
        Rise::FivePercent => 0.05,
    }
}

/// The rents that owners can ask for at most, if the city has a limit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RentLimit(Option<Limited>, Covenants);

#[derive(Clone, Debug, PartialEq)]
struct Limited {
    rise: Rise,
    first: BTreeMap<Address, SavedFirstRent>,
}

impl RentLimit {
    pub(crate) fn load(
        saved: Option<SavedRentLimit>,
        grid: &Grid,
        now: u64,
    ) -> Result<Self, InvalidRentLimit> {
        let Some(saved) = saved else {
            return Ok(Self(None, Covenants::default()));
        };
        let first = saved.buildings.into_iter().map(|(name, first)| {
            let is_valid = first.rent.is_finite() && first.rent >= 0.0 && first.from <= now;
            let address = Address::parse(&name, grid).filter(|_| is_valid);
            address.map(|it| (it, first)).ok_or(InvalidRentLimit)
        });
        Ok(Self(
            Some(Limited {
                rise: saved.rise,
                first: first.collect::<Result<_, _>>()?,
            }),
            Covenants::default(),
        ))
    }

    pub(crate) fn saved(&self) -> Option<SavedRentLimit> {
        let limited = self.0.as_ref()?;
        let buildings = limited.first.iter();
        Some(SavedRentLimit {
            rise: limited.rise,
            buildings: buildings
                .map(|(it, first)| (it.building_id(), *first))
                .collect(),
        })
    }

    pub(crate) fn load_covenants(
        &mut self,
        rows: Vec<SavedRentCovenant>,
        now: u64,
        is_private: impl Fn(BuildingId) -> bool,
    ) -> Result<(), InvalidRentLimit> {
        self.1 = Covenants::load(rows, now, is_private)?;
        Ok(())
    }

    pub(crate) fn saved_covenants(&self) -> Vec<SavedRentCovenant> {
        self.1.saved()
    }

    pub(crate) fn covenant(&self, identity: BuildingId, tick: u64) -> Option<Covenant> {
        self.1.at(identity, tick)
    }

    pub(crate) fn start_covenant(&mut self, identity: BuildingId, terms: Covenant) {
        self.1.start(identity, terms);
    }

    pub(crate) fn retain_covenants(&mut self, tick: u64, is_private: impl Fn(BuildingId) -> bool) {
        self.1.retain(tick, is_private);
    }

    /// The single price ceiling fed to the existing market. Ordinary uncapped
    /// cities never evaluate the optional building identity lookup.
    pub(crate) fn effective_ceiling(
        &self,
        address: Address,
        identity: impl FnOnce() -> Option<BuildingId>,
        tick: u64,
    ) -> Option<f64> {
        let global = self.most(address, tick);
        if self.1.is_empty() {
            return global;
        }
        let local = identity().and_then(|id| self.covenant(id, tick));
        local.map_or(global, |terms| {
            let cap = terms.cap_cents() as f64 / 100.0;
            Some(global.map_or(cap, |old| old.min(cap)))
        })
    }

    pub fn rise(&self) -> Option<Rise> {
        self.0.as_ref().map(|it| it.rise)
    }

    /// Limits rents from now on, or no longer. Those of all buildings begin anew.
    pub(crate) fn choose(&mut self, rise: Option<Rise>) {
        let first = BTreeMap::new();
        self.0 = rise.map(|rise| Limited { rise, first });
    }

    /// Notes what homes cost that had no limit yet, and forgets buildings that are gone.
    pub(crate) fn follow(&mut self, rents: &BTreeMap<Address, f64>, tick: u64) {
        let Some(limited) = &mut self.0 else {
            return;
        };
        limited
            .first
            .retain(|address, _| rents.contains_key(address));
        for (address, &rent) in rents {
            let first = SavedFirstRent { rent, from: tick };
            limited.first.entry(*address).or_insert(first);
        }
    }

    /// The most that a home may cost in a month. None if it can cost anything.
    pub fn most(&self, address: Address, tick: u64) -> Option<f64> {
        let limited = self.0.as_ref()?;
        let first = limited.first.get(&address)?;
        // Rents change with the round of each month, so all months begin with one.
        let months = tick / TICKS_PER_MONTH - first.from / TICKS_PER_MONTH;
        Some(first.rent * (1.0 + yearly(limited.rise) * months as f64 / 12.0))
    }

    /// The part of the rent of the market that developers count with.
    pub(crate) fn outlook(&self) -> f64 {
        self.rise()
            .map_or(1.0, |rise| 1.0 - LOST_WITHOUT_RISE + yearly(rise))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_covenant_and_global_limit_share_the_stricter_ceiling() {
        let address = at(11);
        let id = BuildingId::new(11, 1);
        let other = BuildingId::new(11, 2);
        let mut limits = RentLimit::default();
        // No optional work when the default city has no covenants.
        assert_eq!(
            limits.effective_ceiling(address, || panic!("unused lookup"), 0),
            None
        );
        let terms = Covenant::new(100_000, 3, 12).unwrap();
        limits.start_covenant(id, terms);
        assert_eq!(
            limits.effective_ceiling(address, || Some(id), 20),
            Some(900.0)
        );
        assert_eq!(limits.effective_ceiling(address, || Some(other), 20), None);
        limits.choose(Some(Rise::None));
        limits.follow(&[(address, 800.0)].into_iter().collect(), 15);
        assert_eq!(
            limits.effective_ceiling(address, || Some(id), 20),
            Some(800.0)
        );
        limits.choose(None);
        assert_eq!(
            limits.effective_ceiling(address, || Some(id), terms.expires_at()),
            None
        );
        limits.retain_covenants(20, |live| live == other);
        assert!(limits.saved_covenants().is_empty());
    }

    fn at(cell: usize) -> Address {
        Address::new(cell, 32)
    }

    fn rents(rents: &[(usize, f64)]) -> BTreeMap<Address, f64> {
        rents.iter().map(|&(cell, rent)| (at(cell), rent)).collect()
    }

    fn limited(rise: Rise) -> RentLimit {
        let mut limit = RentLimit::default();
        limit.choose(Some(rise));
        limit.follow(&rents(&[(3, 1_000.0)]), 130);
        limit
    }

    #[test]
    fn rents_rise_a_little_each_month() {
        let limit = limited(Rise::FivePercent);
        for (tick, most) in [
            (130, 1_000.0),
            (149, 1_000.0),
            (700, 1_050.0),
            (1_300, 1_100.0),
        ] {
            let found = limit.most(at(3), tick).unwrap();
            assert!((found - most).abs() < 1e-9, "{tick}: {found}");
        }
        let month = limit.most(at(3), 150).unwrap();
        assert!(month > 1_004.0 && month < 1_004.5);
        assert_eq!(limited(Rise::None).most(at(3), 9_000), Some(1_000.0));
    }

    #[test]
    fn new_buildings_start_with_what_the_market_pays() {
        let mut limit = limited(Rise::None);
        assert_eq!(limit.most(at(4), 200), None);
        limit.follow(&rents(&[(3, 1_300.0), (4, 1_400.0)]), 200);
        assert_eq!(limit.most(at(3), 200), Some(1_000.0));
        assert_eq!(limit.most(at(4), 200), Some(1_400.0));
        // The first building made way for another one.
        limit.follow(&rents(&[(4, 1_500.0)]), 250);
        assert_eq!(limit.most(at(3), 250), None);
        assert_eq!(limit.most(at(4), 250), Some(1_400.0));
    }

    #[test]
    fn owners_ask_for_anything_without_a_limit() {
        let mut limit = RentLimit::default();
        limit.follow(&rents(&[(3, 1_000.0)]), 100);
        assert_eq!(limit.most(at(3), 200), None);
        assert_eq!((limit.outlook(), limit.saved()), (1.0, None));
    }

    #[test]
    fn developers_expect_less_the_less_rents_may_rise() {
        let outlooks = [Rise::None, Rise::TwoPercent, Rise::FivePercent];
        let outlooks = outlooks.map(|rise| limited(rise).outlook());
        for (found, expected) in outlooks.into_iter().zip([0.9, 0.92, 0.95]) {
            assert!((found - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn saves_keep_the_first_rents_and_impossible_ones_are_refused() {
        let grid = Grid {
            width: 32,
            height: 32,
        };
        let limit = limited(Rise::TwoPercent);
        let saved = limit.saved().unwrap();
        let load = |saved: SavedRentLimit| RentLimit::load(Some(saved), &grid, 140);
        assert_eq!(load(saved.clone()), Ok(limit));
        let change = |name: &str, rent, from| {
            let mut saved = saved.clone();
            let first = SavedFirstRent { rent, from };
            saved.buildings = BTreeMap::from([(name.to_owned(), first)]);
            load(saved)
        };
        let name = "building:lot:3,0";
        assert!(change(name, 900.0, 140).is_ok());
        for (name, rent, from) in [
            (name, -1.0, 100),
            (name, f64::INFINITY, 100),
            (name, 900.0, 141),
            ("building:lot:32,0", 900.0, 100),
            ("3,0", 900.0, 100),
        ] {
            assert_eq!(
                change(name, rent, from),
                Err(InvalidRentLimit),
                "{name} {rent}"
            );
        }
    }
}
