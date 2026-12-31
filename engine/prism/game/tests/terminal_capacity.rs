//! A terminal sample belongs to its own stop and never edits the city.
use prism_city::city::City;
use prism_game::inspect::controls::stop_journey;

#[test]
fn capacity_inspection_is_available_on_real_stops_without_editing_the_city() {
    let city = City::market_street_1954().map_err(|err| err.0).unwrap();
    let before = city.save_file().unwrap();
    let stop = city.transit().stops().first_key_value().unwrap().1;
    let controls = stop_journey(&city, stop.cell);
    assert!(controls.contains("Check boarding capacity"), "{controls}");
    assert!(
        controls.contains("Check intermodal transfers"),
        "{controls}"
    );
    assert!(!stop_journey(&city, usize::MAX).contains("Check boarding capacity"));
    assert_eq!(city.save_file().unwrap(), before);
}

#[test]
fn a_departed_vehicle_is_not_reported_as_parked_at_its_previous_stop() {
    use prism_city::transit::Duty;
    use prism_game::inspect::transit::{stop, terminal_capacity};
    let mut city = City::market_street_1954().map_err(|err| err.0).unwrap();
    let line = *city.transit().lines().first_key_value().unwrap().0;
    let now = city.tick;
    assert_eq!(city.transit_mut().set_enabled(line, true, now), Some(true));
    for _ in 0..150 {
        city.step().unwrap();
        let transit = city.transit();
        let Some(moving) = transit
            .vehicles()
            .values()
            .find(|v| matches!(v.duty, Duty::Driving { .. }))
        else {
            continue;
        };
        let number = transit.lines()[&moving.line].stops[moving.stop];
        let physically_here = transit
            .vehicles()
            .values()
            .filter(|v| {
                matches!(v.duty, Duty::Stopped { .. })
                    && transit.lines()[&v.line].stops[v.stop] == number
            })
            .count();
        let before = city.save_file().unwrap();
        let report = stop(&city, number, transit.stops()[&number]);
        assert!(
            report
                .lines
                .contains(&format!("Vehicles at stop: {physically_here}"))
        );
        let sample = terminal_capacity(&city, number);
        assert!(!sample.is_empty());
        assert_eq!(city.save_file().unwrap(), before);
        let again = City::load(&before).unwrap();
        assert_eq!(terminal_capacity(&again, number), sample);
        return;
    }
    panic!("the charter line did not dispatch a moving vehicle");
}
