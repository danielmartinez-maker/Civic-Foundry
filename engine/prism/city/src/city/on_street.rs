//! Where vehicles are on the map.

use std::borrow::Cow;

use prism_domain::compat::city_save::{SavedDuty, SavedResponderKind};
use prism_domain::transit::TransitMode;

use super::City;
use crate::economy::orders::save_partner;
use crate::economy::trucks::{Truck, truck_id};
use crate::responders::Responder;
use crate::traffic::CarView;
use crate::transit::Duty;
use crate::transit::saves::{line_id, vehicle_id};

/// What a vehicle is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Fleet {
    Private,
    Service(SavedResponderKind, SavedDuty),
    Transit {
        mode: TransitMode,
        line: String,
    },
    Freight {
        /// How much of a street it takes.
        weight: f64,
        /// The name of the firm or gateway that sent it.
        sender: String,
    },
}

/// The end of the street that a vehicle drives along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ahead {
    /// The cell of the junction.
    pub cell: usize,
    /// How long until it enters the cell.
    pub ticks: f64,
}

/// A vehicle on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct OnStreet<'a> {
    pub name: Cow<'a, str>,
    pub fleet: Fleet,
    /// In cells from the corner of the map.
    pub x: f64,
    pub y: f64,
    /// Which way it faces, by the difference in cells.
    pub heading: (f64, f64),
    /// Whether it waits to enter a junction.
    pub is_queued: bool,
    /// `None` if it stands, or waits there already.
    pub ahead: Option<Ahead>,
}

/// Where a vehicle without a street faces.
const EAST: (f64, f64) = (1.0, 0.0);

impl City {
    /// All that move or work on the streets now.
    pub fn on_street(&self) -> Vec<OnStreet<'_>> {
        let mut all = self.cars();
        all.extend(self.service_vehicles());
        all.extend(self.transit_vehicles());
        all.extend(self.freight());
        all
    }

    fn cars<'a>(&'a self) -> Vec<OnStreet<'a>> {
        let car = |car: CarView<'a>| {
            let share = if car.is_queued {
                1.0
            } else {
                self.share(car.way, car.progress)
            };
            let (x, y) = self.along(car.way, share);
            OnStreet {
                name: car.id.into(),
                fleet: Fleet::Private,
                x,
                y,
                heading: self.facing(car.way),
                is_queued: car.is_queued,
                ahead: self.ahead(car.way, car.progress).filter(|_| !car.is_queued),
            }
        };
        self.traffic.cars(&self.network).map(car).collect()
    }

    /// Those that drive or work at a scene.
    fn service_vehicles<'a>(&'a self) -> Vec<OnStreet<'a>> {
        let responders = self.field_services.responders().list().iter();
        let view = |responder: &'a Responder| {
            let way = responder.street();
            let way = way.and_then(|cells| self.network.way_through(cells));
            let driven = way.filter(|_| responder.is_driving());
            let (x, y) = match driven {
                Some(way) => self.along(way, self.share(way, responder.progress())),
                None => self.place(responder.place()?)?,
            };
            Some(OnStreet {
                name: (&*responder.name).into(),
                fleet: Fleet::Service(responder.kind()?, responder.duty),
                x,
                y,
                heading: way.map_or(EAST, |way| self.facing(way)),
                is_queued: false,
                ahead: driven.and_then(|way| self.ahead(way, responder.progress())),
            })
        };
        let active = responders.filter(|it| it.is_out());
        active.filter_map(view).collect()
    }

    /// Without the metro, which is under the ground.
    fn transit_vehicles(&self) -> Vec<OnStreet<'_>> {
        let mut all = Vec::new();
        for (&number, vehicle) in self.transit.vehicles() {
            let line = &self.transit.lines()[&vehicle.line];
            if line.mode == TransitMode::Metro {
                continue;
            }
            let cell = |at: usize| Some(self.transit.stops()[line.stops.get(at)?].cell);
            let Some(here) = cell(vehicle.stop) else {
                continue;
            };
            let point = |cell: usize| {
                let width = self.world.terrain().grid.width;
                ((cell % width) as f64, (cell / width) as f64)
            };
            let driven = match vehicle.duty {
                Duty::Driving { progress, .. } => {
                    let way = vehicle.way(&self.network);
                    way.map(|way| (way, progress as f64))
                }
                Duty::Stopped { .. } | Duty::Tunnel(_) => None,
            };
            let (x, y) = driven.map_or_else(
                || point(here),
                |(way, progress)| self.along(way, self.share(way, progress)),
            );
            let toward_next = || {
                let (next, here) = (point(vehicle.next_stop().and_then(cell)?), point(here));
                Some((next.0 - here.0, next.1 - here.1))
            };
            let heading = match driven {
                Some((way, _)) => self.facing(way),
                None => toward_next().unwrap_or(EAST),
            };
            all.push(OnStreet {
                name: vehicle_id(number).into(),
                fleet: Fleet::Transit {
                    mode: line.mode,
                    line: line_id(vehicle.line),
                },
                x,
                y,
                heading,
                is_queued: false,
                ahead: driven.and_then(|(way, progress)| self.ahead(way, progress)),
            });
        }
        all
    }

    fn freight(&self) -> Vec<OnStreet<'_>> {
        let view = |truck: &Truck| {
            let way = truck.way(&self.network)?;
            let progress = truck.progress as f64;
            let (x, y) = self.along(way, self.share(way, progress));
            let name = truck_id(truck.number);
            Some(OnStreet {
                is_queued: self.junctions.holds(&name),
                name: name.into(),
                fleet: Fleet::Freight {
                    weight: truck.shipment.weight,
                    sender: save_partner(truck.shipment.from).1,
                },
                x,
                y,
                heading: self.facing(way),
                ahead: self.ahead(way, progress),
            })
        };
        self.economy.trucks().filter_map(view).collect()
    }

    /// The share of a street that lies behind after some ticks.
    fn share(&self, way: usize, progress: f64) -> f64 {
        (progress / f64::max(1.0, self.traffic.streets()[way].ticks)).clamp(0.0, 1.0)
    }

    fn along(&self, way: usize, share: f64) -> (f64, f64) {
        let [from, to] = self.ends(way);
        (
            from.0 + (to.0 - from.0) * share,
            from.1 + (to.1 - from.1) * share,
        )
    }

    fn facing(&self, way: usize) -> (f64, f64) {
        let [from, to] = self.ends(way);
        (to.0 - from.0, to.1 - from.1)
    }

    fn ends(&self, way: usize) -> [(f64, f64); 2] {
        let street = self.network.carriageways()[way];
        [street.from, street.to].map(|junction| {
            let (x, y) = self.network.position(junction);
            (x as f64, y as f64)
        })
    }

    fn place(&self, cell: usize) -> Option<(f64, f64)> {
        let (x, y) = self.network.position(self.network.junction_at(cell)?);
        Some((x as f64, y as f64))
    }

    fn ahead(&self, way: usize, progress: f64) -> Option<Ahead> {
        let ticks = self.traffic.streets()[way].ticks;
        let [_, cell] = self.network.ends_of(way);
        // The next cell begins halfway along the street.
        (progress < ticks).then(|| Ahead {
            cell,
            ticks: f64::max(0.0, ticks / 2.0 - progress),
        })
    }
}
