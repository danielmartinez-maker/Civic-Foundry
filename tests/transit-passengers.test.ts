import test from 'node:test';
import assert from 'node:assert/strict';
import { PassengerQueueSystem, type TransitPassengerCohort } from '../src/simulation/transit/PassengerQueueSystem.ts';
function cohort(id: string, weight: number, overrides: Partial<TransitPassengerCohort> = {}): TransitPassengerCohort { return { id, personTripId: `person:${id}`, travelerWeight: weight, lineId: 'line:1', directionKey: 'outbound', boardingStopId: 'stop:a', alightingStopId: 'stop:b', destinationRoadNodeId: 'n:9,9', enqueuedTick: 10, transferLegs: [], ...overrides }; }
test('boarding is deterministic FIFO by enqueue tick then cohort ID', () => { const q=new PassengerQueueSystem(); q.enqueue('stop:a','line:1','outbound',cohort('b',3,{enqueuedTick:10})); q.enqueue('stop:a','line:1','outbound',cohort('a',2,{enqueuedTick:10})); const r=q.board('stop:a','line:1','outbound',5); assert.deepEqual(r.boarded.map(i=>i.personTripId),['person:a','person:b']); assert.equal(r.boardedWeight,5); assert.equal(r.leftBehindWeight,0); });
test('partial boarding splits weighted cohorts without losing passengers', () => { const q=new PassengerQueueSystem(); q.enqueue('stop:a','line:1','outbound',cohort('large',10)); const r=q.board('stop:a','line:1','outbound',6); assert.equal(r.boardedWeight,6); assert.equal(r.boarded[0]?.travelerWeight,6); assert.match(r.boarded[0]?.id??'',/^passenger-split:/); assert.equal(q.waitingWeight('stop:a','line:1','outbound'),4); assert.equal(r.leftBehindWeight,4); });
test('capacity leaves later FIFO cohorts waiting', () => { const q=new PassengerQueueSystem(); q.enqueue('stop:a','line:1','outbound',cohort('first',4)); q.enqueue('stop:a','line:1','outbound',cohort('second',4,{enqueuedTick:11})); const r=q.board('stop:a','line:1','outbound',4); assert.deepEqual(r.boarded.map(i=>i.personTripId),['person:first']); assert.equal(r.leftBehindWeight,4); assert.deepEqual(q.peek('stop:a','line:1','outbound').map(i=>i.personTripId),['person:second']); });
test('alighting transfer cohorts can be enqueued onto their next line', () => { const q=new PassengerQueueSystem(); const x=cohort('x',5,{alightingStopId:'stop:mid',transferLegs:[{lineId:'line:2',directionKey:'outbound',boardingStopId:'stop:mid',alightingStopId:'stop:end'}]}); const {alighted,continuing}=q.alight([x],'stop:mid'); assert.equal(continuing.length,0); assert.equal(alighted.length,1); assert.equal(q.enqueueNextTransfer(alighted[0]!,30),true); assert.equal(q.waitingWeight('stop:mid','line:2','outbound'),5); assert.equal(q.peek('stop:mid','line:2','outbound')[0]?.alightingStopId,'stop:end'); });
test('snapshot restore preserves queue ordering and deterministic split IDs', () => { const q=new PassengerQueueSystem(); q.enqueue('stop:a','line:1','outbound',cohort('a',8)); q.board('stop:a','line:1','outbound',3); const s=q.snapshot(); const restored=new PassengerQueueSystem(); restored.restore(s); assert.deepEqual(restored.snapshot(),s); assert.equal(restored.board('stop:a','line:1','outbound',2).boarded[0]?.id,'passenger-split:2'); });
test('invalidating a stop or line removes affected riders and returns them for replanning', () => { const q=new PassengerQueueSystem(); q.enqueue('stop:a','line:1','outbound',cohort('a',3)); q.enqueue('stop:c','line:2','outbound',cohort('b',4,{lineId:'line:2',boardingStopId:'stop:c'})); assert.equal(q.invalidateStop('stop:a').reduce((s,i)=>s+i.travelerWeight,0),3); assert.equal(q.invalidateLine('line:2').reduce((s,i)=>s+i.travelerWeight,0),4); assert.equal(q.totalWaitingWeight(),0); });
test('5R stop-removal settle: transform-stranded cohorts are reported, and queue moves throw atomically', () => {
  const q = new PassengerQueueSystem();
  q.enqueue('stop:a', 'line:1', 'outbound', cohort('at-removed', 3));
  q.enqueue('stop:b', 'line:1', 'outbound', cohort('kept', 4, { boardingStopId: 'stop:b', alightingStopId: 'stop:c' }));
  q.enqueue('stop:b', 'line:1', 'outbound', cohort('stranded-elsewhere', 5, { boardingStopId: 'stop:b', alightingStopId: 'stop:c' }));
  // The operations transform strands cohorts queued at a dropped stop and
  // cohorts it cannot re-target; the queue system applies and reports it.
  const { stranded } = q.settleAfterStopListChange((c) => (c.id === 'at-removed' || c.id === 'stranded-elsewhere' ? null : c));
  assert.deepEqual(stranded.map((c) => c.id), ['at-removed', 'stranded-elsewhere'], 'stranded cohorts are reported in deterministic order for ledger accounting');
  assert.equal(q.totalWaitingWeight(), 4, 'only the kept cohort still waits');
  assert.equal(q.peek('stop:b', 'line:1', 'outbound')[0]?.id, 'kept');
  const before = q.snapshot();
  assert.throws(() => q.settleAfterStopListChange((c) => ({ ...c, boardingStopId: 'stop:elsewhere' })), /moved cohort .* out of its queue/);
  assert.deepEqual(q.snapshot(), before, 'a transform that moves a cohort out of its queue commits nothing');
});
test('5R audit: equal-tick cohorts board in numeric id order, not plain string order', () => {
  const q = new PassengerQueueSystem();
  q.enqueue('stop:a', 'line:1', 'outbound', cohort('transit-passenger:trip:10', 1, { enqueuedTick: 5 }));
  q.enqueue('stop:a', 'line:1', 'outbound', cohort('transit-passenger:trip:2', 1, { enqueuedTick: 5 }));
  q.enqueue('stop:a', 'line:1', 'outbound', cohort('transit-passenger:trip:1', 1, { enqueuedTick: 5 }));
  const boarded = q.board('stop:a', 'line:1', 'outbound', 3);
  assert.deepEqual(boarded.boarded.map((c) => c.id), ['transit-passenger:trip:1', 'transit-passenger:trip:2', 'transit-passenger:trip:10']);
});

test('5R audit F4: a forged queue restore throws and leaves the live queues untouched', () => {
  type MutableCohort = { -readonly [K in keyof TransitPassengerCohort]: TransitPassengerCohort[K] };
  type MutableSnapshot = { nextSplitId: number; queues: { stopId: string; lineId: string; directionKey: string; cohorts: MutableCohort[] }[] };
  const q = new PassengerQueueSystem();
  q.enqueue('stop:a', 'line:1', 'outbound', cohort('passenger-split:7', 5));
  const before = q.snapshot();
  const forgedCases: ((draft: MutableSnapshot) => void)[] = [
    (draft) => { draft.nextSplitId = 1; },
    (draft) => { draft.queues.push(structuredClone(draft.queues[0])!); },
    (draft) => { draft.queues[0]!.cohorts[0]!.lineId = 'line:2'; },
    (draft) => { draft.queues[0]!.cohorts.push({ ...draft.queues[0]!.cohorts[0]! }); },
    (draft) => { draft.queues[0]!.cohorts[0]!.travelerWeight = -1; },
  ];
  for (const [index, forge] of forgedCases.entries()) {
    const draft = structuredClone(before) as unknown as MutableSnapshot;
    forge(draft);
    assert.throws(() => q.restore(draft), `forged queue case ${index} must be rejected`);
    assert.deepEqual(q.snapshot(), before, `forged queue case ${index} must leave no partial state`);
  }
});
