use prism_city::{
    city::City,
    economy::names::Number,
    transit::{Cohort, Leg},
};
use prism_domain::transit::{
    Direction::{self, Forward},
    StopKind, TransitMode,
};
fn base() -> (City, Number, Number, Number) {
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
