use prism_city::city::City;
use prism_game::panels::finance;
use serde_json::Value;

fn fixture() -> City {
    let row = include_str!("saves/towns.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|row| row["name"] == "builders 1")
        .unwrap();
    City::load(&serde_json::to_vec(&row["save"]).unwrap()).unwrap()
}

#[test]
fn current_book_exposes_fragmented_capacity_and_the_exact_next_releases() {
    let city = fixture();
    let calendar = city.property().construction.crew_calendar(city.tick as i64);
    assert_eq!(calendar.free_crews(), 5);
    assert_eq!(calendar.largest_available(), 2);
    let fit = |crews| calendar.first_fit(crews).map(|it| (it.contractor, it.tick));
    assert_eq!(fit(2), Some(("contractor:metro_construction", 0)));
    assert_eq!(fit(3), Some(("contractor:corner_builders", 11)));
    assert_eq!(fit(4), Some(("contractor:corner_builders", 11)));
    assert_eq!(fit(5), Some(("contractor:metro_construction", 13)));
    assert_eq!(fit(6), Some(("contractor:metro_construction", 13)));
    assert_eq!(fit(7), Some(("contractor:heavy_works", 50)));
    assert_eq!(fit(8), Some(("contractor:heavy_works", 50)));
    assert_eq!((fit(0), fit(9)), (None, None));
}

#[test]
fn release_is_inclusive_but_does_not_open_the_financed_building() {
    let city = fixture();
    let loan_book = &city.property().construction;
    let cell = 20;
    assert_eq!(city.buildings().on_lots()[&cell].completion_tick, 115);
    let day_before = loan_book.crew_calendar(49);
    let on_day = loan_book.crew_calendar(50);
    assert_eq!(day_before.first_fit(8).unwrap().tick, 50);
    assert_eq!(day_before.largest_available(), 6);
    assert_eq!(on_day.largest_available(), 8);
    assert_eq!(on_day.free_crews(), 18);
    assert_eq!(on_day.first_fit(8).unwrap().tick, 50);
    assert!(on_day.contractors.iter().all(|row| row.releases.is_empty()));
}

#[test]
fn housing_forecast_is_recreated_from_the_same_book_after_save_and_reload() {
    let city = fixture();
    let before = city.save_file().unwrap();
    let first = finance::crew_dispatch_html(&city);
    assert!(first.contains("5 free crews citywide; 2 at the largest available contractor"));
    assert!(first.contains("Tick 11 · Corner builders"));
    assert!(first.contains("Tick 50 · Heavy works"));
    assert!(first.contains("split across contractors"));
    assert!(!first.contains("Tick 115"));
    assert_eq!(city.save_file().unwrap(), before);
    assert_eq!(
        finance::crew_dispatch_html(&City::load(&before).unwrap()),
        first
    );
}

#[test]
fn cancelling_a_project_releases_only_its_crews_through_the_real_ledger_path() {
    let mut city = fixture();
    let cell = 20;
    let award = "development:crowd:0:lot:0,2";
    assert!(city.property().construction.project(award).is_some());
    let before = city.property().construction.saved();
    city.clear(cell).unwrap();
    let book = &city.property().construction;
    assert!(book.project(award).is_none());
    assert_eq!(book.saved().cancelled, before.cancelled + 1);
    let calendar = book.crew_calendar(city.tick as i64);
    assert_eq!(calendar.free_crews(), 11);
    assert_eq!(calendar.largest_available(), 8);
    assert_eq!(calendar.first_fit(8).unwrap().tick, 0);
    assert_eq!(
        calendar.first_fit(8).unwrap().contractor,
        "contractor:heavy_works"
    );
    assert_eq!(
        calendar
            .contractors
            .iter()
            .flat_map(|it| &it.releases)
            .map(|it| (it.tick, it.crews))
            .collect::<Vec<_>>(),
        [(13, 4), (11, 3)]
    );
    let reloaded = City::load(&city.save_file().unwrap()).unwrap();
    assert_eq!(reloaded.property().construction.crew_calendar(0), calendar);
}
