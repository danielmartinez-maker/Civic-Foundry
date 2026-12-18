import {
  AGE_GROUPS,
  DEVELOPMENT_FINANCE_RULES,
  EDUCATION_LEVELS,
  HOUSEHOLD_TYPES,
  OWNER_KINDS,
  OWNER_KIND_LABELS,
  PLANNING_STAGES,
  PLANNING_STAGE_LABELS,
  type HouseholdType,
  type PlanningStage,
  type OwnerKind,
} from "../data/economy.ts";
import type { BuildingUnits } from "../simulation/development/PropertyMarketSystem.ts";
import {
  HOUSEHOLD_TYPE_LABELS,
  householdSize,
  type EmploymentStatus,
  type HouseholdCohort,
  type LifeCycleTotals,
  type PeopleSummary,
} from "../simulation/population/PopulationSystem.ts";
import type { LandHousingMarketSnapshot } from "../simulation/development/LandHousingMarketSystem.ts";
import type { HousingChoiceSnapshot } from "../simulation/housing/HousingChoiceSystem.ts";
import type { HousingTenureSnapshot } from "../simulation/housing/HousingTenureSystem.ts";
import type { HousingRelocationSnapshot } from "../simulation/housing/HousingRelocationSystem.ts";
import {
  assessHousingListings,
  housingAffordabilityScore,
  housingMonthlyBudget,
  type HousingIncomeBand,
} from "../simulation/housing/HousingEconomics.ts";
import type { RedevelopmentPressureSnapshot } from "../simulation/development/RedevelopmentPressureSystem.ts";
import type {
  RedevelopmentExecutionSnapshot,
  RedevelopmentExecutionDecisionReason,
} from "../simulation/development/RedevelopmentExecutionSystem.ts";
import type { SimulationCore } from "../simulation/core/SimulationCore.ts";
import { escapeHtml } from "./escapeHtml.ts";

const pct = (value: number): string =>
  Number.isFinite(value)
    ? `${Math.round(Math.max(0, Math.min(1, value)) * 100)}%`
    : "—";
const index = (value: number): string =>
  Number.isFinite(value) ? value.toFixed(2) : "—";
const number = (value: number): string =>
  Number.isFinite(value) ? value.toFixed(value >= 100 ? 0 : 1) : "—";
const money = (value: number): string =>
  Number.isFinite(value) ? `$${Math.round(value).toLocaleString()}` : "—";
const titleCase = (value: string): string =>
  value
    .split("-")
    .map((part) =>
      part.length > 0 ? part[0]!.toUpperCase() + part.slice(1) : part,
    )
    .join(" ");
const average = (values: readonly number[]): number =>
  values.length > 0
    ? values.reduce((sum, value) => sum + value, 0) / values.length
    : 0;

const COMPARISON_BANDS = ["lower", "middle", "upper"] as const;

export type HousingComparison = Readonly<{
  tick: number;
  housedResidents: number;
  unplacedResidents: number;
  costBurdenShare: number | null;
  bands: Readonly<
    Record<HousingIncomeBand, Readonly<{ housed: number; unplaced: number }>>
  >;
}>;

/** Keep only the scalar values displayed; never retain the simulation snapshot. */
export function captureHousingComparison(
  tick: number,
  relocation: HousingRelocationSnapshot,
): HousingComparison {
  const band = (id: HousingIncomeBand) => ({
    housed: relocation.byBand[id].housedResidents,
    unplaced: relocation.byBand[id].unplacedResidents,
  });
  return {
    tick,
    housedResidents: relocation.housedResidents,
    unplacedResidents: relocation.unplacedResidents,
    costBurdenShare:
      relocation.housedResidents > 0
        ? relocation.costBurdenedResidents / relocation.housedResidents
        : null,
    bands: {
      lower: band("lower"),
      middle: band("middle"),
      upper: band("upper"),
    },
  };
}

export function renderHousingComparison(
  baseline: HousingComparison,
  current: HousingComparison,
): string {
  const row = (
    label: string,
    from: number | null,
    to: number | null,
    share = false,
  ) => {
    const scale = share ? 100 : 1;
    const value = (n: number | null) =>
      n === null
        ? "Unavailable"
        : `${(n * scale).toFixed(1)}${share ? "%" : ""}`;
    const delta = from === null || to === null ? null : (to - from) * scale;
    const change =
      delta === null
        ? "Unavailable"
        : `${Math.abs(delta) < 0.05 ? "0.0" : `${delta > 0 ? "+" : ""}${delta.toFixed(1)}`}${share ? " pp" : ""}`;
    return `<div class="economy-row"><span>${label}</span><strong>${value(from)} → ${value(to)} (${change})</strong></div>`;
  };
  const bands = COMPARISON_BANDS.map((id) => {
    const label = titleCase(id);
    return (
      row(
        `${label} income housed`,
        baseline.bands[id].housed,
        current.bands[id].housed,
      ) +
      row(
        `${label} income unplaced`,
        baseline.bands[id].unplaced,
        current.bands[id].unplaced,
      )
    );
  });
  return `<p>Baseline tick ${baseline.tick} → Current tick ${current.tick} (change)</p>
    <p>Source: Housing Relocation placements. Counts are residents; cost burden share is among housed residents. pp = percentage points.</p>
    ${row("Housed residents", baseline.housedResidents, current.housedResidents)}
    ${row("Unplaced residents", baseline.unplacedResidents, current.unplacedResidents)}
    ${row("Cost burden share", baseline.costBurdenShare, current.costBurdenShare, true)}
    ${bands.join("")}`;
}

/** 7R: the city's housing units, owners and property transfers. */
export type RealEstateView = Readonly<{
  units: readonly BuildingUnits[];
  owners: Readonly<Record<OwnerKind, number>>;
  transfers: number;
  transferVolume: number;
  transferTaxes: number;
  markets?: PropertyMarketsView;
  mortgages?: MortgagesView;
  development?: DevelopmentFinanceView;
  planning?: PlanningView;
  redevelopment?: RedevelopmentView;
}>;

/** 7R.9: redevelopment safeguards and what displaced households were paid. */
export type RedevelopmentView = Readonly<{
  approved: number;
  blocked: Readonly<
    Record<
      "relocation-capacity" | "lower-income-protection" | "net-loss-of-homes",
      number
    >
  >;
  displacedRenters: number;
  displacedOwners: number;
  assistancePaid: number;
  buyoutsPaid: number;
}>;

/** 7R.8: applications moving through the planning stages. */
export type PlanningView = Readonly<{
  applications: number;
  byStage: Readonly<Record<PlanningStage, number>>;
  variances: number;
  expired: number;
  started: number;
  financingFailed: number;
}>;

/** 7R.6/7R.7: the development pipeline, its lenders and contractors. */
export type DevelopmentFinanceView = Readonly<{
  activeProjects: number;
  constructionLoans: number;
  crewsInUse: number;
  crewCapacity: number;
  escalation: number;
  completed: number;
  cancelled: number;
  deferredForContractors: number;
  refusedFinancing: number;
  refusedEquity: number;
}>;

/** 7R.5: the household mortgage book. */
export type MortgagesView = Readonly<{
  activeLoans: number;
  outstanding: number;
  averageRate: number;
  originated: number;
  cashPurchases: number;
  rejectedApplications: Readonly<Record<"lower" | "middle" | "upper", number>>;
}>;

/** 7R.3/7R.4: the rental and for-sale markets. */
export type PropertyMarketsView = Readonly<{
  priceIndex: number;
  averageRentPremium: number;
  comparables: number;
  leasesSigned: number;
  homesSold: number;
  rentCollected: number;
  saleVolume: number;
}>;

export class LandHousingPanel {
  render(
    market: LandHousingMarketSnapshot,
    housing: HousingChoiceSnapshot,
    tenure: HousingTenureSnapshot,
    relocation: HousingRelocationSnapshot,
    pressure: RedevelopmentPressureSnapshot,
    execution: RedevelopmentExecutionSnapshot,
    realEstate?: RealEstateView,
    people?: PeopleSummary & { lifeCycle?: LifeCycleTotals },
  ): string {
    const rows: [string, string][] = [];
    if (people) {
      const decimal = (value: number): string => value.toFixed(1);
      const share = (value: number): string =>
        `${Math.round(people.people > 0 ? (value / people.people) * 100 : 0)}%`;
      const leading = (
        Object.entries(people.byType) as [
          keyof typeof HOUSEHOLD_TYPE_LABELS,
          number,
        ][]
      )
        .filter(([, count]) => count > 0)
        .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
        .slice(0, 3)
        .map(
          ([type, count]) => `${decimal(count)} ${HOUSEHOLD_TYPE_LABELS[type]}`,
        )
        .join(" · ");
      const grownUps =
        people.byEducation.basic +
        people.byEducation.secondary +
        people.byEducation.tertiary;
      rows.push(
        [
          "Households",
          `${decimal(people.households)} households · ${people.averageHouseholdSize.toFixed(2)} people each${leading ? ` · ${leading}` : ""}`,
        ],
        [
          "People by age",
          `${decimal(people.byAge.child)} children · ${decimal(people.byAge.youth)} youth · ${decimal(people.byAge.adult)} adults · ${decimal(people.byAge.senior)} seniors`,
        ],
        [
          "What people do",
          `${share(people.byStatus.employed)} working · ${share(people.byStatus.unemployed)} looking for work · ${share(people.byStatus.student)} in school · ${share(people.byStatus.retired)} retired`,
        ],
        [
          "Education",
          `${Math.round(grownUps > 0 ? (people.byEducation.tertiary / grownUps) * 100 : 0)}% degree · ${Math.round(grownUps > 0 ? (people.byEducation.secondary / grownUps) * 100 : 0)}% secondary · ${Math.round(grownUps > 0 ? (people.byEducation.basic / grownUps) * 100 : 0)}% basic`,
        ],
        ...(people.lifeCycle
          ? [
              [
                "Life events",
                `${Math.round(people.lifeCycle.births)} born · ${Math.round(people.lifeCycle.deaths)} died · ${decimal(people.lifeCycle.graduations)} graduated · ${decimal(people.lifeCycle.retirements)} retired · ${decimal(people.lifeCycle.leftHome)} left home`,
              ] as [string, string],
            ]
          : []),
        [
          "Household money",
          `${money(people.averageSavings)} average savings · ${decimal(people.householdsInDebt)} households in debt owing ${money(people.totalDebt)} · ${decimal(people.vehicles)} cars`,
        ],
      );
    }
    for (const zone of ["residential", "commercial", "industrial"] as const) {
      const item = market.zones[zone];
      rows.push([
        `${zone[0]!.toUpperCase()}${zone.slice(1)} market`,
        `Pressure ${index(item.marketPressure)} · Rent index ${index(item.rentIndex)} · Vacancy ${pct(item.vacancyRate)} · Land value ${index(item.landValueIndex)}`,
      ]);
    }

    rows.push(
      ["Physical capacity", number(housing.physicalCapacity)],
      [
        "Effective affordable capacity",
        number(housing.effectiveAffordableCapacity),
      ],
      [
        "Housed / population",
        `${number(housing.housedResidents)} / ${number(housing.population)}`,
      ],
      ["Unplaced residents", number(housing.unplacedResidents)],
      ["Affordability", pct(housing.affordabilityIndex)],
      [
        "Cost burden",
        `${pct(housing.costBurdenShare)} · ${number(housing.costBurdenedResidents)} residents`,
      ],
    );

    for (const band of ["lower", "middle", "upper"] as const) {
      const item = housing.byBand[band];
      const relocationBand = relocation.byBand[band];
      rows.push([
        `${band[0]!.toUpperCase()}${band.slice(1)} income`,
        `${number(item.assignedResidents)}/${number(item.targetResidents)} housed · ${number(item.unplacedResidents)} unplaced · ${pct(item.averageRentBurden)} average rent burden · ${number(relocationBand.renterResidents)} renter / ${number(relocationBand.ownerResidents)} owner`,
      ]);
    }

    const tenureBuildings = Object.values(tenure.byBuilding);
    const lowerIncomeAffordableSlack = tenure.options.reduce((sum, option) => {
      if (housingAffordabilityScore(option.monthlyCost, "lower") <= 0)
        return sum;
      const building = relocation.byBuilding[option.buildingId];
      const assigned =
        option.tenure === "renter"
          ? (building?.renterResidents ?? 0)
          : (building?.ownerResidents ?? 0);
      return sum + Math.max(0, option.capacity - assigned);
    }, 0);

    rows.push(
      [
        "Renter share",
        `${pct(relocation.renterShare)} · ${number(relocation.renterResidents)} residents`,
      ],
      [
        "Owner share",
        `${pct(relocation.ownerShare)} · ${number(relocation.ownerResidents)} residents`,
      ],
      ["Rental vacancy", pct(relocation.rentalVacancyRate)],
      ["Ownership vacancy", pct(relocation.ownershipVacancyRate)],
      [
        "Average asking rent",
        money(average(tenureBuildings.map((item) => item.askingRent))),
      ],
      [
        "Average owner cost",
        money(average(tenureBuildings.map((item) => item.monthlyOwnerCost))),
      ],
      ["Financing rate", pct(tenure.marketInterestRate)],
      ["Moved this cycle", number(relocation.movedResidentsThisCycle)],
      ["Displaced this cycle", number(relocation.displacedResidentsThisCycle)],
      [
        "Rehoused displaced",
        number(relocation.rehousedDisplacedResidentsThisCycle),
      ],
      ["Failed searches", number(relocation.failedSearchResidentsThisCycle)],
      ["Lower-income affordable slack", number(lowerIncomeAffordableSlack)],
    );

    const reasonCounts = new Map<
      RedevelopmentExecutionDecisionReason,
      number
    >();
    for (const decision of execution.decisions) {
      reasonCounts.set(
        decision.reason,
        (reasonCounts.get(decision.reason) ?? 0) + 1,
      );
    }
    const admitted = reasonCounts.get("admitted") ?? 0;
    const blockerSummary = [...reasonCounts.entries()]
      .filter(([reason]) => reason !== "admitted")
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([reason, count]) => `${titleCase(reason)} ${count}`)
      .join(" · ");

    rows.push(
      [
        "High-pressure parcels",
        `${pressure.highPressureCount} · average pressure ${index(pressure.averagePressure)}`,
      ],
      ["Redevelopment ready", `${admitted}`],
      ["Redevelopment blockers", blockerSummary || "None"],
    );

    if (realEstate) {
      const listings = assessHousingListings(
        realEstate.units,
        tenure.byBuilding,
      );
      const { units, states } = listings;
      rows.push(
        [
          "Housing units",
          `${units} units · ${states.owner_occupied} owner-occupied · ${states.rented} rented`,
        ],
        [
          "Homes on the market",
          `${states.listed_for_rent} for rent · ${states.listed_for_sale} for sale`,
        ],
        [
          "Empty but off market",
          `${states.vacant} unlisted · ${states.unavailable} unavailable`,
        ],
        [
          "Missing monthly costs",
          `${listings.unknownRentalCost} rental listings · ${listings.unknownOwnerCost} sale listings`,
        ],
      );
      for (const band of COMPARISON_BANDS) {
        rows.push([
          `${titleCase(band)} income budget (${money(housingMonthlyBudget(band))}/mo)`,
          `${listings.affordableRentals[band]} rentals · ${listings.affordablePurchases[band]} for sale within estimated monthly budget`,
        ]);
      }
      rows.push([
        "Property owners",
        OWNER_KINDS.filter((kind) => realEstate.owners[kind] > 0)
          .map(
            (kind) =>
              `${realEstate.owners[kind]} ${OWNER_KIND_LABELS[kind].toLowerCase()}`,
          )
          .join(" · ") || "None registered",
      ]);
      const markets = realEstate.markets;
      if (markets) {
        rows.push([
          "Rental market",
          `${markets.leasesSigned} leases signed · rents at ${Math.round(markets.averageRentPremium * 100)}% of appraisal · ${money(markets.rentCollected)} collected`,
        ]);
        rows.push([
          "Home sales",
          `${markets.homesSold} sold · ${money(markets.saleVolume)} volume · price index ${markets.priceIndex.toFixed(2)} from ${markets.comparables} comparables`,
        ]);
      }
      const mortgages = realEstate.mortgages;
      if (mortgages) {
        const rejected = mortgages.rejectedApplications;
        const turnedDown = (["lower", "middle", "upper"] as const)
          .filter((band) => rejected[band] > 0)
          .map((band) => `${rejected[band]} ${band}-income`)
          .join(" · ");
        rows.push([
          "Mortgages",
          `${mortgages.activeLoans} active · ${money(mortgages.outstanding)} owed · ${(mortgages.averageRate * 100).toFixed(2)}% average rate · ${mortgages.cashPurchases} cash buys`,
        ]);
        rows.push(["Loans turned down", turnedDown || "None"]);
      }
      const planning = realEstate.planning;
      if (planning) {
        const stages = PLANNING_STAGES.filter(
          (stage) => planning.byStage[stage] > 0,
        )
          .map(
            (stage) =>
              `${planning.byStage[stage]} ${PLANNING_STAGE_LABELS[stage].toLowerCase()}`,
          )
          .join(" · ");
        rows.push([
          "Planning applications",
          `${planning.applications} open${stages ? ` · ${stages}` : ""}`,
        ]);
        rows.push([
          "Permits",
          `${planning.started} built · ${planning.variances} variances · ${planning.financingFailed} financing failures · ${planning.expired} lapsed`,
        ]);
      }
      const redevelopment = realEstate.redevelopment;
      if (redevelopment) {
        const blocked = redevelopment.blocked;
        rows.push([
          "Redevelopment safeguards",
          `${redevelopment.approved} allowed · ${blocked["relocation-capacity"]} no room to relocate · ${blocked["lower-income-protection"]} too few affordable rentals · ${blocked["net-loss-of-homes"]} fewer homes`,
        ]);
        rows.push([
          "Displacement",
          `${redevelopment.displacedRenters} renters · ${redevelopment.displacedOwners} owners · ${money(redevelopment.assistancePaid)} relocation aid · ${money(redevelopment.buyoutsPaid)} buyouts`,
        ]);
      }
      const development = realEstate.development;
      if (development) {
        rows.push([
          "Development pipeline",
          `${development.activeProjects} projects · ${money(development.constructionLoans)} construction loans · ${development.crewsInUse}/${development.crewCapacity} crews${development.escalation > 0 ? ` · costs +${Math.round(development.escalation * 100)}%` : ""}`,
        ]);
        rows.push([
          "Projects stopped",
          `${development.deferredForContractors} waiting for contractors · ${development.refusedFinancing} refused by lenders · ${development.refusedEquity} short of equity · ${development.completed} completed`,
        ]);
      }
      rows.push([
        "Property transfers",
        `${realEstate.transfers} · ${money(realEstate.transferVolume)} traded · ${money(realEstate.transferTaxes)} transfer tax`,
      ]);
    }

    return `<div class="economy-grid">${rows.map(([label, value]) => `<div class="economy-row"><span>${escapeHtml(label)}</span><strong>${escapeHtml(value)}</strong></div>`).join("")}</div>`;
  }
}

// ---- City dashboards: presentation only, built from existing read-only snapshots.
// The builders derive shares and totals from data the owning systems already publish
// (people summary, household cohorts, finance summaries and snapshots, the property
// ledger); they never write back and never invent a number the snapshots do not carry.
// Life-cycle figures are the registry's cumulative totals: no monthly history is
// persisted, so no last-12-months trend can be shown without a new save version.

const INCOME_BANDS: readonly HousingIncomeBand[] = Object.freeze([
  "lower",
  "middle",
  "upper",
]);

// Dashboard-only formatters for counts and rates that are not shares: finite values render
// exactly as before, non-finite values render as a dash instead of NaN/Infinity or an invented 0.
const integer = (value: number): string =>
  Number.isFinite(value) ? String(Math.round(value)) : "—";
const percentPoints = (value: number): string =>
  Number.isFinite(value) ? `${Math.round(value * 100)}%` : "—";
const percentFixed = (value: number): string =>
  Number.isFinite(value) ? `${(value * 100).toFixed(2)}%` : "—";

export type HouseholdsPeopleInput = Readonly<{
  people: PeopleSummary & Readonly<{ lifeCycle: LifeCycleTotals }>;
  cohorts: readonly HouseholdCohort[];
  unplacedResidents: number;
}>;

export type HouseholdTypeView = Readonly<{
  type: HouseholdType;
  label: string;
  households: number;
  share: number;
  averageSize: number;
  bandShares: Readonly<Record<HousingIncomeBand, number>>;
}>;

export type HouseholdsPeopleBreakdown = Readonly<{
  label: string;
  count: number;
  share: number;
}>;

export type HouseholdsPeopleView = Readonly<{
  population: number;
  households: number;
  averageHouseholdSize: number;
  unplacedResidents: number;
  types: readonly HouseholdTypeView[];
  byAge: readonly HouseholdsPeopleBreakdown[];
  byEducation: readonly HouseholdsPeopleBreakdown[];
  byActivity: readonly HouseholdsPeopleBreakdown[];
  savings: Readonly<{
    total: number;
    average: number;
    householdsInDebt: number;
    debtShare: number;
    totalDebt: number;
  }>;
  vehicles: number;
  lifeCycle: LifeCycleTotals;
}>;

const AGE_LABELS: Readonly<Record<(typeof AGE_GROUPS)[number], string>> =
  Object.freeze({
    child: "Children",
    youth: "Youth",
    adult: "Adults",
    senior: "Seniors",
  });
const EDUCATION_LABELS: Readonly<
  Record<(typeof EDUCATION_LEVELS)[number], string>
> = Object.freeze({
  basic: "Basic",
  secondary: "Secondary",
  tertiary: "Degree",
});
const ACTIVITY_LABELS: Readonly<Record<EmploymentStatus, string>> =
  Object.freeze({
    employed: "Working",
    unemployed: "Looking for work",
    student: "In school",
    retired: "Retired",
  });
const ACTIVITY_ORDER: readonly EmploymentStatus[] = Object.freeze([
  "employed",
  "unemployed",
  "student",
  "retired",
]);

/** Households & People view model: type and income-band mix, age/education/activity, money. */
export function buildHouseholdsPeopleView(
  input: HouseholdsPeopleInput,
): HouseholdsPeopleView {
  const { people } = input;
  const shareOf = (value: number, total: number): number =>
    total > 0 ? value / total : 0;
  const bandCounts = new Map<
    HouseholdType,
    Record<HousingIncomeBand, number>
  >();
  for (const type of HOUSEHOLD_TYPES)
    bandCounts.set(type, { lower: 0, middle: 0, upper: 0 });
  // Sorted before summing so the totals round the same way on every render and after a reload.
  const cohorts = [...input.cohorts].sort(
    (a, b) =>
      a.type.localeCompare(b.type) ||
      a.band.localeCompare(b.band) ||
      a.buildingId.localeCompare(b.buildingId) ||
      a.tenure.localeCompare(b.tenure),
  );
  let totalSavingsCents = 0;
  for (const cohort of cohorts) {
    bandCounts.get(cohort.type)![cohort.band] += cohort.households;
    totalSavingsCents += cohort.households * cohort.savings;
  }
  const types = HOUSEHOLD_TYPES.map((type) => {
    const households = people.byType[type];
    const bands = bandCounts.get(type)!;
    return Object.freeze({
      type,
      label: titleCase(HOUSEHOLD_TYPE_LABELS[type]),
      households,
      share: shareOf(households, people.households),
      averageSize: householdSize(type),
      bandShares: Object.freeze({
        lower: shareOf(bands.lower, households),
        middle: shareOf(bands.middle, households),
        upper: shareOf(bands.upper, households),
      }),
    });
  });
  const grownUps = EDUCATION_LEVELS.reduce(
    (sum, level) => sum + people.byEducation[level],
    0,
  );
  const breakdown = (
    label: string,
    count: number,
    share: number,
  ): HouseholdsPeopleBreakdown => Object.freeze({ label, count, share });
  return Object.freeze({
    population: people.people,
    households: people.households,
    averageHouseholdSize: people.averageHouseholdSize,
    unplacedResidents: input.unplacedResidents,
    types: Object.freeze(types),
    byAge: Object.freeze(
      AGE_GROUPS.map((age) =>
        breakdown(
          AGE_LABELS[age],
          people.byAge[age],
          shareOf(people.byAge[age], people.people),
        ),
      ),
    ),
    byEducation: Object.freeze(
      EDUCATION_LEVELS.map((level) =>
        breakdown(
          EDUCATION_LABELS[level],
          people.byEducation[level],
          shareOf(people.byEducation[level], grownUps),
        ),
      ),
    ),
    byActivity: Object.freeze(
      ACTIVITY_ORDER.map((status) =>
        breakdown(
          ACTIVITY_LABELS[status],
          people.byStatus[status],
          shareOf(people.byStatus[status], people.people),
        ),
      ),
    ),
    savings: Object.freeze({
      total: totalSavingsCents / 100,
      average: people.averageSavings,
      householdsInDebt: people.householdsInDebt,
      debtShare: shareOf(people.householdsInDebt, people.households),
      totalDebt: people.totalDebt,
    }),
    vehicles: people.vehicles,
    lifeCycle: people.lifeCycle,
  });
}

/**
 * Builds the Households & People view-model from authoritative read-only snapshots only:
 * the people summary, the household cohort registry snapshot and the housing-choice
 * snapshot. None of those getters creates records on read, so collecting and rendering
 * between ticks never changes the serialized core (asserted in presentation-contract tests).
 */
export function collectHouseholdsPeople(
  core: SimulationCore,
): HouseholdsPeopleView {
  return buildHouseholdsPeopleView({
    people: core.peopleSummary(),
    cohorts: core.households.snapshot().cohorts,
    unplacedResidents: core.housingChoiceSnapshot.unplacedResidents,
  });
}

export class HouseholdsPeoplePanel {
  render(view: HouseholdsPeopleView): string {
    const breakdown = (items: readonly HouseholdsPeopleBreakdown[]): string =>
      items
        .map(
          (item) =>
            `${number(item.count)} ${item.label.toLowerCase()} (${pct(item.share)})`,
        )
        .join(" · ");
    const rows: [string, string][] = [
      [
        "Population",
        `${number(view.population)} people · ${number(view.households)} households · ${index(view.averageHouseholdSize)} people each`,
      ],
      ["Unplaced residents", number(view.unplacedResidents)],
    ];
    for (const type of view.types) {
      rows.push([
        type.label,
        `${number(type.households)} households (${pct(type.share)}) · ${number(type.averageSize)} people each · lower-income ${pct(type.bandShares.lower)} · middle-income ${pct(type.bandShares.middle)} · upper-income ${pct(type.bandShares.upper)}`,
      ]);
    }
    rows.push(
      ["People by age", breakdown(view.byAge)],
      ["Education", breakdown(view.byEducation)],
      ["Activity", breakdown(view.byActivity)],
      [
        "Savings & debt",
        `${money(view.savings.total)} saved in total · ${money(view.savings.average)} average · ${number(view.savings.householdsInDebt)} households in debt (${pct(view.savings.debtShare)}) owing ${money(view.savings.totalDebt)}`,
      ],
      ["Cars", number(view.vehicles)],
      [
        "Life events since founding",
        `${integer(view.lifeCycle.births)} born · ${integer(view.lifeCycle.deaths)} died · ${number(view.lifeCycle.cameOfAge)} came of age · ${number(view.lifeCycle.graduations)} graduated · ${number(view.lifeCycle.retirements)} retired · ${number(view.lifeCycle.leftHome)} left home`,
      ],
    );
    const empty = !(view.households > 0);
    return `<h3 class="dashboard-heading">Households &amp; People</h3>${empty ? '<p class="dashboard-empty">No households yet.</p>' : ""}<div class="economy-grid">${rows.map(([label, value]) => `<div class="economy-row"><span>${escapeHtml(label)}</span><strong>${escapeHtml(value)}</strong></div>`).join("")}</div>`;
  }
}

export type DevelopmentProjectInput = Readonly<{
  startTick: number;
  completionTick: number;
  lenderId: string;
  contractorId: string;
  proForma: Readonly<{
    loan: number;
    scheduleTicks: number;
    delayTicks: number;
  }>;
}>;

type ConstructionCalendarEntry = Readonly<{
  awardId: string;
  x: number;
  y: number;
  buildingLabel: string;
  occupancyTick: number;
  lenderTick: number;
  releaseTick: number;
  delayTicks: number;
  finished: boolean;
}>;

const CONSTRUCTION_CALENDAR_LIMIT = 8;

export type DeveloperLedgerInput = Readonly<{
  cashCents: number;
  debtCents: number;
  constructionDebtCents: number;
}>;

export type RealEstateFinanceInput = Readonly<{
  tick: number;
  development: Readonly<{
    activeProjects: number;
    constructionLoans: number;
    crewsInUse: number;
    crewCapacity: number;
    escalation: number;
    admitted: number;
    completed: number;
    cancelled: number;
    deferredForContractors: number;
    refusedFinancing: number;
    refusedEquity: number;
  }>;
  projects: readonly DevelopmentProjectInput[];
  calendar?: readonly ConstructionCalendarEntry[];
  lenderExposure: ReadonlyMap<string, number>;
  crewsInUseByContractor: ReadonlyMap<string, number>;
  constructionDebt: number;
  mortgages: Readonly<{
    activeLoans: number;
    outstanding: number;
    averageRate: number;
    originated: number;
    originatedVolume: number;
    cashPurchases: number;
    rejectedApplications: Readonly<Record<HousingIncomeBand, number>>;
    interestPaid: number;
    principalRepaid: number;
    prepaid: number;
  }>;
  markets: PropertyMarketsView;
  planning: Readonly<{
    applications: number;
    byStage: Readonly<Record<PlanningStage, number>>;
    variances: number;
    expired: number;
    started: number;
    financingFailed: number;
  }>;
  developers: readonly DeveloperLedgerInput[];
}>;

type FootprintRow = Readonly<{ id: string; parcels: number; area: number }>;
type InstitutionalHoldings = Readonly<{
  liveParcels: number;
  liveArea: number;
  titledParcels: number;
  classifiedParcels: number;
  institutionalParcels: number;
  institutionalArea: number;
  institutionalOwners: number;
  holders: readonly FootprintRow[];
  districts: readonly FootprintRow[];
}>;

/** Read current title and registry authorities only; historical holdings aren't inputs. */
export function assessInstitutionalHoldings(
  parcels: readonly Readonly<{
    id: string;
    areaM2: number;
    zoningDistrictId: string;
  }>[],
  ownerOf: (parcelId: string) => string | undefined,
  kindOf: (ownerId: string) => OwnerKind | undefined,
): InstitutionalHoldings {
  let liveArea = 0,
    titledParcels = 0,
    classifiedParcels = 0,
    institutionalParcels = 0,
    institutionalArea = 0;
  const byOwner = new Map<string, FootprintRow>();
  const byDistrict = new Map<string, FootprintRow>();
  const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
  const add = (table: Map<string, FootprintRow>, id: string, area: number) => {
    const previous = table.get(id);
    table.set(id, {
      id,
      parcels: (previous?.parcels ?? 0) + 1,
      area: (previous?.area ?? 0) + area,
    });
  };
  const rank = (
    table: ReadonlyMap<string, FootprintRow>,
  ): readonly FootprintRow[] =>
    Object.freeze(
      [...table.values()]
        .sort((a, b) => b.area - a.area || compare(a.id, b.id))
        .slice(0, 5)
        .map((x) => Object.freeze(x)),
    );
  for (const parcel of [...parcels].sort((a, b) => compare(a.id, b.id))) {
    liveArea += parcel.areaM2;
    const owner = ownerOf(parcel.id);
    if (owner === undefined) continue;
    titledParcels++;
    const kind = kindOf(owner);
    if (kind === undefined) continue;
    classifiedParcels++;
    if (kind !== "institutional") continue;
    institutionalParcels++;
    institutionalArea += parcel.areaM2;
    add(byOwner, owner, parcel.areaM2);
    add(byDistrict, parcel.zoningDistrictId, parcel.areaM2);
  }
  return Object.freeze({
    liveParcels: parcels.length,
    liveArea,
    titledParcels,
    classifiedParcels,
    institutionalParcels,
    institutionalArea,
    institutionalOwners: byOwner.size,
    holders: rank(byOwner),
    districts: rank(byDistrict),
  });
}

export type RealEstateFinanceView = Readonly<{
  institutionalHoldings?: InstitutionalHoldings;
  development: Readonly<{
    activeProjects: number;
    admitted: number;
    completed: number;
    cancelled: number;
    byStage: readonly Readonly<{ label: string; count: number }>[];
    constructionLoans: number;
    constructionDebt: number;
    delayTicks: number;
    crewsInUse: number;
    crewCapacity: number;
    crewShare: number;
    boomThreshold: number;
    inBoom: boolean;
    escalation: number;
    deferredForContractors: number;
    refusedFinancing: number;
    refusedEquity: number;
  }>;
  lenders: readonly Readonly<{
    id: string;
    label: string;
    exposure: number;
    limit: number;
    share: number;
  }>[];
  contractors: readonly Readonly<{
    id: string;
    label: string;
    crewsInUse: number;
    capacity: number;
    share: number;
  }>[];
  mortgages: RealEstateFinanceInput["mortgages"];
  markets: PropertyMarketsView;
  calendar: readonly ConstructionCalendarEntry[];
  planning: Readonly<{
    applications: number;
    byStage: readonly Readonly<{
      stage: PlanningStage;
      label: string;
      count: number;
    }>[];
    variances: number;
    lapsed: number;
    started: number;
    financingFailed: number;
  }>;
  developers: Readonly<{
    count: number;
    cash: number;
    debt: number;
    constructionDebt: number;
  }>;
}>;

const BUILD_STAGE_LABELS: readonly string[] = Object.freeze([
  "Just started",
  "Mid-build",
  "Finishing",
  "Past scheduled completion",
]);

/** Real-estate & construction finance view model: pipeline, lenders, crews, books, permits, ledger. */
export function buildRealEstateFinanceView(
  input: RealEstateFinanceInput,
): RealEstateFinanceView {
  const stageCounts = [0, 0, 0, 0];
  let delayTicks = 0;
  for (const project of input.projects) {
    delayTicks += project.proForma.delayTicks;
    const schedule = project.proForma.scheduleTicks;
    const fraction =
      schedule > 0
        ? Math.max(0, Math.min(1, (input.tick - project.startTick) / schedule))
        : input.tick >= project.startTick
          ? 1
          : 0;
    const stage =
      input.tick >= project.completionTick
        ? 3
        : fraction < 0.25
          ? 0
          : fraction < 0.75
            ? 1
            : 2;
    stageCounts[stage] = (stageCounts[stage] ?? 0) + 1;
  }
  const rules = DEVELOPMENT_FINANCE_RULES;
  const crewShare =
    input.development.crewCapacity > 0
      ? input.development.crewsInUse / input.development.crewCapacity
      : 0;
  const lenders = [...rules.lenders]
    .sort((a, b) => a.id.localeCompare(b.id))
    .map((lender) => {
      const exposure = input.lenderExposure.get(lender.id) ?? 0;
      return Object.freeze({
        id: lender.id,
        label: lender.label,
        exposure,
        limit: lender.maxExposure,
        share: lender.maxExposure > 0 ? exposure / lender.maxExposure : 0,
      });
    });
  const contractors = [...rules.contractors]
    .sort((a, b) => a.id.localeCompare(b.id))
    .map((contractor) => {
      const crewsInUse = input.crewsInUseByContractor.get(contractor.id) ?? 0;
      return Object.freeze({
        id: contractor.id,
        label: contractor.label,
        crewsInUse,
        capacity: contractor.crews,
        share: contractor.crews > 0 ? crewsInUse / contractor.crews : 0,
      });
    });
  let developerCashCents = 0;
  let developerDebtCents = 0;
  let developerConstructionDebtCents = 0;
  for (const developer of input.developers) {
    developerCashCents += developer.cashCents;
    developerDebtCents += developer.debtCents;
    developerConstructionDebtCents += developer.constructionDebtCents;
  }
  return Object.freeze({
    development: Object.freeze({
      activeProjects: input.development.activeProjects,
      admitted: input.development.admitted,
      completed: input.development.completed,
      cancelled: input.development.cancelled,
      byStage: Object.freeze(
        BUILD_STAGE_LABELS.map((label, index) =>
          Object.freeze({ label, count: stageCounts[index] ?? 0 }),
        ),
      ),
      constructionLoans: input.development.constructionLoans,
      constructionDebt: input.constructionDebt,
      delayTicks,
      crewsInUse: input.development.crewsInUse,
      crewCapacity: input.development.crewCapacity,
      crewShare,
      boomThreshold: rules.boomThreshold,
      inBoom: crewShare > rules.boomThreshold,
      escalation: input.development.escalation,
      deferredForContractors: input.development.deferredForContractors,
      refusedFinancing: input.development.refusedFinancing,
      refusedEquity: input.development.refusedEquity,
    }),
    lenders: Object.freeze(lenders),
    contractors: Object.freeze(contractors),
    mortgages: input.mortgages,
    markets: input.markets,
    calendar: Object.freeze([...(input.calendar ?? [])]),
    planning: Object.freeze({
      applications: input.planning.applications,
      byStage: Object.freeze(
        PLANNING_STAGES.map((stage) =>
          Object.freeze({
            stage,
            label: PLANNING_STAGE_LABELS[stage],
            count: input.planning.byStage[stage],
          }),
        ),
      ),
      variances: input.planning.variances,
      lapsed: input.planning.expired,
      started: input.planning.started,
      financingFailed: input.planning.financingFailed,
    }),
    developers: Object.freeze({
      count: input.developers.length,
      cash: developerCashCents / 100,
      debt: developerDebtCents / 100,
      constructionDebt: developerConstructionDebtCents / 100,
    }),
  });
}

/**
 * Builds the Real-estate & construction finance view-model from authoritative read-only
 * summaries and snapshots only: the development finance book (summary, projects, lender
 * exposure, crew use, posted construction debt), the mortgage and property-market books,
 * the planning pipeline and the developer owners in the property ledger. None of those
 * getters creates records on read, so collecting and rendering between ticks never
 * changes the serialized core (asserted in presentation-contract tests).
 */
export function collectRealEstateFinance(
  core: SimulationCore,
): RealEstateFinanceView {
  const tick = core.clock.tick;
  const projects = core.developmentFinance.snapshot().projects;
  const commitments = new Map(
    core.developerMarket.listCommitments().map((item) => [item.awardId, item]),
  );
  const calendar: ConstructionCalendarEntry[] = [];
  // Resolve addresses only for the first visible projects; no city-wide scan
  // per project beyond this bounded calendar and no cached simulation state.
  const ordered = [...projects].sort(
    (a, b) =>
      b.proForma.delayTicks - a.proForma.delayTicks ||
      a.completionTick - b.completionTick ||
      a.awardId.localeCompare(b.awardId),
  );
  for (const project of ordered.slice(0, CONSTRUCTION_CALENDAR_LIMIT)) {
    const commitment = commitments.get(project.awardId);
    if (!commitment) continue;
    const building = core.developmentConstructionForCommitment(commitment);
    if (!building) continue;
    calendar.push(
      Object.freeze({
        awardId: project.awardId,
        x: building.x,
        y: building.y,
        buildingLabel: titleCase(building.definitionId.replaceAll("_", "-")),
        occupancyTick: building.completionTick,
        lenderTick: project.completionTick,
        releaseTick: commitment.releaseTick,
        delayTicks: project.proForma.delayTicks,
        finished: building.status === "occupied",
      }),
    );
  }
  return {
    ...buildRealEstateFinanceView({
      tick,
      development: core.developmentFinance.summary(tick),
      projects,
      calendar,
      lenderExposure: core.developmentFinance.lenderExposure(),
      crewsInUseByContractor: core.developmentFinance.crewsInUse(tick),
      constructionDebt: core.developmentFinance.outstandingCents() / 100,
      mortgages: core.mortgages.summary(),
      markets: core.propertyMarkets.summary(),
      planning: core.planning.summary(tick),
      developers: core.realEstate
        .snapshot()
        .owners.filter((owner) => owner.kind === "developer")
        .map((owner) => ({
          cashCents: owner.cash,
          debtCents: owner.debt,
          constructionDebtCents: owner.constructionDebtCents,
        })),
    }),
    institutionalHoldings: assessInstitutionalHoldings(
      core.cadastre.listParcels(),
      (id) => core.propertyMarket.ownerOf(id),
      (id) => core.realEstate.kindOf(id),
    ),
  };
}

export class RealEstateFinancePanel {
  render(view: RealEstateFinanceView): string {
    const development = view.development;
    const stages = development.byStage
      .filter((stage) => stage.count > 0)
      .map((stage) => `${integer(stage.count)} ${stage.label.toLowerCase()}`)
      .join(" · ");
    const rows: [string, string][] = [
      [
        "Development projects",
        `${integer(development.activeProjects)} under way · ${integer(development.admitted)} admitted · ${integer(development.completed)} completed · ${integer(development.cancelled)} cancelled`,
      ],
      ["By build stage", stages || "None under way"],
      [
        "Construction finance",
        `${money(development.constructionLoans)} committed · ${money(development.constructionDebt)} drawn as construction debt · ${integer(development.delayTicks)} delay ticks`,
      ],
    ];
    for (const lender of view.lenders) {
      rows.push([
        `Lender — ${lender.label}`,
        `${money(lender.exposure)} of ${money(lender.limit)} limit (${pct(lender.share)})`,
      ]);
    }
    for (const contractor of view.contractors) {
      rows.push([
        `Contractor — ${contractor.label}`,
        `${integer(contractor.crewsInUse)}/${integer(contractor.capacity)} crews (${pct(contractor.share)})`,
      ]);
    }
    rows.push(
      [
        "Crew use",
        `${integer(development.crewsInUse)}/${integer(development.crewCapacity)} crews (${pct(development.crewShare)}) · boom threshold ${pct(development.boomThreshold)}${development.inBoom ? " · construction boom" : ""} · costs +${percentPoints(development.escalation)}`,
      ],
      [
        "Projects stopped",
        `${integer(development.deferredForContractors)} waiting for contractors · ${integer(development.refusedFinancing)} refused by lenders · ${integer(development.refusedEquity)} short of equity`,
      ],
    );
    const mortgages = view.mortgages;
    const rejected = INCOME_BANDS.filter(
      (band) => mortgages.rejectedApplications[band] > 0,
    )
      .map(
        (band) =>
          `${integer(mortgages.rejectedApplications[band])} ${band}-income`,
      )
      .join(" · ");
    rows.push(
      [
        "Mortgages",
        `${integer(mortgages.activeLoans)} active · ${money(mortgages.outstanding)} owed · ${percentFixed(mortgages.averageRate)} average rate`,
      ],
      [
        "Mortgage originations",
        `${integer(mortgages.originated)} loans · ${money(mortgages.originatedVolume)} lent · ${integer(mortgages.cashPurchases)} cash purchases`,
      ],
      [
        "Mortgage repayment",
        `${money(mortgages.interestPaid)} interest paid · ${money(mortgages.principalRepaid)} principal repaid · ${integer(mortgages.prepaid)} prepaid`,
      ],
      ["Loans turned down", rejected || "None"],
    );
    const markets = view.markets;
    rows.push(
      [
        "Price index",
        `${index(markets.priceIndex)} from ${integer(markets.comparables)} comparables · rents at ${percentPoints(markets.averageRentPremium)} of appraisal`,
      ],
      [
        "Rental market",
        `${integer(markets.leasesSigned)} leases signed · ${money(markets.rentCollected)} collected`,
      ],
      [
        "Home sales",
        `${integer(markets.homesSold)} sold · ${money(markets.saleVolume)} volume`,
      ],
    );
    const planningStages = view.planning.byStage
      .filter((stage) => stage.count > 0)
      .map((stage) => `${integer(stage.count)} ${stage.label.toLowerCase()}`)
      .join(" · ");
    rows.push(
      [
        "Planning pipeline",
        `${integer(view.planning.applications)} open${planningStages ? ` · ${planningStages}` : ""}`,
      ],
      [
        "Permits",
        `${integer(view.planning.started)} started building · ${integer(view.planning.lapsed)} lapsed · ${integer(view.planning.variances)} variances · ${integer(view.planning.financingFailed)} financing failures`,
      ],
      [
        "Developers (property ledger)",
        view.developers.count > 0
          ? `${integer(view.developers.count)} registered · ${money(view.developers.cash)} cash · ${money(view.developers.debt)} debt · ${money(view.developers.constructionDebt)} construction debt`
          : "None registered",
      ],
    );
    const empty =
      development.activeProjects === 0 &&
      development.admitted === 0 &&
      development.completed === 0 &&
      development.cancelled === 0 &&
      development.delayTicks === 0 &&
      development.deferredForContractors === 0 &&
      development.refusedFinancing === 0 &&
      development.refusedEquity === 0 &&
      development.constructionLoans === 0 &&
      development.constructionDebt === 0 &&
      view.developers.count === 0 &&
      mortgages.activeLoans === 0 &&
      mortgages.originated === 0 &&
      mortgages.outstanding === 0 &&
      mortgages.originatedVolume === 0 &&
      mortgages.cashPurchases === 0 &&
      mortgages.interestPaid === 0 &&
      mortgages.principalRepaid === 0 &&
      mortgages.prepaid === 0 &&
      INCOME_BANDS.every(
        (band) => mortgages.rejectedApplications[band] === 0,
      ) &&
      markets.comparables === 0 &&
      markets.leasesSigned === 0 &&
      markets.homesSold === 0 &&
      markets.rentCollected === 0 &&
      markets.saleVolume === 0 &&
      view.planning.applications === 0 &&
      view.planning.started === 0 &&
      view.planning.lapsed === 0 &&
      view.planning.variances === 0 &&
      view.planning.financingFailed === 0;
    const calendar =
      view.calendar.length > 0
        ? `<h4 class="dashboard-heading">Construction calendar</h4><p>Up to eight open projects, longest financed delays first. Occupancy and lender dates can differ.</p><div class="economy-grid" data-testid="construction-calendar">${view.calendar.map((entry) => `<div class="economy-row" data-testid="construction-calendar-project"><span>${escapeHtml(entry.buildingLabel)} · (${entry.x}, ${entry.y})</span><strong>${entry.finished ? "Construction finished" : "Occupancy ETA"} tick ${integer(entry.occupancyTick)} · Lender schedule tick ${integer(entry.lenderTick)} · Equity release tick ${integer(entry.releaseTick)}${entry.delayTicks > 0 ? ` · ${integer(entry.delayTicks)} crew-delay ${entry.delayTicks === 1 ? "tick" : "ticks"}` : ""}</strong></div>`).join("")}</div>`
        : "";
    const holdings = view.institutionalHoldings;
    const area = (value: number) => `${index(value)} m²`;
    const footprint = holdings
      ? [
          [
            "Institutional land footprint",
            `${holdings.institutionalOwners} active holders · ${holdings.institutionalParcels} parcels · ${area(holdings.institutionalArea)}${holdings.liveArea > 0 ? ` · ${pct(holdings.institutionalArea / holdings.liveArea)} of live parcel area` : ""}`,
          ],
          [
            "Title coverage",
            `${holdings.titledParcels} of ${holdings.liveParcels} parcels titled · ${holdings.liveParcels - holdings.titledParcels} no title · ${holdings.titledParcels - holdings.classifiedParcels} unclassified titles`,
          ],
          ...holdings.holders.map((row) => [
            `Holder: ${row.id}`,
            `${row.parcels} parcels · ${area(row.area)} · ${pct(row.area / holdings.institutionalArea)} of institutional area`,
          ]),
          ...holdings.districts.map((row) => [
            `District: ${row.id}`,
            `${row.parcels} institutional parcels · ${area(row.area)}`,
          ]),
        ]
      : [];
    const portfolio = holdings
      ? `<section data-testid="institutional-holdings"><h4 class="dashboard-heading">Institutional ownership</h4><p>Current registered parcel titles only. The five largest holders and districts are shown by institutional area.</p><div class="economy-grid">${footprint.map(([key, value]) => `<div class="economy-row"><span>${escapeHtml(key ?? "")}</span><strong>${escapeHtml(value ?? "")}</strong></div>`).join("")}</div></section>`
      : "";
    return `<h3 class="dashboard-heading">Real estate &amp; construction finance</h3>${empty ? '<p class="dashboard-empty">No real-estate finance data yet.</p>' : ""}<div class="economy-grid">${rows.map(([label, value]) => `<div class="economy-row"><span>${escapeHtml(label)}</span><strong>${escapeHtml(value)}</strong></div>`).join("")}</div>${calendar}${portfolio}`;
  }
}
