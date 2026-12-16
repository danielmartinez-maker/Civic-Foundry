import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { SimulationClock } from '../src/simulation/core/SimulationClock.ts';
import { SimulationKernel } from '../src/simulation/kernel/SimulationKernel.ts';
import type { KernelStepContext } from '../src/simulation/kernel/KernelTypes.ts';
import { IntersectionSystem } from '../src/simulation/traffic/IntersectionSystem.ts';
import { TransportationGraph } from '../src/simulation/traffic/TransportationGraph.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { TransitPanelController } from '../src/ui/TransitPanel.ts';
import { serializeCoreV6, hydrateCoreV6, type SaveV6 } from '../src/save/saveV6.ts';
import { serializeCore as serializeLegacy, hydrateCore as hydrateLegacy } from '../src/save/saveLegacy.ts';
import { serializeCore as serializeCurrent, hydrateCore as hydrateCurrent } from '../src/save/save.ts';
import { BUILDING_DEFINITIONS } from '../src/data/buildings.ts';
import type { Firm } from '../src/simulation/economy/FirmSystem.ts';

function flatTerrain(width = 12, height = 8): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  return new TerrainGrid(width, height, cells);
}

function roadGraph(): { graph: TransportationGraph; roads: RoadSystem } {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(100_000);
  const roads = new RoadSystem(terrain);
  roads.placePath([{ x: 2, y: 3 }, { x: 3, y: 3 }, { x: 4, y: 3 }, { x: 5, y: 3 }], 'collector', treasury);
  roads.placePath([{ x: 4, y: 2 }, { x: 4, y: 3 }, { x: 4, y: 4 }], 'local', treasury);
  const graph = new TransportationGraph();
  graph.rebuildIfNeeded(roads);
  return { graph, roads };
}

test('intersection snapshots preserve durable released travelers until acknowledged', () => {
  const { graph } = roadGraph();
  const node = graph.findNodeAt(4, 3)!;
  const incoming = graph.outgoingEdges(node.id)[0]!;
  const original = new IntersectionSystem();
  original.enqueue(node.id, incoming.id, { vehicleId: 'vehicle:pending', travelerWeight: 1, queuedTick: 1 });
  assert.deepEqual(original.stepNode(graph, node.id, 2), ['vehicle:pending']);
  const restored = new IntersectionSystem();
  restored.restore(original.snapshot());
  assert.deepEqual(restored.stepNode(graph, node.id, 3), ['vehicle:pending']);
  restored.removeVehicle('vehicle:pending');
  assert.deepEqual(restored.stepNode(graph, node.id, 4), []);
});

test('legacy hydration cannot leave a queued traffic vehicle permanently orphaned from intersection state', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 13 });
  core.buildRoad([{ x: 2, y: 3 }, { x: 3, y: 3 }, { x: 4, y: 3 }], 'collector');
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const edge = core.transportationGraph.edges[0]!;
  const save = structuredClone(serializeLegacy(core));
  save.traffic.vehicles.push({
    id: 'vehicle:corrupt', tripId: 'trip:corrupt', purpose: 'commute', travelerWeight: 1,
    originBuildingId: 'origin', destinationBuildingId: 'destination', edgeIds: [edge.id], currentEdgeIndex: 0,
    edgeProgressTicks: 0, departureTick: 0, accumulatedDelayTicks: 0, freeFlowTicks: edge.freeFlowTicks,
    status: 'queued', queuedNodeId: edge.to,
  });
  const restored = hydrateLegacy(save);
  assert.ok(restored.traffic.getVehicle('vehicle:corrupt'));
  restored.step();
  assert.equal(restored.traffic.getVehicle('vehicle:corrupt'), undefined);
  assert.equal(restored.traffic.failedTrips, 1);
});

test('V6 hydration rejects a live firm that references a missing building', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 19 });
  const base = structuredClone(serializeCoreV6(core));
  const fakeFirm: Firm = {
    id: 'firm:corrupt', buildingId: 'building:missing', zone: 'commercial', archetype: 'retail_local', status: 'operating',
    jobCapacity: 8, filledJobs: 1, vacancies: 7, productivity: 1, cashHealth: 1,
    consecutiveLossCycles: 0, consecutiveRecoveryCycles: 0, formationTick: 0, lastOperatingMargin: 0,
  };
  const corrupt = {
    ...base,
    economyDomain: { ...base.economyDomain, firms: { ...base.economyDomain.firms, firms: [...base.economyDomain.firms.firms, fakeFirm] } },
  } satisfies SaveV6;
  assert.throws(() => hydrateCoreV6(corrupt), /economy firm building reference/i);
});

test('V6 hydration rejects a financial row that references a missing firm', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 20 });
  const base = structuredClone(serializeCoreV6(core));
  const corrupt = {
    ...base,
    economyDomain: {
      ...base.economyDomain,
      financials: [...base.economyDomain.financials, {
        firmId: 'firm:missing-financial',
        values: { revenue: 0, inputCost: 0, wageCost: 0, utilityCost: 0, taxCost: 0, logisticsCost: 0, shortagePenalty: 0, operatingMargin: 0 },
      }],
    },
  } satisfies SaveV6;
  assert.throws(() => hydrateCoreV6(corrupt), /economy financial firm reference/i);
});

test('transit line configuration validates the full patch before mutating any field', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 23 });
  const controller = new TransitPanelController(core);
  const lineId = controller.createLine('bus', 'Atomic');
  const beforeLine = core.transit.getLine(lineId)!;
  const beforeFleet = core.mobility.operations.snapshotLine(lineId).fleetLimit;
  const result = controller.applyLineConfig(lineId, { headwayTicks: 200, fare: 3.25, fleetLimit: 9, enabled: true });
  assert.equal(result.ok, false);
  const afterLine = core.transit.getLine(lineId)!;
  assert.equal(afterLine.headwayTicks, beforeLine.headwayTicks);
  assert.equal(afterLine.fare, beforeLine.fare);
  assert.equal(afterLine.enabled, beforeLine.enabled);
  assert.equal(core.mobility.operations.snapshotLine(lineId).fleetLimit, beforeFleet);
});

test('HTML escaping neutralizes user-controlled transit names', async () => {
  const modulePath = '../src/ui/escapeHtml.ts';
  const module = await import(modulePath) as { escapeHtml(value: string): string };
  assert.equal(module.escapeHtml(`<img src=x onerror="boom()"> O'Reilly & Co.`), '&lt;img src=x onerror=&quot;boom()&quot;&gt; O&#39;Reilly &amp; Co.');
});

test('GameApp retains historical save slots and derives its save version labels from the save object', async () => {
  const source = await readFile(new URL('../src/app/GameApp.ts', import.meta.url), 'utf8');
  assert.match(source, /civic-foundry-save-v7/);
  assert.match(source, /civic-foundry-save-v6/);
  assert.match(source, /formatSaveTitle\(serializeCore\(this\.core\)\.saveVersion\)/);
  assert.match(source, /formatSavedMessage\(saved\.saveVersion/);
  assert.match(source, /formatLoadedMessage\(loadedSaveVersion/);
  assert.doesNotMatch(source, /Saved V\d|Loaded V\d|Save V\d+ format/);
});

test('save flash messages are formatted from the save version they describe', async () => {
  const module = await import('../src/ui/Hud.ts') as {
    formatSavedMessage?: (saveVersion: number, tick: number) => string;
    formatLoadedMessage?: (saveVersion: number, tick: number) => string;
    formatSaveTitle?: (saveVersion: number) => string;
  };
  assert.equal(typeof module.formatSavedMessage, 'function');
  assert.equal(typeof module.formatLoadedMessage, 'function');
  assert.equal(typeof module.formatSaveTitle, 'function');
  const { formatSavedMessage, formatLoadedMessage, formatSaveTitle } = module as {
    formatSavedMessage: (saveVersion: number, tick: number) => string;
    formatLoadedMessage: (saveVersion: number, tick: number) => string;
    formatSaveTitle: (saveVersion: number) => string;
  };
  // Arbitrary versions prove the label follows its input, not a hard-coded current version.
  assert.equal(formatSavedMessage(7, 42), 'Saved V7 at tick 42.');
  assert.equal(formatLoadedMessage(11, 42), 'Loaded V11 at tick 42.');
  assert.equal(formatSaveTitle(99), 'Save city (Save V99 format)');
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 23 });
  const saved = serializeCurrent(core);
  assert.equal(formatSavedMessage(saved.saveVersion, core.clock.tick), `Saved V${saved.saveVersion} at tick ${core.clock.tick}.`);
});

test('fatal kernel tick errors put the kernel into fail-stop mode instead of allowing continued mutation', () => {
  const clock = new SimulationClock();
  const kernel = new SimulationKernel({ clock, seed: 31 });
  let mutations = 0;
  kernel.registerSystem({
    id: 'faulting-system', reads: [], writes: ['state'], cadence: { every: 1 },
    execute: () => { mutations++; throw new Error('fatal tick'); },
  });
  assert.throws(() => kernel.step(), /fatal tick/);
  assert.equal(mutations, 1);
  assert.throws(() => kernel.step(), /faulted/i);
  assert.equal(mutations, 1);
});

test('terrain dimensions must be finite positive integers', () => {
  const cell: TerrainCell = { elevation: 0.5, water: false, buildable: true, biome: 'grass' };
  assert.throws(() => new TerrainGrid(2.5, 2, Array.from({ length: 5 }, () => cell)), /invalid terrain dimensions/);
  assert.throws(() => TerrainGrid.generate(Number.POSITIVE_INFINITY, 2, 1), /invalid terrain dimensions/);
});

test('lint is an independent source-quality gate rather than a duplicate typecheck command', async () => {
  const raw = await readFile(new URL('../package.json', import.meta.url), 'utf8');
  const pkg = JSON.parse(raw) as { scripts: Record<string, string> };
  assert.ok(pkg.scripts.lint);
  assert.notEqual(pkg.scripts.lint, pkg.scripts.typecheck);
});

test('an immediate save after bulldozing an incident target sanitizes orphaned service state', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 41 });
  const building = {
    id: 'building:lot:test', lotId: 'lot:test', x: 6, y: 4, zone: 'residential' as const,
    definitionId: BUILDING_DEFINITIONS.residential.id, status: 'occupied' as const,
    constructionStartedTick: 0, completionTick: 0,
  };
  core.buildings.restore([building]);
  const incidentId = core.incidents.createIncident('fire', building, 0.8, core.clock.tick, core.serviceDispatch);
  const incident = core.incidents.getIncident(incidentId)!;
  core.wasteCollection.restore([
    { buildingId: building.id, currentCollectibleWaste: 8, wasteGenerationRate: 1, lastCollectionTick: 0, missedCollectionCount: 0 },
  ], 0, 0, [], [[building.id, incident.serviceJobId]]);

  assert.equal(core.bulldozeAt(building.x, building.y).ok, true);
  const saved = serializeCurrent(core);
  assert.ok(!saved.services.jobs.some((job) => job.targetBuildingId === building.id));
  assert.ok(!saved.services.incidents.some((item) => item.targetBuildingId === building.id));
  assert.ok(!saved.services.waste.buildings.some((state) => state.buildingId === building.id));
  const restored = hydrateCurrent(structuredClone(saved));
  assert.equal(restored.buildings.getById(building.id), undefined);
});

// --- Whole-city soak -------------------------------------------------------
// A fixed-seed, fully scripted sequence of player actions (the same public
// SimulationCore APIs the UI drives) over several thousand ticks. After every
// mutation the core is serialized and hydrated before the next step: the
// restored core must deep-equal the source save and then continue identically
// for a window of ticks. This is the shape of the bugs this suite exists to
// keep out: saves unloadable right after a mutation, divergence after
// save/load, rollback leaks, and invariant throws in normal play.

const SOAK_SEED = 20261215;
const SOAK_CONTINUE_TICKS = 10;
const SOAK_FINAL_TICK = 3200;

function soakTerrain(): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: 22 * 14 }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  return new TerrainGrid(22, 14, cells);
}

function assertSoakCheckpoint(core: SimulationCore, label: string, continueTicks: number): void {
  const saved = serializeCurrent(core);
  const restored = hydrateCurrent(structuredClone(saved));
  assert.deepEqual(serializeCurrent(restored), saved, `${label}: a save taken right after the mutation must round-trip`);
  if (continueTicks > 0) {
    core.step(continueTicks);
    restored.step(continueTicks);
    assert.deepEqual(serializeCurrent(restored), serializeCurrent(core), `${label}: the restored core must continue identically`);
  }
}

function stepSoakTo(core: SimulationCore, targetTick: number): void {
  assert.ok(targetTick >= core.clock.tick, `soak target tick ${targetTick} is behind tick ${core.clock.tick}`);
  while (core.clock.tick < targetTick) core.step(Math.min(100, targetTick - core.clock.tick));
}

function assertAllKernelInvariants(core: SimulationCore): void {
  const invariants = core.kernel.invariants.list();
  assert.ok(invariants.length > 0, 'expected the kernel to have registered invariants');
  const context: KernelStepContext = {
    tick: core.clock.tick,
    commands: core.kernel.commands,
    events: core.kernel.events,
    random: core.kernel.random,
    snapshots: core.kernel.snapshots,
  };
  for (const invariant of invariants) {
    try {
      invariant.check(context);
    } catch (error) {
      assert.fail(`kernel invariant ${invariant.id} failed at tick ${core.clock.tick}: ${error instanceof Error ? error.message : String(error)}`);
    }
  }
}

const SOAK_SIGNAL_TIMING = {
  cycleTicks: 40, horizontalThroughTicks: 15, horizontalLeftTicks: 5,
  verticalThroughTicks: 15, verticalLeftTicks: 5, phaseOffsetTicks: 3,
};
const SOAK_SIGNAL_TIMING_ALT = {
  cycleTicks: 60, horizontalThroughTicks: 25, horizontalLeftTicks: 5,
  verticalThroughTicks: 20, verticalLeftTicks: 10, phaseOffsetTicks: 7,
};

/** Builds the soak city through player actions only; checkpoints after each mutation when asked. */
function buildSoakCity(
  core: SimulationCore,
  onCheckpoint?: (label: string, continueTicks: number) => void,
): Readonly<{ lineId: string; extraStopId: string }> {
  const checkpoint = (label: string, continueTicks: number = SOAK_CONTINUE_TICKS): void => onCheckpoint?.(label, continueTicks);

  assert.equal(core.buildRoad(Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 7 })), 'collector').ok, true, 'collector spine');
  checkpoint('collector spine built');
  assert.equal(core.buildRoad(Array.from({ length: 9 }, (_, i) => ({ x: 8, y: i + 3 })), 'local').ok, true, 'cross street');
  checkpoint('cross street built');
  assert.equal(core.paintZone([{ x: 3, y: 6 }, { x: 5, y: 6 }, { x: 7, y: 6 }, { x: 9, y: 6 }], 'residential').painted, 4, 'residential lots');
  checkpoint('residential zones painted');
  assert.equal(core.paintZone([{ x: 11, y: 6 }, { x: 13, y: 6 }], 'commercial').painted, 2, 'commercial lots');
  checkpoint('commercial zones painted');
  assert.equal(core.paintZone([{ x: 15, y: 6 }, { x: 17, y: 6 }], 'industrial').painted, 2, 'industrial lots');
  checkpoint('industrial zones painted');
  assert.equal(core.placeUtility('power', 4, 8).ok, true, 'power utility');
  checkpoint('power utility placed');
  assert.equal(core.placeUtility('water', 9, 8).ok, true, 'water utility');
  checkpoint('water utility placed');
  assert.equal(core.placeUtility('landfill', 13, 8).ok, true, 'landfill utility');
  checkpoint('landfill utility placed');
  assert.equal(core.placeServiceFacility('fire_station', 15, 8).ok, true, 'fire station');
  checkpoint('fire station placed');
  assert.equal(core.placeServiceFacility('police_station', 6, 8).ok, true, 'police station');
  checkpoint('police station placed');
  assert.equal(core.placeServiceFacility('clinic', 16, 8).ok, true, 'clinic');
  checkpoint('clinic placed');

  const stopA = core.transit.placeStop('surface_stop', 3, 8, core.treasury);
  assert.equal(stopA.ok, true, 'transit stop A');
  checkpoint('transit stop A placed');
  const stopB = core.transit.placeStop('surface_stop', 18, 8, core.treasury);
  assert.equal(stopB.ok, true, 'transit stop B');
  checkpoint('transit stop B placed');
  const extraStop = core.transit.placeStop('surface_stop', 2, 8, core.treasury);
  assert.equal(extraStop.ok, true, 'extra transit stop');
  checkpoint('extra transit stop placed');

  const lineId = core.transit.createLine('bus', 'Soak Line');
  checkpoint('transit line created', 5);
  assert.equal(core.transit.setLineStops(lineId, [stopA.id!, stopB.id!]).ok, true, 'transit line stops');
  checkpoint('transit line stops set', 5);
  core.transit.setHeadway(lineId, 25);
  core.transit.setFare(lineId, 1.5);
  assert.equal(core.transit.setEnabled(lineId, true), true, 'transit line enabled');
  checkpoint('transit line enabled');

  assert.equal(core.placeTransitDepot('bus_depot', 12, 8).ok, true, 'bus depot');
  checkpoint('bus depot placed');
  assert.deepEqual(core.setIntersectionControl(8, 7, 'signal'), { ok: true }, 'signal control');
  checkpoint('intersection set to signal');
  assert.deepEqual(core.setIntersectionSignalTiming(8, 7, SOAK_SIGNAL_TIMING), { ok: true }, 'signal timing');
  checkpoint('signal timing set');
  core.setParkingMeterRate(1.75);
  checkpoint('parking meter rate set');

  return Object.freeze({ lineId, extraStopId: extraStop.id! });
}

function soakEdgeCells(edgeId: string): readonly [{ x: number; y: number }, { x: number; y: number }] | null {
  const match = /^e:n:(-?\d+),(-?\d+)>n:(-?\d+),(-?\d+)$/.exec(edgeId);
  return match ? [{ x: Number(match[1]), y: Number(match[2]) }, { x: Number(match[3]), y: Number(match[4]) }] : null;
}

/** Bulldozes a road cell named by a moving traffic or transit vehicle's remaining route. */
function bulldozeRoadUnderMovingTraffic(core: SimulationCore): Readonly<{ description: string; x: number; y: number; roadType: string }> {
  for (let attempt = 0; attempt <= 600; attempt++) {
    const routes: readonly Readonly<{ description: string; edgeIds: readonly string[] }>[] = [
      ...core.traffic.activeVehicles.map((vehicle) => ({
        description: `traffic vehicle ${vehicle.id}`,
        edgeIds: vehicle.edgeIds.slice(vehicle.currentEdgeIndex),
      })),
      ...core.mobility.vehicles.listVehicles()
        .filter((vehicle) => vehicle.state === 'moving')
        .map((vehicle) => ({
          description: `transit vehicle ${vehicle.id}`,
          edgeIds: vehicle.roadEdgeIds.slice(vehicle.currentRoadEdgeIndex),
        })),
    ];
    for (const route of routes) {
      for (const edgeId of route.edgeIds) {
        for (const cell of soakEdgeCells(edgeId) ?? []) {
          const roadType = core.roads.get(cell.x, cell.y)?.type ?? 'local';
          const result = core.bulldozeAt(cell.x, cell.y);
          if (result.ok && result.kind === 'road') return Object.freeze({ description: route.description, ...cell, roadType });
        }
      }
    }
    if (attempt < 600) core.step(1);
  }
  assert.fail('soak fixture never produced a moving vehicle whose road cell could be bulldozed');
}

function runWholeCitySoak(seed: number): string {
  const core = new SimulationCore({ terrain: soakTerrain(), startingFunds: 1_000_000, seed });
  const checkpoint = (label: string, continueTicks: number): void => assertSoakCheckpoint(core, label, continueTicks);
  const { extraStopId } = buildSoakCity(core, checkpoint);

  stepSoakTo(core, 700);

  assert.equal(core.buildRoad(Array.from({ length: 5 }, (_, i) => ({ x: 19, y: 7 + i })), 'local').ok, true, 'branch road');
  checkpoint('branch road built', 20);
  const lotsBefore = core.lots.list().length;
  assert.equal(core.paintZone([{ x: 18, y: 10 }, { x: 20, y: 10 }], 'industrial').painted, 2, 'new industrial lots');
  assert.equal(core.lots.list().length, lotsBefore + 2, 'painting the branch lots places two lots');
  checkpoint('new lots placed', 20);
  assert.equal(core.placeServiceFacility('elementary_school', 11, 8).ok, true, 'school');
  checkpoint('school placed', 20);
  assert.deepEqual(core.setIntersectionControl(8, 7, 'stop'), { ok: true }, 'control to stop');
  checkpoint('intersection set to stop', 20);
  core.setParkingMeterRate(0.5);
  checkpoint('parking meter rate lowered', 20);

  stepSoakTo(core, 1400);

  assert.deepEqual(core.setIntersectionControl(8, 7, 'signal'), { ok: true }, 'control back to signal');
  checkpoint('intersection set back to signal', 20);
  assert.deepEqual(core.setIntersectionSignalTiming(8, 7, SOAK_SIGNAL_TIMING_ALT), { ok: true }, 'alternate signal timing');
  checkpoint('alternate signal timing set', 20);
  core.setParkingMeterRate(3);
  checkpoint('parking meter rate raised', 20);

  const demolished = bulldozeRoadUnderMovingTraffic(core);
  checkpoint(`road bulldozed under ${demolished.description}`, 30);
  assert.equal(core.buildRoad([{ x: demolished.x, y: demolished.y }], demolished.roadType === 'collector' ? 'collector' : 'local').ok, true, 'demolished road rebuilt');
  checkpoint('demolished road rebuilt', 30);

  stepSoakTo(core, 2100);
  assert.ok(core.buildings.occupied().length > 0, 'soak city must have an occupied building to bulldoze under traffic');

  const buildingVictim = [...core.buildings.occupied()].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))[0]!;
  const buildingResult = core.bulldozeAt(buildingVictim.x, buildingVictim.y);
  assert.equal(buildingResult.ok && buildingResult.kind === 'building', true, `bulldozing occupied building ${buildingVictim.id}`);
  checkpoint('occupied building bulldozed', 30);

  const removableLot = core.lots.list()
    .filter((lot) => !core.buildings.getAt(lot.x, lot.y))
    .sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))[0];
  assert.ok(removableLot, 'soak city must have an unbuilt lot to remove');
  const lotsBeforeRemoval = core.lots.list().length;
  const lotResult = core.bulldozeAt(removableLot.x, removableLot.y);
  assert.equal(lotResult.ok && lotResult.kind === 'zone', true, `removing lot ${removableLot.id}`);
  assert.equal(core.lots.list().length, lotsBeforeRemoval - 1, 'bulldozing the zone cell removes its lot');
  checkpoint('lot removed', 30);

  assert.equal(core.transit.removeStop(extraStopId), true, 'extra transit stop removed');
  assert.equal(core.transit.getStop(extraStopId), undefined, 'removed stop is gone');
  checkpoint('transit stop removed', 30);

  assert.deepEqual(core.setIntersectionSignalTiming(8, 7, null), { ok: true }, 'signal timing cleared');
  checkpoint('signal timing cleared', 20);
  assert.deepEqual(core.setIntersectionControl(8, 7, 'stop'), { ok: true }, 'control to stop at end');
  checkpoint('intersection set to stop at end', 20);

  stepSoakTo(core, SOAK_FINAL_TICK);
  assert.equal(core.clock.tick, SOAK_FINAL_TICK);
  assert.ok(core.population.population > 0, 'soak city must still have residents at the end');
  assert.ok(core.buildings.occupied().length > 0, 'soak city must still have occupied buildings at the end');
  assertAllKernelInvariants(core);
  return JSON.stringify(serializeCurrent(core));
}

test('whole-city soak: save-after-mutation round-trips, invariants hold, and two runs are byte-identical', () => {
  const first = runWholeCitySoak(SOAK_SEED);
  const second = runWholeCitySoak(SOAK_SEED);
  assert.equal(second.length, first.length, 'independent soak runs must serialize to the same length');
  assert.equal(
    createHash('sha256').update(second).digest('hex'),
    createHash('sha256').update(first).digest('hex'),
    'independent soak runs from the same seed must produce byte-identical serializeCore output',
  );
});

test('whole-city soak: a late failure in the tick after mutations rolls back fully and continues like the twin', () => {
  const core = new SimulationCore({ terrain: soakTerrain(), startingFunds: 1_000_000, seed: SOAK_SEED });
  buildSoakCity(core);
  stepSoakTo(core, 175);

  const twin = new SimulationCore({ terrain: soakTerrain(), startingFunds: 1_000_000, seed: SOAK_SEED });
  buildSoakCity(twin);
  stepSoakTo(twin, 175);
  assert.deepEqual(serializeCurrent(twin), serializeCurrent(core), 'twins start identical');

  // The failing tick (176) is a civic-shift tick, and the shift runs before
  // incidents.advance inside the legacy tick, so the at-failure capture proves
  // the rollback below is not vacuous.
  const mutate = (target: SimulationCore): void => {
    target.setParkingMeterRate(2.25);
    assert.deepEqual(target.setIntersectionSignalTiming(8, 7, SOAK_SIGNAL_TIMING_ALT), { ok: true });
  };
  mutate(core);
  mutate(twin);
  assert.deepEqual(serializeCurrent(twin), serializeCurrent(core), 'twins identical after the mutations');

  const before = serializeCurrent(core);
  const beforeTick = core.clock.tick;
  const beforeShiftTick = core.civicInstitutions.snapshot().lastShiftTick;
  let tickAtFailure = -1;
  let shiftTickAtFailure = -1;
  const originalAdvance = core.incidents.advance.bind(core.incidents);
  core.incidents.advance = (...args: Parameters<typeof core.incidents.advance>) => {
    originalAdvance(...args);
    tickAtFailure = core.clock.tick;
    shiftTickAtFailure = core.civicInstitutions.snapshot().lastShiftTick;
    throw new Error('forced late failure after soak mutations');
  };
  assert.throws(() => core.step(1), /forced late failure after soak mutations/);
  core.incidents.advance = originalAdvance;

  assert.equal(tickAtFailure, beforeTick + 1, 'the failing tick began');
  assert.equal(shiftTickAtFailure, tickAtFailure, 'the civic shift of the failing tick ran before the failure');
  assert.ok(shiftTickAtFailure > beforeShiftTick, 'civic state changed during the failing tick');
  assert.equal(core.clock.tick, beforeTick, 'clock rolled back');
  assert.deepEqual(serializeCurrent(core), before, 'the failed tick rolls back every mutation of the tick');
  assert.throws(() => core.step(1), /faulted/i, 'the kernel stays fail-stop after the rollback');

  // The faulted core cannot step again, so continuation runs on a core hydrated
  // from the rolled-back state; it must match the uninterrupted twin exactly.
  const continued = hydrateCurrent(structuredClone(serializeCurrent(core)));
  twin.step(1);
  continued.step(1);
  assert.deepEqual(serializeCurrent(continued), serializeCurrent(twin), 'the tick after rollback matches the twin');
  twin.step(30);
  continued.step(30);
  assert.deepEqual(serializeCurrent(continued), serializeCurrent(twin), 'continuation after rollback matches the twin');
});

test('save taken immediately after enabling a transit line continues identically', () => {
  const core = new SimulationCore({ terrain: flatTerrain(16, 8), startingFunds: 1_000_000, seed: 99 });
  assert.equal(core.buildRoad(Array.from({ length: 14 }, (_, i) => ({ x: i + 1, y: 3 })), 'collector').ok, true);
  const stopA = core.transit.placeStop('surface_stop', 2, 2, core.treasury).id!;
  const stopB = core.transit.placeStop('surface_stop', 12, 2, core.treasury).id!;
  const lineId = core.transit.createLine('bus', 'Mini');
  assert.equal(core.transit.setLineStops(lineId, [stopA, stopB]).ok, true);
  core.transit.setHeadway(lineId, 25);
  core.step(3);
  assert.equal(core.transit.setEnabled(lineId, true), true);

  const saved = serializeCurrent(core);
  const restored = hydrateCurrent(structuredClone(saved));
  assert.deepEqual(serializeCurrent(restored), saved, 'immediate round-trip');
  core.step(30);
  restored.step(30);
  // Hash comparison keeps any failure output readable.
  assert.equal(
    createHash('sha256').update(JSON.stringify(serializeCurrent(restored))).digest('hex'),
    createHash('sha256').update(JSON.stringify(serializeCurrent(core))).digest('hex'),
    'continuation after save/load',
  );
});

function miniTransitCore(): { core: SimulationCore; lineId: string } {
  const core = new SimulationCore({ terrain: flatTerrain(16, 8), startingFunds: 1_000_000, seed: 99 });
  assert.equal(core.buildRoad(Array.from({ length: 14 }, (_, i) => ({ x: i + 1, y: 3 })), 'collector').ok, true);
  const stopA = core.transit.placeStop('surface_stop', 2, 2, core.treasury).id!;
  const stopB = core.transit.placeStop('surface_stop', 12, 2, core.treasury).id!;
  const lineId = core.transit.createLine('bus', 'Mini');
  assert.equal(core.transit.setLineStops(lineId, [stopA, stopB]).ok, true);
  core.transit.setHeadway(lineId, 25);
  return { core, lineId };
}

function transitLedger(core: SimulationCore, lineId: string) {
  const ops = core.mobility.operations.snapshotLine(lineId);
  const view = core.transitFleet.lineView(lineId);
  return {
    dispatchedRuns: ops.dispatchedRuns,
    missedRuns: ops.missedRuns,
    failedRuns: ops.failedRuns,
    nextDispatchTick: core.mobility.operations.snapshotState().lines.find((line) => line.lineId === lineId)?.nextDispatchTick,
    scheduledRuns: view.scheduledRuns,
    missedSlots: view.missedSlots,
    slotTicks: core.transitFleet.snapshot().runs
      .filter((run) => run.lineId === lineId)
      .map((run) => ({ slotTick: run.slotTick, departedTick: run.departedTick })),
  };
}

test('save taken immediately after re-enabling a transit line continues identically', () => {
  const { core, lineId } = miniTransitCore();
  core.step(3);
  assert.equal(core.transit.setEnabled(lineId, true), true);
  core.step(10);
  assert.equal(core.transit.setEnabled(lineId, false), false);
  core.step(4);
  assert.equal(core.transit.setEnabled(lineId, true), true);

  const saved = serializeCurrent(core);
  const restored = hydrateCurrent(structuredClone(saved));
  assert.deepEqual(serializeCurrent(restored), saved, 'immediate round-trip');
  core.step(30);
  restored.step(30);
  assert.equal(
    createHash('sha256').update(JSON.stringify(serializeCurrent(restored))).digest('hex'),
    createHash('sha256').update(JSON.stringify(serializeCurrent(core))).digest('hex'),
    'continuation after save/load',
  );
});

test('a save taken right after any transit toggle continues identically', () => {
  const scripts: readonly { label: string; run: (core: SimulationCore, lineId: string) => void }[] = [
    { label: 'enable before any tick', run: (core, lineId) => { core.transit.setEnabled(lineId, true); } },
    { label: 'enable after disabled ticks', run: (core, lineId) => { core.step(3); core.transit.setEnabled(lineId, true); } },
    { label: 'disable a running line', run: (core, lineId) => { core.step(3); core.transit.setEnabled(lineId, true); core.step(10); core.transit.setEnabled(lineId, false); } },
    { label: 're-enable after disabled ticks', run: (core, lineId) => { core.step(3); core.transit.setEnabled(lineId, true); core.step(10); core.transit.setEnabled(lineId, false); core.step(4); core.transit.setEnabled(lineId, true); } },
    { label: 're-enable before the next slot was due', run: (core, lineId) => { core.step(3); core.transit.setEnabled(lineId, true); core.step(2); core.transit.setEnabled(lineId, false); core.step(2); core.transit.setEnabled(lineId, true); } },
    { label: 'disable and re-enable between the same ticks', run: (core, lineId) => { core.step(3); core.transit.setEnabled(lineId, true); core.step(10); core.transit.setEnabled(lineId, false); core.transit.setEnabled(lineId, true); } },
    { label: 'enable then disable between the same ticks', run: (core, lineId) => { core.step(3); core.transit.setEnabled(lineId, true); core.transit.setEnabled(lineId, false); } },
    { label: 'disable an already disabled line', run: (core, lineId) => { core.step(2); core.transit.setEnabled(lineId, false); } },
  ];
  for (const { label, run } of scripts) {
    const { core, lineId } = miniTransitCore();
    run(core, lineId);
    const saved = serializeCurrent(core);
    const restored = hydrateCurrent(structuredClone(saved));
    assert.deepEqual(serializeCurrent(restored), saved, `${label}: immediate round-trip`);
    core.step(60);
    restored.step(60);
    assert.deepEqual(serializeCurrent(restored), serializeCurrent(core), `${label}: continuation after save/load`);
  }
});

test('live transit toggles between ticks keep the dispatch ledger of the unfixed build', () => {
  // Baselines recorded from live (never-saved) runs on the unfixed build for
  // toggles separated by at least one tick in the new enabled state. Moving
  // the dispatch reset from the first enabled tick to the toggle call must
  // not change any of these numbers.
  const first = miniTransitCore();
  first.core.step(3);
  assert.equal(first.core.transit.setEnabled(first.lineId, true), true);
  first.core.step(30);
  assert.deepEqual(transitLedger(first.core, first.lineId), {
    dispatchedRuns: 2,
    missedRuns: 0,
    failedRuns: 0,
    nextDispatchTick: 54,
    scheduledRuns: 2,
    missedSlots: 0,
    slotTicks: [{ slotTick: 4, departedTick: 4 }, { slotTick: 29, departedTick: 29 }],
  }, 'first enable after disabled ticks');

  const second = miniTransitCore();
  second.core.step(3);
  assert.equal(second.core.transit.setEnabled(second.lineId, true), true);
  second.core.step(2);
  assert.equal(second.core.transit.setEnabled(second.lineId, false), false);
  second.core.step(2);
  assert.equal(second.core.transit.setEnabled(second.lineId, true), true);
  second.core.step(30);
  assert.deepEqual(transitLedger(second.core, second.lineId), {
    dispatchedRuns: 3,
    missedRuns: 0,
    failedRuns: 1,
    nextDispatchTick: 58,
    scheduledRuns: 3,
    missedSlots: 0,
    slotTicks: [{ slotTick: 8, departedTick: 8 }, { slotTick: 33, departedTick: 33 }],
  }, 're-enable before the next slot was due');
});

test('a legacy save with a stale transit dispatch tick loads and continues as it did before', () => {
  const { core, lineId } = miniTransitCore();
  core.step(3);
  assert.equal(core.transit.setEnabled(lineId, true), true);
  const legacy = structuredClone(serializeCurrent(core)) as unknown as {
    transit: { mobility: { operations: { lines: { lineId: string; nextDispatchTick: number }[] } } };
  };
  // Simulate a save written by the unfixed build between the enable and the
  // first enabled tick: the persisted ledger still names tick zero.
  for (const line of legacy.transit.mobility.operations.lines) {
    if (line.lineId === lineId) line.nextDispatchTick = 0;
  }
  const restored = hydrateCurrent(legacy);
  assert.deepEqual(serializeCurrent(restored), legacy, 'the legacy save round-trips unchanged');
  restored.step(30);
  assert.deepEqual(transitLedger(restored, lineId), {
    dispatchedRuns: 2,
    missedRuns: 0,
    failedRuns: 0,
    nextDispatchTick: 50,
    scheduledRuns: 2,
    missedSlots: 0,
    slotTicks: [{ slotTick: 0, departedTick: 4 }, { slotTick: 25, departedTick: 25 }],
  }, 'continuation materialises backlog slots from the stale tick, exactly as restore did before');
});
