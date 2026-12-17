import type { TransitMode } from '../data/transit.ts';
import type { SimulationCore } from '../simulation/core/SimulationCore.ts';
import { STOP_ROAD_WALK_TICKS, stopRoadAccessNodes } from '../simulation/transit/MultimodalRoutingGraph.ts';

export type TransitOverlayMode = 'none' | 'routes' | 'access' | 'ridership' | 'crowding' | 'wait' | 'reliability' | 'mode-share' | 'accessibility';
export type TransitOverlayStop = Readonly<{
  stopId: string;
  x: number;
  y: number;
  value: number;
  label: string;
  accessNodes?: readonly Readonly<{ id: string; x: number; y: number }>[];
}>;
export type TransitOverlayRoute = Readonly<{ lineId: string; name: string; mode: TransitMode; stopIds: readonly string[]; value: number; label: string }>;
export type TransitOverlaySnapshot = Readonly<{
  mode: TransitOverlayMode;
  stops: readonly TransitOverlayStop[];
  routes: readonly TransitOverlayRoute[];
  globalValue: number | undefined;
  legend: string;
}>;

const clamp01 = (value: number): number => Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0));
const pct = (value: number): string => `${Math.round(clamp01(value) * 100)}%`;
export const stopAccessColor = (links: number): string => links === 0 ? '#ff7979' : links === 1 ? '#f1c36e' : '#59d8c4';

export function mapTransitOverlay(core: SimulationCore, mode: TransitOverlayMode): TransitOverlaySnapshot {
  if (mode === 'access') {
    const stops = core.transit.listStops().map((stop): TransitOverlayStop => {
      const accessNodes = stopRoadAccessNodes(stop, core.transportationGraph).map(({ id, x, y }) => Object.freeze({ id, x, y }));
      const value = accessNodes.length;
      const label = value === 0 ? 'No road link' : value === 1 ? '1 road link' : `${value} road links`;
      return Object.freeze({ stopId: stop.id, x: stop.x, y: stop.y, value, label, accessNodes: Object.freeze(accessNodes) });
    });
    return Object.freeze({
      mode,
      stops: Object.freeze(stops),
      routes: Object.freeze([]),
      globalValue: undefined,
      legend: `Stop access: dashed road links cost ${STOP_ROAD_WALK_TICKS} walking ticks each. Amber = one link; teal = multiple; crossed red = none. This does not indicate line service or step-free access.`,
    });
  }
  const queueSnapshot = core.mobility.passengers.snapshot();
  const queueByStop = new Map<string, { weight: number; waitWeight: number }>();
  for (const queue of queueSnapshot.queues) {
    const state = queueByStop.get(queue.stopId) ?? { weight: 0, waitWeight: 0 };
    for (const cohort of queue.cohorts) {
      const weight = Math.max(0, cohort.travelerWeight);
      state.weight += weight;
      state.waitWeight += Math.max(0, core.clock.tick - cohort.enqueuedTick) * weight;
    }
    queueByStop.set(queue.stopId, state);
  }

  const vehicles = core.mobility.vehicles.listVehicles();
  const routes = core.transit.listLines().map((line): TransitOverlayRoute => {
    const operations = core.mobility.operations.peekLineWithVehicles(line.id, core.mobility.vehicles);
    const lineVehicles = vehicles.filter((vehicle) => vehicle.lineId === line.id && vehicle.state !== 'out_of_service');
    const onboard = lineVehicles.reduce((sum, vehicle) => sum + vehicle.onboard.reduce((inner, cohort) => inner + cohort.travelerWeight, 0), 0);
    const capacity = lineVehicles.reduce((sum, vehicle) => sum + vehicle.capacity, 0);
    const crowding = capacity <= 0 ? 0 : onboard / capacity;
    const value = mode === 'ridership' ? operations.completedPassengerWeight
      : mode === 'crowding' ? clamp01(crowding)
      : mode === 'reliability' ? clamp01(operations.reliability)
      : 1;
    const label = mode === 'ridership' ? `${operations.completedPassengerWeight.toFixed(0)} riders`
      : mode === 'crowding' ? pct(crowding)
      : mode === 'reliability' ? pct(operations.reliability)
      : `${line.name} · ${line.mode}`;
    return Object.freeze({ lineId: line.id, name: line.name, mode: line.mode, stopIds: Object.freeze([...line.stopIds]), value, label });
  });

  const stops = core.transit.listStops().map((stop): TransitOverlayStop => {
    const queue = queueByStop.get(stop.id) ?? { weight: 0, waitWeight: 0 };
    const meanWait = queue.weight <= 0 ? 0 : queue.waitWeight / queue.weight;
    const value = mode === 'wait' ? meanWait : queue.weight;
    const label = mode === 'wait' ? `${meanWait.toFixed(1)} ticks`
      : `${queue.weight.toFixed(0)} waiting`;
    return Object.freeze({ stopId: stop.id, x: stop.x, y: stop.y, value, label });
  });

  const globalValue = mode === 'mode-share' ? core.mobilitySnapshot.transitModeShare
    : mode === 'accessibility' ? core.mobilitySnapshot.personAccessibility
    : undefined;
  const maxRidership = Math.max(0, ...routes.map((route) => mode === 'ridership' ? route.value : 0));
  const maxWait = Math.max(core.mobilitySnapshot.meanWaitTicks, ...stops.map((stop) => mode === 'wait' ? stop.value : 0), 0);
  const legends: Record<Exclude<TransitOverlayMode, 'access'>, string> = {
    none: 'Transit overlay off.',
    routes: 'Transit routes: schematic links between stops. Blue bus, teal BRT, amber tram, violet metro; thick lines are enabled.',
    ridership: `Ridership: 0 → ${Math.max(1, Math.ceil(maxRidership))} completed weighted riders per line.`,
    crowding: 'Vehicle crowding: 0% empty (green) → 100% full (red).',
    wait: `Passenger wait: 0 → ${Math.max(1, Math.ceil(maxWait))} ticks at stops; larger, redder markers mean longer waits.`,
    reliability: 'Line reliability: 0% severe delay (red) → 100% on time (green).',
    'mode-share': `Transit mode share: 0% → 100%; current ${pct(core.mobilitySnapshot.transitModeShare)} (citywide; no map breakdown).`,
    accessibility: `Person accessibility: 0% → 100%; current ${pct(core.mobilitySnapshot.personAccessibility)} (citywide; no map breakdown).`,
  };
  return Object.freeze({ mode, stops: Object.freeze(stops), routes: Object.freeze(routes), globalValue, legend: legends[mode] });
}
