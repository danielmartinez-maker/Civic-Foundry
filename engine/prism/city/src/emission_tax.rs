//! A tax on what factories put into the air. Those that save enough by it use filters
//! without being told to.

use prism_domain::emission_tax::{EmissionRate, SavedEmissionTax};

use crate::air::{FILTER_COST, FILTERED};

/// What the treasury writes in its books.
pub const EMISSION_TAX: &str = "Tax on emissions";
/// Owners buy filters if they save more than this in a cycle of work.
const WORTH_IT: f64 = 0.16;

/// A saved tax that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidEmissionTax;

/// What factories pay in a cycle of work for what one worker emits.
pub const fn price(rate: EmissionRate) -> f64 {
    match rate {
        EmissionRate::None => 0.0,
        EmissionRate::Low => 0.04,
        EmissionRate::Medium => 0.08,
        EmissionRate::High => 0.12,
    }
}

/// All that factories have to know about the air.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmissionRules {
    /// The city makes all of them use filters.
    pub must_filter: bool,
    pub rate: EmissionRate,
}

impl EmissionRules {
    /// Whether a factory with so many jobs uses filters.
    pub fn has_filter(&self, jobs: u32) -> bool {
        let less = price(self.rate) * (1.0 - FILTERED);
        self.must_filter || f64::from(jobs) * (less - FILTER_COST) > WORTH_IT
    }

    /// The part of its dirt that such a factory emits.
    pub(crate) fn emitted(&self, jobs: u32) -> f64 {
        if self.has_filter(jobs) { FILTERED } else { 1.0 }
    }

    /// What such a factory pays for filters in a cycle of work, for each worker.
    pub(crate) fn filter_cost(&self, jobs: u32) -> f64 {
        if self.has_filter(jobs) {
            FILTER_COST
        } else {
            0.0
        }
    }

    /// The tax of such a factory in a cycle of work, for each worker.
    pub(crate) fn tax(&self, jobs: u32) -> f64 {
        price(self.rate) * self.emitted(jobs)
    }
}

/// The rate, and the money that the treasury has not got yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmissionTax {
    rate: EmissionRate,
    collected: f64,
}

impl EmissionTax {
    pub(crate) fn load(saved: Option<SavedEmissionTax>) -> Result<Self, InvalidEmissionTax> {
        let Some(SavedEmissionTax { rate, collected }) = saved else {
            return Ok(Self::default());
        };
        (collected.is_finite() && collected >= 0.0)
            .then_some(Self { rate, collected })
            .ok_or(InvalidEmissionTax)
    }

    pub(crate) fn saved(&self) -> Option<SavedEmissionTax> {
        (*self != Self::default()).then_some(SavedEmissionTax {
            rate: self.rate,
            collected: self.collected,
        })
    }

    pub fn rate(&self) -> EmissionRate {
        self.rate
    }

    pub(crate) fn set_rate(&mut self, rate: EmissionRate) {
        self.rate = rate;
    }

    pub(crate) fn collect(&mut self, amount: f64) {
        self.collected += amount;
    }

    /// Hands over what was paid.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.collected)
    }
}

/// What the tax does to the factories that are open.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmissionOutlook {
    pub factories: usize,
    /// Those that use filters.
    pub filtering: usize,
    /// Dollars until the next time that all books are settled, with the workers of now.
    pub amount: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: [EmissionRate; 4] = [
        EmissionRate::None,
        EmissionRate::Low,
        EmissionRate::Medium,
        EmissionRate::High,
    ];

    fn rules(rate: EmissionRate) -> EmissionRules {
        EmissionRules {
            must_filter: false,
            rate,
        }
    }

    #[test]
    fn large_factories_buy_filters_first() {
        let filtering =
            RATES.map(|rate| (1..=28).filter(move |&jobs| rules(rate).has_filter(jobs)));
        let smallest = filtering.map(|mut it| it.next());
        assert_eq!(smallest[..2], [None, None]);
        let [.., medium, high] = smallest.map(|it| it.unwrap_or(0));
        assert!(medium > 14 && high > 1 && high < 7, "{medium} {high}");
    }

    #[test]
    fn filters_pay_off_for_those_who_choose_them() {
        for rate in RATES {
            for jobs in 1..=28 {
                let free = rules(rate);
                let cost = free.tax(jobs) + free.filter_cost(jobs);
                assert!(cost <= price(rate) + 1e-12);
                let told = EmissionRules {
                    must_filter: true,
                    rate,
                };
                assert!(told.has_filter(jobs));
                assert!((told.tax(jobs) - price(rate) * FILTERED).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn a_tax_that_cannot_be_is_refused() {
        let saved = |collected| SavedEmissionTax {
            rate: EmissionRate::Low,
            collected,
        };
        let good = EmissionTax::load(Some(saved(3.0))).unwrap();
        assert_eq!(good.saved(), Some(saved(3.0)));
        for collected in [-1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                EmissionTax::load(Some(saved(collected))),
                Err(InvalidEmissionTax)
            );
        }
        assert_eq!(EmissionTax::default().saved(), None);
    }
}
