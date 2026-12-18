import type { TerrainGrid } from '../../world/terrain/TerrainGrid.ts';
import type { RoadSystem } from '../../world/roads/RoadSystem.ts';
import type { TreasurySystem } from '../treasury/TreasurySystem.ts';
import {
  LOW_GRADIENT_STOP_APPROACH,
  TRANSIT_LIMITS,
  TRANSIT_MODE_DEFINITIONS,
  TRANSIT_STOP_DEFINITIONS,
  type TransitMode,
  type TransitStopType,
} from '../../data/transit.ts';

export type TransitStop = Readonly<{
  id: string;
  type: TransitStopType;
  x: number;
  y: number;
}>;

type ApproachCell = Pick<TransitStop, 'x' | 'y'>;
type ApproachGradeReader = (stop: ApproachCell, road: ApproachCell) => number;

export type TransitLine = Readonly<{
  id: string;
  name: string;
  mode: TransitMode;
  stopIds: readonly string[];
  headwayTicks: number;
  fare: number;
  enabled: boolean;
}>;

export type TransitNetworkSnapshot = Readonly<{
  revision: number;
  nextStopId: number;
  nextLineId: number;
  stops: readonly TransitStop[];
  lines: readonly TransitLine[];
}>;

export type TransitStopPlacementResult = Readonly<{ ok: boolean; cost: number; id?: string; reason?: string }>;
export type TransitTopologyResult = Readonly<{ ok: boolean; reason?: string }>;

/** Synchronous notification of an actual enabled-flag transition on a line. */
export type TransitLineEnabledListener = (lineId: string, enabled: boolean) => void;

/**
 * What a stop deletion hands to stop-removal listeners, after every line
 * has been updated: the removed stop, and per affected line its index
 * before deletion, its stop list before deletion, and its remaining
 * stops. `stopIdsAfter` is the line's post-deletion stop list (also
 * readable from the network itself).
 */
export type TransitStopRemoval = Readonly<{
  stopId: string;
  stop: TransitStop;
  affectedLines: readonly Readonly<{ lineId: string; removedIndex: number; stopIdsBefore: readonly string[]; stopIdsAfter: readonly string[] }>[];
}>;

/** Synchronous notification that a stop was deleted outright. */
export type TransitStopRemovedListener = (removal: TransitStopRemoval) => void;

/**
 * One line's stop-list rewrite (setLineStops): stops before and after.
 * This is also the player's remove-stop-from-line and set-route path, so
 * it settles through the same stop-list settle as outright deletion.
 */
export type TransitLineStopsChange = Readonly<{
  lineId: string;
  stopIdsBefore: readonly string[];
  stopIdsAfter: readonly string[];
}>;

/** Synchronous notification that a line's stop list was rewritten. */
export type TransitLineStopsChangeListener = (change: TransitLineStopsChange) => void;

const CARDINAL = [[0, -1], [1, 0], [0, 1], [-1, 0]] as const;
const clamp = (value: number, min: number, max: number): number => Math.max(min, Math.min(max, Number.isFinite(value) ? value : min));

export class TransitNetworkSystem {
  private readonly terrain: TerrainGrid;
  private readonly roads: RoadSystem;
  private readonly externallyOccupied: (x: number, y: number) => boolean;
  private readonly stops = new Map<string, TransitStop>();
  private readonly lines = new Map<string, TransitLine>();
  private nextStopId = 1;
  private nextLineId = 1;
  private readonly enabledListeners = new Set<TransitLineEnabledListener>();
  private readonly stopRemovedListeners = new Set<TransitStopRemovedListener>();
  private readonly lineStopsChangeListeners = new Set<TransitLineStopsChangeListener>();
  revision = 0;
  private approachGradeReader: ApproachGradeReader | undefined;
  private approachGradeGeneration = 0;

  get approachGradeRevision(): number { return this.approachGradeGeneration; }

  /** The live core supplies the physical terrain reader; frozen callers retain their prior access model. */
  setApproachGradeReader(readGrade: ApproachGradeReader): void {
    this.approachGradeReader = readGrade;
    this.approachGradeGeneration++;
  }

  hasLowGradientApproach(stop: ApproachCell, road: ApproachCell): boolean {
    const grade = this.approachGradeReader?.(stop, road);
    return grade === undefined || (Number.isFinite(grade) && grade >= 0 && grade <= LOW_GRADIENT_STOP_APPROACH + 1e-9);
  }

  /**
   * Registers a listener fired synchronously, in registration order, whenever
   * a line's enabled flag actually changes (setEnabled, or removeStop dropping
   * a line below two stops). Restore never fires: loading a save must not
   * re-anchor dispatch schedules. Returns an unsubscribe function.
   */
  onEnabledChange(listener: TransitLineEnabledListener): () => void {
    this.enabledListeners.add(listener);
    return () => { this.enabledListeners.delete(listener); };
  }

  private notifyEnabledChange(lineId: string, enabled: boolean): void {
    for (const listener of this.enabledListeners) listener(lineId, enabled);
  }

  /**
   * Registers a listener fired synchronously, in registration order, after
   * a stop is deleted and every line updated (enabled-change listeners for
   * lines dropping below two stops fire first, during the update). The
   * core's listener settles passenger queues, vehicles and fleet schedules
   * in the same call, so a save taken between ticks never references the
   * removed stop. Restore never fires: loading a save must not re-settle.
   * A throwing listener propagates out of removeStop with the deletion
   * already applied — wrapping the call in the transaction checkpoint and
   * restoring it is the caller's rollback path. Returns an unsubscribe
   * function.
   */
  onStopRemoved(listener: TransitStopRemovedListener): () => void {
    this.stopRemovedListeners.add(listener);
    return () => { this.stopRemovedListeners.delete(listener); };
  }

  private notifyStopRemoved(removal: TransitStopRemoval): void {
    for (const listener of this.stopRemovedListeners) listener(removal);
  }

  /**
   * Registers a listener fired synchronously, in registration order, after
   * setLineStops actually rewrites a line's stop list (shrinking,
   * growing, or reordering). This is the player's remove-stop-from-line,
   * set-route, and append-stop path. The core's listener runs the same
   * stop-list settle as outright deletion in the same call, so queues,
   * vehicles and fleet schedules never keep referencing the pre-change
   * list. Restore never fires. A throwing listener propagates out of
   * setLineStops with the rewrite already applied — the transaction
   * checkpoint is the caller's rollback path. Returns an unsubscribe
   * function.
   */
  onLineStopsChange(listener: TransitLineStopsChangeListener): () => void {
    this.lineStopsChangeListeners.add(listener);
    return () => { this.lineStopsChangeListeners.delete(listener); };
  }

  private notifyLineStopsChange(change: TransitLineStopsChange): void {
    for (const listener of this.lineStopsChangeListeners) listener(change);
  }

  constructor(terrain: TerrainGrid, roads: RoadSystem, externallyOccupied: (x: number, y: number) => boolean = () => false) {
    this.terrain = terrain;
    this.roads = roads;
    this.externallyOccupied = externallyOccupied;
  }

  placeStop(type: TransitStopType, x: number, y: number, treasury: TreasurySystem): TransitStopPlacementResult {
    const definition = TRANSIT_STOP_DEFINITIONS[type];
    const cost = definition.constructionCost;
    if (this.nextStopId >= Number.MAX_SAFE_INTEGER) return { ok: false, cost, reason: 'transit stop ID space exhausted' };
    if (!this.terrain.isBuildable(x, y)) return { ok: false, cost, reason: 'unbuildable terrain' };
    if (this.roads.has(x, y)) return { ok: false, cost, reason: 'road occupies cell' };
    if (this.externallyOccupied(x, y) || this.getStopAt(x, y)) return { ok: false, cost, reason: 'cell occupied' };
    if (!CARDINAL.some(([dx, dy]) => this.roads.has(x + dx, y + dy))) return { ok: false, cost, reason: 'road access required' };
    if (!treasury.tryDebit(cost, `Build ${definition.label}`)) return { ok: false, cost, reason: 'insufficient funds' };
    const id = `transit-stop:${this.nextStopId++}`;
    this.stops.set(id, Object.freeze({ id, type, x, y }));
    this.revision++;
    return { ok: true, cost, id };
  }

  removeStop(id: string): boolean {
    const stop = this.stops.get(id);
    if (!stop) return false;
    this.stops.delete(id);
    const affectedLines: { lineId: string; removedIndex: number; stopIdsBefore: readonly string[]; stopIdsAfter: readonly string[] }[] = [];
    for (const [lineId, line] of this.lines.entries()) {
      const removedIndex = line.stopIds.indexOf(id);
      if (removedIndex < 0) continue;
      const stopIdsBefore = [...line.stopIds];
      const stopIds = line.stopIds.filter((stopId) => stopId !== id);
      const enabled = line.enabled && stopIds.length >= 2;
      this.lines.set(lineId, Object.freeze({ ...line, stopIds: Object.freeze(stopIds), enabled }));
      affectedLines.push(Object.freeze({ lineId, removedIndex, stopIdsBefore: Object.freeze(stopIdsBefore), stopIdsAfter: Object.freeze([...stopIds]) }));
      if (enabled !== line.enabled) this.notifyEnabledChange(lineId, enabled);
    }
    this.revision++;
    this.notifyStopRemoved(Object.freeze({ stopId: id, stop, affectedLines: Object.freeze(affectedLines) }));
    return true;
  }

  createLine(mode: TransitMode, name = ''): string {
    if (this.nextLineId >= Number.MAX_SAFE_INTEGER) throw new Error('transit line ID space exhausted');
    const definition = TRANSIT_MODE_DEFINITIONS[mode];
    const id = `transit-line:${this.nextLineId++}`;
    const safeName = name.trim() || `${definition.label} ${id.split(':')[1]}`;
    this.lines.set(id, Object.freeze({
      id,
      name: safeName,
      mode,
      stopIds: Object.freeze([]),
      headwayTicks: definition.defaultHeadwayTicks,
      fare: definition.defaultFare,
      enabled: false,
    }));
    this.revision++;
    return id;
  }

  setLineStops(lineId: string, stopIds: readonly string[]): TransitTopologyResult {
    const line = this.lines.get(lineId);
    if (!line) return { ok: false, reason: 'unknown line' };
    if (stopIds.length < 2) return { ok: false, reason: 'line requires at least two stops' };
    if (new Set(stopIds).size !== stopIds.length) return { ok: false, reason: 'duplicate stop in line' };
    const requiredType = TRANSIT_MODE_DEFINITIONS[line.mode].stopType;
    for (const stopId of stopIds) {
      const stop = this.stops.get(stopId);
      if (!stop) return { ok: false, reason: `unknown stop: ${stopId}` };
      if (stop.type !== requiredType) return { ok: false, reason: `incompatible stop type for ${line.mode}` };
    }
    const normalized = [...stopIds];
    const unchanged = line.stopIds.length === normalized.length && line.stopIds.every((id, index) => id === normalized[index]);
    if (unchanged) return { ok: true };
    const stopIdsBefore = [...line.stopIds];
    this.lines.set(lineId, Object.freeze({ ...line, stopIds: Object.freeze(normalized) }));
    this.revision++;
    this.notifyLineStopsChange(Object.freeze({ lineId, stopIdsBefore: Object.freeze(stopIdsBefore), stopIdsAfter: Object.freeze([...normalized]) }));
    return { ok: true };
  }

  setHeadway(lineId: string, ticks: number): number {
    const line = this.requireLine(lineId);
    const value = Math.round(clamp(ticks, TRANSIT_LIMITS.minHeadwayTicks, TRANSIT_LIMITS.maxHeadwayTicks));
    if (line.headwayTicks !== value) {
      this.lines.set(lineId, Object.freeze({ ...line, headwayTicks: value }));
      this.revision++;
    }
    return value;
  }

  setFare(lineId: string, fare: number): number {
    const line = this.requireLine(lineId);
    const value = Math.round(clamp(fare, TRANSIT_LIMITS.minFare, TRANSIT_LIMITS.maxFare) * 100) / 100;
    if (line.fare !== value) {
      this.lines.set(lineId, Object.freeze({ ...line, fare: value }));
      this.revision++;
    }
    return value;
  }

  setEnabled(lineId: string, enabled: boolean): boolean {
    const line = this.requireLine(lineId);
    const value = Boolean(enabled) && line.stopIds.length >= 2;
    if (line.enabled !== value) {
      this.lines.set(lineId, Object.freeze({ ...line, enabled: value }));
      this.revision++;
      this.notifyEnabledChange(lineId, value);
    }
    return value;
  }

  getStop(id: string): TransitStop | undefined {
    const stop = this.stops.get(id);
    return stop ? { ...stop } : undefined;
  }

  getStopAt(x: number, y: number): TransitStop | undefined {
    for (const stop of this.stops.values()) if (stop.x === x && stop.y === y) return { ...stop };
    return undefined;
  }

  listStops(): TransitStop[] {
    return [...this.stops.values()].map((stop) => ({ ...stop })).sort((a, b) => a.id.localeCompare(b.id));
  }

  getLine(id: string): TransitLine | undefined {
    const line = this.lines.get(id);
    return line ? { ...line, stopIds: [...line.stopIds] } : undefined;
  }

  listLines(): TransitLine[] {
    return [...this.lines.values()].map((line) => ({ ...line, stopIds: [...line.stopIds] })).sort((a, b) => a.id.localeCompare(b.id));
  }

  snapshot(): TransitNetworkSnapshot {
    return Object.freeze({
      revision: this.revision,
      nextStopId: this.nextStopId,
      nextLineId: this.nextLineId,
      stops: Object.freeze(this.listStops().map((stop) => Object.freeze({ ...stop }))),
      lines: Object.freeze(this.listLines().map((line) => Object.freeze({ ...line, stopIds: Object.freeze([...line.stopIds]) }))),
    });
  }

  restore(snapshot: TransitNetworkSnapshot): void {
    if (!Number.isSafeInteger(snapshot.nextStopId) || snapshot.nextStopId < 1)
      throw new Error('invalid transit stop ID counter');
    if (!Number.isSafeInteger(snapshot.nextLineId) || snapshot.nextLineId < 1)
      throw new Error('invalid transit line ID counter');
    const stopIds = new Set<string>();
    for (const stop of snapshot.stops) {
      if (stopIds.has(stop.id)) throw new Error('duplicate transit stop ID');
      stopIds.add(stop.id);
      const match = /^transit-stop:([1-9]\d*)$/.exec(stop.id);
      if (match && (!Number.isSafeInteger(Number(match[1])) || Number(match[1]) >= snapshot.nextStopId))
        throw new Error('invalid transit stop ID counter');
    }
    const lineIds = new Set<string>();
    for (const line of snapshot.lines) {
      if (lineIds.has(line.id)) throw new Error('duplicate transit line ID');
      lineIds.add(line.id);
      const match = /^transit-line:([1-9]\d*)$/.exec(line.id);
      if (match && (!Number.isSafeInteger(Number(match[1])) || Number(match[1]) >= snapshot.nextLineId))
        throw new Error('invalid transit line ID counter');
    }
    this.stops.clear();
    this.lines.clear();
    for (const stop of snapshot.stops.slice().sort((a, b) => a.id.localeCompare(b.id))) {
      if (!this.terrain.isBuildable(stop.x, stop.y) || this.roads.has(stop.x, stop.y)) throw new Error('invalid restored transit stop');
      if (!CARDINAL.some(([dx, dy]) => this.roads.has(stop.x + dx, stop.y + dy))) throw new Error('restored transit stop lacks road access');
      if (this.getStopAt(stop.x, stop.y)) throw new Error('duplicate restored transit stop cell');
      this.stops.set(stop.id, Object.freeze({ ...stop }));
    }
    for (const line of snapshot.lines.slice().sort((a, b) => a.id.localeCompare(b.id))) {
      const requiredType = TRANSIT_MODE_DEFINITIONS[line.mode]?.stopType;
      if (!requiredType) throw new Error('invalid restored transit mode');
      if (new Set(line.stopIds).size !== line.stopIds.length) throw new Error('duplicate restored line stop');
      for (const stopId of line.stopIds) {
        const stop = this.stops.get(stopId);
        if (!stop || stop.type !== requiredType) throw new Error('invalid restored line stop reference');
      }
      this.lines.set(line.id, Object.freeze({
        ...line,
        stopIds: Object.freeze([...line.stopIds]),
        headwayTicks: Math.round(clamp(line.headwayTicks, TRANSIT_LIMITS.minHeadwayTicks, TRANSIT_LIMITS.maxHeadwayTicks)),
        fare: Math.round(clamp(line.fare, TRANSIT_LIMITS.minFare, TRANSIT_LIMITS.maxFare) * 100) / 100,
        enabled: Boolean(line.enabled) && line.stopIds.length >= 2,
      }));
    }
    this.nextStopId = snapshot.nextStopId;
    this.nextLineId = snapshot.nextLineId;
    this.revision = Math.max(0, Math.floor(snapshot.revision));
  }

  private requireLine(id: string): TransitLine {
    const line = this.lines.get(id);
    if (!line) throw new Error(`unknown transit line: ${id}`);
    return line;
  }
}
