//! Real cadastral rights, conflicting edits, persistence and journal replay.
use prism_city::city::City;
use prism_city::roads::RoadKind;
use prism_city::zones::Zoning;
use prism_world::terrain_generator::Preset;
use prism_world::world::World;

fn fresh() -> (City, usize, String) {
    let world = World::generate(42, 24, 16, 30.0, Preset::Plain).unwrap();
    let mut city = City::found(&world, 2_000_000.0).unwrap();
    let road: Vec<_> = (2..=12).map(|x| (f64::from(x), 8.0)).collect();
    city.build_road(&road, RoadKind::Local).unwrap();
    city.paint_zone(&[(4.0, 7.0), (5.0, 7.0)], Zoning::Residential)
        .unwrap();
    let cell = 7 * 24 + 4;
    let parcel = city.parcel_at(cell).unwrap().id.clone();
    (city, cell, parcel)
}

#[test]
fn utility_corridor_blocks_real_development_and_land_edits_until_release() {
    let (mut city, cell, parcel) = fresh();
    assert!(city.public_home_plans(cell).is_ok());
    let before = city.save_file().unwrap();
    let cash = city.treasury.balance();
    city.reserve_utility_corridor(cell, &parcel).unwrap();
    assert_eq!(city.treasury.balance(), cash);
    assert!(city.utility_corridor_at(cell).is_some());
    assert!(city.public_home_plans(cell).is_err());
    assert!(city.subdivision_at(cell).is_err());
    let protected = city.save_file().unwrap();
    assert!(city.build_road(&[(4.0, 7.0)], RoadKind::Local).is_err());
    assert!(city.clear(cell).is_err());
    assert!(city.paint_zone(&[(4.0, 7.0)], Zoning::Commercial).is_err());
    assert!(city.reserve_utility_corridor(cell, &parcel).is_err());
    assert!(
        city.release_utility_corridor(cell, "another-parcel")
            .is_err()
    );
    assert_eq!(city.save_file().unwrap(), protected);

    let mut restored = City::load(&protected).unwrap();
    assert!(restored.utility_corridor_at(cell).is_some());
    assert!(restored.public_home_plans(cell).is_err());
    assert!(restored.clear(cell).is_err());
    restored.release_utility_corridor(cell, &parcel).unwrap();
    assert!(restored.utility_corridor_at(cell).is_none());
    assert!(restored.public_home_plans(cell).is_ok());
    assert!(
        restored
            .paint_zone(&[(4.0, 7.0)], Zoning::Commercial)
            .is_ok()
    );

    let mut replay = City::load(&before).unwrap();
    let edit = &city.journal().entries().last().unwrap().edit;
    assert!(replay.redo(edit));
    assert_eq!(replay.parcels().snapshot(), city.parcels().snapshot());
}

#[test]
fn occupied_or_invalid_sites_cannot_be_reserved_and_geometry_corruption_is_refused() {
    let (mut city, cell, parcel) = fresh();
    assert!(city.reserve_utility_corridor(usize::MAX, &parcel).is_err());
    let public = city.public_home_plans(cell).unwrap();
    let plan = &public[0];
    city.build_public_homes(cell, plan.definition.id).unwrap();
    let before = city.save_file().unwrap();
    assert!(city.reserve_utility_corridor(cell, &parcel).is_err());
    assert_eq!(city.save_file().unwrap(), before);

    let mut private = City::living().map_err(|error| error.0).unwrap();
    let cell = *private.buildings().on_lots().keys().next().unwrap();
    let parcel = private.parcel_at(cell).unwrap().id.clone();
    let before = private.save_file().unwrap();
    assert!(private.reserve_utility_corridor(cell, &parcel).is_err());
    assert_eq!(private.save_file().unwrap(), before);

    let (mut city, cell, parcel) = fresh();
    city.reserve_utility_corridor(cell, &parcel).unwrap();
    let mut save: serde_json::Value = serde_json::from_slice(&city.save_file().unwrap()).unwrap();
    save["urbanFabric"]["easements"][0]["geometry"][0]["x"] = 1_000_000.into();
    assert!(City::load(&serde_json::to_vec(&save).unwrap()).is_err());
}

#[test]
fn ordinary_utility_easements_keep_their_existing_semantics() {
    let (mut city, cell, parcel) = fresh();
    city.reserve_utility_corridor(cell, &parcel).unwrap();
    let mut save: serde_json::Value = serde_json::from_slice(&city.save_file().unwrap()).unwrap();
    save["urbanFabric"]["easements"][0]["id"] = format!("easement:utility:{parcel}").into();
    let mut old = City::load(&serde_json::to_vec(&save).unwrap()).unwrap();
    assert!(old.utility_corridor_at(cell).is_none());
    assert!(old.release_utility_corridor(cell, &parcel).is_err());
    assert!(old.reserve_utility_corridor(cell, &parcel).is_err());
    assert_eq!(old.parcels().list_easements().len(), 1);
    assert!(old.public_home_plans(cell).is_ok());
}
