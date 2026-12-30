//! Who owns the buildings and homes of a city.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use prism_domain::buildings::{BuildingStatus, LotBuildingStatus};
use prism_domain::property::OwnerKind;

use super::City;
use crate::developers::Award;
use crate::homes::{Address, BANDS, Band, Room, Tenure};
use crate::property::Property;
use crate::property::displacement::Situation;
use crate::property::home_market::Building;
use crate::property::units::{Dwellings, Units, homes_for};
use crate::zones::ZoneKind;

/// Whoever rents out this many homes in a building is not just a landlord.
const INSTITUTIONAL_HOMES: i64 = 40;

/// The kind of an owner that has it in the name. Original owners of parcels do not.
fn kind_of(id: &str) -> Option<OwnerKind> {
    let is = |prefix: &str| id.starts_with(prefix);
    if id == "city" || is("city:") || is("municipal") || is("government:") {
        Some(OwnerKind::Government)
    } else if is("firm:") {
        Some(OwnerKind::Firm)
    } else if is("landlord:") {
        Some(OwnerKind::Landlord)
    } else if is("investor:") || is("institutional:") {
        Some(OwnerKind::Institutional)
    } else if is("developer:") {
        Some(OwnerKind::Developer)
    } else if is("household:") {
        Some(OwnerKind::Household)
    } else {
        None
    }
}

impl City {
    pub fn property(&self) -> &Property {
        &self.property
    }

    /// Whether everyone who owns or trades land can have an account.
    pub(super) fn has_known_owners(&self) -> bool {
        self.trading_owners().all(|id| {
            self.property.ledger.has_owner(id)
                || self.developers.is_developer(id)
                || kind_of(id).is_some()
                || id.starts_with("owner:")
        })
    }

    fn trading_owners(&self) -> impl Iterator<Item = &str> {
        let Property { land, ledger, .. } = &self.property;
        let deals = ledger.pending(land.deals()).iter();
        let traders = deals.flat_map(|deal| [deal.buyer_id.as_str(), deal.seller_id.as_str()]);
        land.owners().chain(traders)
    }

    /// The homes in all residential buildings, in order of their addresses. They stay the
    /// same until the next tick.
    pub fn units(&mut self) -> Vec<Units> {
        if self.units.as_ref().is_none_or(|it| it.0 != self.tick) {
            self.units = Some((self.tick, self.count_units()));
        }
        self.homes().into_owned()
    }

    /// Like [`City::units`] for those who only read the city, which does not remember them.
    pub fn homes(&self) -> Cow<'_, [Units]> {
        match &self.units {
            Some((tick, units)) if *tick == self.tick => Cow::Borrowed(units),
            _ => Cow::Owned(self.count_units()),
        }
    }

    fn count_units(&self) -> Vec<Units> {
        let width = self.world.terrain().grid.width;
        let standing = self.buildings.by_cell(width);
        let residents = &self.residents.report().by_building;
        let residents: HashMap<_, _> = residents
            .iter()
            .map(|state| (state.cell, (state.owner_residents, state.renter_residents)))
            .collect();
        let buildings = self.buildings.on_lots().iter();
        let homes = buildings.filter(|(_, it)| it.definition.zone == ZoneKind::Residential);
        let units = homes.map(|(cell, building)| {
            let address = Address::new(*cell, width);
            let room = if self.public_homes.is_at(*cell) {
                Room::of_public(building.definition)
            } else {
                Room::of(building.definition)
            };
            let rental = self.market.offer(address, Tenure::Renter);
            let capacity = f64::from(building.definition.resident_capacity);
            let (owners, renters) = residents.get(cell).copied().unwrap_or_default();
            let is_usable = standing.get(cell).is_none_or(|&position| {
                let status = self.buildings.standing()[position].status;
                matches!(status, BuildingStatus::Occupied | BuildingStatus::Vacant)
            });
            Units::of(&Dwellings {
                address,
                capacity,
                owners,
                renters,
                is_available: building.status == LotBuildingStatus::Occupied && is_usable,
                rental_share: rental.map(|_| {
                    if capacity > 0.0 {
                        room.of_tenure(Tenure::Renter) / capacity
                    } else {
                        1.0
                    }
                }),
            })
        });
        let mut units: Vec<_> = units.collect();
        units.sort_by_key(|units| units.address);
        units
    }

    /// The map cell of the first building on each parcel that has one.
    fn cells_of_parcels(&self, by_cell: &BTreeMap<usize, usize>) -> HashMap<&str, usize> {
        let mut cells = HashMap::new();
        for (&cell, &position) in by_cell {
            cells.entry(position).or_insert(cell);
        }
        let mut first = HashMap::new();
        for (position, building) in self.buildings.standing().iter().enumerate() {
            for parcel in &building.parcel_ids {
                first.entry(parcel.as_str()).or_insert(position);
            }
        }
        let places = first.into_iter();
        places
            .filter_map(|(parcel, position)| Some((parcel, *cells.get(&position)?)))
            .collect()
    }

    /// The kind of an owner who has no account yet. `cells` is from `cells_of_parcels`.
    fn classify(&self, id: &str, cells: &HashMap<&str, usize>, units: &[Units]) -> OwnerKind {
        if self.developers.is_developer(id) {
            return OwnerKind::Developer;
        }
        if let Some(kind) = kind_of(id) {
            return kind;
        }
        let parcel = id.strip_prefix("owner:").unwrap_or(id);
        let Some(&cell) = cells.get(parcel) else {
            return OwnerKind::Household;
        };
        if self.buildings.on_lots()[&cell].definition.zone != ZoneKind::Residential {
            return OwnerKind::Firm;
        }
        let Some(units) = units.iter().find(|it| it.address.cell == cell) else {
            return OwnerKind::Household;
        };
        if units.owner_occupied + units.listed_for_sale >= units.rented + units.listed_for_rent {
            OwnerKind::Household
        } else if units.count() >= INSTITUTIONAL_HOMES {
            OwnerKind::Institutional
        } else {
            OwnerKind::Landlord
        }
    }

    /// A month of sales, rents and loans.
    pub fn run_property_month(&mut self, tick: u64) {
        self.tick = tick;
        let strangers: Vec<String> = self
            .trading_owners()
            .filter(|id| !self.property.ledger.has_owner(id))
            .map(String::from)
            .collect();
        let units = self.units();
        let standing = self.buildings.by_cell(self.world.terrain().grid.width);
        let cells = self.cells_of_parcels(&standing);
        let kinds = strangers.iter();
        let kinds: Vec<_> = kinds.map(|id| self.classify(id, &cells, &units)).collect();
        for (id, kind) in strangers.iter().zip(kinds) {
            self.property.ledger.register(id, kind);
        }
        // Landlords get what renters pay for the month, and what the city adds.
        let paid = self.households.rents(|home| self.market.cost_of(home));
        let aid = self.households.rents(|home| self.market.aid_of(home));
        let rent = |address| [&paid, &aid].map(|it| it.get(&address).copied().unwrap_or(0));
        let Self {
            property,
            developers,
            buildings,
            market,
            residents,
            ..
        } = self;
        let Property {
            land,
            ledger,
            home_market,
            mortgages,
            construction,
            permits,
            ..
        } = property;
        let tick = tick as i64;
        ledger.post_deals(land.deals());
        let awards = developers.awards();
        construction.post(&awards, tick, ledger);
        construction.settle_others(&awards, tick, ledger);
        permits.keep_awards(&awards);
        permits.expire(tick);

        // Rents of public homes go to the city, not to landlords.
        let private = units.iter();
        let private = private.filter(|it| !self.public_homes.is_at(it.address.cell));
        let in_use = private.filter_map(|&units| {
            let (_, worth) = market.prices_at(units.address)?;
            let position = standing.get(&units.address.cell);
            let parcels = position.map(|&position| &buildings.standing()[position].parcel_ids);
            Some(Building {
                units,
                rent: rent(units.address).iter().sum(),
                worth,
                owner: parcels.and_then(|parcels| land.owner_of(parcels.first()?)),
            })
        });
        let in_use: Vec<_> = in_use.collect();
        let sales = home_market.run_month(&in_use, tick, ledger);
        let owned = units.iter().map(|it| (it.address.cell, it.owner_occupied));
        mortgages.run_month(&owned.collect(), ledger);
        let bands = &residents.report().by_band;
        let owners = BANDS.map(|band| {
            let report = bands.iter().find(|report| report.band == band);
            report.map_or(0.0, |report| report.owner_residents)
        });
        mortgages.lend(&sales, owners, market.interest_rate, tick, ledger);
    }

    /// Who would have to leave their home for an award. None if nobody lives there.
    pub(super) fn leaving(&mut self, award: &Award) -> Option<Situation> {
        let existing = self.buildings.on_lots().get(&award.cell)?;
        let is_home = existing.status == LotBuildingStatus::Occupied
            && existing.definition.zone == ZoneKind::Residential;
        if !is_home {
            return None;
        }
        let units = self.units();
        let (here, elsewhere): (Vec<_>, Vec<_>) = units
            .into_iter()
            .partition(|units| units.address.cell == award.cell);
        let here = here.first()?;
        let affordable_rent = self.incomes().fair_cost(Band::Lower);
        let affordable = elsewhere.iter().filter(|units| {
            let prices = self.market.prices_at(units.address);
            prices.is_some_and(|(rent, _)| rent <= affordable_rent)
        });
        let bands = self.residents.report().by_band.iter();
        let renters = bands.map(|report| (report.band, report.renter_residents));
        let all = renters.clone().fold(0.0, |sum, (_, renters)| sum + renters);
        let poor = renters
            .filter(|(band, _)| *band == Band::Lower)
            .fold(0.0, |sum, (_, renters)| sum + renters);
        Some(Situation {
            renters: here.rented,
            owners: here.owner_occupied,
            new_homes: homes_for(f64::from(award.definition.resident_capacity)),
            open_elsewhere: elsewhere.iter().map(Units::open).sum(),
            affordable_elsewhere: affordable.map(|units| units.listed_for_rent).sum(),
            lower_income_share: if all > 0.0 { poor / all } else { 0.0 },
            protection: self.policy.state().lower_income_relocation_protection,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homes_are_the_same_whether_the_city_remembers_them() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..3 {
            for _ in 0..51 {
                city.step().unwrap();
            }
            let counted = city.homes().into_owned();
            assert!(!counted.is_empty(), "nobody lives here");
            assert_eq!(city.units(), counted);
            assert!(matches!(city.homes(), Cow::Borrowed(_)));
            assert_eq!(*city.homes(), counted);
        }
    }
    #[test]
    fn removing_a_home_refreshes_the_cached_units_between_ticks() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..50 {
            city.step().unwrap();
            if city.tick.is_multiple_of(50) {
                break;
            }
        }
        let prior = city.units();
        let cell = prior.first().unwrap().address.cell;
        let tick = city.tick;
        assert_eq!(
            city.tear_down(cell),
            Ok(super::super::Cleared::Building(ZoneKind::Residential))
        );
        assert_eq!(city.tick, tick);
        assert_eq!(city.homes().len(), prior.len() - 1);
        assert!(!city.homes().iter().any(|home| home.address.cell == cell));
        assert_eq!(*city.homes(), city.count_units());
        let reloaded = City::load(&city.save_file().unwrap()).unwrap();
        assert_eq!(reloaded.homes().len(), prior.len() - 1);
    }
}
