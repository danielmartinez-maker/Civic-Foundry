//! Goods on the road, from `FreightVehicleSystem.ts`.

use prism_domain::economy::{Commodity, SavedShipment, SavedTruck, SavedTrucks, TruckStatus};
use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_world::drainage::Grid;

use crate::economy::names::{Number, Partner};
use crate::economy::orders::{SHIPMENT, load_partner, order_id, read_order, save_partner};
use crate::network::Network;
use crate::planner::{Mover, Planner, Start};

const TRUCK: &str = "freight-vehicle:";
/// A truck waits this long for a loading bay, then unloads on the street.
const LONGEST_WAIT: f64 = 24.0;

/// What a truck brings, and to whom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shipment {
    pub number: Number,
    pub order: Number,
    pub commodity: Commodity,
    pub quantity: f64,
    /// How much it adds to traffic.
    pub weight: f64,
    pub from: Partner,
    pub to: Partner,
    /// The first and last cell of its way, even if they are gone.
    pub ends: [usize; 2],
    pub created_tick: u64,
    pub cost: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Truck {
    pub number: Number,
    pub shipment: Shipment,
    /// Cells from start to end. Empty if there is no way to go.
    pub route: Vec<usize>,
    /// The step it is on.
    pub step: usize,
    pub progress: u64,
    pub departure_tick: u64,
    pub expected_tick: f64,
    pub delay: f64,
}

/// What a truck meets at its destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bay {
    None,
    Full,
    Free,
}

/// A truck that is gone, and how late it was if it arrived.
#[derive(Clone, Debug, PartialEq)]
pub struct Ending {
    pub shipment: Shipment,
    pub lateness: Option<f64>,
}

/// Saved trucks that share a name, have one that is still to be given, or are not on
/// a street.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTrucks;

#[derive(Clone, Debug, PartialEq)]
pub struct Trucks {
    /// In the order they left in. After loading, the order of names comes first.
    list: Vec<Truck>,
    next: u64,
    /// No more trucks than this can be on the road.
    capacity: u64,
}

impl Trucks {
    pub fn load(saved: SavedTrucks, grid: &Grid, network: &Network) -> Result<Self, InvalidTrucks> {
        let next = saved.next_vehicle_id;
        let trucks = saved.vehicles.iter();
        let list: Option<Vec<_>> = trucks
            .map(|truck| load_truck(truck, grid, network))
            .collect();
        let list = list.ok_or(InvalidTrucks)?;
        let mut numbers: Vec<_> = list.iter().map(|truck| truck.number).collect();
        numbers.sort_unstable();
        let is_valid = (1..=MAX_SAFE_INTEGER as u64).contains(&next)
            && numbers.is_sorted_by(|a, b| a < b)
            && numbers.iter().all(|number| number.0 < next);
        if !is_valid {
            return Err(InvalidTrucks);
        }
        Ok(Self {
            list,
            next,
            capacity: saved.dispatch_capacity,
        })
    }

    pub fn saved(&self, network: &Network) -> SavedTrucks {
        let by_name = self.by_name();
        let trucks = by_name.into_iter().map(|at| &self.list[at]);
        SavedTrucks {
            next_vehicle_id: self.next,
            dispatch_capacity: self.capacity,
            vehicles: trucks.map(|truck| save_truck(truck, network)).collect(),
        }
    }

    pub fn list(&self) -> &[Truck] {
        &self.list
    }

    /// In the order of names.
    pub fn named(&self) -> impl Iterator<Item = &Truck> {
        self.by_name().into_iter().map(|at| &self.list[at])
    }

    /// Positions in the order of names.
    fn by_name(&self) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.list.len()).collect();
        order.sort_by_key(|&at| self.list[at].number);
        order
    }

    pub fn can_send(&self) -> bool {
        (self.list.len() as u64) < self.capacity
    }

    pub fn send(&mut self, shipment: Shipment, route: Vec<usize>, route_cost: f64, tick: u64) {
        self.list.push(Truck {
            number: Number(self.next),
            shipment,
            route,
            step: 0,
            progress: 0,
            departure_tick: tick,
            expected_tick: tick as f64 + route_cost,
            delay: 0.0,
        });
        self.next += 1;
    }

    /// Lets trucks that lose time go another way if that is clearly better.
    pub(crate) fn divert(&mut self, planner: &Planner, network: &Network) {
        for truck in &mut self.list {
            let Some(way) = truck.way(network) else {
                continue;
            };
            let cells = truck.route[truck.step + 1..].windows(2);
            let ahead: Option<Vec<_>> = cells
                .map(|cells| network.way_through([cells[0], cells[1]]))
                .collect();
            let free = network.road_kind(way).free_flow_ticks();
            let start = Start::Along(way, f64::max(0.0, free - truck.progress as f64));
            let mover = Mover::truck(truck.shipment.weight);
            let ways = ahead.and_then(|ahead| planner.diversion(start, &ahead, mover));
            if let Some(ways) = ways {
                truck.route.truncate(truck.step + 2);
                let ends = ways.iter().map(|&way| network.ends_of(way)[1]);
                truck.route.extend(ends);
            }
        }
    }

    /// How much trucks add to the traffic on each carriageway.
    pub fn loads(&self, network: &Network) -> Vec<f64> {
        let mut loads = vec![0.0; network.carriageways().len()];
        for truck in &self.list {
            if let Some(way) = truck.way(network) {
                loads[way] += f64::max(0.0, truck.shipment.weight);
            }
        }
        loads
    }

    /// Moves trucks on by a tick. `costs` says how long each carriageway takes, and
    /// `arrive` is asked for a bay when a truck gets to a firm, by their numbers.
    pub fn step(
        &mut self,
        network: &Network,
        costs: &[f64],
        tick: u64,
        mut arrive: impl FnMut(Number, Number) -> Bay,
    ) -> Vec<Ending> {
        let mut endings = Vec::new();
        let mut is_gone = vec![false; self.list.len()];
        for at in self.by_name() {
            let truck = &mut self.list[at];
            let Some(lateness) = truck.drive(network, costs, tick, &mut arrive) else {
                continue;
            };
            is_gone[at] = true;
            endings.push(Ending {
                shipment: truck.shipment,
                lateness,
            });
        }
        self.keep(&is_gone);
        endings
    }

    /// Takes trucks off the road whose street ahead is gone.
    pub fn follow_roads(&mut self, network: &Network) -> Vec<Ending> {
        let is_there = |cells: &[usize]| network.way_through([cells[0], cells[1]]).is_some();
        for truck in &mut self.list {
            if !truck.route.windows(2).all(is_there) {
                truck.route.drain(..truck.step);
                truck.step = 0;
            }
        }
        self.remove_if(|truck| !truck.route.windows(2).all(is_there))
            .into_iter()
            .map(|shipment| Ending {
                shipment,
                lateness: None,
            })
            .collect()
    }

    /// Returns what the trucks had, in the order of their names.
    pub fn remove_if(&mut self, is_removed: impl Fn(&Truck) -> bool) -> Vec<Shipment> {
        let is_gone: Vec<_> = self.list.iter().map(is_removed).collect();
        let by_name = self.by_name().into_iter();
        let removed = by_name.filter(|&at| is_gone[at]);
        let removed = removed.map(|at| self.list[at].shipment).collect();
        self.keep(&is_gone);
        removed
    }

    fn keep(&mut self, is_gone: &[bool]) {
        let mut is_gone = is_gone.iter();
        self.list
            .retain(|_| !is_gone.next().expect("there is a mark for each truck"));
    }
}

impl Truck {
    /// The carriageway it is on.
    pub(crate) fn way(&self, network: &Network) -> Option<usize> {
        let cells = self.route.get(self.step..self.step + 2)?;
        network.way_through([cells[0], cells[1]])
    }

    /// Drives for a tick. Once it is done, returns how late it is, or `None` if it
    /// is lost.
    fn drive(
        &mut self,
        network: &Network,
        costs: &[f64],
        tick: u64,
        arrive: &mut impl FnMut(Number, Number) -> Bay,
    ) -> Option<Option<f64>> {
        if self.route.len() < 2 {
            return Some(Some(0.0));
        }
        let Some(way) = self.way(network) else {
            return Some(None);
        };
        let free = network.road_kind(way).free_flow_ticks();
        let ticks = f64::max(free, costs[way]);
        self.progress += 1;
        let delay = if ticks.is_finite() {
            f64::max(0.0, ticks - free) / f64::max(1.0, ticks)
        } else {
            1.0
        };
        if self.progress as f64 + 1e-9 < ticks {
            self.delay += delay;
            return None;
        }
        let is_last = self.step + 2 == self.route.len();
        if let (true, Partner::Firm(firm)) = (is_last, self.shipment.to) {
            let is_patient = (self.progress as f64) < free.ceil() + LONGEST_WAIT;
            if arrive(firm, self.number) == Bay::Full && is_patient {
                self.delay += 1.0;
                return None;
            }
        }
        self.delay += delay;
        self.progress = 0;
        self.step += 1;
        is_last.then(|| Some(f64::max(0.0, tick as f64 - self.expected_tick)))
    }
}

pub fn truck_id(number: Number) -> String {
    format!("{TRUCK}{}", number.0)
}

fn load_truck(saved: &SavedTruck, grid: &Grid, network: &Network) -> Option<Truck> {
    let shipment = &saved.shipment;
    let route = network.route_cells(&saved.route_edge_ids)?;
    let step = saved.current_edge_index;
    let is_on_route = step + 1 < route.len() || (route.is_empty() && step == 0);
    let amounts = [
        shipment.quantity,
        shipment.vehicle_weight,
        shipment.generalized_cost,
        saved.expected_arrival_tick,
        saved.delay_ticks,
    ];
    let is_amount = |amount: f64| amount.is_finite() && amount >= 0.0;
    let is_valid = is_on_route
        && amounts.into_iter().all(is_amount)
        && saved.edge_progress_ticks <= MAX_SAFE_INTEGER as u64;
    let partner = |kind, id| load_partner(kind, id, grid);
    is_valid.then_some(Truck {
        number: Number::read(TRUCK, &saved.id)?,
        shipment: Shipment {
            number: Number::read(SHIPMENT, &shipment.id)?,
            order: read_order(&shipment.order_id)?,
            commodity: shipment.commodity,
            quantity: shipment.quantity,
            weight: shipment.vehicle_weight,
            from: partner(shipment.origin_kind, &shipment.origin_id)?,
            to: partner(shipment.destination_kind, &shipment.destination_id)?,
            ends: [
                network.node_cell(&shipment.origin_node_id)?,
                network.node_cell(&shipment.destination_node_id)?,
            ],
            created_tick: shipment.created_tick,
            cost: shipment.generalized_cost,
        },
        route,
        step,
        progress: saved.edge_progress_ticks,
        departure_tick: saved.departure_tick,
        expected_tick: saved.expected_arrival_tick,
        delay: saved.delay_ticks,
    })
}

pub fn shipment_id(number: Number) -> String {
    format!("{SHIPMENT}{}", number.0)
}

fn save_truck(truck: &Truck, network: &Network) -> SavedTruck {
    let shipment = &truck.shipment;
    let (origin_kind, origin_id) = save_partner(shipment.from);
    let (destination_kind, destination_id) = save_partner(shipment.to);
    let [origin_node_id, destination_node_id] = shipment.ends.map(|cell| network.node_name(cell));
    SavedTruck {
        id: truck_id(truck.number),
        shipment: SavedShipment {
            id: shipment_id(shipment.number),
            order_id: order_id(shipment.order),
            commodity: shipment.commodity,
            quantity: shipment.quantity,
            vehicle_weight: shipment.weight,
            origin_kind,
            origin_id,
            destination_kind,
            destination_id,
            origin_node_id,
            destination_node_id,
            created_tick: shipment.created_tick,
            generalized_cost: shipment.cost,
        },
        route_edge_ids: network.edge_names(&truck.route),
        current_edge_index: truck.step,
        edge_progress_ticks: truck.progress,
        departure_tick: truck.departure_tick,
        expected_arrival_tick: truck.expected_tick,
        delay_ticks: truck.delay,
        status: TruckStatus::Moving,
    }
}
