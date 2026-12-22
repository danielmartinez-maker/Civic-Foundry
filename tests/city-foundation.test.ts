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

import { HouseholdRegistry, householdIncome, householdSize, residentShares, startingSavings, validateHouseholdsAgainstHousing, type HouseholdAllocation, type HouseholdCohort } from '../src/simulation/population/PopulationSystem.ts';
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
    const inflatedSavings=structuredClone(registry.snapshot()) as unknown as {cohorts:{savings:number}[]}; inflatedSavings.cohorts[0]!.savings=1e15;
    assert.throws(()=>new HouseholdRegistry().restore(inflatedSavings as never),/invalid household savings/,'savings no settled month count could accrue fail');
    const duplicate=structuredClone(registry.snapshot()) as unknown as {cohorts:unknown[]}; duplicate.cohorts.push(duplicate.cohorts[0]);
    assert.throws(()=>new HouseholdRegistry().restore(duplicate as never),/duplicate/);
  });

  test('8.1 a reconcile that throws leaves the snapshot and the identity mark unchanged',()=>{
    const registry=new HouseholdRegistry();
    registry.reconcile([allocation(10)]);
    const before=registry.snapshot();
    const invalid=[allocation(-1)];
    assert.throws(()=>registry.reconcile(invalid),/invalid residents/);
    assert.deepEqual(registry.snapshot(),before,'a failed reconcile changes no cohort');
    // reconciledWith is private; its only observable effect is the identity skip, so a
    // retry with the same array must throw again rather than silently skip the reconcile.
    assert.throws(()=>registry.reconcile(invalid),/invalid residents/,'the same array is not identity-skipped after a failed reconcile');
    assert.deepEqual(registry.snapshot(),before);
    registry.reconcile([allocation(5)]);
    near(registry.people(),5,'a corrected array still reconciles');
  });

  test('8.1 household-housing validator passes matching state and rejects per-building mismatches',()=>{
    const cohort=(buildingId:string,households:number,overrides:Partial<HouseholdCohort>={}):HouseholdCohort=>({buildingId,band:'middle',tenure:'renter',type:'single',households,savings:0,debt:0,...overrides});
    const homes=[allocation(10),allocation(10,{buildingId:'b2',band:'lower',tenure:'owner'})];
    const matching=[cohort('b1',10),cohort('b2',10,{band:'lower',tenure:'owner'})];
    assert.doesNotThrow(()=>validateHouseholdsAgainstHousing({allocations:homes,cohorts:matching,population:20,unplacedResidents:0}),'matching cohorts pass');
    assert.doesNotThrow(()=>validateHouseholdsAgainstHousing({allocations:homes,cohorts:matching,population:25,unplacedResidents:5}),'housed plus unplaced may equal a larger population');
    // Offsetting errors across buildings keep the citywide total right but fail per building.
    const offsetting=[cohort('b1',12),cohort('b2',8,{band:'lower',tenure:'owner'})];
    assert.equal(offsetting.reduce((sum,item)=>sum+item.households,0),20,'the citywide people total still matches');
    assert.throws(()=>validateHouseholdsAgainstHousing({allocations:homes,cohorts:offsetting,population:20,unplacedResidents:0}),/hold 12 people but housing placed 10/);
    assert.throws(()=>validateHouseholdsAgainstHousing({allocations:homes,cohorts:[],population:20,unplacedResidents:0}),/hold 0 people but housing placed 10/,'empty cohorts while residents are housed fail');
    assert.throws(()=>validateHouseholdsAgainstHousing({allocations:homes,cohorts:[...matching,cohort('b9',1)],population:21,unplacedResidents:0}),/references unknown housing allocation/,'a cohort in an unplaced building fails');
    assert.throws(()=>validateHouseholdsAgainstHousing({allocations:homes,cohorts:matching,population:99,unplacedResidents:0}),/does not equal population 99/,'housed plus unplaced must account for the population');
    assert.throws(()=>validateHouseholdsAgainstHousing({allocations:homes,cohorts:[...matching,matching[0]!],population:20,unplacedResidents:0}),/duplicate household cohort/);
    assert.throws(()=>validateHouseholdsAgainstHousing({allocations:[...homes,homes[0]!],cohorts:matching,population:20,unplacedResidents:0}),/duplicate housing allocation/);
  });

  test('F7 settleMonth moves registry money only: no property-ledger balance and no treasury cash move',()=>{
    const core=new SimulationCore({terrain:flatTerrain(),startingFunds:100_000,seed:9});
    assert.equal(core.buildRoad([{x:2,y:4},{x:3,y:4},{x:4,y:4}],'local').ok,true);
    assert.equal(core.paintZone([{x:2,y:3},{x:3,y:3}],'residential').painted,2);
    core.placeUtility('power',2,5); core.placeUtility('water',3,5); core.placeUtility('landfill',4,5);
    core.step(500);
    const moneyBefore=core.households.snapshot().cohorts;
    assert.ok(moneyBefore.length>0&&core.households.people()>0,'a populated registry to settle');
    const ledgerBefore=structuredClone(core.realEstate.snapshot());
    const treasuryBefore=core.treasury.balance;
    // settleHouseholds runs HouseholdRegistry.settleMonth for the current tick.
    core.settleHouseholds();
    const moneyAfter=core.households.snapshot().cohorts;
    assert.ok(moneyAfter.some((cohort,index)=>cohort.savings!==moneyBefore[index]!.savings||cohort.debt!==moneyBefore[index]!.debt),'settleMonth actually settles: registry savings or debt moved');
    assert.deepEqual(core.realEstate.snapshot(),ledgerBefore,'no property-ledger owner or named-account balance moved');
    assert.equal(core.treasury.balance,treasuryBefore,'treasury cash did not move');
  });

  test('8.1 tenants pay the rent their landlord asks, with the premium charged once',()=>{
    const core=new SimulationCore({terrain:flatTerrain(),startingFunds:100_000,seed:9});
    assert.equal(core.buildRoad([{x:2,y:4},{x:3,y:4},{x:4,y:4}],'local').ok,true);
    assert.equal(core.paintZone([{x:2,y:3},{x:3,y:3}],'residential').painted,2);
    core.placeUtility('power',2,5); core.placeUtility('water',3,5); core.placeUtility('landfill',4,5);
    core.step(500);
    const homes=Object.entries(core.housingTenureSnapshot.byBuilding);
    assert.ok(homes.some(([id])=>core.propertyMarkets.rentPremium(id)!==1),'a landlord asks more or less than the appraisal');
    let costOf:((buildingId:string,tenure:'renter'|'owner')=>number)|undefined;
    core.households.settleMonth=(month)=>{costOf=month.housingCost;};
    core.settleHouseholds();
    for(const [id,home] of homes) assert.equal(costOf?.(id,'renter'),home.askingRent);
  });
}

import { LIFE_CYCLE_RULES } from '../src/data/economy.ts';
import { HousingRelocationSystem } from '../src/simulation/housing/HousingRelocationSystem.ts';
{
  const home=(residents:number,overrides:Partial<HouseholdAllocation>={}):HouseholdAllocation=>({buildingId:'b1',band:'middle',tenure:'renter',residents,...overrides});
  const weight=(registry:HouseholdRegistry,type:string)=>registry.householdsIn('b1').filter((cohort)=>cohort.type===type).reduce((sum,cohort)=>sum+cohort.households,0);
  const craft=(cohorts:readonly Readonly<{type:string,households:number}>[]):HouseholdRegistry=>{const registry=new HouseholdRegistry(); registry.restore({cohorts:cohorts.map((cohort)=>({buildingId:'b1',band:'middle',tenure:'renter',type:cohort.type,households:cohort.households,savings:0,debt:0})),formedHouseholds:0,lastSettledTick:-1} as never); return registry;};

  test('8.2 coming of age, retirement and children leaving home keep every home\'s headcount',()=>{
    const registry=new HouseholdRegistry();
    registry.reconcile([home(20)]);
    const young=weight(registry,'young_single'); const seniors=weight(registry,'senior_single');
    const changes=registry.lifeCycleMonth(50);
    assert.deepEqual(changes,[],'a month in a small city accrues less than one birth or death');
    assert.ok(Math.abs(registry.people()-20)<1e-9);
    const totals=registry.lifeCycleTotals();
    assert.ok(totals.cameOfAge>0&&totals.retirements>0&&totals.leftHome>0&&totals.graduations>0);
    assert.equal(totals.births,0); assert.equal(totals.deaths,0);
    assert.ok(Math.abs(totals.cameOfAge-young*LIFE_CYCLE_RULES.comingOfAge/12)<1e-9);
    assert.ok(weight(registry,'senior_single')>seniors,'retiring singles become single seniors');
    // Grown children leave with a share of starting savings.
    const leaver=registry.householdsIn('b1').find((cohort)=>cohort.type==='young_single')!;
    assert.ok(leaver.savings<startingSavings('middle'));
  });

  test('8.2 births and deaths happen in whole people, fit in their homes, and carry fractions',()=>{
    const registry=new HouseholdRegistry();
    registry.reconcile([home(3000),home(1000,{buildingId:'b2',band:'lower',tenure:'owner'})]);
    const families=weight(registry,'family');
    const changes=registry.lifeCycleMonth(50);
    const totals=registry.lifeCycleTotals();
    assert.ok(totals.births>=1&&Math.abs(totals.births-Math.round(totals.births))<1e-6,'whole births');
    assert.ok(totals.deaths>=1&&Math.abs(totals.deaths-Math.round(totals.deaths))<1e-6,'whole deaths');
    const net=changes.reduce((sum,change)=>sum+change.residents,0);
    assert.ok(Math.abs(net-(totals.births-totals.deaths))<1e-6);
    assert.ok(Math.abs(registry.people()-(4000+net))<1e-6,'household members change by births less deaths');
    assert.ok(weight(registry,'family')>families*(1-LIFE_CYCLE_RULES.childrenLeaveHome/12),'couples become families');
    // No room at the start of the month, but a senior death this month frees
    // one place: exactly one birth uses it, and the fraction carries up to one.
    const full=new HouseholdRegistry(); full.reconcile([home(3000)]);
    full.lifeCycleMonth(50,()=>0);
    assert.ok(Math.abs(full.lifeCycleTotals().births-1)<1e-9,'a death this month frees room for one birth');
    assert.ok(Math.abs(full.lifeCycleTotals().deaths-1)<1e-9);
    assert.ok(full.lifeCycleSnapshot().carriedBirths<=1);
    const restored=new HouseholdRegistry(); restored.restoreLifeCycle(structuredClone(full.lifeCycleSnapshot()));
    assert.deepEqual(restored.lifeCycleSnapshot(),full.lifeCycleSnapshot());
    const forged=structuredClone(full.lifeCycleSnapshot()) as unknown as {carriedDeaths:number}; forged.carriedDeaths=3;
    assert.throws(()=>new HouseholdRegistry().restoreLifeCycle(forged as never),/carried deaths/);
    const negative=structuredClone(full.lifeCycleSnapshot()) as unknown as {totals:{births:number}}; negative.totals.births=-1;
    assert.throws(()=>new HouseholdRegistry().restoreLifeCycle(negative as never),/births/);
    const inflated=structuredClone(full.lifeCycleSnapshot()) as unknown as {totals:{births:number}}; inflated.totals.births=1e15;
    assert.throws(()=>new HouseholdRegistry().restoreLifeCycle(inflated as never),/invalid life cycle births/,'a total no city could accrue in one month fails');
    const inflatedGraduations=structuredClone(full.lifeCycleSnapshot()) as unknown as {totals:{graduations:number}}; inflatedGraduations.totals.graduations=1e15;
    assert.throws(()=>new HouseholdRegistry().restoreLifeCycle(inflatedGraduations as never),/invalid life cycle graduations/);
    const inflatedWithMonth=structuredClone(full.lifeCycleSnapshot()) as unknown as {totals:{births:number};lastMonthTick:number}; inflatedWithMonth.totals.births=1e15; inflatedWithMonth.lastMonthTick=5e9;
    assert.throws(()=>new HouseholdRegistry().restoreLifeCycle(inflatedWithMonth as never),/invalid life cycle births/,'inflating the month tick to loosen the bound still fails the absolute ceiling');
  });

  test('8.2 newly-of-age singles do not retire in the same month',()=>{
    const registry=craft([{type:'young_single',households:1000},{type:'single',households:100},{type:'family',households:200}]);
    registry.lifeCycleMonth(50);
    const totals=registry.lifeCycleTotals();
    const month=1/12;
    assert.ok(Math.abs(totals.cameOfAge-1000*LIFE_CYCLE_RULES.comingOfAge*month)<1e-9,'coming of age is drawn from the young singles living here at the start of the month');
    assert.ok(Math.abs(totals.retirements-100*LIFE_CYCLE_RULES.retirement*month)<1e-9,'only the singles living here at the start of the month retire');
    assert.ok(Math.abs(totals.leftHome-200*LIFE_CYCLE_RULES.childrenLeaveHome*month*2)<1e-9,'leaving home is drawn from the families living here at the start of the month');
    assert.ok(Math.abs(totals.graduations-1000*HOUSEHOLD_RULES.youthStudentShare*month/LIFE_CYCLE_RULES.studyYears)<1e-9);
    assert.equal(totals.births,0); assert.equal(totals.deaths,0);
    assert.ok(Math.abs(registry.people()-1900)<1e-9,'headcount is kept');
    assert.ok(Math.abs(weight(registry,'senior_single')-100*LIFE_CYCLE_RULES.retirement*month)<1e-9,'the new singles are still singles at month end');
    assert.ok(Math.abs(weight(registry,'young_single')-(1000-totals.cameOfAge+totals.leftHome))<1e-9,'children who left arrive as young singles after coming of age was drawn');
  });

  test('8.2 newborn families and single parents do not lose children in the same month',()=>{
    const registry=craft([{type:'couple',households:300},{type:'single',households:800},{type:'family',households:120},{type:'single_parent',households:80}]);
    registry.lifeCycleMonth(50);
    const totals=registry.lifeCycleTotals();
    const month=1/12;
    assert.equal(totals.births,5);
    assert.equal(totals.deaths,0);
    assert.ok(Math.abs(totals.leftHome-(120*LIFE_CYCLE_RULES.childrenLeaveHome*month*2+80*LIFE_CYCLE_RULES.childrenLeaveHome*month*1.5))<1e-9,'leaving home is drawn from the families and single parents living here at the start of the month');
    assert.ok(Math.abs(totals.retirements-(800*LIFE_CYCLE_RULES.retirement*month+2*300*LIFE_CYCLE_RULES.retirement*month))<1e-9,'retirement is drawn from the singles and couples living here at the start of the month');
    assert.ok(Math.abs(registry.people()-2085)<1e-9,'only the five births change the headcount');
    const birthShare=5/5.5;
    assert.ok(Math.abs(weight(registry,'family')-(120+300*LIFE_CYCLE_RULES.coupleBirths*month*birthShare-120*LIFE_CYCLE_RULES.childrenLeaveHome*month))<1e-9,'newborn families stay intact this month');
    assert.ok(Math.abs(weight(registry,'single_parent')-(80+800*LIFE_CYCLE_RULES.singleBirths*month*birthShare-80*LIFE_CYCLE_RULES.childrenLeaveHome*month))<1e-9,'newborn single parents stay intact this month');
  });

  test('8.2 a birth claims the place a death frees this month, and a carried birth happens when room returns',()=>{
    // A couple with room for four births and enough seniors for one death:
    // with no room at the start of the month exactly one birth happens.
    const crowded=craft([{type:'couple',households:300},{type:'senior_single',households:400}]);
    crowded.lifeCycleMonth(50,()=>0);
    assert.equal(crowded.lifeCycleTotals().births,1,'the death frees one place and one birth uses it');
    assert.equal(crowded.lifeCycleTotals().deaths,1);
    assert.ok(Math.abs(crowded.people()-1000)<1e-9,'one birth and one death keep the headcount');
    // No room and no deaths: nothing happens, and at most one whole birth is carried.
    const full=craft([{type:'couple',households:300}]);
    full.lifeCycleMonth(50,()=>0);
    assert.equal(full.lifeCycleTotals().births,0);
    assert.equal(full.lifeCycleSnapshot().carriedBirths,1,'the carried birth is capped at one whole person');
    // A slow-accruing home: the carried fraction is deferred, not lost, when room returns.
    const waiting=craft([{type:'couple',households:30}]);
    waiting.lifeCycleMonth(50,()=>0);
    waiting.lifeCycleMonth(100,()=>0);
    assert.equal(waiting.lifeCycleTotals().births,0);
    waiting.lifeCycleMonth(150);
    assert.equal(waiting.lifeCycleTotals().births,1,'the deferred birth happens when room returns');
    assert.ok(waiting.lifeCycleSnapshot().carriedBirths>0.15&&waiting.lifeCycleSnapshot().carriedBirths<0.25,'the rest of the fraction carries on');
  });

  test('8.2 housing takes births and deaths in place, without queueing anyone',()=>{
    const housing=new HousingRelocationSystem();
    housing.restoreState({allocations:[{buildingId:'b1',band:'middle',tenure:'renter',residents:4}],unplaced:[],totals:{movedResidents:0,displacedResidents:0,rehousedDisplacedResidents:0,failedSearchResidents:0}});
    housing.adjustResidents([{buildingId:'b1',band:'middle',tenure:'renter',residents:1.5}]);
    assert.equal(housing.allocationsView()[0]!.residents,5.5);
    assert.throws(()=>housing.adjustResidents([{buildingId:'b9',band:'middle',tenure:'renter',residents:1}]),/unknown placement/);
    assert.throws(()=>housing.adjustResidents([{buildingId:'b1',band:'middle',tenure:'renter',residents:-9}]),/below zero/);
  });
}

import { hydrateCore, serializeCore } from '../src/save/save.ts';

test('8.x live travel demand derives from households, caches until the registry changes, and continues identically after save/load',()=>{
  const empty=new SimulationCore({terrain:flatTerrain(),startingFunds:100_000,seed:3});
  assert.deepEqual(empty.travelDemandSnapshot(),{buildings:[],citywide:{people:0,carAvailableShare:0,reducedMobilityShare:0}},'no households, no demand');
  const core=new SimulationCore({terrain:flatTerrain(),startingFunds:100_000,seed:9});
  assert.equal(core.buildRoad([{x:2,y:4},{x:3,y:4},{x:4,y:4}],'local').ok,true);
  assert.equal(core.paintZone([{x:2,y:3},{x:3,y:3}],'residential').painted,2);
  assert.equal(core.placeUtility('power',2,5).ok,true);
  assert.equal(core.placeUtility('water',3,5).ok,true);
  assert.equal(core.placeUtility('landfill',4,5).ok,true);
  for(let ticks=0;ticks<600&&core.households.people()===0;ticks+=20)core.step(20);
  core.step(137);
  assert.ok(core.households.people()>0,'households housed residents');
  const first=core.travelDemandSnapshot();
  assert.ok(first.buildings.length>0,'demand derived for housed homes');
  assert.ok(Math.abs(first.citywide.people-core.households.people())<1e-6,'demand people are the housed people');
  for(const building of first.buildings){
    assert.ok(Number.isFinite(building.commuteMultiplier)&&building.commuteMultiplier>=0,`${building.buildingId} commute multiplier`);
    assert.ok(Number.isFinite(building.shoppingMultiplier)&&building.shoppingMultiplier>=0,`${building.buildingId} shopping multiplier`);
    assert.ok(building.carAvailableShare>=0&&building.carAvailableShare<=1,`${building.buildingId} car share in range`);
    assert.ok(building.reducedMobilityShare>=0&&building.reducedMobilityShare<=1,`${building.buildingId} reduced share in range`);
  }
  assert.equal(core.travelDemandSnapshot(),first,'repeated reads return the cached object');
  // Counter-based budget: a derivation reads the registry snapshot exactly once;
  // unchanged registry -> no derivation, changed registry -> at most one derivation.
  const registry=core.households;
  const original=registry.snapshot.bind(registry);
  let derivations=0;
  registry.snapshot=()=>{derivations++;return original();};
  try{
    core.travelDemandSnapshot(); core.travelDemandSnapshot();
    assert.equal(derivations,0,'no recompute while the registry is unchanged');
    core.step(50);
    const beforeCall=derivations;
    const afterFirst=core.travelDemandSnapshot();
    assert.ok(derivations-beforeCall<=1,'at most one recompute to refresh after the registry changed');
    const afterRecompute=derivations;
    assert.equal(core.travelDemandSnapshot(),afterFirst,'cached again after recompute');
    assert.equal(derivations,afterRecompute,'no further recompute on cached reads');
  }finally{
    registry.snapshot=original;
  }
  const save=serializeCore(core);
  const restored=hydrateCore(structuredClone(save));
  assert.deepEqual(serializeCore(restored),save);
  assert.deepEqual(restored.travelDemandSnapshot(),core.travelDemandSnapshot(),'derived demand is identical after save/load');
  core.step(300); restored.step(300);
  assert.deepEqual(serializeCore(restored),serializeCore(core),'continuation after load is identical');
});

import { seedOccupiedParcelSites } from './support/parcelTrafficFixture.ts';
import { captureAuthoritativeTransactionCheckpoint, restoreAuthoritativeTransactionCheckpoint } from '../src/simulation/core/AuthoritativeTransactionCheckpoint.ts';
import type { HouseholdSnapshot } from '../src/simulation/population/PopulationSystem.ts';

test('8.x registry revision bumps only when cohort-affecting state changes, and is never persisted',()=>{
  const allocation=(residents:number):HouseholdAllocation=>({buildingId:'b1',band:'middle',tenure:'renter',residents});
  const registry=new HouseholdRegistry();
  assert.equal(registry.revision(),0,'fresh registry revision');
  const placements=[allocation(10)];
  registry.reconcile(placements);
  assert.equal(registry.revision(),1,'first reconcile changes cohorts');
  registry.reconcile(placements);
  assert.equal(registry.revision(),1,'identity-skipped reconcile does not bump');
  registry.reconcile([allocation(10)]);
  assert.equal(registry.revision(),1,'same-content placements with no cohort change do not bump');
  registry.reconcile([allocation(12)]);
  assert.ok(registry.revision()>1,'growing placements bump');
  const beforeSettle=registry.revision();
  registry.settleMonth({tick:50,employmentRate:1,housingCost:()=>0});
  assert.equal(registry.revision(),beforeSettle,'money settling changes no weights or types and does not bump');
  registry.lifeCycleMonth(50);
  assert.ok(registry.revision()>beforeSettle,'a life-cycle month bumps');
  const snapshot=registry.snapshot();
  assert.ok(!('revision' in snapshot),'revision is not part of the persisted snapshot');
  const beforeRestore=registry.revision();
  registry.restore(structuredClone(snapshot));
  assert.equal(registry.revision(),beforeRestore+1,'restore bumps');
  registry.restoreLifeCycle(registry.lifeCycleSnapshot());
  assert.equal(registry.revision(),beforeRestore+2,'life-cycle restore bumps');
  assert.deepEqual(registry.snapshot(),snapshot,'snapshot round-trips regardless of revision');
});

function buildSeededHouseholdCity(): SimulationCore {
  const core=new SimulationCore({terrain:flatTerrain(48,12),startingFunds:2_000_000,seed:33});
  assert.ok(core.buildRoad(Array.from({length:48},(_,x)=>({x,y:6})),'arterial').ok);
  for(const x of [3,6,9,12])core.paintZone([{x,y:5}],'residential');
  for(const x of [36,39,42,45])core.paintZone([{x,y:5}],'commercial');
  assert.ok(core.placeUtility('power',13,7).ok);
  assert.ok(core.placeUtility('water',20,7).ok);
  assert.ok(core.placeUtility('landfill',32,7).ok);
  seedOccupiedParcelSites(core,[
    {x:3,y:5,zone:'residential'},{x:6,y:5,zone:'residential'},{x:9,y:5,zone:'residential'},{x:12,y:5,zone:'residential'},
    {x:36,y:5,zone:'commercial',definitionId:'commercial_office'},{x:39,y:5,zone:'commercial',definitionId:'commercial_office'},
    {x:42,y:5,zone:'commercial',definitionId:'commercial_office'},{x:45,y:5,zone:'commercial',definitionId:'commercial_office'},
  ],300);
  return core;
}

test('8.x live-core demand is exactly legacy until the first life-cycle month runs on formed households',()=>{
  const core=buildSeededHouseholdCity();
  // Seeding reconciles households synchronously, so demand already exists at
  // tick 0 — formed by arrivals only, before any life-cycle month has run.
  assert.ok(core.travelDemandSnapshot().buildings.length>0,'arrival-formed households derive demand at tick 0');
  assert.ok(core.travelDemandSnapshot().buildings.every((b)=>b.commuteMultiplier===1&&b.shoppingMultiplier===1),'exactly legacy at tick 0');
  core.step(1);
  assert.ok(core.households.people()>0,'households form at tick 1 on seeded sites');
  let snapshot=core.travelDemandSnapshot();
  assert.ok(snapshot.buildings.length>0);
  assert.ok(snapshot.buildings.every((b)=>b.commuteMultiplier===1&&b.shoppingMultiplier===1),'exactly legacy multipliers at formation, before any life-cycle month');
  core.step(48);
  assert.equal(core.clock.tick,49);
  snapshot=core.travelDemandSnapshot();
  assert.ok(snapshot.buildings.every((b)=>b.commuteMultiplier===1&&b.shoppingMultiplier===1),'still exactly legacy at tick 49');
  core.step(1);
  assert.equal(core.clock.tick,50);
  snapshot=core.travelDemandSnapshot();
  assert.ok(snapshot.buildings.some((b)=>b.commuteMultiplier!==1||b.shoppingMultiplier!==1),'the first life-cycle month drifts multipliers off 1');
});

test('8.x travel demand follows households restored or reconciled alone, with no placement or life-cycle change',()=>{
  const core=buildSeededHouseholdCity();
  core.step(1);
  const homeId=core.households.snapshot().cohorts[0]!.buildingId;
  const people=Math.round(core.households.people());
  assert.ok(people>0);
  assert.ok(core.travelDemandSnapshot().buildings.every((b)=>b.commuteMultiplier===1),'legacy demand cached');
  const seniorSnapshot: HouseholdSnapshot={
    cohorts:[
      {buildingId:homeId,band:'middle',tenure:'renter',type:'senior_single',households:people/2,savings:startingSavings('middle'),debt:0},
      {buildingId:homeId,band:'middle',tenure:'renter',type:'senior_couple',households:people/4,savings:startingSavings('middle'),debt:0},
    ],
    formedHouseholds:1,lastSettledTick:-1,
  };
  core.households.restore(seniorSnapshot);
  const seniorDemand=core.travelDemandSnapshot().buildings.find((b)=>b.buildingId===homeId);
  assert.ok(seniorDemand,'demand exists for the restored home');
  assert.equal(seniorDemand!.commuteMultiplier,0,'restored senior-only households commute never, immediately');
  assert.ok(seniorDemand!.reducedMobilityShare>0.15,'restored seniors are reduced-mobility');
  core.households.restoreLifeCycle(core.households.lifeCycleSnapshot());
  assert.equal(core.travelDemandSnapshot().buildings.find((b)=>b.buildingId===homeId)!.commuteMultiplier,0,'life-cycle restore alone keeps the same demand');
  core.households.reconcile([]);
  assert.equal(core.travelDemandSnapshot().buildings.length,0,'reconciling to no placements empties demand immediately');
});

test('8.x checkpoint rollback restores travel demand with the city, byte-identical',()=>{
  const core=buildSeededHouseholdCity();
  core.step(41);
  const demandBefore=core.travelDemandSnapshot();
  const saveBefore=serializeCore(core);
  const checkpoint=captureAuthoritativeTransactionCheckpoint(core);
  const homeId=core.households.snapshot().cohorts[0]!.buildingId;
  const people=Math.round(core.households.people());
  core.households.restore({
    cohorts:[{buildingId:homeId,band:'middle',tenure:'renter',type:'senior_single',households:people,savings:startingSavings('middle'),debt:0}],
    formedHouseholds:1,lastSettledTick:-1,
  });
  assert.equal(core.travelDemandSnapshot().buildings.find((b)=>b.buildingId===homeId)!.commuteMultiplier,0,'mutation is live before rollback');
  restoreAuthoritativeTransactionCheckpoint(core,checkpoint);
  assert.deepEqual(core.travelDemandSnapshot(),demandBefore,'demand rolls back with the checkpoint');
  assert.deepEqual(serializeCore(core),saveBefore,'city rolls back byte-identically');
});


import { materialisePersons } from '../src/simulation/population/PopulationSystem.ts';
{
  test('Personhood P1 live core: lazy per-building persons equal the citywide pass, conserve population, cache once per revision, and survive save/load and rollback',()=>{
    const core=buildSeededHouseholdCity();
    core.step(60);
    assert.ok(core.households.people()>0,'seeded city is housed');
    assert.deepEqual(core.personDiagnostics(),{personsMaterialised:0,buildingsMaterialised:0,cacheBuilds:0},'diagnostics reads build nothing');
    const home=core.buildings.list().find((building)=>core.housingRelocation.allocationsView().some((item)=>item.buildingId===building.id))!;
    const lazy=core.personsInBuilding(home.id);
    assert.ok(lazy.length>0,'home building has materialized people');
    const diag=core.personDiagnostics();
    assert.equal(diag.cacheBuilds,1,'one plan build for the first read');
    assert.equal(diag.personsMaterialised,lazy.length,'only this building\'s window materialized');
    assert.ok(diag.buildingsMaterialised>=1);
    const pure=materialisePersons({cohorts:core.households.snapshot().cohorts,allocations:core.housingRelocation.allocationsView(),unplaced:core.housingRelocation.snapshotState().unplaced,population:core.population.population,rootSeed:core.seed,tick:core.clock.tick,employmentRate:core.employmentRate()});
    assert.deepEqual(lazy,pure.persons.filter((person)=>person.homeBuildingId===home.id),'lazy window is identical to the citywide pass slice');
    assert.equal(pure.persons.length,core.population.population,'pure citywide count equals population exactly');
    const citywide=core.personReadModel();
    assert.equal(citywide.persons.length,core.population.population,'housed plus unplaced persons equal the population');
    assert.equal(citywide.persons.filter((person)=>person.homeBuildingId===null).length,core.unplacedPersons().length,'unplaced persons are the null-home slice');
    for(const buildingId of new Set(core.housingRelocation.allocationsView().map((item)=>item.buildingId))){
      const housed=core.housingRelocation.allocationsView().filter((item)=>item.buildingId===buildingId).reduce((sum,item)=>sum+item.residents,0);
      assert.ok(Math.abs(core.personsInBuilding(buildingId).length-housed)<=1,`${buildingId} persons within 1 of fractional housed ${housed}`);
    }
    assert.ok(Object.isFrozen(lazy[0]),'person views are frozen clones');
    assert.equal(core.personAt(lazy[0]!.id),lazy[0],'personAt returns the memoised view');
    assert.equal(core.personAt('person:999999'),undefined,'unknown seq resolves to undefined');
    assert.equal(core.personAt('nonsense'),undefined,'malformed id resolves to undefined');
    const diagAfterCitywide=core.personDiagnostics();
    assert.equal(core.personsInBuilding(home.id),lazy,'repeated building read returns the memoised array');
    assert.deepEqual(core.personDiagnostics(),diagAfterCitywide,'repeated reads materialize nothing');
    const revisionBefore=core.households.revision();
    const saveBefore=serializeCore(core);
    core.personReadModel(); core.unplacedPersons(); core.personAt(lazy[0]!.id);
    assert.equal(core.households.revision(),revisionBefore,'person reads bump no registry revision');
    assert.deepEqual(serializeCore(core),saveBefore,'person reads mutate no persisted state');
    const registry=core.households;
    const original=registry.snapshot.bind(registry);
    let derivations=0;
    registry.snapshot=()=>{derivations++;return original();};
    try{
      core.step(50);
      const beforeCall=derivations;
      const buildsBefore=core.personDiagnostics().cacheBuilds;
      core.personReadModel();
      assert.ok(derivations-beforeCall<=1,'at most one snapshot derivation to refresh after the registry changed');
      assert.equal(core.personDiagnostics().cacheBuilds-buildsBefore,1,'exactly one plan rebuild after the revision bump');
    }finally{
      registry.snapshot=original;
    }
    const save=serializeCore(core);
    const restored=hydrateCore(structuredClone(save));
    assert.deepEqual(serializeCore(restored),save,'save is unchanged by persons (still the current version)');
    assert.deepEqual(restored.personReadModel().persons,core.personReadModel().persons,'persons are identical after save/load');
    core.step(120); restored.step(120);
    assert.deepEqual(serializeCore(restored),serializeCore(core),'continuation after load is identical');
    assert.deepEqual(restored.personReadModel().persons,core.personReadModel().persons,'persons continue identically after load');
    const checkpoint=captureAuthoritativeTransactionCheckpoint(core);
    const personsBefore=core.personReadModel().persons;
    const saveAtCheckpoint=serializeCore(core);
    const snapshotBefore=core.households.snapshot();
    const homeCohort=snapshotBefore.cohorts[0]!;
    const homeId=homeCohort.buildingId;
    const bucketPeople=snapshotBefore.cohorts.filter((item)=>item.buildingId===homeId&&item.band===homeCohort.band&&item.tenure===homeCohort.tenure).reduce((sum,item)=>sum+item.households*householdSize(item.type),0);
    core.households.restore({cohorts:[...snapshotBefore.cohorts.filter((item)=>!(item.buildingId===homeId&&item.band===homeCohort.band&&item.tenure===homeCohort.tenure)),{buildingId:homeId,band:homeCohort.band,tenure:homeCohort.tenure,type:'senior_single',households:Math.max(1,bucketPeople),savings:startingSavings(homeCohort.band),debt:0}],formedHouseholds:1,lastSettledTick:-1});
    assert.ok(core.personsInBuilding(homeId).filter((person)=>person.band===homeCohort.band&&person.tenure===homeCohort.tenure).every((person)=>person.ageGroup==='senior'),'mutation is live before rollback');
    restoreAuthoritativeTransactionCheckpoint(core,checkpoint);
    assert.deepEqual(core.personReadModel().persons,personsBefore,'persons roll back with the checkpoint (cache keyed on revision, never captured)');
    assert.deepEqual(serializeCore(core),saveAtCheckpoint,'city rolls back byte-identically');
  });

  test('Personhood P1 live fractional allocations conserve to the integer population',()=>{
    const core=buildSeededHouseholdCity();
    core.step(60);
    const allocation=core.housingRelocation.allocationsView()[0]!;
    core.housingRelocation.adjustResidents([{...allocation,residents:0.4}]);
    core.reconcileHouseholds();
    const housed=core.housingRelocation.allocationsView().filter((item)=>item.buildingId===allocation.buildingId).reduce((sum,item)=>sum+item.residents,0);
    assert.ok(Math.abs(core.personsInBuilding(allocation.buildingId).length-housed)<=1,'fractional housed count rounds within 1 per building');
    assert.equal(core.personReadModel().persons.length,core.population.population,'citywide persons still equal the population exactly');
  });

  test('Personhood P1 twin live cores materialize identical people',()=>{
    const first=buildSeededHouseholdCity();
    const second=buildSeededHouseholdCity();
    first.step(75); second.step(75);
    assert.deepEqual(second.personReadModel().persons,first.personReadModel().persons,'same seed and inputs, same people');
    assert.deepEqual(second.personDiagnostics(),first.personDiagnostics(),'same work counters');
  });
}
