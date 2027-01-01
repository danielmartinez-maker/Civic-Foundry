//! What players let people build where.

use prism_domain::cadastre::resurvey::SurveyRefusal;

use super::City;
use crate::zones::Zoning;

impl City {
    /// Zones the cells where that is possible, and returns how many, counting
    /// ones that already had this zone and cells listed twice.
    pub(super) fn do_paint_zone(
        &mut self,
        cells: &[(f64, f64)],
        zoning: Zoning,
    ) -> Result<usize, SurveyRefusal> {
        if cells
            .iter()
            .filter_map(|&(x, y)| self.world.buildable_cell(x, y))
            .any(|cell| self.plots.utility_corridor(cell))
        {
            return Err(SurveyRefusal::ProtectedParcel);
        }
        let cells: Vec<_> = cells
            .iter()
            .filter_map(|&(x, y)| self.world.buildable_cell(x, y))
            .filter(|&cell| self.can_be_zoned(cell, zoning))
            .collect();
        if cells.is_empty() {
            return Ok(0);
        }
        self.edit_land(|city| {
            for &cell in &cells {
                city.zones.paint(cell, zoning);
            }
            Ok(cells.len())
        })
    }

    /// Whether a zone can go on a cell, as far as parcels allow it. Under a building, only
    /// how dense a zone is can change.
    pub fn can_be_zoned(&self, cell: usize, zoning: Zoning) -> bool {
        let now = self.zones.cells()[cell].map(Zoning::kind);
        let is_built = self.buildings.on_lots().contains_key(&cell);
        self.world.terrain().buildable[cell] != 0
            && !self.plots.utility_corridor(cell)
            && self.roads.cells()[cell].is_none()
            && (!self.is_occupied(cell) || is_built && now == Some(zoning.kind()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building_types::{Definition, Intensity};
    use crate::city::CityError;
    use crate::massing::Drafts;
    use crate::zones::ZoneKind;
    use crate::zoning_rules::{District, Envelope};

    fn living() -> City {
        City::living().ok().unwrap()
    }

    fn homes(city: &City) -> Vec<(f64, f64)> {
        let width = city.world.terrain().grid.width;
        let cells = city.zones().cells().iter().enumerate();
        let homes = cells.filter(|it| it.1.map(Zoning::kind) == Some(ZoneKind::Residential));
        homes
            .map(|(cell, _)| ((cell % width) as f64, (cell / width) as f64))
            .collect()
    }

    fn is_large(kind: &Definition) -> bool {
        kind.zone == ZoneKind::Residential && kind.intensity == Intensity::High
    }

    #[test]
    fn houses_can_be_rezoned_for_apartments_and_back() {
        let mut city = living();
        let homes = homes(&city);
        let before: Vec<_> = city.buildings().on_lots().keys().copied().collect();
        assert_eq!(city.paint_zone(&homes, Zoning::Apartments), Ok(homes.len()));
        let after: Vec<_> = city.buildings().on_lots().keys().copied().collect();
        assert_eq!(after, before);
        let lots = city.plots.lots().iter();
        assert!(lots.clone().any(|it| it.is_dense));
        assert!(
            lots.clone()
                .all(|it| it.is_dense == (it.zone == ZoneKind::Residential))
        );
        let parcels = city.parcels.list_parcels();
        let parcel = parcels
            .iter()
            .find(|it| it.zoning_district_id == "R5")
            .unwrap();
        let district = city.district_of(parcel).unwrap();
        assert_eq!(district.id, "R5");
        let room = |zoning| Envelope::of(parcel, &city.parcels, District::of(zoning)).unwrap();
        let [flat, high] = [Zoning::Residential, Zoning::Apartments].map(room);
        assert!(high.max_gross_floor_area_m2 > flat.max_gross_floor_area_m2 * 1.5);

        let again = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(again.zones(), city.zones());
        assert_eq!(again.plots.lots(), city.plots.lots());

        assert_eq!(
            city.paint_zone(&homes, Zoning::Residential),
            Ok(homes.len())
        );
        assert!(!city.plots.lots().iter().any(|it| it.is_dense));
    }

    #[test]
    fn only_how_dense_a_zone_is_can_change_under_a_building() {
        let mut city = living();
        let (&cell, _) = city.buildings().on_lots().iter().next().unwrap();
        let kind = city.zones().cells()[cell].unwrap().kind();
        for zoning in [Zoning::Residential, Zoning::Commercial, Zoning::Industrial] {
            assert_eq!(city.can_be_zoned(cell, zoning), zoning.kind() == kind);
        }
        let width = city.world.terrain().grid.width;
        let place = ((cell % width) as f64, (cell / width) as f64);
        let other = if kind == ZoneKind::Industrial {
            Zoning::Commercial
        } else {
            Zoning::Industrial
        };
        assert_eq!(city.paint_zone(&[place], other), Ok(0));
        assert_eq!(city.zones().cells()[cell].unwrap().kind(), kind);
    }

    /// Whether developers would replace a house with apartments, or build them on empty land,
    /// if everybody wanted to live there.
    fn builds_apartments(zoning: Zoning) -> [bool; 2] {
        let mut city = living();
        city.paint_zone(&homes(&city), zoning).unwrap();
        city.conditions.demand.residential = 1.0;
        let position = |it: &&usize| {
            let lots = city.plots.lots_of(**it);
            lots.first()
                .is_some_and(|it| it.zone == ZoneKind::Residential)
        };
        let position = *city.plots.in_order().iter().find(position).unwrap();
        let mut lot = city.plots.lots_of(position)[0];
        lot.road = lot.cell;
        let access = 0.9;
        let mut plot = city.plot(&lot, &city.land_prices(access), access, &city.leisure());
        plot.conditions.service_quality = 0.9;
        plot.conditions.utility_ratio = 1.0;
        plot.prices.market_rent_multiplier = 2.0;
        plot.rejections.clear();
        let kind = crate::definitions::Definitions::stock()
            .buildings()
            .iter()
            .find(|it| is_large(it))
            .unwrap();
        let project = plot.on_lot(kind);
        let typologies = [kind.typology];
        let mut drafts = Drafts::default();
        let drafts = drafts.of(position, &city.parcels, zoning, &typologies);
        let area = city.parcels.list_parcels()[position].area_m2;
        let can_pay = |it: &_| plot.on_parcel(it, area, &project).feasible;
        let is_new = project.legal && drafts.unwrap().iter().any(can_pay);
        [project.feasible, is_new]
    }

    #[test]
    fn developers_build_apartments_only_where_the_city_wants_them() {
        assert_eq!(builds_apartments(Zoning::Residential), [false, false]);
        assert_eq!(builds_apartments(Zoning::Apartments), [true, true]);
    }

    #[test]
    fn saves_with_dense_factories_are_refused() {
        let mut save = living().saved();
        let mut zones = save.city.zoning.cells.iter_mut();
        let factory = zones.find(|it| ZoneKind::from(it.zone) == ZoneKind::Industrial);
        factory.unwrap().is_dense = true;
        let bytes = serde_json::to_vec(&save).unwrap();
        let refusal = City::load(&bytes).err();
        assert!(
            matches!(refusal, Some(CityError::Damaged("zones"))),
            "{refusal:?}"
        );
    }
}
