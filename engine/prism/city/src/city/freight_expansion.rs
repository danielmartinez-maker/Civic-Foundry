//! Municipal contracts add capacity to the existing carrier fleet.

use super::City;

const SLOTS: u64 = 5;
const MAX_CAPACITY: u64 = 200;
const COST: f64 = 2_500.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quote {
    pub before: u64,
    pub after: u64,
    pub cost: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Capacity,
    Changed,
    InsufficientFunds,
}

impl City {
    /// One contract adds five concurrent dispatch slots, never trucks or cargo.
    pub fn quote_freight_expansion(&self) -> Result<Quote, Refusal> {
        let before = self.economy.freight_dispatch_capacity();
        let after = before
            .checked_add(SLOTS)
            .filter(|after| *after <= MAX_CAPACITY)
            .ok_or(Refusal::Capacity)?;
        Ok(Quote {
            before,
            after,
            cost: COST,
        })
    }

    pub(super) fn do_expand_freight_slots(&mut self, expected: u64) -> Result<Quote, Refusal> {
        let quote = self.quote_freight_expansion()?;
        if quote.before != expected {
            return Err(Refusal::Changed);
        }
        self.treasury
            .try_debit(quote.cost, "Municipal freight capacity contract".to_owned())
            .map_err(|_| Refusal::InsufficientFunds)?;
        self.economy.expand_dispatch_capacity(quote.after);
        Ok(quote)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_world::terrain_generator::Preset;
    use prism_world::world::World;

    #[test]
    fn paid_freight_slots_refuse_low_cash_and_legacy_capacity_without_mutation() {
        let world = World::generate(42, 24, 16, 30.0, Preset::Plain).unwrap();
        let mut poor = City::found(&world, 2_499.0).unwrap();
        let expected = poor.quote_freight_expansion().unwrap().before;
        let before = poor.save_file().unwrap();
        assert_eq!(
            poor.expand_freight_slots(expected),
            Err(Refusal::InsufficientFunds)
        );
        assert_eq!(poor.save_file().unwrap(), before);

        let city = City::found(&world, 10_000.0).unwrap();
        let mut legacy: serde_json::Value =
            serde_json::from_slice(&city.save_file().unwrap()).unwrap();
        legacy["economyDomain"]["freightVehicles"]["dispatchCapacity"] = serde_json::json!(201);
        let mut loaded = City::load(&serde_json::to_vec(&legacy).unwrap()).unwrap();
        let before = loaded.save_file().unwrap();
        assert_eq!(loaded.quote_freight_expansion(), Err(Refusal::Capacity));
        assert_eq!(loaded.expand_freight_slots(201), Err(Refusal::Capacity));
        assert_eq!(loaded.save_file().unwrap(), before);
    }
}
