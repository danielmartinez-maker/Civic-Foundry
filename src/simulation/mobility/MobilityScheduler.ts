import type { SignalTiming } from "../traffic/IntersectionSystem.ts";
import type { TransitMode } from "../../data/transit.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "../traffic/TransportationGraph.ts";
import {
  PathfindingSystem,
  type RouteResult,
} from "../traffic/PathfindingSystem.ts";
import {
  lowGradientStopApproachCount,
  MultimodalRoutingGraph,
} from "../transit/MultimodalRoutingGraph.ts";
import { JourneyPlanner, type JourneyPlan } from "../transit/JourneyPlanner.ts";
import type { TransitNetworkSystem } from "../transit/TransitNetworkSystem.ts";
import {
  PassengerQueueSystem,
  type TransitPassengerCohort,
  type TransitTransferLeg,
  type PassengerQueueSnapshot,
} from "../transit/PassengerQueueSystem.ts";
import {
  TransitVehicleSystem,
  surfaceTravelTicks,
  type TransitVehicleStateSnapshot,
} from "../transit/TransitVehicleSystem.ts";
import {
  TransitOperationsSystem,
  type TransitOperationsStateSnapshot,
} from "../transit/TransitOperationsSystem.ts";
import { ModeChoiceSystem } from "./ModeChoiceSystem.ts";

export type MobilityPersonTrip = Readonly<{
  id: string;
  sourceTripId: string;
  originBuildingId: string;
  destinationBuildingId: string;
  originRoadNodeId: string | null;
  destinationRoadNodeId: string | null;
  departureTick: number;
  travelerWeight: number;
  purpose: "commute" | "shopping";
}>;

/** Recent display traces only. Trip weights and outcomes remain in the decision ledger. */
export type StreetJourney = Pick<
  MobilityPersonTrip,
  | "id"
  | "originBuildingId"
  | "destinationBuildingId"
  | "purpose"
  | "departureTick"
  | "travelerWeight"
> &
  Readonly<{
    mode: "walk" | "cycle";
    path: readonly Readonly<{ x: number; y: number }>[];
  }>;

export type CrossingWindow = Readonly<{
  node: string;
  start: number;
  end: number;
}>;
export function curbWait(
  control: SignalTiming | "stop" | null,
  horizontal: boolean,
  at: number,
) {
  if (!control) return 0;
  if (control === "stop") return 3;
  const start = horizontal
    ? 0
    : control.horizontalThroughTicks + control.horizontalLeftTicks;
  const length = horizontal
    ? control.horizontalThroughTicks
    : control.verticalThroughTicks;
  const cycle = control.cycleTicks;
  const phase =
    (((Math.floor(at) - control.phaseOffsetTicks - start) % cycle) + cycle) %
    cycle;
  return phase < length ? 0 : cycle - phase - (at - Math.floor(at));
}

export type MobilityTickContext = Readonly<{
  crossingControl?: (node: string) => SignalTiming | "stop" | null;
  tick: number;
  roadGraph: TransportationGraph;
  transit: TransitNetworkSystem;
  pathfinding: PathfindingSystem;
  roadTravelTime: (edge: TransportationEdge) => number;
  costEpoch?: number;
  routeCar?: (
    trip: MobilityPersonTrip,
    startNodeId: string,
    endNodeId: string,
  ) => RouteResult | null;
  routeCycle?: (
    start: string,
    end: string,
  ) => Readonly<{
    nodeIds: readonly string[];
    distanceCells: number;
  }> | null;
  generalizedCost?: (
    mode: "car" | "transit",
    trip: MobilityPersonTrip,
    plan: JourneyPlan,
    segment?: TravelerSegment,
  ) => number | null;
  /**
   * TRN-06: the way on foot or by bicycle that people like best, with waits at junctions.
   * These decide where people go, but not whether. Without this, they take the shortest way.
   */
  routeStroll?: (
    mode: "walk" | "cycle",
    trip: MobilityPersonTrip,
    startNodeId: string,
    endNodeId: string,
  ) => readonly string[] | null;
  /**
   * 5R.2: weighted traveler segments (income band, car access, reduced
   * mobility) for a trip. Absent or empty, the trip is one car-or-transit
   * traveler, as in the V7 model.
   */
  travelerSegments?: (trip: MobilityPersonTrip) => readonly TravelerSegment[];
  reserveCarTrip?: (trip: MobilityPersonTrip) => boolean;
  generateTrips: () => readonly MobilityPersonTrip[];
  submitCarTrip: (
    trip: MobilityPersonTrip,
    travelerWeight: number,
    route: RouteResult,
  ) => void;
}>;

export type MobilitySnapshot = Readonly<{
  carModeShare: number;
  transitModeShare: number;
  /** 5R.1: share of traveler weight that walked or cycled. */
  activeModeShare: number;
  unmetShare: number;
  personAccessibility: number;
  ridership: number;
  meanWaitTicks: number;
  reliability: number;
  crowding: number;
  transitOperatingCost: number;
  transitFareRevenue: number;
}>;

/** 5R.2: one weighted slice of a trip's travelers that chooses its own mode. */
export type TravelerSegment = Readonly<{
  key: string;
  share: number;
  moneyWeightTicksPerCurrency: number;
  carAvailable: boolean;
  reducedMobility: boolean;
}>;

/** 5R.1 active modes: door-to-door ticks per cell walked or cycled along the street grid. */
export const ACTIVE_MODE_RULES = Object.freeze({
  walkTicksPerCell: 18,
  cycleTicksPerCell: 9,
  cycleComfortTicks: 40,
  maxWalkCells: 12,
  maxAccessibleWalkCells: 4,
  maxCycleCells: 40,
  reducedMobilityCrowdingFactor: 1.5,
});

/**
 * How many ticks longer people would rather walk or cycle than along a cell like this.
 * `bustle` says how full of traffic it is, from 0 to 1. Those who cycle only mind to go up.
 */
export function strollDislike(
  grade: number,
  isLoud: boolean,
  bustle: number,
  isCycling: boolean,
): number {
  const slope = isCycling ? Math.max(0, grade) * 150 : Math.abs(grade) * 100;
  return Math.min(18, slope) + (isLoud ? 3 : 0) + bustle * 4;
}

/** How many of a trip's travelers belong to each segment. */
export function segmentWeights(
  travelerWeight: number,
  segments: readonly TravelerSegment[],
): number[] {
  const totalShare = segments.reduce(
    (sum, segment) => sum + Math.max(0, segment.share),
    0,
  );
  if (!(totalShare > 0)) throw new Error("traveler segments carry no share");
  let assigned = 0;
  return segments.map((segment, index) => {
    const weight =
      index === segments.length - 1
        ? travelerWeight - assigned
        : (travelerWeight * Math.max(0, segment.share)) / totalShare;
    assigned += weight;
    return Math.max(0, weight);
  });
}

export type MobilityDecision = Readonly<{
  mode: "car" | "transit" | "walk" | "cycle" | "unmet";
  travelerWeight: number;
  purpose: MobilityPersonTrip["purpose"];
  chosenCost: number;
  expectedWaitTicks: number;
}>;

export type MobilityFiscalDelta = Readonly<{
  operatingCost: number;
  fareRevenue: number;
}>;
export type MobilitySchedulerStateSnapshot = Readonly<{
  decisions: readonly MobilityDecision[];
  crowdingPenaltyTicks: number;
  fiscalOperatingCursor: number;
  fiscalFareCursor: number;
  passengers: PassengerQueueSnapshot;
  vehicles: TransitVehicleStateSnapshot;
  operations: TransitOperationsStateSnapshot;
}>;

const MAX_ACCEPTABLE: Readonly<Record<MobilityPersonTrip["purpose"], number>> =
  Object.freeze({ commute: 240, shopping: 180 });
const QUEUE_PRESSURE_TICKS_PER_VEHICLE_LOAD = 60;
const CARDINAL = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
] as const;

type StopJourneyContext = Pick<
  MobilityTickContext,
  "roadGraph" | "transit" | "roadTravelTime" | "tick" | "costEpoch"
>;
type SegmentRoutingContext = StopJourneyContext &
  Pick<MobilityTickContext, "pathfinding">;

const UNMET_COST_SENTINEL = -1;

export class MobilityScheduler {
  private windows: readonly CrossingWindow[] = Object.freeze([]);
  crossingWindows(): readonly CrossingWindow[] {
    return this.windows;
  }

  crossingNodes(tick: number): ReadonlySet<string> {
    return new Set(
      this.windows
        .filter((w) => w.start <= tick && tick < w.end)
        .map((w) => w.node),
    );
  }

  pruneCrossings(graph: TransportationGraph): void {
    this.windows = Object.freeze(
      this.windows.filter((w) => graph.outgoingEdges(w.node).length > 2),
    );
  }

  restoreCrossings(
    input: unknown,
    graph: TransportationGraph,
    tick: number,
  ): void {
    if (!Array.isArray(input)) throw new Error("invalid crossing windows");
    const candidate: CrossingWindow[] = [];
    const seen = new Set<string>();
    for (const row of input as unknown[]) {
      if (
        !row ||
        typeof row !== "object" ||
        !("node" in row) ||
        !("start" in row) ||
        !("end" in row)
      )
        throw new Error("invalid crossing record");
      const { node, start, end } = row;
      if (
        typeof node !== "string" ||
        !graph.getNode(node) ||
        graph.outgoingEdges(node).length < 3 ||
        typeof start !== "number" ||
        typeof end !== "number" ||
        !Number.isSafeInteger(start) ||
        !Number.isSafeInteger(end) ||
        start < 0 ||
        end <= tick ||
        (end - start !== ACTIVE_MODE_RULES.cycleTicksPerCell &&
          end - start !== ACTIVE_MODE_RULES.walkTicksPerCell) ||
        seen.has(node + "@" + start + "@" + end)
      )
        throw new Error("invalid crossing window or junction");
      seen.add(node + "@" + start + "@" + end);
      candidate.push(Object.freeze({ node, start, end }));
    }
    this.windows = Object.freeze(candidate);
  }

  private scheduleCrossings(
    trace: StreetJourney,
    context: MobilityTickContext,
  ): void {
    if (!context.crossingControl) return;
    const step =
      trace.mode === "walk"
        ? ACTIVE_MODE_RULES.walkTicksPerCell
        : ACTIVE_MODE_RULES.cycleTicksPerCell;
    let at = trace.departureTick + step / 2;
    const added: CrossingWindow[] = [];
    for (let i = 1; i < trace.path.length - 1; i++) {
      const cell = trace.path[i],
        prev = trace.path[i - 1];
      if (!cell || !prev) break;
      const node = `n:${cell.x},${cell.y}`;
      const control = context.crossingControl(node);
      if (control) {
        at += curbWait(control, cell.x !== prev.x, at);
        const start = Math.ceil(at),
          end = start + step;
        if (!Number.isSafeInteger(end)) break;
        if (
          end > context.tick &&
          !this.windows.some(
            (w) => w.node === node && w.start === start && w.end === end,
          )
        )
          added.push(Object.freeze({ node, start, end }));
      }
      at += step;
    }
    if (added.length) this.windows = Object.freeze([...this.windows, ...added]);
  }

  readonly multimodalGraph = new MultimodalRoutingGraph();
  readonly journeyPlanner = new JourneyPlanner();
  readonly modeChoice = new ModeChoiceSystem();
  readonly passengers = new PassengerQueueSystem();
  readonly vehicles = new TransitVehicleSystem();
  readonly operations = new TransitOperationsSystem();

  private readonly activePathfinding = new PathfindingSystem();
  private readonly previewGraph = new MultimodalRoutingGraph();
  private readonly parcelPreviewGraph = new MultimodalRoutingGraph();
  private traces: readonly StreetJourney[] = Object.freeze([]);
  streetJourneys(): readonly StreetJourney[] {
    return this.traces;
  }

  private readonly decisions: MobilityDecision[] = [];
  private crowdingPenaltyTicks = 0;
  private fiscalOperatingCursor = 0;
  private fiscalFareCursor = 0;

  setCrowdingPenaltyTicks(value: number): number {
    this.crowdingPenaltyTicks = Math.max(0, Number.isFinite(value) ? value : 0);
    return this.crowdingPenaltyTicks;
  }

  /** Explicit, read-only query. Neither the live route caches nor rider state are touched. */
  previewStopJourney(
    context: StopJourneyContext,
    origin: string,
    destination: string,
    lowGradientStopApproaches = false,
  ): JourneyPlan | null {
    const start = context.transit.getStop(origin);
    const end = context.transit.getStop(destination);
    if (origin === destination || !start || !end) return null;
    if (
      lowGradientStopApproaches &&
      (!lowGradientStopApproachCount(
        start,
        context.roadGraph,
        context.transit,
      ) ||
        !lowGradientStopApproachCount(end, context.roadGraph, context.transit))
    )
      return null;
    this.prepareStopPreviewGraph(context);
    // Explicit probes are not authoritative mobility requests; avoid retaining all OD pairs a player tries.
    return new JourneyPlanner().plan(
      this.previewGraph,
      `stop:${origin}`,
      `stop:${destination}`,
      { mode: "transit", lowGradientStopApproaches },
    );
  }

  previewIntermodalTransfers(context: StopJourneyContext, stopId: string) {
    if (!context.transit.getStop(stopId)) return [];
    this.prepareStopPreviewGraph(context);
    return this.previewGraph.intermodalTransfersAt(stopId);
  }

  private prepareStopPreviewGraph(context: StopJourneyContext): void {
    const epoch = context.costEpoch ?? Math.floor(context.tick / 10);
    let routing: SegmentRoutingContext | undefined;
    this.previewGraph.rebuild(
      context.roadGraph,
      context.transit,
      (line, from, to, mode) => {
        routing ??= { ...context, pathfinding: new PathfindingSystem() };
        return this.segmentTicks(line, from, to, mode, routing);
      },
      epoch,
    );
  }

  /** Read-only route between candidate frontage road nodes, including street walking. */
  previewRoadJourney(
    context: StopJourneyContext,
    origins: readonly string[],
    destinations: readonly string[],
  ): JourneyPlan | null {
    if (
      !origins.some((id) => context.roadGraph.getNode(id)) ||
      !destinations.some((id) => context.roadGraph.getNode(id))
    )
      return null;
    const epoch = context.costEpoch ?? Math.floor(context.tick / 10);
    let routing: SegmentRoutingContext | undefined;
    this.parcelPreviewGraph.rebuild(
      context.roadGraph,
      context.transit,
      (line, from, to, mode) => {
        routing ??= { ...context, pathfinding: new PathfindingSystem() };
        return this.segmentTicks(line, from, to, mode, routing);
      },
      epoch,
      (edge) =>
        Number.isFinite(context.roadTravelTime(edge))
          ? edge.lengthCells * ACTIVE_MODE_RULES.walkTicksPerCell
          : Infinity,
    );
    return new JourneyPlanner().planAny(
      this.parcelPreviewGraph,
      origins,
      destinations,
      { mode: "transit" },
    );
  }

  tick(context: MobilityTickContext): MobilitySnapshot {
    this.multimodalGraph.rebuild(
      context.roadGraph,
      context.transit,
      (lineId, fromStopId, toStopId, mode) =>
        this.segmentTicks(lineId, fromStopId, toStopId, mode, context),
      context.costEpoch ?? Math.floor(context.tick / 10),
    );

    this.operations.step(
      context.tick,
      context.transit,
      this.vehicles,
      this.passengers,
      context.roadGraph,
      context.pathfinding,
      context.roadTravelTime,
    );

    if (this.windows.length)
      this.windows = Object.freeze(
        this.windows.filter((w) => w.end > context.tick),
      );
    const trips = context.generateTrips();
    if (trips.length > 0) {
      // Same-tick OD pairs share lookups without retaining stale closures or
      // affecting car/transit routing counters.
      this.activePathfinding.clearCache();
      for (const trip of trips) this.routeTrip(trip, context);
    }
    return this.snapshot();
  }

  snapshot(): MobilitySnapshot {
    const totalDecisionWeight = this.decisions.reduce(
      (sum, decision) => sum + decision.travelerWeight,
      0,
    );
    const modeWeight = (mode: MobilityDecision["mode"]): number =>
      this.decisions
        .filter((decision) => decision.mode === mode)
        .reduce((sum, decision) => sum + decision.travelerWeight, 0);
    const successful = this.decisions.filter(
      (decision) =>
        decision.mode !== "unmet" && Number.isFinite(decision.chosenCost),
    );
    const successfulWeight = successful.reduce(
      (sum, decision) => sum + decision.travelerWeight,
      0,
    );
    const weightedAccessibility = successful.reduce((sum, decision) => {
      const max = MAX_ACCEPTABLE[decision.purpose];
      const quality = Math.max(0, Math.min(1, 1 - decision.chosenCost / max));
      return sum + quality * decision.travelerWeight;
    }, 0);
    const transitDecisions = this.decisions.filter(
      (decision) => decision.mode === "transit",
    );
    const transitWeight = transitDecisions.reduce(
      (sum, decision) => sum + decision.travelerWeight,
      0,
    );
    const scheduledWaitTicks =
      transitWeight <= 0
        ? 0
        : transitDecisions.reduce(
            (sum, decision) =>
              sum + decision.expectedWaitTicks * decision.travelerWeight,
            0,
          ) / transitWeight;
    const meanWaitTicks = scheduledWaitTicks + this.capacityPressureTicks();

    const lineIds = this.operations.listLineIds();
    let ridership = 0;
    let reliabilityWeight = 0;
    let reliabilityNumerator = 0;
    let transitOperatingCost = 0;
    let transitFareRevenue = 0;
    for (const lineId of lineIds) {
      const line = this.operations.snapshotLineWithVehicles(
        lineId,
        this.vehicles,
      );
      ridership += line.completedPassengerWeight;
      transitOperatingCost += line.operatingCost;
      transitFareRevenue += line.fareRevenue;
      const weight = Math.max(1, line.vehicleTicks);
      reliabilityNumerator += line.reliability * weight;
      reliabilityWeight += weight;
    }
    const onboard = this.vehicles
      .listVehicles()
      .reduce(
        (sum, vehicle) =>
          sum +
          vehicle.onboard.reduce(
            (inner, cohort) => inner + cohort.travelerWeight,
            0,
          ),
        0,
      );
    const totalCapacity = this.vehicles
      .listVehicles()
      .reduce((sum, vehicle) => sum + vehicle.capacity, 0);
    const crowding =
      totalCapacity <= 0
        ? 0
        : Math.max(0, Math.min(1, onboard / totalCapacity));

    return Object.freeze({
      carModeShare:
        totalDecisionWeight <= 0 ? 0 : modeWeight("car") / totalDecisionWeight,
      transitModeShare:
        totalDecisionWeight <= 0
          ? 0
          : modeWeight("transit") / totalDecisionWeight,
      activeModeShare:
        totalDecisionWeight <= 0
          ? 0
          : (modeWeight("walk") + modeWeight("cycle")) / totalDecisionWeight,
      unmetShare:
        totalDecisionWeight <= 0
          ? 0
          : modeWeight("unmet") / totalDecisionWeight,
      personAccessibility:
        totalDecisionWeight <= 0
          ? 1
          : successfulWeight <= 0
            ? 0
            : weightedAccessibility / totalDecisionWeight,
      ridership,
      meanWaitTicks,
      reliability:
        reliabilityWeight <= 0 ? 1 : reliabilityNumerator / reliabilityWeight,
      crowding,
      transitOperatingCost,
      transitFareRevenue,
    });
  }

  /** Read the same net revenue and cursor used by the next fiscal settlement. */
  fareSettlementView() {
    return this.fareSettlementFromNet(this.snapshot().transitFareRevenue);
  }

  private fareSettlementFromNet(netFares: number) {
    const creditedCursor = this.fiscalFareCursor;
    const balance = netFares - creditedCursor;
    return Object.freeze({
      netFares,
      creditedCursor,
      pendingCredit: Math.max(0, balance),
      refundOffset: Math.max(0, -balance),
    });
  }

  consumeFiscalDelta(): MobilityFiscalDelta {
    const snapshot = this.snapshot();
    const operatingCost = Math.max(
      0,
      snapshot.transitOperatingCost - this.fiscalOperatingCursor,
    );
    this.fiscalOperatingCursor = snapshot.transitOperatingCost;
    // Fare refunds (F1) can lower cumulative fare revenue below the cursor
    // after the treasury was already credited. Leave the cursor above
    // cumulative revenue in that case: the pending refund (cursor minus
    // cumulative revenue, both persisted in saves) nets against future fare
    // credits, so the same trip is never credited to the treasury twice.
    // No negative delta is returned, so settlement never debits mid-flight.
    const fare = this.fareSettlementFromNet(snapshot.transitFareRevenue);
    const fareRevenue = fare.pendingCredit;
    if (fareRevenue > 0) this.fiscalFareCursor = fare.netFares;
    return Object.freeze({ operatingCost, fareRevenue });
  }

  snapshotState(): MobilitySchedulerStateSnapshot {
    return Object.freeze({
      // Unmet trips carry an infinite cost in memory; saves only hold finite numbers,
      // so encode it as -1 (real costs are never negative) and decode on restore.
      decisions: Object.freeze(
        this.decisions.map((decision) =>
          Object.freeze({
            ...decision,
            chosenCost: Number.isFinite(decision.chosenCost)
              ? decision.chosenCost
              : UNMET_COST_SENTINEL,
          }),
        ),
      ),
      crowdingPenaltyTicks: this.crowdingPenaltyTicks,
      fiscalOperatingCursor: this.fiscalOperatingCursor,
      fiscalFareCursor: this.fiscalFareCursor,
      passengers: this.passengers.snapshot(),
      vehicles: this.vehicles.snapshotState(),
      operations: this.operations.snapshotState(),
    });
  }

  restoreState(state: MobilitySchedulerStateSnapshot): void {
    // Atomic across the owned subsystems: snapshot the live state first and
    // roll every part back if any subsystem rejects the candidate, so a
    // failed restore commits nothing observable.
    const backup = {
      decisions: [...this.decisions],
      crowdingPenaltyTicks: this.crowdingPenaltyTicks,
      fiscalOperatingCursor: this.fiscalOperatingCursor,
      fiscalFareCursor: this.fiscalFareCursor,
      passengers: this.passengers.snapshot(),
      vehicles: this.vehicles.snapshotState(),
      operations: this.operations.snapshotState(),
    };
    try {
      if (
        !state ||
        typeof state !== "object" ||
        !Array.isArray(state.decisions) ||
        !Number.isFinite(state.crowdingPenaltyTicks) ||
        state.crowdingPenaltyTicks < 0 ||
        !Number.isFinite(state.fiscalOperatingCursor) ||
        state.fiscalOperatingCursor < 0 ||
        !Number.isFinite(state.fiscalFareCursor) ||
        state.fiscalFareCursor < 0
      ) {
        throw new Error("invalid mobility scheduler state");
      }
      this.decisions.length = 0;
      this.decisions.push(
        ...state.decisions.map((decision) =>
          Object.freeze({
            ...decision,
            chosenCost:
              decision.chosenCost === UNMET_COST_SENTINEL ||
              decision.chosenCost === null ||
              !Number.isFinite(decision.chosenCost)
                ? Number.POSITIVE_INFINITY
                : decision.chosenCost,
          }),
        ),
      );
      this.crowdingPenaltyTicks = state.crowdingPenaltyTicks;
      this.fiscalOperatingCursor = state.fiscalOperatingCursor;
      this.fiscalFareCursor = state.fiscalFareCursor;
      this.passengers.restore(state.passengers);
      this.vehicles.restoreState(state.vehicles);
      this.operations.restoreState(state.operations);
      this.traces = Object.freeze([]);
    } catch (error) {
      // Direct assignment of the captured snapshots, deliberately without
      // re-validation: replaying through the strict restore validators could
      // throw a second error (live state need not satisfy candidate-input
      // rules), replacing the original rejection and leaving the rollback
      // half-applied.
      this.decisions.length = 0;
      this.decisions.push(...backup.decisions);
      this.crowdingPenaltyTicks = backup.crowdingPenaltyTicks;
      this.fiscalOperatingCursor = backup.fiscalOperatingCursor;
      this.fiscalFareCursor = backup.fiscalFareCursor;
      this.passengers.restoreCaptured(backup.passengers);
      this.vehicles.restoreCaptured(backup.vehicles);
      this.operations.restoreCaptured(backup.operations);
      this.journeyPlanner.clearCache();
      this.multimodalGraph.sourceRoadRevision = -1;
      this.multimodalGraph.sourceTransitRevision = -1;
      this.multimodalGraph.sourceCostEpoch = -1;
      this.previewGraph.sourceTransitRevision = -1;
      this.parcelPreviewGraph.sourceTransitRevision = -1;
      throw error;
    }
    this.journeyPlanner.clearCache();
    this.multimodalGraph.sourceRoadRevision = -1;
    this.multimodalGraph.sourceTransitRevision = -1;
    this.multimodalGraph.sourceCostEpoch = -1;
    this.previewGraph.sourceTransitRevision = -1;
    this.parcelPreviewGraph.sourceTransitRevision = -1;
  }

  private routeTrip(
    trip: MobilityPersonTrip,
    context: MobilityTickContext,
  ): void {
    const start = trip.originRoadNodeId;
    const end = trip.destinationRoadNodeId;
    if (!start || !end) {
      this.record({
        mode: "unmet",
        travelerWeight: trip.travelerWeight,
        purpose: trip.purpose,
        chosenCost: Number.POSITIVE_INFINITY,
        expectedWaitTicks: 0,
      });
      return;
    }
    const segments = context.travelerSegments?.(trip) ?? [];
    if (start === end) {
      // Shared frontage needs no vehicle. Preserve the frozen V7 aggregate
      // classification for callers that do not supply traveler segments.
      this.record({
        mode: segments.length > 0 ? "walk" : "car",
        travelerWeight: trip.travelerWeight,
        purpose: trip.purpose,
        chosenCost: 0,
        expectedWaitTicks: 0,
      });
      return;
    }

    const carRoute = context.routeCar
      ? context.routeCar(trip, start, end)
      : context.pathfinding.findRoute(context.roadGraph, start, end, {
          edgeCost: context.roadTravelTime,
          costKey: `mobility-car:${context.costEpoch ?? Math.floor(context.tick / 10)}`,
        });
    const rawCarPlan = this.carJourneyPlan(carRoute);
    const transitOptions = {
      mode: "transit" as const,
      transferPenaltyTicks: 20,
      fareWeightTicksPerCurrency: 4,
      costKey: `mobility-transit:${context.costEpoch ?? Math.floor(context.tick / 10)}`,
    };
    const rawTransitPlan = this.journeyPlanner.plan(
      this.multimodalGraph,
      start,
      end,
      transitOptions,
    );
    if (segments.length > 0) {
      // The restricted search is needed only when the unrestricted winner
      // used a steep connector. The same best plan can otherwise be reused.
      const lowGradientTransitPlan =
        rawTransitPlan?.legs.some((leg) => leg.steepApproach) &&
        segments.some((segment) => segment.reducedMobility && segment.share > 0)
          ? this.journeyPlanner.plan(this.multimodalGraph, start, end, {
              ...transitOptions,
              lowGradientStopApproaches: true,
            })
          : rawTransitPlan;
      this.routeSegmentedTrip(
        trip,
        segments,
        carRoute,
        rawCarPlan,
        rawTransitPlan,
        lowGradientTransitPlan,
        context,
        start,
        end,
      );
      return;
    }
    const carPlan = this.applyGeneralizedCost("car", trip, rawCarPlan, context);
    const transitPlan = this.applyGeneralizedCost(
      "transit",
      trip,
      rawTransitPlan,
      context,
    );
    const choice = this.modeChoice.choose(carPlan, transitPlan, {
      crowdingPenaltyTicks:
        this.crowdingPenaltyTicks + this.capacityPressureTicks(),
    });

    if (
      choice.mode === "car" &&
      carRoute &&
      carPlan &&
      (context.reserveCarTrip?.(trip) ?? true)
    ) {
      context.submitCarTrip(trip, trip.travelerWeight, carRoute);
      this.record({
        mode: "car",
        travelerWeight: trip.travelerWeight,
        purpose: trip.purpose,
        chosenCost: choice.carCost,
        expectedWaitTicks: 0,
      });
      return;
    }
    if (
      choice.mode === "transit" &&
      transitPlan &&
      this.enqueueTransitTrip(trip, transitPlan, context.transit)
    ) {
      this.record({
        mode: "transit",
        travelerWeight: trip.travelerWeight,
        purpose: trip.purpose,
        chosenCost: choice.transitCost,
        expectedWaitTicks: transitPlan.expectedWaitTicks,
      });
      return;
    }
    if (
      choice.mode === "transit" &&
      carRoute &&
      carPlan &&
      (context.reserveCarTrip?.(trip) ?? true)
    ) {
      context.submitCarTrip(trip, trip.travelerWeight, carRoute);
      this.record({
        mode: "car",
        travelerWeight: trip.travelerWeight,
        purpose: trip.purpose,
        chosenCost: choice.carCost,
        expectedWaitTicks: 0,
      });
      return;
    }
    this.record({
      mode: "unmet",
      travelerWeight: trip.travelerWeight,
      purpose: trip.purpose,
      chosenCost: Number.POSITIVE_INFINITY,
      expectedWaitTicks: 0,
    });
  }

  /**
   * 5R.1/5R.2: every segment ranks car (if it has one), transit, cycling and
   * walking by its own generalized cost. Choices are summed per mode, so the
   * trip still submits at most one car trip and one transit cohort, and the
   * segment weights always add back to the trip weight.
   */
  private routeSegmentedTrip(
    trip: MobilityPersonTrip,
    segments: readonly TravelerSegment[],
    carRoute: RouteResult | null,
    rawCarPlan: JourneyPlan | null,
    rawTransitPlan: JourneyPlan | null,
    lowGradientTransitPlan: JourneyPlan | null,
    context: MobilityTickContext,
    start: string,
    end: string,
  ): void {
    type Mode = MobilityDecision["mode"];
    type Option = { cost: number; waitTicks: number } & (
      | { mode: Exclude<Mode, "transit"> }
      | { mode: "transit"; plan: JourneyPlan }
    );
    const rank: Readonly<Record<Mode, number>> = {
      walk: 0,
      cycle: 1,
      transit: 2,
      car: 3,
      unmet: 4,
    };
    // Walk on the street graph; live cycling has its own permitted path.
    const originNode = context.roadGraph.getNode(start);
    const destinationNode = context.roadGraph.getNode(end);
    const lowerBound =
      originNode && destinationNode
        ? Math.abs(originNode.x - destinationNode.x) +
          Math.abs(originNode.y - destinationNode.y)
        : Infinity;
    const activeRoute =
      lowerBound <= ACTIVE_MODE_RULES.maxCycleCells
        ? this.activePathfinding.findRoute(context.roadGraph, start, end, {
            edgeCost: (edge) =>
              Number.isFinite(context.roadTravelTime(edge))
                ? edge.lengthCells
                : Infinity,
            costKey: "active-distance",
          })
        : null;
    const cells = activeRoute?.totalCost ?? Number.POSITIVE_INFINITY;
    const cycleRoute =
      lowerBound <= ACTIVE_MODE_RULES.maxCycleCells &&
      segments.some((segment) => !segment.reducedMobility && segment.share > 0)
        ? context.routeCycle
          ? context.routeCycle(start, end)
          : activeRoute && {
              nodeIds: activeRoute.nodeIds,
              distanceCells: activeRoute.totalCost,
            }
        : null;
    const cycleCells = cycleRoute?.distanceCells ?? Number.POSITIVE_INFINITY;
    const crowding = this.crowdingPenaltyTicks + this.capacityPressureTicks();
    const weights = segmentWeights(trip.travelerWeight, segments);
    const { routeStroll } = context;
    const stroll = (
      mode: "walk" | "cycle",
      distance: number,
      longest: number,
      ticksPerCell: number,
      shortest: readonly string[] | undefined,
    ) => {
      if (!(distance <= longest)) return null;
      const nodeIds = routeStroll?.(mode, trip, start, end);
      if (nodeIds)
        return { nodeIds, cost: (nodeIds.length - 1) * ticksPerCell };
      if (routeStroll) return null;
      return { nodeIds: shortest ?? [], cost: distance * ticksPerCell };
    };
    const walk = stroll(
      "walk",
      cells,
      ACTIVE_MODE_RULES.maxWalkCells,
      ACTIVE_MODE_RULES.walkTicksPerCell,
      activeRoute?.nodeIds,
    );
    const ride = stroll(
      "cycle",
      cycleCells,
      ACTIVE_MODE_RULES.maxCycleCells,
      ACTIVE_MODE_RULES.cycleTicksPerCell,
      cycleRoute?.nodeIds,
    );
    const ranked = segments.map((segment): Option[] => {
      const options: Option[] = [];
      if (segment.carAvailable && carRoute) {
        const plan = this.applyGeneralizedCost(
          "car",
          trip,
          rawCarPlan,
          context,
          segment,
        );
        if (plan)
          options.push({
            mode: "car",
            cost: plan.totalGeneralizedCost,
            waitTicks: 0,
          });
      }
      const plan = segment.reducedMobility
        ? lowGradientTransitPlan
        : rawTransitPlan;
      const transit = this.applyGeneralizedCost(
        "transit",
        trip,
        plan,
        context,
        segment,
      );
      if (transit && plan)
        options.push({
          mode: "transit",
          plan,
          cost:
            transit.totalGeneralizedCost +
            crowding *
              (segment.reducedMobility
                ? ACTIVE_MODE_RULES.reducedMobilityCrowdingFactor
                : 1),
          waitTicks: transit.expectedWaitTicks,
        });
      const walkLimit = segment.reducedMobility
        ? ACTIVE_MODE_RULES.maxAccessibleWalkCells
        : ACTIVE_MODE_RULES.maxWalkCells;
      if (walk && cells <= walkLimit)
        options.push({ mode: "walk", cost: walk.cost, waitTicks: 0 });
      if (ride && !segment.reducedMobility)
        options.push({
          mode: "cycle",
          cost: ride.cost + ACTIVE_MODE_RULES.cycleComfortTicks,
          waitTicks: 0,
        });
      return options.sort(
        (a, b) => a.cost - b.cost || rank[a.mode] - rank[b.mode],
      );
    });

    let carAllowed = true;
    let unavailableTransitPlans: Set<JourneyPlan> | undefined;
    const hasAlternate =
      lowGradientTransitPlan !== null &&
      lowGradientTransitPlan !== rawTransitPlan;
    let carReserved = false;
    for (;;) {
      const picks = ranked.map(
        (options) =>
          options.find(
            (option) =>
              (option.mode !== "car" || carAllowed) &&
              (option.mode !== "transit" ||
                !unavailableTransitPlans?.has(option.plan)),
          ) ?? {
            mode: "unmet" as const,
            cost: Number.POSITIVE_INFINITY,
            waitTicks: 0,
          },
      );
      const weightOf = (mode: Mode): number =>
        picks.reduce(
          (sum, pick, index) =>
            sum + (pick.mode === mode ? (weights[index] ?? 0) : 0),
          0,
        );
      const carWeight = weightOf("car");
      if (carWeight > 0 && !carReserved) {
        if (!(context.reserveCarTrip?.(trip) ?? true)) {
          carAllowed = false;
          continue;
        }
        carReserved = true;
      }
      if (!hasAlternate) {
        // A typical trip has one itinerary for every traveler; do not build
        // plan groups or allocate alternate cohort IDs on this hot path.
        const transitWeight = weightOf("transit");
        if (
          transitWeight > 0 &&
          rawTransitPlan &&
          !this.enqueueTransitTrip(
            { ...trip, travelerWeight: transitWeight },
            rawTransitPlan,
            context.transit,
          )
        ) {
          (unavailableTransitPlans ??= new Set()).add(rawTransitPlan);
          continue;
        }
      } else {
        const weightByPlan = new Map<JourneyPlan, number>();
        for (const [index, pick] of picks.entries()) {
          const weight = weights[index] ?? 0;
          if (pick.mode === "transit" && weight > 0)
            weightByPlan.set(
              pick.plan,
              (weightByPlan.get(pick.plan) ?? 0) + weight,
            );
        }
        // Build and validate all cohorts before changing the queue. A route that
        // cannot be represented may fall back independently of the other route.
        const cohorts: TransitPassengerCohort[] = [];
        let rejectedPlan = false;
        for (const [plan, travelerWeight] of weightByPlan) {
          const cohort = this.transitTripCohort(
            { ...trip, travelerWeight },
            plan,
            context.transit,
            cohorts.length === 0
              ? `transit-passenger:${trip.id}`
              : `transit-passenger-alt:${trip.id}`,
          );
          if (!cohort) {
            (unavailableTransitPlans ??= new Set()).add(plan);
            rejectedPlan = true;
            break;
          }
          cohorts.push(cohort);
        }
        if (rejectedPlan) continue;
        for (const cohort of cohorts) {
          if (!this.enqueueTransitCohort(cohort))
            throw new Error("validated transit cohort was rejected");
        }
      }
      if (carWeight > 0 && carRoute)
        context.submitCarTrip(trip, carWeight, carRoute);
      for (const mode of [
        "car",
        "transit",
        "walk",
        "cycle",
        "unmet",
      ] as const) {
        const weight = weightOf(mode);
        if (weight <= 0) continue;
        if (mode === "walk" || mode === "cycle") {
          const nodes = (mode === "cycle" ? ride : walk)?.nodeIds ?? [];
          const path = nodes.flatMap((id) => {
            const node = context.roadGraph.getNode(id);
            return node ? [Object.freeze({ x: node.x, y: node.y })] : [];
          });
          if (path.length > 1 && path.length === nodes.length) {
            const {
              id,
              originBuildingId,
              destinationBuildingId,
              purpose,
              departureTick,
            } = trip;
            const trace: StreetJourney = Object.freeze({
              id,
              originBuildingId,
              destinationBuildingId,
              purpose,
              departureTick,
              mode,
              travelerWeight: weight,
              path: Object.freeze(path),
            });
            this.scheduleCrossings(trace, context);
            this.traces = Object.freeze([...this.traces.slice(-127), trace]);
          }
        }
        let costSum = 0;
        let waitSum = 0;
        picks.forEach((pick, index) => {
          if (pick.mode !== mode) return;
          costSum += pick.cost * (weights[index] ?? 0);
          waitSum += pick.waitTicks * (weights[index] ?? 0);
        });
        this.record({
          mode,
          travelerWeight: weight,
          purpose: trip.purpose,
          chosenCost:
            mode === "unmet" ? Number.POSITIVE_INFINITY : costSum / weight,
          expectedWaitTicks: waitSum / weight,
        });
      }
      return;
    }
  }

  private applyGeneralizedCost(
    mode: "car" | "transit",
    trip: MobilityPersonTrip,
    plan: JourneyPlan | null,
    context: MobilityTickContext,
    segment?: TravelerSegment,
  ): JourneyPlan | null {
    if (!plan) return null;
    const cost =
      segment === undefined
        ? context.generalizedCost?.(mode, trip, plan)
        : context.generalizedCost?.(mode, trip, plan, segment);
    if (cost === null) return null;
    if (cost === undefined) return plan;
    if (!Number.isFinite(cost) || cost < 0)
      throw new Error("invalid generalized travel cost");
    return Object.freeze({ ...plan, totalGeneralizedCost: cost });
  }

  private carJourneyPlan(route: RouteResult | null): JourneyPlan | null {
    if (!route) return null;
    return Object.freeze({
      mode: "car",
      nodeIds: Object.freeze([...route.nodeIds]),
      legs: Object.freeze([]),
      totalGeneralizedCost: route.totalCost,
      walkingTicks: 0,
      expectedWaitTicks: 0,
      inVehicleTicks: route.totalCost,
      transferPenaltyTicks: 0,
      fare: 0,
      boardings: 0,
      transfers: 0,
    });
  }

  private enqueueTransitTrip(
    trip: MobilityPersonTrip,
    plan: JourneyPlan,
    transit: TransitNetworkSystem,
  ): boolean {
    const cohort = this.transitTripCohort(
      trip,
      plan,
      transit,
      `transit-passenger:${trip.id}`,
    );
    return cohort !== null && this.enqueueTransitCohort(cohort);
  }

  private transitTripCohort(
    trip: MobilityPersonTrip,
    plan: JourneyPlan,
    transit: TransitNetworkSystem,
    cohortId: string,
  ): TransitPassengerCohort | null {
    if (!(trip.travelerWeight > 0) || !Number.isFinite(trip.travelerWeight))
      return null;
    const boardingLegs = plan.legs.filter(
      (leg) => leg.kind === "board" && leg.lineId,
    );
    const alightLegs = plan.legs.filter(
      (leg) => leg.kind === "alight" && leg.lineId,
    );
    if (boardingLegs.length === 0 || boardingLegs.length !== alightLegs.length)
      return null;

    const transfers: TransitTransferLeg[] = [];
    for (let i = 1; i < boardingLegs.length; i++) {
      const board = boardingLegs[i];
      const alight = alightLegs[i];
      if (!board?.lineId || !alight?.lineId || board.lineId !== alight.lineId)
        return null;
      transfers.push({
        lineId: board.lineId,
        directionKey: this.directionForPlan(
          plan,
          transit,
          board.lineId,
          board.to,
        ),
        boardingStopId: this.stopIdFromNode(board.from),
        alightingStopId: this.stopIdFromNode(alight.to),
      });
    }

    const firstBoard = boardingLegs[0];
    const firstAlight = alightLegs[0];
    if (
      !firstBoard?.lineId ||
      !firstAlight?.lineId ||
      firstBoard.lineId !== firstAlight.lineId ||
      !trip.destinationRoadNodeId
    )
      return null;
    return Object.freeze({
      id: cohortId,
      personTripId: trip.id,
      travelerWeight: trip.travelerWeight,
      lineId: firstBoard.lineId,
      directionKey: this.directionForPlan(
        plan,
        transit,
        firstBoard.lineId,
        firstBoard.to,
      ),
      boardingStopId: this.stopIdFromNode(firstBoard.from),
      alightingStopId: this.stopIdFromNode(firstAlight.to),
      destinationRoadNodeId: trip.destinationRoadNodeId,
      enqueuedTick: trip.departureTick,
      transferLegs: Object.freeze(transfers),
    });
  }

  private enqueueTransitCohort(cohort: TransitPassengerCohort): boolean {
    return this.passengers.enqueue(
      cohort.boardingStopId,
      cohort.lineId,
      cohort.directionKey,
      cohort,
    );
  }

  private directionForPlan(
    plan: JourneyPlan,
    transit: TransitNetworkSystem,
    lineId: string,
    platformFrom: string,
  ): "forward" | "reverse" {
    const ride = plan.legs.find(
      (leg) =>
        leg.kind === "ride" &&
        leg.lineId === lineId &&
        leg.from === platformFrom,
    );
    if (!ride) return "forward";
    const line = transit.getLine(lineId);
    if (!line) return "forward";
    const fromStop = this.stopIdFromPlatform(ride.from, lineId);
    const toStop = this.stopIdFromPlatform(ride.to, lineId);
    const fromIndex = line.stopIds.indexOf(fromStop);
    const toIndex = line.stopIds.indexOf(toStop);
    if (fromIndex < 0 || toIndex < 0) return "forward";
    return toIndex >= fromIndex ? "forward" : "reverse";
  }

  private stopIdFromNode(nodeId: string): string {
    return nodeId.startsWith("stop:") ? nodeId.slice(5) : nodeId;
  }

  private stopIdFromPlatform(nodeId: string, lineId: string): string {
    // Lines and stops have colons in their names too.
    return nodeId.slice(`platform:${lineId}:`.length);
  }

  private segmentTicks(
    _lineId: string,
    fromStopId: string,
    toStopId: string,
    mode: TransitMode,
    context: SegmentRoutingContext,
  ): number {
    const from = context.transit.getStop(fromStopId);
    const to = context.transit.getStop(toStopId);
    if (!from || !to) return Number.POSITIVE_INFINITY;
    if (mode === "metro")
      return Math.max(
        10,
        (Math.abs(from.x - to.x) + Math.abs(from.y - to.y)) * 5,
      );
    const starts = this.accessNodes(from.x, from.y, context.roadGraph);
    const ends = this.accessNodes(to.x, to.y, context.roadGraph);
    if (starts.length === 0 || ends.length === 0)
      return Number.POSITIVE_INFINITY;
    let route: RouteResult | null = null;
    for (const start of starts) {
      for (const end of ends) {
        const candidate = context.pathfinding.findRoute(
          context.roadGraph,
          start,
          end,
          {
            edgeCost: (edge) =>
              surfaceTravelTicks(mode, edge, context.roadTravelTime),
            costKey: `mobility-segment:${mode}:${context.costEpoch ?? Math.floor(context.tick / 10)}`,
          },
        );
        if (!candidate) continue;
        if (
          !route ||
          candidate.totalCost < route.totalCost - 1e-9 ||
          (Math.abs(candidate.totalCost - route.totalCost) <= 1e-9 &&
            candidate.edgeIds.join("|").localeCompare(route.edgeIds.join("|")) <
              0)
        )
          route = candidate;
      }
    }
    return route?.totalCost ?? Number.POSITIVE_INFINITY;
  }

  private accessNodes(
    x: number,
    y: number,
    graph: TransportationGraph,
  ): string[] {
    return CARDINAL.map(([dx, dy]) => graph.findNodeAt(x + dx, y + dy)?.id)
      .filter((id): id is string => id !== undefined)
      .sort();
  }

  private capacityPressureTicks(): number {
    const waitingByLine = new Map<string, number>();
    for (const queue of this.passengers.snapshot().queues) {
      const waiting = queue.cohorts.reduce(
        (sum, cohort) => sum + Math.max(0, cohort.travelerWeight),
        0,
      );
      if (waiting > 0)
        waitingByLine.set(
          queue.lineId,
          (waitingByLine.get(queue.lineId) ?? 0) + waiting,
        );
    }
    if (waitingByLine.size === 0) return 0;

    const capacityByLine = new Map<string, number>();
    for (const vehicle of this.vehicles.listVehicles()) {
      if (vehicle.state === "out_of_service") continue;
      capacityByLine.set(
        vehicle.lineId,
        (capacityByLine.get(vehicle.lineId) ?? 0) +
          Math.max(0, vehicle.capacity),
      );
    }

    let totalWaiting = 0;
    let weightedPenalty = 0;
    for (const [lineId, waiting] of [...waitingByLine.entries()].sort((a, b) =>
      a[0].localeCompare(b[0]),
    )) {
      const activeCapacity = capacityByLine.get(lineId) ?? 0;
      const penalty =
        activeCapacity <= 0
          ? 600
          : Math.min(
              600,
              (waiting / Math.max(1, activeCapacity)) *
                QUEUE_PRESSURE_TICKS_PER_VEHICLE_LOAD,
            );
      totalWaiting += waiting;
      weightedPenalty += penalty * waiting;
    }
    return totalWaiting <= 0 ? 0 : weightedPenalty / totalWaiting;
  }

  private record(decision: MobilityDecision): void {
    this.decisions.push(Object.freeze({ ...decision }));
    while (this.decisions.length > 128) this.decisions.shift();
  }
}
