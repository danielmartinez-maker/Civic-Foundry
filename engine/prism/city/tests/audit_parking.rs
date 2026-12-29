use prism_city::{
    parking::{Ended, Parking},
    roads::RoadKind,
};
use prism_domain::parking::{CurbRule, SavedFacility, SavedParking};
use prism_world::drainage::Grid;
#[test]
fn quoted_price_matches_next_reservable_place() {
    let at = "building:lot:0,0";
    let facility = |kind: &str, price| SavedFacility {
        id: format!("inv:{kind}:{at}"),
        destination_id: at.into(),
        capacity: 1,
        occupied: 0,
        legal: true,
        price_per_trip: price,
        base_search_ticks: 1.,
        curb_regulation: CurbRule::None,
    };
    let initial = SavedParking {
        facilities: vec![facility("curb", 0.), facility("garage", 4.)],
        ..Default::default()
    };
    let mut p = Parking::load(
        initial,
        &Grid {
            width: 1,
            height: 1,
        },
        &[Some(RoadKind::Local)],
    )
    .unwrap();
    assert!(p.reserve(0, 1, "first", 1));
    let q = p.supply(0, 1).unwrap();
    assert_eq!(q.available, 1);
    assert!(p.reserve(0, 1, "second", 1));
    let saved = p.saved(1);
    let res = saved
        .reservations
        .iter()
        .find(|x| x.vehicle_id == "trip:second")
        .unwrap();
    let real = saved
        .facilities
        .iter()
        .find(|f| f.id == res.facility_id)
        .unwrap();
    println!(
        "quote: {q:?}; reservation: {}; price: {}",
        res.facility_id, real.price_per_trip
    );
    assert_eq!(q.price, real.price_per_trip);
    p.advance(
        1,
        [Ended {
            trip: "first",
            dwell_ticks: None,
        }]
        .into_iter(),
        std::collections::HashSet::new,
    );
    let free = p.supply(0, 1).unwrap();
    assert_eq!(free.available, 1);
    assert_eq!(free.price, 0.);
}
