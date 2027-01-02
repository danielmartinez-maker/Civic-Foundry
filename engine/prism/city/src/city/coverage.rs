//! Tests of how far services go around in a whole city, and of the size of their fleets.

use super::City;
use crate::coverage::{SchoolAccess, Served, access, schooling};
use crate::ecs::Workers;
use prism_domain::compat::city_save::SavedCallStatus;

use crate::services::{DEPARTMENTS, Department, FleetRefusal, ServiceKind};

fn town() -> City {
    let mut city = City::living().ok().unwrap();
    city.treasury
        .credit(1_000_000.0, "For more services".to_owned());
    city
}

fn go_on(city: &mut City) {
    for _ in 0..10 {
        city.step().unwrap();
    }
}

/// What everyone needs together, and the mean access by need.
fn coverage(city: &City, department: Department) -> (f64, f64) {
    let (mut need, mut served) = (0.0, 0.0);
    let mut cells: Vec<_> = city.needs.keys().copied().collect();
    cells.sort_unstable();
    for cell in cells {
        let want = city.needs[&cell].of(department);
        need += want;
        served += want * city.access[&cell].of(department);
    }
    (need, served / need)
}

#[test]
fn less_money_for_a_clinic_leaves_people_out_until_there_is_another() {
    let mut city = town();
    go_on(&mut city);
    let (_, before) = coverage(&city, Department::Healthcare);
    // The staff of the clinic leaves room for fewer patients than there are now.
    city.set_funding(Department::Healthcare, 50.0);
    for _ in 0..40 {
        go_on(&mut city);
    }
    let (_, crowded) = coverage(&city, Department::Healthcare);
    assert!(crowded < before - 0.1, "{before} {crowded}");
    city.do_place_service(ServiceKind::Hospital, 58.0, 42.0)
        .ok()
        .unwrap();
    go_on(&mut city);
    let (_, helped) = coverage(&city, Department::Healthcare);
    assert!(helped > crowded + 0.1, "{crowded} {helped}");
}

#[test]
fn twice_the_need_is_served_worse_and_never_better() {
    let mut city = town();
    go_on(&mut city);
    let sites = city.sites();
    let served = |times: f64| {
        let needs: Vec<_> = sites.iter().map(|it| city.needs[&it.cell]).collect();
        let needs = needs.into_iter().map(|mut it| {
            it.fire *= times;
            it.police *= times;
            it.healthcare *= times;
            it.garbage *= times;
            it
        });
        let needs: Vec<_> = needs.collect();
        let busy = vec![0.0; city.services.list().len()];
        let schools = vec![0.0; sites.len()];
        access(
            &Workers::default(),
            city.streets(),
            &city.services,
            &Served::of(&Workers::default(), &city.streets(), &sites),
            &needs,
            &busy,
            &schools,
        )
    };
    let (once, many) = (served(1.0), served(50.0));
    for ((department, once), (_, many)) in once.unserved.iter().zip(&many.unserved) {
        assert!((many.needed - once.needed * 50.0).abs() < 1e-6 * many.needed);
        assert!((many.too_far - once.too_far * 50.0).abs() < 1e-6 * many.needed);
        assert!(many.too_far + many.too_busy <= many.needed + 1e-6);
        if city.services.of(*department).is_empty() {
            assert_eq!((many.too_busy, once.too_busy), (0.0, 0.0));
        } else {
            assert!(many.too_busy > once.too_busy * 50.0 + many.needed * 0.1);
        }
    }
    let (once, many) = (once.access, many.access);
    let mut worse = 0;
    for department in DEPARTMENTS {
        for (once, many) in once.iter().zip(&many) {
            assert!(many.of(department) <= once.of(department) + 1e-9);
            worse += usize::from(many.of(department) < once.of(department) - 0.1);
        }
    }
    assert!(worse > sites.len() / 2, "{worse}");
}

#[test]
fn a_city_without_police_says_that_nobody_is_near() {
    let mut city = town();
    go_on(&mut city);
    assert_eq!(city.unserved().len(), DEPARTMENTS.len() - 1);
    assert!(city.services.of(Department::Police).is_empty());
    for &(department, it) in city.unserved() {
        assert!(it.needed > 0.0, "{department:?}");
        assert!(it.too_far + it.too_busy <= it.needed + 1e-9);
        let is_all = (it.too_far - it.needed).abs() < 1e-9 && it.too_busy == 0.0;
        let has_none = city.services.of(department).is_empty();
        assert_eq!(is_all, has_none, "{department:?}");
    }
}

#[test]
fn facilities_never_do_more_than_they_can() {
    let mut city = town();
    go_on(&mut city);
    for service in city.services.list() {
        let work = city.work_at(service.cell).unwrap();
        assert!(work.done <= work.possible + 1e-9);
        assert!(work.done > 0.0, "{}", service.id);
    }
}

#[test]
fn more_engines_take_care_of_more_and_cost_more() {
    let mut city = town();
    let services = city.services.list().iter();
    let mut stations = services.filter(|it| it.definition.kind == ServiceKind::FireStation);
    let cell = stations.next().unwrap().cell;
    let at = city.services.at(cell).unwrap();
    let state = |city: &City| {
        let service = &city.services.list()[at];
        let cost = city.services.operating_cost(Department::Fire);
        (service.operation().vehicles_in_service, cost)
    };
    let (_, usual) = state(&city);
    let money = city.treasury.balance();
    city.set_fleet(cell, 4).unwrap();
    assert_eq!(money - city.treasury.balance(), 10_000.0);
    // Crews are hired from shift to shift.
    for _ in 0..60 {
        go_on(&mut city);
    }
    assert_eq!(state(&city).0, 4);
    assert!(state(&city).1 > usual * 1.5);

    let saved = serde_json::to_vec(&city.saved()).unwrap();
    let again = City::load(&saved).ok().unwrap();
    assert_eq!(serde_json::to_vec(&again.saved()).unwrap(), saved);
    assert_eq!(state(&again), state(&city));

    let engines = |city: &City| {
        let list = city.field_services.responders().list().iter();
        list.filter(|it| it.facility == at).count()
    };
    assert_eq!(engines(&city), 4);
    // Those that would go may have to come back first.
    while let Err(refusal) = city.set_fleet(cell, 1) {
        assert_eq!((refusal, engines(&city)), (FleetRefusal::OnTheRoad, 4));
        city.step().unwrap();
    }
    assert_eq!(engines(&city), 1);
}

/// Lets the second truck of a new landfill finish a call.
fn city_with_two_trucks() -> (City, usize, String) {
    let mut city = town();
    city.do_place_service(ServiceKind::Landfill, 58.0, 42.0)
        .unwrap();
    let landfill = city.services.list().last().unwrap();
    let (cell, truck) = (landfill.cell, format!("service-vehicle:{}:2", landfill.id));
    let is_done = |city: &City| {
        let calls = city.field_services.calls().all();
        let mut done = calls.iter().filter(|it| it.completed.is_some());
        done.any(|it| it.response.vehicle.as_ref() == Some(&truck))
    };
    for _ in 0..1_000 {
        if is_done(&city) {
            return (city, cell, truck);
        }
        city.step().unwrap();
    }
    panic!("the second truck did nothing");
}

#[test]
fn a_city_that_sold_a_truck_opens_again() {
    let (mut city, cell, truck) = city_with_two_trucks();
    while city.set_fleet(cell, 1).is_err() {
        city.step().unwrap();
    }
    let save = serde_json::to_string(&city.saved()).unwrap();
    assert!(!save.contains(&truck));
    let again = City::load(save.as_bytes()).ok().unwrap();
    assert_eq!(serde_json::to_string(&again.saved()).unwrap(), save);
}

/// Older versions wrote such saves.
#[test]
fn a_save_with_a_finished_call_of_a_sold_truck_opens() {
    let (mut city, cell, truck) = city_with_two_trucks();
    let calls = city.field_services.calls.clone();
    while city.set_fleet(cell, 1).is_err() {
        city.step().unwrap();
    }
    city.field_services.calls = calls;
    let mut save = city.saved();
    let open = |save: &_| City::load(&serde_json::to_vec(save).unwrap());
    let opened = open(&save).ok().unwrap().saved();
    let opened = serde_json::to_string(&opened).unwrap();
    assert!(!opened.contains(&truck));

    // Nobody can be on the way without a truck.
    let mut calls = save.city.services.jobs.iter_mut();
    let call = calls.find(|it| it.assigned_vehicle_id.as_ref() == Some(&truck));
    let call = call.unwrap();
    call.status = SavedCallStatus::Assigned;
    call.completion_tick = None;
    assert!(open(&save).is_err());
}

#[test]
fn a_fleet_that_cannot_be_changes_nothing() {
    let mut city = town();
    let cell_of = |city: &City, kind| {
        let mut list = city.services.list().iter();
        list.find(|it| it.definition.kind == kind).unwrap().cell
    };
    let station = cell_of(&city, ServiceKind::FireStation);
    let school = cell_of(&city, ServiceKind::ElementarySchool);
    let all = city.treasury.balance();
    city.treasury.try_debit(all, "Spent".to_owned()).unwrap();
    let before = serde_json::to_value(city.saved()).unwrap();
    for (cell, vehicles, refusal) in [
        (station, 0, FleetRefusal::NoSuchSize),
        (station, 7, FleetRefusal::NoSuchSize),
        (station, 6, FleetRefusal::InsufficientFunds),
        (school, 1, FleetRefusal::NoVehicles),
        (0, 1, FleetRefusal::NoFacility),
    ] {
        assert_eq!(city.set_fleet(cell, vehicles), Err(refusal));
    }
    let after = serde_json::to_value(city.saved()).unwrap();
    assert_eq!(after, before);
}

#[test]
fn saves_with_fleets_that_cannot_be_do_not_load() {
    let save = serde_json::to_value(town().saved()).unwrap();
    let with = |vehicles: u32| {
        let mut save = save.clone();
        let list = save["services"]["facilities"].as_array_mut().unwrap();
        let mut stations = list.iter_mut().filter(|it| it["type"] == "fire_station");
        stations.next().unwrap()["vehicles"] = vehicles.into();
        City::load(&serde_json::to_vec(&save).unwrap()).is_ok()
    };
    // Two are usual, and saves leave that out.
    assert_eq!([0, 2, 7].map(with), [false; 3]);
    assert!(with(3));
}

#[test]
fn older_children_go_to_high_schools_as_far_as_there_are_seats() {
    let mut city = town();
    let teenagers = |city: &City| city.households.teenagers().values().sum::<f64>();
    let count = teenagers(&city);
    let pupils: f64 = city.households.pupils().values().sum();
    let children: f64 = city.households.at_home().map(|it| it.1.ages.children).sum();
    assert!(count > 0.0 && pupils > 0.0 && count + pupils < children);
    go_on(&mut city);
    assert_eq!(city.high_schooling().unwrap().enrolled, 0.0);

    city.do_place_service(ServiceKind::HighSchool, 58.0, 42.0)
        .ok()
        .unwrap();
    go_on(&mut city);
    let report = *city.high_schooling().unwrap();
    assert_eq!(report.pupils, teenagers(&city));
    assert_eq!(report.enrolled, report.pupils);
    let school = city.services.list().last().unwrap();
    assert_eq!(city.pupils_at(school), Some(report.enrolled));
    // Elementary schools teach only the younger ones.
    let enrolled = city.schooling().enrolled;
    assert_eq!(enrolled, city.households.pupils().values().sum::<f64>());

    // Far more than there are seats for.
    let sites = city.sites();
    let homes = sites.iter().map(|it| {
        let is_home = it.definition.zone == crate::zones::ZoneKind::Residential;
        if is_home { 100.0 } else { 0.0 }
    });
    let wants: Vec<_> = homes.collect();
    let kind = ServiceKind::HighSchool;
    let many = schooling(
        &Workers::default(),
        city.streets(),
        &city.services,
        kind,
        &Served::of(&Workers::default(), &city.streets(), &sites),
        &wants,
        SchoolAccess::new(1.0, city.areas()),
    );
    assert!(many.report.enrolled <= many.report.effective_seats);
    assert!(many.report.without_seat > 0.0);
    let left_out = many.access.iter().zip(&wants);
    assert!(
        left_out
            .clone()
            .any(|(&access, &want)| want > 0.0 && access == 0.0)
    );
    assert!(
        left_out
            .clone()
            .any(|(&access, &want)| want > 0.0 && access > 0.0)
    );
}

fn school_district_fixture() -> (City, usize, usize, usize) {
    let mut city = town();
    city.do_place_service(ServiceKind::HighSchool, 58.0, 42.0)
        .unwrap();
    go_on(&mut city);
    let elementary = city.services.of_kind(ServiceKind::ElementarySchool)[0].cell;
    let secondary = city.services.of_kind(ServiceKind::HighSchool)[0].cell;
    let runs = city.known_school_runs().unwrap();
    let home = runs
        .iter()
        .find_map(|&(home, school, _)| {
            (school == elementary && runs.iter().any(|it| it.0 == home && it.1 == secondary))
                .then_some(home)
        })
        .expect("the fixture has a home sending children to both schools");
    (city, home, elementary, secondary)
}

#[test]
fn school_district_reserves_both_school_kinds_and_restores_open_enrollment_on_removal() {
    let (mut city, home, elementary, secondary) = school_district_fixture();
    let boundary = city
        .draw_area(None, &[home, elementary, secondary])
        .unwrap();
    let mut save = serde_json::to_value(city.saved()).unwrap();
    // Exercise the public format-2 policy even against a build which does not yet know it.
    save["areas"][0]["localSchools"] = true.into();
    assert_eq!(
        City::load(&serde_json::to_vec(&save).unwrap()).err(),
        Some(super::CityError::Damaged("school runs")),
        "a save cannot pair a restricted district with a cross-boundary school trip"
    );
    save.as_object_mut().unwrap().remove("schoolRuns");
    let mut city = City::load(&serde_json::to_vec(&save).unwrap()).unwrap();
    go_on(&mut city);
    let school_runs = city.known_school_runs().unwrap();
    assert!(
        school_runs
            .iter()
            .any(|&(source, school, _)| source == home && school == elementary)
    );
    assert!(
        school_runs
            .iter()
            .any(|&(source, school, _)| source == home && school == secondary)
    );
    assert!(
        school_runs.iter().all(
            |&(source, school, _)| source == home || ![elementary, secondary].contains(&school)
        ),
        "a child outside the district used the reserved schools"
    );
    assert!(city.schooling().enrolled < city.schooling().pupils);
    let secondary_report = city.high_schooling().unwrap();
    assert!(secondary_report.enrolled < secondary_report.pupils);
    for school in [elementary, secondary] {
        let work = city.work_at(school).unwrap();
        let trips = school_runs
            .iter()
            .filter(|it| it.1 == school)
            .map(|it| it.2)
            .sum::<f64>();
        assert!(trips > 0.0 && trips <= work.possible);
        assert!((trips - work.done).abs() < 1e-9);
    }

    let mut restored = City::load(&city.save_file().unwrap()).unwrap();
    assert_eq!(restored.known_school_runs(), city.known_school_runs());
    go_on(&mut city);
    go_on(&mut restored);
    assert!(restored.save_file().unwrap() == city.save_file().unwrap());

    city.remove_area(boundary).unwrap();
    assert!(city.known_school_runs().is_none());
    go_on(&mut city);
    assert!(
        city.known_school_runs()
            .unwrap()
            .iter()
            .any(|&(source, school, _)| source != home && school == secondary)
    );
}

#[test]
fn school_district_without_its_own_school_does_not_borrow_an_outside_seat() {
    let (mut city, home, _, secondary) = school_district_fixture();
    city.draw_area(None, &[home]).unwrap();
    let mut save = serde_json::to_value(city.saved()).unwrap();
    save["areas"][0]["localSchools"] = true.into();
    save.as_object_mut().unwrap().remove("schoolRuns");
    let mut city = City::load(&serde_json::to_vec(&save).unwrap()).unwrap();
    go_on(&mut city);
    assert!(
        city.known_school_runs()
            .unwrap()
            .iter()
            .all(|&(source, _, _)| source != home)
    );
    let sites = city.sites();
    let places = Served::of(&Workers::default(), &city.streets(), &sites);
    assert_eq!(
        city.high_schools(&places).access
            [city.sites().iter().position(|it| it.cell == home).unwrap()],
        0.0
    );
    let outside_school = city.work_at(secondary).unwrap();
    assert!(outside_school.done > 0.0 && outside_school.done < outside_school.possible);
}

#[test]
fn pupil_preparation_credits_actual_high_school_capacity() {
    let mut city = town();
    city.do_place_service(ServiceKind::HighSchool, 58.0, 42.0)
        .unwrap();
    go_on(&mut city);

    let sites = city.sites();
    let places = Served::of(&city.cores, &city.streets(), &sites);
    let enrollment = city.high_schools(&places);
    assert!(enrollment.report.enrolled > 0.0);

    let mut control = city.clone();
    city.offer_school_preparation(true);
    let mut normal = city.clone();
    let tick = city.tick + 50;
    let attendance = city.school_attendance().present();
    city.run_life_cycle(tick, 0.5);
    control.run_life_cycle(tick, 0.5);

    let preparation = |city: &City| {
        city.named_people()
            .filter_map(|(_, person)| person.preparation)
            .map(|it| f64::from(it.earned) / 1000.0)
            .sum::<f64>()
    };
    let credited = preparation(&city);
    assert!(credited > 0.0);
    assert!(credited <= enrollment.report.enrolled * attendance + 1e-9);
    assert_eq!(preparation(&control), 0.0);

    // The direct lifecycle call above isolates exactly the seat allocation
    // under test. A save must instead come from a fully stepped city: travel
    // and all other clocked owners must have advanced along with its people.
    for _ in 0..50 {
        normal.step().unwrap();
    }
    let observed = preparation(&normal);
    assert!(observed > 0.0);
    let bytes = normal.save_file().unwrap();
    let mut restored = City::load(&bytes).unwrap();
    assert_eq!(preparation(&restored), observed);
    for _ in 0..50 {
        normal.step().unwrap();
        restored.step().unwrap();
    }
    assert_eq!(normal.save_file(), restored.save_file());
}

#[test]
fn pupil_preparation_missing_school_has_zero_credit_and_invalid_samples_refused() {
    let mut city = town();
    city.offer_school_preparation(true);
    for _ in 0..50 {
        city.step().unwrap();
    }
    let samples: Vec<_> = city
        .named_people()
        .filter_map(|(_, person)| person.preparation)
        .collect();
    assert!(!samples.is_empty());
    assert!(samples.iter().all(|it| it.months == 1 && it.earned == 0));

    let bytes = city.save_file().unwrap();
    let mut saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let household = saved["residents"]["households"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|it| {
            it["preparation"]
                .as_array()
                .is_some_and(|it| !it.is_empty())
        })
        .unwrap();
    household["preparation"][0]["earned"] = 1001.into();
    assert_eq!(
        City::load(&serde_json::to_vec(&saved).unwrap()).err(),
        Some(super::CityError::Damaged("school preparation"))
    );
}
