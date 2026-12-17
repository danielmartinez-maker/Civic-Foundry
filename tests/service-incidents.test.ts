import test from 'node:test';
import assert from 'node:assert/strict';
import { IncidentSystem, nearestOccupiedBuildingAt } from '../src/simulation/services/IncidentSystem.ts';
import { ServiceDispatchSystem, type ServiceJob } from '../src/simulation/services/ServiceDispatchSystem.ts';
import { ServiceVehicleSystem } from '../src/simulation/services/ServiceVehicleSystem.ts';
import { ServiceFacilitySystem } from '../src/simulation/services/ServiceFacilitySystem.ts';
import {
  assessFireRisk,
  assessFireRisks,
  fireRiskBand,
  fireRiskChanceMultiplier,
  rankFireInspectionPriorities,
  type ServiceDemandSnapshot,
} from '../src/simulation/services/ServiceDemandSystem.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TransportationGraph } from '../src/simulation/traffic/TransportationGraph.ts';
import { PathfindingSystem } from '../src/simulation/traffic/PathfindingSystem.ts';
import type { Building } from '../src/simulation/buildings/BuildingSystem.ts';

function building(id: string, x: number, y: number, zone: Building['zone'] = 'residential'): Building {
  return { id, lotId: `lot:${id}`, x, y, zone, definitionId: `${zone}_fixture`, status: 'occupied', constructionStartedTick: 0, completionTick: 0 };
}

function job(id: string, status: ServiceJob['status']): ServiceJob {
  return { id, type: 'fire_response', department: 'fire', targetBuildingId: 'target', createdTick: 0, severity: 1, status, accumulatedDelayTicks: 0 };
}

test('seeded incident generation is deterministic and higher real exposure produces incidents', () => {
  const buildings = [building('target', 4, 4, 'industrial')];
  const demand: ServiceDemandSnapshot = {
    eligibleStudents: 0,
    perBuilding: { target: { fire: 12, police: 0, healthcare: 0, educationStudents: 0, garbage: 0 } },
  };
  const dispatchA = new ServiceDispatchSystem();
  const dispatchB = new ServiceDispatchSystem();
  const a = new IncidentSystem(77);
  const b = new IncidentSystem(77);
  for (let tick = 1; tick <= 100; tick++) {
    a.generateFromDemand(tick, buildings, demand, dispatchA);
    b.generateFromDemand(tick, buildings, demand, dispatchB);
  }
  assert.deepEqual(a.listIncidents(), b.listIncidents());
  assert.ok(a.listIncidents().some((incident) => incident.kind === 'fire'));
});

test('fire intensity grows before responder arrival and declines during service', () => {
  const dispatch = new ServiceDispatchSystem();
  const incidents = new IncidentSystem(1);
  const id = incidents.createIncident('fire', building('target', 4, 4), 1, 0, dispatch);
  const linkedJob = incidents.getIncident(id)!.serviceJobId;
  const initial = incidents.getIncident(id)!.intensity;
  for (let tick = 1; tick <= 10; tick++) incidents.advance(tick, [job(linkedJob, 'waiting')], [building('target', 4, 4)]);
  const grown = incidents.getIncident(id)!.intensity;
  assert.ok(grown > initial);
  for (let tick = 11; tick <= 20; tick++) incidents.advance(tick, [job(linkedJob, 'servicing')], [building('target', 4, 4)]);
  assert.ok(incidents.getIncident(id)!.intensity < grown);
});

test('fire spread is bounded to cardinal adjacent occupied buildings', () => {
  const dispatch = new ServiceDispatchSystem();
  const incidents = new IncidentSystem(2);
  const center = building('center', 5, 5, 'industrial');
  const cardinal = building('cardinal', 6, 5);
  const diagonal = building('diagonal', 6, 6);
  const id = incidents.createIncident('fire', center, 1, 0, dispatch);
  const linked = incidents.getIncident(id)!.serviceJobId;
  for (let tick = 1; tick <= 12; tick++) incidents.advance(tick, [job(linked, 'waiting')], [center, cardinal, diagonal], dispatch);
  const targets = incidents.listIncidents().filter((incident) => incident.kind === 'fire').map((incident) => incident.targetBuildingId);
  assert.ok(targets.includes('cardinal'));
  assert.equal(targets.includes('diagonal'), false);
});

test('resolved police response reduces unresolved safety load and records a successful outcome', () => {
  const dispatch = new ServiceDispatchSystem();
  const incidents = new IncidentSystem(3);
  const id = incidents.createIncident('police', building('shop', 5, 5, 'commercial'), 0.8, 0, dispatch);
  const before = incidents.unresolvedLoad('police');
  const linked = incidents.getIncident(id)!.serviceJobId;
  const resolvedJob: ServiceJob = { id: linked, type: 'police_response', department: 'police', targetBuildingId: 'shop', createdTick: 0, severity: 0.8, status: 'completed', completionTick: 30, accumulatedDelayTicks: 30 };
  incidents.advance(30, [resolvedJob], [building('shop', 5, 5, 'commercial')]);
  assert.ok(incidents.unresolvedLoad('police') < before);
  assert.ok(incidents.recentOutcomeScore('police') > 0.5);
});

test('an unanswered crash response is recorded as a failed outcome', () => {
  const incidents = new IncidentSystem(9);
  assert.equal(incidents.recentOutcomeScore('police'), 0.5);
  incidents.recordUnansweredCrashResponse('police');
  incidents.recordUnansweredCrashResponse('medical');
  assert.deepEqual(incidents.snapshotOutcomes(), [
    { kind: 'police', success: false, responseTicks: 1 },
    { kind: 'medical', success: false, responseTicks: 1 },
  ]);
  assert.equal(incidents.recentOutcomeScore('police'), 0);
  const restored = new IncidentSystem(9);
  restored.restore([], incidents.snapshotOutcomes(), incidents.getRandomState(), incidents.getNextIncidentId());
  assert.deepEqual(restored.snapshotOutcomes(), incidents.snapshotOutcomes());
  for (let i = 0; i < 200; i++) incidents.recordUnansweredCrashResponse('police');
  assert.equal(incidents.snapshotOutcomes().length, 128);
});

test('nearest occupied building lookup has no radius limit', () => {
  const near = building('b-near', 30, 0);
  const far = building('a-far', 90, 0);
  assert.equal(nearestOccupiedBuildingAt([far, near], 0, 0)?.id, 'b-near');
  assert.equal(nearestOccupiedBuildingAt([far], 0, 0)?.id, 'a-far');
  assert.equal(nearestOccupiedBuildingAt([], 0, 0), undefined);
  const vacantNear: Building = { ...building('v', 2, 0), status: 'construction' };
  assert.equal(nearestOccupiedBuildingAt([vacantNear, far], 0, 0)?.id, 'a-far');
});

test('nearest occupied building breaks ties by code-unit building id, not locale order', () => {
  // Equidistant buildings: the smaller id wins regardless of input order.
  const east = building('a1', 5, 0);
  const west = building('b1', -5, 0);
  assert.equal(nearestOccupiedBuildingAt([west, east], 0, 0)?.id, 'a1');
  assert.equal(nearestOccupiedBuildingAt([east, west], 0, 0)?.id, 'a1');
  // Code-unit order puts 'B' (66) before 'a' (97); localeCompare puts 'a' first.
  const lower = building('a-building', 5, 0);
  const upper = building('B-building', -5, 0);
  assert.equal(nearestOccupiedBuildingAt([lower, upper], 0, 0)?.id, 'B-building');
  assert.equal(nearestOccupiedBuildingAt([upper, lower], 0, 0)?.id, 'B-building');
});

test('one-ambulance clinic leaves excess medical incidents waiting', () => {
  const terrainCells: TerrainCell[] = Array.from({ length: 20 * 12 }, () => ({ elevation: 0.5, water: false, buildable: true, biome: 'grass' as const }));
  const terrain = new TerrainGrid(20, 12, terrainCells);
  const treasury = new TreasurySystem(300_000);
  const roads = new RoadSystem(terrain);
  roads.placePath(Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })), 'collector', treasury);
  const graph = new TransportationGraph(); graph.rebuildIfNeeded(roads);
  const facilities = new ServiceFacilitySystem(terrain, roads); facilities.restore([{ id: 'service:1', type: 'clinic', department: 'healthcare', x: 3, y: 5 }], {}, 2);
  const vehicles = new ServiceVehicleSystem(); vehicles.syncFleet(facilities);
  const dispatch = new ServiceDispatchSystem();
  const incidents = new IncidentSystem(4);
  const targets = [building('a', 10, 5), building('b', 12, 5)];
  incidents.createIncident('medical', targets[0]!, 0.7, 0, dispatch);
  incidents.createIncident('medical', targets[1]!, 0.7, 0, dispatch);
  dispatch.assignWaiting(targets, facilities, vehicles, graph, new PathfindingSystem(), (edge) => edge.freeFlowTicks, 1);
  const statuses = dispatch.listJobs().filter((entry) => entry.department === 'healthcare').map((entry) => entry.status).sort();
  assert.deepEqual(statuses, ['responding', 'waiting']);
});

test('CIV-03 fire risk ranks an old high-occupancy industrial plant above a new home', () => {
  const plant: Building = { ...building('plant', 1, 1, 'industrial'), definitionId: 'industrial_plant', completionTick: 0 };
  const home: Building = { ...building('home', 2, 1), definitionId: 'residential_cottage', completionTick: 40 * 600 };
  const plantRisk = assessFireRisk(plant, { tick: 40 * 600, occupancy: 0.9, unresolvedFire: 0.5, fireAccess: 0.2 });
  const homeRisk = assessFireRisk(home, { tick: 40 * 600, occupancy: 0.5, unresolvedFire: 0, fireAccess: 1 });
  assert.ok(plantRisk.score > homeRisk.score);
  assert.equal(plantRisk.band, 'high');
  assert.equal(homeRisk.band, 'low');
  assert.equal(plantRisk.ageYears, 40);
  assert.equal(homeRisk.ageYears, 0);
  // Factors are named, bounded, and sorted by contribution.
  const contributions = plantRisk.factors.map((factor) => factor.contribution);
  assert.deepEqual(contributions, [...contributions].sort((a, b) => b - a));
  assert.ok(Math.abs(contributions.reduce((sum, value) => sum + value, 0) - plantRisk.score) < 1e-9);
  assert.equal(plantRisk.factors.length, 5);
});

test('CIV-03 fire risk bands and score stay bounded at the documented thresholds', () => {
  assert.equal(fireRiskBand(0), 'low');
  assert.equal(fireRiskBand(0.299), 'low');
  assert.equal(fireRiskBand(0.3), 'moderate');
  assert.equal(fireRiskBand(0.549), 'moderate');
  assert.equal(fireRiskBand(0.55), 'high');
  assert.equal(fireRiskBand(1), 'high');
  const extreme: Building = { ...building('x', 0, 0, 'industrial'), definitionId: 'industrial_plant', completionTick: 0 };
  const maxed = assessFireRisk(extreme, { tick: 1_000_000, occupancy: 5, unresolvedFire: 99, fireAccess: -2 });
  assert.ok(maxed.score <= 1 && maxed.score >= 0);
  const degenerate = assessFireRisk(extreme, { tick: Number.NaN, occupancy: Number.NaN, unresolvedFire: Number.NaN, fireAccess: Number.NaN });
  assert.ok(Number.isFinite(degenerate.score) && degenerate.score >= 0 && degenerate.score <= 1);
  assert.equal(degenerate.ageYears, 0);
});

test('CIV-03 fire risk rises monotonically with building age and saturates', () => {
  const home: Building = { ...building('home', 0, 0), definitionId: 'residential_rowhouse', completionTick: 0 };
  const scores = [0, 600, 6_000, 24_000, 60_000].map(
    (tick) => assessFireRisk(home, { tick, occupancy: 0.5, unresolvedFire: 0, fireAccess: 1 }).score,
  );
  for (let i = 1; i < scores.length; i++) assert.ok(scores[i]! >= scores[i - 1]!);
  assert.ok(scores[1]! > scores[0]!);
  // Age contribution saturates at 40 years (24,000 ticks at 600 ticks/year).
  assert.equal(scores[4], scores[3]);
  assert.equal(assessFireRisk(home, { tick: 6_000, occupancy: 0, unresolvedFire: 0, fireAccess: 1 }).ageYears, 10);
  // A completion tick in the future never yields negative age.
  assert.equal(assessFireRisk({ ...home, completionTick: 5_000 }, { tick: 100, occupancy: 0, unresolvedFire: 0, fireAccess: 1 }).ageYears, 0);
});

test('CIV-03 inspection ranking is deterministic with code-unit id tie-breaks', () => {
  const mk = (id: string): Building => ({ ...building(id, 0, 0), definitionId: 'residential_cottage', completionTick: 0 });
  const risky: Building = { ...building('z-risky', 0, 0, 'industrial'), definitionId: 'industrial_plant', completionTick: 0 };
  const vacant: Building = { ...mk('a-vacant'), status: 'construction' };
  const input = { tick: 24_000, population: 0, unresolvedByBuilding: {}, accessByBuilding: {} };
  const forward = rankFireInspectionPriorities(assessFireRisks([mk('b'), vacant, risky, mk('B'), mk('a')], input).values());
  const shuffled = rankFireInspectionPriorities(assessFireRisks([mk('a'), risky, mk('B'), vacant, mk('b')], input).values());
  assert.deepEqual(forward.map((entry) => entry.buildingId), shuffled.map((entry) => entry.buildingId));
  // Highest risk first; equal scores fall back to code-unit id order ('B' < 'a' < 'b').
  assert.deepEqual(forward.map((entry) => entry.buildingId), ['z-risky', 'B', 'a', 'b']);
  assert.ok(!forward.some((entry) => entry.buildingId === 'a-vacant'));
});

test('CIV-03 citywide assessment derives residential occupancy and skips unoccupied buildings', () => {
  const home: Building = { ...building('home', 0, 0), definitionId: 'residential_cottage', completionTick: 0 };
  const plant: Building = { ...building('plant', 1, 0, 'industrial'), definitionId: 'industrial_plant', completionTick: 0 };
  const vacant: Building = { ...building('vacant', 2, 0), status: 'construction' };
  const empty = assessFireRisks([home, plant, vacant], { tick: 0, population: 0, unresolvedByBuilding: {}, accessByBuilding: {} });
  const full = assessFireRisks([home, plant, vacant], {
    tick: 0,
    population: 10_000,
    unresolvedByBuilding: { plant: { fire: 0.8 } },
    accessByBuilding: { home: { fire: 1 }, plant: { fire: 0 } },
  });
  assert.equal(empty.has('vacant'), false);
  assert.ok(full.get('home')!.score > empty.get('home')!.score);
  assert.ok(full.get('plant')!.score > empty.get('plant')!.score);
  const occupancy = full.get('home')!.factors.find((factor) => factor.name === 'occupancy');
  assert.ok(occupancy && occupancy.contribution > 0);
});

test('CIV-03 fire chance multiplier is clamped to 0.5x-2x and neutral at score 1/3', () => {
  assert.equal(fireRiskChanceMultiplier(0), 0.5);
  assert.ok(Math.abs(fireRiskChanceMultiplier(1 / 3) - 1) < 1e-9);
  assert.equal(fireRiskChanceMultiplier(1), 2);
  assert.equal(fireRiskChanceMultiplier(-5), 0.5);
  assert.equal(fireRiskChanceMultiplier(5), 2);
  assert.ok(Number.isFinite(fireRiskChanceMultiplier(Number.NaN)));
});

test('CIV-03 risk-adjusted generation is seeded-repeatable and moves fire outcomes only', () => {
  const buildings = Array.from({ length: 200 }, (_, i) => building(`b${String(i).padStart(3, '0')}`, i, 0, 'industrial'));
  const demand: ServiceDemandSnapshot = {
    eligibleStudents: 0,
    perBuilding: Object.fromEntries(
      buildings.map((entry) => [entry.id, { fire: 5, police: 5, healthcare: 0, educationStudents: 0, garbage: 0 }]),
    ),
  };
  const riskMap = (score: number) =>
    new Map(buildings.map((entry) => [entry.id, { ...assessFireRisk(entry, { tick: 0, occupancy: 0, unresolvedFire: 0, fireAccess: 1 }), score }]));
  const run = (risk?: ReadonlyMap<string, ReturnType<typeof assessFireRisk>>) => {
    const incidents = new IncidentSystem(1234);
    incidents.generateFromDemand(100, buildings, demand, new ServiceDispatchSystem(), risk);
    return incidents.listIncidents();
  };
  const high = run(riskMap(1));
  const highAgain = run(riskMap(1));
  const neutral = run();
  const low = run(riskMap(0));
  assert.deepEqual(high, highAgain);
  const fires = (list: ReturnType<typeof run>) => list.filter((incident) => incident.kind === 'fire').length;
  assert.ok(fires(high) > fires(neutral), `high ${fires(high)} > neutral ${fires(neutral)}`);
  assert.ok(fires(neutral) > fires(low), `neutral ${fires(neutral)} > low ${fires(low)}`);
  // Police generation is untouched by fire risk: same draws, same targets.
  const policeTargets = (list: ReturnType<typeof run>) =>
    list.filter((incident) => incident.kind === 'police').map((incident) => incident.targetBuildingId).sort();
  assert.deepEqual(policeTargets(high), policeTargets(low));
  assert.deepEqual(policeTargets(high), policeTargets(neutral));
});

test('CIV-03 generation still skips unoccupied and demand-less buildings with risk supplied', () => {
  const occupied = building('occupied', 0, 0, 'industrial');
  const vacant: Building = { ...building('vacant', 1, 0, 'industrial'), status: 'construction' };
  const noDemand = building('no-demand', 2, 0, 'industrial');
  const demand: ServiceDemandSnapshot = {
    eligibleStudents: 0,
    perBuilding: {
      occupied: { fire: 50, police: 50, healthcare: 50, educationStudents: 0, garbage: 0 },
      vacant: { fire: 50, police: 50, healthcare: 50, educationStudents: 0, garbage: 0 },
    },
  };
  const risk = assessFireRisks([occupied, vacant, noDemand], { tick: 24_000, population: 0, unresolvedByBuilding: {}, accessByBuilding: {} });
  const incidents = new IncidentSystem(5);
  incidents.generateFromDemand(100, [occupied, vacant, noDemand], demand, new ServiceDispatchSystem(), risk);
  assert.ok(incidents.listIncidents().every((incident) => incident.targetBuildingId === 'occupied'));
  // A risk map missing an entry is neutral: identical to supplying no map.
  const withEmpty = new IncidentSystem(5);
  withEmpty.generateFromDemand(100, [occupied], demand, new ServiceDispatchSystem(), new Map());
  const without = new IncidentSystem(5);
  without.generateFromDemand(100, [occupied], demand, new ServiceDispatchSystem());
  assert.deepEqual(withEmpty.listIncidents(), without.listIncidents());
});
