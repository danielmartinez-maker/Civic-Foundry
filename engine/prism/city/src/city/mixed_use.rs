//! Homes above shops and offices.

use super::City;
use crate::buildings::LotBuildingStatus;
use crate::zones::{ZoneKind, Zoning};

fn places(city: &City, kind: ZoneKind) -> Vec<(f64, f64)> {
    let width = city.world.terrain().grid.width;
    let zones = city.zones().cells().iter().enumerate();
    let cells = zones.filter(|it| it.1.map(Zoning::kind) == Some(kind));
    cells
        .map(|(cell, _)| ((cell % width) as f64, (cell / width) as f64))
        .collect()
}

/// Mixed buildings in use, by cell.
fn mixed(city: &City) -> Vec<usize> {
    let on_lots = city.buildings().on_lots().iter();
    let mixed = on_lots
        .filter(|(_, it)| it.definition.is_mixed() && it.status == LotBuildingStatus::Occupied);
    mixed.map(|(&cell, _)| cell).collect()
}

/// A city that replaced its shops with homes above shops.
fn downtown() -> City {
    let mut city = City::living().ok().unwrap();
    let shops = places(&city, ZoneKind::Commercial);
    assert_eq!(city.paint_zone(&shops, Zoning::Mixed), Ok(shops.len()));
    let standing: Vec<_> = city.buildings().on_lots().iter().collect();
    let standing = standing
        .iter()
        .filter(|it| it.1.definition.zone == ZoneKind::Commercial);
    let cells: Vec<_> = standing.map(|it| *it.0).collect();
    for cell in cells {
        city.tear_down(cell).unwrap();
    }
    let lives_there = |city: &City| {
        let firms = || city.economy().firms().filter(|it| it.is_open());
        mixed(city).iter().any(|&cell| {
            city.households().people_at(cell) > 0.0 && firms().any(|it| it.cell == cell)
        })
    };
    while !lives_there(&city) {
        assert!(city.tick < 6_000, "{:?}", mixed(&city));
        city.step().unwrap();
    }
    city
}

#[test]
fn people_live_above_firms() {
    let mut city = downtown();
    let zones = city.saved().city.zoning.cells;
    assert!(
        zones
            .iter()
            .any(|it| it.is_dense && ZoneKind::from(it.zone) == ZoneKind::Commercial)
    );
    let on_lots = city.buildings().on_lots().values();
    let built_there = on_lots.filter(|it| it.definition.zone == ZoneKind::Commercial);
    assert!(built_there.count() > 0);

    // Whatever holds for homes and firms holds here, too.
    let cell = *mixed(&city)
        .iter()
        .find(|&&cell| city.households().people_at(cell) > 0.0)
        .unwrap();
    let room = f64::from(city.buildings().on_lots()[&cell].definition.resident_capacity);
    for _ in 0..300 {
        city.step().unwrap();
        assert!(city.households().people_at(cell) <= room);
        assert_eq!(city.households().books().sum(), 0);
    }

    let mut loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
    assert_eq!(loaded.zones(), city.zones());
    for _ in 0..200 {
        city.step().unwrap();
        loaded.step().unwrap();
    }
    let texts = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
    assert!(texts[0] == texts[1], "saves change the future");
}

#[test]
fn who_lost_a_home_above_a_shop_looks_for_another() {
    let mut city = downtown();
    let mut homes = mixed(&city).into_iter();
    let cell = homes
        .find(|&cell| city.households().people_at(cell) > 0.0)
        .unwrap();
    let people = city.population();
    city.tear_down(cell).unwrap();
    assert_eq!(city.households().people_at(cell), 0.0);
    assert_eq!(city.population(), people);
    let firms = city.economy().firms();
    assert!(firms.filter(|it| it.is_open()).all(|it| it.cell != cell));
}

#[test]
fn each_zone_has_its_own_buildings() {
    let mut city = City::living().ok().unwrap();
    let kinds = |city: &City| {
        let lots = city.plots.lots().iter();
        let lots = lots.filter(|it| it.zone == ZoneKind::Commercial);
        let kinds = lots.flat_map(|lot| {
            let all = crate::definitions::Definitions::stock().buildings().iter();
            all.filter(|kind| lot.takes(kind)).map(|kind| kind.is_mixed())
        });
        kinds.collect::<Vec<_>>()
    };
    assert!(!kinds(&city).is_empty() && !kinds(&city).contains(&true));
    let shops = places(&city, ZoneKind::Commercial);
    city.paint_zone(&shops, Zoning::Mixed).unwrap();
    assert!(!kinds(&city).is_empty() && !kinds(&city).contains(&false));
}
