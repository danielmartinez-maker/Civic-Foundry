//! Tests of how far services go around in a whole city, and of the size of their fleets.

use super::City;
use crate::coverage::{access, schooling};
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
            city.streets(),
            &city.services,
            &sites,
            &needs,
            &busy,
            &schools,
        )
    };
    let (once, many) = (served(1.0).0, served(50.0).0);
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
    let many = schooling(city.streets(), &city.services, kind, &sites, &wants, 1.0);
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
