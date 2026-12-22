import type { SimulationCore } from "../simulation/core/SimulationCore.ts";
import {
  hydrateCore as hydrateCoreV4,
  serializeCore as serializeCoreV4,
} from "./saveLegacy.ts";
import { hydrateCoreV5, serializeCoreV5 } from "./saveV5.ts";
import { hydrateCoreV6, serializeCoreV6 } from "./saveV6.ts";
import { hydrateCoreV7, serializeCoreV7, type SaveV7 } from "./saveV7.ts";
import { hydrateCoreV8, serializeCoreV8 } from "./saveV8.ts";
import { hydrateCoreV9, serializeCoreV9 } from "./saveV9.ts";
import {
  hydrateCoreV10,
  serializeCoreV10,
  hydrateCoreV11,
  serializeCoreV11,
  hydrateCoreV12,
  serializeCoreV12,
  hydrateCoreV13,
  serializeCoreV13,
  hydrateCoreV14,
  serializeCoreV14,
  hydrateCoreV15,
  serializeCoreV15,
  hydrateCoreV16,
  serializeCoreV16,
  hydrateCoreV17,
  serializeCoreV17,
  hydrateCoreV18,
  serializeCoreV18,
  hydrateCoreV19,
  serializeCoreV19,
  hydrateCoreV20,
  serializeCoreV20,
  hydrateCoreV21,
  serializeCoreV21,
  hydrateCoreV22,
  serializeCoreV22,
  hydrateCoreV23,
  serializeCoreV23,
  hydrateCoreV24,
  serializeCoreV24,
  hydrateCoreV25,
  serializeCoreV25,
  hydrateCoreV26,
  serializeCoreV26,
  hydrateCoreV27,
  serializeCoreV27,
  hydrateCoreV28,
  serializeCoreV28,
  hydrateCoreV29,
  hydrateCoreV30,
  hydrateCoreV31,
  hydrateCoreV32,
  hydrateCoreV33,
  serializeCoreV29,
  serializeCoreV30,
  serializeCoreV31,
  serializeCoreV32,
  serializeCoreV33,
  type SaveV29,
  type SaveV30,
  type SaveV34,
  serializeCoreV34,
  hydrateCoreV34,
} from "./saveV9.ts";

export type { SaveTrafficVehicle, SaveV3, SaveV4 } from "./saveLegacy.ts";
export type { SaveV5 } from "./saveV5.ts";
export type { SaveV6 } from "./saveV6.ts";
export type { SaveV7 } from "./saveV7.ts";
export type { SaveV8 } from "./saveV8.ts";
export type { SaveV9 } from "./saveV9.ts";
export type {
  SaveV10,
  SaveV11,
  SaveV12,
  SaveV13,
  SaveV14,
  SaveV15,
  SaveV16,
  SaveV17,
  SaveV18,
  SaveV19,
  SaveV20,
  SaveV21,
  SaveV22,
  SaveV23,
  SaveV24,
  SaveV25,
  SaveV26,
  SaveV27,
  SaveV28,
  SaveV29,
  SaveV30,
  SaveV31,
  SaveV32,
  SaveV33,
  SaveV34,
} from "./saveV9.ts";
export {
  hydrateCoreV4,
  serializeCoreV4,
  hydrateCoreV5,
  serializeCoreV5,
  hydrateCoreV6,
  serializeCoreV6,
  hydrateCoreV7,
  serializeCoreV7,
  hydrateCoreV8,
  serializeCoreV8,
  hydrateCoreV9,
  serializeCoreV9,
  hydrateCoreV10,
  serializeCoreV10,
  hydrateCoreV11,
  serializeCoreV11,
  hydrateCoreV12,
  serializeCoreV12,
  hydrateCoreV13,
  serializeCoreV13,
  hydrateCoreV14,
  hydrateCoreV15,
  hydrateCoreV16,
  hydrateCoreV17,
  hydrateCoreV18,
  hydrateCoreV19,
  hydrateCoreV20,
  hydrateCoreV21,
  hydrateCoreV22,
  hydrateCoreV23,
  hydrateCoreV24,
  hydrateCoreV25,
  hydrateCoreV26,
  hydrateCoreV27,
  hydrateCoreV28,
  hydrateCoreV29,
  hydrateCoreV30,
  hydrateCoreV31,
  serializeCoreV14,
  serializeCoreV15,
  serializeCoreV16,
  serializeCoreV17,
  serializeCoreV18,
  serializeCoreV19,
  serializeCoreV20,
  serializeCoreV21,
  serializeCoreV22,
  serializeCoreV23,
  serializeCoreV24,
  serializeCoreV25,
  serializeCoreV26,
  serializeCoreV27,
  serializeCoreV28,
  serializeCoreV29,
  serializeCoreV30,
  serializeCoreV31,
  serializeCoreV32,
  serializeCoreV33,
  hydrateCoreV32,
  hydrateCoreV33,
  serializeCoreV34,
  hydrateCoreV34,
};

/** Matches package.json; `policy:check` enforces it. Raised only for a release. */
export const GAME_VERSION = "0.35.0";
export const SAVE_FORMAT = 1;

/**
 * The live save envelope. `savedWith` is for support only; loading ignores it.
 * See docs/SAVE_FORMAT.md for when `saveFormat` may go up.
 */
export type SaveFormat1 = Omit<SaveV34, "saveVersion" | "gameVersion"> &
  Readonly<{ saveFormat: typeof SAVE_FORMAT; savedWith: string }>;

export function serializeCore(core: SimulationCore): SaveFormat1 {
  const {
    saveVersion: _saveVersion,
    gameVersion: _gameVersion,
    ...city
  } = serializeLegacyCore(core);
  return Object.freeze({
    saveFormat: SAVE_FORMAT,
    savedWith: GAME_VERSION,
    ...city,
  });
}

/** The last V-numbered envelope, whose city data format 1 carries unchanged. */
export function serializeLegacyCore(core: SimulationCore): SaveV34 {
  const sanitizedV7 = sanitizePausedServiceState(serializeCoreV7(core), core);
  const v8 = serializeCoreV8(core, sanitizedV7);
  const v9 = serializeCoreV9(core, v8);
  const v10 = serializeCoreV10(core, v9);
  const v11 = serializeCoreV11(core, v10);
  const v12 = serializeCoreV12(core, v11);
  const v13 = serializeCoreV13(core, v12);
  const v14 = serializeCoreV14(core, v13);
  const v15 = serializeCoreV15(core, v14);
  const v16 = serializeCoreV16(core, v15);
  const v17 = serializeCoreV17(core, v16);
  const v18 = serializeCoreV18(core, v17);
  const v19 = serializeCoreV19(core, v18);
  const v20 = serializeCoreV20(core, v19);
  const v21 = serializeCoreV21(core, v20);
  const v22 = serializeCoreV22(core, v21);
  const v23 = serializeCoreV23(core, v22);
  const v24 = serializeCoreV24(core, v23);
  const v25 = serializeCoreV25(core, v24);
  const v26 = serializeCoreV26(core, v25);
  const v27 = serializeCoreV27(core, v26);
  const v28 = serializeCoreV28(core, v27);
  return serializeCoreV34(
    core,
    serializeCoreV33(
      core,
      serializeCoreV32(
        core,
        serializeCoreV31(
          core,
          serializeCoreV30(core, serializeCoreV29(core, v28)),
        ),
      ),
    ),
  );
}

export function hydrateCore(input: unknown): SimulationCore {
  if (
    typeof input !== "object" ||
    input === null ||
    !Object.hasOwn(input, "saveFormat")
  )
    return hydrateCoreV34(input);
  const {
    saveFormat,
    savedWith: _savedWith,
    ...city
  } = input as Record<string, unknown>;
  if (Object.hasOwn(city, "saveVersion") || Object.hasOwn(city, "gameVersion"))
    throw new Error("This save has both old and new save markers.");
  if (
    typeof saveFormat !== "number" ||
    !Number.isSafeInteger(saveFormat) ||
    saveFormat < 1
  )
    throw new Error("This city has an invalid save format.");
  if (saveFormat > SAVE_FORMAT)
    throw new Error("This city was saved by a newer version of Civic Foundry.");
  return hydrateCoreV34({
    ...city,
    saveVersion: 34,
    gameVersion: "0.34.0-alternate-feeder-isolation",
  });
}

function sanitizePausedServiceState(
  save: SaveV7,
  core: SimulationCore,
): SaveV7 {
  const buildingIds = new Set(
    core.buildings.list().map((building) => building.id),
  );
  const orphanJobIds = new Set(
    save.services.jobs
      .filter((job) => !buildingIds.has(job.targetBuildingId))
      .map((job) => job.id),
  );
  const resetVehicleIds = new Set(
    save.services.vehicles
      .filter(
        (vehicle) =>
          vehicle.currentJobId !== null &&
          orphanJobIds.has(vehicle.currentJobId),
      )
      .map((vehicle) => vehicle.id),
  );

  let recoveredCargo = 0;
  const jobCargo = save.services.waste.jobCargo.filter(([jobId, cargo]) => {
    if (!orphanJobIds.has(jobId)) return true;
    recoveredCargo += Math.max(0, cargo);
    return false;
  });

  const vehicles = save.services.vehicles.map((vehicle) => {
    if (!vehicle.currentJobId || !orphanJobIds.has(vehicle.currentJobId))
      return vehicle;
    const { queuedNodeId: _queuedNodeId, ...rest } = vehicle;
    return {
      ...rest,
      currentJobId: null,
      edgeIds: [],
      returnEdgeIds: [],
      currentEdgeIndex: 0,
      edgeProgressTicks: 0,
      currentSpeed: 0,
      state: "idle" as const,
      accumulatedDelayTicks: 0,
      currentNodeId: vehicle.homeNodeId,
      destinationNodeId: null,
      serviceRemainingTicks: 0,
    };
  });

  const intersections = Object.fromEntries(
    Object.entries(save.intersections)
      .map(([nodeId, approaches]) => [
        nodeId,
        approaches
          .map((approach) => ({
            incomingEdgeId: approach.incomingEdgeId,
            entries: approach.entries
              .filter((entry) => !resetVehicleIds.has(entry.vehicleId))
              .map((entry) => ({ ...entry })),
          }))
          .filter((approach) => approach.entries.length > 0),
      ])
      .filter(
        ([, approaches]) => (approaches as readonly unknown[]).length > 0,
      ),
  );

  const filterBuildingRecord = <T>(
    record: Readonly<Record<string, T>>,
  ): Record<string, T> =>
    Object.fromEntries(
      Object.entries(record).filter(([buildingId]) =>
        buildingIds.has(buildingId),
      ),
    );

  return {
    ...save,
    intersections,
    services: {
      ...save.services,
      jobs: save.services.jobs.filter((job) => !orphanJobIds.has(job.id)),
      vehicles,
      incidents: save.services.incidents.filter(
        (incident) =>
          buildingIds.has(incident.targetBuildingId) &&
          !orphanJobIds.has(incident.serviceJobId),
      ),
      waste: {
        ...save.services.waste,
        buildings: save.services.waste.buildings.filter((state) =>
          buildingIds.has(state.buildingId),
        ),
        processingQueue: save.services.waste.processingQueue + recoveredCargo,
        jobCargo,
        jobAssignments: save.services.waste.jobAssignments.filter(
          ([buildingId, jobId]) =>
            buildingIds.has(buildingId) && !orphanJobIds.has(jobId),
        ),
      },
    },
    serviceCached: {
      ...save.serviceCached,
      demand: {
        ...save.serviceCached.demand,
        perBuilding: filterBuildingRecord(
          save.serviceCached.demand.perBuilding,
        ),
      },
      neighborhood: {
        ...save.serviceCached.neighborhood,
        perBuilding: filterBuildingRecord(
          save.serviceCached.neighborhood.perBuilding,
        ),
      },
      accessByBuilding: filterBuildingRecord(
        save.serviceCached.accessByBuilding,
      ),
    },
  };
}
