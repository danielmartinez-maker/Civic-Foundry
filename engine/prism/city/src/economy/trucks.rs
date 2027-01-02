//! Goods on the road.

use crate::Invalid;
use prism_domain::economy::{
    Commodity, DispatchOrdering, LoadingOverflow, ReceivingWindow, SavedShipment, SavedTruck,
    SavedTrucks, TruckStatus, WarehouseAdmission,
};
use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_world::drainage::Grid;

use crate::economy::names::{FirmNumber, OrderNumber, Partner, ShipmentNumber, TruckNumber};
use crate::economy::orders::{load_partner, order_id, read_order, save_partner};
use crate::junctions::{Junctions, Queued};
use crate::network::Network;
use crate::planner::{Mover, Planner, Start};
use crate::traffic::STREETS_WITHOUT_QUEUE;

/// A truck waits this long for a loading bay, then unloads on the street.
const LONGEST_WAIT: f64 = 24.0;

/// What a truck brings, and to whom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shipment {
    pub number: ShipmentNumber,
    pub order: OrderNumber,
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
    /// The local market index at dispatch, when the forward-only lock was enabled.
    pub locked_index: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Truck {
    pub number: TruckNumber,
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

#[derive(Clone, Debug, PartialEq)]
pub struct Trucks {
    pub(super) receiving_window: ReceivingWindow,
    pub(super) warehouse_admission: WarehouseAdmission,
    pub(super) dispatch_ordering: DispatchOrdering,
    pub(super) loading_overflow: LoadingOverflow,
    /// In the order they left in. After loading, the order of names comes first.
    list: Vec<Truck>,
    next: u64,
    /// No more trucks than this can be on the road.
    capacity: u64,
}

impl Trucks {
    pub fn load(saved: SavedTrucks, grid: &Grid, network: &Network) -> Result<Self, Invalid> {
        let next = saved.next_vehicle_id;
        let trucks = saved.vehicles.iter();
        let list: Option<Vec<_>> = trucks
            .map(|truck| load_truck(truck, grid, network))
            .collect();
        let list = list.ok_or(Invalid("trucks"))?;
        let mut numbers: Vec<_> = list.iter().map(|truck| truck.number).collect();
        numbers.sort_unstable();
        let is_valid = (1..=MAX_SAFE_INTEGER as u64).contains(&next)
            && numbers.is_sorted_by(|a, b| a < b)
            && numbers.iter().all(|number| number.get() < next);
        if !is_valid {
            return Err(Invalid("trucks"));
        }
        Ok(Self {
            list,
            next,
            capacity: saved.dispatch_capacity,
            receiving_window: saved.receiving_window,
            warehouse_admission: saved.warehouse_admission,
            dispatch_ordering: saved.dispatch_ordering,
            loading_overflow: saved.loading_overflow,
        })
    }

    pub fn saved(&self, network: &Network) -> SavedTrucks {
        let by_name = self.by_name();
        let trucks = by_name.into_iter().map(|at| &self.list[at]);
        SavedTrucks {
            next_vehicle_id: self.next,
            dispatch_capacity: self.capacity,
            receiving_window: self.receiving_window,
            warehouse_admission: self.warehouse_admission,
            dispatch_ordering: self.dispatch_ordering,
            loading_overflow: self.loading_overflow,
            vehicles: trucks.map(|truck| save_truck(truck, network)).collect(),
        }
    }

    /// The existing carrier fleet limit; ordering never increases it.
    pub(super) fn dispatch_capacity(&self) -> u64 {
        self.capacity
    }

    pub(super) fn expand_dispatch_capacity(&mut self, capacity: u64) {
        debug_assert!(capacity > self.capacity);
        self.capacity = capacity;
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
        self.left() > 0
    }

    /// How many more can be on their way.
    pub fn left(&self) -> usize {
        (self.capacity as usize).saturating_sub(self.list.len())
    }

    pub fn send(&mut self, shipment: Shipment, route: Vec<usize>, route_cost: f64, tick: u64) {
        self.list.push(Truck {
            number: TruckNumber::new(self.next),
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
    pub(crate) fn divert(&mut self, planner: &Planner, network: &Network, junctions: &Junctions) {
        for truck in &mut self.list {
            if junctions.holds(&truck_id(truck.number)) {
                continue;
            }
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

    /// Moves trucks on by a tick. They wait their turn at `junctions` as cars do. `costs` says
    /// how long each carriageway takes, and `arrive` is asked for a bay when a truck gets to a firm, by their numbers.
    pub fn step(
        &mut self,
        network: &Network,
        junctions: &mut Junctions,
        costs: &[f64],
        tick: u64,
        mut arrive: impl FnMut(FirmNumber, TruckNumber) -> Bay,
    ) -> Vec<Ending> {
        let mut endings = Vec::new();
        let receiving = (self.receiving_window.wait(tick) == 0, self.loading_overflow);
        let mut is_gone = vec![false; self.list.len()];
        let order = self.by_name();
        // Some may have gone since the last tick, as when their firm closed.
        junctions.remove_if(|name| {
            let number = TruckNumber::read(name);
            let is_there = |it| order.binary_search_by_key(&it, |&at| self.list[at].number);
            number.is_some_and(|it| is_there(it).is_err())
        });
        for at in order {
            let truck = &mut self.list[at];
            let Some(lateness) =
                truck.drive(network, junctions, costs, tick, receiving, &mut arrive)
            else {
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

    /// Optimistic travel time along the current route, assuming free-flow movement.
    /// A held, blocked or potentially unloading vehicle has no useful road bound.
    pub(crate) fn optimistic_road_ticks(
        &self,
        network: &Network,
        junctions: &Junctions,
        effects: &[crate::obstructions::Effect],
    ) -> Option<u64> {
        if junctions.holds(&truck_id(self.number)) {
            return None;
        }
        let cells = self.route.get(self.step..)?;
        if cells.len() < 2 || cells.last() != Some(&self.shipment.ends[1]) {
            return None;
        }
        let mut total = 0_u64;
        for (index, pair) in cells.windows(2).enumerate() {
            let way = network.way_through([pair[0], pair[1]])?;
            let effect = effects.get(way)?;
            if effect.is_closed() || effect.has_no_lanes || (index > 0 && junctions.is_full(way)) {
                return None;
            }
            // drive increments progress by one and discards it at each new edge.
            let free = network.road_kind(way).free_flow_ticks();
            if !free.is_finite() || free <= 0.0 {
                return None;
            }
            let ticks = ((free - 1e-9).ceil() as u64).max(1);
            let remaining = if index == 0 {
                // Past free-flow movement, a final bay or other hold cannot be
                // distinguished from congestion just from the saved progress.
                if self.progress >= ticks {
                    return None;
                }
                ticks - self.progress
            } else {
                ticks
            };
            total = total.checked_add(remaining)?;
        }
        Some(total)
    }

    /// Drives for a tick. Once it is done, returns how late it is, or `None` if it
    /// is lost.
    fn drive(
        &mut self,
        network: &Network,
        junctions: &mut Junctions,
        costs: &[f64],
        tick: u64,
        receiving: (bool, LoadingOverflow),
        arrive: &mut impl FnMut(FirmNumber, TruckNumber) -> Bay,
    ) -> Option<Option<f64>> {
        let (accepting, overflow) = receiving;
        if self.route.len() < 2 {
            if !accepting && matches!(self.shipment.to, Partner::Firm(_)) {
                self.delay += 1.0;
                return None;
            }
            return Some(Some(self.delay));
        }
        let Some(way) = self.way(network) else {
            return Some(None);
        };
        let free = network.road_kind(way).free_flow_ticks();
        let name = truck_id(self.number);
        self.progress += 1;
        let ahead = self.route.get(self.step + 1..self.step + 3);
        let next = ahead.and_then(|cells| network.way_through([cells[0], cells[1]]));
        if junctions.holds(&name) {
            let is_open = next.is_some_and(|next| costs[next].is_finite());
            let may_go = junctions.lets_go(&name);
            if may_go || !is_open {
                junctions.remove(&name);
            }
            if let (true, true, Some(next)) = (may_go, is_open, next) {
                self.move_on(next, junctions);
            } else {
                self.delay += 1.0;
            }
            return None;
        }
        let ticks = f64::max(free, costs[way]);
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
            if !accepting {
                // Holding outside receiving takes a real tick, but does not reserve a bay,
                // use up the curbside patience timer or settle the shipment early.
                self.progress -= 1;
                self.delay += 1.0;
                return None;
            }
            let is_patient = (self.progress as f64) < free.ceil() + LONGEST_WAIT;
            let is_full = arrive(firm, self.number) == Bay::Full;
            if is_full && is_patient {
                self.delay += 1.0;
                return None;
            }
            if is_full && overflow == LoadingOverflow::ReturnAndRetry {
                // The existing cancellation path restores the cargo and retries its order.
                // A full bay has not been reserved or paid, and no unloading occurred.
                return Some(None);
            }
        }
        if is_last {
            self.delay += delay;
            return Some(Some(f64::max(0.0, tick as f64 - self.expected_tick)));
        }
        let Some(next) = next else {
            return Some(None);
        };
        if costs[next].is_infinite() || junctions.is_full(next) {
            self.delay += 1.0;
            return None;
        }
        self.delay += delay;
        let junction = network.carriageways()[way].to;
        if network.leaving(junction).len() <= STREETS_WITHOUT_QUEUE {
            self.move_on(next, junctions);
            return None;
        }
        let cells = &self.route[self.step..self.step + 3];
        junctions.enqueue(
            [cells[0], cells[1], cells[2]],
            Queued {
                vehicle: name,
                weight: self.shipment.weight,
                since: tick,
                is_emergency: false,
            },
        );
        None
    }

    /// Turns into the next street of its way.
    fn move_on(&mut self, way: usize, junctions: &mut Junctions) {
        junctions.enter(way, self.shipment.weight);
        self.progress = 0;
        self.step += 1;
    }
}

pub fn truck_id(number: TruckNumber) -> String {
    number.to_string()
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
        && saved.edge_progress_ticks <= MAX_SAFE_INTEGER as u64
        && shipment.locked_index.is_none_or(|index| {
            let [low, high] = super::markets::PRICES;
            (low..=high).contains(&index)
                && shipment.origin_kind == prism_domain::economy::PartnerKind::Firm
                && shipment.destination_kind == prism_domain::economy::PartnerKind::Firm
        });
    let partner = |kind, id| load_partner(kind, id, grid);
    is_valid.then_some(Truck {
        number: TruckNumber::read(&saved.id)?,
        shipment: Shipment {
            number: ShipmentNumber::read(&shipment.id)?,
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
            locked_index: shipment.locked_index,
        },
        route,
        step,
        progress: saved.edge_progress_ticks,
        departure_tick: saved.departure_tick,
        expected_tick: saved.expected_arrival_tick,
        delay: saved.delay_ticks,
    })
}

pub fn shipment_id(number: ShipmentNumber) -> String {
    number.to_string()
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
            locked_index: shipment.locked_index,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::{RoadKind, Roads};

    /// A crossing of two streets, and a truck that comes from the left and goes up.
    fn crossing() -> (Network, Trucks) {
        let mut roads = vec![None; 9];
        for cell in [1, 3, 4, 5, 7] {
            roads[cell] = Some(RoadKind::Local);
        }
        let network = Network::build(&Roads::from_cells(roads), 3);
        let gate = |cell| Partner::Gateway(crate::economy::names::Place::of(cell, 3));
        let mut trucks = Trucks {
            receiving_window: ReceivingWindow::Anytime,
            warehouse_admission: Default::default(),
            dispatch_ordering: Default::default(),
            loading_overflow: Default::default(),
            list: Vec::new(),
            next: 1,
            capacity: 9,
        };
        let shipment = Shipment {
            number: ShipmentNumber::new(1),
            order: OrderNumber::new(1),
            commodity: Commodity::ConsumerGoods,
            quantity: 1.0,
            weight: 2.0,
            from: gate(3),
            to: gate(1),
            ends: [3, 1],
            created_tick: 0,
            cost: 0.0,
            locked_index: None,
        };
        trucks.send(shipment, vec![3, 4, 1], 20.0, 0);
        (network, trucks)
    }

    /// A real last road edge already near its existing maximum bay wait.
    fn at_full_loading_bay() -> (Grid, Network, Trucks) {
        let (network, mut trucks) = crossing();
        let grid = Grid {
            width: 3,
            height: 3,
        };
        let way = network.way_through([3, 4]).unwrap();
        let rounded_free = network.road_kind(way).free_flow_ticks().ceil() as u64;
        let truck = &mut trucks.list[0];
        truck.shipment.to = Partner::Firm(FirmNumber::new(2));
        truck.shipment.ends = [3, 4];
        truck.route = vec![3, 4];
        truck.progress = rounded_free + LONGEST_WAIT as u64 - 2;
        (grid, network, trucks)
    }

    #[test]
    fn remaining_optimistic_road_ticks_use_actual_progress_and_refuse_waits() {
        let (network, mut trucks) = crossing();
        let mut junctions = Junctions::default();
        let effects = vec![crate::obstructions::Effect::NONE; network.carriageways().len()];
        let first = network.way_through([3, 4]).unwrap();
        let second = network.way_through([4, 1]).unwrap();
        let free = |way| network.road_kind(way).free_flow_ticks().ceil() as u64;
        let expected = free(first) + free(second);
        let truck = &mut trucks.list[0];
        assert_eq!(
            truck.optimistic_road_ticks(&network, &junctions, &effects),
            Some(expected)
        );
        truck.progress = 1;
        assert_eq!(
            truck.optimistic_road_ticks(&network, &junctions, &effects),
            Some(expected - 1)
        );
        junctions.enqueue(
            [3, 4, 1],
            Queued {
                vehicle: truck_id(truck.number),
                weight: truck.shipment.weight,
                since: 1,
                is_emergency: false,
            },
        );
        assert_eq!(
            truck.optimistic_road_ticks(&network, &junctions, &effects),
            None
        );
        let mut closed = effects.clone();
        closed[second].open_share = 0.0;
        assert_eq!(
            truck.optimistic_road_ticks(&network, &Junctions::default(), &closed),
            None
        );
        let (_, bay_network, bay) = at_full_loading_bay();
        let effects = vec![crate::obstructions::Effect::NONE; bay_network.carriageways().len()];
        assert_eq!(
            bay.list()[0].optimistic_road_ticks(&bay_network, &Junctions::default(), &effects),
            None
        );
    }

    #[test]
    fn loading_overflow_returns_at_the_existing_patience_boundary() {
        let (grid, network, original) = at_full_loading_bay();
        let mut saved = serde_json::to_value(original.saved(&network)).unwrap();
        saved["loadingOverflow"] = serde_json::json!("returnAndRetry");
        saved["receivingWindow"] = serde_json::json!("late");
        let mut trucks =
            Trucks::load(serde_json::from_value(saved).unwrap(), &grid, &network).unwrap();
        let costs: Vec<_> = (0..network.carriageways().len())
            .map(|way| network.road_kind(way).free_flow_ticks())
            .collect();
        let mut junctions = Junctions::default();
        let progress = trucks.list()[0].progress;
        for tick in 1..25 {
            assert!(
                trucks
                    .step(&network, &mut junctions, &costs, tick, |_, _| {
                        panic!("closed receiving window must not ask for a bay")
                    })
                    .is_empty()
            );
            assert_eq!(trucks.list()[0].progress, progress);
        }
        assert!(
            trucks
                .step(&network, &mut junctions, &costs, 25, |_, _| Bay::Full)
                .is_empty()
        );
        assert_eq!(trucks.list()[0].progress, progress + 1);
        let mut loaded = Trucks::load(trucks.saved(&network), &grid, &network).unwrap();
        for fleet in [&mut trucks, &mut loaded] {
            let ended = fleet.step(&network, &mut junctions, &costs, 26, |_, _| Bay::Full);
            assert_eq!(ended.len(), 1);
            assert_eq!(ended[0].shipment, original.list()[0].shipment);
            assert_eq!(ended[0].lateness, None, "a full bay is not a delivery");
            assert!(fleet.list().is_empty());
        }
        assert_eq!(trucks.saved(&network), loaded.saved(&network));
    }

    #[test]
    fn loading_overflow_preserves_default_free_absent_and_gateway_receiving() {
        let (grid, network, original) = at_full_loading_bay();
        let costs: Vec<_> = (0..network.carriageways().len())
            .map(|way| network.road_kind(way).free_flow_ticks())
            .collect();
        for (policy, bay, gateway) in [
            ("streetFallback", Bay::Full, false),
            ("returnAndRetry", Bay::Free, false),
            ("returnAndRetry", Bay::None, false),
            ("returnAndRetry", Bay::Full, true),
        ] {
            let mut saved = serde_json::to_value(original.saved(&network)).unwrap();
            saved["loadingOverflow"] = serde_json::json!(policy);
            let mut fleet =
                Trucks::load(serde_json::from_value(saved).unwrap(), &grid, &network).unwrap();
            if gateway {
                fleet.list[0].shipment.to =
                    Partner::Gateway(crate::economy::names::Place::of(1, 3));
                fleet.list[0].shipment.ends = [3, 1];
                fleet.list[0].route = vec![3, 4, 1];
                fleet.list[0].step = 1;
            }
            fleet.list[0].progress += 1;
            let mut junctions = Junctions::default();
            let ended = fleet.step(&network, &mut junctions, &costs, 26, |_, _| {
                assert!(
                    !gateway,
                    "regional export must not ask for a firm loading bay"
                );
                bay
            });
            assert_eq!(ended.len(), 1, "{policy} {bay:?}");
            assert!(ended[0].lateness.is_some(), "{policy} {bay:?}");
        }
    }

    #[test]
    fn loading_overflow_preserves_shared_frontage_without_a_road_leg() {
        let (grid, network, mut original) = at_full_loading_bay();
        original.list[0].shipment.from = Partner::Firm(FirmNumber::new(1));
        original.list[0].shipment.ends = [3, 3];
        original.list[0].route.clear();
        original.list[0].progress = 0;
        let mut saved = serde_json::to_value(original.saved(&network)).unwrap();
        saved["loadingOverflow"] = serde_json::json!("returnAndRetry");
        let mut fleet =
            Trucks::load(serde_json::from_value(saved).unwrap(), &grid, &network).unwrap();
        let costs = vec![1.0; network.carriageways().len()];
        let ended = fleet.step(&network, &mut Junctions::default(), &costs, 1, |_, _| {
            panic!("no road leg has no curb bay")
        });
        assert_eq!(ended.len(), 1);
        assert!(ended[0].lateness.is_some());
    }

    #[test]
    fn freight_trucks_queue_at_junctions() {
        let (network, mut trucks) = crossing();
        let costs = vec![10.0; network.carriageways().len()];
        let mut junctions = Junctions::default();
        for n in 0..5 {
            let car = Queued {
                vehicle: format!("vehicle:{n}"),
                weight: 1.0,
                since: 0,
                is_emergency: false,
            };
            junctions.enqueue([3, 4, 1], car);
        }
        let middle = network.junction_at(4).unwrap();
        let (mut passed, mut waited) = (0, 0);
        let mut tick = 0;
        while !trucks.list.is_empty() {
            tick += 1;
            assert!(tick < 5_000, "the truck is stuck");
            trucks.step(&network, &mut junctions, &costs, tick, |_, _| Bay::None);
            let name = truck_id(TruckNumber::new(1));
            if junctions.holds(&name) {
                waited += 1;
                assert_eq!(trucks.list[0].step, 0);
            }
            let gone = junctions.step(&network, middle, tick, |_| 1.0);
            let gone: Vec<_> = gone.into_iter().map(str::to_owned).collect();
            for car in gone.iter().filter(|it| **it != name) {
                passed += 1;
                junctions.remove(car);
            }
            if junctions.lets_go(&name) {
                assert_eq!(passed, 5, "it goes after those who came first");
            }
        }
        assert!(waited > 0);
        assert_eq!(junctions, {
            let mut empty = junctions.clone();
            empty.remove_if(|_| true);
            empty
        });
    }

    #[test]
    fn a_truck_that_is_gone_leaves_the_queue() {
        let (network, mut trucks) = crossing();
        let costs = vec![10.0; network.carriageways().len()];
        let mut junctions = Junctions::default();
        for tick in 1..=10 {
            trucks.step(&network, &mut junctions, &costs, tick, |_, _| Bay::None);
        }
        assert!(junctions.holds("freight-vehicle:1"));
        trucks.remove_if(|_| true);
        trucks.step(&network, &mut junctions, &costs, 11, |_, _| Bay::None);
        assert!(!junctions.holds("freight-vehicle:1"));
    }
}

#[cfg(test)]
mod receiving_windows {
    use super::*;
    use crate::roads::{RoadKind, Roads};
    use serde_json::json;

    #[test]
    fn freight_window_holds_cargo_until_open_even_without_a_road_leg() {
        let grid = Grid {
            width: 4,
            height: 1,
        };
        let network = Network::build(&Roads::from_cells(vec![Some(RoadKind::Local); 4]), 4);
        let saved = serde_json::from_value(json!({
            "nextVehicleId": 1, "dispatchCapacity": 4, "vehicles": [],
            "receivingWindow": "late"
        }))
        .unwrap();
        let mut trucks = Trucks::load(saved, &grid, &network).unwrap();
        let firm = |n| Partner::Firm(FirmNumber::new(n));
        let shipment = Shipment {
            number: ShipmentNumber::new(1),
            order: OrderNumber::new(1),
            commodity: Commodity::ConsumerGoods,
            quantity: 7.0,
            weight: 1.0,
            from: firm(1),
            to: firm(2),
            ends: [1, 1],
            created_tick: 0,
            cost: 0.0,
            locked_index: None,
        };
        trucks.send(shipment, vec![], 0.0, 0);
        let mut junctions = Junctions::default();
        let costs = vec![1.0; network.carriageways().len()];
        for tick in 1..25 {
            assert!(
                trucks
                    .step(&network, &mut junctions, &costs, tick, |_, _| Bay::Free)
                    .is_empty(),
                "firm settled freight while receiving was closed at tick {tick}"
            );
            assert_eq!(trucks.list()[0].shipment.quantity, 7.0);
        }
        let saved = trucks.saved(&network);
        let mut loaded = Trucks::load(saved, &grid, &network).unwrap();
        for fleet in [&mut trucks, &mut loaded] {
            let settled = fleet.step(&network, &mut junctions, &costs, 25, |_, _| Bay::Free);
            assert_eq!(settled.len(), 1);
            assert_eq!(settled[0].shipment, shipment);
            assert!(fleet.list().is_empty());
        }
    }

    #[test]
    fn receiving_window_boundaries_saves_and_gateway_exemption() {
        use crate::economy::names::Place;
        let grid = Grid {
            width: 4,
            height: 1,
        };
        let network = Network::build(&Roads::from_cells(vec![Some(RoadKind::Local); 4]), 4);
        let legacy = json!({"nextVehicleId":1,"dispatchCapacity":1,"vehicles":[]});
        let fleet = Trucks::load(
            serde_json::from_value(legacy.clone()).unwrap(),
            &grid,
            &network,
        )
        .unwrap();
        assert_eq!(serde_json::to_value(fleet.saved(&network)).unwrap(), legacy);
        let mut bad = legacy.clone();
        bad["receivingWindow"] = json!("never");
        assert!(serde_json::from_value::<SavedTrucks>(bad).is_err());
        for (t, early, late) in [
            (0, 0, 25),
            (24, 0, 1),
            (25, 25, 0),
            (49, 1, 0),
            (50, 0, 25),
            (75, 25, 0),
        ] {
            assert_eq!(ReceivingWindow::Early.wait(t), early);
            assert_eq!(ReceivingWindow::Late.wait(t), late);
            assert_eq!(ReceivingWindow::Anytime.wait(t), 0);
        }
        let mut trucks = fleet;
        trucks.receiving_window = ReceivingWindow::Late;
        let s = Shipment {
            number: ShipmentNumber::new(1),
            order: OrderNumber::new(1),
            commodity: Commodity::ConsumerGoods,
            quantity: 3.0,
            weight: 1.0,
            from: Partner::Firm(FirmNumber::new(1)),
            to: Partner::Gateway(Place::of(0, 4)),
            ends: [1, 0],
            created_tick: 0,
            cost: 0.0,
            locked_index: None,
        };
        trucks.send(s, vec![1, 0], 1.0, 0);
        let costs = vec![1.0; network.carriageways().len()];
        let mut ended = vec![];
        let mut junctions = Junctions::default();
        for t in 1..25 {
            ended.extend(trucks.step(&network, &mut junctions, &costs, t, |_, _| {
                panic!("export requested a receiving bay")
            }));
        }
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].shipment, s);
    }

    #[test]
    fn receiving_window_replays_loads_old_cities_and_refuses_bad_policy() {
        use crate::city::City;
        let mut original = City::living().ok().unwrap();
        let baseline = original.save_file().unwrap();
        let mut replay = City::load(&baseline).unwrap();
        original.set_receiving_window(ReceivingWindow::Early);
        let journal = serde_json::to_value(original.journal().entries()).unwrap();
        assert!(journal.to_string().contains("setReceivingWindow"));
        let saved = original.save_file().unwrap();
        let mut city = City::load(&saved).unwrap();
        assert_eq!(city.economy().receiving_window(), ReceivingWindow::Early);
        assert!(replay.redo(&original.journal().entries().last().unwrap().edit));
        for _ in 0..5 {
            original.step().unwrap();
            city.step().unwrap();
            replay.step().unwrap();
        }
        assert_eq!(original.save_file(), city.save_file());
        assert_eq!(replay.save_file(), city.save_file());
        let mut damaged: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        let policy = damaged
            .pointer_mut("/economyDomain/freightVehicles/receivingWindow")
            .unwrap();
        *policy = json!("evening");
        assert!(City::load(&serde_json::to_vec(&damaged).unwrap()).is_err());
        city.set_receiving_window(ReceivingWindow::Anytime);
        assert!(
            !String::from_utf8(city.save_file().unwrap())
                .unwrap()
                .contains("receivingWindow")
        );
    }
}
