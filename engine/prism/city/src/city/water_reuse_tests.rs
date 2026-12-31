use super::*;
use crate::utilities::WATER_STORAGE;

fn fixture(setting: Option<serde_json::Value>) -> Result<City, CityError> {
    let mut city = City::living().ok().unwrap();
    for plant in city.utilities.of_kind_mut(UtilityKind::Water) {
        plant.stored_water = 0;
        plant.queued_sewage = 61;
    }
    let mut save = serde_json::to_value(city.saved()).unwrap();
    if let Some(setting) = setting {
        save["waterReuse"] = setting;
    }
    City::load(&serde_json::to_vec(&save).unwrap())
}

#[test]
fn water_reuse_conserves_treated_effluent_and_uses_existing_tanks() {
    let mut off = fixture(None).unwrap();
    let mut on = fixture(Some(true.into())).unwrap();
    let mut demand = off.consumers();
    for user in &mut demand {
        user.water_demand = 100;
    }
    let (dry, sewage) = off.pump(&demand);
    let (wet, recycled) = on.pump(&demand);
    assert_eq!(dry.delivered_units, wet.delivered_units);
    assert_eq!(dry.production_units, wet.production_units);
    assert_eq!(sewage.treated_units, recycled.treated_units);
    assert_eq!(sewage.pending_units, recycled.pending_units);
    let mut total = 0;
    for (i, plant) in on
        .utilities
        .of_kind(UtilityKind::Water)
        .into_iter()
        .enumerate()
    {
        let old = &dry.facilities[i];
        let accepted =
            (WATER_STORAGE - old.storage_units).min(sewage.facilities[i].treated_units / 2);
        total += accepted;
        assert_eq!(plant.stored_water, old.storage_units + accepted);
        assert_eq!(wet.facilities[i].storage_units, plant.stored_water);
    }
    assert!(total > 0, "fixture must produce genuinely useful water");
}

#[test]
fn water_reuse_save_is_optional_strict_and_continues() {
    let off = fixture(None).unwrap();
    assert!(
        serde_json::to_value(off.saved())
            .unwrap()
            .get("waterReuse")
            .is_none()
    );
    assert!(fixture(Some("on".into())).is_err());
    let mut on = fixture(Some(true.into())).unwrap();
    let saved = on.save_file().unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&saved).unwrap()["waterReuse"],
        true
    );
    let mut again = City::load(&saved).unwrap();
    for _ in 0..35 {
        on.step().unwrap();
        again.step().unwrap();
    }
    assert_eq!(on.save_file(), again.save_file());
}

#[test]
fn water_reuse_boundaries_and_journal_do_not_create_water() {
    assert_eq!(sewage::reclaim(61, WATER_STORAGE - 12), 12);
    assert_eq!(sewage::reclaim(61, 0), 30);
    assert_eq!(sewage::reclaim(9, WATER_STORAGE), 0);
    assert_eq!(sewage::reclaim(0, 0), 0);
    let mut city = fixture(None).unwrap();
    let initial = city.save_file().unwrap();
    city.set_water_reuse(true);
    let edit = city.journal().entries().last().unwrap().edit.clone();
    let mut again = City::load(&initial).unwrap();
    assert!(again.redo(&edit) && again.reuses_water());
    assert_eq!(again.save_file(), city.save_file());
    city.set_water_reuse(false);
    assert_eq!(city.save_file().unwrap(), initial);
}

#[test]
fn water_reuse_meters_match_each_plant_and_outage_cannot_refill() {
    let mut city = fixture(Some(true.into())).unwrap();
    let mut demand = city.consumers();
    for user in &mut demand {
        user.water_demand = 100;
    }
    let (water, sewage) = city.pump(&demand);
    let returned: u64 = sewage
        .facilities
        .iter()
        .map(|plant| plant.reclaimed_units)
        .sum();
    let treated = sewage.treated_units;
    assert!(returned > 0 && returned <= treated / 2);
    city.remember_water(water, sewage);
    assert_eq!(
        city.water_reuse_reading(),
        Some((city.tick, treated, returned))
    );
    let mut stored = 0;
    let due = city.tick.next_multiple_of(10) + 120;
    for plant in city.utilities.of_kind_mut(UtilityKind::Water) {
        stored += plant.stored_water;
        plant.health.repaired_tick = Some(due);
    }
    let (water, sewage) = city.pump(&demand);
    assert_eq!((water.production_units, sewage.treated_units), (0, 0));
    assert!(water.delivered_units > 0);
    assert!(sewage.facilities.iter().all(|r| r.reclaimed_units == 0));
    let left: u64 = water.facilities.iter().map(|r| r.storage_units).sum();
    assert_eq!(left + water.delivered_units + water.spilled_units, stored);
}
