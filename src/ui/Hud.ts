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
