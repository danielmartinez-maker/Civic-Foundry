//! What goods and work cost now, compared to usual.
//!
//! Prices follow what is there: goods that firms lack get dearer, and those that nobody
//! needs get cheaper. The region sells for more what the city buys much of, and pays less for
//! what it sends. Wages rise for skills that firms cannot find, and fall a little for those
//! that many people offer. All of that happens once a month, by small steps and within limits.

use crate::Invalid;
use prism_domain::economy::SavedMarkets;

use crate::economy::sectors::SKILLS;
use crate::economy::stocks::{ByGood, COMMODITIES, GOODS};

type BySkill = [f64; SKILLS];

/// The dearest and cheapest that goods get, compared to usual.
pub const PRICES: [f64; 2] = [0.7, 1.4];
/// The same in the region.
pub const REGION: [f64; 2] = [0.75, 1.25];
/// The least and the most that work costs. People do not take much less.
pub const WAGES: [f64; 2] = [0.92, 1.3];

/// Firms usually have so much of what they would like to have in stock.
const USUAL_STOCK: f64 = 0.6;
/// Units of each good that the region can send or take in a month before they cost the most
/// or the least there.
const REGIONAL_SUPPLY: f64 = 500.0;
/// How much of the way to the price that fits is made in a month.
const PRICE_STEP: f64 = 0.15;
const REGION_STEP: f64 = 0.1;
const WAGE_STEP: f64 = 0.05;

/// All are 1 at first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Markets {
    /// What goods cost in the city.
    pub goods: ByGood,
    /// What they cost in the region.
    pub region: ByGood,
    /// What work costs, by skill.
    pub wages: BySkill,
    /// What came from the region this month, less what went there.
    pub(crate) bought: ByGood,
    pub(super) domestic_price_lock: bool,
}

impl Default for Markets {
    fn default() -> Self {
        Self {
            goods: [1.0; GOODS],
            region: [1.0; GOODS],
            wages: [1.0; SKILLS],
            bought: [0.0; GOODS],
            domestic_price_lock: false,
        }
    }
}

/// What a skill is worth to firms now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Search {
    /// Jobs that nobody took.
    pub open: u64,
    /// People without work.
    pub idle: u64,
    /// All jobs that need it.
    pub jobs: u64,
    /// Everyone who has it.
    pub people: u64,
}

impl Markets {
    pub(crate) fn load(saved: Option<SavedMarkets>) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let SavedMarkets {
            goods,
            region,
            wages,
            bought,
            domestic_price_lock,
        } = saved;
        // Older cities and those without mods only have the goods of the game.
        let padded = |values: Vec<f64>, usual: f64| {
            let is_possible = (COMMODITIES.len()..=GOODS).contains(&values.len());
            let mut all = [usual; GOODS];
            all.iter_mut().zip(values).for_each(|(to, it)| *to = it);
            is_possible.then_some(all).ok_or(Invalid("markets"))
        };
        let (goods, region) = (padded(goods, 1.0)?, padded(region, 1.0)?);
        let bought = padded(bought, 0.0)?;
        let are_within = |values: &[f64], [low, high]: [f64; 2]| {
            values.iter().all(|it| (low..=high).contains(it))
        };
        let is_possible = are_within(&goods, PRICES)
            && are_within(&region, REGION)
            && are_within(&wages, WAGES)
            && are_within(&bought, [-1e12, 1e12]);
        is_possible
            .then_some(Self {
                goods,
                region,
                wages,
                bought,
                domestic_price_lock,
            })
            .ok_or(Invalid("markets"))
    }

    /// `None` if everything costs what it usually does.
    pub(crate) fn saved(&self) -> Option<SavedMarkets> {
        let list = |values: ByGood, usual: f64| {
            let last = values.iter().rposition(|it| *it != usual);
            let count = last.map_or(0, |at| at + 1).max(COMMODITIES.len());
            values[..count].to_vec()
        };
        (*self != Self::default()).then_some(SavedMarkets {
            goods: list(self.goods, 1.0),
            region: list(self.region, 1.0),
            wages: self.wages,
            bought: list(self.bought, 0.0),
            domestic_price_lock: self.domestic_price_lock,
        })
    }

    /// Ends a month. `stocks` has what firms hold of each good and what they would like to,
    /// and `work` what they looked for.
    pub(crate) fn pass_month(&mut self, stocks: [[f64; 2]; GOODS], work: [Search; SKILLS]) {
        for (price, [have, want]) in self.goods.iter_mut().zip(stocks) {
            let missing = if want > 0.0 {
                1.0 - have / (want * USUAL_STOCK)
            } else {
                0.0
            };
            *price = follow(*price, missing, PRICES, PRICE_STEP);
        }
        for (price, bought) in self.region.iter_mut().zip(&mut self.bought) {
            *price = follow(*price, *bought / REGIONAL_SUPPLY, REGION, REGION_STEP);
            *bought = 0.0;
        }
        for (wage, search) in self.wages.iter_mut().zip(work) {
            let Search {
                open,
                idle,
                jobs,
                people,
            } = search;
            let all = jobs.max(people).max(1) as f64;
            // Firms notice a few open jobs.
            let missing = 4.0 * (open as f64 - idle as f64) / all;
            *wage = follow(*wage, missing, WAGES, WAGE_STEP);
        }
    }

    /// How much people buy, of what they usually do.
    pub(crate) fn appetite(&self) -> f64 {
        let price = self.goods[prism_domain::economy::Commodity::ConsumerGoods as usize];
        1.0 / price.sqrt()
    }
}

/// Goes a step from a value towards the one that fits. That is 1 if nothing is missing, and
/// the limits if it lacks everything or there is far too much.
fn follow(now: f64, missing: f64, [low, high]: [f64; 2], step: f64) -> f64 {
    let missing = missing.clamp(-1.0, 1.0);
    let room = if missing > 0.0 { high - 1.0 } else { 1.0 - low };
    let aim = 1.0 + missing * room;
    (now + (aim - now) * step).clamp(low, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: [Search; 3] = [Search {
        open: 0,
        idle: 0,
        jobs: 10,
        people: 10,
    }; 3];

    fn after(months: usize, stocks: [f64; 2], bought: f64, work: Search) -> Markets {
        let mut markets = Markets::default();
        for _ in 0..months {
            markets.bought = [bought; GOODS];
            markets.pass_month([stocks; GOODS], [work; 3]);
        }
        markets
    }

    #[test]
    fn scarce_commodity_price_rises_and_glut_falls() {
        let price = |stocks| after(60, stocks, 0.0, CALM[0]).goods[0];
        assert_eq!(price([6.0, 10.0]), 1.0);
        assert_eq!(price([0.0, 0.0]), 1.0);
        let (scarce, plenty) = (price([0.0, 10.0]), price([30.0, 10.0]));
        assert!(scarce > 1.39 && scarce <= PRICES[1], "{scarce}");
        assert!((PRICES[0]..0.71).contains(&plenty), "{plenty}");
        assert!(price([3.0, 10.0]) < scarce);
    }

    #[test]
    fn import_price_moves_with_regional_supply() {
        let price = |bought| after(60, [6.0, 10.0], bought, CALM[0]).region[1];
        assert_eq!(price(0.0), 1.0);
        assert!(price(400.0) > 1.15 && price(400.0) <= REGION[1]);
        assert!(price(-400.0) < 0.85 && price(-400.0) >= REGION[0]);
        assert_eq!(after(1, [6.0, 10.0], 400.0, CALM[0]).bought, [0.0; GOODS]);
    }

    #[test]
    fn tight_labor_market_raises_wages() {
        let wage = |open, idle| {
            let work = Search {
                open,
                idle,
                jobs: 100,
                people: 100,
            };
            after(120, [6.0, 10.0], 0.0, work).wages[2]
        };
        assert_eq!(wage(5, 5), 1.0);
        assert!(wage(30, 0) > 1.29);
        assert!(wage(5, 0) > 1.0 && wage(5, 0) < wage(30, 0));
        assert!(wage(0, 60) < 1.0 && wage(0, 60) >= WAGES[0]);
    }

    #[test]
    fn impossible_prices_are_refused() {
        let good = SavedMarkets {
            goods: vec![1.1; 3],
            region: vec![0.9; 3],
            wages: [1.2; 3],
            bought: vec![5.0, -3.0, 0.0],
            domestic_price_lock: false,
        };
        let markets = Markets::load(Some(good.clone())).unwrap();
        assert_eq!(markets.saved(), Some(good.clone()));
        assert_eq!(Markets::load(None).unwrap().saved(), None);
        for wrong in [
            SavedMarkets {
                goods: vec![1.0, 1.0, 2.0],
                ..good.clone()
            },
            SavedMarkets {
                region: vec![0.5, 1.0, 1.0],
                ..good.clone()
            },
            SavedMarkets {
                wages: [1.0, f64::NAN, 1.0],
                ..good.clone()
            },
            SavedMarkets {
                region: vec![1.0; 8],
                ..good.clone()
            },
            SavedMarkets {
                bought: vec![f64::INFINITY, 0.0, 0.0],
                ..good.clone()
            },
        ] {
            assert_eq!(Markets::load(Some(wrong)), Err(Invalid("markets")));
        }
    }
}
