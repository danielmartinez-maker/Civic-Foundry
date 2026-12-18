import { buildingCoolingPowerDemand } from "../simulation/utilities/UtilitySystem.ts";
import {
  CLIMATE_SCENARIOS,
  MAX_CLIMATE_SCENARIO_YEARS,
  compareClimateScenario,
  type ClimateScenarioComparison,
  type ClimateScenarioId,
} from "../world/foundation/WorldFoundation.ts";
import type { SimulationCore } from '../simulation/core/SimulationCore.ts';
import type { TaxRates } from '../simulation/tax/TaxSystem.ts';
import { UTILITY_DEFINITIONS } from '../data/utilities.ts';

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
  waterIntake: Readonly<{
    productionUnits: number;
    ratedUnits: number;
    mapped: number;
    legacyRated: number;
    offline: number;
  }> | null;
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
  const water = core.waterSupply.lastPass();
  let mapped = 0;
  let legacyRated = 0;
  let offline = 0;
  for (const row of water?.facilities ?? []) {
    if (!row.connected) offline++;
    else if (row.intake) mapped++;
    else legacyRated++;
  }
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
    waterIntake: water ? {
      productionUnits: water.productionUnits,
      ratedUnits: water.facilities.length * UTILITY_DEFINITIONS.water.capacity,
      mapped, legacyRated, offline,
    } : null,
    garbageRatio: core.garbageSnapshot.serviceRatio,
    garbageBacklog: core.garbageSnapshot.backlog,
    netRecurringBalance: core.economySnapshot.netRecurringBalance,
    taxRates: core.taxes.getRates(),
    activeVehicles: core.trafficSnapshot.activeVehicleCount,
    congestionIndex: core.trafficSnapshot.congestionIndex,
    averageNetworkSpeed: core.trafficSnapshot.averageNetworkSpeed,
    averageCommuteTicks: core.trafficSnapshot.averageCommuteTicks,
    delayedTripShare: core.trafficSnapshot.delayedTripShare,
    activeCrashes: core.transportation3R.incidents.active().filter((incident) => incident.kind === 'crash').length,
    parkingOccupancy: parkingOccupancy(core),
    ...civicMetrics(core),
    jobAccessibility: core.trafficSnapshot.jobAccessibility,
    commercialAccessibility: core.trafficSnapshot.commercialAccessibility,
    serviceQuality: core.neighborhoodSnapshot.citywideServiceQuality,
    educationServiceRatio: core.educationSnapshot.educationServiceRatio,
    activeServiceVehicles: core.serviceVehicles.listVehicles().filter((vehicle) => vehicle.state !== 'unavailable').length,
    waitingServiceJobs: core.serviceDispatch.listJobs().filter((job) => job.status === 'waiting').length,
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
    distressedFirms: core.economyDomain.snapshot(core.clock.tick).distressedFirms,
    inputShortageRate: core.economyDomain.snapshot(core.clock.tick).shortageRate,
    freightVolumeInTransit: core.economyDomain.snapshot(core.clock.tick).freightVolumeInTransit,
    importVolume: core.economyDomain.snapshot(core.clock.tick).cumulativeImports,
    exportVolume: core.economyDomain.snapshot(core.clock.tick).cumulativeExports,
  };
}

function civicMetrics(core: SimulationCore): Pick<HudMetrics, 'civicStaff' | 'civicStaffRequired' | 'patientsWaiting' | 'intakeWaitTicks'> {
  let civicStaff = 0;
  let civicStaffRequired = 0;
  for (const facility of core.services.listFacilities()) {
    const view = core.civicInstitutions.view(facility);
    civicStaff += view.staff;
    civicStaffRequired += view.staffingRequired;
  }
  const intake = core.civicInstitutions.healthcareTotals();
  return { civicStaff, civicStaffRequired, patientsWaiting: intake.waitingPatients, intakeWaitTicks: intake.recentWaitTicks };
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

const STAT_GROUPS: readonly (readonly [title: string, stats: readonly (readonly [id: string, label: string])[]])[] = [
  ['Budget', [['treasury', 'Treasury'], ['net', 'Recurring balance']]],
  ['People', [['population', 'Population'], ['demand', 'Demand R / C / I'], ['jobs', 'Employed / jobs']]],
  ['Utilities', [['power', 'Power'], ['water', 'Water'],
    ['water-source-output', 'Water production / rated'],
    ['water-source-count', 'Water works by source'],
    ['garbage', 'Waste']]],
  ['Traffic', [['vehicles', 'Vehicles'], ['congestion', 'Congestion'], ['access', 'Job access'], ['commute', 'Average commute'], ['crashes', 'Road crashes'], ['parking', 'Parking occupied']]],
  ['Services', [['service', 'Service quality'], ['education', 'Education'], ['service-fleet', 'Service fleet'], ['service-jobs', 'Waiting calls'], ['civic-staff', 'Public staff'], ['patients', 'Patients waiting']]],
  ['Transit', [['transit-share', 'Transit share'], ['person-access', 'Person access'], ['ridership', 'Ridership'], ['transit-wait', 'Transit wait'], ['transit-reliability', 'Reliability'], ['transit-crowding', 'Crowding']]],
  ['Industry', [['firms', 'Firms'], ['shortage', 'Input shortage'], ['freight', 'Freight in transit'], ['trade', 'Imports / exports']]],
];

const clamp01 = (value: number): number => Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0));

/**
 * Binds every `[data-hud]` element under the app root, so one metric can feed both
 * the top bar and the City board. Writes only touch the DOM when text changes.
 */
export class HudView {
  private readonly values = new Map<string, HTMLElement[]>();
  private readonly meters = new Map<string, HTMLElement>();
  private readonly demand = new Map<string, HTMLElement>();
  private readonly trend: HTMLElement | null;

  constructor(appRoot: HTMLElement, statsHost: HTMLElement) {
    statsHost.innerHTML = STAT_GROUPS.map(([title, stats]) => `<section class="stat-group"><h3>${title}</h3>${stats.map(([id, label]) => `<div class="hud-stat"><span>${label}</span><strong data-hud="${id}">—</strong></div>`).join('')}</section>`).join('');
    appRoot.querySelectorAll<HTMLElement>('[data-hud]').forEach((element) => {
      const id = element.dataset.hud ?? '';
      const list = this.values.get(id) ?? [];
      list.push(element);
      this.values.set(id, list);
    });
    appRoot.querySelectorAll<HTMLElement>('[data-meter]').forEach((element) => this.meters.set(element.dataset.meter ?? '', element));
    appRoot.querySelectorAll<HTMLElement>('[data-demand]').forEach((element) => this.demand.set(element.dataset.demand ?? '', element));
    this.trend = appRoot.querySelector<HTMLElement>('[data-trend]');
  }

  update(metrics: HudMetrics): void {
    this.set('tick', metrics.tick.toLocaleString());
    this.set('treasury', `$${Math.round(metrics.treasury).toLocaleString()}`);
    this.set('population', Math.round(metrics.population).toLocaleString());
    this.set('demand', `${metrics.residentialDemand.toFixed(2)} / ${metrics.commercialDemand.toFixed(2)} / ${metrics.industrialDemand.toFixed(2)}`);
    this.set('jobs', `${metrics.employed}/${metrics.jobs} · ${percent(metrics.unemploymentRate)} unemp.`);
    this.set('power', percent(metrics.powerRatio));
    this.set('water', percent(metrics.waterRatio));
    const water = metrics.waterIntake;
    this.set('water-source-output', water ? `${water.productionUnits.toLocaleString()} / ${water.ratedUnits.toLocaleString()} units` : 'Awaiting first pass');
    this.set('water-source-count', water ? `${water.mapped} mapped · ${water.legacyRated} legacy-rated · ${water.offline} offline` : 'Awaiting first pass');
    this.set('garbage', `${percent(metrics.garbageRatio)} · ${metrics.garbageBacklog.toFixed(0)} backlog`);
    const sign = metrics.netRecurringBalance >= 0 ? '+' : '−';
    this.set('net', `${sign}$${Math.round(Math.abs(metrics.netRecurringBalance)).toLocaleString()}`);
    this.trend?.setAttribute('data-sign', metrics.netRecurringBalance >= 0 ? 'up' : 'down');
    this.set('vehicles', String(metrics.activeVehicles));
    this.set('congestion', percent(metrics.congestionIndex));
    this.set('crashes', String(metrics.activeCrashes));
    this.set('parking', percent(metrics.parkingOccupancy));
    this.set('access', percent(metrics.jobAccessibility));
    this.set('commute', metrics.averageCommuteTicks > 0 ? `${metrics.averageCommuteTicks.toFixed(1)} ticks` : '—');
    this.set('service', percent(metrics.serviceQuality));
    this.set('education', percent(metrics.educationServiceRatio));
    this.set('service-fleet', String(metrics.activeServiceVehicles));
    this.set('service-jobs', String(metrics.waitingServiceJobs));
    this.set('civic-staff', metrics.civicStaffRequired > 0 ? `${metrics.civicStaff} of ${metrics.civicStaffRequired}` : '—');
    this.set('patients', metrics.patientsWaiting > 0 || metrics.intakeWaitTicks >= 1 ? `${metrics.patientsWaiting} · ${Math.round(metrics.intakeWaitTicks)}-tick wait` : '0');
    this.set('transit-share', `${percent(metrics.transitModeShare)} · car ${percent(metrics.carModeShare)}`);
    this.set('person-access', percent(metrics.personAccessibility));
    this.set('ridership', Math.round(metrics.transitRidership).toLocaleString());
    this.set('transit-wait', metrics.transitMeanWaitTicks > 0 ? `${metrics.transitMeanWaitTicks.toFixed(1)} ticks` : '—');
    this.set('transit-reliability', percent(metrics.transitReliability));
    this.set('transit-crowding', percent(metrics.transitCrowding));
    this.set('firms', `${metrics.activeFirms} · ${metrics.distressedFirms} distressed`);
    this.set('shortage', percent(metrics.inputShortageRate));
    this.set('freight', metrics.freightVolumeInTransit.toFixed(1));
    this.set('trade', `${metrics.importVolume.toFixed(0)} / ${metrics.exportVolume.toFixed(0)}`);
    this.level(this.meters.get('power'), metrics.powerRatio);
    this.level(this.meters.get('water'), metrics.waterRatio);
    this.level(this.meters.get('garbage'), metrics.garbageRatio);
    this.level(this.demand.get('residential'), metrics.residentialDemand);
    this.level(this.demand.get('commercial'), metrics.commercialDemand);
    this.level(this.demand.get('industrial'), metrics.industrialDemand);
  }

  /** Drives a bar through the `--level` custom property; levels under 50% flag as low. */
  private level(element: HTMLElement | undefined, value: number): void {
    if (!element) return;
    const level = clamp01(value).toFixed(3);
    if (element.style.getPropertyValue('--level') === level) return;
    element.style.setProperty('--level', level);
    element.toggleAttribute('data-low', Number(level) < 0.5);
  }

  private set(id: string, value: string): void {
    for (const element of this.values.get(id) ?? []) {
      if (element.textContent !== value) element.textContent = value;
    }
  }
}

/** Compare warming over one unchanged city tile and today's building stock. */
export function collectClimateScenarioPreview(
  core: SimulationCore,
  x: number,
  y: number,
  horizonYears: number,
  scenario: ClimateScenarioId,
):
  | (ClimateScenarioComparison & {
      cooling: Readonly<{ baseline: number; warmed: number }> | null;
    })
  | null {
  const comparison = compareClimateScenario(
    core.clock.tick,
    horizonYears,
    scenario,
    (tick) => core.heatExposureAt(x, y, tick),
  );
  if (!comparison) return null;
  const building = core.buildings.getAt(x, y);
  const cooling =
    building?.status === "occupied" && building.zone !== "industrial"
      ? {
          baseline: buildingCoolingPowerDemand(
            building,
            comparison.baseline.airTemperatureC,
          ),
          warmed: buildingCoolingPowerDemand(
            building,
            comparison.warmed.airTemperatureC,
          ),
        }
      : null;
  return { ...comparison, cooling };
}

export function installClimateScenarioPreview(
  root: HTMLElement,
  getCore: () => SimulationCore,
): void {
  const cityHeading = root.querySelector("#dock-city > h2");
  if (!cityHeading) throw new Error("Missing City drawer");
  const section = document.createElement("details");
  section.className = "panel-section";
  section.innerHTML = `
    <summary data-testid="climate-scenario-toggle">Climate scenario</summary>
    <p class="legend">Illustrative warming, not a forecast. Today's land cover and buildings are held fixed.</p>
    <form class="transit-panel" aria-label="Climate scenario comparison">
      <label class="field-row"><span>Tile X</span><input name="x" type="number" value="0" min="0" step="1" required></label>
      <label class="field-row"><span>Tile Y</span><input name="y" type="number" value="0" min="0" step="1" required></label>
      <label class="field-row"><span>Horizon</span><select name="horizon">
        <option value="0">Now</option><option value="10">10 years</option><option value="25" selected>25 years</option><option value="${MAX_CLIMATE_SCENARIO_YEARS}">${MAX_CLIMATE_SCENARIO_YEARS} years</option>
      </select></label>
      <label class="field-row"><span>Path</span><select name="scenario">
        ${CLIMATE_SCENARIOS.map(
          ({ id, label, warmingPerYearC }) =>
            `<option value="${id}"${id === "moderate" ? " selected" : ""}>${label} (+${(warmingPerYearC * MAX_CLIMATE_SCENARIO_YEARS).toFixed(0)} °C in ${MAX_CLIMATE_SCENARIO_YEARS} years)</option>`,
        ).join("")}
      </select></label>
      <button class="action-btn" type="submit">Compare warming</button>
    </form>
    <div class="legend" role="status" aria-atomic="true" data-testid="climate-scenario-result"></div>
  `;
  const form = section.querySelector("form");
  const result = section.querySelector(
    '[data-testid="climate-scenario-result"]',
  );
  if (!form || !result) throw new Error("Missing climate scenario controls");
  const show = (lines: readonly string[]) => {
    if (
      result.childNodes.length === lines.length &&
      lines.every(
        (line, index) => result.childNodes[index]?.textContent === line,
      )
    )
      return;
    result.replaceChildren(
      ...lines.map((line) => {
        const row = document.createElement("p");
        row.textContent = line;
        return row;
      }),
    );
  };
  form.addEventListener("input", () => {
    if (result.hasChildNodes())
      show(["Run the comparison again to use the new inputs."]);
  });
  root.querySelector('[data-action="load"]')?.addEventListener("click", () => {
    if (result.hasChildNodes())
      show(["Run a new comparison after loading a city."]);
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const data = new FormData(form);
    const rule = CLIMATE_SCENARIOS.find(
      ({ id }) => id === data.get("scenario"),
    );
    if (!rule) return;
    const x = Number(data.get("x"));
    const y = Number(data.get("y"));
    const comparison = collectClimateScenarioPreview(
      getCore(),
      x,
      y,
      Number(data.get("horizon")),
      rule.id,
    );
    if (!comparison) {
      show([
        "That tile is outside the map. Enter coordinates from the Inspector.",
      ]);
      return;
    }
    const {
      anchorTick,
      targetTick,
      horizonYears,
      warmingC,
      baseline,
      warmed,
      cooling,
    } = comparison;
    const pairedTemperature = (first: number, second: number) =>
      `${first.toFixed(1)} → ${second.toFixed(1)} °C`;
    show([
      `Tile (${x}, ${y}) at tick ${targetTick}, ${horizonYears} years from tick ${anchorTick}. ${baseline.weather.season}, ${Math.round(baseline.weather.wetness * 100)}% surface wetness in both paths.`,
      `Unforced baseline → ${rule.label} (+${warmingC.toFixed(1)} °C imposed warming).`,
      `Regional air: ${pairedTemperature(baseline.weather.referenceTemperatureC, warmed.weather.referenceTemperatureC)}. Local air: ${pairedTemperature(baseline.airTemperatureC, warmed.airTemperatureC)}.`,
      cooling
        ? `Modeled cooling demand: ${cooling.baseline.toFixed(2)} → ${cooling.warmed.toFixed(2)} power units. No grid allocation is run.`
        : "No occupied home or business on this tile to estimate cooling demand.",
    ]);
  });
  cityHeading.after(section);
}

export function installStormSurfacePreview(
  root: HTMLElement,
  getCore: () => SimulationCore,
  getSelectedCell: () => Readonly<{ x: number; y: number }> | null,
): void {
  const anchor = root.querySelector(
    '[data-testid="climate-scenario-toggle"]',
  )?.parentElement;
  if (!anchor) throw new Error("Missing City climate controls");
  const section = document.createElement("details");
  section.className = "panel-section";
  section.innerHTML = `
    <summary>Storm surface impact</summary>
    <p class="legend">Compare one tile's surface against the same storm and current drainage. Nothing is built or flooded.</p>
    <form class="transit-panel" aria-label="Storm impact comparison">
      <button class="action-btn" type="button" data-use-selection>Use inspected tile</button>
      <label class="field-row">Tile X<input name="x" type="number" min="0" value="0" required></label>
      <label class="field-row">Tile Y<input name="y" type="number" min="0" value="0" required></label>
      <label class="field-row">Rainfall (mm)<input name="rain" type="number" min="0" max="300" value="50" required></label>
      <label class="field-row">Duration (hours)<input name="hours" type="number" min="1" max="24" value="2" required></label>
      <label class="field-row">Proposed sealed surface (%)<input name="cover" type="number" min="0" max="100" value="0" required></label>
      <button class="action-btn" type="submit">Compare surfaces</button>
    </form>
    <div class="legend" role="status" aria-atomic="true" data-testid="storm-surface-result"></div>`;
  const form = section.querySelector("form");
  const result = section.querySelector('[data-testid="storm-surface-result"]');
  if (!form || !result) throw new Error("Missing storm surface controls");
  const show = (lines: readonly string[]) =>
    result.replaceChildren(
      ...lines.map((line) => {
        const item = document.createElement("p");
        item.textContent = line;
        return item;
      }),
    );
  form.querySelector("[data-use-selection]")?.addEventListener("click", () => {
    const selected = getSelectedCell();
    if (!selected) {
      show(["Inspect a map tile first, or enter its coordinates."]);
      return;
    }
    for (const axis of ["x", "y"] as const) {
      const input = form.elements.namedItem(axis);
      if (input instanceof HTMLInputElement)
        input.value = String(selected[axis]);
    }
    show(["Tile selected. Run the comparison to see its storm impact."]);
  });
  form.addEventListener("input", () => {
    if (result.hasChildNodes())
      show(["Run the comparison again to use the new inputs."]);
  });
  root.querySelector('[data-action="load"]')?.addEventListener("click", () => {
    if (result.hasChildNodes())
      show(["Run a new comparison after loading a city."]);
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const data = new FormData(form);
    const x = Number(data.get("x"));
    const y = Number(data.get("y"));
    const core = getCore();
    const preview = core.previewStormSurfaceImpact({
      x,
      y,
      rainfallMm: Number(data.get("rain")),
      durationHours: Number(data.get("hours")),
      proposedImperviousPercent: Number(data.get("cover")),
    });
    if (!preview.ok) {
      show([
        {
          "outside-map": "That tile is outside the current map.",
          "open-water":
            "Choose a land tile. Open water cannot be retrofitted in this comparison.",
          "invalid-input": "Use whole numbers within the input limits.",
          "map-too-large":
            "This comparison is available on maps up to 20,000 tiles.",
        }[preview.reason],
      ]);
      return;
    }
    const { current, proposed, rainfallM3 } = preview;
    const pair = (a: number, b: number) =>
      `${a.toFixed(1)} → ${b.toFixed(1)} m³`;
    show([
      `Tile (${x}, ${y}) at tick ${core.clock.tick}: ${current.imperviousPercent}% → ${proposed.imperviousPercent}% sealed.`,
      `Modeled flood depth at tile: ${current.depthM.toFixed(3)} → ${proposed.depthM.toFixed(3)} m.`,
      `City rainfall: ${rainfallM3.toFixed(1)} m³ in both runs. Infiltration: ${pair(current.infiltrationM3, proposed.infiltrationM3)}.`,
      `City runoff: ${pair(current.runoffM3, proposed.runoffM3)}. Overbank water: ${pair(current.overbankM3, proposed.overbankM3)}.`,
      `Retained: ${pair(current.retainedM3, proposed.retainedM3)}. Exported: ${pair(current.exportedM3, proposed.exportedM3)}.`,
      "Estimate only. Roads and occupied lots are treated as sealed; all other tiles retain their modeled soil. Re-run after editing the city.",
    ]);
  });
  anchor.after(section);
}
