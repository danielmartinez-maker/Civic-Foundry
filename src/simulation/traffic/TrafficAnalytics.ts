import type { SimulationCore } from "../core/SimulationCore.ts";
import { buildRoadComponentIndex } from "../utilities/UtilitySystem.ts";
import { LEGACY_CELL_SIZE_METERS } from "../../world/cadastre/Geometry.ts";
import { clamp01 } from '../core/types.ts';
import type { EdgeTrafficMetric, TripOutcome } from './TrafficSystem.ts';
import { TRAFFIC_BALANCE } from '../../data/traffic.ts';

export type TrafficAnalyticsSnapshot = Readonly<{
  activeVehicleCount: number;
  averageCommuteTicks: number;
  averageNetworkSpeed: number;
  congestionIndex: number;
  delayedTripShare: number;
  jobAccessibility: number;
  commercialAccessibility: number;
  worstBottlenecks: readonly string[];
}>;

export class TrafficAnalytics {
  evaluate(edgeMetrics: readonly EdgeTrafficMetric[], outcomes: readonly TripOutcome[], activeVehicleCount: number): TrafficAnalyticsSnapshot {
    const weightedVolume = edgeMetrics.reduce((sum, metric) => sum + metric.weightedVehicles, 0);
    const averageNetworkSpeed = weightedVolume === 0
      ? 0
      : edgeMetrics.reduce((sum, metric) => sum + metric.averageSpeedCellsPerSecond * metric.weightedVehicles, 0) / weightedVolume;
    const congestionIndex = weightedVolume === 0
      ? 0
      : edgeMetrics.reduce((sum, metric) => sum + metric.congestion * metric.weightedVehicles, 0) / weightedVolume;

    const commuteSuccesses = outcomes.filter((outcome) => outcome.purpose === 'commute' && outcome.success);
    const commuteWeight = commuteSuccesses.reduce((sum, outcome) => sum + outcome.travelerWeight, 0);
    const averageCommuteTicks = commuteWeight === 0
      ? 0
      : commuteSuccesses.reduce((sum, outcome) => sum + outcome.actualTravelTicks * outcome.travelerWeight, 0) / commuteWeight;

    const totalOutcomeWeight = outcomes.reduce((sum, outcome) => sum + outcome.travelerWeight, 0);
    const delayedWeight = outcomes
      .filter((outcome) => !outcome.success || outcome.actualTravelTicks > outcome.freeFlowTicks * 1.25)
      .reduce((sum, outcome) => sum + outcome.travelerWeight, 0);
    const delayedTripShare = totalOutcomeWeight === 0 ? 0 : delayedWeight / totalOutcomeWeight;

    const worstBottlenecks = edgeMetrics
      .filter((metric) => metric.weightedVehicles > 0)
      .slice()
      .sort((a, b) => (b.congestion * b.weightedVehicles) - (a.congestion * a.weightedVehicles) || a.edgeId.localeCompare(b.edgeId))
      .slice(0, 5)
      .map((metric) => metric.edgeId);

    return {
      activeVehicleCount,
      averageCommuteTicks,
      averageNetworkSpeed,
      congestionIndex: clamp01(congestionIndex),
      delayedTripShare: clamp01(delayedTripShare),
      jobAccessibility: this.purposeAccessibility(outcomes, 'commute'),
      commercialAccessibility: this.purposeAccessibility(outcomes, 'shopping'),
      worstBottlenecks,
    };
  }

  private purposeAccessibility(outcomes: readonly TripOutcome[], purpose: TripOutcome['purpose']): number {
    const relevant = outcomes.filter((outcome) => outcome.purpose === purpose);
    if (relevant.length === 0) return 1;
    const totalWeight = relevant.reduce((sum, outcome) => sum + outcome.travelerWeight, 0);
    if (totalWeight <= 0) return 1;
    const successful = relevant.filter((outcome) => outcome.success);
    const successWeight = successful.reduce((sum, outcome) => sum + outcome.travelerWeight, 0);
    if (successWeight <= 0) return 0;
    const averageTravelTicks = successful.reduce((sum, outcome) => sum + outcome.actualTravelTicks * outcome.travelerWeight, 0) / successWeight;
    const maxAcceptableTicks = purpose === 'commute' ? TRAFFIC_BALANCE.maxAcceptableCommuteTicks : TRAFFIC_BALANCE.maxAcceptableShoppingTicks;
    const routeSuccessRatio = clamp01(successWeight / totalWeight);
    const travelQuality = clamp01(1 - averageTravelTicks / maxAcceptableTicks);
    return clamp01(routeSuccessRatio * travelQuality);
  }
}

/** Decode the road-cell references provided by the cadastral edge owner. */
export function frontageRoadCell(ref: string | undefined) {
  const match = ref ? /^(-?\d+),(-?\d+)$/.exec(ref) : null;
  return match ? { x: Number(match[1]), y: Number(match[2]) } : undefined;
}

export function collectRoadAccessAudit(
  core: Pick<
    SimulationCore,
    "roads" | "cadastre" | "buildings" | "economyDomain" | "clock" | "terrain"
  >,
) {
  const roads = buildRoadComponentIndex(core.roads).byRoadKey;
  const outside = new Set<number>();
  let gateways = 0;
  for (const gate of core.economyDomain.trade.listGateways()) {
    const component = roads.get(`${gate.x},${gate.y}`);
    if (component === undefined) continue;
    gateways++;
    outside.add(component);
  }
  const ids = new Set(
    core.buildings
      .listV2()
      .filter((b) => b.status === "occupied")
      .flatMap((b) => b.parcelIds),
  );
  const counts = { connected: 0, disconnected: 0, missing: 0, noBaseline: 0 };
  const alerts: {
    id: string;
    reason: "missing" | "disconnected";
    x: number;
    y: number;
  }[] = [];
  let unmappedParcelReferences = 0;
  for (const id of [...ids].sort()) {
    const parcel = core.cadastre.getParcel(id);
    if (!parcel) {
      unmappedParcelReferences++;
      continue;
    }
    const components = new Set<number>();
    for (const edgeId of parcel.frontageEdgeIds) {
      const cell = frontageRoadCell(core.cadastre.getEdge(edgeId)?.roadRef);
      const component = cell && roads.get(`${cell.x},${cell.y}`);
      if (component !== undefined) components.add(component);
    }
    const reason =
      components.size === 0
        ? "missing"
        : outside.size === 0
          ? "noBaseline"
          : [...components].some((component) => outside.has(component))
            ? "connected"
            : "disconnected";
    counts[reason]++;
    if (
      (reason === "missing" || reason === "disconnected") &&
      alerts.length < 12
    ) {
      const x = Math.min(
        core.terrain.width - 1,
        Math.max(0, Math.floor(parcel.centroid.x / LEGACY_CELL_SIZE_METERS)),
      );
      const y = Math.min(
        core.terrain.height - 1,
        Math.max(0, Math.floor(parcel.centroid.y / LEGACY_CELL_SIZE_METERS)),
      );
      alerts.push({ id, reason, x, y });
    }
  }
  return {
    tick: core.clock.tick,
    gateways,
    counts,
    unmappedParcelReferences,
    alerts,
  };
}
