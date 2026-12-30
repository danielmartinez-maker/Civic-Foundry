//! What the city takes.

use prism_domain::compat::city_save::{ByZone, SavedRevenue};

use crate::building_types::Definition;
use crate::zones::ZoneKind;

pub const HIGHEST_RATE: f64 = 0.25;

/// A tax rate that is not a number, below zero or too high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidRate;

/// Why the city cannot have these tax rates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaxRefusal {
    /// Not a number, below zero or too high for any city.
    Rate,
    /// The council allows none above those of the day when the mayor was defeated.
    Council,
    /// The region allows none below those that it set, while the city owes it money.
    Region,
}

impl From<InvalidRate> for TaxRefusal {
    fn from(_: InvalidRate) -> Self {
        Self::Rate
    }
}

/// What can be taxed in a zone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Base {
    pub buildings: usize,
    pub value: f64,
}

/// What buildings pay with one set of rates and another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comparison {
    /// Homes, shops and industry.
    pub bases: [Base; 3],
    pub now: SavedRevenue,
    pub then: SavedRevenue,
}

/// Shares of the tax base of buildings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taxes {
    rates: ByZone,
}

impl Taxes {
    pub fn new(rates: ByZone) -> Result<Self, InvalidRate> {
        let is_rate = |rate: f64| (0.0..=HIGHEST_RATE).contains(&rate);
        let is_valid =
            is_rate(rates.residential) && is_rate(rates.commercial) && is_rate(rates.industrial);
        is_valid.then_some(Self { rates }).ok_or(InvalidRate)
    }

    pub fn rates(&self) -> &ByZone {
        &self.rates
    }

    /// What these buildings would pay now and with other rates, each times the factor of its
    /// area. `None` if a rate is invalid.
    pub fn compare<'a>(
        &self,
        buildings: impl Iterator<Item = (&'a Definition, f64)> + Clone,
        draft: ByZone,
    ) -> Option<Comparison> {
        self.compare_assessed(
            buildings.map(|(building, factor)| (building.zone, building.tax_base, factor)),
            draft,
        )
    }

    /// Assess only actual occupied taxable lots, after any individual appeal.
    pub(crate) fn compare_assessed(
        &self,
        buildings: impl Iterator<Item = (ZoneKind, f64, f64)> + Clone,
        draft: ByZone,
    ) -> Option<Comparison> {
        let draft = Self::new(draft).ok()?;
        let mut bases = [Base::default(); 3];
        for (zone, value, _) in buildings.clone() {
            let base = &mut bases[zone as usize - 1];
            base.buildings += 1;
            base.value += value;
        }
        Some(Comparison {
            bases,
            now: self.assessed_revenue(buildings.clone()),
            then: draft.assessed_revenue(buildings),
        })
    }

    /// `buildings` are those in use, row by row, with what their areas make of the rates.
    pub fn revenue<'a>(
        &self,
        buildings: impl Iterator<Item = (&'a Definition, f64)>,
    ) -> SavedRevenue {
        self.assessed_revenue(
            buildings.map(|(building, factor)| (building.zone, building.tax_base, factor)),
        )
    }

    pub(crate) fn assessed_revenue(
        &self,
        buildings: impl Iterator<Item = (ZoneKind, f64, f64)>,
    ) -> SavedRevenue {
        let mut revenue = SavedRevenue::default();
        for (zone, value, factor) in buildings {
            let (rate, sum) = match zone {
                ZoneKind::Residential => (self.rates.residential, &mut revenue.residential),
                ZoneKind::Commercial => (self.rates.commercial, &mut revenue.commercial),
                ZoneKind::Industrial => (self.rates.industrial, &mut revenue.industrial),
            };
            let tax = value * rate * factor;
            *sum += tax;
            revenue.total += tax;
        }
        revenue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_have_limits() {
        let with = |residential| {
            Taxes::new(ByZone {
                residential,
                commercial: 0.1,
                industrial: 0.25,
            })
        };
        assert!(with(0.0).is_ok());
        assert_eq!(with(0.26), Err(InvalidRate));
        assert_eq!(with(-0.01), Err(InvalidRate));
        assert_eq!(with(f64::NAN), Err(InvalidRate));
    }

    #[test]
    fn each_zone_pays_its_own_rate() {
        let taxes = Taxes::new(ByZone {
            residential: 0.5 / 4.0,
            commercial: 0.25,
            industrial: 0.0,
        });
        let zones = ["residential", "commercial", "industrial"];
        let buildings: Vec<_> = crate::definitions::Definitions::stock()
            .buildings()
            .to_vec();
        let first = |zone: &str| {
            let is_in = |it: &&&Definition| it.zone.name() == zone;
            **buildings.iter().find(is_in).unwrap()
        };
        let one_each = zones.map(first);
        let revenue = taxes.unwrap().revenue(one_each.iter().map(|it| (it, 1.0)));
        assert_eq!(revenue.residential, one_each[0].tax_base / 8.0);
        assert_eq!(revenue.commercial, one_each[1].tax_base / 4.0);
        assert_eq!(revenue.industrial, 0.0);
        assert_eq!(revenue.total, revenue.residential + revenue.commercial);
    }

    #[test]
    fn rates_can_be_tried_without_changing_them() {
        let rates = |residential| ByZone {
            residential,
            commercial: 0.0,
            industrial: 0.0,
        };
        let taxes = Taxes::new(rates(0.125)).unwrap();
        let is_home = |it: &&Definition| it.zone == ZoneKind::Residential;
        let homes: Vec<_> = crate::definitions::Definitions::stock()
            .buildings()
            .iter()
            .copied()
            .filter(is_home)
            .take(2)
            .collect();
        let value: f64 = homes.iter().map(|it| it.tax_base).sum();
        let with = |rate| taxes.compare(homes.iter().map(|&it| (it, 1.0)), rates(rate));

        let comparison = with(0.25).unwrap();
        let base = Base {
            buildings: 2,
            value,
        };
        assert_eq!(comparison.bases, [base, Base::default(), Base::default()]);
        assert_eq!(comparison.now.total * 2.0, comparison.then.total);
        assert_eq!(with(0.3), None);
        assert_eq!(taxes.rates().residential, 0.125);
    }
}
