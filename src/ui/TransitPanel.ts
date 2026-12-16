import { ECONOMY_CADENCE } from '../data/economy.ts';
import { TRANSIT_LIMITS, type TransitMode } from '../data/transit.ts';
import { forecastMunicipalCashFlow, type MunicipalCashFlowForecast } from '../simulation/economy/EconomySystem.ts';
import type { OriginDestinationMatrixSnapshot } from '../simulation/traffic/TrafficAnalytics.ts';
import type { SimulationCore } from '../simulation/core/SimulationCore.ts';
import { escapeHtml } from './escapeHtml.ts';

export type TransitCommandResult = Readonly<{ ok: boolean; reason?: string }>;
export type TransitLineConfigPatch = Readonly<{ headwayTicks: number; fare: number; fleetLimit: number; enabled: boolean }>;

export type TransitPanelLineState = Readonly<{
  id: string;
  name: string;
  mode: TransitMode;
  stopIds: readonly string[];
  headwayTicks: number;
  fare: number;
  enabled: boolean;
  fleetLimit: number;
  activeVehicles: number;
  ridership: number;
  reliability: number;
  operatingCost: number;
  fareRevenue: number;
  costRecovery: number;
  /** 5R fleet and timetable status (owned units, contract units, lateness). */
  units: number;
  contractUnits: number;
  unitsInMaintenance: number;
  unitShortfall: number;
  onTimeShare: number;
  lateDepartures: number;
  missedSlots: number;
  bunchedArrivals: number;
  leftBehindWeight: number;
}>;

export type TransitPanelState = Readonly<{
  stops: readonly Readonly<{ id: string; type: string; x: number; y: number; lines: readonly string[]; waitingWeight: number }>[];
  lines: readonly TransitPanelLineState[];
  modeShare: number;
  activeModeShare: number;
  personAccessibility: number;
  meanWaitTicks: number;
  crowding: number;
}>;

export function collectTransitPanelState(core: SimulationCore): TransitPanelState {
  const networkLines = core.transit.listLines();
  const fleetViews = core.transitFleet.peekLineViews(networkLines.map((line) => line.id));
  const lines = networkLines.map((line): TransitPanelLineState => {
    const operations = core.mobility.operations.peekLineWithVehicles(line.id, core.mobility.vehicles);
    const fleet = fleetViews.get(line.id) ?? core.transitFleet.peekLineView(line.id);
    return Object.freeze({
      id: line.id,
      name: line.name,
      mode: line.mode,
      stopIds: Object.freeze([...line.stopIds]),
      headwayTicks: line.headwayTicks,
      fare: line.fare,
      enabled: line.enabled,
      fleetLimit: operations.fleetLimit,
      activeVehicles: operations.activeVehicles,
      ridership: operations.completedPassengerWeight,
      reliability: operations.reliability,
      operatingCost: operations.operatingCost,
      fareRevenue: operations.fareRevenue,
      costRecovery: operations.costRecovery,
      units: fleet.units,
      contractUnits: fleet.contractUnits,
      unitsInMaintenance: fleet.inMaintenance,
      unitShortfall: fleet.shortfall,
      onTimeShare: fleet.onTimeShare,
      lateDepartures: fleet.lateDepartures,
      missedSlots: fleet.missedSlots,
      bunchedArrivals: fleet.bunchedArrivals,
      leftBehindWeight: fleet.leftBehindWeight,
    });
  });
  const queueSnapshot = core.mobility.passengers.snapshot();
  const stops = core.transit.listStops().map((stop) => {
    const servedBy = lines.filter((line) => line.stopIds.includes(stop.id)).map((line) => line.id).sort();
    const waitingWeight = queueSnapshot.queues
      .filter((queue) => queue.stopId === stop.id)
      .reduce((sum, queue) => sum + queue.cohorts.reduce((inner, cohort) => inner + cohort.travelerWeight, 0), 0);
    return Object.freeze({ id: stop.id, type: stop.type, x: stop.x, y: stop.y, lines: Object.freeze(servedBy), waitingWeight });
  });
  return Object.freeze({
    stops: Object.freeze(stops),
    lines: Object.freeze(lines),
    modeShare: core.mobilitySnapshot.transitModeShare,
    activeModeShare: core.mobilitySnapshot.activeModeShare,
    personAccessibility: core.mobilitySnapshot.personAccessibility,
    meanWaitTicks: core.mobilitySnapshot.meanWaitTicks,
    crowding: core.mobilitySnapshot.crowding,
  });
}

/** Read-only operations view-model for one line: every number is copied from the authoritative operations, fleet and passenger-queue snapshots. */
export type TransitOperationsLineView = Readonly<{
  lineId: string;
  name: string;
  mode: TransitMode;
  enabled: boolean;
  stopCount: number;
  fleetInService: number;
  fleetReady: number;
  fleetInMaintenance: number;
  fleetCondition: number;
  fleetUnits: number;
  fleetLimit: number;
  activeVehicles: number;
  unitShortfall: number;
  dispatchedRuns: number;
  missedRuns: number;
  failedRuns: number;
  onTimeShare: number;
  bunchedArrivals: number;
  leftBehindWeight: number;
  boardings: number;
  fareRevenue: number;
  operatingCost: number;
  net: number;
  waiting: readonly Readonly<{ stopId: string; waitingWeight: number }>[];
  hint: string;
}>;

export type TransitOperationsView = Readonly<{
  lines: readonly TransitOperationsLineView[];
  roadDemand: OriginDestinationMatrixSnapshot;
  municipalSettlementTick: number | undefined;
  municipalCashFlowForecast: MunicipalCashFlowForecast | undefined;
  network: Readonly<{
    lineCount: number;
    totalFareRevenue: number;
    totalOperatingCost: number;
    totalNet: number;
    worstLineId: string | null;
    worstLineName: string | null;
    worstLineNet: number | null;
  }>;
}>;

export type TransitLineHintInput = Readonly<Pick<TransitOperationsLineView,
  | 'enabled' | 'stopCount' | 'missedRuns' | 'unitShortfall' | 'failedRuns'
  | 'fleetReady' | 'fleetInService' | 'fleetInMaintenance' | 'leftBehindWeight'
  | 'bunchedArrivals' | 'onTimeShare' | 'net' | 'dispatchedRuns'>>;

/** The most urgent plain-language problem for a line, in a fixed priority order. */
export function transitLineHint(line: TransitLineHintInput): string {
  if (line.stopCount < 2) return 'needs at least two stops to run';
  if (!line.enabled) return 'line is switched off';
  if (line.missedRuns > 0 || line.unitShortfall > 0) return 'missed slots: add vehicles';
  if (line.failedRuns > 0) return 'failed runs: check the route for closed roads';
  if (line.fleetReady === 0 && line.fleetInService === 0 && line.fleetInMaintenance > 0) return 'all units in maintenance: wait for repairs or add vehicles';
  if (line.leftBehindWeight > 0) return 'riders left behind: add capacity or shorten the headway';
  if (line.bunchedArrivals > 0) return 'bunched arrivals: space the vehicles out';
  if (line.onTimeShare < 0.8) return 'late arrivals: check for congestion on the route';
  if (line.net < 0 && line.dispatchedRuns > 0) return 'operating at a loss: raise the fare or carry more riders';
  return 'running well';
}

/**
 * Builds the read-only operations view-model from authoritative snapshots only.
 * Uses the peek getters, which report the same defaults as the ensuring
 * snapshot getters without creating ledger or schedule rows, so rendering the
 * panel between ticks never changes the serialized core.
 */
export function collectTransitOperations(core: SimulationCore): TransitOperationsView {
  const waitingByLineAndStop = new Map<string, number>();
  for (const queue of core.mobility.passengers.snapshot().queues) {
    const key = `${queue.lineId}|${queue.stopId}`;
    waitingByLineAndStop.set(key, (waitingByLineAndStop.get(key) ?? 0) + queue.cohorts.reduce((sum, cohort) => sum + cohort.travelerWeight, 0));
  }
  const networkLines = core.transit.listLines();
  const fleetViews = core.transitFleet.peekLineViews(networkLines.map((line) => line.id));
  const lines = networkLines.map((networkLine): TransitOperationsLineView => {
    const operations = core.mobility.operations.peekLineWithVehicles(networkLine.id, core.mobility.vehicles);
    const fleet = fleetViews.get(networkLine.id) ?? core.transitFleet.peekLineView(networkLine.id);
    const waiting = networkLine.stopIds
      .map((stopId) => ({ stopId, waitingWeight: waitingByLineAndStop.get(`${networkLine.id}|${stopId}`) ?? 0 }))
      .filter((entry) => entry.waitingWeight > 0)
      .sort((a, b) => b.waitingWeight - a.waitingWeight || a.stopId.localeCompare(b.stopId))
      .slice(0, 3)
      .map((entry) => Object.freeze(entry));
    const net = operations.fareRevenue - operations.operatingCost;
    const hintInput = {
      enabled: networkLine.enabled,
      stopCount: networkLine.stopIds.length,
      missedRuns: operations.missedRuns,
      unitShortfall: fleet.shortfall,
      failedRuns: operations.failedRuns,
      fleetReady: fleet.ready,
      fleetInService: fleet.inService,
      fleetInMaintenance: fleet.inMaintenance,
      leftBehindWeight: fleet.leftBehindWeight,
      bunchedArrivals: fleet.bunchedArrivals,
      onTimeShare: fleet.onTimeShare,
      net,
      dispatchedRuns: operations.dispatchedRuns,
    } as const;
    return Object.freeze({
      lineId: networkLine.id,
      name: networkLine.name,
      mode: networkLine.mode,
      enabled: networkLine.enabled,
      stopCount: networkLine.stopIds.length,
      fleetInService: fleet.inService,
      fleetReady: fleet.ready,
      fleetInMaintenance: fleet.inMaintenance,
      fleetCondition: fleet.meanCondition,
      fleetUnits: fleet.units,
      fleetLimit: operations.fleetLimit,
      activeVehicles: operations.activeVehicles,
      unitShortfall: fleet.shortfall,
      dispatchedRuns: operations.dispatchedRuns,
      missedRuns: operations.missedRuns,
      failedRuns: operations.failedRuns,
      onTimeShare: fleet.onTimeShare,
      bunchedArrivals: fleet.bunchedArrivals,
      leftBehindWeight: fleet.leftBehindWeight,
      boardings: operations.boardings,
      fareRevenue: operations.fareRevenue,
      operatingCost: operations.operatingCost,
      net,
      waiting: Object.freeze(waiting),
      hint: transitLineHint(hintInput),
    });
  });
  let worst: TransitOperationsLineView | null = null;
  for (const line of lines) if (!worst || line.net < worst.net) worst = line;
  const totalFareRevenue = lines.reduce((sum, line) => sum + line.fareRevenue, 0);
  const totalOperatingCost = lines.reduce((sum, line) => sum + line.operatingCost, 0);
  const roadDemand = core.trafficAnalytics.evaluateOriginDestination(core.traffic.activeVehicles);
  const municipalSettlementTick = core.clock.tick >= ECONOMY_CADENCE.production
    ? Math.floor(core.clock.tick / ECONOMY_CADENCE.production) * ECONOMY_CADENCE.production
    : undefined;
  const municipalCashFlowForecast = municipalSettlementTick === undefined
    ? undefined
    : forecastMunicipalCashFlow(core.treasury.balance, core.economy.lastSettlement);
  return Object.freeze({
    lines: Object.freeze(lines),
    roadDemand,
    municipalSettlementTick,
    municipalCashFlowForecast,
    network: Object.freeze({
      lineCount: lines.length,
      totalFareRevenue,
      totalOperatingCost,
      totalNet: totalFareRevenue - totalOperatingCost,
      worstLineId: worst?.lineId ?? null,
      worstLineName: worst?.name ?? null,
      worstLineNet: worst?.net ?? null,
    }),
  });
}

const operationsPercent = (value: number): string => Number.isFinite(value) ? `${Math.round(Math.max(0, Math.min(1, value)) * 100)}%` : '—';
const operationsNumber = (value: number): string => Number.isFinite(value) ? value.toFixed(value >= 100 || value <= -100 ? 0 : 1) : '—';
const operationsMoney = (value: number): string => `${value < 0 ? '−' : ''}$${operationsNumber(Math.abs(value))}`;

/** Read-only Transit Operations panel: renders a collected view-model and holds no core reference, so it cannot mutate state. */
export class TransitOperationsPanel {
  render(view: TransitOperationsView): string {
    const row = (label: string, value: string): string => `<div class="transit-ops-row"><span>${label}</span><strong>${value}</strong></div>`;
    const network = view.network;
    const summary = `<div class="transit-ops-summary" data-testid="transit-operations-network"><strong>Network</strong><span>${network.lineCount} line${network.lineCount === 1 ? '' : 's'} · ${operationsMoney(network.totalFareRevenue)} fare · ${operationsMoney(network.totalOperatingCost)} cost · ${operationsMoney(network.totalNet)} net</span><span>Worst line: ${network.worstLineName === null ? 'none' : `${escapeHtml(network.worstLineName)} (${operationsMoney(network.worstLineNet ?? 0)} net)`}</span></div>`;
    const demand = view.roadDemand;
    const roadRows = demand.cells.map((cell) =>
      row(`${escapeHtml(cell.originBuildingId)} → ${escapeHtml(cell.destinationBuildingId)}`, `${cell.vehicleCount} vehicles · ${operationsNumber(cell.travelerWeight)} travelers`),
    ).join('');
    const roadDemand = `<section class="transit-ops-line" data-testid="transit-road-demand"><div class="transit-ops-heading"><strong>Road demand</strong><span>In-flight origin-destination matrix</span></div>`
      + row('Active road trips', `${demand.activeVehicleCount} · ${operationsNumber(demand.travelerWeight)} travelers · ${demand.uniquePairCount} OD pairs`)
      + (demand.cells.length === 0 ? '<p class="transit-ops-hint">No active road trips.</p>' : roadRows)
      + `<p class="transit-ops-hint">${demand.omittedPairCount > 0 ? `Showing the top ${demand.cells.length} of ${demand.uniquePairCount} OD pairs by traveler weight. ` : ''}Active road vehicles only; completed trip history does not retain origin and destination.${demand.invalidVehicleCount > 0 ? ` ${demand.invalidVehicleCount} invalid vehicle record(s) excluded.` : ''}</p></section>`;
    const forecast = view.municipalCashFlowForecast;
    const cashFlow = forecast === undefined
      ? view.municipalSettlementTick === undefined
        ? `<section class="transit-ops-line" data-testid="municipal-cash-flow-forecast"><div class="transit-ops-heading"><strong>Municipal cash flow</strong><span>Conditional forecast</span></div><p class="transit-ops-hint">No municipal settlement has been posted yet. The first recurring settlement is due at tick ${ECONOMY_CADENCE.production}.</p></section>`
        : `<section class="transit-ops-line" data-testid="municipal-cash-flow-forecast"><div class="transit-ops-heading"><strong>Municipal cash flow</strong><span>Latest settlement at tick ${view.municipalSettlementTick}</span></div><p class="transit-ops-hint">Forecast unavailable because the treasury or latest settlement contains invalid values.</p></section>`
      : `<section class="transit-ops-line" data-testid="municipal-cash-flow-forecast"><div class="transit-ops-heading"><strong>Conditional cash-flow forecast</strong><span>Latest settlement at tick ${view.municipalSettlementTick}</span></div>`
        + row('Starting treasury cash', operationsMoney(forecast.startingCashBalance))
        + row('Recurring revenue / operating cost', `${operationsMoney(forecast.recurringRevenue)} / ${operationsMoney(forecast.operatingCost)} per settlement`)
        + row('Net recurring balance', `${operationsMoney(forecast.netRecurringBalance)} per settlement`)
        + forecast.projections.map((projection) =>
          row(`${projection.settlementPeriods} settlement period${projection.settlementPeriods === 1 ? '' : 's'}`, `${operationsMoney(projection.cashBalance)} cash · ${operationsMoney(projection.unpaidOperatingCost)} unpaid this period`),
        ).join('')
        + '<p class="transit-ops-hint">Conditional run-rate: repeats the latest tax, fare and operating-cost amounts. Each settlement credits revenue, then pays costs up to available treasury cash. Unpaid cost is shown for each period and is not carried forward as arrears.</p></section>';
    const prefix = `${summary}${roadDemand}${cashFlow}`;
    if (view.lines.length === 0) return `${prefix}<p class="transit-ops-empty">No transit lines yet.</p>`;
    const sections = view.lines.map((line) => {
      const waiting = line.waiting.length > 0
        ? line.waiting.map((entry) => `${escapeHtml(entry.stopId)} · ${operationsNumber(entry.waitingWeight)}`).join(' · ')
        : 'none waiting';
      return `<section class="transit-ops-line" data-testid="transit-operations-line" data-line-id="${escapeHtml(line.lineId)}">`
        + `<div class="transit-ops-heading"><strong>${escapeHtml(line.name)}</strong><span>${escapeHtml(line.mode)} · ${line.enabled ? 'running' : 'off'} · ${line.stopCount} stops</span></div>`
        + row('Fleet', `${line.activeVehicles} active / ${line.fleetLimit} limit · ${line.fleetInService} in service · ${line.fleetReady} ready · ${line.fleetInMaintenance} maintenance · ${line.fleetUnits > 0 ? `${Math.round(line.fleetCondition)}% condition` : 'no fleet'}`)
        + row('Runs', `${line.dispatchedRuns} dispatched · ${line.missedRuns} missed · ${line.failedRuns} failed`)
        + row('On time', `${operationsPercent(line.onTimeShare)} · ${line.bunchedArrivals} bunched`)
        + row('Boardings', operationsNumber(line.boardings))
        + row('Fare / cost', `${operationsMoney(line.fareRevenue)} fare · ${operationsMoney(line.operatingCost)} cost · ${operationsMoney(line.net)} net`)
        + row('Waiting', waiting)
        + `<p class="transit-ops-hint">${escapeHtml(line.hint)}</p></section>`;
    }).join('');
    return `${prefix}${sections}`;
  }
}

export class TransitPanelController {
  private readonly core: SimulationCore;

  constructor(core: SimulationCore) {
    this.core = core;
  }

  createLine(mode: TransitMode, name = ''): string {
    return this.core.transit.createLine(mode, name);
  }

  setLineStops(lineId: string, stopIds: readonly string[]): TransitCommandResult {
    return this.core.setTransitLineStops(lineId, stopIds);
  }

  appendStop(lineId: string, stopId: string): TransitCommandResult {
    const line = this.core.transit.getLine(lineId);
    if (!line) return { ok: false, reason: 'unknown line' };
    if (line.stopIds.includes(stopId)) return { ok: false, reason: 'stop already belongs to line' };
    return this.setLineStops(lineId, [...line.stopIds, stopId]);
  }

  removeStop(lineId: string, stopId: string): TransitCommandResult {
    const line = this.core.transit.getLine(lineId);
    if (!line) return { ok: false, reason: 'unknown line' };
    const next = line.stopIds.filter((id) => id !== stopId);
    if (next.length < 2) return { ok: false, reason: 'line requires at least two stops' };
    return this.setLineStops(lineId, next);
  }

  applyLineConfig(lineId: string, patch: TransitLineConfigPatch): TransitCommandResult {
    const line = this.core.transit.getLine(lineId);
    if (!line) return { ok: false, reason: 'unknown line' };
    if (!Number.isFinite(patch.headwayTicks)) return { ok: false, reason: 'headway must be finite' };
    if (!Number.isFinite(patch.fare)) return { ok: false, reason: 'fare must be finite' };
    if (!Number.isFinite(patch.fleetLimit) || patch.fleetLimit < 0) return { ok: false, reason: 'fleet limit must be a non-negative finite number' };
    if (patch.enabled && line.stopIds.length < 2) return { ok: false, reason: 'line requires at least two compatible stops' };

    const headway = Math.round(Math.max(TRANSIT_LIMITS.minHeadwayTicks, Math.min(TRANSIT_LIMITS.maxHeadwayTicks, patch.headwayTicks)));
    const fare = Math.round(Math.max(TRANSIT_LIMITS.minFare, Math.min(TRANSIT_LIMITS.maxFare, patch.fare)) * 100) / 100;
    const fleetLimit = Math.max(0, Math.floor(patch.fleetLimit));
    try {
      this.core.transit.setHeadway(lineId, headway);
      this.core.transit.setFare(lineId, fare);
      this.core.mobility.operations.setFleetLimit(lineId, fleetLimit);
      this.core.transit.setEnabled(lineId, patch.enabled);
      return { ok: true };
    } catch (error) {
      return { ok: false, reason: error instanceof Error ? error.message : 'transit configuration failed' };
    }
  }

  setHeadway(lineId: string, ticks: number): TransitCommandResult {
    try {
      this.core.transit.setHeadway(lineId, ticks);
      return { ok: true };
    } catch (error) {
      return { ok: false, reason: error instanceof Error ? error.message : 'headway update failed' };
    }
  }

  setFare(lineId: string, fare: number): TransitCommandResult {
    try {
      this.core.transit.setFare(lineId, fare);
      return { ok: true };
    } catch (error) {
      return { ok: false, reason: error instanceof Error ? error.message : 'fare update failed' };
    }
  }

  setEnabled(lineId: string, enabled: boolean): TransitCommandResult {
    try {
      const accepted = this.core.transit.setEnabled(lineId, enabled);
      return enabled && !accepted ? { ok: false, reason: 'line requires at least two compatible stops' } : { ok: true };
    } catch (error) {
      return { ok: false, reason: error instanceof Error ? error.message : 'line status update failed' };
    }
  }

  setFleetLimit(lineId: string, count: number): TransitCommandResult {
    if (!this.core.transit.getLine(lineId)) return { ok: false, reason: 'unknown line' };
    this.core.mobility.operations.setFleetLimit(lineId, count);
    return { ok: true };
  }
}
