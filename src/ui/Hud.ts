import type { SimulationCore } from "../simulation/core/SimulationCore.ts";
import type { TaxRates } from "../simulation/tax/TaxSystem.ts";

export type HudMetrics = Readonly<{
  tick: number;
  treasury: number;
  population: number;
  residentialDemand: number;
  commercialDemand: number;
  industrialDemand: number;
  employed: number;
  jobs: number;
  unemploymentRate: number;
  powerRatio: number;
  waterRatio: number;
  garbageRatio: number;
  garbageBacklog: number;
  netRecurringBalance: number;
  taxRates: TaxRates;
  activeVehicles: number;
  congestionIndex: number;
  averageNetworkSpeed: number;
  averageCommuteTicks: number;
  delayedTripShare: number;
  activeCrashes: number;
  parkingOccupancy: number;
  civicStaff: number;
  civicStaffRequired: number;
  patientsWaiting: number;
  intakeWaitTicks: number;
  jobAccessibility: number;
  commercialAccessibility: number;
  serviceQuality: number;
  educationServiceRatio: number;
  activeServiceVehicles: number;
  waitingServiceJobs: number;
  serviceOperatingCost: number;
  serviceFiscalRatio: number;
  carModeShare: number;
  transitModeShare: number;
  unmetTripShare: number;
  personAccessibility: number;
  transitRidership: number;
  transitMeanWaitTicks: number;
  transitReliability: number;
  transitCrowding: number;
  transitOperatingCost: number;
  transitFareRevenue: number;
  activeFirms: number;
  distressedFirms: number;
  inputShortageRate: number;
  freightVolumeInTransit: number;
  importVolume: number;
  exportVolume: number;
}>;

export function collectHudMetrics(core: SimulationCore): HudMetrics {
  return {
    tick: core.clock.tick,
    treasury: core.treasury.balance,
    population: core.population.population,
    residentialDemand: core.demandSnapshot.residential,
    commercialDemand: core.demandSnapshot.commercial,
    industrialDemand: core.demandSnapshot.industrial,
    employed: core.employmentSnapshot.employed,
    jobs: core.employmentSnapshot.totalJobs,
    unemploymentRate: core.employmentSnapshot.unemploymentRate,
    powerRatio: core.utilitySnapshot.power.serviceRatio,
    waterRatio: core.utilitySnapshot.water.serviceRatio,
    garbageRatio: core.garbageSnapshot.serviceRatio,
    garbageBacklog: core.garbageSnapshot.backlog,
    netRecurringBalance: core.economySnapshot.netRecurringBalance,
    taxRates: core.taxes.getRates(),
    activeVehicles: core.trafficSnapshot.activeVehicleCount,
    congestionIndex: core.trafficSnapshot.congestionIndex,
    averageNetworkSpeed: core.trafficSnapshot.averageNetworkSpeed,
    averageCommuteTicks: core.trafficSnapshot.averageCommuteTicks,
    delayedTripShare: core.trafficSnapshot.delayedTripShare,
    activeCrashes: core.transportation3R.incidents
      .active()
      .filter((incident) => incident.kind === "crash").length,
    parkingOccupancy: parkingOccupancy(core),
    ...civicMetrics(core),
    jobAccessibility: core.trafficSnapshot.jobAccessibility,
    commercialAccessibility: core.trafficSnapshot.commercialAccessibility,
    serviceQuality: core.neighborhoodSnapshot.citywideServiceQuality,
    educationServiceRatio: core.educationSnapshot.educationServiceRatio,
    activeServiceVehicles: core.serviceVehicles
      .listVehicles()
      .filter((vehicle) => vehicle.state !== "unavailable").length,
    waitingServiceJobs: core.serviceDispatch
      .listJobs()
      .filter((job) => job.status === "waiting").length,
    serviceOperatingCost: core.services.totalOperatingCost(),
    serviceFiscalRatio: core.services.getFiscalPaymentRatio(),
    carModeShare: core.mobilitySnapshot.carModeShare,
    transitModeShare: core.mobilitySnapshot.transitModeShare,
    unmetTripShare: core.mobilitySnapshot.unmetShare,
    personAccessibility: core.mobilitySnapshot.personAccessibility,
    transitRidership: core.mobilitySnapshot.ridership,
    transitMeanWaitTicks: core.mobilitySnapshot.meanWaitTicks,
    transitReliability: core.mobilitySnapshot.reliability,
    transitCrowding: core.mobilitySnapshot.crowding,
    transitOperatingCost: core.mobilitySnapshot.transitOperatingCost,
    transitFareRevenue: core.mobilitySnapshot.transitFareRevenue,
    activeFirms: core.economyDomain.snapshot(core.clock.tick).activeFirms,
    distressedFirms: core.economyDomain.snapshot(core.clock.tick)
      .distressedFirms,
    inputShortageRate: core.economyDomain.snapshot(core.clock.tick)
      .shortageRate,
    freightVolumeInTransit: core.economyDomain.snapshot(core.clock.tick)
      .freightVolumeInTransit,
    importVolume: core.economyDomain.snapshot(core.clock.tick)
      .cumulativeImports,
    exportVolume: core.economyDomain.snapshot(core.clock.tick)
      .cumulativeExports,
  };
}

function civicMetrics(
  core: SimulationCore,
): Pick<
  HudMetrics,
  "civicStaff" | "civicStaffRequired" | "patientsWaiting" | "intakeWaitTicks"
> {
  let civicStaff = 0;
  let civicStaffRequired = 0;
  for (const facility of core.services.listFacilities()) {
    const view = core.civicInstitutions.view(facility);
    civicStaff += view.staff;
    civicStaffRequired += view.staffingRequired;
  }
  const intake = core.civicInstitutions.healthcareTotals();
  return {
    civicStaff,
    civicStaffRequired,
    patientsWaiting: intake.waitingPatients,
    intakeWaitTicks: intake.recentWaitTicks,
  };
}

function parkingOccupancy(core: SimulationCore): number {
  let capacity = 0;
  let occupied = 0;
  for (const facility of core.transportation3R.parking.snapshot().facilities) {
    if (!facility.legal) continue;
    capacity += facility.capacity;
    occupied += facility.occupied;
  }
  return capacity > 0 ? occupied / capacity : 0;
}

export function percent(value: number): string {
  return `${Math.round(Math.max(0, Math.min(1, value)) * 100)}%`;
}

/** Save-version labels come from the save being written or loaded, never a hard-coded number. */
export function formatSavedMessage(saveVersion: number, tick: number): string {
  return `Saved V${saveVersion} at tick ${tick}.`;
}

export function formatLoadedMessage(saveVersion: number, tick: number): string {
  return `Loaded V${saveVersion} at tick ${tick}.`;
}

export function formatSaveTitle(saveVersion: number): string {
  return `Save city (Save V${saveVersion} format)`;
}

/** UI-only, sampled observations; never saved and never an authoritative time series. */
export const HUD_ANALYTICS_SAMPLE_LIMIT = 48;

export type HudAnalyticsPoint = Readonly<
  Pick<
    HudMetrics,
    | "tick"
    | "treasury"
    | "netRecurringBalance"
    | "population"
    | "employed"
    | "jobs"
    | "unemploymentRate"
    | "jobAccessibility"
    | "congestionIndex"
  >
>;

type HudTrendMetric =
  "treasury" | "population" | "employment" | "accessibility";
type TrendValueKey =
  "treasury" | "population" | "employed" | "jobAccessibility";

const TREND_VALUES: Readonly<Record<HudTrendMetric, TrendValueKey>> = {
  treasury: "treasury",
  population: "population",
  employment: "employed",
  accessibility: "jobAccessibility",
};
const SPARKLINE = "▁▂▃▄▅▆▇█";

function trendNumber(metric: HudTrendMetric, value: number): string {
  if (metric === "treasury") return `$${Math.round(value)}`;
  if (metric === "accessibility") return percent(value);
  return String(Math.round(value));
}

function trendChange(metric: HudTrendMetric, value: number): string {
  const magnitude = trendNumber(metric, Math.abs(value));
  return `${value >= 0 ? "+" : "−"}${magnitude}`;
}

function trendSparkline(values: readonly number[]): string {
  const low = Math.min(...values);
  const high = Math.max(...values);
  return values
    .map((value) => {
      const index =
        high === low ? 3 : Math.round(((value - low) / (high - low)) * 7);
      return SPARKLINE[index] ?? "▄";
    })
    .join("");
}

/**
 * Bounded observed HUD snapshots: repeat frames coalesce, and a clock rewind
 * discards samples from the old city/timeline. Contextual indicators are never
 * presented as proven causal explanations for changes.
 */
export class HudAnalyticsHistory {
  private readonly points: HudAnalyticsPoint[] = [];

  observe(metrics: HudMetrics): boolean {
    const point: HudAnalyticsPoint = {
      tick: metrics.tick,
      treasury: metrics.treasury,
      netRecurringBalance: metrics.netRecurringBalance,
      population: metrics.population,
      employed: metrics.employed,
      jobs: metrics.jobs,
      unemploymentRate: metrics.unemploymentRate,
      jobAccessibility: metrics.jobAccessibility,
      congestionIndex: metrics.congestionIndex,
    };
    if (
      !Number.isSafeInteger(point.tick) ||
      point.tick < 0 ||
      !Object.values(point).every(Number.isFinite)
    )
      return false;

    const previous = this.points.at(-1);
    if (previous && point.tick < previous.tick) this.points.length = 0;
    const latest = this.points.at(-1);
    if (latest?.tick === point.tick) {
      if (
        latest.treasury === point.treasury &&
        latest.netRecurringBalance === point.netRecurringBalance &&
        latest.population === point.population &&
        latest.employed === point.employed &&
        latest.jobs === point.jobs &&
        latest.unemploymentRate === point.unemploymentRate &&
        latest.jobAccessibility === point.jobAccessibility &&
        latest.congestionIndex === point.congestionIndex
      )
        return false;
      this.points[this.points.length - 1] = point;
      return true;
    }
    this.points.push(point);
    if (this.points.length > HUD_ANALYTICS_SAMPLE_LIMIT) this.points.shift();
    return true;
  }

  samples(): readonly HudAnalyticsPoint[] {
    return this.points.map((point) => ({ ...point }));
  }

  summary(metric: HudTrendMetric): string {
    const first = this.points[0];
    const last = this.points.at(-1);
    if (!first || !last) return "No samples yet";
    const key = TREND_VALUES[metric];
    const initial = first[key];
    const current = last[key];
    const values = this.points.map((point) => point[key]);
    let source: string;
    let context: string;
    if (metric === "treasury") {
      source = "core.treasury.balance";
      context = `Recurring balance ${trendNumber("treasury", last.netRecurringBalance)} at latest settlement (context, not attribution)`;
    } else if (metric === "population") {
      source = "core.population.population";
      context = "Residents in the active city";
    } else if (metric === "employment") {
      source = "core.employmentSnapshot";
      context = `${last.employed}/${last.jobs} jobs; ${percent(last.unemploymentRate)} unemployed`;
    } else {
      source = "core.trafficSnapshot";
      context = `Congestion ${percent(last.congestionIndex)} (context, not attribution)`;
    }
    return `Ticks ${first.tick}–${last.tick} · ${trendNumber(metric, initial)} → ${trendNumber(metric, current)} (${trendChange(metric, current - initial)}) · ${trendSparkline(values)} · ${context} · Source: ${source}`;
  }
}

const STAT_GROUPS: readonly (readonly [
  title: string,
  stats: readonly (readonly [id: string, label: string])[],
])[] = [
  [
    "Budget",
    [
      ["treasury", "Treasury"],
      ["net", "Recurring balance"],
    ],
  ],
  [
    "People",
    [
      ["population", "Population"],
      ["demand", "Demand R / C / I"],
      ["jobs", "Employed / jobs"],
    ],
  ],
  [
    "Utilities",
    [
      ["power", "Power"],
      ["water", "Water"],
      ["garbage", "Waste"],
    ],
  ],
  [
    "Traffic",
    [
      ["vehicles", "Vehicles"],
      ["congestion", "Congestion"],
      ["access", "Job access"],
      ["commute", "Average commute"],
      ["crashes", "Road crashes"],
      ["parking", "Parking occupied"],
    ],
  ],
  [
    "Services",
    [
      ["service", "Service quality"],
      ["education", "Education"],
      ["service-fleet", "Service fleet"],
      ["service-jobs", "Waiting calls"],
      ["civic-staff", "Public staff"],
      ["patients", "Patients waiting"],
    ],
  ],
  [
    "Transit",
    [
      ["transit-share", "Transit share"],
      ["person-access", "Person access"],
      ["ridership", "Ridership"],
      ["transit-wait", "Transit wait"],
      ["transit-reliability", "Reliability"],
      ["transit-crowding", "Crowding"],
    ],
  ],
  [
    "Industry",
    [
      ["firms", "Firms"],
      ["shortage", "Input shortage"],
      ["freight", "Freight in transit"],
      ["trade", "Imports / exports"],
    ],
  ],
  [
    "Observed trends (last 48 samples)",
    [
      ["trend-treasury", "Treasury"],
      ["trend-population", "Population"],
      ["trend-employment", "Employment"],
      ["trend-accessibility", "Job accessibility"],
    ],
  ],
];

const clamp01 = (value: number): number =>
  Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0));

/**
 * Binds every `[data-hud]` element under the app root, so one metric can feed both
 * the top bar and the City board. Writes only touch the DOM when text changes.
 */
export class HudView {
  private readonly values = new Map<string, HTMLElement[]>();
  private readonly meters = new Map<string, HTMLElement>();
  private readonly demand = new Map<string, HTMLElement>();
  private readonly trend: HTMLElement | null;
  private readonly analytics = new HudAnalyticsHistory();

  constructor(appRoot: HTMLElement, statsHost: HTMLElement) {
    statsHost.innerHTML = STAT_GROUPS.map(
      ([title, stats]) =>
        `<section class="stat-group"><h3>${title}</h3>${stats.map(([id, label]) => (id.startsWith("trend-") ? `<div class="hud-observed"><span>${label}</span><p data-hud="${id}">—</p></div>` : `<div class="hud-stat"><span>${label}</span><strong data-hud="${id}">—</strong></div>`)).join("")}</section>`,
    ).join("");
    appRoot.querySelectorAll<HTMLElement>("[data-hud]").forEach((element) => {
      const id = element.dataset.hud ?? "";
      const list = this.values.get(id) ?? [];
      list.push(element);
      this.values.set(id, list);
    });
    appRoot
      .querySelectorAll<HTMLElement>("[data-meter]")
      .forEach((element) =>
        this.meters.set(element.dataset.meter ?? "", element),
      );
    appRoot
      .querySelectorAll<HTMLElement>("[data-demand]")
      .forEach((element) =>
        this.demand.set(element.dataset.demand ?? "", element),
      );
    this.trend = appRoot.querySelector<HTMLElement>("[data-trend]");
  }

  update(metrics: HudMetrics): void {
    if (this.analytics.observe(metrics)) {
      this.set("trend-treasury", this.analytics.summary("treasury"));
      this.set("trend-population", this.analytics.summary("population"));
      this.set("trend-employment", this.analytics.summary("employment"));
      this.set("trend-accessibility", this.analytics.summary("accessibility"));
    }
    this.set("tick", metrics.tick.toLocaleString());
    this.set("treasury", `$${Math.round(metrics.treasury).toLocaleString()}`);
    this.set("population", Math.round(metrics.population).toLocaleString());
    this.set(
      "demand",
      `${metrics.residentialDemand.toFixed(2)} / ${metrics.commercialDemand.toFixed(2)} / ${metrics.industrialDemand.toFixed(2)}`,
    );
    this.set(
      "jobs",
      `${metrics.employed}/${metrics.jobs} · ${percent(metrics.unemploymentRate)} unemp.`,
    );
    this.set("power", percent(metrics.powerRatio));
    this.set("water", percent(metrics.waterRatio));
    this.set(
      "garbage",
      `${percent(metrics.garbageRatio)} · ${metrics.garbageBacklog.toFixed(0)} backlog`,
    );
    const sign = metrics.netRecurringBalance >= 0 ? "+" : "−";
    this.set(
      "net",
      `${sign}$${Math.round(Math.abs(metrics.netRecurringBalance)).toLocaleString()}`,
    );
    this.trend?.setAttribute(
      "data-sign",
      metrics.netRecurringBalance >= 0 ? "up" : "down",
    );
    this.set("vehicles", String(metrics.activeVehicles));
    this.set("congestion", percent(metrics.congestionIndex));
    this.set("crashes", String(metrics.activeCrashes));
    this.set("parking", percent(metrics.parkingOccupancy));
    this.set("access", percent(metrics.jobAccessibility));
    this.set(
      "commute",
      metrics.averageCommuteTicks > 0
        ? `${metrics.averageCommuteTicks.toFixed(1)} ticks`
        : "—",
    );
    this.set("service", percent(metrics.serviceQuality));
    this.set("education", percent(metrics.educationServiceRatio));
    this.set("service-fleet", String(metrics.activeServiceVehicles));
    this.set("service-jobs", String(metrics.waitingServiceJobs));
    this.set(
      "civic-staff",
      metrics.civicStaffRequired > 0
        ? `${metrics.civicStaff} of ${metrics.civicStaffRequired}`
        : "—",
    );
    this.set(
      "patients",
      metrics.patientsWaiting > 0 || metrics.intakeWaitTicks >= 1
        ? `${metrics.patientsWaiting} · ${Math.round(metrics.intakeWaitTicks)}-tick wait`
        : "0",
    );
    this.set(
      "transit-share",
      `${percent(metrics.transitModeShare)} · car ${percent(metrics.carModeShare)}`,
    );
    this.set("person-access", percent(metrics.personAccessibility));
    this.set(
      "ridership",
      Math.round(metrics.transitRidership).toLocaleString(),
    );
    this.set(
      "transit-wait",
      metrics.transitMeanWaitTicks > 0
        ? `${metrics.transitMeanWaitTicks.toFixed(1)} ticks`
        : "—",
    );
    this.set("transit-reliability", percent(metrics.transitReliability));
    this.set("transit-crowding", percent(metrics.transitCrowding));
    this.set(
      "firms",
      `${metrics.activeFirms} · ${metrics.distressedFirms} distressed`,
    );
    this.set("shortage", percent(metrics.inputShortageRate));
    this.set("freight", metrics.freightVolumeInTransit.toFixed(1));
    this.set(
      "trade",
      `${metrics.importVolume.toFixed(0)} / ${metrics.exportVolume.toFixed(0)}`,
    );
    this.level(this.meters.get("power"), metrics.powerRatio);
    this.level(this.meters.get("water"), metrics.waterRatio);
    this.level(this.meters.get("garbage"), metrics.garbageRatio);
    this.level(this.demand.get("residential"), metrics.residentialDemand);
    this.level(this.demand.get("commercial"), metrics.commercialDemand);
    this.level(this.demand.get("industrial"), metrics.industrialDemand);
  }

  /** Drives a bar through the `--level` custom property; levels under 50% flag as low. */
  private level(element: HTMLElement | undefined, value: number): void {
    if (!element) return;
    const level = clamp01(value).toFixed(3);
    if (element.style.getPropertyValue("--level") === level) return;
    element.style.setProperty("--level", level);
    element.toggleAttribute("data-low", Number(level) < 0.5);
  }

  private set(id: string, value: string): void {
    for (const element of this.values.get(id) ?? []) {
      if (element.textContent !== value) element.textContent = value;
    }
  }
}
