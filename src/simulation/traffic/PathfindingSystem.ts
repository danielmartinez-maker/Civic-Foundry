import type { TurnKind } from "../transportation/TransportNetworkTypes.ts";
import type { SignalTiming } from "./IntersectionSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "./TransportationGraph.ts";

export type RouteResult = Readonly<{
  nodeIds: readonly string[];
  edgeIds: readonly string[];
  totalCost: number;
}>;
export type RouteLookup = (
  startNodeId: string,
  endNodeId: string,
) => RouteResult | null;
export type PathfindingOptions = Readonly<{
  edgeCost?: (edge: TransportationEdge) => number;
  costKey?: string;
}>;
export type PathfindingDiagnostics = {
  requests: number;
  cacheHits: number;
  cacheMisses: number;
};

type QueueEntry = { nodeId: string; g: number; f: number };
const compareEntry = (a: QueueEntry, b: QueueEntry): number =>
  a.f - b.f || a.g - b.g || a.nodeId.localeCompare(b.nodeId);
const MAX_COST_BUCKETS = 16;
const MAX_ROUTES_PER_BUCKET = 2048;

class RouteQueue<T> {
  private readonly entries: T[] = [];
  private readonly compare: (a: T, b: T) => number;
  constructor(compare: (a: T, b: T) => number) {
    this.compare = compare;
  }
  push(entry: T): void {
    let cursor = this.entries.length;
    this.entries.push(entry);
    while (cursor > 0) {
      const parent = (cursor - 1) >> 1;
      if (this.compare(this.entries[parent]!, entry) <= 0) break;
      this.entries[cursor] = this.entries[parent]!;
      cursor = parent;
    }
    this.entries[cursor] = entry;
  }
  pop(): T | undefined {
    const first = this.entries[0];
    const tail = this.entries.pop();
    if (!tail || this.entries.length === 0) return first;
    let cursor = 0;
    for (;;) {
      const left = cursor * 2 + 1;
      const right = left + 1;
      if (left >= this.entries.length) break;
      const child =
        right < this.entries.length &&
        this.compare(this.entries[right]!, this.entries[left]!) < 0
          ? right
          : left;
      if (this.compare(this.entries[child]!, tail) >= 0) break;
      this.entries[cursor] = this.entries[child]!;
      cursor = child;
    }
    this.entries[cursor] = tail;
    return first;
  }
}

const zeroRoute = (id: string): RouteResult =>
  Object.freeze({
    nodeIds: Object.freeze([id]),
    edgeIds: Object.freeze([]),
    totalCost: 0,
  });

export class PathfindingSystem {
  readonly diagnostics: PathfindingDiagnostics = {
    requests: 0,
    cacheHits: 0,
    cacheMisses: 0,
  };
  // Pricing keys include callers' congestion/interaction epochs. Keep free-flow
  // separate so temporary generations cannot evict otherwise stable paths.
  private readonly freeFlow = new Map<string, RouteResult | null>();
  private readonly cache = new Map<string, Map<string, RouteResult | null>>();
  private cachedGraph: TransportationGraph | undefined;
  private cachedRevision = -1;

  cachedRouteCount(): number {
    let count = this.freeFlow.size;
    for (const bucket of this.cache.values()) count += bucket.size;
    return count;
  }

  findRoute(
    graph: TransportationGraph,
    startNodeId: string,
    endNodeId: string,
    options: PathfindingOptions = {},
  ): RouteResult | null {
    this.diagnostics.requests++;
    if (this.cachedGraph !== graph || this.cachedRevision !== graph.revision) {
      this.clearCache();
      this.cachedGraph = graph;
      this.cachedRevision = graph.revision;
    }
    const end = graph.getNode(endNodeId);
    if (!graph.getNode(startNodeId) || !end) {
      this.diagnostics.cacheMisses++;
      return null;
    }
    let bucket: Map<string, RouteResult | null> | undefined;
    if (options.costKey === undefined) {
      if (options.edgeCost === undefined) bucket = this.freeFlow;
    } else {
      bucket = this.cache.get(options.costKey) ?? new Map();
      this.cache.delete(options.costKey);
      this.cache.set(options.costKey, bucket);
      if (this.cache.size > MAX_COST_BUCKETS)
        this.cache.delete(this.cache.keys().next().value!);
    }
    const key = `${startNodeId}|${endNodeId}`;
    if (bucket?.has(key)) {
      this.diagnostics.cacheHits++;
      const hit = bucket.get(key) ?? null;
      bucket.delete(key);
      bucket.set(key, hit);
      return hit;
    }
    this.diagnostics.cacheMisses++;
    const edgeCost =
      options.edgeCost ?? ((edge: TransportationEdge) => edge.freeFlowTicks);
    const heuristic = options.edgeCost
      ? () => 0
      : (id: string) => {
          const node = graph.getNode(id);
          return node ? Math.abs(node.x - end.x) + Math.abs(node.y - end.y) : 0;
        };
    const route =
      this.search(
        graph,
        startNodeId,
        new Set([endNodeId]),
        edgeCost,
        heuristic,
      ).get(endNodeId) ?? null;
    if (bucket) {
      bucket.set(key, route);
      if (bucket.size > MAX_ROUTES_PER_BUCKET)
        bucket.delete(bucket.keys().next().value!);
    }
    return route;
  }

  /** Short-lived, one-cost-snapshot lookup; visit each origin only once. */
  createWeightedRouteBatch(
    graph: TransportationGraph,
    ends: readonly string[],
    edgeCost: (edge: TransportationEdge) => number,
  ): RouteLookup {
    const revision = graph.revision;
    const targets = new Set(
      ends.filter((id) => graph.getNode(id) !== undefined),
    );
    const byOrigin = new Map<string, ReadonlyMap<string, RouteResult>>();
    const edgePrices = new Map<string, number>();
    const cost = (edge: TransportationEdge): number => {
      let price = edgePrices.get(edge.id);
      if (price === undefined) {
        price = edgeCost(edge);
        edgePrices.set(edge.id, price);
      }
      return price;
    };
    return (start, end) => {
      if (graph.revision !== revision)
        throw new Error("route batch graph changed during evaluation");
      if (!targets.has(end) || !graph.getNode(start)) return null;
      let routes = byOrigin.get(start);
      if (!routes) {
        routes = this.search(graph, start, targets, cost, () => 0);
        byOrigin.set(start, routes);
      }
      return routes.get(end) ?? null;
    };
  }

  private search(
    graph: TransportationGraph,
    start: string,
    targets: ReadonlySet<string>,
    edgeCost: (edge: TransportationEdge) => number,
    heuristic: (node: string) => number,
  ): ReadonlyMap<string, RouteResult> {
    const routes = new Map<string, RouteResult>();
    const open = new RouteQueue(compareEntry);
    open.push({ nodeId: start, g: 0, f: heuristic(start) });
    const best = new Map<string, number>([[start, 0]]);
    const previous = new Map<string, TransportationEdge>();
    const remaining = new Set(targets);
    for (
      let current = open.pop();
      current && remaining.size > 0;
      current = open.pop()
    ) {
      const known = best.get(current.nodeId);
      if (known === undefined || current.g > known + 1e-9) continue;
      if (remaining.delete(current.nodeId)) {
        // Capture at first pop, before relaxing outgoing edges, exactly as
        // the point-to-point search would stop at this destination.
        const route = this.reconstruct(start, current.nodeId, known, previous);
        if (route) routes.set(current.nodeId, route);
        if (remaining.size === 0) break;
      }
      for (const edge of graph.outgoingEdges(current.nodeId)) {
        const cost = edgeCost(edge);
        if (!Number.isFinite(cost) || cost < 0) continue;
        const nextG = current.g + cost;
        const priorG = best.get(edge.to);
        const priorEdgeId = previous.get(edge.to)?.id;
        const improves = priorG === undefined || nextG < priorG - 1e-9;
        const tiesDeterministically =
          priorG !== undefined &&
          Math.abs(nextG - priorG) <= 1e-9 &&
          edge.id.localeCompare(priorEdgeId ?? "\uffff") < 0;
        if (!improves && !tiesDeterministically) continue;
        best.set(edge.to, nextG);
        previous.set(edge.to, edge);
        open.push({ nodeId: edge.to, g: nextG, f: nextG + heuristic(edge.to) });
      }
    }
    return routes;
  }

  private reconstruct(
    start: string,
    end: string,
    cost: number,
    previous: ReadonlyMap<string, TransportationEdge>,
  ): RouteResult | null {
    if (start === end) return zeroRoute(start);
    const nodeIds = [end];
    const edgeIds: string[] = [];
    let cursor = end;
    while (cursor !== start) {
      const edge = previous.get(cursor);
      if (!edge || edgeIds.length >= previous.size) return null;
      nodeIds.push(edge.from);
      edgeIds.push(edge.id);
      cursor = edge.from;
    }
    return Object.freeze({
      nodeIds: Object.freeze(nodeIds.reverse()),
      edgeIds: Object.freeze(edgeIds.reverse()),
      totalCost: cost,
    });
  }

  clearCache(): void {
    this.cache.clear();
    this.freeFlow.clear();
    this.cachedGraph = undefined;
    this.cachedRevision = -1;
  }
}

/** Costs this close are a tie. */
const TIE = 1e-9;
/** How exactly the planner knows when streets will be full. */
const SLOT_TICKS = 10;
/** It looks this many slots ahead. After that, streets only have what is not a car. */
const SLOTS = 40;
/** The time on the fastest road, for a guess that is never too high. */
const FASTEST_CELL_TICKS = 2.5;
/** Another way must save this much of the time that is left, and this many ticks. */
const WORTHWHILE_SHARE = 0.8;
const WORTHWHILE_TICKS = 10;
/** How much of a delay is left for vehicles that others make way for. */
const EMERGENCY_DELAY = 0.55;
/** How much of a lane's traffic gets through where everybody stops. */
const STOP_SHARE = 0.5;
const TICKS_PER_MINUTE = 600;

export type PlannerTurn = Readonly<{
  /** Its position among all turns. */
  index: number;
  from: number;
  to: number;
  kind: TurnKind;
  penaltyTicks: number;
  forCars: boolean;
  forBicycles: boolean;
}>;

/** One direction of a street, with the turns at its end. */
export type PlannerStreet = Readonly<{
  edge: TransportationEdge;
  lanes: number;
  isHorizontal: boolean;
  turns: readonly PlannerTurn[];
  /** Whether vehicles queue at its end. */
  hasJunction: boolean;
}>;

/** Streets in the order of their names, which decides between equal ways. */
export type PlannerNetwork = Readonly<{
  streets: readonly PlannerStreet[];
  streetByEdge: ReadonlyMap<string, number>;
  leaving: ReadonlyMap<string, readonly number[]>;
}>;

/** What crashes and road works do to a street. */
export type PlannerEffect = Readonly<{
  openShare: number;
  delayTicks: number;
  allLanesClosed: boolean;
}>;

export type PlannerConditions = Readonly<{
  network: PlannerNetwork;
  /** Undefined where nothing is in the way. */
  effect: (street: number) => PlannerEffect | undefined;
  control: (nodeId: string) => SignalTiming | "stop";
  /** What is on each edge besides cars. */
  otherLoads: Readonly<Record<string, number>>;
  tick: number;
}>;

/** Who looks for a way. */
export type Mover = Readonly<{
  weight: number;
  /** Whether it waits its turn at junctions. */
  queues: boolean;
  hasSiren: boolean;
  /** Whether it heeds turns that are closed to private cars. */
  isPrivate: boolean;
}>;

export const carMover = (weight: number): Mover => ({
  weight,
  queues: true,
  hasSiren: false,
  isPrivate: true,
});

/** Where a way begins: at a node, or on a street, that many ticks before its end. */
export type PlannerStart =
  Readonly<{ node: string }> | Readonly<{ street: number; ticksLeft: number }>;

/** Someone who gets to a junction, and how long it takes to let them through. */
type Arrival = Readonly<{ from: number; at: number; work: number }>;

/** A way with its times, which count from now. Infinite if something on it is closed. */
export type RoutePlan = Readonly<{
  stays: readonly Readonly<{ street: number; enter: number; leave: number }>[];
  arrivals: readonly Readonly<{ place: string; arrival: Arrival }>[];
  ticks: number;
  /** The time, and what else there is to dislike. */
  cost: number;
}>;

/** When a step of a search ends, and what there is to dislike about it. */
export type TimedStep = (
  turn: PlannerTurn | null,
  street: number,
  at: number,
) => Readonly<{ at: number; dislike: number }> | null;

/** When the green begins that a turn needs, since the cycle began, and how long it is. */
function greenPhase(
  timing: SignalTiming,
  kind: TurnKind,
  isHorizontal: boolean,
): readonly [start: number, ticks: number] {
  const half = timing.horizontalThroughTicks + timing.horizontalLeftTicks;
  if (isHorizontal)
    return kind === "left"
      ? [timing.horizontalThroughTicks, timing.horizontalLeftTicks]
      : [0, timing.horizontalThroughTicks];
  return kind === "left"
    ? [half + timing.verticalThroughTicks, timing.verticalLeftTicks]
    : [half, timing.verticalThroughTicks];
}

/**
 * When someone is through a signal who comes at a time and needs this many ticks of green.
 * Those who turn right need no green, as they can go whenever there is a gap.
 */
export function throughSignalAt(
  timing: SignalTiming,
  kind: TurnKind,
  isHorizontal: boolean,
  at: number,
  work: number,
): number {
  if (kind === "right") return at + work;
  const [start, green] = greenPhase(timing, kind, isHorizontal);
  const cycle = timing.cycleTicks;
  const since = at - timing.phaseOffsetTicks - start;
  const phase = ((since % cycle) + cycle) % cycle;
  let left = work;
  if (phase < green) {
    if (left <= green - phase) return at + left;
    left -= green - phase;
  }
  const next = at + cycle - phase;
  const full = Math.max(0, Math.ceil(left / green) - 1);
  return next + full * cycle + (left - full * green);
}

/**
 * Finds ways with the time in mind. Whoever plans a way knows where the cars that are on
 * their way will be by then, how long queues at junctions will still be, and which lights
 * will be green. Everything follows from what is on the streets, so nothing of it is saved.
 */
export class RoutePlanner {
  readonly network: PlannerNetwork;
  private readonly conditions: PlannerConditions;
  private readonly others: Float64Array;
  /** The cars on each street, slot by slot. */
  private readonly cars: Float64Array;
  private readonly arrivals = new Map<string, Arrival[]>();

  constructor(conditions: PlannerConditions) {
    this.conditions = conditions;
    this.network = conditions.network;
    const { streets } = conditions.network;
    this.others = Float64Array.from(
      streets,
      ({ edge }) => conditions.otherLoads[edge.id] ?? 0,
    );
    this.cars = new Float64Array(streets.length * SLOTS);
  }

  private load(street: number, at: number): number {
    const slot = Math.floor(at / SLOT_TICKS);
    const cars = slot < SLOTS ? this.cars[street * SLOTS + slot]! : 0;
    return this.others[street]! + Math.max(0, cars);
  }

  /** How full a street is at a time, from 0 to 1. */
  bustle(street: number, at: number): number {
    const { edge } = this.network.streets[street]!;
    return Math.min(1, this.load(street, at) / edge.capacityPerMinute);
  }

  /** Whether people can walk along a street, or ride a bicycle, which needs a lane. */
  isOpen(street: number, needsLane: boolean): boolean {
    const effect = this.conditions.effect(street);
    if (!effect) return true;
    return effect.openShare > 0 && !(needsLane && effect.allLanesClosed);
  }

  /** How long a street takes with this many travelers in cars on it now. */
  ticksWith(street: number, weight: number): number {
    return this.loadedTicks(street, this.others[street]! + weight);
  }

  private loadedTicks(street: number, load: number): number {
    const { edge } = this.network.streets[street]!;
    const utilization = load / edge.capacityPerMinute;
    return edge.freeFlowTicks * (1 + 3 * Math.pow(Math.max(0, utilization), 4));
  }

  /** How long a street takes someone who gets there at a time. Infinite if closed. */
  private streetTicks(street: number, at: number, mover: Mover): number {
    const effect = this.conditions.effect(street);
    if (effect && (effect.openShare <= 0 || effect.allLanesClosed))
      return Infinity;
    const free = this.network.streets[street]!.edge.freeFlowTicks;
    const ticks =
      this.loadedTicks(street, this.load(street, at) + mover.weight) +
      (effect?.delayTicks ?? 0);
    return mover.hasSiren ? free + (ticks - free) * EMERGENCY_DELAY : ticks;
  }

  /** When someone who gets to a junction at a time is through, and what that adds there. */
  private pass(
    turn: PlannerTurn,
    at: number,
    mover: Mover,
  ): Readonly<{ at: number; arrival?: RoutePlan["arrivals"][number] }> {
    const { edge, lanes, isHorizontal, hasJunction } =
      this.network.streets[turn.from]!;
    if (!mover.queues || !hasJunction) return { at };
    const openShare = this.conditions.effect(turn.from)?.openShare ?? 1;
    const lane =
      ((edge.capacityPerMinute / lanes) * openShare) / TICKS_PER_MINUTE;
    const control = this.conditions.control(edge.to);
    const isStop = control === "stop";
    const place = isStop ? edge.to : `turn:${turn.index}`;
    const rate = isStop ? lane * STOP_SHARE : lanes * lane;
    let work = mover.weight / rate;
    let start = at;
    if (!mover.hasSiren) {
      const queue = this.queue(place, turn.from, at);
      start = queue.free;
      // Streets take turns, and none makes up for what the others leave.
      if (isStop) work *= queue.approaches;
    }
    if (isStop)
      return {
        at: start + work,
        arrival: { place, arrival: { from: turn.from, at, work } },
      };
    const now = this.conditions.tick;
    const through =
      throughSignalAt(control, turn.kind, isHorizontal, now + start, work) -
      now;
    // A queue only moves while there is green.
    if (turn.kind !== "right")
      work *=
        control.cycleTicks / greenPhase(control, turn.kind, isHorizontal)[1];
    return {
      at: through,
      arrival: { place, arrival: { from: turn.from, at, work } },
    };
  }

  /**
   * When those who are there before a time are through, and from how many streets people
   * wait then, with someone who comes from one more.
   */
  private queue(place: string, from: number, at: number) {
    let free = 0;
    const waiting = [from];
    for (const arrival of this.arrivals.get(place) ?? []) {
      if (arrival.at > at) break;
      free = Math.max(free, arrival.at) + arrival.work;
      if (free > at && !waiting.includes(arrival.from))
        waiting.push(arrival.from);
    }
    return { free: Math.max(free, at), approaches: waiting.length };
  }

  /** When the streets of a way are passed. They must follow each other. */
  follow(
    start: PlannerStart,
    ways: readonly number[],
    mover: Mover,
  ): RoutePlan {
    const stays: { street: number; enter: number; leave: number }[] = [];
    const arrivals: { place: string; arrival: Arrival }[] = [];
    let ticks = 0;
    let before: number | null = null;
    if ("street" in start) {
      stays.push({ street: start.street, enter: 0, leave: start.ticksLeft });
      ticks = start.ticksLeft;
      before = start.street;
    }
    let dislike = 0;
    for (const street of ways) {
      let enter = ticks;
      if (before !== null) {
        const { turns } = this.network.streets[before]!;
        const turn = turns.find(({ to }) => to === street);
        if (!turn) {
          ticks = Infinity;
          break;
        }
        const passed = this.pass(turn, enter, mover);
        if (passed.arrival) arrivals.push(passed.arrival);
        enter = passed.at;
        dislike += turn.penaltyTicks;
      }
      ticks = enter + this.streetTicks(street, enter, mover);
      if (!Number.isFinite(ticks)) break;
      stays.push({ street, enter, leave: ticks });
      before = street;
    }
    return { stays, arrivals, ticks, cost: ticks + dislike };
  }

  /** Lets others know of a car's plan. */
  add(plan: RoutePlan, weight: number): void {
    this.count(plan, weight);
    for (const { place, arrival } of plan.arrivals) {
      const queue = this.arrivals.get(place) ?? [];
      const after = queue.findIndex(({ at }) => at > arrival.at);
      queue.splice(after < 0 ? queue.length : after, 0, arrival);
      this.arrivals.set(place, queue);
    }
  }

  /** Forgets a plan that was added. */
  remove(plan: RoutePlan, weight: number): void {
    this.count(plan, -weight);
    for (const { place, arrival } of plan.arrivals) {
      const queue = this.arrivals.get(place) ?? [];
      const position = queue.findIndex(
        ({ from, at, work }) =>
          from === arrival.from && at === arrival.at && work === arrival.work,
      );
      if (position >= 0) queue.splice(position, 1);
    }
  }

  /** Adds a weight to the slots of a plan, by how much of each it takes. */
  private count(plan: RoutePlan, weight: number): void {
    for (const { street, enter, leave } of plan.stays) {
      const end = Math.min(leave, SLOTS * SLOT_TICKS);
      let from = enter;
      while (from < end) {
        const slot = Math.floor(from / SLOT_TICKS);
        const until = Math.min(end, (slot + 1) * SLOT_TICKS);
        this.cars[street * SLOTS + slot]! +=
          (weight * (until - from)) / SLOT_TICKS;
        from = until;
      }
    }
  }

  /** The best way to a node, without the street that it starts on. */
  bestWay(start: PlannerStart, end: string, mover: Mover): number[] | null {
    const found = this.search(
      start,
      end,
      FASTEST_CELL_TICKS,
      (turn, street, at) => {
        if (turn && mover.isPrivate && !turn.forCars) return null;
        const enter = turn ? this.pass(turn, at, mover).at : at;
        return {
          at: enter + this.streetTicks(street, enter, mover),
          dislike: turn?.penaltyTicks ?? 0,
        };
      },
    );
    return found && found.ways;
  }

  /** Whether someone loses enough time on their way to look for another one. */
  isHeldUp(plan: RoutePlan): boolean {
    const [first, ...rest] = plan.stays;
    const free = rest.reduce(
      (sum, { street }) =>
        sum + this.network.streets[street]!.edge.freeFlowTicks,
      first?.leave ?? 0,
    );
    return plan.ticks >= free + WORTHWHILE_TICKS;
  }

  /** Another way for someone who follows `ahead`, if it is clearly better. */
  diversion(
    start: PlannerStart,
    ahead: readonly number[],
    mover: Mover,
  ): number[] | null {
    const last = ahead.at(-1);
    if (last === undefined) return null;
    const now = this.follow(start, ahead, mover);
    if (!this.isHeldUp(now)) return null;
    const ways = this.bestWay(
      start,
      this.network.streets[last]!.edge.to,
      mover,
    );
    if (!ways) return null;
    const other = this.follow(start, ways, mover);
    const isBetter =
      other.cost < now.cost * WORTHWHILE_SHARE &&
      other.cost + WORTHWHILE_TICKS < now.cost;
    const isSame =
      ways.length === ahead.length &&
      ways.every((street, index) => street === ahead[index]);
    return isBetter && !isSame ? ways : null;
  }

  /** `diversion` for a vehicle on the first of some edges. Returns the edges after it. */
  divertedEdges(
    edgeIds: readonly string[],
    progressTicks: number,
    mover: Mover,
  ): string[] | null {
    const ways = this.waysOf(edgeIds);
    const [street, ...ahead] = ways ?? [];
    if (street === undefined) return null;
    const free = this.network.streets[street]!.edge.freeFlowTicks;
    const start = { street, ticksLeft: Math.max(0, free - progressTicks) };
    const found = this.diversion(start, ahead, mover);
    return found && this.edgesOf(found);
  }

  /** Null if one of the edges is gone. */
  waysOf(edgeIds: readonly string[]): number[] | null {
    const ways: number[] = [];
    for (const id of edgeIds) {
      const street = this.network.streetByEdge.get(id);
      if (street === undefined) return null;
      ways.push(street);
    }
    return ways;
  }

  edgesOf(ways: readonly number[]): string[] {
    return ways.map((street) => this.network.streets[street]!.edge.id);
  }

  /** As the rest of the game knows a way. */
  routeOf(
    start: string,
    ways: readonly number[],
  ): Pick<RouteResult, "nodeIds" | "edgeIds"> {
    return Object.freeze({
      nodeIds: Object.freeze([
        start,
        ...ways.map((street) => this.network.streets[street]!.edge.to),
      ]),
      edgeIds: Object.freeze(this.edgesOf(ways)),
    });
  }

  /**
   * Finds the way with the least cost. `cellTicks` is the least that a street can cost.
   * Among equal ways, a street is reached from the first one in the order of names.
   */
  search(
    start: PlannerStart,
    end: string,
    cellTicks: number,
    step: TimedStep,
  ): Readonly<{ ways: number[]; cost: number }> | null {
    const { streets, leaving } = this.network;
    // An edge that ends there knows where that is.
    const target = nodePosition(end);
    const estimate = (street: number): number => {
      const [x, y] = nodePosition(streets[street]!.edge.to);
      return (Math.abs(x - target[0]) + Math.abs(y - target[1])) * cellTicks;
    };
    type Known = Readonly<{ cost: number; at: number; from: number | null }>;
    const best = new Map<number, Known>();
    const open = new RouteQueue<{
      street: number;
      cost: number;
      expected: number;
    }>(
      (a, b) =>
        a.expected - b.expected || a.cost - b.cost || a.street - b.street,
    );
    const reach = (street: number, known: Known): void => {
      best.set(street, known);
      open.push({
        street,
        cost: known.cost,
        expected: known.cost + estimate(street),
      });
    };
    if ("node" in start) {
      if (start.node === end) return { ways: [], cost: 0 };
      for (const street of leaving.get(start.node) ?? []) {
        const next = step(null, street, 0);
        if (next && Number.isFinite(next.at))
          reach(street, {
            cost: next.at + next.dislike,
            at: next.at,
            from: null,
          });
      }
    } else {
      const { street, ticksLeft } = start;
      reach(street, { cost: ticksLeft, at: ticksLeft, from: null });
    }
    for (let entry = open.pop(); entry; entry = open.pop()) {
      const { street } = entry;
      const { cost, at } = best.get(street)!;
      if (entry.cost > cost + TIE) continue;
      if (streets[street]!.edge.to === end) {
        const ways: number[] = [];
        let way: number | null = street;
        while (way !== null) {
          ways.push(way);
          way = best.get(way)!.from;
        }
        ways.reverse();
        if ("street" in start) ways.shift();
        return { ways, cost };
      }
      for (const turn of streets[street]!.turns) {
        const next = step(turn, turn.to, at);
        if (!next) continue;
        const total = cost + (next.at - at) + next.dislike;
        if (!Number.isFinite(total)) continue;
        const known = best.get(turn.to);
        const isBetter =
          !known ||
          total < known.cost - TIE ||
          (Math.abs(total - known.cost) <= TIE &&
            known.from !== null &&
            street < known.from);
        if (isBetter)
          reach(turn.to, { cost: total, at: next.at, from: street });
      }
    }
    return null;
  }
}

/** Nodes are named after their cell. */
function nodePosition(nodeId: string): readonly [x: number, y: number] {
  const [x, y] = nodeId.slice(2).split(",");
  return [Number(x), Number(y)];
}
