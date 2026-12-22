import test from 'node:test';
import assert from 'node:assert/strict';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { BUILDING_DEFINITION_BY_ID } from '../src/data/buildings.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';

function flatTerrain(width = 20, height = 12): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function redevelopmentCore(buildingCount: number, population: number): SimulationCore {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 300_000, seed: 73 });
  assert.equal(core.buildRoad(Array.from({ length: 14 }, (_, i) => ({ x: i + 2, y: 6 })), 'local').ok, true);
  const zoneCells = Array.from({ length: buildingCount }, (_, i) => ({ x: i + 3, y: 5 }));
  assert.equal(core.paintZone(zoneCells, 'residential').painted, buildingCount);
  assert.equal(core.placeUtility('power', 4, 7).ok, true);
  assert.equal(core.placeUtility('water', 8, 7).ok, true);

  const lots = core.lots.list().filter((lot) => lot.zone === 'residential').sort((a, b) => a.id.localeCompare(b.id));
  assert.equal(lots.length, buildingCount);
  core.buildings.restore(lots.map((lot) => ({
    id: `building:${lot.id}`,
    lotId: lot.id,
    x: lot.x,
    y: lot.y,
    zone: 'residential' as const,
    definitionId: 'residential_cottage',
    status: 'occupied' as const,
    constructionStartedTick: 0,
    completionTick: 0,
  })));
  core.population.restore(population);
  return core;
}

test('SimulationCore does not redevelop an occupied home when demolition would strand population', () => {
  const core = redevelopmentCore(1, 8);
  const before = core.buildings.list()[0]!;

  core.step(20);

  const after = core.buildings.getById(before.id);
  assert.ok(after);
  assert.equal(after.definitionId, 'residential_cottage');
  assert.equal(after.status, 'occupied');
  assert.equal(core.population.population, 8);
});

test('SimulationCore sends safeguarded occupied residential redevelopment through the existing developer market', () => {
  const core = redevelopmentCore(3, 6);
  const originalIds = new Set(core.buildings.list().map((building) => building.id));

  // 7R.8: the high-intensity replacement needs a variance hearing, review and permit first,
  // so step until it starts and compare population across the step that demolishes.
  let populationBeforeAward = core.population.population;
  for (let ticks = 0; ticks < 400 && !core.buildings.list().some((building) => building.status === 'construction'); ticks += 10) {
    populationBeforeAward = core.population.population;
    core.step(10);
  }

  const replacements = core.buildings.list().filter((building) => building.status === 'construction');
  assert.ok(replacements.length >= 1, 'expected at least one safeguarded redevelopment award');
  for (const replacement of replacements) {
    assert.ok(originalIds.has(replacement.id), 'redevelopment must preserve deterministic building identity');
    assert.notEqual(replacement.definitionId, 'residential_cottage');
    assert.ok(replacement.developerId);
    assert.ok((replacement.projectCost ?? 0) > 0);
    assert.ok((replacement.requiredEquity ?? 0) > 0);
    assert.ok((BUILDING_DEFINITION_BY_ID[replacement.definitionId]?.intensity === 'medium')
      || (BUILDING_DEFINITION_BY_ID[replacement.definitionId]?.intensity === 'high'));
  }
  assert.equal(core.population.population, populationBeforeAward, 'demolition must not directly mutate aggregate population');
  assert.ok(core.buildings.residentialCapacity() >= core.population.population, 'remaining occupied stock must absorb current population');
  const committedBuildingIds = new Set(core.developerMarket.listCommitments().map((commitment) => commitment.buildingId));
  assert.ok(replacements.every((replacement) => committedBuildingIds.has(replacement.id)), 'active redevelopment must retain its authoritative developer commitment');

  // 7R.9: every redevelopment that started passed the unit safeguards and was settled.
  const safeguards = core.redevelopmentSafeguards.summary();
  assert.ok(safeguards.approved >= replacements.length, 'each started redevelopment is a settled displacement case');
  for (const replacement of replacements) assert.ok(core.displacementCaseAt(replacement.x, replacement.y), 'the inspector can find the displacement case');
  assert.equal(core.realEstate.ledgerTotalCents(), 0, 'relocation aid and buyouts keep the property ledger balanced');
});

test('SimulationCore redevelopment diagnostics block a building while its prior developer commitment is active', () => {
  const core = redevelopmentCore(3, 6);
  const target = core.buildings.list().sort((a, b) => a.id.localeCompare(b.id))[0]!;
  const snapshot = core.developerMarket.snapshotState();
  const developer = snapshot.developers[0]!;
  const equity = 1_000;

  core.developerMarket.restoreState({
    developers: snapshot.developers.map((item) => item.id === developer.id
      ? { ...item, availableCapital: item.availableCapital - equity, committedCapital: equity }
      : item),
    commitments: [{
      awardId: `development:0:${target.lotId}:residential_cottage:${developer.id}`,
      buildingId: target.id,
      lotId: target.lotId,
      definitionId: 'residential_cottage',
      developerId: developer.id,
      equity,
      awardTick: 0,
      completionTick: 0,
      releaseTick: 100,
      expectedReturn: 0.10,
    }],
  });

  core.step(10);

  const decision = core.redevelopmentExecutionSnapshot.decisions.find((item) => item.buildingId === target.id);
  assert.ok(decision, 'expected redevelopment diagnostics for committed occupied building');
  assert.equal(decision.reason, 'active-commitment');
  assert.equal(core.developerMarket.listCommitments().filter((item) => item.buildingId === target.id).length, 1);
});

test('a home built on a vacant parcel is not replaced while its developer has money in it, before and after a reload', () => {
  const core = redevelopmentCore(3, 6);
  core.step(10);
  const home = core.buildings.list().sort((a, b) => a.id.localeCompare(b.id))[0]!;
  // Awards for vacant parcels name the parcel and the building that stands on it, not the lot.
  const standing = core.buildings.getV2At(home.x, home.y);
  const parcelId = standing?.parcelIds[0];
  assert.ok(standing && parcelId);
  assert.notEqual(standing.id, home.id);
  const { developers } = core.developerMarket.snapshotState();
  const developer = developers[0]!;
  const equity = 1_000;
  core.buildings.restore(core.buildings.list().map((item) => item.id === home.id
    ? { ...item, developerId: developer.id, projectCost: 5_000, requiredEquity: equity, awardScore: 0.1 }
    : item));
  core.developerMarket.restoreState({
    developers: developers.map((item) => item.id === developer.id
      ? { ...item, availableCapital: item.availableCapital - equity, committedCapital: equity }
      : item),
    commitments: [{
      awardId: `development:0:${parcelId}:residential_cottage:${developer.id}`,
      buildingId: standing.id,
      lotId: parcelId,
      definitionId: 'residential_cottage',
      developerId: developer.id,
      equity,
      awardTick: 0,
      completionTick: 0,
      releaseTick: 100,
      expectedReturn: 0.10,
    }],
  });
  const loaded = hydrateCore(JSON.parse(JSON.stringify(serializeCore(core))));

  for (const city of [core, loaded]) {
    city.step(10);
    const decision = city.redevelopmentExecutionSnapshot.decisions.find((item) => item.buildingId === home.id);
    assert.equal(decision?.reason, 'active-commitment');
    assert.equal(city.buildings.getById(home.id)?.definitionId, 'residential_cottage');
    serializeCore(city);
  }
});
