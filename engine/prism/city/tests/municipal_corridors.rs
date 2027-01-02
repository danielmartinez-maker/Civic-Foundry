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

#[test]
fn road_closure_and_utility_corridor_have_independent_authorities_and_reload() {
    let (mut city, cell, _) = fresh();
    for road in [
        vec![(4., 8.), (4., 9.), (4., 10.), (4., 11.)],
        vec![(4., 11.), (5., 11.), (6., 11.), (7., 11.)],
        vec![(7., 11.), (7., 10.), (7., 9.), (7., 8.)],
    ] {
        city.build_road(&road, RoadKind::Local).unwrap();
    }
    let parcel = city.parcel_at(cell).unwrap().id.clone();
    city.reserve_utility_corridor(cell, &parcel).unwrap();
    let rights = city.parcels().snapshot();
    let link = [8 * 24 + 4, 8 * 24 + 5];
    city.start_construction_closure(link, 10.0).unwrap();
    assert_eq!(city.parcels().snapshot(), rights);
    let works = city.saved_obstructions();
    assert_eq!(works.incidents.len(), 1);
    assert_eq!(works.incidents[0].capacity_multiplier, 0.0);
    let both = city.save_file().unwrap();
    assert!(city.build_road(&[(4., 7.)], RoadKind::Local).is_err());
    assert!(city.paint_zone(&[(4., 7.)], Zoning::Commercial).is_err());
    assert_eq!(city.save_file().unwrap(), both);

    let mut loaded = City::load(&both).unwrap();
    assert_eq!(loaded.save_file().unwrap(), both);
    assert!(loaded.utility_corridor_at(cell).is_some());
    loaded.release_utility_corridor(cell, &parcel).unwrap();
    assert!(loaded.utility_corridor_at(cell).is_none());
    assert_eq!(loaded.saved_obstructions(), works);
    loaded.set_road_works(link, None).unwrap();
    assert!(loaded.saved_obstructions().incidents.is_empty());
}

fn relocation_fixture() -> (City, usize, String, usize, String) {
    let (mut city, source, source_parcel) = fresh();
    city.paint_zone(&[(8., 7.), (9., 7.)], Zoning::Residential)
        .unwrap();
    let target = 7 * 24 + 8;
    let target_parcel = city.parcel_at(target).unwrap().id.clone();
    assert_ne!(source_parcel, target_parcel);
    city.reserve_utility_corridor(source, &source_parcel)
        .unwrap();
    assert!(
        city.can_reserve_utility_corridor(target, &target_parcel)
            .is_ok()
    );
    (city, source, source_parcel, target, target_parcel)
}

fn relocate(
    source: usize,
    source_parcel: &str,
    target: usize,
    target_parcel: &str,
) -> prism_city::city::edits::Edit {
    serde_json::from_value(serde_json::json!({
        "do": "relocateUtilityCorridor",
        "sourceCell": source,
        "sourceParcel": source_parcel,
        "targetCell": target,
        "targetParcel": target_parcel,
    }))
    .expect("journal knows the atomic utility corridor relocation")
}

#[test]
fn atomic_corridor_relocation_moves_one_exclusive_right_and_round_trips() {
    let (mut city, source, from, target, to) = relocation_fixture();
    let before = city.save_file().unwrap();
    let cash = city.treasury.balance();
    let old_id = city.utility_corridor_at(source).unwrap().id.clone();
    let journal_count = city.journal().entries().len();
    let candidates = city.corridor_relocation_candidates(source, &from);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].cell, target);
    assert_eq!(candidates[0].parcel, to);
    assert_eq!(city.save_file().unwrap(), before);
    let edit = relocate(source, &from, target, &to);
    assert!(city.redo(&edit));
    assert_eq!(city.journal().entries().len(), journal_count + 1);
    assert_eq!(city.treasury.balance(), cash);
    assert!(city.utility_corridor_at(source).is_none());
    let right = city
        .utility_corridor_at(target)
        .expect("replacement protected");
    assert_eq!(right.parcel_ids.as_slice(), std::slice::from_ref(&to));
    assert_ne!(right.id, old_id);
    assert_eq!(city.parcels().list_easements().len(), 1);
    assert!(city.public_home_plans(source).is_ok());
    assert!(city.public_home_plans(target).is_err());
    let relocated = city.save_file().unwrap();
    assert!(city.build_road(&[(8., 7.)], RoadKind::Local).is_err());
    assert_eq!(city.save_file().unwrap(), relocated);

    let loaded = City::load(&relocated).unwrap();
    assert_eq!(loaded.save_file().unwrap(), relocated);
    assert!(loaded.utility_corridor_at(target).is_some());
    let mut replay = City::load(&before).unwrap();
    assert!(replay.redo(&edit));
    assert_eq!(replay.save_file().unwrap(), relocated);
}

#[test]
fn atomic_corridor_relocation_refuses_stale_same_and_occupied_targets_without_releasing_source() {
    let (mut city, source, from, target, to) = relocation_fixture();
    let before = city.save_file().unwrap();
    let journal_count = city.journal().entries().len();
    for command in [
        relocate(source, &from, target, "old-target"),
        relocate(source, "old-source", target, &to),
        relocate(source, &from, source, &from),
        relocate(source, &from, usize::MAX, &to),
    ] {
        assert!(!city.redo(&command));
        assert_eq!(city.save_file().unwrap(), before);
        assert_eq!(city.journal().entries().len(), journal_count);
    }
    let plan = city.public_home_plans(target).unwrap();
    city.build_public_homes(target, plan[0].definition.id)
        .unwrap();
    let occupied = city.save_file().unwrap();
    assert!(
        city.corridor_relocation_candidates(source, &from)
            .is_empty()
    );
    assert!(!city.redo(&relocate(source, &from, target, &to)));
    assert_eq!(city.save_file().unwrap(), occupied);
    assert!(city.utility_corridor_at(source).is_some());
    assert!(city.utility_corridor_at(target).is_none());
}
