# Transportation & Mobility

[← Wiki Home](Home.md)

## Current transportation

**Status: Transitional but playable.**

The existing simulation includes deterministic road graphs, pathfinding, weighted trips, moving vehicles, intersections, queues, congestion, accessibility, bus/BRT/tram/metro topology, multimodal journey planning, passenger queues, transit vehicles, fares, crowding, reliability, accessibility, freight orders, and explicit freight trucks.

In the live `SimulationCore`, Transportation Engine 2.0 (Phase 3R below) is now the transportation routing authority; `LegacySimulationCore`, the frozen V7 compatibility oracle, keeps the legacy behavior for compatibility and parity tests.

## Phase 3R — Transportation Engine 2.0

**Status: Implemented; acceptance review pending.**

The implemented 3R runtime — projected lane network, movement-aware stop/signal control with queues, dynamic routing, generalized car-versus-transit cost, explicit parking inventory and crash generation — is described in [Current Status & Roadmap](Current-Status-and-Roadmap.md). The subsections under "Target design" below describe the master design, **not implemented as written**, and do not describe the current runtime.

One current-runtime caveat on crashes: pavement condition is modelled in the crash formula (`conditionFactor` in `TransportNetworkStore.generateCrashes`) but fed the constant 1 for every live segment by the legacy projection, because road wear is not simulated yet — so condition does not affect live crash odds. Wiring a road-condition value into the projection is future work. Crash dispatch itself never silently drops a crash: responders are sent to the recorded roadway anchor (the incident record is anchored to the nearest occupied building at any distance), a crash that cannot be dispatched at creation is recorded as a failed (unanswered) incident outcome, and a job no station can take waits and retries on the 10-tick service-loop cadence until its crash record ages out (at most `min(6, 1 + floor(segments/40))` active crashes; duration plus the 300-tick crash history) and it resolves failed.

### Target design — not implemented

#### Road hierarchy
Target road classes include local streets, collectors, arterials, avenues, expressways, and highways. Segments may own lanes, direction, speed, vehicle permissions, turn restrictions, parking, bike facilities, transit priority, tolls, condition, and incidents.

#### Lane authority
Target lane types include through, turn, bus, bike, parking, reversible, and shoulder. Full lane-changing microsimulation is not mandatory where aggregated behavior preserves the decisions that matter.

#### Intersections
Intersections should own movement groups, conflict matrices, and control state. Signals may support phases, cycle length, protected turns, offsets, pedestrian timing, and adaptive policy.

#### Dynamic route choice
Generalized travel cost can include predicted travel time, experienced congestion, tolls, incident delay, parking access, and traveler preferences. Rerouting should happen at bounded decision points rather than every tick.

### Trip causality
Trips should arise from real relationships: home→work, home→school, home→shopping, firm→supplier, warehouse→customer, incident→facility, and construction→supplier.

### Parking and incidents
3R provides explicit parking inventory, pricing, occupancy, cruising penalties, and incident/crash effects on capacity and service demand. Off-street lots and garages are priced at every zone and intensity (scaled by the citywide meter rate) and retail shop curb parking is metered, so the meter rate reaches lot-only and mall destinations; low/medium residential and industrial curb parking stays free, and high-intensity residential curb parking is permit-priced.

## Later mobility/transit direction

Later phases expand toward schedule-based operations with walking, cycling, private car, taxi/ride hail, bus, trolleybus, BRT, tram, metro, commuter/regional rail, and ferry. Mode choice should respond to time, wait, transfers, reliability, fare, fuel, tolls, parking, comfort, accessibility, and preferences.

Passenger weight must remain conserved throughout queues, boarding, transit operations, failures, and alighting.
