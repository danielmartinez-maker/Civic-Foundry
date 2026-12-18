import type { ZoneType } from "../core/types.ts";
import { clamp } from "../core/types.ts";
import type { Building } from "../buildings/BuildingSystem.ts";
import { definitionForBuilding } from "../buildings/BuildingSystem.ts";

export type TaxRates = Record<ZoneType, number>;
export type TaxRevenue = Readonly<{
  residential: number;
  commercial: number;
  industrial: number;
  total: number;
}>;

export const TAX_ZONES = ["residential", "commercial", "industrial"] as const;
type TaxBases = Record<ZoneType, { occupied: number; taxBase: number }>;

function validDraft(input: unknown): input is TaxRates {
  if (!input || typeof input !== "object" || Array.isArray(input)) return false;
  const rates = input as Record<string, unknown>;
  return (
    Object.keys(rates).length === TAX_ZONES.length &&
    TAX_ZONES.every((zone) => {
      const rate = rates[zone];
      return (
        Object.hasOwn(rates, zone) &&
        typeof rate === "number" &&
        Number.isFinite(rate) &&
        rate >= 0 &&
        rate <= 0.25
      );
    })
  );
}

export function reconciledTaxCollection(
  recorded: TaxRevenue,
  actualTotal: number,
): TaxRevenue | null {
  const amounts = [
    recorded.residential,
    recorded.commercial,
    recorded.industrial,
    recorded.total,
    actualTotal,
  ];
  if (!amounts.every((value) => Number.isFinite(value) && value >= 0))
    return null;
  const sum = recorded.residential + recorded.commercial + recorded.industrial;
  // Each amount comes from the same settlement, but interleaved floating sums can round differently.
  const tolerance = Math.max(1e-8, Math.abs(actualTotal) * 1e-12);
  return Math.abs(sum - actualTotal) <= tolerance &&
    Math.abs(recorded.total - actualTotal) <= tolerance
    ? { ...recorded }
    : null;
}

export class TaxSystem {
  private rates: TaxRates = {
    residential: 0.1,
    commercial: 0.1,
    industrial: 0.1,
  };

  setRate(zone: ZoneType, rate: number): void {
    this.rates[zone] = clamp(Number.isFinite(rate) ? rate : 0.1, 0, 0.25);
  }

  getRate(zone: ZoneType): number {
    return this.rates[zone];
  }

  getRates(): TaxRates {
    return { ...this.rates };
  }

  calculateRevenue(buildings: readonly Building[]): TaxRevenue {
    return this.assess(buildings, this.rates);
  }

  previewScenario(buildings: readonly Building[], draft: unknown) {
    if (!validDraft(draft)) return null;
    const bases: TaxBases = {
      residential: { occupied: 0, taxBase: 0 },
      commercial: { occupied: 0, taxBase: 0 },
      industrial: { occupied: 0, taxBase: 0 },
    };
    return {
      bases,
      current: this.assess(buildings, this.rates, bases),
      proposed: this.assess(buildings, draft),
    };
  }

  applyScenario(draft: unknown): boolean {
    if (!validDraft(draft)) return false;
    this.restoreRates(draft);
    return true;
  }

  private assess(
    buildings: readonly Building[],
    rates: TaxRates,
    bases?: TaxBases,
  ): TaxRevenue {
    const revenue = { residential: 0, commercial: 0, industrial: 0, total: 0 };
    for (const building of buildings) {
      if (building.status !== "occupied") continue;
      const base = definitionForBuilding(building).taxBase;
      if (bases) {
        const aggregate = bases[building.zone];
        aggregate.occupied++;
        aggregate.taxBase += base;
      }
      const value = base * rates[building.zone];
      revenue[building.zone] += value;
      revenue.total += value;
    }
    return revenue;
  }

  restoreRates(rates: TaxRates): void {
    this.setRate("residential", rates.residential);
    this.setRate("commercial", rates.commercial);
    this.setRate("industrial", rates.industrial);
  }
}
