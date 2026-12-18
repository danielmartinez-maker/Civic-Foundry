import { UNIT_STATES, type UnitState } from "../../data/economy.ts";
import type { BuildingUnits } from "../development/PropertyMarketSystem.ts";
import { clamp01 } from "../core/types.ts";

export type HousingIncomeBand = "lower" | "middle" | "upper";
export type HousingTenure = "renter" | "owner";

export type HousingBandProfile = Readonly<{
  share: number;
  monthlyIncome: number;
  maxHousingBurden: number;
}>;

export type HousingQualityInputs = Readonly<{
  personAccessibility: number;
  serviceQuality: number;
  neighborhoodQuality: number;
  utilityRatio: number;
}>;

export const HOUSING_BANDS: readonly HousingIncomeBand[] = Object.freeze([
  "lower",
  "middle",
  "upper",
]);
export const HOUSING_ALLOCATION_ORDER: readonly HousingIncomeBand[] =
  Object.freeze(["upper", "middle", "lower"]);
export const HOUSING_TENURES: readonly HousingTenure[] = Object.freeze([
  "renter",
  "owner",
]);

export const HOUSING_BAND_PROFILES: Readonly<
  Record<HousingIncomeBand, HousingBandProfile>
> = Object.freeze({
  lower: Object.freeze({
    share: 0.45,
    monthlyIncome: 1_500,
    maxHousingBurden: 0.35,
  }),
  middle: Object.freeze({
    share: 0.4,
    monthlyIncome: 2_600,
    maxHousingBurden: 0.32,
  }),
  upper: Object.freeze({
    share: 0.15,
    monthlyIncome: 4_500,
    maxHousingBurden: 0.28,
  }),
});

export const DESIRED_TENURE_SHARES: Readonly<
  Record<HousingIncomeBand, Readonly<Record<HousingTenure, number>>>
> = Object.freeze({
  lower: Object.freeze({ renter: 0.8, owner: 0.2 }),
  middle: Object.freeze({ renter: 0.5, owner: 0.5 }),
  upper: Object.freeze({ renter: 0.3, owner: 0.7 }),
});

function requireFiniteNonNegative(name: string, value: number): void {
  if (!Number.isFinite(value) || value < 0)
    throw new Error(`${name} must be finite and non-negative`);
}

function requireFinite(name: string, value: number): void {
  if (!Number.isFinite(value)) throw new Error(`${name} must be finite`);
}

/** Monthly spending ceiling used to report listings within each income band's budget. */
export function housingMonthlyBudget(band: HousingIncomeBand): number {
  const profile = HOUSING_BAND_PROFILES[band];
  return (
    Math.round(profile.monthlyIncome * profile.maxHousingBurden * 100) / 100
  );
}

export function housingBurden(
  monthlyCost: number,
  band: HousingIncomeBand,
): number {
  requireFiniteNonNegative("monthlyCost", monthlyCost);
  return monthlyCost / HOUSING_BAND_PROFILES[band].monthlyIncome;
}

export function housingAffordabilityScore(
  monthlyCost: number,
  band: HousingIncomeBand,
): number {
  const profile = HOUSING_BAND_PROFILES[band];
  const burden = housingBurden(monthlyCost, band);
  return clamp01(
    (2 * profile.maxHousingBurden - burden) / profile.maxHousingBurden,
  );
}

export function housingQualityScore(inputs: HousingQualityInputs): number {
  requireFinite("personAccessibility", inputs.personAccessibility);
  requireFinite("serviceQuality", inputs.serviceQuality);
  requireFinite("neighborhoodQuality", inputs.neighborhoodQuality);
  requireFinite("utilityRatio", inputs.utilityRatio);
  return clamp01(
    0.3 * clamp01(inputs.neighborhoodQuality) +
      0.25 * clamp01(inputs.serviceQuality) +
      0.25 * clamp01(inputs.personAccessibility) +
      0.2 * clamp01(inputs.utilityRatio),
  );
}

export function housingTenurePreferenceScore(
  band: HousingIncomeBand,
  preferredTenure: HousingTenure,
  optionTenure: HousingTenure,
): number {
  return optionTenure === preferredTenure
    ? 1
    : DESIRED_TENURE_SHARES[band][optionTenure];
}

export function housingCandidateScore(
  monthlyCost: number,
  band: HousingIncomeBand,
  preferredTenure: HousingTenure,
  optionTenure: HousingTenure,
  quality: HousingQualityInputs,
): number {
  return clamp01(
    0.55 * housingAffordabilityScore(monthlyCost, band) +
      0.3 * housingQualityScore(quality) +
      0.15 * housingTenurePreferenceScore(band, preferredTenure, optionTenure),
  );
}

export type HousingListingAssessment = Readonly<{
  units: number;
  states: Readonly<Record<UnitState, number>>;
  unknownRentalCost: number;
  unknownOwnerCost: number;
  affordableRentals: Readonly<Record<HousingIncomeBand, number>>;
  affordablePurchases: Readonly<Record<HousingIncomeBand, number>>;
}>;

/** Supply only: no new offers, transfers, occupancy or eligibility rules. */
export function assessHousingListings(
  stocks: readonly BuildingUnits[],
  costs: Readonly<
    Record<string, Readonly<{ askingRent: number; monthlyOwnerCost: number }>>
  >,
): HousingListingAssessment {
  const states = {
    owner_occupied: 0,
    rented: 0,
    listed_for_rent: 0,
    listed_for_sale: 0,
    vacant: 0,
    unavailable: 0,
  };
  const affordableRentals = { lower: 0, middle: 0, upper: 0 };
  const affordablePurchases = { lower: 0, middle: 0, upper: 0 };
  let units = 0;
  let unknownRentalCost = 0;
  let unknownOwnerCost = 0;

  const countAffordable = (
    count: number,
    price: number | undefined,
    totals: Record<HousingIncomeBand, number>,
  ): number => {
    if (!count) return 0;
    if (price === undefined || !Number.isFinite(price) || price < 0)
      return count;
    for (const band of HOUSING_BANDS) {
      if (price <= housingMonthlyBudget(band)) totals[band] += count;
    }
    return 0;
  };

  for (const stock of stocks) {
    units += stock.units;
    for (const state of UNIT_STATES) states[state] += stock.states[state];
    const price = costs[stock.buildingId];
    unknownRentalCost += countAffordable(
      stock.states.listed_for_rent,
      price?.askingRent,
      affordableRentals,
    );
    unknownOwnerCost += countAffordable(
      stock.states.listed_for_sale,
      price?.monthlyOwnerCost,
      affordablePurchases,
    );
  }
  return Object.freeze({
    units,
    states: Object.freeze(states),
    unknownRentalCost,
    unknownOwnerCost,
    affordableRentals: Object.freeze(affordableRentals),
    affordablePurchases: Object.freeze(affordablePurchases),
  });
}
