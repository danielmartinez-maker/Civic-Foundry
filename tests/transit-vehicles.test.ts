import test from 'node:test';
import assert from 'node:assert/strict';
import { TerrainGrid } from '../src/world/terrain/TerrainGrid.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { TransportationGraph, type TransportationEdge } from '../src/simulation/traffic/TransportationGraph.ts';
import { PathfindingSystem } from '../src/simulation/traffic/PathfindingSystem.ts';
import { TrafficSystem } from '../src/simulation/traffic/TrafficSystem.ts';
import { TransitNetworkSystem } from '../src/simulation/transit/TransitNetworkSystem.ts';
import { PassengerQueueSystem, type TransitPassengerCohort } from '../src/simulation/transit/PassengerQueueSystem.ts';
import { TransitVehicleSystem } from '../src/simulation/transit/TransitVehicleSystem.ts';
import { TransitFleetSystem, TransitOperationsSystem, validateTransitConsistency } from '../src/simulation/transit/TransitOperationsSystem.ts';

function setup(mode: 'bus'|'brt'|'tram'|'metro' = 'bus') {
  const terrain=TerrainGrid.generate(12,5,4); const roads=new RoadSystem(terrain); const treasury=new TreasurySystem(1_000_000);
  roads.placePath(Array.from({length:10},(_,i)=>({x:i+1,y:2})), 'local', treasury);
  const graph=new TransportationGraph(); graph.rebuildIfNeeded(roads);
  const network=new TransitNetworkSystem(terrain,roads); const stopType=mode==='metro'?'metro_station':'surface_stop';
  const a=network.placeStop(stopType,2,1,treasury).id!; const b=network.placeStop(stopType,8,1,treasury).id!;
  const line=network.createLine(mode,'L1'); assert.equal(network.setLineStops(line,[a,b]).ok,true); network.setEnabled(line,true); network.setHeadway(line,20);
  return {terrain,roads,treasury,graph,network,a,b,line,path:new PathfindingSystem(),traffic:new TrafficSystem(),queues:new PassengerQueueSystem()};
}
function cohort(id:string,lineId:string,from:string,to:string,weight:number,directionKey='forward'):TransitPassengerCohort{return{id,personTripId:id,travelerWeight:weight,lineId,directionKey,boardingStopId:from,alightingStopId:to,destinationRoadNodeId:'n:9,2',enqueuedTick:0,transferLegs:[]};}

test('scheduled dispatch respects fleet limit and records missed runs',()=>{
 const s=setup('bus'); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(s.line,1);
 for(let tick=0;tick<=45;tick++) ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);
 assert.equal(ops.snapshotLine(s.line).dispatchedRuns,1); assert.ok(ops.snapshotLine(s.line).missedRuns>=1); assert.equal(vehicles.listVehicles().filter(v=>v.lineId===s.line).length,1);
});

test('vehicle dwells, boards finite capacity, moves, and alights',()=>{
 const s=setup('bus'); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(s.line,1);
 s.queues.enqueue(s.a,s.line,'forward',cohort('p1',s.line,s.a,s.b,80));
 for(let tick=0;tick<65;tick++) ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);
 const snap=ops.snapshotLine(s.line); assert.equal(snap.boardings,60); assert.equal(snap.completedPassengerWeight,60); assert.equal(s.queues.waitingWeight(s.a,s.line,'forward'),20); assert.equal(snap.fareRevenue,120);
});

test('surface transit creates real road load that enters traffic metrics',()=>{
 const s=setup('tram'); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(s.line,1);
 for(let tick=0;tick<20;tick++) ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);
 const loads=vehicles.edgeLoads(); assert.ok(Object.values(loads).some(v=>v>0)); s.traffic.refreshMetrics(s.graph,loads); assert.ok(s.traffic.edgeMetrics.some(m=>m.weightedVehicles>0));
});

test('bus is congestion-sensitive while metro is congestion-insulated',()=>{
 const bus=setup('bus'), metro=setup('metro'); const vb=new TransitVehicleSystem(), vm=new TransitVehicleSystem(); const ob=new TransitOperationsSystem(), om=new TransitOperationsSystem(); ob.setFleetLimit(bus.line,1); om.setFleetLimit(metro.line,1);
 const congested=(e:TransportationEdge)=>e.freeFlowTicks*4;
 for(let tick=0;tick<120;tick++){ob.step(tick,bus.network,vb,bus.queues,bus.graph,bus.path,congested);om.step(tick,metro.network,vm,metro.queues,metro.graph,metro.path,congested);}
 assert.ok(ob.snapshotLine(bus.line).delayTicks>0); assert.equal(om.snapshotLine(metro.line).delayTicks,0);
});

test('BRT absorbs less congestion delay than ordinary bus',()=>{
 const bus=setup('bus'), brt=setup('brt'); const vb=new TransitVehicleSystem(), vr=new TransitVehicleSystem(); const ob=new TransitOperationsSystem(), or=new TransitOperationsSystem(); ob.setFleetLimit(bus.line,1); or.setFleetLimit(brt.line,1);
 const congested=(e:TransportationEdge)=>e.freeFlowTicks*4;
 for(let tick=0;tick<120;tick++){ob.step(tick,bus.network,vb,bus.queues,bus.graph,bus.path,congested);or.step(tick,brt.network,vr,brt.queues,brt.graph,brt.path,congested);}
 assert.ok(or.snapshotLine(brt.line).delayTicks<ob.snapshotLine(bus.line).delayTicks);
});

function parseRoadEdge(edgeId:string):readonly [{x:number,y:number},{x:number,y:number}]|null{const m=/^e:n:(-?\d+),(-?\d+)>n:(-?\d+),(-?\d+)$/.exec(edgeId);return m?[{x:Number(m[1]),y:Number(m[2])},{x:Number(m[3]),y:Number(m[4])}]:null;}

test('synchronous transit route repair fails a moving run naming a demolished edge and requeues its passengers',()=>{
 const s=setup('bus'); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(s.line,1);
 s.queues.enqueue(s.a,s.line,'forward',cohort('p1',s.line,s.a,s.b,10));
 let tick=0; let vehicle=vehicles.listVehicles().find(v=>v.state==='moving');
 for(;tick<100&&!vehicle;tick++){ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);vehicle=vehicles.listVehicles().find(v=>v.state==='moving'&&v.onboard.length>0);}
 assert.ok(vehicle); const vehicleId=vehicle.id;
 assert.ok(s.roads.remove(5,2)); s.graph.rebuildIfNeeded(s.roads);
 const events=vehicles.repairRoutesAfterRoadChange(s.graph,s.network,s.queues,tick);
 assert.equal(events.length,1); assert.equal(events[0]!.type,'run_failed'); assert.equal(events[0]!.vehicleId,vehicleId);
 assert.equal(vehicles.getVehicle(vehicleId),undefined,'repair fails the run synchronously');
 assert.equal(s.queues.waitingWeight(s.a,s.line,'forward'),10,'onboard passengers are requeued at the run stop');
});

test('synchronous transit route repair prunes only traversed edges demolished behind a moving run',()=>{
 const s=setup('bus'); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(s.line,1);
 let tick=0; let vehicle=vehicles.listVehicles().find(v=>v.state==='moving'&&v.currentRoadEdgeIndex>=3);
 for(;tick<200&&!vehicle;tick++){ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);vehicle=vehicles.listVehicles().find(v=>v.state==='moving'&&v.currentRoadEdgeIndex>=3);}
 assert.ok(vehicle); const before=vehicle;
 const cells=parseRoadEdge(before.roadEdgeIds[before.currentRoadEdgeIndex]!)!; const behind={x:cells[0].x-Math.sign(cells[1].x-cells[0].x),y:cells[0].y};
 assert.ok(s.roads.remove(behind.x,behind.y)); s.graph.rebuildIfNeeded(s.roads);
 assert.ok(before.roadEdgeIds.slice(before.currentRoadEdgeIndex).every(id=>s.graph.getEdge(id)),'fixture: only traversed edges are missing');
 const events=vehicles.repairRoutesAfterRoadChange(s.graph,s.network,s.queues,tick);
 assert.deepEqual(events,[],'repair does not fail a run whose remaining route is intact');
 const repaired=vehicles.getVehicle(before.id); assert.ok(repaired);
 assert.equal(repaired.currentRoadEdgeIndex,0);
 assert.equal(repaired.roadEdgeIds.length,before.roadEdgeIds.length-before.currentRoadEdgeIndex);
 assert.ok(repaired.roadEdgeIds.every(id=>s.graph.getEdge(id)),'repaired run names only live edges');
 for(let next=tick+1;next<=tick+6;next++)ops.step(next,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);
 assert.ok(vehicles.getVehicle(before.id),'the pruned run keeps running on its remaining edges');
 assert.equal(ops.snapshotLine(s.line).failedRuns,0,'the pruned run is not failed by the repair');
});

test('a failed run refunds the fare charged at boarding so re-boarding does not charge twice',()=>{
 const s=setup('bus'); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(s.line,1); s.network.setFare(s.line,2);
 s.queues.enqueue(s.a,s.line,'forward',cohort('p1',s.line,s.a,s.b,10));
 let tick=0; let onboard=false;
 for(;tick<30&&!onboard;tick++){ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);onboard=vehicles.listVehicles().some(v=>v.onboard.length>0);}
 assert.ok(onboard,'fixture: the cohort boards the first run');
 assert.equal(ops.snapshotLine(s.line).fareRevenue,20,'the score pays $2 for 10 riders at boarding');
 s.network.setEnabled(s.line,false); ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks); tick++;
 assert.equal(ops.snapshotLine(s.line).failedRuns,1,'disabling the line fails the run');
 assert.equal(ops.snapshotLine(s.line).fareRevenue,0,'the failed run refunds the boarding fare');
 assert.equal(ops.snapshotLine(s.line).boardings,0,'the failed boarding is refunded with the fare');
 assert.equal(s.queues.waitingWeight(s.a,s.line,'forward'),10,'passengers are requeued at the run stop');
 s.network.setEnabled(s.line,true);
 for(;tick<600&&ops.snapshotLine(s.line).completedPassengerWeight<10;tick++) ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);
 const snap=ops.snapshotLine(s.line);
 assert.equal(snap.completedPassengerWeight,10,'the requeued cohort completes on a later run');
 assert.equal(snap.fareRevenue,20,'one completed $20 trip is charged exactly once');
 assert.equal(snap.boardings,10);
});

test('a refund larger than the restored fare ledger does not drift the fare baseline',()=>{
 const s=setup('bus'); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(s.line,1); s.network.setFare(s.line,2);
 s.queues.enqueue(s.a,s.line,'forward',cohort('p1',s.line,s.a,s.b,10));
 let tick=0; let onboard=false;
 for(;tick<30&&!onboard;tick++){ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);onboard=vehicles.listVehicles().some(v=>v.onboard.length>0);}
 assert.ok(onboard,'fixture: the cohort is aboard');
 assert.equal(ops.snapshotLine(s.line).fareRevenue,20,'the score pays $2 for 10 riders at boarding');
 // Restore a ledger smaller than the coming refund: fareRevenue 5 < paidFare 20, boardings intact.
 const restored=structuredClone(ops.snapshotState()) as unknown as {lines:{lineId:string;fareRevenue:number}[]};
 restored.lines[0]!.fareRevenue=5;
 ops.restoreState(restored as never);
 s.network.setEnabled(s.line,false); ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);
 const snap=ops.snapshotLine(s.line);
 assert.equal(snap.failedRuns,1,'disabling the line fails the run');
 assert.equal(snap.fareRevenue,0,'the refund clamps at zero');
 assert.equal(snap.boardings,0,'the boarding weight is refunded in full');
 assert.doesNotThrow(()=>validateTransitConsistency({
   network:s.network.snapshot(),
   fleet:new TransitFleetSystem().snapshot(),
   operations:ops.snapshotState(),
   vehicles:vehicles.snapshotState(),
   passengers:s.queues.snapshot(),
   fareBaselines:ops.fareBaselinesSnapshot(),
 }),'the fare baseline absorbed only the amount actually removed from the clamped ledger, so the ledger still matches boardings x fare since the baseline');
});

test('removing the terminus under a dwelling vehicle fails the run and requeues its riders',()=>{
 const terrain=TerrainGrid.generate(16,5,2); const roads=new RoadSystem(terrain); const treasury=new TreasurySystem(1_000_000);
 roads.placePath(Array.from({length:14},(_,i)=>({x:i+1,y:2})),'local',treasury);
 const graph=new TransportationGraph(); graph.rebuildIfNeeded(roads);
 const network=new TransitNetworkSystem(terrain,roads);
 const a=network.placeStop('surface_stop',2,1,treasury).id!; const b=network.placeStop('surface_stop',8,1,treasury).id!; const c=network.placeStop('surface_stop',13,1,treasury).id!;
 const line=network.createLine('bus','Terminus Removal'); assert.equal(network.setLineStops(line,[a,b,c]).ok,true); network.setEnabled(line,true); network.setHeadway(line,20); network.setFare(line,2);
 const queues=new PassengerQueueSystem(); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(line,1); const path=new PathfindingSystem();
 queues.enqueue(a,line,'forward',cohort('p1',line,a,c,7));
 let tick=0; let dwellingAtTerminus=false;
 for(;tick<400&&!dwellingAtTerminus;tick++){ops.step(tick,network,vehicles,queues,graph,path,e=>e.freeFlowTicks);dwellingAtTerminus=vehicles.listVehicles().some(v=>v.state==='dwell'&&v.stopIndex===2&&!v.stopServiced&&v.onboard.length>0);}
 assert.ok(dwellingAtTerminus,'fixture: the vehicle dwells unserviced at the terminus carrying the cohort');
 assert.equal(ops.snapshotLine(line).fareRevenue,14,'the cohort paid $2 x 7 at boarding');
 assert.equal(network.removeStop(c),true,'the terminus stop is removed under the dwelling vehicle');
 ops.step(tick,network,vehicles,queues,graph,path,e=>e.freeFlowTicks);
 assert.equal(vehicles.listVehicles().length,0,'the run ends');
 assert.equal(ops.snapshotLine(line).failedRuns,1,'the run fails instead of vanishing');
 assert.equal(ops.snapshotLine(line).fareRevenue,0,'the boarding fare is refunded');
 assert.equal(ops.snapshotLine(line).boardings,0,'the boarding weight is refunded');
 assert.equal(queues.waitingWeight(b,line,'forward'),7,'the riders are requeued at the remaining terminus instead of disappearing');
});

test('road deletion fails a surface run safely without stale load',()=>{
 const s=setup('bus'); const vehicles=new TransitVehicleSystem(); const ops=new TransitOperationsSystem(); ops.setFleetLimit(s.line,1);
 for(let tick=0;tick<15;tick++) ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);
 s.roads.remove(5,2); s.graph.rebuildIfNeeded(s.roads);
 for(let tick=15;tick<30;tick++) ops.step(tick,s.network,vehicles,s.queues,s.graph,s.path,e=>e.freeFlowTicks);
 assert.ok(ops.snapshotLine(s.line).failedRuns>=1); assert.equal(Object.keys(vehicles.edgeLoads()).length,0);
});
