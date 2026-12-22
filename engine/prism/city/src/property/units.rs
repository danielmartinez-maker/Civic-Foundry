//! Homes, each for one household.

use prism_domain::js_math::round;
use serde::Serialize;

use crate::homes::Address;

/// How many people live in a home.
const PEOPLE: f64 = 2.5;

/// The homes in a building. Each counts once.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Units {
    #[serde(skip)]
    pub address: Address,
    pub owner_occupied: i64,
    pub rented: i64,
    pub listed_for_rent: i64,
    pub listed_for_sale: i64,
    /// Empty, and without a price.
    pub vacant: i64,
    /// Empty, in a building that is not in use.
    pub unavailable: i64,
}

/// What is known about a residential building.
#[derive(Clone, Copy, Debug)]
pub struct Dwellings {
    pub address: Address,
    /// Residents who fit.
    pub capacity: f64,
    pub owners: f64,
    pub renters: f64,
    /// Whether people can live there now.
    pub is_available: bool,
    /// Share of the homes that is for rent. None if homes have no price.
    pub rental_share: Option<f64>,
}

/// How many homes people need, or a building has.
pub fn homes_for(capacity: f64) -> i64 {
    i64::max(1, round(capacity / PEOPLE) as i64)
}

impl Units {
    pub fn of(dwellings: &Dwellings) -> Self {
        let taken = |people: f64| (people / PEOPLE - 1e-9).ceil() as i64;
        let count = homes_for(dwellings.capacity);
        let owner_occupied = i64::min(count, taken(dwellings.owners));
        let rented = i64::min(count - owner_occupied, taken(dwellings.renters));
        let free = count - owner_occupied - rented;
        let mut units = Self {
            address: dwellings.address,
            owner_occupied,
            rented,
            listed_for_rent: 0,
            listed_for_sale: 0,
            vacant: 0,
            unavailable: 0,
        };
        if !dwellings.is_available {
            units.unavailable = free;
        } else if let Some(share) = dwellings.rental_share {
            units.listed_for_rent = round(free as f64 * share) as i64;
            units.listed_for_sale = free - units.listed_for_rent;
        } else {
            units.vacant = free;
        }
        units
    }

    pub fn count(&self) -> i64 {
        self.owner_occupied + self.rented + self.open() + self.unavailable
    }

    /// Homes that people could move into.
    pub fn open(&self) -> i64 {
        self.listed_for_rent + self.listed_for_sale + self.vacant
    }
}
