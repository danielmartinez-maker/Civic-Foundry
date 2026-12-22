import test from "node:test";
import assert from "node:assert/strict";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { hydrateCore, serializeCore } from "../src/save/save.ts";
import { LANDFILL_VOLUME } from "../src/simulation/services/ServiceFacilitySystem.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";
import { collectHudMetrics } from "../src/ui/Hud.ts";
import { inspectCell } from "../src/ui/Inspector.ts";
import { ToolController } from "../src/ui/ToolController.ts";
import { mapServiceOverlay } from "../src/rendering/ServiceOverlayLayer.ts";
import {
  locateServiceVehicle,
  serviceLightCommands,
  serviceLightKind,
  serviceLightSample,
  serviceLightTimeFrame,
} from "../src/rendering/ServiceVehicleRenderer.ts";

import { vehicleCommands } from "../src/rendering/VehicleRenderer.ts";
import { AssetRegistry } from "../src/rendering/assets/AssetRegistry.ts";
import { PASS_A_ASSET_MANIFEST } from "../src/rendering/assets/PassAAssetManifest.ts";

function flatTerrain(width = 24, height = 16): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function seededCore(): SimulationCore {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    seed: 77,
    startingFunds: 500_000,
  });
  core.buildRoad(
    Array.from({ length: 18 }, (_, i) => ({ x: i + 2, y: 8 })),
    "collector",
  );
  core.buildings.restore([
    {
      id: "building:home",
      lotId: "lot:home",
      x: 6,
      y: 7,
      zone: "residential",
      definitionId: "residential_fixture",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ]);
  core.population.restore(10);
  core.services.restore(
    [
      { id: "service:1", type: "fire_station", department: "fire", x: 3, y: 7 },
      {
        id: "service:2",
        type: "elementary_school",
        department: "education",
        x: 10,
        y: 7,
      },
    ],
    { fire: 120, education: 80 },
    3,
    0.9,
  );
  core.serviceVehicles.syncFleet(core.services);
  core.serviceAccessByBuilding = Object.freeze({
    "building:home": Object.freeze({
      fire: 0.8,
      police: 0.4,
      healthcare: 0.6,
      education: 0.7,
      garbage: 0.5,
    }),
  });
  core.neighborhoodSnapshot = Object.freeze({
    perBuilding: Object.freeze({
      "building:home": Object.freeze({
        buildingId: "building:home",
        fireSafety: 0.82,
        policeSafety: 0.38,
        healthcareAccess: 0.6,
        educationAccess: 0.7,
        garbageCleanliness: 0.45,
        combinedServiceQuality: 0.61,
        primaryIssue: "police",
      }),
    }),
    citywideServiceQuality: 0.61,
    commercialServiceQuality: 0.415,
  });
  core.educationSnapshot = Object.freeze({
    eligibleStudents: 2,
    reachableStudents: 2,
    enrolledStudents: 2,
    effectiveSeats: 96,
    overcrowdedStudents: 0,
    averageSchoolAccessTicks: 33,
    educationServiceRatio: 0.74,
  });
  core.wasteCollection.restore(
    [
      {
        buildingId: "building:home",
        currentCollectibleWaste: 9,
        wasteGenerationRate: 2,
        lastCollectionTick: 0,
        missedCollectionCount: 1,
      },
    ],
    0,
    0,
    [],
  );
  const jobId = core.serviceDispatch.createJob(
    "fire_response",
    "building:home",
    10,
    0.8,
  );
  core.serviceDispatch.restore(
    [{ ...core.serviceDispatch.getJob(jobId)!, status: "waiting" }],
    2,
  );
  return core;
}

test("HUD mirrors authoritative public-service quality, education, fleet, jobs, and fiscal state", () => {
  const core = seededCore();
  const metrics = collectHudMetrics(core);
  assert.equal(metrics.serviceQuality, 0.61);
  assert.equal(metrics.educationServiceRatio, 0.74);
  assert.equal(
    metrics.activeServiceVehicles,
    core.serviceVehicles
      .listVehicles()
      .filter((vehicle) => vehicle.state !== "unavailable").length,
  );
  assert.equal(metrics.waitingServiceJobs, 1);
  assert.equal(
    metrics.serviceOperatingCost,
    core.services.totalOperatingCost(),
  );
  assert.equal(metrics.serviceFiscalRatio, 0.9);
});

test("building inspector explains service access, quality issue, and detailed waste", () => {
  const core = seededCore();
  const inspection = inspectCell(core, 6, 7);
  assert.equal(inspection.kind, "building");
  assert.ok(inspection.lines.includes("Service quality: 61%"));
  assert.ok(inspection.lines.includes("Primary service issue: police"));
  assert.ok(inspection.lines.includes("Fire access: 80%"));
  assert.ok(inspection.lines.includes("Education access: 70%"));
  assert.ok(inspection.lines.includes("Collectible waste: 9.0"));
});

test("CIV-03 building inspector shows derived fire risk and top factors without mutating state", () => {
  const core = seededCore();
  const incidentsBefore = core.incidents.listIncidents();
  const jobsBefore = core.serviceDispatch.listJobs();
  const risk = core.fireRiskAt("building:home");
  assert.ok(risk);
  const inspection = inspectCell(core, 6, 7);
  const band = `${risk.band[0]!.toUpperCase()}${risk.band.slice(1)}`;
  assert.ok(
    inspection.lines.includes(
      `Fire risk: ${band} (${Math.round(risk.score * 100)}/100) · building age ${risk.ageYears.toFixed(1)} years`,
    ),
  );
  assert.ok(
    inspection.lines.some((line) => line.startsWith("Top fire-risk factors: ")),
  );
  // The inspection queue ranks the only occupied building first.
  assert.deepEqual(
    core.fireInspectionPriorities().map((entry) => entry.buildingId),
    ["building:home"],
  );
  assert.deepEqual(core.incidents.listIncidents(), incidentsBefore);
  assert.deepEqual(core.serviceDispatch.listJobs(), jobsBefore);
});

test("service facility inspector exposes department funding, staffing, capacity, vehicles, jobs, and operating cost", () => {
  const core = seededCore();
  const inspection = inspectCell(core, 3, 7);
  assert.equal(inspection.kind, "service");
  assert.ok(inspection.lines.includes("Department: fire"));
  assert.ok(inspection.lines.includes("Funding: 120%"));
  assert.ok(
    inspection.lines.some((line) => line.startsWith("Effective staffing: ")),
  );
  assert.ok(
    inspection.lines.some((line) =>
      /^Staff origin: \d+ residents, \d+ regional$/.test(line),
    ),
  );
  assert.ok(
    inspection.lines.some((line) => line.startsWith("Effective capacity: ")),
  );
  assert.ok(
    inspection.lines.some((line) => line.startsWith("Active vehicles: ")),
  );
  assert.ok(inspection.lines.some((line) => line.startsWith("Open jobs: ")));
  assert.ok(
    inspection.lines.some((line) => line.startsWith("Operating cost: $")),
  );
});

test("service overlay maps authoritative building scores and always includes a numeric legend", () => {
  const core = seededCore();
  const fire = mapServiceOverlay(core, "fire");
  const quality = mapServiceOverlay(core, "quality");
  assert.equal(fire.cells.length, 1);
  assert.equal(fire.cells[0]?.buildingId, "building:home");
  assert.equal(fire.cells[0]?.value, 0.82);
  assert.match(fire.cells[0]?.label ?? "", /82%/);
  assert.match(fire.legend, /0%/);
  assert.match(fire.legend, /100%/);
  assert.equal(quality.cells[0]?.value, 0.61);
});

test("service build tools invoke typed service placement instead of utility placement", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 500_000,
  });
  core.buildRoad(
    [
      { x: 4, y: 8 },
      { x: 5, y: 8 },
    ],
    "local",
  );
  const tools = new ToolController();
  tools.setTool("service-fire");
  const fire = tools.applyCell(core, 4, 7);
  assert.equal(fire.ok, true);
  assert.equal(core.services.getAt(4, 7)?.type, "fire_station");
  tools.setTool("service-recycling");
  const recycling = tools.applyCell(core, 5, 7);
  assert.equal(recycling.ok, true);
  assert.equal(core.services.getAt(5, 7)?.type, "recycling_center");
});

test("service vehicle render position is derived from its authoritative route progress", () => {
  const core = seededCore();
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const edge = core.transportationGraph.edges.find(
    (candidate) => candidate.from !== candidate.to,
  )!;
  const fireVehicle = core.serviceVehicles
    .listVehicles()
    .find((vehicle) => vehicle.vehicleType === "fire_engine")!;
  core.serviceVehicles.restore([
    {
      ...fireVehicle,
      state: "outbound",
      edgeIds: [edge.id],
      returnEdgeIds: [edge.id],
      currentEdgeIndex: 0,
      edgeProgressTicks: edge.freeFlowTicks / 2,
      currentJobId: "service-job:1",
      currentNodeId: edge.from,
      destinationNodeId: edge.to,
      homeNodeId: edge.from,
    },
  ]);
  const position = locateServiceVehicle(
    core.serviceVehicles.listVehicles()[0]!,
    core.transportationGraph,
    new Map([[edge.id, edge.freeFlowTicks]]),
  );
  const from = core.transportationGraph.getNode(edge.from)!;
  const to = core.transportationGraph.getNode(edge.to)!;
  assert.ok(position);
  assert.equal(position!.x, (from.x + to.x) / 2);
  assert.equal(position!.y, (from.y + to.y) / 2);
});

test("service vehicles stand at the scene and drive home on their way back", () => {
  const core = seededCore();
  const graph = core.transportationGraph;
  graph.rebuildIfNeeded(core.roads);
  const edge = (from: number, to: number) =>
    graph.edges.find(
      (it) => it.from === `n:${from},8` && it.to === `n:${to},8`,
    )!.id;
  const vehicle = {
    ...core.serviceVehicles
      .listVehicles()
      .find(({ vehicleType }) => vehicleType === "fire_engine")!,
    edgeIds: [edge(5, 6), edge(6, 7), edge(7, 8)],
    returnEdgeIds: [edge(8, 7), edge(7, 6), edge(6, 5)],
    currentJobId: "service-job:1",
    destinationNodeId: "n:8,8",
    homeNodeId: "n:5,8",
  };
  const ticks = graph.getEdge(edge(7, 6))!.freeFlowTicks;
  const atScene = {
    ...vehicle,
    state: "servicing" as const,
    currentEdgeIndex: 0,
    edgeProgressTicks: 0,
    currentNodeId: "n:8,8",
  };
  const returning = {
    ...vehicle,
    state: "returning" as const,
    currentEdgeIndex: 1,
    edgeProgressTicks: ticks / 2,
    currentNodeId: "n:7,8",
  };
  const travelTicks = new Map<string, number>();
  assert.deepEqual(locateServiceVehicle(atScene, graph, travelTicks), {
    x: 8,
    y: 8,
  });
  assert.deepEqual(locateServiceVehicle(returning, graph, travelTicks), {
    x: 6.5,
    y: 8,
  });

  const assets = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const sprite = (state: typeof atScene | typeof returning) => {
    core.serviceVehicles.restore([state]);
    return vehicleCommands(core, assets, 0).find(({ key }) =>
      key.startsWith("service:"),
    )!;
  };
  const arrived = sprite(atScene);
  assert.equal(arrived.approach, undefined);
  assert.match(arrived.assetId, /_o0$/, "it still faces the way it came");
  const home = sprite(returning);
  assert.equal(home.approach?.node, "n:6,8");
  assert.match(home.assetId, /_o2$/, "it faces the way it drives");
});

test("healthcare inspector exposes the aged citywide ambulance queue without mutating it", () => {
  const core = seededCore();
  assert.equal(core.placeServiceFacility("clinic", 15, 7).ok, true);
  core.clock.restore(300, 0);
  core.serviceDispatch.createJob("medical_response", "building:home", 0, 0.15);
  core.serviceDispatch.createJob("medical_response", "building:home", 299, 1);
  const before = core.serviceDispatch.listJobs();
  const inspection = inspectCell(core, 15, 7);
  assert.equal(inspection.kind, "service");
  assert.ok(
    inspection.lines.includes(
      "Ambulance triage citywide: 100/100 priority after 300 ticks waiting.",
    ),
  );
  assert.ok(
    inspection.lines.includes(
      "Older calls gain priority. Dispatch still needs a free ambulance and a road route.",
    ),
  );
  assert.deepEqual(core.serviceDispatch.listJobs(), before);
  assert.doesNotMatch(
    inspectCell(core, 3, 7).lines.join(" "),
    /Ambulance triage/,
  );
});

test("CIV-02 inspector shows real renewal quotes and reasons without mutating city state", () => {
  const core = seededCore();
  core.civicInstitutions.syncFacilities();
  const before = core.civicInstitutions.snapshot();
  core.civicInstitutions.restore({
    ...before,
    facilities: before.facilities.map((row) =>
      row.facilityId === "service:1"
        ? { ...row, staff: 12, condition: 60, fleetCondition: 30 }
        : row,
    ),
  });
  core.treasury.tryDebit(
    core.treasury.balance - 5_000,
    "fixture: reserve other spending",
  );
  const snapshot = core.civicInstitutions.snapshot();
  const inspection = inspectCell(core, 3, 7);
  const [building, fleet] = inspection.renewals ?? [];
  assert.equal(inspection.kind, "service");
  assert.equal(building?.asset, "building");
  assert.equal(building?.eligible, true);
  assert.equal(building?.affordable, true);
  assert.equal(fleet?.asset, "fleet");
  assert.equal(fleet?.eligible, true);
  assert.equal(fleet?.affordable, false);
  assert.equal(
    inspectCell(core, 10, 7).renewals?.length,
    1,
    "a school cannot replace a nonexistent fleet",
  );
  assert.equal(
    inspectCell(core, 5, 8).renewals,
    undefined,
    "roads do not advertise service procurement",
  );
  assert.deepEqual(core.civicInstitutions.snapshot(), snapshot);
  assert.equal(core.treasury.balance, 5_000);
});

test("municipal lamps follow dispatch and never report a returning responder as outbound", () => {
  assert.equal(serviceLightKind("ambulance", "outbound"), "red-white");
  assert.equal(serviceLightKind("patrol_car", "servicing"), "red-blue");
  assert.equal(serviceLightKind("fire_engine", "outbound"), "red-white");
  assert.equal(serviceLightKind("fire_engine", "servicing"), "red-white");
  assert.equal(serviceLightKind("fire_engine", "returning"), undefined);
  assert.equal(serviceLightKind("garbage_truck", "outbound"), undefined);
  assert.equal(serviceLightKind("garbage_truck", "servicing"), "amber");
  assert.equal(serviceLightKind("ambulance", "returning"), undefined);
  assert.equal(serviceLightKind("patrol_car", "recovering"), undefined);
});

test("municipal lamp playback retimes the original 24 fps cycle to 60 Hz without accelerating it", () => {
  assert.equal(serviceLightTimeFrame(0), 0);
  assert.equal(serviceLightTimeFrame(1000 / 60 + 0.001), 1);
  assert.equal(serviceLightTimeFrame(1000 / 6 + 0.001), 10);
  assert.equal(serviceLightTimeFrame((1000 * 2) / 3 + 0.001), 0);
  assert.equal(serviceLightTimeFrame(NaN), 0);
  assert.deepEqual(
    serviceLightSample("red-blue", 0),
    serviceLightSample("red-blue", 40),
  );
  assert.notDeepEqual(
    serviceLightSample("red-blue", 0),
    serviceLightSample("red-blue", 10),
  );
  assert.notDeepEqual(
    serviceLightSample("red-blue", 0),
    serviceLightSample("red-blue", 1),
    "render cadence is 60 Hz",
  );
  assert.deepEqual(
    serviceLightSample("amber", -1),
    serviceLightSample("amber", -1),
    "reduced-motion marker is stable",
  );
  assert.ok(
    serviceLightSample("red-white", 15).every(
      (q) => q.alpha >= 0.15 && q.alpha <= 0.85,
    ),
  );
});

test("authoritative service state publishes animation cues for both renderer paths", () => {
  const core = seededCore();
  core.transportationGraph.rebuildIfNeeded(core.roads);
  const edge = core.transportationGraph.edges.find((v) => v.from !== v.to)!;
  const fireVehicle = core.serviceVehicles
    .listVehicles()
    .find((v) => v.vehicleType === "fire_engine")!;
  const path = {
    ...fireVehicle,
    edgeIds: [edge.id],
    returnEdgeIds: [edge.id],
    currentEdgeIndex: 0,
    edgeProgressTicks: 0,
    currentNodeId: edge.from,
    destinationNodeId: edge.to,
    homeNodeId: edge.from,
    currentJobId: "service-job:1",
  };
  const assets = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  for (const vehicleType of ["ambulance", "fire_engine"] as const)
    for (const state of ["outbound", "servicing", "returning"] as const) {
      core.serviceVehicles.restore([{ ...path, vehicleType, state }]);
      const before = core.serviceVehicles.listVehicles();
      const sprites = vehicleCommands(core, assets, 0).filter((sprite) =>
        sprite.key.startsWith("service:"),
      );
      assert.equal(sprites.length, 1);
      assert.deepEqual(
        sprites[0]?.approach,
        state === "servicing"
          ? undefined
          : {
              node: edge.to,
              ticks: edge.freeFlowTicks / 2,
              heading: sprites[0]?.approach?.heading,
            },
      );
      if (state === "outbound") {
        const rotated = vehicleCommands(core, assets, 1).find(
          (s) => s.key === sprites[0]?.key,
        );
        assert.equal(rotated?.approach?.node, edge.to);
        assert.notEqual(
          rotated?.approach?.heading,
          sprites[0]?.approach?.heading,
        );
      }
      assert.equal(
        serviceLightCommands(core.serviceVehicles.listVehicles()).get(
          sprites[0]?.key ?? "",
        ),
        state === "returning" ? undefined : "red-white",
      );
      assert.deepEqual(core.serviceVehicles.listVehicles(), before);
    }
});

test("CIV-05 derives exact closure blockers and other-depot headroom without changing saves", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 1_000_000,
  });
  assert.ok(
    core.buildRoad(
      Array.from({ length: 12 }, (_, i) => ({ x: i + 2, y: 8 })),
      "collector",
    ).ok,
  );
  assert.ok(core.placeServiceFacility("landfill", 4, 7).ok);
  assert.ok(core.placeServiceFacility("landfill", 5, 7).ok);
  assert.ok(core.placeServiceFacility("landfill", 6, 7).ok);
  assert.ok(core.placeServiceFacility("recycling_center", 7, 7).ok);
  assert.ok(core.placeUtility("landfill", 8, 7).ok);
  const [a, b, full, recycling] = core.services.listFacilities();
  assert.ok(a && b && full && recycling);
  const initial = core.civicInstitutions.snapshot();
  core.civicInstitutions.restore({
    ...initial,
    waste: {
      facilities: [
        { facilityId: recycling.id, intake: 0, residue: 100, landfillUsed: 0 },
        {
          facilityId: full.id,
          intake: 5,
          residue: 0,
          landfillUsed: LANDFILL_VOLUME,
        },
        {
          facilityId: b.id,
          intake: 10,
          residue: 0,
          landfillUsed: LANDFILL_VOLUME - 30,
        },
        { facilityId: a.id, intake: 20, residue: 0, landfillUsed: 100 },
      ],
      recycled: 0,
      landfilled: LANDFILL_VOLUME * 2 + 70,
    },
  });
  const before = serializeCore(core);
  const rows = core.civicInstitutions.landfillClosureReadiness();
  assert.deepEqual(
    rows.map((row) => row.facilityId),
    [a.id, b.id, full.id],
  );
  assert.deepEqual(rows[0], {
    facilityId: a.id,
    x: 4,
    y: 7,
    queued: 20,
    deposited: 100,
    capacity: LANDFILL_VOLUME,
    alternateHeadroom: 20,
    blockers: ["queued-waste", "deposited-waste", "replacement-headroom"],
  });
  assert.deepEqual(rows[1]?.blockers, ["queued-waste", "deposited-waste"]);
  assert.equal(rows[2]?.deposited, LANDFILL_VOLUME);
  assert.equal(rows[2]?.alternateHeadroom, LANDFILL_VOLUME - 100);
  const overlay = mapServiceOverlay(core, "landfill-readiness");
  assert.deepEqual(
    overlay.cells.map((cell) => cell.facilityId),
    [a.id, b.id, full.id],
  );
  assert.match(
    overlay.legend,
    /\(4, 7\).*20 queued.*100\/150000 deposited.*20 spare elsewhere/i,
  );
  assert.match(overlay.legend, /not a closure approval/i);
  assert.deepEqual(
    hydrateCore(
      structuredClone(before),
    ).civicInstitutions.landfillClosureReadiness(),
    rows,
  );
  assert.deepEqual(serializeCore(core), before);
});

test("CIV-05 distinguishes no city depot, no replacement room, and no modeled storage blocker", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 500_000,
  });
  assert.ok(
    core.buildRoad(
      [
        { x: 3, y: 8 },
        { x: 4, y: 8 },
        { x: 5, y: 8 },
      ],
      "local",
    ).ok,
  );
  assert.ok(core.placeUtility("landfill", 3, 7).ok);
  assert.deepEqual(core.civicInstitutions.landfillClosureReadiness(), []);
  assert.match(
    mapServiceOverlay(core, "landfill-readiness").legend,
    /no civic waste depots/i,
  );
  assert.ok(core.placeServiceFacility("landfill", 4, 7).ok);
  const one = core.civicInstitutions.landfillClosureReadiness()[0];
  assert.equal(one?.alternateHeadroom, 0);
  assert.deepEqual(one?.blockers, ["replacement-headroom"]);
  assert.ok(core.placeServiceFacility("landfill", 5, 7).ok);
  const ready = core.civicInstitutions.landfillClosureReadiness();
  assert.equal(ready.length, 2);
  assert.ok(
    ready.every(
      (site) =>
        site.alternateHeadroom === LANDFILL_VOLUME &&
        site.blockers.length === 0,
    ),
  );
  assert.match(
    mapServiceOverlay(core, "landfill-readiness").legend,
    /no modeled storage blocker/i,
  );
});

test("CIV-02 district presentation labels measured zero distinctly from no measured load", async () => {
  const { describeServiceDistrict } = await import("../src/ui/Inspector.ts");
  const core = new SimulationCore({ terrain: flatTerrain(), seed: 83 });
  const [empty] = core.serviceDistrictReports();
  assert.ok(empty);
  assert.ok(
    describeServiceDistrict(empty)[1]?.includes("Fire: no measured load"),
  );
  core.buildings.restore([
    {
      id: "district-home",
      lotId: "lot:district-home",
      x: 4,
      y: 4,
      zone: "residential",
      definitionId: "residential_fixture",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ]);
  core.step(10);
  const [measured] = core.serviceDistrictReports();
  assert.ok(measured);
  assert.ok(
    describeServiceDistrict(measured)[1]?.includes("Fire: 0% measured access"),
  );
  assert.ok(describeServiceDistrict(measured)[1]?.includes("0 facilities"));
  assert.ok(
    describeServiceDistrict(measured)[1]?.includes("0 from other districts"),
  );
});
