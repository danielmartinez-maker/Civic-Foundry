import type { SimulationCore as SimulationCoreBase } from "./SimulationCoreBase.ts";
import type { Parcel } from "../../world/cadastre/CadastralTypes.ts";
import type { ZoneType } from "./types.ts";

function legacyZoneForParcel(parcel: Parcel): ZoneType | undefined {
  const zone = parcel.zoningDistrictId;
  return zone === "residential" ||
    zone === "commercial" ||
    zone === "industrial"
    ? zone
    : undefined;
}

export function captureAuthoritativeTransactionCheckpoint(
  core: SimulationCoreBase,
) {
  const waste = core.wasteCollection.snapshot();
  return Object.freeze({
    worldTerrain: core.world.captureTerrainCheckpoint(),
    terrainProjection: core.terrain.captureCheckpoint(),
    randomState: core.random.getState(),
    treasury: Object.freeze({
      balance: core.treasury.balance,
      transactions: core.treasury.transactions.map((tx) => ({ ...tx })),
    }),
    roads: Object.freeze({
      revision: core.roads.revision,
      cells: core.roads.list(),
    }),
    zoning: core.zoning.list(),
    parcelAssignments: core.zoning.listParcelAssignments(),
    cadastre: core.cadastre.snapshot(),
    buildings: core.buildings.list(),
    buildingsV2: core.buildings.listV2(),
    propertyMarket: core.propertyMarket.snapshot(),
    population: core.population.population,
    taxRates: core.taxes.getRates(),
    utilities: Object.freeze({
      isolatedAlternatePlantIds:
        core.utilities.alternatePowerIsolationSnapshot(),
      facilities: core.utilities.listFacilities(),
      nextId: core.utilities.getNextId(),
    }),
    garbageBacklog: core.garbage.snapshotBacklog(),
    economy: { ...core.economy.lastSettlement },
    employmentSnapshot: { ...core.employmentSnapshot },
    utilitySnapshot: structuredClone(core.utilitySnapshot),
    garbageSnapshot: { ...core.garbageSnapshot },
    demandSnapshot: { ...core.demandSnapshot },
    taxRevenue: { ...core.taxRevenue },
    economySnapshot: { ...core.economySnapshot },
    tripGeneration: Object.freeze({
      rngState: core.tripGeneration.getRandomState(),
      nextTripId: core.tripGeneration.getNextTripId(),
    }),
    traffic: core.traffic.snapshotState(),
    intersections: core.intersections.snapshot(),
    services: Object.freeze({
      facilities: core.services.listFacilities(),
      funding: core.services.fundingSnapshot(),
      fiscalPaymentRatio: core.services.getFiscalPaymentRatio(),
      nextFacilityId: core.services.getNextId(),
      jobs: core.serviceDispatch.checkpointJobs(),
      nextJobId: core.serviceDispatch.getNextJobId(),
      vehicles: core.serviceVehicles.listVehicles(),
      incidents: core.incidents.checkpointIncidents(),
      incidentOutcomes: core.incidents.snapshotOutcomes(),
      incidentRngState: core.incidents.getRandomState(),
      nextIncidentId: core.incidents.getNextIncidentId(),
      waste: Object.freeze({
        buildings: waste.buildings.map((item) => ({ ...item })),
        processingQueue: waste.processingQueue,
        processedTotal: waste.processedTotal,
        jobCargo: waste.jobCargo.map(([id, value]) => [id, value] as const),
        jobAssignments: waste.jobAssignments.map(
          ([buildingId, jobId]) => [buildingId, jobId] as const,
        ),
      }),
    }),
    serviceDemandSnapshot: structuredClone(core.serviceDemandSnapshot),
    educationSnapshot: { ...core.educationSnapshot },
    neighborhoodSnapshot: structuredClone(core.neighborhoodSnapshot),
    serviceAccessByBuilding: structuredClone(core.serviceAccessByBuilding),
    lastServiceGeneratedWaste: core.lastServiceGeneratedWaste,
    transit: core.transit.snapshot(),
    crossings: core.mobility.crossingWindows(),
    mobility: core.mobility.snapshotState(),
    mobilitySnapshot: structuredClone(core.mobilitySnapshot),
    economyDomain: core.economyDomain.snapshotState(),
    developerMarket: core.developerMarket.snapshotState(),
    developmentPolicy: core.developmentPolicySnapshot,
    housingRelocation: core.housingRelocation.snapshotState(),
    transportation3R: {
      intersections: core.transportation3R.intersections.snapshot(),
      dynamicRouting: core.transportation3R.dynamicRouting.snapshot(),
      incidents: core.transportation3R.incidents.snapshot(),
      parking: core.transportation3R.parking.snapshot(),
      pavement: core.transportation3R.pavementSnapshot(),
      privateCarLeftTurnBans:
        core.transportation3R.privateCarLeftTurnSnapshot(),
    },
    civicInstitutions: core.civicInstitutions.snapshot(),
    civicResidentStaff: core.civicInstitutions.residentStaffSnapshot(),
    transitFleet: core.transitFleet.snapshot(),
    firmAccounts: core.firmAccounts.snapshot(),
    skilledLabor: core.skilledLabor.snapshotDerived(),
    unemploymentDuration: core.unemploymentDuration.snapshot(),
    supplierChoice: core.supplierChoice.snapshotDerived(),
    realEstate: core.realEstate.snapshot(),
    propertyMarkets: core.propertyMarkets.snapshot(),
    mortgages: core.mortgages.snapshot(),
    developmentFinance: core.developmentFinance.snapshot(),
    planning: core.planning.snapshot(),
    redevelopmentSafeguards: core.redevelopmentSafeguards.snapshot(),
    waterSupply: core.waterSupply.snapshot(),
    wastewater: core.wastewater.snapshot(),
    households: core.households.snapshot(),
    householdLifeCycle: core.households.lifeCycleSnapshot(),
  });
}

export type AuthoritativeTransactionCheckpoint = ReturnType<
  typeof captureAuthoritativeTransactionCheckpoint
>;

export function restoreAuthoritativeTransactionCheckpoint(
  core: SimulationCoreBase,
  checkpoint: AuthoritativeTransactionCheckpoint,
): void {
  core.world.restoreTerrainCheckpoint(checkpoint.worldTerrain);
  core.terrain.restoreCheckpoint(checkpoint.terrainProjection);
  core.random.setState(checkpoint.randomState);
  core.treasury.restore(
    checkpoint.treasury.balance,
    checkpoint.treasury.transactions,
  );
  core.roads.restore(checkpoint.roads.cells, checkpoint.roads.revision);
  core.zoning.restore(checkpoint.zoning);
  core.cadastre.replaceSnapshot(checkpoint.cadastre);
  core.lots.rebuildFromCadastre(core.cadastre, legacyZoneForParcel);
  core.zoning.restoreParcelAssignments(checkpoint.parcelAssignments);
  core.buildings.restore(checkpoint.buildings);
  core.buildings.restoreV2(checkpoint.buildingsV2);
  const historicalParcelIds = new Set(
    core.cadastre.listLineage().flatMap((event) => event.sourceParcelIds),
  );
  core.propertyMarket.restore(checkpoint.propertyMarket, {
    isHistoricalParcelId: (parcelId) => historicalParcelIds.has(parcelId),
  });
  core.population.restore(checkpoint.population);
  core.taxes.restoreRates(checkpoint.taxRates);
  core.utilities.restore(
    checkpoint.utilities.facilities,
    checkpoint.utilities.nextId,
  );
  core.utilities.restoreAlternatePowerIsolation(
    checkpoint.utilities.isolatedAlternatePlantIds,
  );
  core.garbage.restoreBacklog(checkpoint.garbageBacklog);
  core.economy.restore(checkpoint.economy);
  core.employmentSnapshot = { ...checkpoint.employmentSnapshot };
  core.utilitySnapshot = structuredClone(checkpoint.utilitySnapshot);
  core.waterSupply.restore(
    checkpoint.waterSupply,
    core.utilities.listFacilities(),
  );
  core.wastewater.restore(
    checkpoint.wastewater,
    core.utilities.listFacilities(),
  );
  core.garbageSnapshot = { ...checkpoint.garbageSnapshot };
  core.demandSnapshot = { ...checkpoint.demandSnapshot };
  core.taxRevenue = { ...checkpoint.taxRevenue };
  core.economySnapshot = { ...checkpoint.economySnapshot };
  core.transportationGraph.rebuildIfNeeded(core.roads);
  core.tripGeneration.restoreRandomState(
    checkpoint.tripGeneration.rngState,
    checkpoint.tripGeneration.nextTripId,
  );
  core.traffic.restoreState(checkpoint.traffic);
  core.intersections.restore(checkpoint.intersections);
  core.services.restore(
    checkpoint.services.facilities,
    checkpoint.services.funding,
    checkpoint.services.nextFacilityId,
    checkpoint.services.fiscalPaymentRatio,
  );
  core.serviceDispatch.restoreCheckpointJobs(
    checkpoint.services.jobs,
    checkpoint.services.nextJobId,
  );
  core.serviceVehicles.restore(checkpoint.services.vehicles);
  core.civicInstitutions.restore(checkpoint.civicInstitutions);
  core.civicInstitutions.restoreResidentStaff(checkpoint.civicResidentStaff);
  core.transportation3R.refreshNetwork(core.roads, core.transportationGraph);
  core.transportation3R.incidents.restore(
    checkpoint.transportation3R.incidents,
  );
  core.transportation3R.parking.restore(checkpoint.transportation3R.parking);
  core.transportation3R.restorePavement(checkpoint.transportation3R.pavement);
  core.transportation3R.restorePrivateCarLeftTurns(
    checkpoint.transportation3R.privateCarLeftTurnBans,
    core.roads,
    core.transportationGraph,
  );
  core.transportation3R.dynamicRouting.restore(
    checkpoint.transportation3R.dynamicRouting,
  );
  core.transportation3R.intersections.restore(
    checkpoint.transportation3R.intersections,
  );
  core.incidents.restoreCheckpointIncidents(
    checkpoint.services.incidents,
    checkpoint.services.incidentOutcomes,
    checkpoint.services.incidentRngState,
    checkpoint.services.nextIncidentId,
  );
  core.wasteCollection.restore(
    checkpoint.services.waste.buildings,
    checkpoint.services.waste.processingQueue,
    checkpoint.services.waste.processedTotal,
    checkpoint.services.waste.jobCargo,
    checkpoint.services.waste.jobAssignments,
  );
  core.serviceDemandSnapshot = structuredClone(
    checkpoint.serviceDemandSnapshot,
  );
  core.educationSnapshot = { ...checkpoint.educationSnapshot };
  core.neighborhoodSnapshot = structuredClone(checkpoint.neighborhoodSnapshot);
  core.serviceAccessByBuilding = structuredClone(
    checkpoint.serviceAccessByBuilding,
  );
  core.lastServiceGeneratedWaste = checkpoint.lastServiceGeneratedWaste;
  core.transit.restore(checkpoint.transit);
  core.mobility.restoreState(checkpoint.mobility);
  core.mobility.restoreCrossings(
    checkpoint.crossings,
    core.transportationGraph,
    0,
  );
  core.transitFleet.restore(checkpoint.transitFleet);
  core.mobilitySnapshot = structuredClone(checkpoint.mobilitySnapshot);
  core.economyDomain.restoreState(checkpoint.economyDomain);
  core.economyDomain.restoreDerivedContext(core.buildings.occupied());
  core.firmAccounts.restore(checkpoint.firmAccounts);
  core.skilledLabor.restoreDerived(checkpoint.skilledLabor);
  core.unemploymentDuration.restore(
    checkpoint.unemploymentDuration,
    Number.MAX_SAFE_INTEGER,
  );
  core.supplierChoice.restoreDerived(checkpoint.supplierChoice);
  core.realEstate.restore(checkpoint.realEstate);
  core.propertyMarkets.restore(checkpoint.propertyMarkets);
  core.mortgages.restore(checkpoint.mortgages);
  core.developmentFinance.restore(checkpoint.developmentFinance);
  core.planning.restore(checkpoint.planning);
  core.redevelopmentSafeguards.restore(checkpoint.redevelopmentSafeguards);
  core.developerMarket.restoreState(checkpoint.developerMarket);
  core.setDevelopmentPolicy(checkpoint.developmentPolicy);
  core.restoreHousingState(checkpoint.housingRelocation);
  // Restored last, after the policy and housing restores above: those live-core
  // entry points reconcile households to the placements they restore as a side
  // effect, and this restore must land the captured cohorts exactly.
  core.households.restore(checkpoint.households);
  core.households.restoreLifeCycle(checkpoint.householdLifeCycle);

  const loads: Record<string, number> = { ...core.serviceVehicles.edgeLoads() };
  for (const [edgeId, load] of Object.entries(
    core.mobility.vehicles.edgeLoads(),
  ))
    loads[edgeId] = (loads[edgeId] ?? 0) + load;
  for (const [edgeId, load] of Object.entries(
    core.economyDomain.freightVehicles.edgeLoads(),
  ))
    loads[edgeId] = (loads[edgeId] ?? 0) + load;
  core.traffic.refreshMetrics(core.transportationGraph, loads);
  core.trafficSnapshot = core.trafficAnalytics.evaluate(
    core.traffic.edgeMetrics,
    core.traffic.recentOutcomes,
    core.traffic.activeVehicles.length,
  );
}
