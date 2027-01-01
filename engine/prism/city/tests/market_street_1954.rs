//! Play the same authored start with and without a restored service.
#![allow(
    clippy::unwrap_used,
    reason = "a test stops where something is missing"
)]

use prism_city::city::City;
use prism_city::city::transit::LineService;
use prism_city::goals::CharterStatus;

fn start() -> City {
    City::market_street_1954().map_err(|e| e.0).unwrap()
}

#[test]
fn restoring_the_bus_carries_real_people_and_preserves_the_result_on_reload() {
    let mut city = start();
    assert_eq!(city.tick, 0);
    assert_eq!(city.market_street_status(), Some(CharterStatus::Open));
    assert!(
        city.save_file().unwrap() == start().save_file().unwrap(),
        "the opening state must be reproducible"
    );
    let line = *city.transit().lines().keys().next().unwrap();
    assert!(!city.transit().lines()[&line].is_enabled);
    assert_eq!(
        city.transit().lines()[&line]
            .ledger
            .completed_passenger_weight,
        0.0
    );
    city.set_line_service(
        line,
        LineService {
            headway: 20.,
            fare: 0.,
            fleet: 2.,
            is_enabled: true,
        },
    );
    for _ in 0..18 {
        city.step().unwrap();
    }
    let mut resumed = City::load(&city.save_file().unwrap()).unwrap();
    while city.tick < 200 && city.market_street_status() == Some(CharterStatus::Open) {
        city.step().unwrap();
        resumed.step().unwrap();
    }
    assert!(
        city.transit().lines()[&line]
            .ledger
            .completed_passenger_weight
            >= 4.0
    );
    assert_eq!(
        city.market_street_status(),
        Some(CharterStatus::Won(city.tick))
    );
    assert!(
        city.save_file().unwrap() == resumed.save_file().unwrap(),
        "reloading mid-trip changed the future save"
    );
    let won = city.market_street_status();
    city.set_line_service(
        line,
        LineService {
            headway: 20.,
            fare: 0.,
            fleet: 2.,
            is_enabled: false,
        },
    );
    city.step().unwrap();
    assert_eq!(
        City::load(&city.save_file().unwrap())
            .unwrap()
            .market_street_status(),
        won
    );
}

#[test]
fn a_suspended_line_misses_the_deadline_without_ending_the_city() {
    let mut city = start();
    for _ in 0..199 {
        city.step().unwrap();
    }
    assert_eq!(city.market_street_status(), Some(CharterStatus::Open));
    city.step().unwrap();
    assert_eq!(city.market_street_status(), Some(CharterStatus::Missed));
    let mut city = City::load(&city.save_file().unwrap()).unwrap();
    city.step().unwrap();
    assert_eq!(city.market_street_status(), Some(CharterStatus::Missed));
    assert_eq!(
        City::living()
            .map_err(|e| e.0)
            .unwrap()
            .market_street_status(),
        None
    );
}

#[test]
fn bad_completion_marks_are_refused_even_on_otherwise_valid_saves() {
    let city = start();
    for at in [0, 1, 50, 201] {
        let mut value = serde_json::to_value(city.saved()).unwrap();
        value["goals"] = serde_json::json!({"reached":[],"underWay":[],"marketStreetWonAt":at});
        assert!(City::load(&serde_json::to_vec(&value).unwrap()).is_err());
    }
    let normal = City::living().map_err(|e| e.0).unwrap();
    let mut value = serde_json::to_value(normal.saved()).unwrap();
    value["goals"] = serde_json::json!({"reached":[],"underWay":[],"marketStreetWonAt":50});
    assert!(City::load(&serde_json::to_vec(&value).unwrap()).is_err());
}

#[test]
fn a_two_stop_service_can_deliver_all_four_but_only_three_stops_win_at_the_last_hearing() {
    let mut city = start();
    let (&line, service) = city.transit().lines().first_key_value().unwrap();
    let stops = service.stops.clone();
    city.set_line_stops(line, &stops[..2]).unwrap();
    city.set_line_service(
        line,
        LineService {
            headway: 20.,
            fare: 0.,
            fleet: 2.,
            is_enabled: true,
        },
    );
    for _ in 0..199 {
        city.step().unwrap();
    }
    assert!(
        city.transit().lines()[&line]
            .ledger
            .completed_passenger_weight
            >= 4.0
    );
    assert_eq!(city.market_street_status(), Some(CharterStatus::Open));
    let mut saved = City::load(&city.save_file().unwrap()).unwrap();
    city.set_line_stops(line, &stops).unwrap();
    city.step().unwrap();
    assert_eq!(city.market_street_status(), Some(CharterStatus::Won(200)));
    saved.step().unwrap();
    assert_eq!(saved.market_street_status(), Some(CharterStatus::Missed));
    saved.set_line_stops(line, &stops).unwrap();
    for _ in 0..50 {
        saved.step().unwrap();
    }
    assert_eq!(
        saved.market_street_status(),
        Some(CharterStatus::Missed),
        "late restoration"
    );
}
