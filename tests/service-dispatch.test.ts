import test from 'node:test';
import assert from 'node:assert/strict';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TransportationGraph } from '../src/simulation/traffic/TransportationGraph.ts';
import { PathfindingSystem } from '../src/simulation/traffic/PathfindingSystem.ts';
import { IntersectionSystem } from '../src/simulation/traffic/IntersectionSystem.ts';
import { ServiceFacilitySystem } from '../src/simulation/services/ServiceFacilitySystem.ts';
import { ServiceDispatchSystem } from '../src/simulation/services/ServiceDispatchSystem.ts';
import { ServiceVehicleSystem } from '../src/simulation/services/ServiceVehicleSystem.ts';
import type { Building } from '../src/simulation/buildings/BuildingSystem.ts';

function flatTerrain(width = 24, height = 14): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  return new TerrainGrid(width, height, cells);
}

function building(id: string, x: number, y: number): Building {
  return { id, lotId: `lot:${id}`, x, y, zone: 'residential', definitionId: 'residential_fixture', status: 'occupied', constructionStartedTick: 0, completionTick: 0 };
}

function serviceFixture() {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(500_000);
  const roads = new RoadSystem(terrain);
  roads.placePath(Array.from({ length: 16 }, (_, i) => ({ x: i + 2, y: 7 })), 'collector', treasury);
  const graph = new TransportationGraph();
  graph.rebuildIfNeeded(roads);
  const facilities = new ServiceFacilitySystem(terrain, roads);
  facilities.restore([{ id: 'service:1', type: 'fire_station', department: 'fire', x: 3, y: 6 }], {}, 2);
  const vehicles = new ServiceVehicleSystem();
  vehicles.syncFleet(facilities);
  return { terrain, treasury, roads, graph, facilities, vehicles, dispatch: new ServiceDispatchSystem(), pathfinding: new PathfindingSystem(), intersections: new IntersectionSystem() };
}

test('service job follows waiting -> responding -> servicing -> returning -> completed with an explicit routed vehicle', () => {
  const f = serviceFixture();
  const target = building('home', 14, 6);
  const jobId = f.dispatch.createJob('fire_response', target.id, 0, 0.8);
  f.dispatch.assignWaiting([target], f.facilities, f.vehicles, f.graph, f.pathfinding, (edge) => edge.freeFlowTicks, 1);
  assert.equal(f.dispatch.getJob(jobId)?.status, 'responding');
  assert.ok(f.dispatch.getJob(jobId)?.assignedVehicleId);
  const seen = new Set<string>();
  for (let tick = 2; tick < 400 && f.dispatch.getJob(jobId)?.status !== 'completed'; tick++) {
    const events = f.vehicles.step(f.graph, f.intersections, f.pathfinding, (edge) => edge.freeFlowTicks, tick);
    f.dispatch.applyVehicleEvents(events, tick);
    const status = f.dispatch.getJob(jobId)?.status;
    if (status) seen.add(status);
  }
  assert.ok(seen.has('servicing'));
  assert.ok(seen.has('returning'));
  assert.equal(f.dispatch.getJob(jobId)?.status, 'completed');
  assert.equal(f.vehicles.listVehicles()[0]?.state, 'idle');
});

test('dispatch selects the eligible facility with the lowest predicted response cost and an available vehicle', () => {
  const f = serviceFixture();
  f.facilities.restore([
    { id: 'service:1', type: 'fire_station', department: 'fire', x: 3, y: 6 },
    { id: 'service:2', type: 'fire_station', department: 'fire', x: 13, y: 6 },
  ], {}, 3);
  f.vehicles.syncFleet(f.facilities);
  const target = building('home', 16, 6);
  const jobId = f.dispatch.createJob('fire_response', target.id, 0, 1);
  f.dispatch.assignWaiting([target], f.facilities, f.vehicles, f.graph, f.pathfinding, (edge) => edge.freeFlowTicks, 1);
  assert.equal(f.dispatch.getJob(jobId)?.assignedFacilityId, 'service:2');
});

test('unreachable service job stays waiting and never teleports', () => {
  const f = serviceFixture();
  const target = building('isolated', 22, 2);
  const jobId = f.dispatch.createJob('fire_response', target.id, 0, 1);
  f.dispatch.assignWaiting([target], f.facilities, f.vehicles, f.graph, f.pathfinding, (edge) => edge.freeFlowTicks, 1);
  const job = f.dispatch.getJob(jobId)!;
  assert.equal(job.status, 'waiting');
  assert.equal(job.assignedVehicleId, undefined);
});

test('intersection service releases emergency vehicles before older normal traffic while normal jobs remain FIFO', () => {
  const f = serviceFixture();
  // Add a crossing so node 8,7 is an intersection.
  f.roads.placePath([{ x: 8, y: 5 }, { x: 8, y: 6 }, { x: 8, y: 7 }, { x: 8, y: 8 }], 'local', f.treasury);
  f.graph.rebuildIfNeeded(f.roads);
  const node = f.graph.findNodeAt(8, 7)!;
  const incoming = f.graph.outgoingEdges(node.id)[0]!;
  f.intersections.enqueue(node.id, incoming.id, { vehicleId: 'normal-old', travelerWeight: 10, queuedTick: 1, priority: 'normal' });
  f.intersections.enqueue(node.id, incoming.id, { vehicleId: 'emergency-new', travelerWeight: 1, queuedTick: 2, priority: 'emergency' });
  const released = f.intersections.stepNode(f.graph, node.id);
  assert.deepEqual(released, ['emergency-new']);
  f.intersections.removeVehicle('emergency-new');
  f.intersections.removeVehicle('normal-old');
  f.intersections.enqueue(node.id, incoming.id, { vehicleId: 'garbage-old', travelerWeight: 1, queuedTick: 3, priority: 'normal' });
  f.intersections.enqueue(node.id, incoming.id, { vehicleId: 'commuter-new', travelerWeight: 1, queuedTick: 4, priority: 'normal' });
  assert.deepEqual(f.intersections.stepNode(f.graph, node.id).slice(0, 2), ['garbage-old', 'commuter-new']);
});

test('road demolition reroutes or fails a service vehicle without leaving a stale queue entry', () => {
  const f = serviceFixture();
  const target = building('home', 14, 6);
  const jobId = f.dispatch.createJob('fire_response', target.id, 0, 1);
  f.dispatch.assignWaiting([target], f.facilities, f.vehicles, f.graph, f.pathfinding, (edge) => edge.freeFlowTicks, 1);
  assert.equal(f.dispatch.getJob(jobId)?.status, 'responding');
  f.roads.remove(8, 7);
  f.graph.rebuildIfNeeded(f.roads);
  const events = f.vehicles.step(f.graph, f.intersections, f.pathfinding, (edge) => edge.freeFlowTicks, 2);
  f.dispatch.applyVehicleEvents(events, 2);
  assert.equal(f.dispatch.getJob(jobId)?.status, 'waiting');
  assert.equal(f.intersections.queueLength(), 0);
  assert.equal(f.vehicles.listVehicles()[0]?.state, 'idle');
});

function ambulanceFixture(triage = true) {
  const f = serviceFixture();
  f.facilities.restore([{ id: 'service:1', type: 'clinic', department: 'healthcare', x: 3, y: 6 }], {}, 2);
  f.vehicles.syncFleet(f.facilities);
  assert.equal(f.vehicles.availableVehicleIds('service:1').length, 1);
  f.dispatch.setTriage(triage);
  return f;
}

test('a long-waiting medical call eventually gets the only ambulance ahead of newer urgent calls', () => {
  const f = ambulanceFixture();
  const older = building('older', 11, 6);
  const newer = building('newer', 14, 6);
  const oldJob = f.dispatch.createJob('medical_response', older.id, 0, 0.15);
  const newJob = f.dispatch.createJob('medical_response', newer.id, 299, 1);
  f.dispatch.assignWaiting([newer, older], f.facilities, f.vehicles, f.graph, f.pathfinding, (edge) => edge.freeFlowTicks, 300);
  assert.equal(f.dispatch.getJob(oldJob)?.status, 'responding');
  assert.equal(f.dispatch.getJob(newJob)?.status, 'waiting');
  assert.equal(f.vehicles.listVehicles().filter(vehicle => vehicle.currentJobId === oldJob).length, 1);
});

test('fresh medical calls prioritize severity, and an unreachable aged call does not block a reachable one', () => {
  const f = ambulanceFixture();
  const older = building('older', 11, 6);
  const urgent = building('urgent', 14, 6);
  const oldJob = f.dispatch.createJob('medical_response', older.id, 290, 0.20);
  const urgentJob = f.dispatch.createJob('medical_response', urgent.id, 299, 0.85);
  const isolated = building('isolated', 22, 2);
  const isolatedJob = f.dispatch.createJob('medical_response', isolated.id, 0, 0.10);
  f.dispatch.assignWaiting([older, isolated, urgent], f.facilities, f.vehicles, f.graph, f.pathfinding, (edge) => edge.freeFlowTicks, 300);
  assert.equal(f.dispatch.getJob(isolatedJob)?.status, 'waiting');
  assert.equal(f.dispatch.getJob(oldJob)?.status, 'waiting');
  assert.equal(f.dispatch.getJob(urgentJob)?.status, 'responding');
});

test('medical age boost leaves legacy job order and nonmedical severity intact', () => {
  const older = building('older', 11, 6);
  const newer = building('newer', 14, 6);
  const legacy = ambulanceFixture(false);
  const first = legacy.dispatch.createJob('medical_response', newer.id, 299, 0.15);
  const second = legacy.dispatch.createJob('medical_response', older.id, 0, 1);
  legacy.dispatch.assignWaiting([older, newer], legacy.facilities, legacy.vehicles, legacy.graph, legacy.pathfinding, (edge) => edge.freeFlowTicks, 300);
  assert.equal(legacy.dispatch.getJob(first)?.status, 'responding');
  assert.equal(legacy.dispatch.getJob(second)?.status, 'waiting');

  const fire = serviceFixture();
  fire.dispatch.setTriage(true);
  const oldFire = fire.dispatch.createJob('fire_response', older.id, 0, 0.1);
  const newFire = fire.dispatch.createJob('fire_response', newer.id, 299, 0.9);
  const reserveFire = fire.dispatch.createJob('fire_response', newer.id, 299, 0.8);
  fire.dispatch.assignWaiting([older, newer], fire.facilities, fire.vehicles, fire.graph, fire.pathfinding, (edge) => edge.freeFlowTicks, 300);
  assert.equal(fire.dispatch.getJob(newFire)?.status, 'responding');
  assert.equal(fire.dispatch.getJob(reserveFire)?.status, 'responding');
  assert.equal(fire.dispatch.getJob(oldFire)?.status, 'waiting');
});

test('a pre-dispatch save reload selects the same aged call and retains the other call', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 137, startingFunds: 500_000 });
  assert.equal(core.buildRoad(Array.from({ length: 16 }, (_, x) => ({ x: x + 2, y: 7 })), 'collector').ok, true);
  assert.equal(core.paintZone([{ x: 11, y: 6 }, { x: 14, y: 6 }], 'residential').painted, 2);
  assert.equal(core.placeServiceFacility('clinic', 3, 6).ok, true);
  const homes = core.lots.list().map(lot => ({
    ...building(`building:${lot.id}`, lot.x, lot.y),
    lotId: lot.id,
    definitionId: 'residential_cottage',
  }));
  core.buildings.restore(homes);
  core.clock.restore(300, 0);
  const old = homes.find(home => home.x === 11)!;
  const urgent = homes.find(home => home.x === 14)!;
  const priorIncident = core.incidents.createIncident('medical', old, 0.2, 0, core.serviceDispatch);
  const freshIncident = core.incidents.createIncident('medical', urgent, 1, 300, core.serviceDispatch);
  const snapshot = serializeCore(core);
  const reloaded = hydrateCore(structuredClone(snapshot));
  // The live service dispatcher runs at the ten-tick service cadence.
  core.step(10);
  reloaded.step(10);
  const jobs = reloaded.serviceDispatch.listJobs();
  const oldJob = reloaded.incidents.listIncidents().find(item => item.id === priorIncident)?.serviceJobId;
  const newJob = reloaded.incidents.listIncidents().find(item => item.id === freshIncident)?.serviceJobId;
  assert.equal(jobs.find(job => job.id === oldJob)?.status, 'responding');
  assert.equal(jobs.find(job => job.id === newJob)?.status, 'waiting');
  assert.deepEqual(jobs, core.serviceDispatch.listJobs());
  assert.deepEqual(serializeCore(reloaded), serializeCore(core));
});

test("CIV-03 local station wins over a closer other-district engine", () => {
  const f = serviceFixture();
  f.dispatch.setFireDistrictResolver((x) => (x === 13 ? "east" : "west"));
  f.facilities.restore(
    [
      { id: "service:1", type: "fire_station", department: "fire", x: 3, y: 6 },
      {
        id: "service:2",
        type: "fire_station",
        department: "fire",
        x: 13,
        y: 6,
      },
    ],
    {},
    3,
  );
  f.vehicles.syncFleet(f.facilities);
  const target = building("home", 16, 6);
  const job = f.dispatch.createJob("fire_response", target.id, 0, 1);
  f.dispatch.assignWaiting(
    [target],
    f.facilities,
    f.vehicles,
    f.graph,
    f.pathfinding,
    (edge) => edge.freeFlowTicks,
    30,
  );
  assert.equal(f.dispatch.getJob(job)?.assignedFacilityId, "service:1");
});

test("CIV-03 local station wins over a closer unclassified engine", () => {
  const f = serviceFixture();
  f.dispatch.setFireDistrictResolver((x) => (x === 13 ? null : "west"));
  f.facilities.restore(
    [
      { id: "service:1", type: "fire_station", department: "fire", x: 3, y: 6 },
      {
        id: "service:2",
        type: "fire_station",
        department: "fire",
        x: 13,
        y: 6,
      },
    ],
    {},
    3,
  );
  f.vehicles.syncFleet(f.facilities);
  const target = building("home", 16, 6);
  const job = f.dispatch.createJob("fire_response", target.id, 0, 1);
  f.dispatch.assignWaiting(
    [target],
    f.facilities,
    f.vehicles,
    f.graph,
    f.pathfinding,
    (edge) => edge.freeFlowTicks,
    30,
  );
  assert.equal(f.dispatch.getJob(job)?.assignedFacilityId, "service:1");
});

test("CIV-03 mutual aid protects reserves until a fire ages or is urgent", () => {
  for (const severity of [0.5, 0.8]) {
    const f = serviceFixture();
    f.dispatch.setFireDistrictResolver((x) => (x < 10 ? "west" : "east"));
    const target = building("home", 14, 6);
    const job = f.dispatch.createJob("fire_response", target.id, 0, severity);
    const assign = (tick: number) =>
      f.dispatch.assignWaiting(
        [target],
        f.facilities,
        f.vehicles,
        f.graph,
        f.pathfinding,
        (edge) => edge.freeFlowTicks,
        tick,
      );
    assign(19);
    assert.equal(
      f.dispatch.getJob(job)?.status,
      severity < 0.8 ? "waiting" : "responding",
    );
    assign(20);
    assert.equal(f.dispatch.getJob(job)?.status, "responding");
    assert.equal(f.dispatch.getJob(job)?.assignedFacilityId, "service:1");
  }
});

/** A city whose fire engine waits at a junction on its way to a call, with more than one way there. */
function cityWithQueuedEngine() {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 1_000_000 });
  const line = (from: number, to: number, at: (step: number) => { x: number; y: number }) =>
    core.buildRoad(Array.from({ length: to - from + 1 }, (_, step) => at(from + step)), 'local');
  for (const y of [3, 7]) assert.equal(line(2, 18, (x) => ({ x, y })).ok, true);
  for (const x of [2, 8, 12, 18]) assert.equal(line(3, 7, (y) => ({ x, y })).ok, true);
  assert.equal(core.placeServiceFacility('fire_station', 3, 8).ok, true);
  const home: Building = { ...building('building:lot:17,8', 17, 8), lotId: 'lot:17,8', definitionId: 'residential_small' };
  core.buildings.restore([home]);
  core.incidents.createIncident('fire', home, 0.5, core.clock.tick, core.serviceDispatch);

  const queued = () => core.serviceVehicles.listVehicles().find((vehicle) => vehicle.queuedNodeId);
  for (let step = 0; step < 200 && !queued(); step++) core.step(1);
  const engine = queued();
  assert.ok(engine, 'the fire engine waits at a junction');
  return { core, engine };
}

test('a responder that a closed street sends another way leaves its queue, so the save still loads', () => {
  const { core, engine } = cityWithQueuedEngine();
  const next = core.transportationGraph.getEdge(engine.edgeIds[engine.currentEdgeIndex + 1]!)!;
  const streets = core.transportation3R;
  const segment = streets.networkSnapshot().carriageways.find(({ id }) => id === streets.carriagewayIdForLegacyEdge(next.id))!.segmentId;
  const { currentTick, incidents } = streets.incidents.snapshot();
  streets.incidents.restore({
    currentTick,
    incidents: [...incidents, {
      id: `crash:${core.clock.tick}:${segment}:severe`, kind: 'crash', segmentId: segment, laneIds: [],
      startTick: core.clock.tick, endTick: core.clock.tick + 200, capacityMultiplier: 0,
      traversalPenaltyTicks: 0, requiredResponse: 'none',
    }],
  });
  core.step(1);

  const rerouted = core.serviceVehicles.getVehicle(engine.id)!;
  assert.equal(rerouted.edgeIds.includes(next.id), false);
  assert.equal(rerouted.queuedNodeId, undefined);
  const waiting = Object.values(core.intersections.snapshot()).flat().flatMap(({ entries }) => entries);
  assert.equal(waiting.some(({ vehicleId }) => vehicleId === engine.id), false);
  assert.doesNotThrow(() => hydrateCore(serializeCore(core)));
});

test('a failed road removal puts a queued responder back exactly as it was', () => {
  const { core, engine } = cityWithQueuedEngine();
  const onRoute = engine.edgeIds.slice(engine.currentEdgeIndex + 1).map((id) => core.transportationGraph.getNode(core.transportationGraph.getEdge(id)!.to)!);
  const target = onRoute.find(({ x }) => x === 14)!;
  core.rebuildCadastreFromLegacyState = () => {
    throw new Error('the parcels are protected');
  };
  const before = structuredClone(serializeCore(core));
  assert.throws(() => core.bulldozeAt(target.x, target.y), /the parcels are protected/);
  assert.deepEqual(serializeCore(core), before);
});
