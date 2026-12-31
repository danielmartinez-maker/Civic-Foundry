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
