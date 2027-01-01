//! The money that the city pays to firms.

use super::City;
use crate::subsidies::{MovingHelp, Outlook, Subsidies, Support};

impl City {
    pub fn subsidies(&self) -> &Subsidies {
        &self.subsidies
    }

    /// Sets who gets money when books are settled next, and how much.
    pub(super) fn do_support_firms(&mut self, support: Support) {
        self.subsidies.choose(support);
    }

    /// Chooses how much of a move the city pays for firms that lose their building.
    pub(super) fn do_help_to_move(&mut self, help: MovingHelp) {
        self.subsidies.help_to_move(help);
    }

    pub fn forecast_subsidies(&self, support: Support) -> Outlook {
        self.economy.forecast_subsidies(support)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::Economy;
    use crate::economy::accounts::profit;
    use prism_domain::subsidies::Trade;

    fn again(city: &City) -> City {
        City::load(&serde_json::to_vec(&city.saved()).unwrap()).unwrap()
    }

    fn to_settlement(city: &mut City) {
        while !Economy::settles_books(city.tick + 1) {
            city.step().unwrap();
        }
    }

    /// The same city with and without subsidies, at the end of the month of the first settlement in which firms
    /// paid wages.
    fn both(trade: Trade) -> [City; 2] {
        let mut without = City::living().ok().unwrap();
        for _ in 0..2 {
            to_settlement(&mut without);
            without.step().unwrap();
        }
        to_settlement(&mut without);
        let mut with = again(&without);
        with.support_firms(Support::new(0.3, trade).unwrap());
        // The city pays when the month ends.
        while !with.tick.is_multiple_of(50) {
            with.step().unwrap();
            without.step().unwrap();
        }
        [with, without]
    }

    #[test]
    fn firms_get_what_the_treasury_pays() {
        let [with, without] = both(Trade::All);
        let got = with.economy().ledger().flows.subsidy;
        assert!(got > 0);
        assert_eq!(without.economy().ledger().flows.subsidy, 0);
        let cost = without.treasury.balance() - with.treasury.balance();
        assert!((cost - got as f64 / 100.0).abs() < 0.01, "{cost} {got}");
        let saved = with.saved().city.subsidies.unwrap();
        assert_eq!(saved.owed, 0.0);
        let [helped, alone] =
            [&with, &without].map(|it| it.economy().firms().map(|it| it.health).sum::<f64>());
        assert!(helped > alone);
        for firm in with.economy().firms() {
            // Some closed without the money.
            let twin = without.economy().firm_at(firm.cell);
            let twin = twin.and_then(|twin| twin.account);
            if let Some((helped, alone)) = firm.account.zip(twin) {
                let due = (helped.last.payroll as f64 * 0.3).round() as i64;
                assert!((helped.last.subsidy - due).abs() <= 1);
                assert_eq!(
                    profit(&helped.last) - profit(&alone.last),
                    helped.last.subsidy
                );
            }
        }
    }

    #[test]
    fn the_forecast_is_what_firms_get_if_nothing_changes() {
        let [with, without] = both(Trade::All);
        let support = with.subsidies().support();
        for city in [&with, &without] {
            // Firms that closed get nothing more.
            let still_open = city.economy().firms().filter(|it| it.account.is_some());
            let got = still_open.filter_map(|it| with.economy().firm_at(it.cell)?.account);
            let got = got.map(|it| it.last.subsidy).sum::<i64>() as f64 / 100.0;
            let outlook = city.forecast_subsidies(support);
            assert!((outlook.amount - got).abs() < 0.05, "{outlook:?} {got}");
            assert!(outlook.firms > 0 && outlook.rescued <= outlook.firms);
        }
        assert_eq!(
            with.forecast_subsidies(Support::default()),
            Outlook::default()
        );
    }

    #[test]
    fn saves_keep_the_subsidies() {
        let mut city = City::living().ok().unwrap();
        assert!(city.saved().city.subsidies.is_none());
        city.support_firms(Support::new(0.1, Trade::Shops).unwrap());
        for _ in 0..800 {
            city.step().unwrap();
        }
        let mut loaded = again(&city);
        assert_eq!(loaded.subsidies(), city.subsidies());
        for _ in 0..300 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
        assert!(city.economy().ledger().flows.subsidy > 0);
    }
}
