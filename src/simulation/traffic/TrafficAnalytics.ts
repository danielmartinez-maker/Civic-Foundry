import { clamp01 } from '../core/types.ts';
import type { EdgeTrafficMetric, TrafficVehicle, TripOutcome } from './TrafficSystem.ts';
import { TRAFFIC_BALANCE } from '../../data/traffic.ts';

export type OriginDestinationCell = Readonly<{
  originBuildingId: string;
  destinationBuildingId: string;
  vehicleCount: number;
  travelerWeight: number;
}>;

export type OriginDestinationMatrixSnapshot = Readonly<{
  activeVehicleCount: number;
  travelerWeight: number;
  uniquePairCount: number;
  omittedPairCount: number;
  invalidVehicleCount: number;
  cells: readonly OriginDestinationCell[];
}>;

const MAX_ORIGIN_DESTINATION_CELLS = 25;

function compareCodeUnits(left: string, right: string): number {
  return left < right ? -1 : left > right ? 1 : 0;
}

function compareOriginDestinationCells(left: OriginDestinationCell, right: OriginDestinationCell): number {
  if (left.travelerWeight !== right.travelerWeight) return left.travelerWeight > right.travelerWeight ? -1 : 1;
  return compareCodeUnits(left.originBuildingId, right.originBuildingId)
    || compareCodeUnits(left.destinationBuildingId, right.destinationBuildingId);
}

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
  /**
   * Aggregates active road vehicles into a bounded, deterministic OD summary.
   * Completed outcomes do not retain their origin or destination endpoints.
   */
  evaluateOriginDestination(
    vehicles: readonly Pick<TrafficVehicle, 'originBuildingId' | 'destinationBuildingId' | 'travelerWeight'>[],
  ): OriginDestinationMatrixSnapshot {
    type MutableCell = { originBuildingId: string; destinationBuildingId: string; vehicleCount: number; travelerWeight: number };
    const grouped = new Map<string, MutableCell>();
    let activeVehicleCount = 0;
    let travelerWeight = 0;
    let invalidVehicleCount = 0;

    for (const vehicle of vehicles) {
      const { originBuildingId, destinationBuildingId, travelerWeight: weight } = vehicle;
      if (
        typeof originBuildingId !== 'string' || originBuildingId.trim().length === 0
        || typeof destinationBuildingId !== 'string' || destinationBuildingId.trim().length === 0
        || !Number.isFinite(weight) || weight <= 0
      ) {
        invalidVehicleCount++;
        continue;
      }

      const key = JSON.stringify([originBuildingId, destinationBuildingId]);
      const previous = grouped.get(key);
      const nextPairWeight = (previous?.travelerWeight ?? 0) + weight;
      const nextTotalWeight = travelerWeight + weight;
      if (!Number.isFinite(nextPairWeight) || !Number.isFinite(nextTotalWeight)) {
        invalidVehicleCount++;
        continue;
      }

      grouped.set(key, {
        originBuildingId,
        destinationBuildingId,
        vehicleCount: (previous?.vehicleCount ?? 0) + 1,
        travelerWeight: nextPairWeight,
      });
      travelerWeight = nextTotalWeight;
      activeVehicleCount++;
    }

    const cells: OriginDestinationCell[] = [];
    for (const entry of grouped.values()) {
      const cell = Object.freeze({ ...entry });
      let index = 0;
      while (index < cells.length && compareOriginDestinationCells(cells[index]!, cell) <= 0) index++;
      if (index < MAX_ORIGIN_DESTINATION_CELLS) {
        cells.splice(index, 0, cell);
        if (cells.length > MAX_ORIGIN_DESTINATION_CELLS) cells.pop();
      }
    }

    return Object.freeze({
      activeVehicleCount,
      travelerWeight,
      uniquePairCount: grouped.size,
      omittedPairCount: grouped.size - cells.length,
      invalidVehicleCount,
      cells: Object.freeze(cells),
    });
  }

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
