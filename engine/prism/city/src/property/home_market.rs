//! What homes ask compared with others like them, and who buys or rents them.

use crate::Invalid;
use std::collections::{BTreeMap, HashSet};

use prism_domain::js_math::round;
use prism_domain::property::{SavedComparable, SavedHomeMarket, SavedListing};
use prism_world::drainage::Grid;
use prism_world::js_math::clamp;

use super::ledger::Ledger;
use super::units::Units;
use super::{are_counts, cents};
use crate::homes::Address;

/// Premiums and the price index are in ten-thousandths.
const WHOLE: f64 = 10_000.0;
const LOWEST_PREMIUM: f64 = 0.6;
const HIGHEST_PREMIUM: f64 = 1.8;
const LOWEST_INDEX: f64 = 0.6;
const HIGHEST_INDEX: f64 = 1.6;

/// Share of homes for rent that can be empty before landlords ask less.
const MOST_VACANT: f64 = 0.08;
/// Landlords ask more when fewer are empty.
const LEAST_VACANT: f64 = 0.03;
const LARGEST_RENT_CUT: f64 = 0.03;
const RENT_RAISE: f64 = 0.02;

/// Share of homes for sale that can be on the market before sellers ask less.
const MOST_FOR_SALE: f64 = 0.1;
const PRICE_STEP: f64 = 0.01;
/// How much less buyers offer when all homes are for sale.
const LARGEST_DISCOUNT: f64 = 0.25;
/// Sellers want at least this share of what they ask.
const LEAST_PRICE: f64 = 0.9;

const KEPT_SALES: usize = 48;
/// With fewer sales, the index also counts what homes should cost.
const ENOUGH_SALES: f64 = 8.0;

#[derive(Clone, Debug, PartialEq)]
struct Listing {
    rent_premium: i64,
    price_premium: i64,
    rented: i64,
    owned: i64,
    leases: i64,
    sales: i64,
}

#[derive(Clone, Debug, PartialEq)]
struct Comparable {
    tick: i64,
    address: Address,
    homes: i64,
    price: i64,
    /// What such a home should have cost.
    appraisal: i64,
}

/// Homes in a building that got new owners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sale {
    pub address: Address,
    pub homes: i64,
    /// Of each home.
    pub price: i64,
}

/// What people ask for homes in a building.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asking {
    /// As a share of the usual rent.
    pub rent_premium: f64,
    /// In whole currency.
    pub price: f64,
    /// How often homes were rented and sold.
    pub leases: i64,
    pub sales: i64,
}

/// A building with homes to live in. Prices are in whole currency.
#[derive(Clone, Debug)]
pub struct Building<'a> {
    pub units: Units,
    /// What the landlord gets for this month, in cents.
    pub rent: i64,
    /// What a home should cost at the rent that is asked.
    pub worth: f64,
    /// Registered in the ledger.
    pub owner: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HomeMarket {
    listings: BTreeMap<Address, Listing>,
    /// The oldest first.
    comparables: Vec<Comparable>,
    price_index: i64,
    leases_signed: i64,
    homes_sold: i64,
    rent_collected: i64,
    sale_volume: i64,
}

impl Default for HomeMarket {
    fn default() -> Self {
        Self {
            listings: BTreeMap::new(),
            comparables: Vec::new(),
            price_index: WHOLE as i64,
            leases_signed: 0,
            homes_sold: 0,
            rent_collected: 0,
            sale_volume: 0,
        }
    }
}

impl HomeMarket {
    pub fn load(saved: SavedHomeMarket, grid: &Grid) -> Result<Self, Invalid> {
        let counts = [
            saved.leases_signed,
            saved.homes_sold,
            saved.rent_collected,
            saved.sale_volume,
        ];
        let count = saved.listings.len();
        let listings = saved.listings.into_iter();
        let listings: BTreeMap<_, _> = listings
            .map(|listing| load_listing(&listing, grid))
            .collect::<Option<_>>()
            .ok_or(Invalid("property"))?;
        let comparables = saved.comparables.into_iter();
        let comparables: Vec<_> = comparables
            .map(|comparable| load_comparable(&comparable, grid))
            .collect::<Option<_>>()
            .ok_or(Invalid("property"))?;
        let is_valid = listings.len() == count
            && comparables.len() <= KEPT_SALES
            && is_between(saved.price_index, LOWEST_INDEX, HIGHEST_INDEX)
            && are_counts(counts);
        is_valid
            .then_some(Self {
                listings,
                comparables,
                price_index: saved.price_index,
                leases_signed: saved.leases_signed,
                homes_sold: saved.homes_sold,
                rent_collected: saved.rent_collected,
                sale_volume: saved.sale_volume,
            })
            .ok_or(Invalid("property"))
    }

    pub fn saved(&self) -> SavedHomeMarket {
        let listings = self.listings.iter().map(|(address, listing)| SavedListing {
            building_id: address.building_id(),
            rent_premium: listing.rent_premium,
            price_premium: listing.price_premium,
            rented: listing.rented,
            owned: listing.owned,
            leases: listing.leases,
            sales: listing.sales,
        });
        let comparables = self.comparables.iter().map(|sale| SavedComparable {
            tick: sale.tick,
            building_id: sale.address.building_id(),
            units: sale.homes,
            price_per_unit: sale.price,
            appraisal_per_unit: sale.appraisal,
        });
        SavedHomeMarket {
            listings: listings.collect(),
            comparables: comparables.collect(),
            price_index: self.price_index,
            leases_signed: self.leases_signed,
            homes_sold: self.homes_sold,
            rent_collected: self.rent_collected,
            sale_volume: self.sale_volume,
        }
    }

    /// What landlords ever got for homes, in cents.
    pub fn rent_collected(&self) -> i64 {
        self.rent_collected
    }

    /// What a landlord asks, as a share of the usual rent.
    pub fn rent_premium(&self, address: Address) -> f64 {
        let listing = self.listings.get(&address);
        listing.map_or(1.0, |listing| listing.rent_premium as f64 / WHOLE)
    }

    /// The cells where homes were sold lately, and for how much of what they should cost. The
    /// oldest first.
    pub fn paid(&self) -> impl Iterator<Item = (usize, f64)> {
        let sales = self.comparables.iter();
        sales.map(|sale| (sale.address.cell, sale.price as f64 / sale.appraisal as f64))
    }

    /// See `asking_price`. `None` before the first month of a building.
    pub fn asking(&self, address: Address, worth: f64) -> Option<Asking> {
        let listing = self.listings.get(&address)?;
        Some(Asking {
            rent_premium: self.rent_premium(address),
            price: self.asking_price(address, worth)?,
            leases: listing.leases,
            sales: listing.sales,
        })
    }

    /// What sellers ask for a home, which should cost `worth` at its rent.
    pub fn asking_price(&self, address: Address, worth: f64) -> Option<f64> {
        let listing = self.listings.get(&address)?;
        let usual = worth / (listing.rent_premium as f64 / WHOLE);
        Some(usual * (self.price_index as f64 / WHOLE) * (listing.price_premium as f64 / WHOLE))
    }

    /// Lets people pay their rent and buy homes for a month, and changes what homes ask.
    /// `buildings` are in order of their addresses.
    pub fn run_month(
        &mut self,
        buildings: &[Building],
        tick: i64,
        ledger: &mut Ledger,
    ) -> Vec<Sale> {
        let sales = buildings
            .iter()
            .filter_map(|building| self.trade(building, tick, ledger))
            .collect();
        let known = buildings.iter().map(|building| building.units.address.cell);
        let known: HashSet<_> = known.collect();
        self.listings
            .retain(|address, _| known.contains(&address.cell));
        self.price_index = self.measure_index();
        sales
    }

    fn trade(&mut self, building: &Building, tick: i64, ledger: &mut Ledger) -> Option<Sale> {
        let units = &building.units;
        if let Some(owner) = building.owner
            && building.rent > 0
        {
            ledger.collect_from_households(owner, building.rent);
        }
        // Landlords who are not in the ledger get theirs as well.
        self.rent_collected += building.rent;
        let Some(listing) = self.listings.get_mut(&units.address) else {
            // Whoever lives there already did not just move in.
            let listing = Listing {
                rent_premium: WHOLE as i64,
                price_premium: WHOLE as i64,
                rented: units.rented,
                owned: units.owner_occupied,
                leases: 0,
                sales: 0,
            };
            self.listings.insert(units.address, listing);
            return None;
        };
        let rent_premium = listing.rent_premium as f64 / WHOLE;
        let worth = building.worth / f64::max(1e-9, rent_premium);
        let leases = i64::max(0, units.rented - listing.rented);
        listing.leases += leases;
        self.leases_signed += leases;
        listing.rent_premium =
            next_rent_premium(units, rent_premium).unwrap_or(listing.rent_premium);

        let sold = i64::max(0, units.owner_occupied - listing.owned);
        let homes = units.owner_occupied + units.listed_for_sale;
        let for_sale = if homes > 0 {
            units.listed_for_sale as f64 / homes as f64
        } else {
            0.0
        };
        let price_premium = listing.price_premium as f64 / WHOLE;
        let asking = worth * (self.price_index as f64 / WHOLE) * price_premium;
        let offer = asking * (1.0 - LARGEST_DISCOUNT * for_sale);
        let price = cents(f64::max(asking * LEAST_PRICE, offer));
        let proceeds = price * sold;
        let mut sale = None;
        if let Some(owner) = building.owner
            && proceeds > 0
        {
            ledger.collect_from_households(owner, proceeds);
            self.comparables.push(Comparable {
                tick,
                address: units.address,
                homes: sold,
                price,
                appraisal: i64::max(1, cents(worth)),
            });
            if self.comparables.len() > KEPT_SALES {
                self.comparables.remove(0);
            }
            listing.sales += sold;
            self.homes_sold += sold;
            self.sale_volume += proceeds;
            sale = Some(Sale {
                address: units.address,
                homes: sold,
                price,
            });
        }
        let step = if for_sale > MOST_FOR_SALE {
            1.0 - PRICE_STEP
        } else if units.listed_for_sale == 0 && sold > 0 {
            1.0 + PRICE_STEP
        } else {
            1.0
        };
        listing.price_premium = premium(price_premium * step);
        listing.rented = units.rented;
        listing.owned = units.owner_occupied;
        sale
    }

    /// The middle of what homes cost lately, compared with what they should have.
    fn measure_index(&self) -> i64 {
        let ratios = self.comparables.iter();
        let mut ratios: Vec<_> = ratios
            .map(|sale| sale.price as f64 / sale.appraisal as f64)
            .collect();
        ratios.sort_by(f64::total_cmp);
        let middle = ratios.len() / 2;
        let Some(&upper) = ratios.get(middle) else {
            return WHOLE as i64;
        };
        let median = if ratios.len() % 2 == 1 {
            upper
        } else {
            f64::midpoint(ratios[middle - 1], upper)
        };
        let weight = f64::min(1.0, ratios.len() as f64 / ENOUGH_SALES);
        let index = weight * median + (1.0 - weight);
        round(clamp(index, LOWEST_INDEX, HIGHEST_INDEX) * WHOLE) as i64
    }
}

/// None if a building has no homes for rent.
fn next_rent_premium(units: &Units, now: f64) -> Option<i64> {
    let homes = units.rented + units.listed_for_rent;
    if homes == 0 {
        return None;
    }
    let vacant = units.listed_for_rent as f64 / homes as f64;
    let step = if vacant > MOST_VACANT {
        1.0 - f64::min(LARGEST_RENT_CUT, (vacant - MOST_VACANT) * 0.25 + 0.005)
    } else if vacant < LEAST_VACANT {
        1.0 + RENT_RAISE
    } else {
        1.0
    };
    Some(premium(now * step))
}

fn premium(value: f64) -> i64 {
    round(clamp(value, LOWEST_PREMIUM, HIGHEST_PREMIUM) * WHOLE) as i64
}

fn is_between(value: i64, lowest: f64, highest: f64) -> bool {
    (lowest * WHOLE..=highest * WHOLE).contains(&(value as f64))
}

fn load_listing(saved: &SavedListing, grid: &Grid) -> Option<(Address, Listing)> {
    let address = Address::parse(&saved.building_id, grid)?;
    let premiums = [saved.rent_premium, saved.price_premium];
    let mut premiums = premiums.into_iter();
    let is_valid = premiums.all(|it| is_between(it, LOWEST_PREMIUM, HIGHEST_PREMIUM))
        && are_counts([saved.rented, saved.owned, saved.leases, saved.sales]);
    is_valid.then_some((
        address,
        Listing {
            rent_premium: saved.rent_premium,
            price_premium: saved.price_premium,
            rented: saved.rented,
            owned: saved.owned,
            leases: saved.leases,
            sales: saved.sales,
        },
    ))
}

fn load_comparable(saved: &SavedComparable, grid: &Grid) -> Option<Comparable> {
    let numbers = [
        saved.tick,
        saved.units,
        saved.price_per_unit,
        saved.appraisal_per_unit,
    ];
    let address = Address::parse(&saved.building_id, grid)?;
    let is_valid = are_counts(numbers) && saved.units > 0 && saved.appraisal_per_unit > 0;
    is_valid.then_some(Comparable {
        tick: saved.tick,
        address,
        homes: saved.units,
        price: saved.price_per_unit,
        appraisal: saved.appraisal_per_unit,
    })
}
