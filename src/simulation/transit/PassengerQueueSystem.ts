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
