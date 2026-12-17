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

class RouteQueue {
  private readonly entries: QueueEntry[] = [];
  push(entry: QueueEntry): void {
    let cursor = this.entries.length;
    this.entries.push(entry);
    while (cursor > 0) {
      const parent = (cursor - 1) >> 1;
      if (compareEntry(this.entries[parent]!, entry) <= 0) break;
      this.entries[cursor] = this.entries[parent]!;
      cursor = parent;
    }
    this.entries[cursor] = entry;
  }
  pop(): QueueEntry | undefined {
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
        compareEntry(this.entries[right]!, this.entries[left]!) < 0
          ? right
          : left;
      if (compareEntry(this.entries[child]!, tail) >= 0) break;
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
    const open = new RouteQueue();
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
