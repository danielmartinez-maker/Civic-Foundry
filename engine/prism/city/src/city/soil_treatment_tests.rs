use super::soil_treatment::Refusal;
use super::*;
use crate::zones::Zoning;
use prism_world::terrain_generator::Preset;
use prism_world::world::World;

fn fixture(funds: f64) -> City {
    let world = World::generate(42, 24, 16, 30.0, Preset::Plain).unwrap();
    let mut city = City::found(&world, funds).unwrap();
    city.soil.soak(75, 650);
    city.soil.soak(76, 100);
    city
}

#[test]
fn municipal_soil_treatment_reduces_actual_stock_and_posts_once() {
    let mut city = fixture(250.0);
    let before = city.save_file().unwrap();
    let q = city.quote_soil_treatment(75).unwrap();
    assert_eq!(
        (q.before, q.after, q.removed, q.cost),
        (0.65, 0.4, 0.25, 100.0)
    );
    assert_eq!(city.save_file().unwrap(), before);
    assert_eq!(city.treat_soil(75, q.before).unwrap(), q);
    assert_eq!(city.treasury.balance(), 150.0);
    assert_eq!(city.soil.at(75), 0.4);
    assert_eq!(city.soil.at(76), 0.1);
    assert!((city.soil.clean(75) - 0.72).abs() < 1e-12);
    assert!((city.soil.harm(75) - 0.24).abs() < 1e-12);
    let q = city.treat_soil(76, 0.1).unwrap();
    assert_eq!((q.before, q.after, q.removed), (0.1, 0.0, 0.1));
    assert_eq!(city.treasury.balance(), 50.0);
    let postings = city.treasury.postings();
    let recent: Vec<_> = postings.tail(2).collect();
    assert_eq!(recent.len(), 2);
    assert!(
        recent
            .iter()
            .all(|it| it.reason == "Municipal soil treatment" && it.amount == -100.0)
    );
    assert_eq!(city.soil.list().collect::<Vec<_>>(), vec![(75, 0.4)]);
    let after = city.save_file().unwrap();
    assert_eq!(city.treat_soil(76, 0.1), Err(Refusal::Clean));
    assert_eq!(city.treat_soil(75, 0.4), Err(Refusal::InsufficientFunds));
    assert_eq!(city.treat_soil(usize::MAX, 0.4), Err(Refusal::OutsideMap));
    assert_eq!(city.save_file().unwrap(), after);
    assert_eq!(city.journal().entries().len(), 2);
    let mut replay = City::load(&before).unwrap();
    for entry in city.journal().entries() {
        assert!(replay.redo(&entry.edit));
    }
    assert_eq!(replay.save_file().unwrap(), after);
    let mut restored = City::load(&after).unwrap();
    for _ in 0..60 {
        restored.step().unwrap();
        city.step().unwrap();
    }
    assert_eq!(restored.save_file(), city.save_file());
    assert!(city.soil.at(75) < 0.4);
}

#[test]
fn municipal_soil_treatment_refuses_active_land_and_stale_quote() {
    let mut city = fixture(10_000.0);
    let before = city.save_file().unwrap();
    assert_eq!(city.treat_soil(75, 0.6), Err(Refusal::Changed));
    assert_eq!(city.save_file().unwrap(), before);
    assert!(city.journal().entries().is_empty());

    // Road occupies (3,3); its neighboring zoned tile is also dirty.
    city.build_road(&[(3.0, 3.0), (4.0, 3.0)], RoadKind::Local)
        .unwrap();
    assert_eq!(city.paint_zone(&[(3.0, 2.0)], Zoning::Residential), Ok(1));
    let zoned = 2 * 24 + 3;
    city.soil.soak(zoned, 100);
    let before = city.save_file().unwrap();
    assert_eq!(city.treat_soil(75, 0.65), Err(Refusal::Occupied));
    assert_eq!(city.treat_soil(zoned, 0.1), Err(Refusal::Occupied));
    assert_eq!(city.save_file().unwrap(), before);
    assert_eq!(city.journal().entries().len(), 2);
}

#[test]
fn municipal_soil_treatment_refuses_surface_water() {
    let mut city = City::starter().ok().unwrap();
    let wet = (0..city.world.terrain().grid.len())
        .find(|&cell| city.world.is_water(cell))
        .unwrap();
    city.soil.soak(wet, 800);
    let before = city.save_file().unwrap();
    assert_eq!(city.quote_soil_treatment(wet), Err(Refusal::Wet));
    assert_eq!(city.treat_soil(wet, 0.8), Err(Refusal::Wet));
    assert_eq!(city.save_file().unwrap(), before);
    assert!(city.journal().entries().is_empty());
}

#[test]
fn municipal_soil_treatment_checks_full_footprints_not_only_centers() {
    use super::earthworks::overlaps_cell;
    // A parcel clips the edge of cell (3,3), but does not include its center.
    let cell = 75;
    let length = crate::lots::CELL_METERS;
    let bounds = [3.9 * length, 4.1 * length, 3.2 * length, 3.8 * length];
    assert!(overlaps_cell(cell, 24, &bounds));
    assert!(!overlaps_cell(cell - 1, 24, &bounds));

    let mut city = City::living().ok().unwrap();
    let occupied = *city.buildings().on_lots().keys().next().unwrap();
    city.soil.soak(occupied, 500);
    let saved = city.save_file().unwrap();
    assert_eq!(city.treat_soil(occupied, 0.5), Err(Refusal::Occupied));
    assert_eq!(city.save_file().unwrap(), saved);
}
