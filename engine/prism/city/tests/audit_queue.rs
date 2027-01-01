#![allow(
    clippy::unwrap_used,
    reason = "a test stops where something is missing"
)]

use prism_city::{
    city::City,
    economy::names::{LineNumber, StopNumber},
    transit::{Cohort, Leg},
};
use prism_domain::transit::{
    Direction::{self, Forward},
    StopKind, TransitMode,
};
fn base() -> (City, LineNumber, StopNumber, StopNumber) {
    let mut c = City::starter().map_err(|e| e.0).unwrap();
    for x in [50, 54] {
        c.place_stop(StopKind::SurfaceStop, x as f64, 35.).unwrap();
    }
    let stops: Vec<_> = c.transit().stops().keys().copied().collect();
    let (a, b) = (stops[0], stops[1]);
    let l = c
        .transit_mut()
        .create_line(TransitMode::Bus, "repro")
        .unwrap();
    c.set_line_stops(l, &[a, b]).unwrap();
    c.transit_mut().set_fleet_limit(l, 1.);
    c.transit_mut().set_headway(l, 20.);
    c.transit_mut().set_enabled(l, true, 0);
    assert!(c.transit_mut().queue(Cohort {
        name: "audit-rider".into(),
        trip: "audit-trip".into(),
        weight: 1.,
        leg: Leg {
            line: l,
            direction: Forward,
            boarding: a,
            alighting: b
        },
        transfers: vec![],
        destination: 36 * 120 + 54,
        waiting_since: 0,
        paid: None
    }));
    (c, l, a, b)
}
fn observe(swap: bool) -> (f64, f64, u64) {
    let (mut c, l, a, b) = base();
    if swap {
        c.set_line_stops(l, &[b, a]).unwrap();
        let q = &c.transit().queues().list()[0];
        assert_eq!(q.platform.direction, Direction::Reverse);
        assert_eq!(q.cohorts[0].weight, 1.);
        assert_eq!(q.cohorts[0].waiting_since, 0);
        let saved = c.saved_transit();
        c = City::load(&c.save_file().unwrap()).unwrap();
        assert_eq!(c.saved_transit(), saved);
    }
    for t in 1..=500 {
        c.step_transit(t);
    }
    let line = &c.transit().lines()[&l];
    let waiting = c
        .transit()
        .queues()
        .list()
        .iter()
        .flat_map(|q| &q.cohorts)
        .map(|cohort| cohort.weight)
        .sum();
    (
        line.ledger.completed_passenger_weight,
        waiting,
        line.ledger.dispatched_runs,
    )
}
#[test]
fn compare() {
    let original = observe(false);
    let reversed = observe(true);
    println!("original={original:?}; reversed={reversed:?}");
    assert_eq!(original.0, 1.);
    assert_eq!(original.1, 0.);
    assert!(reversed.2 > 0);
    assert_eq!(reversed.1, 0.);
    assert_eq!(
        reversed.0, original.0,
        "same stops in the opposite order should still deliver the passenger"
    );
}

#[test]
fn route_edit_reorients_a_future_transfer_without_moving_the_current_queue() {
    let (mut city, first, a, b) = base();
    let second = city
        .transit_mut()
        .create_line(TransitMode::Bus, "return")
        .unwrap();
    city.set_line_stops(second, &[a, b]).unwrap();
    city.transit_mut().set_fleet_limit(second, 1.);
    city.transit_mut().set_headway(second, 20.);
    city.transit_mut().set_enabled(second, true, 0);
    assert!(city.transit_mut().queue(Cohort {
        name: "transfer-rider".into(),
        trip: "transfer-trip".into(),
        weight: 1.,
        leg: Leg {
            line: first,
            direction: Forward,
            boarding: a,
            alighting: b
        },
        transfers: vec![Leg {
            line: second,
            direction: Direction::Reverse,
            boarding: b,
            alighting: a
        }],
        destination: 36 * 120 + 50,
        waiting_since: 0,
        paid: None
    }));
    city.set_line_stops(second, &[b, a]).unwrap();
    let q = &city.transit().queues().list()[0];
    assert_eq!(q.platform.line, first);
    assert_eq!(q.platform.direction, Forward);
    assert_eq!(q.cohorts.iter().map(|rider| rider.weight).sum::<f64>(), 2.);
    let rider = q
        .cohorts
        .iter()
        .find(|rider| rider.name == "transfer-rider")
        .unwrap();
    assert_eq!(rider.transfers[0].direction, Forward);
    for tick in 1..=500 {
        city.step_transit(tick);
    }
    assert!(city.transit().queues().list().is_empty());
    assert_eq!(
        city.transit().lines()[&second]
            .ledger
            .completed_passenger_weight,
        1.
    );
}
