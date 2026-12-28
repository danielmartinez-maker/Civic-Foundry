//! The money of firms. All of it moves between accounts, in whole cents, so that the sum
//! stays zero.

use prism_domain::economy::{
    Balances, Financials, FirmKind, SavedAccount, SavedAccounts, Sector, Statement,
};
use prism_domain::js_math::{MAX_SAFE_INTEGER, round};

use crate::economy::firms::{FIRM, Firm};
use crate::economy::names::Number;
use crate::economy::sectors::Profile;
use crate::profit_tax::ProfitRate;
use crate::subsidies::Support;

pub const WAGE_PER_JOB: f64 = 0.35;
/// Cycles of work between two settlements.
pub const CYCLES_PER_SETTLEMENT: f64 = 5.0;
const INTEREST: f64 = 0.02;
/// These three are in payrolls between two settlements.
const CREDIT_LIMIT: f64 = 6.0;
const CASH_BUFFER: f64 = 1.0;
const BUFFER_TO_GROW: f64 = 2.0;

const JOBS_PER_STEP: u32 = 2;
/// A firm shrinks if this share of its jobs is vacant.
const VACANCY_TO_SHRINK: f64 = 0.5;
/// What a new job costs, compared to a cycle of upkeep.
const GROWTH_COST: f64 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Account {
    pub sector: Sector,
    pub cash: i64,
    pub debt: i64,
    /// The last settlement.
    pub last: Statement,
    pub revenue: i64,
    pub profit: i64,
    pub settlements: u64,
    /// What the goods in stock cost at the last settlement, if anyone counted.
    pub stock: Option<i64>,
}

impl Account {
    /// Without any history.
    pub fn open(sector: Sector) -> Self {
        Self {
            sector,
            cash: 0,
            debt: 0,
            last: Statement::default(),
            revenue: 0,
            profit: 0,
            settlements: 0,
            stock: Some(0),
        }
    }
}

/// What firms and everyone else paid each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    pub balances: Balances,
    pub flows: Statement,
    pub written_off: i64,
    pub insolvencies: u64,
}

/// How a settlement ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Insolvent,
    /// With this many jobs from now on.
    Solvent(u32),
}

/// Saved accounts that do not add up, or do not belong to the firms that are open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidAccounts;

impl Ledger {
    /// Gives the saved accounts to their firms, which must be all that are open.
    pub fn load<'a>(
        saved: SavedAccounts,
        mut find: impl FnMut(Number) -> Option<&'a mut Firm>,
    ) -> Result<Self, InvalidAccounts> {
        let is_safe = |amount: i64| amount.unsigned_abs() <= MAX_SAFE_INTEGER as u64;
        let is_amount = |amount: i64| amount >= 0 && is_safe(amount);
        let mut total = 0_i128;
        for saved in saved.accounts {
            let number = Number::read(FIRM, &saved.firm_id).ok_or(InvalidAccounts)?;
            let firm = find(number).ok_or(InvalidAccounts)?;
            let is_valid = firm.is_open()
                && firm.account.is_none()
                && Profile::of(saved.sector).kind == firm.kind
                && [saved.cash, saved.debt, saved.cumulative_revenue]
                    .into_iter()
                    .all(is_amount)
                && lines(&saved.last).into_iter().all(is_amount)
                && is_safe(saved.cumulative_profit)
                && is_safe(saved.last.stocked)
                && saved.stock.is_none_or(is_amount)
                && saved.cycles <= MAX_SAFE_INTEGER as u64;
            if !is_valid {
                return Err(InvalidAccounts);
            }
            total += i128::from(saved.cash);
            firm.account = Some(Account {
                sector: saved.sector,
                cash: saved.cash,
                debt: saved.debt,
                last: saved.last,
                revenue: saved.cumulative_revenue,
                profit: saved.cumulative_profit,
                settlements: saved.cycles,
                stock: saved.stock,
            });
        }
        let Balances {
            households,
            landlords,
            utilities,
            lenders,
            municipal,
            region,
        } = saved.balances;
        let balances = [households, landlords, utilities, lenders, municipal, region];
        total += balances.into_iter().map(i128::from).sum::<i128>();
        let is_valid = total == 0
            && balances.into_iter().all(is_safe)
            && lines(&saved.flows).into_iter().all(is_amount)
            && is_safe(saved.flows.stocked)
            && is_amount(saved.written_off)
            && saved.insolvencies <= MAX_SAFE_INTEGER as u64;
        if !is_valid {
            return Err(InvalidAccounts);
        }
        Ok(Self {
            balances: saved.balances,
            flows: saved.flows,
            written_off: saved.written_off,
            insolvencies: saved.insolvencies,
        })
    }

    pub fn saved<'a>(&self, firms: impl Iterator<Item = &'a Firm>) -> SavedAccounts {
        let accounts = firms.filter_map(|firm| {
            let account = firm.account?;
            Some(SavedAccount {
                firm_id: format!("{FIRM}{}", firm.number.0),
                sector: account.sector,
                cash: account.cash,
                debt: account.debt,
                last: account.last,
                cumulative_revenue: account.revenue,
                cumulative_profit: account.profit,
                cycles: account.settlements,
                stock: account.stock,
            })
        });
        SavedAccounts {
            accounts: accounts.collect(),
            balances: self.balances,
            flows: self.flows,
            written_off: self.written_off,
            insolvencies: self.insolvencies,
        }
    }

    /// Books what a firm earned and spent, and lends it what it lacks. Banks lend it more if
    /// the city vouches for so many cents.
    pub fn settle(
        &mut self,
        firm: &mut Firm,
        values: &Financials,
        tax_rate: f64,
        profit_rate: &ProfitRate,
        support: &Support,
        cover: i64,
    ) -> Verdict {
        let sector = firm.sector();
        let mut account = firm.account.unwrap_or_else(|| Account::open(sector));
        let profile = Profile::of(account.sector);
        let jobs = f64::from(firm.job_capacity);
        let revenue = cents(values.revenue * profile.price_multiplier);
        let mut lines = Statement {
            revenue,
            inputs: cents(values.input_cost),
            stocked: stocked(firm),
            payroll: cents(values.wage_cost * profile.wage_multiplier),
            rent: cents(jobs * profile.rent_per_job * CYCLES_PER_SETTLEMENT),
            utilities: cents(values.utility_cost * profile.energy_intensity),
            water: cents(values.water_cost),
            sewage: cents(values.sewage_cost),
            logistics: cents(values.logistics_cost),
            taxes: round(revenue as f64 * f64::max(0.0, tax_rate)) as i64,
            profit_tax: 0,
            subsidy: 0,
            emission_tax: cents(values.emission_cost),
            interest: round(account.debt as f64 * INTEREST) as i64,
            capex: cents(jobs * profile.capex_per_job * CYCLES_PER_SETTLEMENT),
        };
        lines.subsidy = support.due(&lines, firm.kind);
        lines.profit_tax = profit_rate.due(&lines, account.settlements);
        let balances = &mut self.balances;
        *match firm.kind {
            FirmKind::RetailLocal => &mut balances.households,
            _ => &mut balances.region,
        } -= lines.revenue;
        balances.region += lines.inputs + lines.logistics + lines.capex;
        balances.households += lines.payroll;
        balances.landlords += lines.rent;
        balances.utilities += lines.utilities;
        balances.municipal += lines.taxes + lines.profit_tax + lines.emission_tax - lines.subsidy;
        balances.lenders += lines.interest;
        // Water and sewage are paid already, and goods in stock are no money.
        account.cash += profit(&lines) + lines.water + lines.sewage - lines.stocked - lines.capex;
        account.stock = Some(cost_of_stock(firm));
        add(&mut self.flows, &lines);

        let payroll = |jobs, cycles| payroll(jobs, profile, cycles);
        if account.cash < 0 {
            self.lend(&mut account);
        } else {
            let spare = i64::max(0, account.cash - payroll(firm.job_capacity, CASH_BUFFER));
            self.repay(&mut account, spare);
        }
        account.last = lines;
        account.settlements += 1;
        account.revenue += lines.revenue;
        account.profit += profit(&lines);

        let limit = payroll(firm.job_capacity, CREDIT_LIMIT) + cents(firm.stocks.value()) + cover;
        let verdict = if account.debt > limit {
            self.insolvencies += 1;
            Verdict::Insolvent
        } else {
            Verdict::Solvent(self.resize(firm, &mut account, profile))
        };
        firm.account = Some(account);
        verdict
    }

    /// Takes money for water from a firm, which borrows what it lacks. Returns the cents.
    pub fn pay_for_water(&mut self, firm: &mut Firm, amount: f64) -> i64 {
        let due = cents(amount);
        let Some(mut account) = firm.account.filter(|_| due > 0) else {
            return 0;
        };
        account.cash -= due;
        self.balances.municipal += due;
        self.lend(&mut account);
        firm.account = Some(account);
        firm.book().water_cost += due as f64 / 100.0;
        due
    }

    /// Takes money for sewage from a firm, which borrows what it lacks. Returns the cents.
    pub fn pay_for_sewage(&mut self, firm: &mut Firm, amount: f64) -> i64 {
        let due = cents(amount);
        let Some(mut account) = firm.account.filter(|_| due > 0) else {
            return 0;
        };
        account.cash -= due;
        self.balances.municipal += due;
        self.lend(&mut account);
        firm.account = Some(account);
        firm.book().sewage_cost += due as f64 / 100.0;
        due
    }

    /// Turns cash that a firm does not have into debt.
    fn lend(&mut self, account: &mut Account) {
        let missing = i64::max(0, -account.cash);
        account.cash += missing;
        account.debt += missing;
        self.balances.lenders -= missing;
    }

    fn repay(&mut self, account: &mut Account, spare: i64) {
        let paid = i64::min(account.debt, spare);
        account.cash -= paid;
        account.debt -= paid;
        self.balances.lenders += paid;
    }

    /// Full and profitable firms pay to grow. Those with many vacancies shrink.
    fn resize(&mut self, firm: &Firm, account: &mut Account, profile: &Profile) -> u32 {
        let jobs = firm.job_capacity;
        let (fewest, most) = firm.trade().job_range();
        let many = (f64::from(jobs) * VACANCY_TO_SHRINK).ceil();
        if jobs > fewest && f64::from(firm.vacancies) >= many {
            return jobs.saturating_sub(JOBS_PER_STEP).max(fewest);
        }
        if jobs >= most
            || firm.vacancies > 0
            || firm.filled_jobs < jobs
            || profit(&account.last) <= 0
        {
            return jobs;
        }
        let added = u32::min(JOBS_PER_STEP, most - jobs);
        let cost = cents(f64::from(added) * profile.capex_per_job * GROWTH_COST);
        if account.cash < cost + payroll(jobs + added, profile, BUFFER_TO_GROW) {
            return jobs;
        }
        account.cash -= cost;
        account.last.capex += cost;
        self.balances.region += cost;
        self.flows.capex += cost;
        jobs + added
    }

    /// Closes an account. Cash pays the debts first, and owners get the rest. The city vouched
    /// for so many cents of the debts. Returns what it has to pay.
    pub fn close(&mut self, account: Account, cover: i64) -> i64 {
        let mut account = account;
        let cash = account.cash;
        self.repay(&mut account, cash);
        let paid = i64::min(account.debt, cover);
        self.balances.municipal -= paid;
        self.balances.lenders += paid;
        self.written_off += account.debt - paid;
        self.balances.households += account.cash;
        paid
    }
}

fn cents(amount: f64) -> i64 {
    if amount.is_finite() {
        i64::max(0, round(amount * 100.0) as i64)
    } else {
        0
    }
}

/// How much a firm can owe without any goods, in cents.
pub fn credit_limit(firm: &Firm, sector: Sector) -> i64 {
    payroll(firm.job_capacity, Profile::of(sector), CREDIT_LIMIT)
}

/// Wages for a number of settlements, if all jobs are filled.
fn payroll(jobs: u32, profile: &Profile, settlements: f64) -> i64 {
    cents(
        f64::from(jobs)
            * WAGE_PER_JOB
            * profile.wage_multiplier
            * CYCLES_PER_SETTLEMENT
            * settlements,
    )
}

fn cost_of_stock(firm: &Firm) -> i64 {
    cents(firm.stocks.cost(firm.trade()))
}

/// How much more the goods in stock cost than at the last settlement, in cents. Nothing if
/// nobody counted then.
pub fn stocked(firm: &Firm) -> i64 {
    let before = firm.account.map_or(Some(0), |account| account.stock);
    before.map_or(0, |before| cost_of_stock(firm) - before)
}

/// Goods that are still in stock are no costs. Investments do not count.
pub fn profit(lines: &Statement) -> i64 {
    let costs = lines.inputs
        + lines.payroll
        + lines.rent
        + lines.utilities
        + lines.water
        + lines.sewage
        + lines.logistics
        + lines.taxes
        + lines.profit_tax
        + lines.emission_tax
        + lines.interest;
    lines.revenue + lines.subsidy + lines.stocked - costs
}

/// All that cannot be below zero.
fn lines(statement: &Statement) -> [i64; 14] {
    let Statement {
        revenue,
        inputs,
        stocked: _,
        payroll,
        rent,
        utilities,
        water,
        sewage,
        logistics,
        taxes,
        profit_tax,
        subsidy,
        emission_tax,
        interest,
        capex,
    } = *statement;
    [
        revenue,
        inputs,
        payroll,
        rent,
        utilities,
        water,
        sewage,
        logistics,
        taxes,
        profit_tax,
        subsidy,
        emission_tax,
        interest,
        capex,
    ]
}

fn add(sum: &mut Statement, lines: &Statement) {
    sum.revenue += lines.revenue;
    sum.inputs += lines.inputs;
    sum.stocked += lines.stocked;
    sum.payroll += lines.payroll;
    sum.rent += lines.rent;
    sum.utilities += lines.utilities;
    sum.water += lines.water;
    sum.sewage += lines.sewage;
    sum.logistics += lines.logistics;
    sum.taxes += lines.taxes;
    sum.profit_tax += lines.profit_tax;
    sum.subsidy += lines.subsidy;
    sum.emission_tax += lines.emission_tax;
    sum.interest += lines.interest;
    sum.capex += lines.capex;
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_domain::economy::{Commodity, FirmStatus};

    fn shop() -> Firm {
        Firm {
            status: FirmStatus::Operating,
            filled_jobs: 8,
            ..Firm::forming(Number(1), 0, FirmKind::RetailLocal, 0)
        }
    }

    fn total(ledger: &Ledger, firm: &Firm) -> i64 {
        let all = ledger.balances;
        let others = all.households + all.landlords + all.utilities;
        let cash = firm.account.map_or(0, |account| account.cash);
        others + all.lenders + all.municipal + all.region + cash
    }

    #[test]
    fn money_only_moves() {
        let mut ledger = Ledger::default();
        let mut firm = shop();
        let good = Financials {
            revenue: 900.0,
            input_cost: 100.5,
            wage_cost: 14.0,
            ..Financials::default()
        };
        assert_eq!(
            ledger.settle(
                &mut firm,
                &good,
                0.1,
                &ProfitRate::default(),
                &Support::default(),
                0
            ),
            Verdict::Solvent(10)
        );
        assert_eq!(total(&ledger, &firm), 0);
        let bad = Financials {
            input_cost: 1200.0,
            ..Financials::default()
        };
        assert_eq!(
            ledger.settle(
                &mut firm,
                &bad,
                0.1,
                &ProfitRate::default(),
                &Support::default(),
                0
            ),
            Verdict::Insolvent
        );
        let account = firm.account.unwrap();
        assert_eq!(account.cash, 0);
        assert!(account.debt > 0);
        assert_eq!(total(&ledger, &firm), 0);

        ledger.close(firm.account.take().unwrap(), 0);
        assert_eq!(ledger.written_off, account.debt);
        assert_eq!(total(&ledger, &firm), 0);
    }

    #[test]
    fn goods_in_stock_are_no_loss() {
        let mut ledger = Ledger::default();
        let mut firm = shop();
        firm.stocks.put(Commodity::ConsumerGoods, 20.0);
        let bought = Financials {
            input_cost: 480.0,
            ..Financials::default()
        };
        assert_eq!(stocked(&firm), 48_000);
        ledger.settle(
            &mut firm,
            &bought,
            0.1,
            &ProfitRate::default(),
            &Support::default(),
            0,
        );
        let account = firm.account.unwrap();
        let rent = account.last.rent;
        assert_eq!(profit(&account.last), -rent);
        assert_eq!(account.debt, 48_000 + rent + account.last.capex);
        assert_eq!(total(&ledger, &firm), 0);

        // What they sell is a cost, also if they buy nothing.
        firm.stocks.take(Commodity::ConsumerGoods, 5.0);
        assert_eq!(stocked(&firm), -12_000);
        ledger.settle(
            &mut firm,
            &Financials::default(),
            0.1,
            &ProfitRate::default(),
            &Support::default(),
            0,
        );
        let last = firm.account.unwrap().last;
        assert_eq!(profit(&last), -12_000 - last.rent - last.interest);
        assert_eq!(total(&ledger, &firm), 0);
    }

    #[test]
    fn saves_only_have_stock_that_can_be() {
        use crate::city::City;

        let mut city = City::living().ok().unwrap();
        while city.tick < 750 {
            city.step().unwrap();
        }
        let save = serde_json::to_value(city.saved()).unwrap();
        let load = |stock: serde_json::Value| {
            let mut save = save.clone();
            save["firmAccounts"]["accounts"][0]["stock"] = stock;
            City::load(&serde_json::to_vec(&save).unwrap())
        };
        assert!(save["firmAccounts"]["accounts"][0]["stock"].is_i64());
        assert!(load(12.into()).is_ok());
        assert!(load(serde_json::Value::Null).is_ok(), "as in older saves");
        assert!(load((-1).into()).is_err());
        assert!(load(0.5.into()).is_err());
    }

    /// With all workers, enough goods and usual taxes, over one settlement.
    #[test]
    fn every_kind_of_firm_can_live_from_its_work() {
        use crate::economy::stocks::{Conditions, price, shop_price};

        let ideal = Conditions {
            cluster: 1.0,
            utility_ratio: 1.0,
            service_ratio: 1.0,
            attendance: 1.0,
            local_demand: 1.0,
            know_how: 1.0,
        };
        for kind in [
            FirmKind::RetailLocal,
            FirmKind::WholesaleLogistics,
            FirmKind::LightManufacturing,
            FirmKind::AssemblyManufacturing,
        ] {
            let mut firm = Firm::forming(Number(1), 0, kind, 0);
            firm.status = FirmStatus::Operating;
            firm.filled_jobs = firm.job_capacity;
            let trade = firm.trade();
            firm.stocks.prepare(trade);
            let bought = 20.0;
            firm.stocks.put(trade.consumes.commodity, bought);
            let jobs = f64::from(firm.filled_jobs);
            let mut values = Financials {
                input_cost: bought * price(trade.consumes.commodity),
                wage_cost: jobs * WAGE_PER_JOB * CYCLES_PER_SETTLEMENT,
                utility_cost: jobs * 0.08 * CYCLES_PER_SETTLEMENT,
                ..Financials::default()
            };
            for _ in 0..CYCLES_PER_SETTLEMENT as usize {
                let units = firm.work(&ideal).units;
                values.revenue += match trade.produces {
                    None => units * shop_price(trade.consumes.commodity),
                    Some(output) => {
                        firm.stocks.take(output.commodity, units);
                        units * price(output.commodity)
                    }
                };
            }
            Ledger::default().settle(
                &mut firm,
                &values,
                0.1,
                &ProfitRate::default(),
                &Support::default(),
                0,
            );
            let last = firm.account.unwrap().last;
            assert!(profit(&last) > 0, "{kind:?}: {last:?}");
        }
    }

    #[test]
    fn stock_that_nobody_counted_is_neither_gain_nor_loss() {
        let mut firm = shop();
        firm.stocks.put(Commodity::ConsumerGoods, 20.0);
        firm.account = Some(Account {
            stock: None,
            ..Account::open(firm.sector())
        });
        assert_eq!(stocked(&firm), 0);
        Ledger::default().settle(
            &mut firm,
            &Financials::default(),
            0.0,
            &ProfitRate::default(),
            &Support::default(),
            0,
        );
        assert_eq!(firm.account.unwrap().stock, Some(48_000));
    }

    #[test]
    fn half_empty_firms_shrink_to_a_limit() {
        let mut ledger = Ledger::default();
        let mut firm = shop();
        firm.filled_jobs = 4;
        firm.vacancies = 4;
        let nothing = Financials::default();
        assert_eq!(
            ledger.settle(
                &mut firm,
                &nothing,
                0.0,
                &ProfitRate::default(),
                &Support::default(),
                0
            ),
            Verdict::Solvent(6)
        );
        firm.job_capacity = 4;
        assert_eq!(
            ledger.settle(
                &mut firm,
                &nothing,
                0.0,
                &ProfitRate::default(),
                &Support::default(),
                0
            ),
            Verdict::Solvent(4)
        );
    }

    #[test]
    fn a_firm_grows_when_it_can_pay_for_the_jobs_and_two_payrolls() {
        let firm = shop();
        let profile = firm.profile();
        // Two jobs for fifty cycles of upkeep each, and ten jobs for ten cycles.
        let needed = 100.0 * profile.capex_per_job + 35.0 * profile.wage_multiplier;
        let jobs_with = |cash| {
            let mut account = Account::open(profile.sector);
            account.cash = cash;
            account.last.revenue = 1;
            Ledger::default().resize(&firm, &mut account, profile)
        };
        assert_eq!(jobs_with(cents(needed) + 1), 10);
        assert_eq!(jobs_with(cents(needed) - 2), 8);
    }

    #[test]
    fn a_firm_can_owe_more_if_the_city_vouches_for_it_and_the_city_pays_that() {
        let bad = Financials {
            input_cost: 400.0,
            ..Financials::default()
        };
        let end = |cover| {
            let (mut ledger, mut firm) = (Ledger::default(), shop());
            let (tax, help) = (ProfitRate::default(), Support::default());
            let verdict = ledger.settle(&mut firm, &bad, 0.1, &tax, &help, cover);
            let account = firm.account.take().unwrap();
            let paid = ledger.close(account, cover);
            assert_eq!(total(&ledger, &firm), 0);
            assert_eq!(ledger.balances.municipal, -paid);
            assert_eq!(ledger.written_off, account.debt - paid);
            (verdict, paid, account.debt)
        };
        assert_eq!(end(0).0, Verdict::Insolvent);
        assert_eq!(end(10_000).1, 10_000);
        let (verdict, paid, debt) = end(100_000);
        assert!(matches!(verdict, Verdict::Solvent(_)));
        assert_eq!(paid, debt, "no more than the firm owes");
    }
}
