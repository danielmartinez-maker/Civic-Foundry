export type TransitTransferLeg = Readonly<{ lineId: string; directionKey: string; boardingStopId: string; alightingStopId: string }>;
export type TransitPassengerCohort = Readonly<{ id: string; personTripId: string; travelerWeight: number; lineId: string; directionKey: string; boardingStopId: string; alightingStopId: string; destinationRoadNodeId: string; enqueuedTick: number; transferLegs: readonly TransitTransferLeg[]; /** Fare charged for the leg currently being ridden, set at boarding and cleared on enqueue; absent on cohorts boarded before this field existed, which keep today's no-refund behaviour when their run fails. */ paidFare?: number }>;
export type PassengerQueueEntry = Readonly<{ stopId: string; lineId: string; directionKey: string; cohorts: readonly TransitPassengerCohort[] }>;
export type PassengerQueueSnapshot = Readonly<{ nextSplitId: number; queues: readonly PassengerQueueEntry[] }>;
export type PassengerBoardingResult = Readonly<{ boarded: readonly TransitPassengerCohort[]; boardedWeight: number; leftBehindWeight: number }>;
const queueKey = (stopId: string, lineId: string, directionKey: string): string => `${stopId}|${lineId}|${directionKey}`;
const cloneCohort = (cohort: TransitPassengerCohort): TransitPassengerCohort => ({ ...cohort, transferLegs: cohort.transferLegs.map((leg) => ({ ...leg })) });
/** A waiting cohort has not paid for its next leg yet, so any fare from a previous leg is dropped on enqueue. */
const unpaidCohort = (cohort: TransitPassengerCohort): TransitPassengerCohort => { const stored = cloneCohort(cohort) as { -readonly [K in keyof TransitPassengerCohort]: TransitPassengerCohort[K] }; delete stored.paidFare; return stored; };
/**
 * Locale-free deterministic order for transit ids: code-unit prefix compare,
 * then the trailing integer suffix numerically, then the plain string as a
 * tie-break. For genuine ids (`transit-unit:<n>`, `transit-depot:<n>`,
 * `transit-passenger:trip:<n>`, `passenger-split:<n>`) this is creation
 * order, without constructing a collator per comparison or depending on the
 * runtime default locale. Ids without trailing digits fall back to plain
 * code-unit order.
 */
export const compareTransitIds = (a: string, b: string): number => {
  if (a === b) return 0;
  let startA = a.length;
  while (startA > 0) { const code = a.charCodeAt(startA - 1); if (code < 48 || code > 57) break; startA--; }
  let startB = b.length;
  while (startB > 0) { const code = b.charCodeAt(startB - 1); if (code < 48 || code > 57) break; startB--; }
  const hasDigitsA = startA < a.length;
  const hasDigitsB = startB < b.length;
  if (hasDigitsA || hasDigitsB) {
    const shared = Math.min(startA, startB);
    for (let i = 0; i < shared; i++) { const diff = a.charCodeAt(i) - b.charCodeAt(i); if (diff !== 0) return diff; }
    if (startA !== startB) return startA - startB;
    if (!hasDigitsA || !hasDigitsB) return hasDigitsA ? 1 : -1;
    let digitsA = startA;
    while (digitsA < a.length && a.charCodeAt(digitsA) === 48) digitsA++;
    let digitsB = startB;
    while (digitsB < b.length && b.charCodeAt(digitsB) === 48) digitsB++;
    const lengthDiff = a.length - digitsA - (b.length - digitsB);
    if (lengthDiff !== 0) return lengthDiff;
    for (let i = 0; i < a.length - digitsA; i++) { const diff = a.charCodeAt(digitsA + i) - b.charCodeAt(digitsB + i); if (diff !== 0) return diff; }
  }
  return a < b ? -1 : 1;
};

/**
 * What a stop deletion (TransitNetworkSystem.removeStop) hands to the
 * synchronous stop-removal settle: the removed stop itself plus, per line
 * that served it, where it sat before deletion and the stops that remain.
 * Structural on purpose so the queue and vehicle systems can consume the
 * network's payload without importing each other's types.
 */
export type TransitStopRemovalContext = Readonly<{
  stopId: string;
  stop: Readonly<{ id: string; x: number; y: number }>;
  affectedLines: readonly Readonly<{ lineId: string; removedIndex: number; stopIdsAfter: readonly string[] }>[];
}>;
export type TransitLineStopView = Readonly<{ stopIds: readonly string[] }>;
export type TransitStopCoordView = Readonly<{ x: number; y: number }>;

const affectedLineOf = (context: TransitStopRemovalContext, lineId: string) => context.affectedLines.find((line) => line.lineId === lineId);

/**
 * Nearest remaining stop on a line to the removed stop, measured in stops
 * along the line (index distance from the removed stop's old position).
 * Ties prefer the side the traveler is heading to (forward: the following
 * stop, reverse: the preceding one); without a direction the following stop
 * wins. For a line that never served the removed stop, nearest is Manhattan
 * distance from the removed stop's cell, ties to the earlier stop on the
 * line. Returns null when the line has no remaining stop.
 */
export function nearestRemainingStop(
  context: TransitStopRemovalContext,
  lineId: string,
  line: TransitLineStopView | undefined,
  getStop: (id: string) => TransitStopCoordView | undefined,
  directionKey?: string,
): string | null {
  const affected = affectedLineOf(context, lineId);
  if (affected) {
    const after = affected.stopIdsAfter;
    if (after.length === 0) return null;
    let best: string | null = null;
    let bestDistance = Number.POSITIVE_INFINITY;
    let bestIsAfter = false;
    for (let afterIndex = 0; afterIndex < after.length; afterIndex++) {
      const oldIndex = afterIndex < affected.removedIndex ? afterIndex : afterIndex + 1;
      const distance = Math.abs(oldIndex - affected.removedIndex);
      const isAfter = oldIndex > affected.removedIndex;
      const preferAfter = directionKey !== 'reverse';
      const winsTie = isAfter === preferAfter;
      if (distance < bestDistance || (distance === bestDistance && winsTie && !bestIsAfter)) {
        best = after[afterIndex]!;
        bestDistance = distance;
        bestIsAfter = isAfter;
      }
    }
    return best;
  }
  if (!line || line.stopIds.length === 0) return null;
  let best: string | null = null;
  let bestDistance = Number.POSITIVE_INFINITY;
  for (const stopId of line.stopIds) {
    const stop = getStop(stopId);
    if (!stop) continue;
    const distance = Math.abs(stop.x - context.stop.x) + Math.abs(stop.y - context.stop.y);
    if (distance < bestDistance) { best = stopId; bestDistance = distance; }
  }
  return best;
}

/**
 * The next remaining stop in the direction of travel from the removed
 * stop's old position: the stop that followed it (forward) or preceded it
 * (reverse), falling back to the far remaining terminus when the removed
 * stop was the terminus in that direction. For a line that never served the
 * removed stop this is the nearest remaining stop. Null when no stop remains.
 */
export function nextStopInDirection(
  context: TransitStopRemovalContext,
  lineId: string,
  line: TransitLineStopView | undefined,
  getStop: (id: string) => TransitStopCoordView | undefined,
  directionKey: string,
): string | null {
  const affected = affectedLineOf(context, lineId);
  if (affected) {
    const after = affected.stopIdsAfter;
    if (after.length === 0) return null;
    if (directionKey === 'reverse') return after[affected.removedIndex - 1] ?? after[0]!;
    return after[affected.removedIndex] ?? after[after.length - 1]!;
  }
  return nearestRemainingStop(context, lineId, line, getStop, directionKey);
}

/**
 * Re-targets the transfer legs that reference the removed stop onto the
 * nearest remaining stop of each leg's own line. The first leg's boarding
 * stop prefers `preferredFirstBoardingStopId` (the cohort's re-targeted
 * alighting stop) when that stop serves the leg's line, so a transfer stays
 * at one stop. A leg whose line is missing, has fewer than two stops left,
 * or would degenerate to boarding == alighting truncates the leg list
 * there: the cohort then completes at its current leg's alighting stop
 * instead of transferring.
 */
export function retargetTransferLegs(
  context: TransitStopRemovalContext,
  network: { getLine: (id: string) => TransitLineStopView | undefined; getStop: (id: string) => TransitStopCoordView | undefined },
  legs: readonly TransitTransferLeg[],
  preferredFirstBoardingStopId?: string,
): TransitTransferLeg[] {
  const kept: TransitTransferLeg[] = [];
  for (let index = 0; index < legs.length; index++) {
    const leg = legs[index]!;
    if (leg.boardingStopId !== context.stopId && leg.alightingStopId !== context.stopId) { kept.push({ ...leg }); continue; }
    const legLine = network.getLine(leg.lineId);
    if (!legLine || legLine.stopIds.length < 2) break;
    let boardingStopId: string | null = leg.boardingStopId;
    if (boardingStopId === context.stopId) {
      const preferred = index === 0 ? preferredFirstBoardingStopId : undefined;
      boardingStopId = preferred !== undefined && legLine.stopIds.includes(preferred)
        ? preferred
        : nearestRemainingStop(context, leg.lineId, legLine, (id) => network.getStop(id), leg.directionKey);
    }
    let alightingStopId: string | null = leg.alightingStopId;
    if (alightingStopId === context.stopId) alightingStopId = nearestRemainingStop(context, leg.lineId, legLine, (id) => network.getStop(id), leg.directionKey);
    if (!boardingStopId || !alightingStopId || boardingStopId === alightingStopId) break;
    kept.push({ ...leg, boardingStopId, alightingStopId });
  }
  return kept;
}

export class PassengerQueueSystem {
  private readonly queues = new Map<string, { stopId: string; lineId: string; directionKey: string; cohorts: TransitPassengerCohort[] }>();
  private nextSplitId = 1;
  enqueue(stopId: string, lineId: string, directionKey: string, cohort: TransitPassengerCohort): boolean {
    if (!Number.isFinite(cohort.travelerWeight) || cohort.travelerWeight <= 0) return false;
    if (cohort.lineId !== lineId || cohort.directionKey !== directionKey || cohort.boardingStopId !== stopId) return false;
    const key = queueKey(stopId, lineId, directionKey); const queue = this.queues.get(key) ?? { stopId, lineId, directionKey, cohorts: [] };
    queue.cohorts.push(unpaidCohort(cohort)); queue.cohorts.sort((a, b) => a.enqueuedTick - b.enqueuedTick || compareTransitIds(a.id, b.id)); this.queues.set(key, queue); return true;
  }
  board(stopId: string, lineId: string, directionKey: string, capacity: number): PassengerBoardingResult {
    const key = queueKey(stopId, lineId, directionKey); const queue = this.queues.get(key); let remaining = Math.max(0, Number.isFinite(capacity) ? capacity : 0); const boarded: TransitPassengerCohort[] = [];
    if (queue) {
      while (queue.cohorts.length > 0 && remaining > 1e-9) {
        const first = queue.cohorts[0]; if (!first) break;
        if (first.travelerWeight <= remaining + 1e-9) { boarded.push(cloneCohort(first)); remaining -= first.travelerWeight; queue.cohorts.shift(); }
        else { const weight = remaining; boarded.push({ ...cloneCohort(first), id: `passenger-split:${this.nextSplitId++}`, travelerWeight: weight }); queue.cohorts[0] = { ...cloneCohort(first), travelerWeight: first.travelerWeight - weight }; remaining = 0; }
      }
      if (queue.cohorts.length === 0) this.queues.delete(key);
    }
    const boardedWeight = boarded.reduce((sum, cohort) => sum + cohort.travelerWeight, 0);
    return Object.freeze({ boarded: Object.freeze(boarded), boardedWeight, leftBehindWeight: this.waitingWeight(stopId, lineId, directionKey) });
  }
  alight(onboard: readonly TransitPassengerCohort[], stopId: string): { alighted: TransitPassengerCohort[]; continuing: TransitPassengerCohort[] } {
    const alighted: TransitPassengerCohort[] = []; const continuing: TransitPassengerCohort[] = [];
    for (const cohort of onboard) (cohort.alightingStopId === stopId ? alighted : continuing).push(cloneCohort(cohort)); return { alighted, continuing };
  }
  enqueueNextTransfer(cohort: TransitPassengerCohort, tick: number): boolean {
    const [next, ...rest] = cohort.transferLegs; if (!next) return false;
    return this.enqueue(next.boardingStopId, next.lineId, next.directionKey, { ...cloneCohort(cohort), lineId: next.lineId, directionKey: next.directionKey, boardingStopId: next.boardingStopId, alightingStopId: next.alightingStopId, enqueuedTick: tick, transferLegs: rest });
  }
  peek(stopId: string, lineId: string, directionKey: string): TransitPassengerCohort[] { return (this.queues.get(queueKey(stopId, lineId, directionKey))?.cohorts ?? []).map(cloneCohort); }
  waitingWeight(stopId: string, lineId: string, directionKey: string): number { return (this.queues.get(queueKey(stopId, lineId, directionKey))?.cohorts ?? []).reduce((sum, cohort) => sum + cohort.travelerWeight, 0); }
  totalWaitingWeight(): number { let total = 0; for (const queue of this.queues.values()) total += queue.cohorts.reduce((sum, cohort) => sum + cohort.travelerWeight, 0); return total; }
  /**
   * Stop-removal settle for waiting cohorts, run synchronously in the
   * deletion call: every cohort queued at the removed stop is dropped
   * (stranded — it has not boarded its leg yet, so no fare was charged and
   * no refund is due; the caller accounts its weight as stranded). Cohorts
   * queued elsewhere pass through `transform`, which re-targets legs that
   * reference the removed stop or returns null to strand the cohort. The
   * transform must keep each cohort in its own queue (same line, direction
   * and boarding stop); violating that throws before anything commits.
   * Returns the stranded cohorts in deterministic (enqueuedTick, id) order.
   */
  settleAfterStopRemoval(stopId: string, transform: (cohort: TransitPassengerCohort) => TransitPassengerCohort | null): { stranded: readonly TransitPassengerCohort[] } {
    const candidates = new Map<string, { stopId: string; lineId: string; directionKey: string; cohorts: TransitPassengerCohort[] }>();
    const stranded: TransitPassengerCohort[] = [];
    for (const [key, queue] of [...this.queues.entries()].sort((a, b) => compareTransitIds(a[0], b[0]))) {
      if (queue.stopId === stopId) { stranded.push(...queue.cohorts.map(cloneCohort)); continue; }
      const cohorts: TransitPassengerCohort[] = [];
      for (const cohort of queue.cohorts) {
        const transformed = transform(cloneCohort(cohort));
        if (transformed === null) { stranded.push(cloneCohort(cohort)); continue; }
        if (transformed.lineId !== queue.lineId || transformed.directionKey !== queue.directionKey || transformed.boardingStopId !== queue.stopId) throw new Error(`stop-removal settle moved cohort ${transformed.id} out of its queue`);
        cohorts.push(unpaidCohort(transformed));
      }
      if (cohorts.length > 0) candidates.set(key, { stopId: queue.stopId, lineId: queue.lineId, directionKey: queue.directionKey, cohorts });
    }
    this.queues.clear();
    for (const [key, queue] of candidates) this.queues.set(key, queue);
    stranded.sort((a, b) => a.enqueuedTick - b.enqueuedTick || compareTransitIds(a.id, b.id));
    return { stranded };
  }
  invalidateStop(stopId: string): TransitPassengerCohort[] { return this.removeMatching((queue) => queue.stopId === stopId || queue.cohorts.some((cohort) => cohort.alightingStopId === stopId || cohort.transferLegs.some((leg) => leg.boardingStopId === stopId || leg.alightingStopId === stopId))); }
  invalidateLine(lineId: string): TransitPassengerCohort[] { return this.removeMatching((queue) => queue.lineId === lineId || queue.cohorts.some((cohort) => cohort.transferLegs.some((leg) => leg.lineId === lineId))); }
  snapshot(): PassengerQueueSnapshot { return Object.freeze({ nextSplitId: this.nextSplitId, queues: Object.freeze([...this.queues.values()].sort((a, b) => compareTransitIds(queueKey(a.stopId, a.lineId, a.directionKey), queueKey(b.stopId, b.lineId, b.directionKey))).map((queue) => Object.freeze({ stopId: queue.stopId, lineId: queue.lineId, directionKey: queue.directionKey, cohorts: Object.freeze(queue.cohorts.map(cloneCohort)) }))) }); }
  restore(snapshot: PassengerQueueSnapshot): void {
    // Validate-then-commit: build the candidate queues first so a forged
    // snapshot throws with the live queues untouched.
    if (!snapshot || typeof snapshot !== 'object' || !Array.isArray(snapshot.queues)) throw new Error('invalid passenger queue state');
    if (!Number.isInteger(snapshot.nextSplitId) || snapshot.nextSplitId < 1) throw new Error('invalid passenger queue split id counter');
    const nonEmpty = (value: unknown): value is string => typeof value === 'string' && value.length > 0;
    const queues = new Map<string, { stopId: string; lineId: string; directionKey: string; cohorts: TransitPassengerCohort[] }>();
    const cohortIds = new Set<string>();
    let maxSplitSuffix = 0;
    for (const queue of snapshot.queues) {
      if (!queue || typeof queue !== 'object' || !nonEmpty(queue.stopId) || !nonEmpty(queue.lineId) || !nonEmpty(queue.directionKey) || !Array.isArray(queue.cohorts)) throw new Error('invalid passenger queue');
      const key = queueKey(queue.stopId, queue.lineId, queue.directionKey);
      if (queues.has(key)) throw new Error(`duplicate passenger queue: ${key}`);
      const cohorts: TransitPassengerCohort[] = [];
      for (const cohort of queue.cohorts) {
        if (!cohort || typeof cohort !== 'object' || !nonEmpty(cohort.id) || !nonEmpty(cohort.personTripId) || !nonEmpty(cohort.alightingStopId) || !nonEmpty(cohort.destinationRoadNodeId)
          || !Number.isFinite(cohort.travelerWeight) || cohort.travelerWeight <= 0
          || !Number.isInteger(cohort.enqueuedTick) || cohort.enqueuedTick < 0
          || (cohort.paidFare !== undefined && (!Number.isFinite(cohort.paidFare) || cohort.paidFare < 0))
          || !Array.isArray(cohort.transferLegs)
          || cohort.transferLegs.some((leg: TransitTransferLeg) => !leg || typeof leg !== 'object' || !nonEmpty(leg.lineId) || !nonEmpty(leg.directionKey) || !nonEmpty(leg.boardingStopId) || !nonEmpty(leg.alightingStopId))) throw new Error('invalid passenger queue cohort');
        if (cohort.lineId !== queue.lineId || cohort.directionKey !== queue.directionKey || cohort.boardingStopId !== queue.stopId) throw new Error(`passenger cohort ${cohort.id} does not belong to its queue`);
        if (cohortIds.has(cohort.id)) throw new Error(`duplicate passenger cohort: ${cohort.id}`);
        cohortIds.add(cohort.id);
        const split = /^passenger-split:(\d+)$/.exec(cohort.id);
        if (split) maxSplitSuffix = Math.max(maxSplitSuffix, Number(split[1]));
        cohorts.push(unpaidCohort(cohort));
      }
      cohorts.sort((a, b) => a.enqueuedTick - b.enqueuedTick || compareTransitIds(a.id, b.id));
      queues.set(key, { stopId: queue.stopId, lineId: queue.lineId, directionKey: queue.directionKey, cohorts });
    }
    if (snapshot.nextSplitId <= maxSplitSuffix) throw new Error('passenger queue split id counter would reuse a live split id');
    this.queues.clear();
    for (const [key, queue] of queues) this.queues.set(key, queue);
    this.nextSplitId = snapshot.nextSplitId;
  }
  /** Rollback only: assigns a snapshot captured from this system directly, without re-validation. Captured live state must come back exactly as it was, even states the strict restore validator would reject as candidate input. */
  restoreCaptured(snapshot: PassengerQueueSnapshot): void {
    this.queues.clear();
    for (const queue of snapshot.queues) this.queues.set(queueKey(queue.stopId, queue.lineId, queue.directionKey), { stopId: queue.stopId, lineId: queue.lineId, directionKey: queue.directionKey, cohorts: queue.cohorts.map(cloneCohort) });
    this.nextSplitId = snapshot.nextSplitId;
  }
  private removeMatching(predicate: (queue: { stopId: string; lineId: string; directionKey: string; cohorts: TransitPassengerCohort[] }) => boolean): TransitPassengerCohort[] {
    const removed: TransitPassengerCohort[] = [];
    for (const [key, queue] of [...this.queues.entries()].sort((a, b) => compareTransitIds(a[0], b[0]))) { if (!predicate(queue)) continue; removed.push(...queue.cohorts.map(cloneCohort)); this.queues.delete(key); }
    return removed.sort((a, b) => a.enqueuedTick - b.enqueuedTick || compareTransitIds(a.id, b.id));
  }
}
