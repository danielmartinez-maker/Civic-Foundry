import test from 'node:test';
import assert from 'node:assert/strict';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { hydrateCore, serializeCore } from '../src/save/save.ts';
import { hydrateCoreV9, serializeCoreV9 } from '../src/save/saveV9.ts';
import { TerrainGrid, type TerrainCell } from '../src/world/terrain/TerrainGrid.ts';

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
