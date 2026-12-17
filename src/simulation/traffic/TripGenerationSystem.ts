import { AGE_GROUPS, HOUSEHOLD_RULES, HOUSEHOLD_TYPES, TRAVEL_DEMAND_RULES, type HouseholdType } from '../../data/economy.ts';
import type { HousingIncomeBand } from '../housing/HousingEconomics.ts';
import { householdSize, residentShares } from '../population/PopulationSystem.ts';
import type { Building } from '../buildings/BuildingSystem.ts';
import { SeededRandom } from '../core/SeededRandom.ts';

export type TripPurpose = 'commute' | 'shopping';
export type TripDemandWeightMode = 'exact' | 'legacy-rounded';

export type TripRequest = Readonly<{
  id: string;
  originBuildingId: string;
  destinationBuildingId: string;
  departureTick: number;
  travelerWeight: number;
  purpose: TripPurpose;
}>;

/**
 * Phase 8 travel demand, derived purely from household cohorts. The live core
 * feeds it the HouseholdRegistry snapshot (sorted, public API only — no
 * registry internals are read or written) and caches the result; nothing here
 * is persisted, so a save/load continuation recomputes the same demand from
 * the same cohorts. Calibration: every rate is normalized per income band by
 * the people-weighted rate of that band's legacy household mix, so a home
 * whose mix equals the legacy mix derives a multiplier of exactly 1 and a
 * band's average car ownership / reduced-mobility share equals the legacy
 * TRAVELER_RULES values exactly. Homes absent from the map keep legacy demand.
 */
export type TravelDemandCohort = Readonly<{
  buildingId: string;
  band: HousingIncomeBand;
  type: HouseholdType;
  households: number;
}>;

export type TravelDemandSegmentCohort = Readonly<{
  band: HousingIncomeBand;
  type: HouseholdType;
  people: number;
  carOwnership: number;
  reducedMobilityShare: number;
}>;

export type BuildingTravelDemand = Readonly<{
  commuteMultiplier: number;
  shoppingMultiplier: number;
  people: number;
  cohorts: readonly TravelDemandSegmentCohort[];
}>;

/** One weighted slice of a trip's travelers; structurally MobilityScheduler's TravelerSegment. */
export type TravelerSegmentShare = Readonly<{
  key: string;
  share: number;
  moneyWeightTicksPerCurrency: number;
  carAvailable: boolean;
  reducedMobility: boolean;
}>;

const TRAVEL_BANDS: readonly HousingIncomeBand[] = Object.freeze(['lower', 'middle', 'upper']);
const SHARE_QUANTUM = 10_000;
const quantise4 = (value: number): number => Math.round(value * SHARE_QUANTUM) / SHARE_QUANTUM;
const clamp01 = (value: number): number => Math.min(1, Math.max(0, value));

/** People-weighted legacy rate of a per-mille table in one band, in trips per person. */
function legacyRatePerPerson(band: HousingIncomeBand, table: Readonly<Record<HouseholdType, number>>): number {
  const shares = residentShares(band);
  return HOUSEHOLD_TYPES.reduce((sum, type) => sum + (shares[type] * table[type]) / 1000, 0);
}

const LEGACY_COMMUTE_RATE = Object.freeze(Object.fromEntries(TRAVEL_BANDS.map((band) => [band, legacyRatePerPerson(band, TRAVEL_DEMAND_RULES.commuteTripsPerMilleByType)])) as Record<HousingIncomeBand, number>);
const LEGACY_SHOPPING_RATE = Object.freeze(Object.fromEntries(TRAVEL_BANDS.map((band) => [band, legacyRatePerPerson(band, TRAVEL_DEMAND_RULES.shoppingTripsPerMilleByType)])) as Record<HousingIncomeBand, number>);

/** Reduced-mobility share of one household type's people, before band calibration. */
function rawReducedMobilityShare(type: HouseholdType): number {
  const perMille = TRAVEL_DEMAND_RULES.reducedMobilityPerMilleByAgeGroup;
  const perHousehold = AGE_GROUPS.reduce((sum, age) => sum + (HOUSEHOLD_RULES.members[type][age] * perMille[age]) / 1000, 0);
  return perHousehold / householdSize(type);
}

/** Calibrated reduced-mobility share per band and household type: the legacy mix averages to the legacy share. */
const REDUCED_MOBILITY_SHARE: Readonly<Record<HousingIncomeBand, Readonly<Record<HouseholdType, number>>>> = Object.freeze(
  Object.fromEntries(TRAVEL_BANDS.map((band) => {
    const shares = residentShares(band);
    const averageRaw = HOUSEHOLD_TYPES.reduce((sum, type) => sum + shares[type] * rawReducedMobilityShare(type), 0);
    return [band, Object.freeze(Object.fromEntries(HOUSEHOLD_TYPES.map((type) => [
      type,
      averageRaw > 0 ? clamp01((rawReducedMobilityShare(type) * TRAVEL_DEMAND_RULES.legacyReducedMobilityShare) / averageRaw) : 0,
    ])) as Record<HouseholdType, number>)];
  })) as Record<HousingIncomeBand, Readonly<Record<HouseholdType, number>>>,
);

/**
 * Car ownership for travelers of one household type in one band. The type's
 * non-ownership factor scales the band's non-ownership share, normalised over
 * the non-reduced travelers of the legacy mix, so the band average over those
 * travelers is the legacy car ownership exactly and no value exceeds 1.
 */
const CAR_OWNERSHIP: Readonly<Record<HousingIncomeBand, Readonly<Record<HouseholdType, number>>>> = Object.freeze(
  Object.fromEntries(TRAVEL_BANDS.map((band) => {
    const shares = residentShares(band);
    const reduced = REDUCED_MOBILITY_SHARE[band];
    const mobileWeight = HOUSEHOLD_TYPES.reduce((sum, type) => sum + shares[type] * (1 - reduced[type]), 0);
    const averageFactor = HOUSEHOLD_TYPES.reduce(
      (sum, type) => sum + shares[type] * (1 - reduced[type]) * TRAVEL_DEMAND_RULES.carNonOwnershipFactorPerMilleByType[type],
      0,
    ) / mobileWeight;
    const nonOwnership = 1 - TRAVEL_DEMAND_RULES.legacyCarOwnershipByBand[band];
    return [band, Object.freeze(Object.fromEntries(HOUSEHOLD_TYPES.map((type) => [
      type,
      clamp01(1 - (nonOwnership * TRAVEL_DEMAND_RULES.carNonOwnershipFactorPerMilleByType[type]) / averageFactor),
    ])) as Record<HouseholdType, number>)];
  })) as Record<HousingIncomeBand, Readonly<Record<HouseholdType, number>>>,
);

export function householdCarOwnership(band: HousingIncomeBand, type: HouseholdType): number {
  return CAR_OWNERSHIP[band][type];
}

export function householdReducedMobilityShare(band: HousingIncomeBand, type: HouseholdType): number {
  return REDUCED_MOBILITY_SHARE[band][type];
}

const cohortSortKey = (cohort: TravelDemandCohort): string => `${cohort.buildingId}|${cohort.band}|${cohort.type}`;
// Code-unit order, deliberately not localeCompare: it matches the registry
// snapshot's own sort and cannot vary with the host locale.
const byCodeUnit = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

/**
 * Derives per-building travel demand from household cohorts, iterating in
 * canonical (building, band, type) order so input order and save/load float
 * history cannot change a sum. Multipliers are quantised to 1e-4: a drift
 * smaller than half a quantum keeps the exact legacy weight, as with the
 * income mix in the live core.
 */
export function deriveTravelDemand(cohorts: readonly TravelDemandCohort[]): ReadonlyMap<string, BuildingTravelDemand> {
  const ordered = [...cohorts].sort((a, b) => byCodeUnit(cohortSortKey(a), cohortSortKey(b)));
  const accumulated = new Map<string, { people: number; commute: number; shopping: number; legacyCommute: number; legacyShopping: number; segments: TravelDemandSegmentCohort[] }>();
  for (const cohort of ordered) {
    if (!Number.isFinite(cohort.households) || cohort.households <= 0) continue;
    const people = cohort.households * householdSize(cohort.type);
    if (!(people > 0)) continue;
    const entry = accumulated.get(cohort.buildingId) ?? { people: 0, commute: 0, shopping: 0, legacyCommute: 0, legacyShopping: 0, segments: [] };
    entry.people += people;
    entry.commute += (people * TRAVEL_DEMAND_RULES.commuteTripsPerMilleByType[cohort.type]) / 1000;
    entry.shopping += (people * TRAVEL_DEMAND_RULES.shoppingTripsPerMilleByType[cohort.type]) / 1000;
    entry.legacyCommute += people * LEGACY_COMMUTE_RATE[cohort.band];
    entry.legacyShopping += people * LEGACY_SHOPPING_RATE[cohort.band];
    entry.segments.push(Object.freeze({
      band: cohort.band,
      type: cohort.type,
      people,
      carOwnership: householdCarOwnership(cohort.band, cohort.type),
      reducedMobilityShare: householdReducedMobilityShare(cohort.band, cohort.type),
    }));
    accumulated.set(cohort.buildingId, entry);
  }
  const demand = new Map<string, BuildingTravelDemand>();
  for (const buildingId of [...accumulated.keys()].sort()) {
    const entry = accumulated.get(buildingId)!;
    demand.set(buildingId, Object.freeze({
      commuteMultiplier: entry.legacyCommute > 0 ? quantise4(entry.commute / entry.legacyCommute) : 1,
      shoppingMultiplier: entry.legacyShopping > 0 ? quantise4(entry.shopping / entry.legacyShopping) : 1,
      people: entry.people,
      cohorts: Object.freeze(entry.segments),
    }));
  }
  return demand;
}

/** Whether a home's household mix is the legacy mix the band shares came from, within the 1e-4 share quantum. */
function isLegacyMix(demand: BuildingTravelDemand, bandShares: Readonly<Record<HousingIncomeBand, number>>): boolean {
  const tolerance = 0.5 / SHARE_QUANTUM + 1e-9;
  for (const band of TRAVEL_BANDS) {
    const bandPeople = demand.cohorts.filter((cohort) => cohort.band === band).reduce((sum, cohort) => sum + cohort.people, 0);
    if (Math.abs(bandPeople / demand.people - bandShares[band]) > tolerance) return false;
    if (bandPeople <= 0) continue;
    const shares = residentShares(band);
    for (const type of HOUSEHOLD_TYPES) {
      const people = demand.cohorts.filter((cohort) => cohort.band === band && cohort.type === type).reduce((sum, cohort) => sum + cohort.people, 0);
      if (Math.abs(people / demand.people - bandShares[band] * shares[type]) > tolerance) return false;
    }
  }
  return true;
}

/** The pre-Phase-8 segment split, reproduced exactly (same keys, shares and money weights). */
function legacyTravelerSegments(bandShares: Readonly<Record<HousingIncomeBand, number>>): TravelerSegmentShare[] {
  const segments: TravelerSegmentShare[] = [];
  for (const band of TRAVEL_BANDS) {
    const share = bandShares[band] * (1 - TRAVEL_DEMAND_RULES.legacyReducedMobilityShare);
    if (share <= 0) continue;
    const own = TRAVEL_DEMAND_RULES.legacyCarOwnershipByBand[band];
    const moneyWeight = TRAVEL_DEMAND_RULES.legacyMoneyWeightTicksPerCurrencyByBand[band];
    if (own > 0)
      segments.push({ key: `${band}|car`, share: share * own, moneyWeightTicksPerCurrency: moneyWeight, carAvailable: true, reducedMobility: false });
    if (own < 1)
      segments.push({ key: `${band}|no-car`, share: share * (1 - own), moneyWeightTicksPerCurrency: moneyWeight, carAvailable: false, reducedMobility: false });
  }
  segments.push({
    key: 'reduced-mobility',
    share: TRAVEL_DEMAND_RULES.legacyReducedMobilityShare,
    moneyWeightTicksPerCurrency: TRAVEL_DEMAND_RULES.legacyMoneyWeightTicksPerCurrencyByBand.middle,
    carAvailable: true,
    reducedMobility: true,
  });
  return segments;
}

/**
 * Splits one trip's travelers at its origin home. Without household demand —
 * or at a home whose mix still equals the legacy mix — the split is the
 * legacy one bit for bit. Otherwise each household cohort contributes its
 * people share (quantised to 1e-4, like the legacy income mix), carved into
 * its calibrated car/no-car mobile share and reduced-mobility share; reduced
 * segments keep the legacy middle-band money weight and a car available, as
 * the legacy reduced segment did.
 */
export function buildTravelerSegments(
  demand: BuildingTravelDemand | undefined,
  bandShares: Readonly<Record<HousingIncomeBand, number>>,
): readonly TravelerSegmentShare[] {
  if (!demand || demand.people <= 0 || isLegacyMix(demand, bandShares)) return legacyTravelerSegments(bandShares);
  const segments: TravelerSegmentShare[] = [];
  for (const cohort of demand.cohorts) {
    const share = quantise4(cohort.people / demand.people);
    if (share <= 0) continue;
    const moneyWeight = TRAVEL_DEMAND_RULES.legacyMoneyWeightTicksPerCurrencyByBand[cohort.band];
    const reducedShare = share * cohort.reducedMobilityShare;
    const mobileShare = share - reducedShare;
    if (mobileShare > 0) {
      const carShare = mobileShare * cohort.carOwnership;
      if (carShare > 0)
        segments.push({ key: `${cohort.band}|${cohort.type}|car`, share: carShare, moneyWeightTicksPerCurrency: moneyWeight, carAvailable: true, reducedMobility: false });
      const noCarShare = mobileShare * (1 - cohort.carOwnership);
      if (noCarShare > 0)
        segments.push({ key: `${cohort.band}|${cohort.type}|no-car`, share: noCarShare, moneyWeightTicksPerCurrency: moneyWeight, carAvailable: false, reducedMobility: false });
    }
    if (reducedShare > 0)
      segments.push({
        key: `${cohort.band}|${cohort.type}|reduced-mobility`,
        share: reducedShare,
        moneyWeightTicksPerCurrency: TRAVEL_DEMAND_RULES.legacyMoneyWeightTicksPerCurrencyByBand.middle,
        carAvailable: true,
        reducedMobility: true,
      });
  }
  return segments;
}

export class TripGenerationSystem {
  private readonly random: SeededRandom;
  private nextTripId = 1;
  private demandWeightMode: TripDemandWeightMode;

  constructor(seed: number, demandWeightMode: TripDemandWeightMode = 'exact') {
    this.random = new SeededRandom(seed ^ 0x5f3759df);
    this.demandWeightMode = demandWeightMode;
  }

  setDemandWeightMode(mode: TripDemandWeightMode): void {
    this.demandWeightMode = mode;
  }

  /**
   * `demand` is the optional Phase 8 per-home derivation. Absent, every home
   * keeps the legacy equal weight — the frozen V7 oracle and direct callers
   * are untouched. With demand, destinations are still drawn for every home
   * in the legacy order (the RNG stream is unchanged); only weights move:
   * commute weight is the employed pool redistributed by commute multiplier
   * (a zero-multiplier home draws its destination but emits no trip), and
   * shopping weight scales by the shopping multiplier. When every multiplier
   * quantises to 1 the weights are the legacy ones bit for bit.
   */
  generate(tick: number, buildings: readonly Building[], population: number, employed: number, demand?: ReadonlyMap<string, BuildingTravelDemand>): TripRequest[] {
    const occupied = buildings.filter((building) => building.status === 'occupied').slice().sort((a, b) => a.id.localeCompare(b.id));
    const homes = occupied.filter((building) => building.zone === 'residential');
    const jobs = occupied.filter((building) => building.zone === 'commercial' || building.zone === 'industrial');
    const shops = occupied.filter((building) => building.zone === 'commercial');
    if (homes.length === 0) return [];

    const trips: TripRequest[] = [];
    const employedPool = Math.max(0, employed);
    const shopperPool = Math.max(0, Math.round(Math.max(0, population) * 0.25));
    const commuterWeight = this.demandWeightMode === 'legacy-rounded'
      ? Math.max(1, Math.ceil(employedPool / homes.length))
      : employedPool / homes.length;
    const shoppingWeight = this.demandWeightMode === 'legacy-rounded'
      ? Math.max(1, Math.ceil(shopperPool / homes.length))
      : shopperPool / homes.length;

    const commuteMultipliers = demand ? homes.map((home) => demand.get(home.id)?.commuteMultiplier ?? 1) : undefined;
    const commuteIsLegacy = !commuteMultipliers || commuteMultipliers.every((multiplier) => multiplier === 1);
    const commuteTotalMultiplier = commuteMultipliers && !commuteIsLegacy
      ? commuteMultipliers.reduce((sum, multiplier) => sum + multiplier, 0)
      : 0;
    const commuteTarget = this.demandWeightMode === 'legacy-rounded' ? homes.length * commuterWeight : employedPool;
    const shoppingMultipliers = demand ? homes.map((home) => demand.get(home.id)?.shoppingMultiplier ?? 1) : undefined;

    if (jobs.length > 0 && employed > 0) {
      for (let i = 0; i < homes.length; i++) {
        const home = homes[i];
        if (!home) continue;
        const offset = this.random.nextInt(jobs.length);
        const destination = jobs[(i + offset) % jobs.length];
        if (!destination) continue;
        const multiplier = commuteMultipliers?.[i] ?? 1;
        const weight = commuteIsLegacy
          ? commuterWeight
          : commuteTotalMultiplier > 0
            ? (commuteTarget * multiplier) / commuteTotalMultiplier
            : 0;
        if (weight <= 0) continue;
        trips.push(this.createTrip(tick, home.id, destination.id, weight, 'commute'));
      }
    }

    if (shops.length > 0 && shopperPool > 0) {
      for (let i = 0; i < homes.length; i++) {
        const home = homes[i];
        if (!home) continue;
        const offset = this.random.nextInt(shops.length);
        const destination = shops[(i + offset) % shops.length];
        if (!destination) continue;
        const weight = shoppingMultipliers ? shoppingWeight * (shoppingMultipliers[i] ?? 1) : shoppingWeight;
        if (weight <= 0) continue;
        trips.push(this.createTrip(tick, home.id, destination.id, weight, 'shopping'));
      }
    }

    return trips.sort((a, b) => a.id.localeCompare(b.id));
  }

  getRandomState(): number {
    return this.random.getState();
  }

  restoreRandomState(state: number, nextTripId: number): void {
    if (!Number.isSafeInteger(nextTripId) || nextTripId < 1)
      throw new Error('invalid trip ID counter');
    this.random.setState(state);
    this.nextTripId = nextTripId;
  }

  getNextTripId(): number {
    return this.nextTripId;
  }

  private createTrip(tick: number, originBuildingId: string, destinationBuildingId: string, travelerWeight: number, purpose: TripPurpose): TripRequest {
    if (this.nextTripId >= Number.MAX_SAFE_INTEGER)
      throw new Error('trip ID space exhausted');
    return {
      id: `trip:${this.nextTripId++}`,
      originBuildingId,
      destinationBuildingId,
      departureTick: tick,
      travelerWeight,
      purpose,
    };
  }
}
