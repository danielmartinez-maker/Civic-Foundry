import test from 'node:test';
import assert from 'node:assert/strict';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { ZoningSystem } from '../src/simulation/zoning/ZoningSystem.ts';
import { LotSystem, type Lot } from '../src/world/lots/LotSystem.ts';
import { ParcelGenerationSystem } from '../src/world/cadastre/ParcelGenerationSystem.ts';
import { CadastralGraph } from '../src/world/cadastre/CadastralGraph.ts';
import { BuildingSystem } from '../src/simulation/buildings/BuildingSystem.ts';
import { PopulationSystem } from '../src/simulation/population/PopulationSystem.ts';
import { getBuildingDefinition } from '../src/data/buildings.ts';
import type { DevelopmentAward } from '../src/simulation/development/DevelopmentTypes.ts';
import type { ZoneType } from '../src/simulation/core/types.ts';

function flatTerrain(width = 12, height = 8): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function awardForLot(lot: Lot, definitionId: string, tick = 0): DevelopmentAward {
  const definition = getBuildingDefinition(definitionId);
  const completionTick = tick + definition.constructionTicks;
  return {
    id: `bid:${lot.id}`,
    lotId: lot.id,
    definitionId,
    zone: lot.zone,
    developerId: 'fixture_developer',
    expectedReturn: 0.2,
    expectedReturnMargin: 0.1,
    requiredEquity: 10_000,
    financingCost: 1_000,
    totalDevelopmentCost: 50_000,
    preferenceBonus: 0,
    capitalEfficiencyBonus: 0,
    residualValueBonus: 0,
    riskPenalty: 0,
    rankScore: 0.1,
    residualLandValue: 20_000,
    awardId: `award:${lot.id}`,
    buildingId: `building:${lot.id}`,
    awardTick: tick,
    completionTick,
    releaseTick: completionTick + 100,
  };
}

test('road placement validates terrain, charges exact cost, and increments revision', () => {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(1000);
  const roads = new RoadSystem(terrain);
  const cells = [{ x: 2, y: 3 }, { x: 3, y: 3 }, { x: 4, y: 3 }];
  const result = roads.placePath(cells, 'local', treasury);
  assert.equal(result.ok, true);
  assert.equal(result.cost, 120);
  assert.equal(treasury.balance, 880);
  assert.equal(roads.revision, 1);
  assert.equal(roads.list().length, 3);
  const duplicate = roads.placePath([{ x: 3, y: 3 }], 'local', treasury);
  assert.equal(duplicate.ok, false);
  assert.equal(treasury.balance, 880);
});

test('cadastral compatibility lots preserve legacy frontage cells while deriving from one parcel', () => {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(1000);
  const roads = new RoadSystem(terrain);
  roads.placePath([{ x: 2, y: 3 }, { x: 3, y: 3 }, { x: 4, y: 3 }], 'local', treasury);
  const zoning = new ZoningSystem(terrain, roads);
  assert.equal(zoning.paint([{ x: 2, y: 2 }, { x: 3, y: 2 }], 'residential').painted, 2);
  assert.equal(zoning.paint([{ x: 2, y: 3 }], 'commercial').painted, 0);
  assert.equal(zoning.paint([{ x: 8, y: 1 }], 'industrial').painted, 1);

  const graph = new CadastralGraph(new ParcelGenerationSystem().rebuild(terrain, roads, zoning));
  assert.equal(graph.listParcels().length, 2, 'frontage pair plus isolated zoned cell should remain canonical parcels');
  const frontageParcels = graph.listParcels().filter((parcel) => parcel.frontageEdgeIds.length > 0);
  assert.equal(frontageParcels.length, 1, 'two compatible frontage cells should become one canonical cadastral parcel');

  const lots = new LotSystem();
  lots.rebuildFromCadastre(graph, (parcel) => parcel.zoningDistrictId as ZoneType);
  assert.deepEqual(
    lots.list(),
    [
      { id: 'lot:2,2', x: 2, y: 2, zone: 'residential', frontageRoadKey: '2,3' },
      { id: 'lot:3,2', x: 3, y: 2, zone: 'residential', frontageRoadKey: '3,3' },
    ],
  );
});

test('buildings move from construction to occupied and expose real capacities', () => {
  const terrain = flatTerrain();
  const treasury = new TreasurySystem(1000);
  const roads = new RoadSystem(terrain);
  roads.placePath([{ x: 2, y: 3 }, { x: 3, y: 3 }, { x: 4, y: 3 }], 'local', treasury);
  const zoning = new ZoningSystem(terrain, roads);
  zoning.paint([{ x: 2, y: 2 }], 'residential');
  zoning.paint([{ x: 3, y: 2 }], 'commercial');
  const lots = new LotSystem();
  lots.rebuild(roads, zoning);
  const buildings = new BuildingSystem();
  for (const lot of lots.list()) {
    const definitionId = lot.zone === 'residential' ? 'residential_cottage' : 'commercial_shop';
    buildings.startDevelopment(0, lot, awardForLot(lot, definitionId));
  }
  assert.equal(buildings.list().length, 2);
  assert.ok(buildings.list().every((b) => b.status === 'construction'));
  buildings.tick(100);
  assert.ok(buildings.list().every((b) => b.status === 'occupied'));
  assert.ok(buildings.residentialCapacity() > 0);
  assert.ok(buildings.jobCapacity() > 0);
});

test('population is bounded by occupied residential capacity and can decline', () => {
  const population = new PopulationSystem(0);
  population.update(10, 1);
  assert.equal(population.population, 2);
  for (let i = 0; i < 10; i++) population.update(10, 1);
  assert.equal(population.population, 10);
  population.update(10, 0);
  assert.equal(population.population, 8);
  population.update(0, 1);
  assert.equal(population.population, 0);
});

import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';

test('SimulationCore integrates roads, zoning, lots, development, and population', () => {
  const core = new SimulationCore({ terrain: flatTerrain(), startingFunds: 100_000, seed: 9 });
  assert.equal(core.buildRoad([{ x: 2, y: 4 }, { x: 3, y: 4 }, { x: 4, y: 4 }], 'local').ok, true);
  assert.equal(core.paintZone([{ x: 2, y: 3 }, { x: 3, y: 3 }], 'residential').painted, 2);
  assert.equal(core.placeUtility('power', 2, 5).ok, true);
  assert.equal(core.placeUtility('water', 3, 5).ok, true);
  assert.equal(core.placeUtility('landfill', 4, 5).ok, true);
  // 7R.8: the rowhouse waits for its zoning check, planning review and permit before construction.
  core.step(160);
  assert.equal(core.cadastre.listParcels().length, 1, 'contiguous same-zone frontage is one canonical development site');
  assert.deepEqual(core.lots.list().map((lot) => lot.id), ['lot:2,3', 'lot:3,3']);
  assert.equal(core.buildings.occupied().length, 1, 'development materializes once per canonical parcel');
  assert.ok(core.population.population > 0);
});

import { HouseholdRegistry, householdIncome, householdSize, residentShares, startingSavings, type HouseholdAllocation } from '../src/simulation/population/PopulationSystem.ts';
import { HOUSEHOLD_RULES, HOUSEHOLD_TYPES } from '../src/data/economy.ts';
{
  const allocation=(residents:number,overrides:Partial<HouseholdAllocation>={}):HouseholdAllocation=>({buildingId:'b1',band:'middle',tenure:'renter',residents,...overrides});
  const near=(actual:number,expected:number,message?:string)=>assert.ok(Math.abs(actual-expected)<1e-9,`${message ?? ''} ${actual} != ${expected}`);

  test('8.1 households form in the band mix and hold exactly the residents housing placed',()=>{
    const registry=new HouseholdRegistry();
    registry.reconcile([allocation(10),allocation(4,{buildingId:'b2',band:'lower',tenure:'owner'})]);
    near(registry.people(),14,'members match residents');
    const shares=residentShares('middle');
    near(HOUSEHOLD_TYPES.reduce((sum,type)=>sum+shares[type],0),1);
    for(const cohort of registry.householdsIn('b1')){
      near(cohort.households*householdSize(cohort.type),10*shares[cohort.type],cohort.type);
      assert.equal(cohort.savings,startingSavings('middle'));
    }
    const summary=registry.summary(0.8,{lower:0.5,middle:0.8,upper:1});
    near(summary.people,14);
    near(summary.byAge.child+summary.byAge.youth+summary.byAge.adult+summary.byAge.senior,14,'everyone has one age group');
    near(summary.byStatus.student+summary.byStatus.employed+summary.byStatus.unemployed+summary.byStatus.retired,14,'everyone has one activity');
    near(summary.byStatus.employed,summary.laborForce*0.8);
    assert.ok(summary.byAge.child>0&&summary.byAge.senior>0);
    assert.ok(summary.vehicles>0&&summary.vehicles<=summary.households*HOUSEHOLD_RULES.maxVehiclesPerHousehold);
  });

  test('8.1 leaving residents take a proportional share of every household, and arrivals blend savings',()=>{
    const registry=new HouseholdRegistry();
    registry.reconcile([allocation(10)]);
    const before=registry.householdsIn('b1');
    registry.reconcile([allocation(5)]);
    near(registry.people(),5);
    for(const [index,cohort] of registry.householdsIn('b1').entries())near(cohort.households,before[index]!.households/2,cohort.type);
    // A month of finances, then new arrivals with fresh savings.
    registry.settleMonth({tick:50,employmentRate:1,housingCost:()=>100});
    const settled=registry.householdsIn('b1')[0]!;
    assert.ok(settled.savings>startingSavings('middle'),'a working middle-income renter saves');
    registry.reconcile([allocation(10)]);
    const blended=registry.householdsIn('b1')[0]!;
    assert.ok(blended.savings<settled.savings&&blended.savings>startingSavings('middle'));
    registry.reconcile([allocation(3,{buildingId:'b3'})]);
    assert.equal(registry.householdsIn('b1').length,0,'households leave a building housing has emptied');
    near(registry.people(),3);
  });

  test('8.1 households short of money draw savings down, then borrow, then repay',()=>{
    const registry=new HouseholdRegistry();
    registry.reconcile([allocation(1,{band:'lower'})]);
    const lowerIncome=householdIncome('lower','single',0);
    assert.ok(Math.abs(lowerIncome-1_500*HOUSEHOLD_RULES.unemployedIncomeShare)<1e-9);
    assert.equal(householdIncome('lower','senior_single',0),1_500*HOUSEHOLD_RULES.pensionShare);
    for(let month=1;month<=20;month++)registry.settleMonth({tick:month*50,employmentRate:0,housingCost:()=>2_000});
    const broke=registry.householdsIn('b1');
    assert.ok(broke.every((cohort)=>cohort.savings===0&&cohort.debt>0),'savings run out, then debt grows');
    const summary=registry.summary(0,{lower:0.5,middle:0.8,upper:1});
    assert.ok(summary.householdsInDebt>0&&summary.totalDebt>0);
    registry.settleMonth({tick:1050,employmentRate:1,housingCost:()=>0});
    assert.ok(registry.householdsIn('b1').every((cohort,index)=>cohort.debt<broke[index]!.debt),'income repays debt first');
    const restored=new HouseholdRegistry(); restored.restore(structuredClone(registry.snapshot()));
    assert.deepEqual(restored.snapshot(),registry.snapshot());
    const forged=structuredClone(registry.snapshot()) as unknown as {cohorts:{type:string}[]}; forged.cohorts[0]!.type='robot';
    assert.throws(()=>new HouseholdRegistry().restore(forged as never),/household type/);
    const negative=structuredClone(registry.snapshot()) as unknown as {cohorts:{savings:number}[]}; negative.cohorts[0]!.savings=-5;
    assert.throws(()=>new HouseholdRegistry().restore(negative as never),/savings/);
    const duplicate=structuredClone(registry.snapshot()) as unknown as {cohorts:unknown[]}; duplicate.cohorts.push(duplicate.cohorts[0]);
    assert.throws(()=>new HouseholdRegistry().restore(duplicate as never),/duplicate/);
  });
}
