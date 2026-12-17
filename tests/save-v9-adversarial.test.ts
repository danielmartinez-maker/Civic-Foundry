import test from 'node:test';
import assert from 'node:assert/strict';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { hydrateCoreV9, serializeCoreV9 } from '../src/save/saveV9.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';
import { TrafficSystem } from '../src/simulation/traffic/TrafficSystem.ts';
import { TripGenerationSystem } from '../src/simulation/traffic/TripGenerationSystem.ts';
import { RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TreasurySystem } from '../src/simulation/treasury/TreasurySystem.ts';
import { TransitNetworkSystem } from '../src/simulation/transit/TransitNetworkSystem.ts';
import { TransitVehicleSystem } from '../src/simulation/transit/TransitVehicleSystem.ts';
import { PassengerQueueSystem } from '../src/simulation/transit/PassengerQueueSystem.ts';
import { TransitFleetSystem } from '../src/simulation/transit/TransitOperationsSystem.ts';
import { FreightVehicleSystem } from '../src/simulation/economy/FreightVehicleSystem.ts';
import { FreightDemandSystem } from '../src/simulation/economy/FreightDemandSystem.ts';
import { FirmSystem } from '../src/simulation/economy/FirmSystem.ts';

function flatTerrain(width = 8, height = 6): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function saveWithParcel() {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 109, startingFunds: 500_000 });
  assert.equal(core.buildRoad([{ x: 2, y: 3 }], 'local').ok, true);
  assert.equal(core.paintZone([{ x: 2, y: 2 }], 'residential').painted, 1);
  const parcel = core.cadastre.listParcels()[0];
  assert.ok(parcel);
  return serializeCoreV9(core);
}

function cityWithIssuedServiceIds() {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 109, startingFunds: 500_000 });
  assert.equal(core.buildRoad(Array.from({ length: 8 }, (_, x) => ({ x, y: 3 })), 'local').ok, true);
  assert.equal(core.placeUtility('power', 1, 2).ok, true);
  assert.equal(core.placeServiceFacility('police_station', 4, 2).ok, true);
  const building = { id: 'h', lotId: 'lot:h', x: 6, y: 2, zone: 'residential', definitionId: 'residential_fixture', status: 'occupied', constructionStartedTick: 0, completionTick: 0 } as const;
  core.buildings.restore([building]);
  core.incidents.createIncident('fire', building, 0.2, 1, core.serviceDispatch);
  return core;
}

test('KRN-01 rejects stale or malformed utility and civic ID counters during save hydration', () => {
  const save = serializeCore(cityWithIssuedServiceIds());
  for (const value of [0, -1, 1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, Number.MAX_SAFE_INTEGER + 1]) {
    for (const field of ['utility', 'facility', 'job', 'incident'] as const) {
      const forged = structuredClone(save);
      if (field === 'utility') forged.utilities.nextId = value;
      else if (field === 'facility') forged.services.nextFacilityId = value;
      else if (field === 'job') forged.services.nextJobId = value;
      else forged.services.nextIncidentId = value;
      assert.throws(() => hydrateCore(forged), `${field} counter ${value}`);
    }
  }
  assert.deepEqual(serializeCore(hydrateCore(structuredClone(save))), save);
});

test('KRN-01 valid counters may contain gaps and continue without changing issued IDs', () => {
  const core = cityWithIssuedServiceIds();
  const save = structuredClone(serializeCore(core));
  save.utilities.nextId = 20;
  save.services.nextFacilityId = 20;
  save.services.nextJobId = 20;
  save.services.nextIncidentId = 20;
  const loaded = hydrateCore(save);
  assert.equal(loaded.placeUtility('water', 2, 2).ok, true);
  assert.equal(loaded.placeServiceFacility('police_station', 3, 2).ok, true);
  const building = loaded.buildings.getById('h');
  assert.ok(building);
  assert.equal(loaded.incidents.createIncident('fire', building, 0.3, 2, loaded.serviceDispatch), 'incident:20');
  assert.deepEqual(loaded.utilities.listFacilities().map(item => item.id), ['utility:1', 'utility:20']);
  assert.deepEqual(loaded.services.listFacilities().map(item => item.id), ['service:1', 'service:20']);
  assert.deepEqual(loaded.serviceDispatch.listJobs().map(item => item.id), ['service-job:1', 'service-job:20']);
  assert.deepEqual(loaded.incidents.listIncidents().map(item => item.id), ['incident:1', 'incident:20']);
});

test('KRN-01 failed direct restores leave issued IDs and state intact', () => {
  const core = cityWithIssuedServiceIds();
  const before = serializeCore(core);
  assert.throws(() => core.utilities.restore(core.utilities.listFacilities(), 1));
  assert.throws(() => core.services.restore(core.services.listFacilities(), core.services.fundingSnapshot(), 1, core.services.getFiscalPaymentRatio()));
  assert.throws(() => core.serviceDispatch.restore(core.serviceDispatch.listJobs(), 1));
  assert.throws(() => core.incidents.restore(core.incidents.listIncidents(), core.incidents.snapshotOutcomes(), core.incidents.getRandomState(), 1));
  assert.deepEqual(serializeCore(core), before);
});

test('KRN-01 exhausted counters cannot issue IDs or charge the treasury', () => {
  const core = cityWithIssuedServiceIds();
  const limit = Number.MAX_SAFE_INTEGER;
  core.utilities.restore(core.utilities.listFacilities(), limit);
  core.services.restore(core.services.listFacilities(), core.services.fundingSnapshot(), limit, core.services.getFiscalPaymentRatio());
  core.serviceDispatch.restore(core.serviceDispatch.listJobs(), limit);
  core.incidents.restore(core.incidents.listIncidents(), core.incidents.snapshotOutcomes(), core.incidents.getRandomState(), limit);
  const before = serializeCore(core);
  assert.deepEqual(serializeCore(hydrateCore(structuredClone(before))), before);
  assert.equal(core.placeUtility('water', 2, 2).ok, false);
  assert.equal(core.placeServiceFacility('police_station', 3, 2).ok, false);
  assert.throws(() => core.serviceDispatch.createJob('garbage_collection', 'h', 2, 0.2), /ID.*exhaust/i);
  const building = core.buildings.getById('h');
  assert.ok(building);
  assert.throws(() => core.incidents.createIncident('fire', building, 0.2, 2, core.serviceDispatch), /ID.*exhaust/i);
  assert.deepEqual(serializeCore(core), before);
});

test('KRN-01 rejects duplicate IDs on direct restore without changing state', () => {
  const core = cityWithIssuedServiceIds();
  const before = serializeCore(core);
  const utility = core.utilities.listFacilities()[0];
  const facility = core.services.listFacilities()[0];
  const job = core.serviceDispatch.listJobs()[0];
  const incident = core.incidents.listIncidents()[0];
  assert.ok(utility && facility && job && incident);
  assert.throws(() => core.utilities.restore([utility, utility], 2), /duplicate/i);
  assert.throws(() => core.services.restore([facility, facility], core.services.fundingSnapshot(), 2), /duplicate/i);
  assert.throws(() => core.serviceDispatch.restore([job, job], 2), /duplicate/i);
  assert.throws(() => core.incidents.restore([incident, incident], core.incidents.snapshotOutcomes(), core.incidents.getRandomState(), 2), /duplicate/i);
  assert.deepEqual(serializeCore(core), before);
});

test('KRN-01 a failed dispatch allocation leaves the incident counter unchanged', () => {
  const core = cityWithIssuedServiceIds();
  core.serviceDispatch.restore(core.serviceDispatch.listJobs(), Number.MAX_SAFE_INTEGER);
  const before = serializeCore(core);
  const building = core.buildings.getById('h');
  assert.ok(building);
  assert.throws(() => core.incidents.createIncident('fire', building, 0.2, 2, core.serviceDispatch), /ID.*exhaust/i);
  assert.deepEqual(serializeCore(core), before);
});

test('KRN-01 traffic and trip counters reject stale values and stop at exhaustion', () => {
  const traffic = new TrafficSystem();
  const vehicle = {
    id: 'vehicle:1', tripId: 'trip:1', purpose: 'commute' as const, travelerWeight: 1,
    originBuildingId: 'a', destinationBuildingId: 'b', edgeIds: ['e:1'], currentEdgeIndex: 0,
    edgeProgressTicks: 0, departureTick: 0, accumulatedDelayTicks: 0, freeFlowTicks: 1, status: 'moving' as const,
  };
  traffic.restoreState({ vehicles: [vehicle], outcomes: [], nextVehicleId: 2, completedTrips: 0, failedTrips: 0, congestionEpoch: 0 });
  const before = traffic.snapshotState();
  for (const bad of [1, 0, -1, 1.5, Number.NaN, Number.MAX_SAFE_INTEGER + 1]) {
    assert.throws(() => traffic.restoreState({ ...before, nextVehicleId: bad }), /vehicle.*counter|ID counter/i, `traffic counter ${bad}`);
  }
  assert.throws(() => traffic.restoreState({ ...before, vehicles: [vehicle, vehicle] }), /duplicate/i);
  assert.deepEqual(traffic.snapshotState(), before);
  traffic.restoreState({ ...before, nextVehicleId: Number.MAX_SAFE_INTEGER });
  assert.throws(() => traffic.submitTrip(
    { id: 'trip:2', originBuildingId: 'a', destinationBuildingId: 'b', departureTick: 0, travelerWeight: 1, purpose: 'commute' },
    { nodeIds: ['a', 'b'], edgeIds: ['e:1'], totalCost: 1 },
    0,
  ), /exhaust/i);

  const trips = new TripGenerationSystem(7);
  const randomBefore = trips.getRandomState();
  for (const bad of [0, -1, 1.5, Number.NaN, Number.MAX_SAFE_INTEGER + 1]) {
    assert.throws(() => trips.restoreRandomState(123, bad), /trip.*counter|ID counter/i, `trip counter ${bad}`);
    assert.equal(trips.getNextTripId(), 1);
    assert.equal(trips.getRandomState(), randomBefore);
  }
  trips.restoreRandomState(123, Number.MAX_SAFE_INTEGER);
  const home = { id: 'h', lotId: 'lot:h', x: 0, y: 0, zone: 'residential', definitionId: 'residential_fixture', status: 'occupied', constructionStartedTick: 0, completionTick: 0 } as const;
  const shop = { id: 's', lotId: 'lot:s', x: 1, y: 0, zone: 'commercial', definitionId: 'commercial_office', status: 'occupied', constructionStartedTick: 0, completionTick: 0 } as const;
  assert.throws(() => trips.generate(0, [home, shop], 10, 5), /exhaust/i);
});

test('KRN-01 transit network counters reject stale values and stop at exhaustion', () => {
  const terrain = flatTerrain(10, 6);
  const treasury = new TreasurySystem(1_000_000);
  const roads = new RoadSystem(terrain);
  assert.ok(roads.placePath(Array.from({ length: 10 }, (_, x) => ({ x, y: 3 })), 'local', treasury).ok);
  const network = new TransitNetworkSystem(terrain, roads);
  assert.equal(network.placeStop('surface_stop', 1, 2, treasury).ok, true);
  assert.equal(network.placeStop('surface_stop', 5, 2, treasury).ok, true);
  assert.ok(network.createLine('bus', 'L1'));
  const snapshot = network.snapshot();
  for (const bad of [1, 0, 1.5, Number.NaN]) {
    assert.throws(() => network.restore({ ...snapshot, nextStopId: bad }), /counter|ID/i, `stop counter ${bad}`);
    assert.throws(() => network.restore({ ...snapshot, nextLineId: bad }), /counter|ID/i, `line counter ${bad}`);
  }
  const stop = snapshot.stops[0];
  assert.ok(stop);
  assert.throws(() => network.restore({ ...snapshot, stops: [stop, stop], nextStopId: 3 }), /duplicate/i);
  assert.deepEqual(network.snapshot(), snapshot);
  network.restore({ ...snapshot, nextStopId: Number.MAX_SAFE_INTEGER, nextLineId: Number.MAX_SAFE_INTEGER });
  const cash = treasury.balance;
  assert.equal(network.placeStop('surface_stop', 7, 2, treasury).ok, false);
  assert.equal(treasury.balance, cash);
  assert.throws(() => network.createLine('bus', 'L2'), /exhaust/i);
});

test('KRN-01 transit vehicle dispatch and passenger split allocation stop at exhaustion', () => {
  const terrain = flatTerrain(12, 6);
  const treasury = new TreasurySystem(1_000_000);
  const roads = new RoadSystem(terrain);
  assert.ok(roads.placePath(Array.from({ length: 12 }, (_, x) => ({ x, y: 3 })), 'local', treasury).ok);
  const network = new TransitNetworkSystem(terrain, roads);
  const a = network.placeStop('surface_stop', 1, 2, treasury).id;
  const b = network.placeStop('surface_stop', 9, 2, treasury).id;
  assert.ok(a && b);
  const lineId = network.createLine('bus', 'L1');
  assert.ok(network.setLineStops(lineId, [a, b]).ok);
  network.setEnabled(lineId, true);
  const line = network.getLine(lineId);
  assert.ok(line);
  const vehicles = new TransitVehicleSystem();
  vehicles.restoreState({ nextVehicleId: Number.MAX_SAFE_INTEGER, vehicles: [] });
  assert.equal(vehicles.dispatchRun(line, 0), null);
  assert.equal(vehicles.listVehicles().length, 0);

  const queues = new PassengerQueueSystem();
  const cohort = (id: string, travelerWeight: number) => ({
    id, personTripId: 'trip:1', lineId, directionKey: 'forward', boardingStopId: a, alightingStopId: b,
    destinationRoadNodeId: 'n:9,3', travelerWeight, enqueuedTick: 0, transferLegs: [],
  });
  assert.equal(queues.enqueue(a, lineId, 'forward', cohort('p1', 10)), true);
  const split = queues.board(a, lineId, 'forward', 4);
  assert.equal(split.boarded[0]?.id, 'passenger-split:1');
  queues.restore({ ...queues.snapshot(), nextSplitId: Number.MAX_SAFE_INTEGER });
  queues.enqueue(a, lineId, 'forward', cohort('p2', 10));
  assert.throws(() => queues.board(a, lineId, 'forward', 4), /exhaust/i);
});

test('KRN-01 transit depot allocation stops at exhaustion without charging', () => {
  const fleet = new TransitFleetSystem();
  assert.equal(fleet.addDepot('bus_depot', 0, 0), 'transit-depot:1');
  const snapshot = fleet.snapshot();
  assert.throws(() => fleet.restore({ ...snapshot, nextDepotId: 1 }), /counter/i);
  fleet.restore({ ...snapshot, nextDepotId: Number.MAX_SAFE_INTEGER, nextUnitId: Number.MAX_SAFE_INTEGER });
  assert.throws(() => fleet.addDepot('bus_depot', 2, 0), /exhaust/i);
  assert.deepEqual(fleet.listDepots().map(d => d.id), ['transit-depot:1']);

  const core = cityWithIssuedServiceIds();
  core.transitFleet.restore({ ...core.transitFleet.snapshot(), nextDepotId: Number.MAX_SAFE_INTEGER });
  const cash = core.treasury.balance;
  assert.equal(core.placeTransitDepot('bus_depot', 2, 2).ok, false);
  assert.equal(core.treasury.balance, cash);
});

test('KRN-01 freight vehicle and order counters reject stale values and stop at exhaustion', () => {
  const shipment = (id: string) => ({
    id, orderId: 'order:1', commodity: 'consumer_goods' as const, quantity: 1, vehicleWeight: 1,
    originKind: 'firm' as const, originId: 'firm:1', destinationKind: 'firm' as const, destinationId: 'firm:2',
    originNodeId: 'n:0,0', destinationNodeId: 'n:1,0', createdTick: 0, generalizedCost: 1,
  });
  const vehicles = new FreightVehicleSystem();
  const vehicle = {
    id: 'freight-vehicle:1', shipment: shipment('shipment:1'), routeEdgeIds: ['e:1'], currentEdgeIndex: 0,
    edgeProgressTicks: 0, departureTick: 0, expectedArrivalTick: 1, delayTicks: 0, status: 'moving' as const,
  };
  vehicles.restoreState({ nextVehicleId: 2, dispatchCapacity: 100, vehicles: [vehicle] });
  const vehicleBefore = vehicles.snapshotState();
  for (const bad of [1, 0, 1.5, Number.MAX_SAFE_INTEGER + 1]) {
    assert.throws(() => vehicles.restoreState({ ...vehicleBefore, nextVehicleId: bad }), /counter|ID/i, `freight vehicle counter ${bad}`);
  }
  assert.throws(() => vehicles.restoreState({ ...vehicleBefore, vehicles: [vehicle, vehicle] }), /duplicate/i);
  assert.deepEqual(vehicles.snapshotState(), vehicleBefore);
  vehicles.restoreState({ ...vehicleBefore, nextVehicleId: Number.MAX_SAFE_INTEGER });
  assert.throws(() => vehicles.dispatch(shipment('shipment:2'), { nodeIds: ['n:0,0', 'n:1,0'], edgeIds: ['e:1'], totalCost: 1 }, 0), /exhaust/i);

  const orders = new FreightDemandSystem();
  const order = {
    id: 'order:1', commodity: 'consumer_goods' as const, quantity: 1, destinationKind: 'firm' as const,
    destinationId: 'firm:2', createdTick: 0, priority: 1, status: 'waiting' as const,
  };
  orders.restoreState({ orders: [order], nextOrderId: 2 });
  const orderBefore = orders.snapshotState();
  for (const bad of [1, 0, 1.5, Number.NaN]) {
    assert.throws(() => orders.restoreState({ ...orderBefore, nextOrderId: bad }), /counter|ID/i, `order counter ${bad}`);
  }
  assert.throws(() => orders.restoreState({ ...orderBefore, orders: [order, order] }), /duplicate/i);
  assert.deepEqual(orders.snapshotState(), orderBefore);
  orders.restoreState({ ...orderBefore, nextOrderId: Number.MAX_SAFE_INTEGER });
  assert.throws(() => orders.createExportOrder('firm:1', 'consumer_goods', 1, 'gateway:1', 0), /exhaust/i);
});

test('KRN-01 firm counter rejects stale values and stops at exhaustion', () => {
  const firms = new FirmSystem(9);
  const firm = {
    id: 'firm:1', buildingId: 'b1', zone: 'commercial' as const, archetype: 'retail_local' as const, status: 'forming' as const,
    jobCapacity: 10, filledJobs: 0, vacancies: 0, productivity: 1, cashHealth: 0.5,
    consecutiveLossCycles: 0, consecutiveRecoveryCycles: 0, formationTick: 0, lastOperatingMargin: 0,
  };
  firms.restoreState({ firms: [firm], nextId: 2 });
  const before = firms.snapshotState();
  for (const bad of [1, 0, 1.5, Number.NaN, Number.MAX_SAFE_INTEGER + 1]) {
    assert.throws(() => firms.restoreState({ ...before, nextId: bad }), /counter|ID/i, `firm counter ${bad}`);
  }
  assert.throws(() => firms.restoreState({ ...before, firms: [firm, firm] }), /duplicate/i);
  assert.deepEqual(firms.snapshotState(), before);
  firms.restoreState({ ...before, nextId: Number.MAX_SAFE_INTEGER });
  const building = { id: 'b2', lotId: 'lot:b2', x: 1, y: 0, zone: 'commercial', definitionId: 'commercial_office', status: 'occupied', constructionStartedTick: 0, completionTick: 0 } as const;
  assert.throws(() => firms.syncEligibleBuildings([building], 0), /exhaust/i);
  assert.deepEqual(firms.list().map(f => f.id), ['firm:1']);
});

test('KRN-01 shipment counter rejects stale values during scheduler restore', () => {
  const core = cityWithIssuedServiceIds();
  core.economyDomain.freightVehicles.restoreState({
    nextVehicleId: 2, dispatchCapacity: 100,
    vehicles: [{
      id: 'freight-vehicle:1',
      shipment: {
        id: 'shipment:1', orderId: 'order:1', commodity: 'consumer_goods', quantity: 1, vehicleWeight: 1,
        originKind: 'firm', originId: 'firm:1', destinationKind: 'firm', destinationId: 'firm:2',
        originNodeId: 'n:0,0', destinationNodeId: 'n:1,0', createdTick: 0, generalizedCost: 1,
      },
      routeEdgeIds: ['e:1'], currentEdgeIndex: 0, edgeProgressTicks: 0, departureTick: 0, expectedArrivalTick: 1, delayTicks: 0, status: 'moving',
    }],
  });
  const state = core.economyDomain.snapshotState();
  const before = structuredClone(state);
  assert.throws(() => core.economyDomain.restoreState({ ...structuredClone(state), nextShipmentId: 1 }), /shipment.*counter|ID counter/i);
  assert.deepEqual(core.economyDomain.snapshotState(), before);
});

test('KRN-01 save hydration rejects stale traffic, trip and transit counters', () => {
  const core = cityWithIssuedServiceIds();
  assert.ok(core.transit.placeStop('surface_stop', 2, 2, core.treasury).id);
  assert.ok(core.transit.placeStop('surface_stop', 5, 2, core.treasury).id);
  const spawned = core.traffic.submitTrip(
    { id: 'trip:1', originBuildingId: 'h', destinationBuildingId: 'h', departureTick: 0, travelerWeight: 1, purpose: 'commute' },
    { nodeIds: ['n:0,3', 'n:1,3'], edgeIds: ['e:n:0,3>n:1,3'], totalCost: 1 },
    0,
  );
  assert.equal(spawned, 'vehicle:1');
  const save = serializeCore(core);
  assert.deepEqual(serializeCore(hydrateCore(structuredClone(save))), save);
  const forgedTraffic = structuredClone(save);
  forgedTraffic.traffic.nextVehicleId = 1;
  assert.throws(() => hydrateCore(forgedTraffic), /vehicle.*counter|ID counter/i);
  const forgedTrip = structuredClone(save);
  forgedTrip.tripGeneration.nextTripId = 0;
  assert.throws(() => hydrateCore(forgedTrip), /trip.*counter|ID counter/i);
  const forgedTransit = structuredClone(save) as typeof save & { transit: { network: { nextStopId: number } } };
  forgedTransit.transit.network.nextStopId = 1;
  assert.throws(() => hydrateCore(forgedTransit), /counter|ID/i);
});

test('Save V9 rejects non-finite numeric state before hydration', () => {
  const save = saveWithParcel();
  const malformed = { ...structuredClone(save), seed: Number.NaN };
  assert.throws(() => hydrateCoreV9(malformed), /non-finite number/);
});

test('Save V9 rejects duplicate entity ids', () => {
  const save = saveWithParcel();
  const parcel = save.urbanFabric.parcels[0];
  assert.ok(parcel);
  const malformed = {
    ...structuredClone(save),
    urbanFabric: {
      ...structuredClone(save.urbanFabric),
      parcels: [...structuredClone(save.urbanFabric.parcels), structuredClone(parcel)],
    },
  };
  assert.throws(() => hydrateCoreV9(malformed), /duplicate id/);
});

test('Save V9 rejects dangling canonical zoning, building, and holding parcel references', () => {
  const save = saveWithParcel();
  const danglingZoning = {
    ...structuredClone(save),
    zoningV2: { parcelAssignments: [{ parcelId: 'parcel:missing', districtId: 'R2', overlayIds: [] }] },
  };
  assert.throws(() => hydrateCoreV9(danglingZoning), /zoning assignment references missing parcel/);

  const danglingBuilding = {
    ...structuredClone(save),
    buildingsV2: [{ id: 'building:missing', parcelIds: ['parcel:missing'] }],
  };
  assert.throws(() => hydrateCoreV9(danglingBuilding), /building building:missing references missing parcel/);

  const danglingHolding = {
    ...structuredClone(save),
    propertyMarket: {
      holdings: [{ parcelId: 'parcel:missing', ownerId: 'owner:test', reservationValue: 1 }],
      transactions: [],
      nextTransactionId: 1,
    },
  };
  assert.throws(() => hydrateCoreV9(danglingHolding), /property holding references missing parcel/);
});

test('Save V9 rejects dangling transit queue references', () => {
  const save = saveWithParcel();
  const malformed = {
    ...structuredClone(save),
    transit: {
      ...structuredClone(save.transit),
      mobility: {
        ...structuredClone(save.transit.mobility),
        passengers: {
          ...structuredClone(save.transit.mobility.passengers),
          queues: [{ stopId: 'transit-stop:missing', lineId: 'transit-line:missing', directionKey: 'forward', cohorts: [] }],
        },
      },
    },
  };
  assert.throws(() => hydrateCoreV9(malformed), /invalid transit queue reference/);
});

test('Save V9 rejects dangling economy inventory firm references', () => {
  const save = saveWithParcel();
  const malformed = {
    ...structuredClone(save),
    economyDomain: {
      ...structuredClone(save.economyDomain),
      inventories: {
        ...structuredClone(save.economyDomain.inventories),
        records: [{
          firmId: 'firm:missing',
          commodity: 'consumer_goods' as const,
          record: { onHand: 1, targetStock: 1, storageCapacity: 1, reservedInbound: 0, reservedOutbound: 0 },
        }],
      },
    },
  };
  assert.throws(() => hydrateCoreV9(malformed), /invalid economy inventory firm reference/);
});

test('current save rejects early and late cross-domain faults without altering a live city', async (t) => {
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 109, startingFunds: 500_000 });
  assert.equal(core.buildRoad([{ x: 2, y: 3 }, { x: 3, y: 3 }], 'local').ok, true);
  assert.equal(core.paintZone([{ x: 2, y: 2 }], 'residential').painted, 1);
  assert.equal(core.placeUtility('water', 3, 4).ok, true);
  core.step(3);

  const save = serializeCore(core);
  const pristine = JSON.stringify(save);
  const parcel = save.urbanFabric.parcels[0];
  assert.ok(parcel);
  const wastewater = save.wastewater.facilities[0];
  assert.ok(wastewater);
  const duplicateCadastre = {
    ...save.urbanFabric,
    parcels: [...save.urbanFabric.parcels, parcel],
  };
  const danglingWater = {
    ...save.wastewater,
    facilities: [wastewater, { ...wastewater, facilityId: 'utility:corrupt' }],
  };
  const cases = [
    { label: 'duplicate cadastre ID', corrupt: { ...save, urbanFabric: duplicateCadastre }, message: /duplicate id/ },
    { label: 'late wastewater reference', corrupt: { ...save, wastewater: danglingWater }, message: /unknown water facility/ },
    { label: 'both layers malformed', corrupt: { ...save, urbanFabric: duplicateCadastre, wastewater: danglingWater }, message: /duplicate id/ },
  ];

  const continuation = hydrateCore(JSON.parse(pristine));
  for (const { label, corrupt, message } of cases) {
    await t.test(label, () => {
      assert.throws(() => hydrateCore(JSON.parse(JSON.stringify(corrupt))), message);
      assert.equal(JSON.stringify(serializeCore(core)), pristine);
      assert.equal(JSON.stringify(serializeCore(continuation)), pristine);
    });
  }
  const road = [{ x: 4, y: 3 }];
  assert.deepEqual(core.buildRoad(road, 'local'), continuation.buildRoad(road, 'local'));
  core.step(5);
  continuation.step(5);
  assert.deepEqual(serializeCore(core), serializeCore(continuation));
});
