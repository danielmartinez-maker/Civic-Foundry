//! What the areas that players draw do.

use super::City;
use crate::areas::{AreaRefusal, AreaRules, Areas, TaxBounds};

impl City {
    pub fn areas(&self) -> &Areas {
        &self.areas
    }

    /// Adds cells to an area with rules of its own, or starts one. Returns its number.
    pub(super) fn do_draw_area(
        &mut self,
        area: Option<u32>,
        cells: &[usize],
    ) -> Result<u32, AreaRefusal> {
        let all = self.world.terrain().grid.len();
        let cells: Vec<_> = cells.iter().copied().filter(|&cell| cell < all).collect();
        let had_school_districts = self.areas.has_school_districts();
        let previous = self.community_area_cells();
        let number = self.areas.draw(area, &cells)?;
        self.rebase_community_area(previous);
        self.follow_areas(had_school_districts);
        Ok(number)
    }

    pub(super) fn do_set_area_rules(
        &mut self,
        area: u32,
        rules: AreaRules,
    ) -> Result<(), AreaRefusal> {
        let had_school_districts = self.areas.has_school_districts();
        self.areas.set_rules(area, rules)?;
        self.follow_areas(had_school_districts);
        Ok(())
    }

    /// The cells follow the rules of the city again.
    pub(super) fn do_remove_area(&mut self, area: u32) -> Result<(), AreaRefusal> {
        let had_school_districts = self.areas.has_school_districts();
        let previous = self.community_area_cells();
        self.areas.remove(area)?;
        self.rebase_community_area(previous);
        self.follow_areas(had_school_districts);
        Ok(())
    }

    /// Tells services what they can spend. An opt-in school boundary may have changed
    /// even if its former district has just disappeared.
    fn follow_areas(&mut self, had_school_districts: bool) {
        self.services.set_local_funding(self.areas.funding());
        if had_school_districts || self.areas.has_school_districts() {
            self.school_runs = None;
        }
    }

    /// What the area of a cell makes of the city's taxes.
    pub fn tax_factor(&self, cell: usize) -> f64 {
        self.areas.tax_factor(cell, self.tax_bounds())
    }

    /// Areas cannot get around the limits that the region or the council set for the whole
    /// city.
    pub fn tax_bounds(&self) -> TaxBounds {
        TaxBounds {
            can_be_lower: self.region_tax_floor().is_none(),
            can_be_higher: self.elections.tax_limit(self.tick).is_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::Limit;
    use crate::building_types::Intensity;
    use crate::zones::{ZoneKind, Zoning};

    fn living() -> City {
        City::living().ok().unwrap()
    }

    /// The lots of a kind in two halves.
    fn halves(city: &City, zone: ZoneKind) -> [Vec<usize>; 2] {
        let lots = city.lots().iter().filter(|it| it.zone == zone);
        let cells: Vec<_> = lots.map(|it| it.cell).collect();
        let (a, b) = cells.split_at(cells.len() / 2);
        [a.to_vec(), b.to_vec()]
    }

    fn rules(taxes: i32) -> AreaRules {
        AreaRules {
            taxes,
            ..AreaRules::default()
        }
    }

    #[test]
    fn district_policy_applies_only_inside_the_district() {
        let mut city = living();
        let homes = city.zones().cells().iter().enumerate();
        let homes = homes.filter(|it| it.1.map(Zoning::kind) == Some(ZoneKind::Residential));
        let width = city.world.terrain().grid.width;
        let places: Vec<_> = homes
            .map(|(cell, _)| ((cell % width) as f64, (cell / width) as f64))
            .collect();
        city.paint_zone(&places, Zoning::Apartments).unwrap();
        let [inside, outside] = halves(&city, ZoneKind::Residential);
        let largest = |city: &City, cell: usize| {
            let lot = *city.lots().iter().find(|it| it.cell == cell).unwrap();
            let access = city.person_accessibility();
            let plot = city.plot(&lot, &city.land_prices(access), access, &city.leisure());
            let kinds = crate::definitions::Definitions::stock()
                .buildings()
                .iter()
                .filter(|kind| lot.takes(kind));
            let legal = kinds.filter(|kind| plot.on_lot(kind).legal);
            (legal.map(|kind| kind.intensity).max(), plot.tax_rate)
        };
        let before = [&inside, &outside].map(|it| largest(&city, it[0]));
        assert_eq!(before[0].0, Some(Intensity::High));

        let area = city.draw_area(None, &inside).unwrap();
        let small = AreaRules {
            taxes: 50,
            limit: Some(Limit::Small),
            ..AreaRules::default()
        };
        city.set_area_rules(area, small).unwrap();
        for &cell in &inside {
            let (kind, tax) = largest(&city, cell);
            assert_eq!((kind, tax), (Some(Intensity::Low), before[0].1 * 1.5));
        }
        assert_eq!(largest(&city, outside[0]), before[1]);

        city.remove_area(area).unwrap();
        assert_eq!(largest(&city, inside[0]), before[0]);
        let nobody = city.set_area_rules(area, small);
        assert_eq!(nobody, Err(AreaRefusal::Unknown));
    }

    #[test]
    fn buildings_pay_what_their_area_asks() {
        let run = |taxes: i32| {
            let mut city = living();
            let cells: Vec<_> = city.buildings().on_lots().keys().copied().collect();
            let area = city.draw_area(None, &cells[..cells.len() / 2]).unwrap();
            city.set_area_rules(area, rules(taxes)).unwrap();
            for _ in 0..60 {
                city.step().unwrap();
            }
            city.last_settlement().tax_revenue
        };
        let [less, usual, more] = [-50, 0, 50].map(run);
        assert!(less < usual && usual < more, "{less} {usual} {more}");
    }

    #[test]
    fn an_area_without_rules_changes_nothing() {
        let run = |has_area: bool| {
            let mut city = living();
            if has_area {
                city.draw_area(None, &(0..500).collect::<Vec<_>>()).unwrap();
            }
            for _ in 0..300 {
                city.step().unwrap();
            }
            let mut saved = city.saved();
            saved.city.areas.clear();
            serde_json::to_string(&saved).unwrap()
        };
        assert!(run(true) == run(false));
    }

    #[test]
    fn saves_keep_areas_and_what_they_do() {
        let mut city = living();
        let [inside, _] = halves(&city, ZoneKind::Commercial);
        let area = city.draw_area(None, &inside).unwrap();
        city.set_area_rules(area, rules(-50)).unwrap();
        let mut loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(loaded.areas(), city.areas());
        for _ in 0..300 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        let texts = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(texts[0] == texts[1]);

        let mut wrong = city.saved();
        wrong.city.areas[0].cells = vec![usize::MAX];
        let refusal = City::load(&serde_json::to_vec(&wrong).unwrap()).err();
        assert!(matches!(
            refusal,
            Some(crate::city::CityError::Damaged("areas"))
        ));
    }

    #[test]
    fn services_get_more_only_in_their_area() {
        let mut city = living();
        let cells: Vec<_> = city.services().list().iter().map(|it| it.cell).collect();
        let before = city.services().total_operating_cost();
        let area = city.draw_area(None, &cells[..1]).unwrap();
        let more = AreaRules {
            funding: 50,
            ..AreaRules::default()
        };
        city.set_area_rules(area, more).unwrap();
        let services = city.services();
        let list = services.list();
        let usual = list[0].plan().operating_cost;
        let more = services.total_operating_cost() - before;
        assert!((more - usual / 2.0).abs() < 1e-6, "{more} {usual}");
        let department = |at: usize| services.funding(list[at].definition.department);
        assert_eq!(services.funding_at(&list[0]), department(0) * 1.5);
        assert_eq!(services.funding_at(&list[1]), department(1));
    }

    #[test]
    fn only_private_cars_avoid_a_calm_area() {
        let mut city = living();
        let way = (0..city.street_costs.len())
            .find(|&way| city.street_costs[way].is_finite())
            .unwrap();
        let ends = city.network.ends_of(way);
        let costs = city.street_costs.clone();
        assert!(city.car_deterrents().iter().all(|it| *it == 0.0));
        let area = city.draw_area(None, &ends).unwrap();
        let calm = AreaRules {
            is_calm: true,
            ..AreaRules::default()
        };
        city.set_area_rules(area, calm).unwrap();
        let ticks = city.car_deterrents()[way] * crate::travel::USUAL_MONEY_WEIGHT;
        let free = city.network.road_kind(way).free_flow_ticks();
        assert!((ticks - 2.0 * free).abs() < 1e-9);
        let shunned = city.car_deterrents();
        assert_eq!(shunned.iter().filter(|it| **it > 0.0).count(), 2);
        // Buses and fire engines go by these, and nobody pays or takes longer.
        assert_eq!(city.street_costs, costs);
        assert!(city.toll_prices().is_empty());
        city.remove_area(area).unwrap();
        assert!(city.car_deterrents().iter().all(|it| *it == 0.0));
    }

    /// Homes that stand in the west and in the east some time after all were torn down, with
    /// taxes that differ.
    fn homes_after(taxes: [i32; 2]) -> [usize; 2] {
        let mut city = living();
        let width = city.world.terrain().grid.width;
        let mut columns: Vec<_> = city.lots().iter().map(|it| it.cell % width).collect();
        columns.sort_unstable();
        let middle = columns[columns.len() / 2];
        let cells = 0..city.world.terrain().grid.len();
        let (west, east): (Vec<_>, Vec<_>) = cells.partition(|cell| cell % width < middle);
        for (cells, taxes) in [west, east].iter().zip(taxes) {
            let area = city.draw_area(None, cells).unwrap();
            city.set_area_rules(area, rules(taxes)).unwrap();
        }
        city.treasury.credit(1e7, "test".into());
        let homes: Vec<_> = city.buildings().on_lots().keys().copied().collect();
        for cell in homes {
            let zone = city.zones().cells()[cell].unwrap();
            if zone == Zoning::Residential {
                city.tear_down(cell).unwrap();
                let place = ((cell % width) as f64, (cell / width) as f64);
                city.paint_zone(&[place], zone).unwrap();
            }
        }
        for _ in 0..100 {
            city.step().unwrap();
        }
        let homes = city.buildings().on_lots().iter();
        let homes = homes.filter(|(_, it)| it.definition.zone == ZoneKind::Residential);
        let (west, east): (Vec<_>, Vec<_>) = homes.partition(|(cell, _)| **cell % width < middle);
        [west.len(), east.len()]
    }

    #[test]
    fn district_tax_modifier_moves_development_across_the_boundary() {
        let [with_cheap_west, with_cheap_east] = [[-50, 50], [50, -50]].map(homes_after);
        // The same places, once cheap and once dear.
        assert!(with_cheap_west[0] > with_cheap_east[0]);
        assert!(with_cheap_west[1] < with_cheap_east[1]);
    }

    #[test]
    fn areas_cannot_get_around_limits_of_the_region_and_the_council() {
        let mut areas = Areas::default();
        for (cell, taxes) in [(1, -50), (2, 50), (3, 0)] {
            let area = areas.draw(None, &[cell]).unwrap();
            areas.set_rules(area, rules(taxes)).unwrap();
        }
        let factors = |can_be_lower, can_be_higher| {
            let bounds = TaxBounds {
                can_be_lower,
                can_be_higher,
            };
            [1, 2, 3].map(|cell| areas.tax_factor(cell, bounds))
        };
        assert_eq!(factors(true, true), [0.5, 1.5, 1.0]);
        assert_eq!(factors(false, true), [1.0, 1.5, 1.0]);
        assert_eq!(factors(true, false), [0.5, 1.0, 1.0]);
    }
}
