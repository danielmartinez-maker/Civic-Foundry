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

fn facility(kind: &str, capacity: u64, price: f64) -> SavedFacility {
    let at = "building:lot:0,0";
    SavedFacility {
        id: format!("inv:{kind}:{at}"),
        destination_id: at.into(),
        capacity,
        occupied: 0,
        legal: true,
        price_per_trip: price,
        base_search_ticks: 1.,
        curb_regulation: CurbRule::None,
    }
}

fn load(saved: SavedParking) -> Option<Parking> {
    let grid = Grid {
        width: 1,
        height: 1,
    };
    Parking::load(saved, &grid, &[Some(RoadKind::Local)]).ok()
}

#[test]
fn parking_consumes_one_space_per_car() {
    let mut p = load(SavedParking {
        facilities: vec![facility("curb", 3, 0.), facility("garage", 4, 4.)],
        ..Default::default()
    })
    .unwrap();
    assert_eq!(p.room(0, 1), Some(7));
    // Five cars of one trip fill the kerb, and two have to pay for the garage.
    assert!(p.reserve(0, 1, "vehicle:1", 5));
    assert_eq!(p.room(0, 1), Some(2));
    let taken = |p: &Parking| {
        let saved = p.saved(1).facilities.into_iter();
        saved.map(|it| it.occupied).collect::<Vec<_>>()
    };
    assert_eq!(taken(&p), [3, 2]);
    // Where three want to park but two can, nobody takes a place.
    assert!(!p.reserve(0, 1, "vehicle:2", 3));
    assert_eq!(p.room(0, 1), Some(2));

    let saved = p.saved(1);
    let mut again = load(saved.clone()).unwrap();
    assert_eq!(again.saved(1), saved);
    // While the trip is on the road, all its cars keep their places.
    again.advance(100, [].into_iter(), || ["vehicle:1"].into());
    assert_eq!(again.room(0, 1), Some(2));
    let ended = Ended {
        trip: "vehicle:1",
        dwell_ticks: Some(10),
    };
    again.advance(101, [ended].into_iter(), std::collections::HashSet::new);
    assert_eq!(again.room(0, 1), Some(2));
    again.advance(111, [].into_iter(), std::collections::HashSet::new);
    assert_eq!((again.room(0, 1), taken(&again)), (Some(7), vec![0, 0]));

    for spaces in [0, 4, u64::MAX] {
        let mut wrong = saved.clone();
        wrong.reservations[0].spaces = spaces;
        assert!(load(wrong).is_none(), "{spaces}");
    }
}
