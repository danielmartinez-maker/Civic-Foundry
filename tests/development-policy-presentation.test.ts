import test from 'node:test';
import assert from 'node:assert/strict';
import { DevelopmentPolicyPanel } from '../src/ui/DevelopmentPolicyPanel.ts';

const state = {
  densityBonus: 1 as const,
  affordableHousingShare: 0.20,
  developmentFeeRate: 0.05,
  permittingCostReduction: 0.25,
  redevelopmentAffordableFloor: 0.95,
  lowerIncomeRelocationProtection: 0.90,
};

test('development policy panel exposes all approved player controls and current values', () => {
  const html = new DevelopmentPolicyPanel().render(state);
  for (const label of [
    'Density bonus',
    'Affordable housing',
    'Development fee',
    'Permitting incentive',
    'Redevelopment affordability floor',
    'Lower-income relocation protection',
  ]) {
    assert.match(html, new RegExp(label, 'i'));
  }
  assert.match(html, /data-policy="densityBonus"/);
  assert.match(html, /data-policy="affordableHousingShare"/);
  assert.match(html, /data-policy="developmentFeeRate"/);
  assert.match(html, /data-policy="permittingCostReduction"/);
  assert.match(html, /data-policy="redevelopmentAffordableFloor"/);
  assert.match(html, /data-policy="lowerIncomeRelocationProtection"/);
  assert.match(html, /data-testid="policy-lower-income-relocation"/);
  assert.match(html, /value="20"/);
  assert.match(html, /value="5"/);
  assert.match(html, /value="25"/);
  assert.match(html, /value="95"/);
  assert.match(html, /value="90"/);
  assert.match(html, /Apply policy/i);
});

test('project sensitivity separates value and cost shocks with exact cent margins', async () => {
  const { appraiseDevelopmentProject } = await import('../src/ui/Inspector.ts');
  const terms = Object.freeze({ value: 125.05, totalCost: 110.02, hardCost: 60.05 });
  const result = appraiseDevelopmentProject(terms);
  assert.deepEqual(result, {
    base: { valueCents: 12505, costCents: 11002, marginCents: 1503 },
    valueDown: { valueCents: 11254, costCents: 11002, marginCents: 252 },
    hardCostUp: { valueCents: 12505, costCents: 11603, marginCents: 902 },
    combined: { valueCents: 11254, costCents: 11603, marginCents: -349 },
  });
  assert.deepEqual(appraiseDevelopmentProject(terms), result);
  assert.deepEqual(terms, { value: 125.05, totalCost: 110.02, hardCost: 60.05 });
});

test('project sensitivity handles break-even and rejects unusable or overflowing estimates', async () => {
  const { appraiseDevelopmentProject } = await import('../src/ui/Inspector.ts');
  assert.equal(appraiseDevelopmentProject({ value: 100, totalCost: 100, hardCost: 0 })?.base.marginCents, 0);
  for (const input of [
    { value: NaN, totalCost: 100, hardCost: 90 },
    { value: 100, totalCost: -1, hardCost: 0 },
    { value: 100, totalCost: 100, hardCost: 101 },
    { value: 100, totalCost: 90_000_000_000_000, hardCost: 90_000_000_000_000 },
  ]) assert.equal(appraiseDevelopmentProject(input), undefined);
});

test('live financed building inspector shows appraisal provenance without mutating its city', async () => {
  const { SimulationCore } = await import('../src/simulation/core/SimulationCore.ts');
  const { TerrainGrid } = await import('../src/world/terrain/TerrainGrid.ts');
  const { serializeCore } = await import('../src/save/save.ts');
  const { inspectCell } = await import('../src/ui/Inspector.ts');
  const terrain = new TerrainGrid(40, 24, Array.from({ length: 960 }, () => ({
    elevation: 0.5, water: false, buildable: true, biome: 'grass' as const,
  })));
  const core = new SimulationCore({ terrain, startingFunds: 1_000_000, seed: 77 });
  assert.equal(core.buildRoad(Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })), 'collector').ok, true);
  for (let x = 4; x <= 34; x++) {
    if (x <= 12 || x >= 22) core.paintZone([{ x, y: 11 }], x <= 12 ? 'residential' : x <= 27 ? 'commercial' : 'industrial');
  }
  for (const x of [6, 10, 14]) assert.equal(core.placeUtility('power', x, 13).ok, true);
  for (const x of [18, 22, 26]) assert.equal(core.placeUtility('water', x, 13).ok, true);
  for (const x of [30, 33, 36]) assert.equal(core.placeUtility('landfill', x, 13).ok, true);
  core.step(80);
  const building = core.buildings.list().find((entry) => core.developmentProjectAt(entry.x, entry.y));
  assert.ok(building);
  const project = core.developmentProjectAt(building.x, building.y);
  assert.ok(project);
  const before = serializeCore(core);
  const lines = inspectCell(core, building.x, building.y).lines.join('\n');
  assert.ok(lines.includes(`Appraisal basis: project pro forma · scheduled completion tick ${project.completionTick}`));
  assert.match(lines, /Break-even exit value: \$/);
  assert.match(lines, /Value −10%/);
  assert.match(lines, /Hard cost \+10%/);
  assert.match(lines, /financing.*schedule.*held fixed/i);
  assert.doesNotMatch(inspectCell(core, 0, 0).lines.join('\n'), /Appraisal basis:/);
  assert.deepEqual(serializeCore(core), before);
});
