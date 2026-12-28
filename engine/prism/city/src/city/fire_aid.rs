//! Fires in a city that crews of other towns fight.

use super::City;
use crate::calls::CallKind;
use crate::fire_aid::{ARRIVAL, FireAid};

impl City {
    pub fn fire_aid(&self) -> &FireAid {
        &self.fire_aid
    }

    /// Lets other towns send crews to new fires from now on, or no longer.
    pub fn agree_on_fire_aid(&mut self, is_agreed: bool) {
        self.fire_aid.agree(is_agreed);
    }

    /// Whether there is a street on which crews of other towns can come to the city.
    pub fn has_way_in(&self) -> bool {
        self.economy.gateways().next().is_some()
    }

    /// Lets crews of other towns come to fires that nobody of the city answers.
    pub(super) fn bring_fire_aid(&mut self, tick: u64) {
        let field = &self.field_services;
        self.fire_aid.leave(|call| field.is_burning(call));
        if !self.fire_aid.is_agreed() {
            return;
        }
        let waiting = field.calls().waiting().into_iter();
        let mut waiting: Vec<_> = waiting
            .filter(|call| call.kind == CallKind::Fire && call.waited(tick) >= ARRIVAL)
            .filter(|call| !self.fire_aid.calls().contains(&call.name))
            .filter(|call| field.is_burning(&call.name) && self.can_be_reached(call.building))
            .map(|call| call.name.clone())
            .collect();
        waiting.sort_unstable();
        for call in waiting {
            self.fire_aid.come(call);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::emergencies::EmergencyKind;
    use crate::fire_aid::{FEE, PRICE};

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// A town with a fire that nobody of the city can put out.
    fn burning() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        for _ in 0..100 {
            city.step().unwrap();
        }
        let stations = city.services.of(crate::services::Department::Fire);
        let stations = stations.into_iter().rev();
        let cells: Vec<_> = stations.map(|at| city.services.list()[at].cell).collect();
        for cell in cells {
            city.tear_down(cell).unwrap();
        }
        let site = city.sites().into_iter().map(|site| site.cell);
        let home = site
            .into_iter()
            .find(|&cell| city.can_be_reached(cell))
            .unwrap();
        let tick = city.tick;
        let field = &mut city.field_services;
        let calls = &mut field.calls;
        field
            .emergencies
            .start(EmergencyKind::Fire, home, 0.4, None, calls, tick);
        (city, home)
    }

    fn damage(city: &City, home: usize) -> (f64, bool) {
        let fires = city.field_services.emergencies.all().into_iter();
        let mut fires = fires.filter(|it| it.kind == EmergencyKind::Fire && it.building == home);
        let fire = fires.next_back().unwrap();
        (fire.damage, fire.is_over)
    }

    #[test]
    fn other_towns_put_out_a_fire_if_the_city_cannot() {
        let (mut alone, home) = burning();
        let (mut city, _) = burning();
        city.agree_on_fire_aid(true);
        for _ in 0..ARRIVAL - 1 {
            alone.step().unwrap();
            city.step().unwrap();
        }
        assert_eq!(damage(&city, home), damage(&alone, home));
        assert!(city.fire_aid().calls().is_empty());
        for _ in 0..60 {
            alone.step().unwrap();
            city.step().unwrap();
        }
        assert!(damage(&city, home).1);
        assert!(!damage(&alone, home).1);
        assert!(damage(&city, home).0 < damage(&alone, home).0 / 2.0);
        assert!(
            !city
                .field_services
                .calls
                .open()
                .iter()
                .any(|call| { call.kind == CallKind::Fire && call.building == home })
        );
    }

    #[test]
    fn it_costs_a_fee_and_a_price_for_each_fire() {
        let (mut city, _) = burning();
        let tick = city.tick;
        assert_eq!(city.fire_aid.settle(), 0.0);
        city.agree_on_fire_aid(true);
        city.bring_fire_aid(tick + ARRIVAL);
        city.bring_fire_aid(tick + ARRIVAL + 1);
        let came = city.fire_aid().came();
        assert!(came > 0);
        assert_eq!(city.fire_aid.settle(), FEE + f64::from(came) * PRICE);
        assert_eq!(city.fire_aid.settle(), FEE);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let (mut city, _) = burning();
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("\"fireAid\"")
        );
        city.agree_on_fire_aid(true);
        for _ in 0..ARRIVAL + 3 {
            city.step().unwrap();
        }
        assert!(!city.fire_aid().calls().is_empty());
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.fire_aid(), city.fire_aid());
        for _ in 0..200 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["fireAid"]["calls"] = serde_json::json!(["service-job:9999999"]);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::FireAid));
    }
}
