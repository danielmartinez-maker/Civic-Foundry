//! Hearings that the city holds before private building.

use super::City;
use super::features::InCity;
use crate::hearings::Hearings;
use crate::lots::lot_cell;
use crate::property::permits::SiteHearingRefusal;
use crate::protests::{Temper, USUAL};
use prism_domain::property::SavedPermit;
use std::collections::BTreeSet;

/// People who are heard put up with more, for longer.
pub const HEARD: Temper = Temper {
    angry: 0.3,
    patience: 5,
};

impl InCity for Hearings {
    fn read(&self, _: &City) {}
}

/// A pending real permit and one actually occupied neighboring cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteHearing {
    pub key: String,
    pub filed_tick: i64,
    pub cell: usize,
    pub neighbor: usize,
    pub delay: i64,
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

    fn occupied_home_cells(&self) -> BTreeSet<usize> {
        self.households()
            .housed()
            .iter()
            .filter(|(_, people)| **people > 0.0)
            .map(|(home, _)| home.address.cell)
            .collect()
    }

    fn hearing_site(
        &self,
        permit: &SavedPermit,
        homes: &BTreeSet<usize>,
    ) -> Option<(usize, usize)> {
        let grid = &self.world.terrain().grid;
        // New-build permits use the actual parcel ID selected by vacant_places;
        // redevelopment permits use the canonical lot-cell ID.
        let lot = if let Some(position) = self
            .parcels
            .list_parcels()
            .iter()
            .position(|parcel| parcel.id == permit.lot_id)
        {
            let lots = self.plots.lots_of(position);
            if lots.iter().any(|lot| self.is_taken(lot.cell)) {
                return None;
            }
            lots.first()?
        } else {
            self.plots.lot_at(lot_cell(&permit.lot_id, grid)?)?
        };
        let cell = lot.cell;
        let definition = self.definitions.building(&permit.definition_id)?;
        if !lot.takes(definition) {
            return None;
        }
        let x = cell % grid.width;
        let neighbors = [
            cell.checked_sub(grid.width),
            x.checked_sub(1).map(|_| cell - 1),
            (x + 1 < grid.width).then_some(cell + 1),
            cell.checked_add(grid.width).filter(|&it| it < grid.len()),
        ];
        let neighbor = neighbors
            .into_iter()
            .flatten()
            .find(|it| homes.contains(it))?;
        Some((cell, neighbor))
    }

    /// Current bounded report; no polling or additional simulation work on ticks.
    pub fn site_hearings(&self) -> Vec<SiteHearing> {
        let homes = self.occupied_home_cells();
        self.property
            .permits
            .site_hearing_candidates(self.tick as i64)
            .filter_map(|(permit, delay)| {
                let (cell, neighbor) = self.hearing_site(permit, &homes)?;
                Some(SiteHearing {
                    key: permit.key.clone(),
                    filed_tick: permit.filed_tick,
                    cell,
                    neighbor,
                    delay,
                })
            })
            .take(16)
            .collect()
    }

    pub(super) fn do_hold_site_hearing(
        &mut self,
        key: &str,
        filed: i64,
    ) -> Result<i64, SiteHearingRefusal> {
        let permit = self
            .property
            .permits
            .request_by_key(key)
            .ok_or(SiteHearingRefusal::Stale)?;
        if permit.filed_tick != filed {
            return Err(SiteHearingRefusal::Stale);
        }
        self.hearing_site(permit, &self.occupied_home_cells())
            .ok_or(SiteHearingRefusal::NoNeighbor)?;
        let delay = self
            .property
            .permits
            .schedule_site_hearing(key, filed, self.tick as i64)?;
        // Same one-hearing fee and monthly settlement as the blanket policy. No blanket trust.
        self.features.hearings.charge();
        Ok(delay)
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
        use crate::property::permits::Procedure;
        use crate::zones::Zoning;

        let mut city = City::living().ok().unwrap();
        let width = city.world.terrain().grid.width;
        // The founding town leaves gaps between zoned cells. A same-zone
        // addition may merge an occupied parcel and is rightly refused. Select
        // a different zoning from both neighbors, through the ordinary edit API.
        let grid = city.world.terrain().grid;
        let homes = city.occupied_home_cells();
        let candidates: BTreeSet<_> = homes
            .iter()
            .flat_map(|&home| grid.sides(home))
            .filter(|&cell| {
                city.zones().cells()[cell].is_none()
                    && grid
                        .sides(cell)
                        .any(|road| city.roads().cells()[road].is_some())
            })
            .collect();
        let mut selected = None;
        'sites: for cell in candidates {
            for zone in [Zoning::Commercial, Zoning::Industrial] {
                if !city.can_be_zoned(cell, zone)
                    || grid
                        .sides(cell)
                        .any(|other| city.zones().cells()[other] == Some(zone))
                {
                    continue;
                }
                let before = save(&city);
                if city.paint_zone(&[((cell % width) as f64, (cell / width) as f64)], zone) == Ok(1)
                {
                    selected = Some((cell, zone));
                    break 'sites;
                }
                assert_eq!(
                    save(&city),
                    before,
                    "a refused land edit must change nothing"
                );
            }
        }
        let (cell, zone) =
            selected.expect("a distinct lawful frontage parcel beside an occupied home");
        let kind = Definitions::stock()
            .buildings()
            .iter()
            .find(|it| it.zone == zone.kind() && it.intensity == Intensity::Low)
            .unwrap();
        let place = city.parcel_at(cell).unwrap().id.clone();
        let position = city
            .parcels
            .list_parcels()
            .iter()
            .position(|parcel| parcel.id == place)
            .unwrap();
        let lot = city.plots.lots_of(position).first().unwrap();
        assert_eq!(lot.cell, cell);
        assert!(lot.takes(kind));
        let filed = city.tick as i64;
        city.property
            .permits
            .stage(&place, kind, filed, &city.policy, Procedure::default());
        let key = format!("{place}|{}", kind.id);
        assert!(
            city.site_hearings()
                .iter()
                .any(|site| site.key == key && site.cell == cell)
        );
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
        let mut invalid = serde_json::to_value(city.saved()).unwrap();
        let entries = invalid["planning"]["entitlements"].as_array_mut().unwrap();
        let entry = entries
            .iter_mut()
            .find(|entry| entry["key"] == key)
            .unwrap();
        entry["siteHearingTick"] = serde_json::json!(city.tick + 1);
        assert!(City::load(invalid.to_string().as_bytes()).is_err());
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
