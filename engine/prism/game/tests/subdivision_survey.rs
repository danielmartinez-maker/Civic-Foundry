#![allow(
    clippy::unwrap_used,
    reason = "a test stops where something is missing"
)]

use prism_city::{city::City, zones::Zoning};
use prism_game::inspect::parcel::subdivision;

fn vacant(how_many: u32, kind: Zoning) -> (City, usize) {
    let mut city = City::starter().ok().unwrap();
    let cells: Vec<_> = (50..50 + how_many).map(|x| (f64::from(x), 32.0)).collect();
    assert_eq!(city.paint_zone(&cells, kind).unwrap(), cells.len());
    let cell = 32 * city.world.terrain().grid.width + 50;
    assert_eq!(
        city.parcel_at(cell).unwrap().area_m2,
        400.0 * f64::from(how_many)
    );
    (city, cell)
}

#[test]
fn vacant_frontage_survey_measures_two_lots_without_changing_the_city() {
    let (city, cell) = vacant(2, Zoning::Residential);
    let before = city.save_file().unwrap();
    let report = subdivision(&city, cell);
    assert!(
        report.contains("Meets the area and street-frontage minimums"),
        "{report}"
    );
    assert!(
        report.contains("400.0 m²") && report.contains("20.0 m"),
        "{report}"
    );
    assert!(
        report.contains("north–south") && report.contains("Planning estimate"),
        "{report}"
    );
    assert_eq!(city.save_file().unwrap(), before);
    let copy = City::load(&before).unwrap();
    assert_eq!(subdivision(&copy, cell), report);
}

#[test]
fn two_two_hundred_meter_lots_fail_r2_but_pass_apartment_minimums() {
    let (mut city, cell) = vacant(1, Zoning::Residential);
    let result = subdivision(&city, cell);
    assert!(
        result.contains("Below the district minimum") && result.contains("250.0 m²"),
        "{result}"
    );
    city.paint_zone(&[(50.0, 32.0)], Zoning::Apartments)
        .unwrap();
    let result = subdivision(&city, cell);
    assert!(
        result.contains("Meets the area and street-frontage minimums")
            && result.contains("180.0 m²"),
        "{result}"
    );
}

#[test]
fn no_parcel_and_standing_building_do_not_receive_a_candidate() {
    let city = City::living().ok().unwrap();
    let road = city
        .roads()
        .cells()
        .iter()
        .position(Option::is_some)
        .unwrap();
    assert!(subdivision(&city, road).contains("No parcel"));
    let cell = *city.buildings().on_lots().keys().next().unwrap();
    assert!(subdivision(&city, cell).contains("standing building"));
}

#[test]
fn surveyed_two_lot_areas_and_frontages_match_real_splits_on_private_copies() {
    use prism_city::zoning_rules::frontage_length;
    use prism_domain::cadastre::types::WorldPoint;
    for width in [1, 2, 3, 4] {
        let (city, cell) = vacant(width, Zoning::Apartments);
        let parcel = city.parcel_at(cell).unwrap();
        let mut copy = city.parcels().clone();
        let x = (50.0 + 0.5 * f64::from(width)) * 20.0;
        let result = copy.split_parcel(
            &parcel.id,
            &[WorldPoint { x, y: 640.0 }, WorldPoint { x, y: 660.0 }],
        );
        assert!(result.committed, "{:?}", result.rejection_reasons);
        assert_eq!(result.resulting_parcel_ids.len(), 2);
        let report = subdivision(&city, cell);
        for id in &result.resulting_parcel_ids {
            let child = copy.get_parcel(id).unwrap();
            assert!(
                report.contains(&format!("{:.1} m²", child.area_m2)),
                "{report}"
            );
            assert!(
                report.contains(&format!("{:.1} m", frontage_length(child, &copy))),
                "{report}"
            );
        }
        assert!(city.parcels().get_parcel(&parcel.id).is_some());
    }
}

#[test]
fn land_away_from_roads_reports_no_live_frontage() {
    let mut city = City::starter().ok().unwrap();
    assert_eq!(
        city.paint_zone(&[(51.0, 33.0), (52.0, 33.0)], Zoning::Apartments)
            .unwrap(),
        2
    );
    let cell = 33 * city.world.terrain().grid.width + 51;
    let report = subdivision(&city, cell);
    assert!(report.contains("No verified street frontage"), "{report}");
}

#[test]
fn saved_title_easement_and_nonrectangular_domain_geometry_are_respected() {
    use prism_domain::cadastre::types::{EasementKind, WorldPoint};
    let (city, cell) = vacant(2, Zoning::Residential);
    let id = city.parcel_at(cell).unwrap().id.clone();
    let mut titled = city.saved();
    titled
        .city
        .urban_fabric
        .parcels
        .iter_mut()
        .find(|p| p.id == id)
        .unwrap()
        .owner_id = Some("existing-owner".into());
    let city_with_title = City::load(&serde_json::to_vec(&titled).unwrap()).unwrap();
    assert!(subdivision(&city_with_title, cell).contains("recorded owner"));
    let mut graph = city.parcels().clone();
    let easement = graph.create_easement(
        std::slice::from_ref(&id),
        EasementKind::Utility,
        &[
            WorldPoint { x: 1001., y: 641. },
            WorldPoint { x: 1039., y: 641. },
        ],
    );
    assert!(easement.committed);
    let mut saved = city.saved();
    saved.city.urban_fabric = graph.snapshot();
    let city_with_easement = City::load(&serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(subdivision(&city_with_easement, cell).contains("has an easement"));
    let mut diagonal = city.parcels().clone();
    assert!(
        diagonal
            .split_parcel(
                &id,
                &[
                    WorldPoint { x: 1000., y: 640. },
                    WorldPoint { x: 1040., y: 660. }
                ]
            )
            .committed
    );
    saved.city.urban_fabric = diagonal.snapshot();
    let triangular = City::load(&serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(subdivision(&triangular, cell).contains("Only rectangular"));
}

#[test]
fn vertical_street_gives_each_half_its_real_frontage() {
    let mut city = City::starter().ok().unwrap();
    assert_eq!(
        city.paint_zone(&[(49.0, 33.0), (49.0, 34.0)], Zoning::Residential)
            .unwrap(),
        2
    );
    let at = 33 * city.world.terrain().grid.width + 49;
    let text = subdivision(&city, at);
    assert!(
        text.contains("east–west")
            && text.contains("Meets the area")
            && text.contains("20.0 m live street frontage"),
        "{text}"
    );
    assert!(text.contains("North lot") && text.contains("South lot"));
}
