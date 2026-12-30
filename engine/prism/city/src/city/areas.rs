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
        self.areas.draw(area, &cells)
    }

    pub(super) fn do_set_area_rules(
        &mut self,
        area: u32,
        rules: AreaRules,
    ) -> Result<(), AreaRefusal> {
        self.areas.set_rules(area, rules)
    }

    /// The cells follow the rules of the city again.
    pub(super) fn do_remove_area(&mut self, area: u32) -> Result<(), AreaRefusal> {
        self.areas.remove(area)
    }

    /// What the area of a cell makes of the city's taxes.
    pub fn tax_factor(&self, cell: usize) -> f64 {
        self.areas.tax_factor(cell, self.tax_bounds())
    }

    /// Areas cannot get around the limits that the region or the council set for the whole
    /// city.
    pub(super) fn tax_bounds(&self) -> TaxBounds {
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
    use crate::building_types::{DEFINITIONS, Intensity};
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
        AreaRules { taxes, limit: None }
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
            let kinds = DEFINITIONS.iter().filter(|kind| lot.takes(kind));
            let legal = kinds.filter(|kind| plot.on_lot(kind).legal);
            (legal.map(|kind| kind.intensity).max(), plot.tax_rate)
        };
        let before = [&inside, &outside].map(|it| largest(&city, it[0]));
        assert_eq!(before[0].0, Some(Intensity::High));

        let area = city.draw_area(None, &inside).unwrap();
        let small = AreaRules {
            taxes: 50,
            limit: Some(Limit::Small),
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
        assert!(matches!(refusal, Some(crate::city::CityError::Areas)));
    }
}
