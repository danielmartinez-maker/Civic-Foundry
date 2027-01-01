//! Firms that lose their building. They move to the nearest empty one that suits them, with
//! their staff, goods and accounts, if they have the money or can borrow it. Otherwise they
//! close.

use std::collections::HashSet;

use prism_domain::economy::FirmStatus;
use prism_domain::js_math::{MAX_SAFE_INTEGER, round};

use super::accounts::{Account, Ledger, most_debt};
use super::firms::{Firm, Premises, kinds_in};
use super::names::{FirmNumber, Partner};
use super::trucks::Truck;
use super::{Economy, count_bill};
use crate::service_demand::Site;
use crate::subsidies::{MovingHelp, part_of_move};

/// What a move costs, as a share of what machines, vehicles and shelves are worth.
pub const MOVING_SHARE: f64 = 0.2;

/// Where a firm could go, and for how much.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    /// The cell of the other building.
    pub to: usize,
    pub price_cents: i64,
    /// What the city pays of it.
    pub help_cents: i64,
}

impl Move {
    /// What is left for the firm.
    fn own_cents(&self) -> i64 {
        self.price_cents - self.help_cents
    }
}

/// What becomes of an open firm without its building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    Moves(Move),
    /// It closes, as nobody lends it so much.
    TooExpensive(Move),
    /// It closes, as no building that suits it is empty.
    Nowhere,
}

/// What everything in a firm costs to carry.
fn price(account: &Account) -> i64 {
    let share = account.equipment as f64 * MOVING_SHARE;
    i64::max(1, round(share) as i64)
}

impl Ledger {
    /// Whether a firm can pay its part, if it borrows what it lacks, and the amount fits into a
    /// save.
    fn can_pay_for_move(&self, firm: &Firm, account: &Account, there: Move) -> bool {
        let fits = |sum: i64| {
            let sum = sum.checked_add(there.price_cents);
            sum.is_some_and(|it| it.unsigned_abs() <= MAX_SAFE_INTEGER as u64)
        };
        let missing = i64::max(0, there.own_cents() - account.cash);
        account.debt.saturating_add(missing) <= most_debt(firm, account.sector)
            && [
                self.balances.region,
                self.flows.logistics,
                -self.balances.lenders,
                -self.balances.municipal,
            ]
            .into_iter()
            .all(fits)
    }

    /// Those who carry it come from outside.
    fn pay_for_move(&mut self, account: &mut Account, there: Move) {
        account.cash -= there.own_cents();
        self.lend(account);
        self.balances.municipal -= there.help_cents;
        self.balances.region += there.price_cents;
        self.flows.logistics += there.price_cents;
    }
}

impl Economy {
    /// What would become of the firm in a building that goes, or `None` if none is open
    /// there. `sites` are the other buildings that firms can reach.
    pub(crate) fn removal_at(
        &self,
        cell: usize,
        tick: u64,
        sites: &[Site],
        help: MovingHelp,
    ) -> Option<Removal> {
        let firm = self.firm_at(cell).filter(|it| it.is_open())?;
        let account = firm.account.as_ref()?;
        let Some(to) = self.nearest_empty(firm, tick, sites) else {
            return Some(Removal::Nowhere);
        };
        let price_cents = price(account);
        let there = Move {
            to,
            price_cents,
            help_cents: part_of_move(help, price_cents),
        };
        Some(if self.ledger.can_pay_for_move(firm, account, there) {
            Removal::Moves(there)
        } else {
            Removal::TooExpensive(there)
        })
    }

    /// Nobody works there, and no firm failed there lately. The first of those that are
    /// equally near counts, row by row.
    fn nearest_empty(&self, firm: &Firm, tick: u64, sites: &[Site]) -> Option<usize> {
        let closed = self.firms.iter().filter(|it| self.holds_premises(it, tick));
        let held: HashSet<_> = closed.map(|it| it.cell).collect();
        let is_empty = |cell: usize| {
            let there = self.firm_at(cell);
            !held.contains(&cell) && there.is_none_or(|it| it.status == FirmStatus::Forming)
        };
        let width = self.grid.width;
        let distance = |cell: usize| {
            let columns = (cell % width).abs_diff(firm.cell % width);
            let rows = (cell / width).abs_diff(firm.cell / width);
            columns * columns + rows * rows
        };
        let sites = sites.iter().filter(|it| {
            it.cell != firm.cell
                && kinds_in(it.definition).contains(&firm.kind)
                && is_empty(it.cell)
        });
        sites
            .map(|it| it.cell)
            .min_by_key(|&cell| (distance(cell), cell))
    }

    /// Moves or closes the firm in a building that is gone. Returns what the city pays for that,
    /// in cents.
    pub(crate) fn leave_building(
        &mut self,
        cell: usize,
        tick: u64,
        sites: &[Site],
        help: MovingHelp,
    ) -> i64 {
        let removal = self.removal_at(cell, tick, sites, help);
        let firm = self.firm_at(cell).map(|firm| firm.number);
        let (Some(Removal::Moves(there)), Some(number)) = (removal, firm) else {
            self.forget_building(cell, tick);
            return 0;
        };
        // Who only thought of opening there has to look elsewhere.
        if let Some(founder) = self.firm_at(there.to).map(|it| it.number) {
            self.evict(founder, tick);
        }
        self.turn_trucks_back(number);
        self.premises.remove(&cell);
        if let Some(site) = sites.iter().find(|it| it.cell == there.to) {
            let premises = Premises {
                zone: site.definition.zone,
                completion_tick: site.completion_tick,
            };
            self.premises.insert(there.to, premises);
        }
        let Some(firm) = self.firms.get_mut(number) else {
            return 0;
        };
        firm.cell = there.to;
        let Some(account) = &mut firm.account else {
            return 0;
        };
        let owed = account.debt;
        self.ledger.pay_for_move(account, there);
        count_bill(&mut self.books, firm, owed, there.own_cents());
        there.help_cents
    }

    /// Trucks on the way from or to a firm go back, as it is somewhere else now. Their orders
    /// wait for other trucks.
    fn turn_trucks_back(&mut self, number: FirmNumber) {
        let us = Partner::Firm(number);
        let is_ours = |truck: &Truck| truck.shipment.from == us || truck.shipment.to == us;
        for shipment in self.trucks.remove_if(is_ours) {
            self.return_goods(&shipment);
            self.orders.retry(shipment.order);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::zones::ZoneKind;

    #[test]
    fn a_firm_that_nobody_lends_enough_closes() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..630 {
            city.step().unwrap();
        }
        let mut sites = city.sites();
        sites.retain(|it| it.definition.zone != ZoneKind::Residential);
        let (tick, mut economy) = (city.tick, city.economy().clone());
        let open: Vec<_> = economy.firms().filter(|it| it.is_open()).cloned().collect();
        let (firm, there) = open
            .iter()
            .find_map(|firm| {
                // One of its kind closes, so its building is empty.
                let other = open
                    .iter()
                    .find(|it| it.kind == firm.kind && it.number != firm.number)?;
                let mut trial = economy.clone();
                trial.forget_building(other.cell, tick);
                let removal = trial.removal_at(firm.cell, tick, &sites, MovingHelp::None);
                let Some(Removal::Moves(there)) = removal else {
                    return None;
                };
                economy = trial;
                Some((firm.clone(), there))
            })
            .expect("a firm can move");

        let limit = most_debt(&firm, firm.sector());
        let owe = |economy: &mut Economy, debt: i64| {
            let firm = economy.firms.get_mut(firm.number).unwrap();
            let account = firm.account.as_mut().unwrap();
            (account.cash, account.debt) = (0, debt);
        };
        owe(&mut economy, limit - there.price_cents);
        let removal =
            |economy: &Economy| economy.removal_at(firm.cell, tick, &sites, MovingHelp::None);
        assert_eq!(removal(&economy), Some(Removal::Moves(there)));
        owe(&mut economy, limit - there.price_cents + 1);
        assert_eq!(removal(&economy), Some(Removal::TooExpensive(there)));
        // With help from the city, it can.
        for help in [MovingHelp::Half, MovingHelp::All] {
            let helped = economy.removal_at(firm.cell, tick, &sites, help);
            let help_cents = part_of_move(help, there.price_cents);
            let there = Move {
                help_cents,
                ..there
            };
            assert_eq!(helped, Some(Removal::Moves(there)));
            let paid = economy
                .clone()
                .leave_building(firm.cell, tick, &sites, help);
            assert_eq!(paid, help_cents);
        }

        let closures = economy.totals.closures;
        let paid = economy.leave_building(firm.cell, tick, &sites, MovingHelp::None);
        assert_eq!(paid, 0);
        assert!(economy.firms[firm.number].is_closed());
        assert_eq!(economy.totals.closures, closures + 1);
        assert!(economy.firm_at(there.to).is_none());
    }
}
