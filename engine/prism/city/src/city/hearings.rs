//! Hearings that the city holds before private building.

use super::City;
use super::features::InCity;
use crate::hearings::Hearings;
use crate::protests::{Temper, USUAL};

/// People who are heard put up with more, for longer.
pub const HEARD: Temper = Temper {
    angry: 0.3,
    patience: 5,
};

impl InCity for Hearings {
    fn read(&self, _: &City) {}
}

impl City {
    pub fn hearings(&self) -> &Hearings {
        &self.features.hearings
    }

    /// Asks the neighbors about each project from now on, or no longer. Projects that
    /// already asked for a permit go on as before.
    pub(super) fn do_hold_hearings(&mut self, are_held: bool) {
        self.features.hearings.hold(are_held, self.tick);
    }

    /// When residents march now.
    pub fn temper(&self) -> Temper {
        if self.features.hearings.are_trusted(self.tick) {
            HEARD
        } else {
            USUAL
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::hearings::TRUST_TICKS;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn site_hearing_uses_real_neighbor_and_existing_monthly_bill() {
        use crate::building_types::Intensity;
        use crate::definitions::Definitions;
        use crate::lots::lot_id;
        use crate::property::permits::Procedure;
        use crate::zones::ZoneKind;

        let mut city = City::living().ok().unwrap();
        let width = city.world.terrain().grid.width;
        let kind = Definitions::stock()
            .buildings()
            .iter()
            .find(|it| it.zone == ZoneKind::Residential && it.intensity == Intensity::Low)
            .unwrap();
        let existing = city.property.permits.saved().entitlements;
        let lot = city
            .lots()
            .iter()
            .find(|lot| {
                lot.takes(kind)
                    && city.households().housed().keys().any(|home| {
                        let cell = home.address.cell;
                        (cell % width).abs_diff(lot.cell % width)
                            + (cell / width).abs_diff(lot.cell / width)
                            == 1
                    })
                    && !existing.iter().any(|permit| {
                        permit.lot_id == lot_id(lot.cell, width) && permit.definition_id == kind.id
                    })
            })
            .copied()
            .expect("an actual lot beside a lived-in home");
        let place = lot_id(lot.cell, width);
        let filed = city.tick as i64;
        city.property
            .permits
            .stage(&place, kind, filed, &city.policy, Procedure::default());
        let key = format!("{place}|{}", kind.id);
        let before = save(&city);
        assert!(city.hold_site_hearing(&key, filed - 1).is_err());
        assert_eq!(save(&city), before);
        let owed = city.hearings().owed();
        assert_eq!(city.hold_site_hearing(&key, filed), Ok(50));
        assert_eq!(city.hearings().owed(), owed + crate::hearings::PRICE);
        assert_eq!(city.temper(), USUAL);
        assert!(!city.hearings().are_held());
        let after = save(&city);
        assert!(city.hold_site_hearing(&key, filed).is_err());
        assert_eq!(save(&city), after);
        let mut loaded = City::load(&after).unwrap();
        assert_eq!(loaded.hearings(), city.hearings());
        assert!(loaded.hold_site_hearing(&key, filed).is_err());
        pass(&mut city, 50);
        pass(&mut loaded, 50);
        assert_eq!(save(&city), save(&loaded));
    }

    #[test]
    fn people_are_calmer_once_they_feel_heard() {
        let mut city = City::living().ok().unwrap();
        city.hold_hearings(true);
        assert_eq!(city.temper(), USUAL);
        pass(&mut city, TRUST_TICKS);
        assert_eq!(city.temper(), HEARD);
        city.hold_hearings(false);
        assert_eq!(city.temper(), USUAL);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(!String::from_utf8(save(&city)).unwrap().contains("hearings"));
        city.hold_hearings(true);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.hearings(), city.hearings());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["hearings"]["since"] = serde_json::json!(1_000_000);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("hearings")));
    }
}
