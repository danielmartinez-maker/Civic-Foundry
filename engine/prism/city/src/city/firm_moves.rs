//! Where firms go when their building does.

use std::collections::BTreeSet;

use super::City;
use crate::economy::moving::Removal;
use crate::service_demand::Site;
use crate::zones::ZoneKind;

impl City {
    /// What would become of the firm in a building if that were torn down or replaced now.
    /// `None` if none is open there.
    pub fn firm_removal(&self, cell: usize) -> Option<Removal> {
        let (sites, help) = (self.sites_for_firms(), self.subsidies.moving());
        self.economy.removal_at(cell, self.tick, &sites, help)
    }

    /// Shops, offices and factories in use that a road connects with the world outside. Nobody
    /// moves to one that its owner gave up.
    pub(super) fn sites_for_firms(&self) -> Vec<Site> {
        let width = self.world.terrain().grid.width;
        let gateways = self.economy.gateways();
        let ways_out: BTreeSet<_> = gateways
            .filter_map(|(place, _)| self.road_groups.at(place.cell(width)))
            .collect();
        let abandoned = self.abandoned();
        let mut sites = self.sites();
        sites.retain(|it| {
            let roads = self.road_groups.beside(it.cell);
            it.definition.zone != ZoneKind::Residential
                && !abandoned.contains(&it.cell)
                && roads.iter().any(|road| ways_out.contains(road))
        });
        sites
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::firms::Firm;
    use crate::economy::moving::Move;
    use crate::invariants::violations;
    use crate::subsidies::MovingHelp;
    use prism_domain::economy::SavedAccounts;

    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..630 {
            city.step().unwrap();
        }
        city
    }

    fn open(city: &City) -> Vec<Firm> {
        let firms = city.economy().firms().filter(|it| it.is_open());
        firms.cloned().collect()
    }

    /// The town with an open firm that has workers, and an empty building where it could go.
    fn with_choice() -> (City, Firm, Move) {
        let city = town();
        let firms = open(&city);
        for firm in firms.iter().filter(|it| it.filled_jobs > 0) {
            assert_eq!(city.firm_removal(firm.cell), Some(Removal::Nowhere));
            for other in firms.iter().filter(|it| it.cell != firm.cell) {
                let mut city = city.clone();
                // The building stays, and is empty until somebody founds another firm.
                city.economy.forget_building(other.cell, city.tick);
                let economy = &city.economy;
                city.households
                    .dismiss(city.tick, |firm| !economy.is_open(firm));
                if let Some(Removal::Moves(there)) = city.firm_removal(firm.cell) {
                    return (city, firm.clone(), there);
                }
            }
        }
        panic!("no firm can move");
    }

    /// All the money there is, which no move may change.
    fn money(accounts: &SavedAccounts) -> i64 {
        let cash: i64 = accounts.accounts.iter().map(|it| it.cash).sum();
        let it = &accounts.balances;
        cash + it.households + it.landlords + it.utilities + it.lenders + it.municipal + it.region
    }

    #[test]
    fn a_firm_moves_with_all_it_has() {
        let (mut city, firm, there) = with_choice();
        let before = city.economy().saved_accounts();
        let staff = |city: &City| {
            let firm = city.economy().firm(firm.number).unwrap();
            (
                firm.filled_jobs,
                firm.job_capacity,
                firm.stocks,
                firm.formation_tick,
            )
        };
        let had = staff(&city);
        city.clear(firm.cell).unwrap();

        let moved = city.economy().firm_at(there.to).unwrap();
        assert_eq!(moved.number, firm.number);
        assert!(moved.is_open());
        assert!(city.economy().firm_at(firm.cell).is_none());
        let now = staff(&city);
        assert_eq!(
            (now.0, now.1, now.3),
            (had.0, had.1, had.3),
            "nobody lost their work"
        );
        for (had, has) in had.2.0.iter().zip(&now.2.0) {
            // What was on its way to someone comes back.
            assert!(has.map_or(0.0, |it| it.on_hand) >= had.map_or(0.0, |it| it.on_hand));
        }

        let (old, new) = (firm.account.unwrap(), moved.account.unwrap());
        assert_eq!(
            old.cash - old.debt - (new.cash - new.debt),
            there.price_cents
        );
        assert_eq!(new.equipment, old.equipment);
        let after = city.economy().saved_accounts();
        assert_eq!(money(&after), money(&before));
        assert!(violations(&city).is_empty(), "{:?}", violations(&city));
    }

    #[test]
    fn the_city_pays_its_part_of_a_move() {
        let (mut city, firm, there) = with_choice();
        let before = city.economy().saved_accounts();
        city.help_to_move(MovingHelp::Half);
        city.clear(firm.cell).unwrap();
        let moved = city.economy().firm_at(there.to).unwrap();
        let (old, new) = (firm.account.unwrap(), moved.account.unwrap());
        let paid = old.cash - old.debt - (new.cash - new.debt);
        let help = there.price_cents / 2;
        assert_eq!(paid, there.price_cents - help);
        let after = city.economy().saved_accounts();
        assert_eq!(money(&after), money(&before));
        assert_eq!(before.balances.municipal - after.balances.municipal, help);
        // The treasury pays at the next settlement.
        let saved = city.saved().city.subsidies.unwrap();
        assert_eq!(saved.owed, help as f64 / 100.0);
        assert!(violations(&city).is_empty(), "{:?}", violations(&city));
        for _ in 0..50 {
            city.step().unwrap();
        }
        assert_eq!(city.saved().city.subsidies.unwrap().owed, 0.0);
    }

    #[test]
    fn a_moved_firm_goes_on_after_loading() {
        let (mut city, firm, there) = with_choice();
        city.clear(firm.cell).unwrap();
        let saved = |city: &City| serde_json::to_value(city.saved()).unwrap();
        let mut again = City::load(saved(&city).to_string().as_bytes())
            .ok()
            .unwrap();
        assert_eq!(
            again.economy().firm_at(there.to).unwrap().number,
            firm.number
        );
        for _ in 0..250 {
            city.step().unwrap();
            again.step().unwrap();
        }
        assert_eq!(saved(&again), saved(&city));
    }

    #[test]
    fn nobody_moves_where_no_road_leads_out() {
        let (mut city, firm, _) = with_choice();
        let width = city.world.terrain().grid.width;
        let gateways = city.economy().gateways();
        let ways_out: Vec<_> = gateways.map(|(place, _)| place.cell(width)).collect();
        assert!(!ways_out.is_empty());
        for cell in ways_out {
            city.clear(cell).unwrap();
        }
        city.step().unwrap();
        assert_eq!(city.firm_removal(firm.cell), Some(Removal::Nowhere));
    }
}
