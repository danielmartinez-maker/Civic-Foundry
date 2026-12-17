import test from 'node:test';
import assert from 'node:assert/strict';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { collectHudMetrics } from '../src/ui/Hud.ts';
import { inspectCell, inspectStopJourney, inspectTransitLine, inspectTransitVehicle } from '../src/ui/Inspector.ts';
import { ToolController } from '../src/ui/ToolController.ts';
import { TransitPanelController, collectTransitPanelState } from '../src/ui/TransitPanel.ts';
import { mapTransitOverlay, type TransitOverlayMode } from '../src/rendering/TransitOverlayLayer.ts';
import { locateTransitVehicle } from '../src/rendering/TransitVehicleRenderer.ts';
import { MultimodalRoutingGraph } from '../src/simulation/transit/MultimodalRoutingGraph.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import type { TransitPassengerCohort } from '../src/simulation/transit/PassengerQueueSystem.ts';

function flatTerrain(width = 20, height = 10): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  return new TerrainGrid(width, height, cells);
}

function transitCore(): { core: SimulationCore; lineId: string; stopA: string; stopB: string } {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 501, startingFunds: 1_000_000 });
  core.buildRoad(Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 5 })), 'collector');
  core.transportationGraph.rebuildIfNeeded(core.roads);

  const tools = new ToolController();
  tools.setTool('transit-stop');
  assert.equal(tools.applyCell(core, 3, 4).ok, true);
  assert.equal(tools.applyCell(core, 15, 4).ok, true);
  const [first, second] = core.transit.listStops();
  assert.ok(first && second);

  const panel = new TransitPanelController(core);
  const lineId = panel.createLine('bus', 'Crosstown');
  assert.equal(panel.setLineStops(lineId, [first.id, second.id]).ok, true);
  assert.equal(panel.setHeadway(lineId, 30).ok, true);
  assert.equal(panel.setFare(lineId, 1.75).ok, true);
  assert.equal(panel.setEnabled(lineId, true).ok, true);
  assert.equal(panel.setFleetLimit(lineId, 1).ok, true);
  return { core, lineId, stopA: first.id, stopB: second.id };
}

test('HUD mirrors authoritative Phase V mobility values', () => {
  const { core } = transitCore();
  core.mobilitySnapshot = Object.freeze({
    carModeShare: 0.37, transitModeShare: 0.58, activeModeShare: 0, unmetShare: 0.05, personAccessibility: 0.81,
    ridership: 420, meanWaitTicks: 18.5, reliability: 0.93, crowding: 0.64,
    transitOperatingCost: 125.5, transitFareRevenue: 76.25,
  });
  const metrics = collectHudMetrics(core);
  assert.equal(metrics.carModeShare, 0.37);
  assert.equal(metrics.transitModeShare, 0.58);
  assert.equal(metrics.unmetTripShare, 0.05);
  assert.equal(metrics.personAccessibility, 0.81);
  assert.equal(metrics.transitRidership, 420);
  assert.equal(metrics.transitMeanWaitTicks, 18.5);
  assert.equal(metrics.transitReliability, 0.93);
  assert.equal(metrics.transitCrowding, 0.64);
  assert.equal(metrics.transitOperatingCost, 125.5);
  assert.equal(metrics.transitFareRevenue, 76.25);
});

test('transit stop, line, and vehicle inspectors expose authoritative operating state', () => {
  const { core, lineId, stopA, stopB } = transitCore();
  const passenger: TransitPassengerCohort = Object.freeze({
    id: 'presentation-passenger:1', personTripId: 'presentation-trip:1', travelerWeight: 25,
    lineId, directionKey: 'forward', boardingStopId: stopA, alightingStopId: stopB,
    destinationRoadNodeId: 'n:15,5', enqueuedTick: 0, transferLegs: Object.freeze([]),
  });
  core.mobility.passengers.enqueue(stopA, lineId, 'forward', passenger);

  const stop = core.transit.getStop(stopA)!;
  const stopInspection = inspectCell(core, stop.x, stop.y);
  assert.equal(stopInspection.kind, 'transit-stop');
  assert.ok(stopInspection.lines.some((line) => line.includes('Crosstown')));
  assert.ok(stopInspection.lines.includes('Waiting passengers: 25.0'));

  const lineInspection = inspectTransitLine(core, lineId);
  assert.equal(lineInspection.kind, 'transit-line');
  assert.ok(lineInspection.lines.includes('Mode: bus'));
  assert.ok(lineInspection.lines.includes('Headway: 30 ticks'));
  assert.ok(lineInspection.lines.includes('Fleet: 0 active / 1 limit'));
  assert.ok(lineInspection.lines.some((line) => line.startsWith('Cost recovery: ')));

  const vehicleId = core.mobility.vehicles.dispatchRun(core.transit.getLine(lineId)!, 0)!;
  const vehicleInspection = inspectTransitVehicle(core, vehicleId);
  assert.equal(vehicleInspection.kind, 'transit-vehicle');
  assert.ok(vehicleInspection.lines.includes('Line: Crosstown'));
  assert.ok(vehicleInspection.lines.some((line) => line.startsWith('Load: 0.0 / ')));
  assert.ok(vehicleInspection.lines.some((line) => line.startsWith('Next stop: ')));
});

test('transit overlays expose deterministic data and numeric legends', () => {
  const { core } = transitCore();
  core.mobilitySnapshot = Object.freeze({
    carModeShare: 0.4, transitModeShare: 0.55, activeModeShare: 0, unmetShare: 0.05, personAccessibility: 0.78,
    ridership: 110, meanWaitTicks: 12, reliability: 0.9, crowding: 0.5,
    transitOperatingCost: 30, transitFareRevenue: 15,
  });
  const modes: TransitOverlayMode[] = ['routes', 'access', 'ridership', 'crowding', 'wait', 'reliability', 'mode-share', 'accessibility'];
  for (const mode of modes) {
    const snapshot = mapTransitOverlay(core, mode);
    assert.equal(snapshot.mode, mode);
    assert.ok(snapshot.legend.length > 0);
  }
  assert.equal(mapTransitOverlay(core, 'routes').routes.length, 1);
  assert.equal(mapTransitOverlay(core, 'access').stops.length, 2);
  assert.match(mapTransitOverlay(core, 'access').legend, /\d/);
  assert.match(mapTransitOverlay(core, 'ridership').legend, /\d/);
  assert.match(mapTransitOverlay(core, 'crowding').legend, /0%.*100%/);
  assert.match(mapTransitOverlay(core, 'wait').legend, /\d/);
  assert.match(mapTransitOverlay(core, 'reliability').legend, /0%.*100%/);
  assert.match(mapTransitOverlay(core, 'mode-share').legend, /0%.*100%/);
  assert.match(mapTransitOverlay(core, 'accessibility').legend, /0%.*100%/);
  assert.equal(mapTransitOverlay(core, 'mode-share').globalValue, 0.55);
  assert.equal(mapTransitOverlay(core, 'accessibility').globalValue, 0.78);
});

test('transit player commands wire stop placement and line configuration to authoritative systems', () => {
  const { core, lineId, stopA, stopB } = transitCore();
  const panel = new TransitPanelController(core);
  const state = collectTransitPanelState(core);
  assert.equal(state.lines.length, 1);
  assert.deepEqual(state.lines[0]?.stopIds, [stopA, stopB]);
  assert.equal(state.lines[0]?.headwayTicks, 30);
  assert.equal(state.lines[0]?.fare, 1.75);
  assert.equal(state.lines[0]?.fleetLimit, 1);
  assert.equal(state.lines[0]?.enabled, true);

  assert.equal(panel.setHeadway(lineId, 45).ok, true);
  assert.equal(core.transit.getLine(lineId)?.headwayTicks, 45);
  assert.equal(panel.setFare(lineId, 2.25).ok, true);
  assert.equal(core.transit.getLine(lineId)?.fare, 2.25);
  assert.equal(panel.setEnabled(lineId, false).ok, true);
  assert.equal(core.transit.getLine(lineId)?.enabled, false);
  assert.equal(panel.setFleetLimit(lineId, 3).ok, true);
  assert.equal(core.mobility.operations.snapshotLine(lineId).fleetLimit, 3);
});

test('5R depot inspector and panel expose fleet, timetable, and shortfall state', () => {
  const { core, lineId } = transitCore();
  assert.ok(core.placeTransitDepot('bus_depot', 8, 6).ok, 'fixture: depot placed with road frontage');
  const depot = core.transitFleet.getDepotAt(8, 6);
  assert.ok(depot, 'fixture: depot is placed at the inspected cell');
  let stored = false;
  for (let waited = 0; waited < 600 && !stored; waited++) {
    core.step(1);
    stored = (core.transitFleet.depotView(depot.id)?.units ?? 0) > 0;
  }
  assert.ok(stored, 'fixture: a fleet unit has rehoused to the depot');

  const inspection = inspectCell(core, 8, 6);
  assert.equal(inspection.kind, 'transit-depot');
  assert.equal(inspection.title, 'Bus Depot');
  const view = core.transitFleet.depotView(depot.id);
  assert.ok(view, 'fixture: the depot has a fleet view');
  assert.ok(inspection.lines.includes(`Stored units: ${view.units}/${view.storage}`), 'depot inspector shows stored units against storage');
  assert.ok(inspection.lines.includes(`Maintenance bays: ${view.inMaintenance}/${view.maintenanceBays} busy`), 'depot inspector shows maintenance bays');
  assert.ok(inspection.lines.some((line) => line.startsWith('Mean fleet condition: ')), 'depot inspector shows mean fleet condition');
  assert.ok(inspection.lines.includes('Lines served: Crosstown'), 'depot inspector names the lines its units serve');
  const beforeInspection = serializeCore(core);
  const lineInspection = inspectTransitLine(core, lineId);
  assert.ok(inspection.lines.includes('Line dispatch (all depots and contract units)'));
  for (const prefix of ['Next scheduled dispatch:', 'Waiting slots:', 'Dispatch now:']) {
    const line = lineInspection.lines.find(row => row.startsWith(prefix));
    assert.ok(line);
    assert.ok(inspection.lines.includes(line), `the depot displays the same ${prefix} as the line inspector`);
  }
  assert.deepEqual(serializeCore(core), beforeInspection);


  const state = collectTransitPanelState(core);
  const line = state.lines[0];
  assert.ok(line, 'fixture: the panel has the line');
  const fleetView = core.transitFleet.lineView(lineId);
  const operations = core.mobility.operations.snapshotLineWithVehicles(lineId, core.mobility.vehicles);
  assert.equal(line.units, fleetView.units, 'panel mirrors owned units');
  assert.equal(line.contractUnits, fleetView.contractUnits, 'panel mirrors contract units');
  assert.equal(line.unitsInMaintenance, fleetView.inMaintenance, 'panel mirrors units in maintenance');
  assert.equal(line.unitShortfall, fleetView.shortfall, 'panel mirrors the unit shortfall');
  assert.equal(line.onTimeShare, fleetView.onTimeShare, 'panel mirrors on-time share');
  assert.equal(line.lateDepartures, fleetView.lateDepartures, 'panel mirrors late departures');
  assert.equal(line.missedSlots, fleetView.missedSlots, 'panel mirrors missed slots');
  assert.equal(line.bunchedArrivals, fleetView.bunchedArrivals, 'panel mirrors bunched arrivals');
  assert.equal(line.leftBehindWeight, fleetView.leftBehindWeight, 'panel mirrors riders left behind');
  assert.equal(line.activeVehicles, operations.activeVehicles, 'panel mirrors active vehicles');
  assert.equal(line.ridership, operations.completedPassengerWeight, 'panel mirrors completed ridership');
  assert.equal(state.activeModeShare, core.mobilitySnapshot.activeModeShare, 'panel mirrors the active-mode share');

  const base = core.mobility.operations.snapshotLine(lineId);
  assert.equal('activeVehicles' in base, false, 'the base operations snapshot does not invent an active-vehicle count');
  assert.equal(operations.activeVehicles, core.mobility.vehicles.activeCount(lineId), 'the vehicle-aware snapshot counts live vehicles');
});

test('transit vehicle render position derives from authoritative stop/route progress', () => {
  const { core, lineId, stopA } = transitCore();
  const vehicleId = core.mobility.vehicles.dispatchRun(core.transit.getLine(lineId)!, 0)!;
  const vehicle = core.mobility.vehicles.getVehicle(vehicleId)!;
  const position = locateTransitVehicle(vehicle, core.transit, core.transportationGraph, new Map());
  const stop = core.transit.getStop(stopA)!;
  assert.deepEqual(position, { x: stop.x, y: stop.y });
});

test('Stop access reports the exact routed road connectors before and after a legal road edit', () => {
  const { core, stopA } = transitCore();
  assert.equal(core.buildRoad([{ x: 4, y: 4 }], 'local').ok, true);
  const getStop = () => mapTransitOverlay(core, 'access').stops.find(stop => stop.stopId === stopA);
  const initial = getStop();
  assert.ok(initial);
  assert.deepEqual(initial.accessNodes?.map(({ id, x, y }) => [id, x, y]), [['n:3,5', 3, 5], ['n:4,4', 4, 4]]);
  assert.equal(initial.label, '2 road links');
  assert.deepEqual(mapTransitOverlay(core, 'access').routes, []);
  const graph = new MultimodalRoutingGraph();
  graph.rebuild(core.transportationGraph, core.transit, () => 10);
  const walks = graph.outgoingEdges(`stop:${stopA}`).filter(edge => edge.kind === 'walk');
  assert.deepEqual(walks.map(edge => [edge.to, edge.ticks]), [['n:3,5', 8], ['n:4,4', 8]]);

  assert.equal(core.bulldozeAt(4, 4).ok, true);
  assert.deepEqual(getStop()?.accessNodes?.map(node => node.id), ['n:3,5']);
  assert.equal(getStop()?.label, '1 road link');
  assert.deepEqual(core.bulldozeAt(3, 5), { ok: false, reason: 'road is required frontage' });
  assert.deepEqual(getStop()?.accessNodes?.map(node => node.id), ['n:3,5']);
  const save = serializeCore(core);
  const before = mapTransitOverlay(core, 'access');
  assert.deepEqual(mapTransitOverlay(hydrateCore(structuredClone(save)), 'access'), before);
  assert.deepEqual(serializeCore(core), save);
});

test('Stop access does not invent connectors for an unprojected stop or read operations queues', () => {
  const { core, stopA } = transitCore();
  // A deliberately empty projection checks the off-graph fallback without constructing an invalid city save.
  core.transportationGraph.loadProjection({ nodes: [], edges: [], sourceRoadRevision: 0 });
  core.mobility.passengers.snapshot = () => { throw new Error('Stop access must not scan passenger queues'); };
  const view = mapTransitOverlay(core, 'access');
  const stop = view.stops.find(item => item.stopId === stopA);
  assert.deepEqual(stop?.accessNodes, []);
  assert.equal(stop?.label, 'No road link');
  assert.match(view.legend, /8 walking ticks/);
  assert.match(view.legend, /does not indicate line service or step-free access/);
});

test('MOB-06: line inspection shows timetable readiness without changing the live save', () => {
  const { core, lineId } = transitCore();
  const initial = serializeCore(core);
  const first = inspectTransitLine(core, lineId);
  assert.ok(first.lines.includes('Next scheduled dispatch: tick 1'));
  assert.ok(first.lines.some(line => line.includes('No dispatch-ready unit')));
  assert.deepEqual(serializeCore(core), initial);
  core.step(31);
  const before = serializeCore(core);
  const current = inspectTransitLine(core, lineId);
  assert.ok(current.lines.includes('Next scheduled dispatch: tick 61'));
  assert.ok(current.lines.includes('Waiting slots: 1 · oldest due at tick 31'));
  assert.ok(current.lines.some(line => line.includes('Fleet limit reached')));
  assert.deepEqual(serializeCore(core), before);
  assert.equal(core.transit.setEnabled(lineId, false), false);
  assert.ok(inspectTransitLine(core, lineId).lines.includes('Timetable: paused'));
});

test('MOB-06: reload during a connection retains window and fare conservation', () => {
  const { core, lineId: receiver, stopA, stopB } = transitCore();
  const hub = core.transit.placeStop('surface_stop', 9, 4, core.treasury).id;
  assert.ok(hub);
  const feeder = core.transit.createLine('bus', 'Feeder');
  assert.ok(core.transit.setLineStops(receiver, [stopB, hub]).ok);
  assert.ok(core.transit.setLineStops(feeder, [stopA, hub]).ok);
  core.transit.setHeadway(receiver, 600);
  core.transit.setHeadway(feeder, 600);
  core.mobility.operations.setFleetLimit(feeder, 1);
  core.transit.setFare(receiver, 4);
  core.transit.setFare(feeder, 2);
  assert.ok(core.mobility.passengers.enqueue(stopA, feeder, 'forward', {
    id: 'save-mid-dwell-3', personTripId: 'save-mid-dwell', travelerWeight: 3,
    lineId: feeder, directionKey: 'forward', boardingStopId: stopA, alightingStopId: hub,
    destinationRoadNodeId: 'n:15,5', enqueuedTick: 0,
    transferLegs: [{ lineId: receiver, directionKey: 'reverse', boardingStopId: hub, alightingStopId: stopB }],
  }));
  core.step(6);
  core.transit.setEnabled(feeder, true);
  for (let ticks = 0; ticks < 120 && !core.mobility.vehicles.listVehicles().some(v =>
    v.lineId === receiver && v.directionKey === 'reverse' && v.state === 'dwell' && v.stopServiced,
  ); ticks++) core.step(1);
  const atHub = core.mobility.vehicles.listVehicles().find(v =>
    v.lineId === receiver && v.directionKey === 'reverse' && v.state === 'dwell' && v.stopServiced,
  );
  assert.ok(atHub);
  assert.equal(atHub.onboard.length, 0, 'receiver has opened before feeder arrives');
  assert.ok(core.mobility.vehicles.listVehicles().some(v =>
    v.lineId === feeder && v.onboard.some(cohort => cohort.id === 'save-mid-dwell-3'),
  ));
  const save = serializeCore(core);
  const restored = hydrateCore(structuredClone(save));
  assert.deepEqual(serializeCore(restored), save);
  for (let i = 0; i < 100; i++) {
    core.step(1);
    restored.step(1);
  }
  assert.equal(core.mobility.operations.peekLine(receiver).completedPassengerWeight, 3);
  assert.equal(core.mobility.operations.peekLine(receiver).fareRevenue, 12);
  assert.equal(core.mobility.operations.peekLine(feeder).fareRevenue, 6);
  assert.deepEqual(serializeCore(restored), serializeCore(core));
});

test('MOB-06: a stop shows only serviced vehicles with boarding open, labeled by direction and close time', () => {
  const { core, lineId, stopA } = transitCore();
  const stop = core.transit.getStop(stopA);
  assert.ok(stop);
  core.step(1);
  const atStop = core.mobility.vehicles.listVehicles().find(v =>
    v.lineId === lineId && v.directionKey === 'forward' && v.state === 'dwell' && v.stopServiced,
  );
  assert.ok(atStop);
  assert.ok(inspectCell(core, stop.x, stop.y).lines.includes(
    `Boarding: Crosstown · forward · closes in ${atStop.dwellRemainingTicks + 1} ticks`,
  ));
  core.step(atStop.dwellRemainingTicks + 1);
  assert.ok(inspectCell(core, stop.x, stop.y).lines.includes('Boarding: no doors open'));
});

test("stop journey inspector reports operating assumptions and never changes the save or tick continuation", () => {
  const { core, lineId, stopA, stopB } = transitCore();
  const before = serializeCore(core);
  const quote = inspectStopJourney(core, stopA, stopB);
  assert.match(quote.join(" "), /Crosstown/);
  assert.match(quote.join(" "), /\$1\.75/);
  assert.match(quote.join(" "), /15 ticks waiting/);
  assert.match(quote.join(" "), /0 transfers/);
  assert.match(quote.join(" "), /not a live arrival/);
  assert.deepEqual(serializeCore(core), before);
  const control = hydrateCore(structuredClone(before));
  assert.deepEqual(inspectStopJourney(control, stopA, stopB), quote);
  core.step(5);
  control.step(5);
  assert.deepEqual(serializeCore(core), serializeCore(control));
  core.transit.setEnabled(lineId, false);
  assert.match(inspectStopJourney(core, stopA, stopB).join(" "), /No route/);
});

test('invalid transit settings reject the whole form while explicit zero remains valid (#446)', () => {
  const { core, lineId } = transitCore();
  const panel = new TransitPanelController(core);
  const valid = { headwayTicks: 100, fare: 3, fleetLimit: 7, enabled: true };
  assert.equal(panel.applyLineConfig(lineId, valid).ok, true);
  const before = [core.transit.snapshot(), core.mobility.operations.snapshotState()];
  for (const [field, value] of Object.entries({
    headwayTicks: [NaN, 19, 601, 90.25], fare: [NaN, -0.01, 20.01, 0.001], fleetLimit: [NaN, Infinity, -1, 51, 1.5],
  })) {
    for (const invalid of value) {
      const result = panel.applyLineConfig(lineId, {
        headwayTicks: 99, fare: 2.25, fleetLimit: 5, enabled: false,
        [field]: invalid,
      });
      assert.equal(result.ok, false, `${field}=${invalid}`);
      assert.match(result.reason ?? '', new RegExp(field === 'fleetLimit' ? 'fleet' : field === 'headwayTicks' ? 'headway' : 'fare', 'i'));
      assert.deepEqual([core.transit.snapshot(), core.mobility.operations.snapshotState()], before);
    }
  }
  assert.equal(panel.applyLineConfig(lineId, { headwayTicks: 21, fare: 0, fleetLimit: 0, enabled: false }).ok, true);
  assert.equal(core.transit.getLine(lineId)?.headwayTicks, 21);
  assert.equal(core.transit.getLine(lineId)?.fare, 0);
  assert.equal(core.transit.getLine(lineId)?.enabled, false);
  assert.equal(core.mobility.operations.peekLineWithVehicles(lineId, core.mobility.vehicles).fleetLimit, 0);
});
