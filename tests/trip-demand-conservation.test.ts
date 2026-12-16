import test from 'node:test';
import assert from 'node:assert/strict';
import type { Building } from '../src/simulation/buildings/BuildingSystem.ts';
import { HOUSEHOLD_RULES, HOUSEHOLD_TYPES, TRAVEL_DEMAND_RULES, type HouseholdType } from '../src/data/economy.ts';
import type { HousingIncomeBand } from '../src/simulation/housing/HousingEconomics.ts';
import { householdSize, residentShares } from '../src/simulation/population/PopulationSystem.ts';
import {
  TripGenerationSystem,
  buildTravelerSegments,
  deriveTravelDemand,
  householdCarOwnership,
  householdReducedMobilityShare,
  type TravelDemandCohort,
} from '../src/simulation/traffic/TripGenerationSystem.ts';

function occupiedBuilding(id: string, zone: Building['zone']): Building {
  const definitionId = zone === 'residential'
    ? 'residential_cottage'
    : zone === 'commercial'
      ? 'commercial_shop'
      : 'industrial_factory';
  return {
    id,
    lotId: `lot:${id}`,
    x: 0,
    y: 0,
    zone,
    definitionId,
    status: 'occupied',
    constructionStartedTick: 0,
    completionTick: 0,
  };
}

function totalWeight(trips: readonly Readonly<{ travelerWeight: number }>[]): number {
  return trips.reduce((sum, trip) => sum + trip.travelerWeight, 0);
}

test('commute generation conserves the employed traveler pool across many homes', () => {
  const homes = Array.from({ length: 100 }, (_, index) => occupiedBuilding(`home:${String(index).padStart(3, '0')}`, 'residential'));
  const job = occupiedBuilding('job:1', 'industrial');
  const trips = new TripGenerationSystem(17).generate(10, [...homes, job], 100, 1);
  const commutes = trips.filter((trip) => trip.purpose === 'commute');

  assert.equal(commutes.length, homes.length);
  assert.ok(Math.abs(totalWeight(commutes) - 1) < 1e-9);
});

test('shopping generation conserves the shopper pool across many homes', () => {
  const homes = Array.from({ length: 100 }, (_, index) => occupiedBuilding(`home:${String(index).padStart(3, '0')}`, 'residential'));
  const shop = occupiedBuilding('shop:1', 'commercial');
  const population = 10;
  const shopperPool = Math.round(population * 0.25);
  const trips = new TripGenerationSystem(23).generate(10, [...homes, shop], population, 0);
  const shopping = trips.filter((trip) => trip.purpose === 'shopping');

  assert.equal(shopping.length, homes.length);
  assert.ok(Math.abs(totalWeight(shopping) - shopperPool) < 1e-9);
});

// ---- Phase 8: household composition drives travel demand (derived, never persisted).

const BANDS: readonly HousingIncomeBand[] = ['lower', 'middle', 'upper'];

/** Cohorts holding `people` residents in the band's legacy household mix, as arrivals form them. */
function legacyCohorts(buildingId: string, band: HousingIncomeBand, people = 1000): TravelDemandCohort[] {
  const shares = residentShares(band);
  return HOUSEHOLD_TYPES.map((type) => ({
    buildingId,
    band,
    type,
    households: (people * shares[type]) / householdSize(type),
  }));
}

const cohortsOf = (buildingId: string, entries: readonly (readonly [HouseholdType, number])[], band: HousingIncomeBand = 'middle'): TravelDemandCohort[] =>
  entries.map(([type, households]) => ({ buildingId, band, type, households }));

test('8.x the commute table is workers per person from household membership', () => {
  for (const type of HOUSEHOLD_TYPES) {
    const members = HOUSEHOLD_RULES.members[type];
    const workers = members.adult + members.youth * (1 - HOUSEHOLD_RULES.youthStudentShare);
    assert.equal(
      TRAVEL_DEMAND_RULES.commuteTripsPerMilleByType[type],
      Math.round((1000 * workers) / householdSize(type)),
      `${type} commute trips per mille`,
    );
  }
});

test('8.x type-level car ownership and reduced mobility reproduce the legacy band averages at the legacy mix', () => {
  for (const band of BANDS) {
    const shares = residentShares(band);
    let carWeight = 0;
    let reducedWeight = 0;
    for (const type of HOUSEHOLD_TYPES) {
      const own = householdCarOwnership(band, type);
      const reduced = householdReducedMobilityShare(band, type);
      assert.ok(own >= 0 && own <= 1, `${band}/${type} car ownership ${own} in range`);
      assert.ok(reduced >= 0 && reduced <= 1, `${band}/${type} reduced mobility ${reduced} in range`);
      carWeight += shares[type] * (1 - reduced) * own;
      reducedWeight += shares[type] * reduced;
    }
    const base = TRAVEL_DEMAND_RULES.legacyCarOwnershipByBand[band];
    assert.ok(
      Math.abs(carWeight - (1 - TRAVEL_DEMAND_RULES.legacyReducedMobilityShare) * base) < 1e-9,
      `${band} non-reduced car share ${carWeight} keeps the legacy average ${base}`,
    );
    assert.ok(
      Math.abs(reducedWeight - TRAVEL_DEMAND_RULES.legacyReducedMobilityShare) < 1e-9,
      `${band} reduced-mobility share ${reducedWeight} keeps the legacy 6%`,
    );
  }
  // Seniors own fewer cars and are far more often reduced-mobility than families in the same band.
  assert.ok(householdCarOwnership('middle', 'senior_single') < householdCarOwnership('middle', 'family'));
  assert.ok(householdCarOwnership('upper', 'senior_couple') < householdCarOwnership('upper', 'couple'));
  assert.ok(householdReducedMobilityShare('middle', 'senior_single') > 0.15);
  assert.ok(householdReducedMobilityShare('middle', 'family') < TRAVEL_DEMAND_RULES.legacyReducedMobilityShare);
});

test('8.x a legacy-mix building derives exactly unit demand multipliers in every band', () => {
  const cohorts = BANDS.flatMap((band) => legacyCohorts(`home:${band}`, band));
  const demand = deriveTravelDemand(cohorts);
  for (const band of BANDS) {
    const home = demand.get(`home:${band}`);
    assert.ok(home, `${band} home derived`);
    assert.equal(home.commuteMultiplier, 1, `${band} commute multiplier`);
    assert.equal(home.shoppingMultiplier, 1, `${band} shopping multiplier`);
  }
  assert.equal(deriveTravelDemand([]).size, 0, 'no households, no demand');
});

test('8.x legacy-mix demand generates trips identical to the pre-demographics generator', () => {
  const homes = BANDS.map((band) => occupiedBuilding(`home:${band}`, 'residential'));
  const job = occupiedBuilding('job:1', 'industrial');
  const shop = occupiedBuilding('shop:1', 'commercial');
  const cohorts = BANDS.flatMap((band) => legacyCohorts(`home:${band}`, band));
  const demand = deriveTravelDemand(cohorts);
  const buildings = [...homes, job, shop];
  const withDemand = new TripGenerationSystem(41).generate(100, buildings, 900, 300, demand);
  const withoutDemand = new TripGenerationSystem(41).generate(100, buildings, 900, 300);
  assert.deepEqual(withDemand, withoutDemand);
});

test('8.x traveler segments without household demand keep the exact legacy split', () => {
  const segments = buildTravelerSegments(undefined, { lower: 1, middle: 0, upper: 0 });
  const mobile = 1 - TRAVEL_DEMAND_RULES.legacyReducedMobilityShare;
  assert.deepEqual(segments, [
    { key: 'lower|car', share: mobile * TRAVEL_DEMAND_RULES.legacyCarOwnershipByBand.lower, moneyWeightTicksPerCurrency: 8, carAvailable: true, reducedMobility: false },
    { key: 'lower|no-car', share: mobile * (1 - TRAVEL_DEMAND_RULES.legacyCarOwnershipByBand.lower), moneyWeightTicksPerCurrency: 8, carAvailable: false, reducedMobility: false },
    { key: 'reduced-mobility', share: TRAVEL_DEMAND_RULES.legacyReducedMobilityShare, moneyWeightTicksPerCurrency: 4, carAvailable: true, reducedMobility: true },
  ]);
  // At the legacy mix the household-aware split is the legacy split, segment for segment.
  const demand = deriveTravelDemand(legacyCohorts('home:lower', 'lower')).get('home:lower');
  assert.deepEqual(buildTravelerSegments(demand, { lower: 1, middle: 0, upper: 0 }), segments);
});

test('8.x senior homes commute never, shop less, and carry fewer cars; family and single homes commute more', () => {
  const homes = ['home:senior', 'home:family', 'home:single'].map((id) => occupiedBuilding(id, 'residential'));
  const job = occupiedBuilding('job:1', 'industrial');
  const shop = occupiedBuilding('shop:1', 'commercial');
  const demand = deriveTravelDemand([
    ...cohortsOf('home:senior', [['senior_single', 10], ['senior_couple', 10]]),
    ...cohortsOf('home:family', [['family', 10]]),
    ...cohortsOf('home:single', [['single', 10]]),
  ]);
  const senior = demand.get('home:senior')!;
  const family = demand.get('home:family')!;
  const single = demand.get('home:single')!;
  assert.equal(senior.commuteMultiplier, 0, 'no workers, no commute demand');
  assert.ok(family.shoppingMultiplier > 1, 'escort and school-run shopping above the legacy rate');
  assert.ok(senior.shoppingMultiplier < 1, 'seniors shop less than the legacy rate');
  assert.ok(single.commuteMultiplier > family.commuteMultiplier, 'a single worker per person out-commutes a family share');

  const employed = 90;
  const population = 120;
  const trips = new TripGenerationSystem(7).generate(100, [...homes, job, shop], population, employed, demand);
  const commutes = trips.filter((trip) => trip.purpose === 'commute');
  assert.ok(commutes.every((trip) => trip.originBuildingId !== 'home:senior'), 'no peak commute trips leave a senior-only home');
  assert.ok(Math.abs(totalWeight(commutes) - employed) < 1e-9, 'the employed pool is conserved across homes');
  const commuteByHome = new Map(commutes.map((trip) => [trip.originBuildingId, trip.travelerWeight]));
  const totalMultiplier = family.commuteMultiplier + single.commuteMultiplier;
  assert.ok(Math.abs(commuteByHome.get('home:single')! - (employed * single.commuteMultiplier) / totalMultiplier) < 1e-9);
  assert.ok(Math.abs(commuteByHome.get('home:family')! - (employed * family.commuteMultiplier) / totalMultiplier) < 1e-9);

  const legacyShoppingWeight = Math.round(population * 0.25) / homes.length;
  const shoppingByHome = new Map(trips.filter((trip) => trip.purpose === 'shopping').map((trip) => [trip.originBuildingId, trip.travelerWeight]));
  assert.ok(Math.abs(shoppingByHome.get('home:family')! - legacyShoppingWeight * family.shoppingMultiplier) < 1e-9);
  assert.ok(shoppingByHome.get('home:senior')! < legacyShoppingWeight, 'senior shopping below the flat legacy rate');
  assert.ok(shoppingByHome.get('home:family')! > legacyShoppingWeight, 'family shopping above the flat legacy rate');
});

test('8.x senior-home traveler segments carry less car access and more reduced mobility than the legacy split', () => {
  const demand = deriveTravelDemand(cohortsOf('home:senior', [['senior_single', 10], ['senior_couple', 10]])).get('home:senior');
  const segments = buildTravelerSegments(demand, { lower: 0, middle: 1, upper: 0 });
  const carShare = segments.filter((segment) => segment.carAvailable).reduce((sum, segment) => sum + segment.share, 0);
  const reducedShare = segments.filter((segment) => segment.reducedMobility).reduce((sum, segment) => sum + segment.share, 0);
  const total = segments.reduce((sum, segment) => sum + segment.share, 0);
  assert.ok(Math.abs(total - 1) < 0.01, `segment shares cover the trip (${total})`);
  assert.ok(reducedShare > TRAVEL_DEMAND_RULES.legacyReducedMobilityShare, `reduced share ${reducedShare} above legacy`);
  const legacyCar = (1 - TRAVEL_DEMAND_RULES.legacyReducedMobilityShare) * TRAVEL_DEMAND_RULES.legacyCarOwnershipByBand.middle + TRAVEL_DEMAND_RULES.legacyReducedMobilityShare;
  assert.ok(carShare < legacyCar, `car-available share ${carShare} below legacy ${legacyCar}`);
});

test('8.x building demand keys are ordered by code unit, matching registry snapshot order', () => {
  const demand = deriveTravelDemand([
    ...cohortsOf('home:a', [['family', 1]]),
    ...cohortsOf('home:B', [['family', 1]]),
  ]);
  // Code-unit order puts 'B' (66) before 'a' (97); locale collation would reverse them.
  assert.deepEqual([...demand.keys()], ['home:B', 'home:a']);
});

test('8.x quantised segment shares sum to 1 within the per-cohort quantum (the scheduler normalises exactly)', () => {
  const cohorts = BANDS.flatMap((band) => HOUSEHOLD_TYPES.map((type) => ({
    buildingId: 'home:mixed', band, type, households: 1 + HOUSEHOLD_TYPES.indexOf(type),
  })));
  const demand = deriveTravelDemand(cohorts).get('home:mixed');
  const segments = buildTravelerSegments(demand, { lower: 0.2, middle: 0.3, upper: 0.5 });
  const total = segments.reduce((sum, segment) => sum + segment.share, 0);
  // Each cohort share is quantised to 1e-4 (error <= 5e-5); splits preserve it, so the
  // total is within one half-quantum per cohort of 1. MobilityScheduler.routeSegmentedTrip
  // then normalises by the actual total, so mode weights are exact regardless.
  assert.ok(Math.abs(total - 1) <= cohorts.length * 0.00005 + 1e-9, `segment shares sum to ${total}`);
  assert.ok(segments.length > 7, 'many type segments, not the legacy split');
});

test('8.x derived demand is deterministic and cohort input order does not matter', () => {
  const cohorts = [
    ...legacyCohorts('home:b', 'upper'),
    ...cohortsOf('home:a', [['family', 3], ['senior_single', 2]]),
  ];
  const forward = deriveTravelDemand(cohorts);
  const reversed = deriveTravelDemand([...cohorts].reverse());
  assert.deepEqual([...reversed.entries()], [...forward.entries()]);
  const buildings = [occupiedBuilding('home:a', 'residential'), occupiedBuilding('home:b', 'residential'), occupiedBuilding('job:1', 'industrial')];
  const first = new TripGenerationSystem(9).generate(100, buildings, 500, 200, forward);
  const second = new TripGenerationSystem(9).generate(100, buildings, 500, 200, deriveTravelDemand(cohorts));
  assert.deepEqual(first, second);
});
