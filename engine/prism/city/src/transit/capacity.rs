//! Snapshot of how many waiting people could board through doors already open.
//! This never advances a vehicle, alights a rider, splits a cohort or moves cash.
use std::collections::BTreeMap;

use prism_domain::transit::Direction;

use super::{Duty, Transit, modes, passengers::weight};
use crate::economy::names::{LineNumber, StopNumber};

/// All counts are weighted people, as in the boarding ledger.
#[derive(Debug, Default, PartialEq)]
pub struct BoardingLane {
    pub waiting: f64,
    pub open_vehicles: usize,
    pub free_seats: f64,
    pub can_board: f64,
}

impl BoardingLane {
    /// Matching seats exist, but the other queues and this queue share a door budget.
    pub fn platform_limited(&self) -> f64 {
        (self.waiting.min(self.free_seats) - self.can_board).max(0.0)
    }

    pub fn seat_limited(&self) -> f64 {
        if self.open_vehicles == 0 {
            0.0
        } else {
            (self.waiting - self.free_seats).max(0.0)
        }
    }

    pub fn no_vehicle(&self) -> f64 {
        if self.open_vehicles == 0 {
            self.waiting
        } else {
            0.0
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct BoardingCapacity {
    pub limit: f64,
    pub lanes: BTreeMap<(LineNumber, Direction), BoardingLane>,
}

impl Transit {
    /// Sample one boarding round with queues and already-serviced doors held fixed.
    /// New arrivals and transfers are deliberately excluded. Dispatch visits vehicles
    /// in the same ID order, and gives each physical stop a single budget.
    pub fn boarding_capacity(&self, stop: StopNumber) -> Option<BoardingCapacity> {
        let limit = modes::stop(self.stops.get(&stop)?.kind).boardings;
        let mut remaining = limit;
        let mut lanes = BTreeMap::<_, BoardingLane>::new();
        for queue in self
            .queues
            .list()
            .iter()
            .filter(|q| q.platform.stop == stop)
        {
            lanes
                .entry((queue.platform.line, queue.platform.direction))
                .or_default()
                .waiting += weight(&queue.cohorts);
        }
        for v in self.vehicles.values() {
            if !matches!(
                v.duty,
                Duty::Stopped {
                    is_serviced: true,
                    ..
                }
            ) || self.lines.get(&v.line).and_then(|l| l.stops.get(v.stop)) != Some(&stop)
                || !self.runs(v.line)
            {
                continue;
            }
            let lane = lanes.entry((v.line, v.direction)).or_default();
            let seats = v.free_seats();
            let boarded = seats
                .min((lane.waiting - lane.can_board).max(0.0))
                .min(remaining);
            lane.open_vehicles += 1;
            lane.free_seats += seats;
            lane.can_board += boarded;
            remaining = (remaining - boarded).max(0.0);
        }
        Some(BoardingCapacity { limit, lanes })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::transit::{Cohort, Leg, Platform, Vehicle};
    use prism_domain::transit::TransitMode;

    fn run(line: LineNumber, direction: Direction, seats: u64) -> Vehicle {
        Vehicle {
            line,
            direction,
            stop: 1,
            duty: Duty::Stopped {
                is_serviced: true,
                wait: 4,
            },
            capacity: seats,
            onboard: vec![],
            delay: 0.0,
            in_service: 1,
            started_tick: 0,
            has_departed: true,
            unit: 1,
            slot_tick: 0,
            departed_tick: 0,
        }
    }

    #[test]
    fn integrated_fares_split_and_refund_the_actual_discount_before_expired_retry() {
        use Direction::Forward;
        let city = City::market_street_1954().map_err(|e| e.0).unwrap();
        let mut transit = city.transit().clone();
        let (&line, route) = transit.lines.first_key_value().unwrap();
        let stops = route.stops.clone();
        transit.queues.list.clear();
        transit.vehicles.clear();
        transit.lines.get_mut(&line).unwrap().ledger = Default::default();
        transit.set_fare(line, 6.0);
        transit.set_integrated_fares(true);
        let platform = Platform {
            line,
            direction: Forward,
            stop: stops[1],
        };
        transit.queues.add(Cohort {
            name: "test".into(),
            trip: "test".into(),
            weight: 10.0,
            leg: Leg {
                line,
                direction: Forward,
                boarding: stops[1],
                alighting: stops[2],
            },
            transfers: vec![],
            destination: 0,
            waiting_since: 10,
            paid: None,
            transfer_since: Some(10),
        });
        transit.lines.get_mut(&line).unwrap().is_enabled = true;
        transit.fleet.prepare(&mut transit.lines);
        let mut first = run(line, Forward, 4);
        first.unit = *transit
            .fleet
            .units()
            .keys()
            .next()
            .expect("a real equipped service unit");
        assert_eq!(transit.board(&mut first, platform, 10.0, 40), 4.0);
        assert_eq!(first.onboard[0].paid, Some(12.0));
        assert_eq!(transit.lines[&line].ledger.fare_revenue, 12.0);
        transit.fail(first, 41);
        assert_eq!(transit.lines[&line].ledger.fare_revenue, 0.0);
        assert_eq!(transit.lines[&line].ledger.boardings, 0.0);
        let queue = &transit.queues.list()[0];
        assert_eq!(weight(&queue.cohorts), 10.0);
        assert!(
            queue
                .cohorts
                .iter()
                .all(|c| c.paid.is_none() && c.transfer_since == Some(10))
        );
        let mut retry = run(line, Forward, 10);
        assert_eq!(transit.board(&mut retry, platform, 10.0, 41), 10.0);
        assert_eq!(transit.lines[&line].ledger.fare_revenue, 60.0);
        assert_eq!(
            retry.onboard.iter().map(|c| c.paid.unwrap()).sum::<f64>(),
            60.0
        );
        assert!(!super::super::transfer_is_current(Some(u64::MAX), 0));
        assert!(super::super::transfer_is_current(
            Some(u64::MAX - 30),
            u64::MAX
        ));
    }

    #[test]
    fn directional_sample_agrees_with_real_boarding_and_a_shared_stop_ceiling() {
        use Direction::{Forward, Reverse};
        let city = City::market_street_1954().map_err(|e| e.0).unwrap();
        let mut transit = city.transit().clone();
        let (&line, route) = transit.lines.first_key_value().unwrap();
        let stops = route.stops.clone();
        assert!(stops.len() >= 3);
        let stop = stops[1];
        let other = transit.create_line(TransitMode::Bus, "Connection").unwrap();
        transit.lines.get_mut(&other).unwrap().stops = stops.clone();
        transit.lines.get_mut(&line).unwrap().is_enabled = true;
        transit.queues.list.clear();
        transit.vehicles.clear();
        let cohort = |line, direction, name: &str, weight| Cohort {
            name: name.into(),
            trip: name.into(),
            weight,
            transfers: vec![],
            leg: Leg {
                line,
                direction,
                boarding: stop,
                alighting: if direction == Forward {
                    stops[2]
                } else {
                    stops[0]
                },
            },
            destination: 0,
            waiting_since: 0,
            paid: None,
            transfer_since: None,
        };
        for c in [
            cohort(line, Forward, "east", 120.5),
            cohort(line, Reverse, "west", 80.5),
            cohort(other, Forward, "connection", 9.25),
        ] {
            transit.queues.add(c);
        }
        let mut first = run(line, Forward, 55);
        first
            .onboard
            .push(cohort(line, Forward, "already aboard", 5.5));
        for (id, v) in [
            (1, first),
            (2, run(line, Reverse, 90)),
            (3, run(line, Forward, 50)),
        ] {
            transit.vehicles.insert(id.into(), v);
        }
        let mut closed = run(line, Forward, 800);
        closed.duty = Duty::Stopped {
            is_serviced: false,
            wait: 1,
        };
        let mut moving = run(line, Forward, 500);
        moving.duty = Duty::Driving {
            route: vec![0, 1],
            step: 0,
            progress: 0,
        };
        let mut elsewhere = run(line, Forward, 150);
        elsewhere.stop = 0;
        for (id, v) in [
            (4, closed),
            (5, moving),
            (6, elsewhere),
            (7, run(other, Forward, 200)),
        ] {
            transit.vehicles.insert(id.into(), v);
        }
        let before = transit.clone();
        let sample = transit.boarding_capacity(stop).unwrap();
        assert_eq!(transit, before);
        assert_eq!(sample.limit, 140.0);
        let east = &sample.lanes[&(line, Forward)];
        assert_eq!(
            (
                east.open_vehicles,
                east.can_board,
                east.platform_limited(),
                east.seat_limited()
            ),
            (2, 59.5, 40.0, 21.0)
        );
        assert_eq!(sample.lanes[&(line, Reverse)].can_board, 80.5);
        assert_eq!(sample.lanes[&(other, Forward)].no_vehicle(), 9.25);
        let mut room = sample.limit;
        let mut boarded = BTreeMap::new();
        for i in 1..=3 {
            let mut v = transit.vehicles.remove(&i.into()).unwrap();
            let platform = Platform {
                stop,
                line,
                direction: v.direction,
            };
            let took = transit.board(&mut v, platform, room, 0);
            *boarded.entry(v.direction).or_insert(0.0) += took;
            room -= took;
        }
        assert_eq!(room, 0.0);
        for (direction, actual) in boarded {
            assert_eq!(sample.lanes[&(line, direction)].can_board, actual);
        }
        for lane in sample.lanes.values() {
            assert_eq!(
                lane.waiting,
                lane.can_board + lane.platform_limited() + lane.seat_limited() + lane.no_vehicle()
            );
        }
        assert!(transit.boarding_capacity(99999.into()).is_none());
    }
}
