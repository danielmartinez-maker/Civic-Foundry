#![allow(
    clippy::unwrap_used,
    reason = "a test stops where something is missing"
)]

use prism_city::city::City;
use prism_domain::buildings::LotBuildingStatus;
use prism_game::panels::commissioning::html;
use serde_json::Value;

fn fixture(name: &str) -> City {
    let row = include_str!("saves/towns.jsonl")
        .lines()
        .map(|it| serde_json::from_str::<Value>(it).unwrap())
        .find(|it| it["name"] == name)
        .unwrap();
    City::load(&serde_json::to_vec(&row["save"]).unwrap()).unwrap()
}

#[test]
fn current_site_snapshot_orders_ties_pages_and_excludes_completed_capacity() {
    let city = fixture("builders 2");
    let before = city.save_file().unwrap();
    let lots = city.buildings().on_lots();
    let mut sites: Vec<_> = lots
        .iter()
        .filter(|(_, b)| b.status == LotBuildingStatus::Construction)
        .collect();
    sites.sort_by_key(|(cell, b)| (b.completion_tick, **cell));
    assert_eq!(sites.len(), 12);
    assert!(lots.len() > sites.len());
    let homes: u64 = sites
        .iter()
        .map(|(_, b)| u64::from(b.definition.resident_capacity))
        .sum();
    let jobs: u64 = sites
        .iter()
        .map(|(_, b)| u64::from(b.definition.job_capacity))
        .sum();
    let first = html(&city, 0);
    let last = html(&city, 1);
    assert!(first.contains(&format!("{homes} resident places and {jobs} jobs")));
    assert_eq!(first.matches("<details").count(), 8);
    assert_eq!(last.matches("<details").count(), 4);
    assert!(first.contains("Page 1 of 2") && last.contains("Page 2 of 2"));
    for (page, part) in [&first, &last].into_iter().zip(sites.chunks(8)) {
        let mut remainder = page.as_str();
        for (cell, _) in part {
            let key = format!("data-site-cell=\"{cell}\"");
            remainder = remainder.split_once(&key).unwrap().1;
        }
    }
    assert_eq!(html(&city, usize::MAX), last);
    assert_eq!(city.save_file().unwrap(), before);
    assert_eq!(html(&City::load(&before).unwrap(), 0), first);
}

#[test]
fn opening_removes_the_site_at_the_actual_physical_milestone() {
    let mut city = fixture("builders 2");
    let cell = 8 * city.world.terrain().grid.width + 3;
    let label = format!("data-site-cell=\"{cell}\"");
    assert!(html(&city, 0).contains(&label));
    assert_eq!(city.buildings().on_lots()[&cell].completion_tick, 80);
    while city.tick < 79 {
        city.step().unwrap();
    }
    assert!(html(&city, 0).contains(&label));
    assert!(html(&city, 0).contains("1 tick until opening"));
    city.step().unwrap();
    assert_eq!(
        city.buildings().on_lots()[&cell].status,
        LotBuildingStatus::Occupied
    );
    assert!(!html(&city, 0).contains(&label));
}

#[test]
fn no_project_never_offers_an_action_and_due_sites_do_not_wrap() {
    let city = City::starter().ok().unwrap();
    let empty = html(&city, usize::MAX);
    assert!(empty.contains("No lots are under construction"));
    assert!(!empty.contains("<button"));
    let city = fixture("businesses");
    let due = html(&city, 0);
    assert!(due.contains("Opening due"));
}

#[test]
fn a_financed_site_shows_the_separate_ledger_date_not_an_earlier_opening() {
    let city = fixture("builders 1");
    let html = html(&city, 0);
    let details = html
        .split_once("data-site-cell=\"20\"")
        .unwrap()
        .1
        .split_once("</details>")
        .unwrap()
        .0;
    assert!(
        details.contains("Physical opening: tick 115")
            && details.contains("Financing milestone: tick 50")
    );
    assert!(
        details.contains("Crews: 6")
            && details.contains("Heavy works")
            && details.contains("Pension fund")
    );
    assert!(html.contains("No linked construction loan on record."));
}
