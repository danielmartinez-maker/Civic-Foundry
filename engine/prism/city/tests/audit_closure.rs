use prism_city::{
    city::City,
    junctions::Junctions,
    obstructions::Effect,
    traffic::{Purpose, Surroundings, Traffic, Trip},
};
use std::collections::HashSet;
fn run(block: bool) -> (usize, f64) {
    let c = City::starter().map_err(|e| e.0).unwrap();
    let n = c.network();
    let cell = |x: usize| 36 * 120 + x;
    let route: Vec<_> = (44..47)
        .map(|x| n.way_through([cell(x), cell(x + 1)]).unwrap())
        .collect();
    let mut t = Traffic::load(c.traffic().saved(n), n).unwrap();
    let mut j = Junctions::default();
    t.submit(
        n,
        Trip {
            id: "trip:1".into(),
            origin: "a".into(),
            destination: "b".into(),
            weight: 1.,
            purpose: Purpose::Commute,
        },
        &route,
        0,
    )
    .unwrap();
    let mut fx = vec![
        Effect {
            open_share: 1.,
            delay: 0.,
            has_no_lanes: false
        };
        n.carriageways().len()
    ];
    if block {
        fx[route[2]] = Effect {
            open_share: 0.,
            delay: 20.,
            has_no_lanes: true,
        };
    }
    assert_ne!(route[0], route[2]);
    for k in 1..=19 {
        t.step(
            n,
            &mut j,
            k,
            &Surroundings {
                cores: &prism_city::ecs::Workers::default(),
                effects: &fx,
                loads: &[],
                tolls: &[],
                crossings: &HashSet::new(),
            },
        );
    }
    let s = t.saved(n);
    (s.vehicles.len(), s.completed_trips)
}
#[test]
fn private_car_should_not_enter_a_closed_street() {
    let open = run(false);
    let closed = run(true);
    println!("open {open:?}; closed {closed:?}");
    assert_eq!(open, (0, 1.));
    assert_eq!(
        closed.1, 0.,
        "last street closed before the car ever entered it"
    );
}

#[test]
fn blocked_controlled_turn_waits_before_and_after_joining_queue_and_resumes() {
    use prism_domain::compat::city_save::SavedVehicleStatus;
    let city = City::starter().map_err(|e| e.0).unwrap();
    let network = city.network();
    let route = (0..network.junctions().len())
        .filter(|&j| network.leaving(j).len() >= 3)
        .find_map(|j| {
            let inbound = *network.arriving(j).first()?;
            let outbound = network.turns_after(inbound).first()?.to;
            Some([inbound, outbound])
        })
        .unwrap();
    let open = Effect {
        open_share: 1.,
        delay: 0.,
        has_no_lanes: false,
    };
    let crossings = HashSet::new();
    for (late, lanes_only) in [(false, false), (true, false), (true, true)] {
        let mut t = Traffic::load(city.traffic().saved(network), network).unwrap();
        let mut j = Junctions::default();
        t.submit(
            network,
            Trip {
                id: "trip:1".into(),
                origin: "a".into(),
                destination: "b".into(),
                weight: 1.,
                purpose: Purpose::Commute,
            },
            &route,
            0,
        )
        .unwrap();
        let mut effects = vec![open; network.carriageways().len()];
        let step = |t: &mut Traffic, j: &mut Junctions, tick, effects: &[Effect]| {
            t.step(
                network,
                j,
                tick,
                &Surroundings {
                    cores: &prism_city::ecs::Workers::default(),
                    effects,
                    loads: &[],
                    tolls: &[],
                    crossings: &crossings,
                },
            );
        };
        let mut tick = 1;
        if late {
            while tick < 50 && t.saved(network).vehicles[0].status != SavedVehicleStatus::Queued {
                step(&mut t, &mut j, tick, &effects);
                tick += 1;
            }
            assert_eq!(
                t.saved(network).vehicles[0].status,
                SavedVehicleStatus::Queued
            );
        }
        effects[route[1]] = Effect {
            open_share: if lanes_only { 0.5 } else { 0. },
            delay: 20.,
            has_no_lanes: true,
        };
        while tick <= 100 {
            step(&mut t, &mut j, tick, &effects);
            assert_eq!(t.saved(network).vehicles[0].current_edge_index, 0);
            tick += 1;
        }
        assert_eq!(t.finished(), [0, 0]);
        assert!(t.saved(network).vehicles[0].accumulated_delay_ticks > 0);
        let mut copy = Traffic::load(t.saved(network), network).unwrap();
        let mut controls = Junctions::load(j.saved(network), network).unwrap();
        effects[route[1]] = open;
        for tick in 101..300 {
            step(&mut t, &mut j, tick, &effects);
            step(&mut copy, &mut controls, tick, &effects);
        }
        assert_eq!(t.finished(), [1, 0]);
        assert_eq!(t.saved(network), copy.saved(network));
        assert_eq!(j.saved(network), controls.saved(network));
    }
}
