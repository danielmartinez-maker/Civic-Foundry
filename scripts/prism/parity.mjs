/** Checks that Rust and TypeScript worlds and floods agree on every bit. */
import { Graphics, ParticleContainer, Sprite, Texture } from "pixi.js";
import assert from "node:assert/strict";
import { checkOperatingCredit } from "./credit-test.mjs";

import {
  hydrateCore,
  serializeCore,
  serializeLegacyCore,
} from "../../src/save/save.ts";
import {
  serializeCoreV9,
  serializeCoreV10,
  serializeCoreV11,
  serializeCoreV24,
  serializeCoreV14,
  serializeCoreV21,
  serializeCoreV23,
  serializeCoreV28,
} from "../../src/save/saveV9.ts";
import { SeededRandom } from "../../src/simulation/core/SeededRandom.ts";
import { RandomStreamRegistry } from "../../src/simulation/kernel/RandomStreamRegistry.ts";
import {
  BUILDING_DEFINITIONS,
  BUILDING_DEFINITION_BY_ID,
  BUILDING_VARIANTS,
} from "../../src/data/buildings.ts";
import {
  normalizePoint,
  polygonArea,
} from "../../src/world/cadastre/Geometry.ts";
import { DEVELOPMENT_FINANCE_RULES } from "../../src/data/economy.ts";
import { SERVICE_DEFINITIONS } from "../../src/data/services.ts";
import { TRANSIT_DEPOT_DEFINITIONS } from "../../src/data/transit.ts";
import { BUILDING_TYPOLOGIES } from "../../src/data/buildingTypologies.ts";
import { ZONING_DISTRICTS } from "../../src/simulation/zoning/ZoningDistrictCatalog.ts";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import { assessFireRisks } from "../../src/simulation/services/ServiceDemandSystem.ts";
import { buildLaneGroups } from "../../src/simulation/transportation/LaneGroupBuilder.ts";
import { MovementAwarePathfindingSystem } from "../../src/simulation/transportation/MovementAwarePathfindingSystem.ts";
import { buildRoutingTopology } from "../../src/simulation/transportation/RoutingTopology.ts";
import {
  CURB_REGULATIONS,
  ParkingAuthoritySystem,
} from "../../src/simulation/transportation/TransportNetworkStore.ts";
import { VEHICLE_PERMISSION } from "../../src/simulation/transportation/TransportNetworkTypes.ts";
import {
  compareClimateScenario,
  WorldFoundation,
} from "../../src/world/foundation/WorldFoundation.ts";
import {
  parseTerrainRaster,
  TERRAIN_RASTER_MAX_BYTES,
} from "../../src/world/generation/ScenarioWorldDefinition.ts";
import { FloodModel } from "../../src/world/hydrology/FloodModel.ts";
import { HydrologyModel } from "../../src/world/hydrology/HydrologyModel.ts";
import { mapEconomyOverlay } from "../../src/rendering/EconomyOverlayLayer.ts";
import { mapLandHousingOverlay } from "../../src/rendering/LandHousingOverlayLayer.ts";
import { mapServiceOverlay } from "../../src/rendering/ServiceOverlayLayer.ts";
import { mapTrafficOverlay } from "../../src/rendering/TrafficOverlayLayer.ts";
import { mapTransitOverlay } from "../../src/rendering/TransitOverlayLayer.ts";
import { AssetRegistry } from "../../src/rendering/assets/AssetRegistry.ts";
import { PASS_A_ASSET_MANIFEST } from "../../src/rendering/assets/PassAAssetManifest.ts";
import {
  crossingTraffic,
  journeyPose,
  streetPose,
  streetRoutes,
} from "../../src/rendering/assets/VehicleVisuals.ts";
import {
  roadCommands,
  terrainCommands,
} from "../../src/rendering/passes/GroundRenderPass.ts";
import { objectCommands } from "../../src/rendering/passes/ObjectRenderPass.ts";
import { GpuWorldRenderer } from "../../src/rendering/gpu/GpuWorldRenderer.ts";
import { isRetainedDrawableVisible } from "../../src/rendering/isometric/IsometricCulling.ts";
import { vehicleCommands } from "../../src/rendering/VehicleRenderer.ts";
import { GameApp } from "../../src/app/GameApp.ts";
import { TransitPanelController } from "../../src/ui/TransitPanel.ts";
import { ToolController } from "../../src/ui/ToolController.ts";
import { escapeHtml } from "../../src/ui/escapeHtml.ts";
import { DevelopmentPolicyPanel } from "../../src/ui/DevelopmentPolicyPanel.ts";
import { EconomyPanel } from "../../src/ui/EconomyPanel.ts";
import {
  HouseholdsPeoplePanel,
  LandHousingPanel,
  RealEstateFinancePanel,
  captureHousingComparison,
  collectHouseholdsPeople,
  collectRealEstateFinance,
  renderHousingComparison,
} from "../../src/ui/LandHousingPanel.ts";
import {
  inspectCell,
  inspectParcelAt,
  describeServiceDistrict,
  parseTerrainSculptRequest,
  renderCurbRegulationEditor,
  renderSignalTimingEditor,
  renderTerrainSculptEditor,
  inspectParcelJourney,
  inspectStopJourney,
  inspectTransitLine,
  inspectTransitVehicle,
} from "../../src/ui/Inspector.ts";
import {
  HudView,
  collectHudMetrics,
  installClimateScenarioPreview,
  installStormSurfacePreview,
} from "../../src/ui/Hud.ts";
import {
  collectTransitOperations,
  intermodalTransferText,
  transitFareSettlementText,
  TransitOperationsPanel,
} from "../../src/ui/TransitPanel.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";
import {
  generatedWorld,
  mosaicWorld,
  sealedSurface,
  SOILS,
  WORLD_FORM_PRESETS,
} from "./cases.mjs";
import {
  CLOSING_REFUSALS,
  CONTROLS,
  DEPARTMENTS,
  OVERLAYS,
  RENEWAL_REFUSALS,
  ROAD_REFUSALS,
  CONTROL_REFUSALS,
  SERVICE_REFUSALS,
  CURB_REFUSALS,
  RESURFACE_REFUSALS,
  WORKS_REFUSALS,
  TOOLS,
  TRANSIT_MODES,
  UTILITY_REFUSALS,
} from "./city.mjs";
import { floodCells, loadPrismEngine, RASTER_ERRORS } from "./engine.mjs";
import { ANSWERS } from "./surveys.mjs";

const model = new FloodModel();
const engine = await loadPrismEngine();
checkOperatingCredit(engine);

const STORMS = [
  { id: "none", rainfallMm: 0, durationHours: 2 },
  { id: "light", rainfallMm: 4.3, durationHours: 1.7 },
  { id: "heavy", rainfallMm: 137.9, durationHours: 2.3 },
  { id: "extreme", rainfallMm: 900, durationHours: 0.1 },
  { id: "instant", rainfallMm: 90, durationHours: 0 },
  { id: "dry", rainfallMm: 80, durationHours: 2, saturationFactor: 1 },
  { id: "damp", rainfallMm: 80, durationHours: 2, saturationFactor: 0.37 },
  { id: "soaked", rainfallMm: 80, durationHours: 2, saturationFactor: 0 },
];

const seen = {
  worlds: 0,
  comparisons: 0,
  values: 0,
  soils: new Set(),
  water: 0,
  overbank: 0,
  exported: 0,
};

/** Compares nested data, telling -0 from 0 and one NaN from a number. */
function assertSame(label, expected, actual) {
  if (typeof expected !== "object" || expected === null) {
    if (!Object.is(expected, actual))
      assert.fail(`${label}: TypeScript ${expected}, Rust ${actual}`);
    seen.values += 1;
    return;
  }
  assert.equal(typeof actual, "object", label);
  assert.deepEqual(
    Object.keys(actual ?? {}).sort(),
    Object.keys(expected).sort(),
    label,
  );
  for (const key of Object.keys(expected))
    assertSame(`${label}.${key}`, expected[key], actual[key]);
}

function compareAreas(name, geography, world) {
  const expected = geography.snapshot();
  assertSame(`${name} areas`, expected, engine.worldGeography(world));
  const { width, height } = world;
  // Vertices and edges are shared, so they test how ties are settled.
  const points = [
    { x: -1, y: 0 },
    { x: width / 2, y: height / 2 },
    ...expected.entities.flatMap(({ boundary }) => boundary.points),
  ];
  for (const point of points)
    for (const kind of [undefined, "district", "block"]) {
      const area = geography.entityAt(point, kind);
      assertSame(
        `${name} area at ${point.x},${point.y} ${kind}`,
        area?.id,
        expected.entities[engine.areaAt(world, point, kind)]?.id,
      );
    }
}

/** Many small maps, because district splits retry on awkward shapes. */
function compareDistricts(count) {
  const random = new SeededRandom(99);
  let rejected = 0;
  for (let index = 0; index < count; index++) {
    const seed = random.nextInt(2 ** 31);
    const [width, height] = [1 + random.nextInt(40), 1 + random.nextInt(40)];
    const name = `districts ${seed} ${width}x${height}`;
    let source;
    try {
      source = generatedWorld("plain", seed, width, height);
    } catch (error) {
      assert.throws(
        () =>
          engine.generateWorld(seed, {
            width,
            height,
            metersPerCell: 30,
            preset: "plain",
          }),
        /^Error: Prism world: geography/u,
        `${name}: TypeScript rejected it with ${error}`,
      );
      rejected += 1;
      continue;
    }
    const world = engine.generateWorld(seed, source.config);
    compareAreas(name, source.geography, world);
    engine.freeWorld(world);
  }
  return `${count} district maps (${rejected} rejected by both)`;
}

/** Compares the worlds, then returns the one that Rust holds. */
function holdWorld(name, source) {
  const { seed, config, registry, terrain, hydrology, geography } = source;
  const snapshot = terrain.snapshotAuthoritative();
  const world = config
    ? engine.generateWorld(seed, config)
    : engine.buildWorld(snapshot);
  assertSame(`${name} terrain`, snapshot, engine.worldTerrain(world));
  assertSame(
    `${name} drainage`,
    hydrology.snapshotAuthoritative(),
    engine.worldHydrology(world),
  );
  if (registry) {
    assertSame(
      `${name} streams`,
      registry.snapshot(),
      engine.worldStreams(world),
    );
    compareAreas(name, geography, world);
  }
  seen.worlds += 1;
  return world;
}

function compareWorld(name, source, storms = STORMS) {
  const { terrain, hydrology } = source;
  const world = holdWorld(name, source);
  const surfaces = [
    ["open", undefined],
    ["sealed", { imperviousFractionAt: () => 1 }],
    ["mixed", sealedSurface(terrain.width * 31 + terrain.height, terrain)],
  ];
  for (const [surfaceName, surface] of surfaces) {
    const cells = floodCells(terrain, hydrology, surface);
    for (const code of cells.soil) seen.soils.add(SOILS[code]);
    seen.water += cells.water.reduce((sum, value) => sum + value, 0);
    for (const storm of storms) {
      const label = `${name}/${surfaceName}/${storm.id}`;
      const expected = model.run(storm, terrain, hydrology, surface);
      assertSame(label, expected, engine.run(storm, cells));
      assertSame(
        `${label}/held`,
        expected,
        engine.floodWorld(world, storm, cells.impervious),
      );
      seen.comparisons += 1;
      seen.overbank += Number(expected.overbankFloodVolume > 0);
      seen.exported += Number(expected.exportedVolume > 0);
    }
  }
  engine.freeWorld(world);
}

function compareRejections() {
  const world = mosaicWorld(5, 12, 9);
  const storm = { id: "storm", rainfallMm: 40, durationHours: 1 };
  const drainage = world.hydrology.snapshotAuthoritative();
  const inner = 12 * 4 + 5;
  const looped = HydrologyModel.restore({
    ...drainage,
    receiver: drainage.receiver.map((target, index) =>
      index === inner ? inner + 1 : index === inner + 1 ? inner : target,
    ),
  });
  const cases = [
    ...[-1, Number.NaN, Number.POSITIVE_INFINITY].flatMap((value) => [
      [`rainfall ${value}`, { ...storm, rainfallMm: value }],
      [`duration ${value}`, { ...storm, durationHours: value }],
    ]),
    ...[-0.1, 1.1, Number.NaN].map((value) => [
      `saturation ${value}`,
      { ...storm, saturationFactor: value },
    ]),
    [
      "sealing NaN",
      storm,
      world.hydrology,
      { imperviousFractionAt: (x) => (x === 7 ? Number.NaN : 0) },
    ],
    ["mismatched size", storm, mosaicWorld(5, 9, 12).hydrology],
    ["drainage loop", storm, looped],
  ];
  for (const [name, event, hydrology = world.hydrology, surface] of cases) {
    assert.throws(
      () => model.run(event, world.terrain, hydrology, surface),
      Error,
      `TypeScript accepted ${name}`,
    );
    assert.throws(
      () => engine.run(event, floodCells(world.terrain, hydrology, surface)),
      /^Error: Prism flood: /u,
      `Rust accepted ${name}`,
    );
  }
  const flat = { width: 4, height: 4, metersPerCell: 30, preset: "plain" };
  const ground = world.terrain.snapshotAuthoritative();
  const [first, ...rest] = ground.samples;
  const worldCases = [
    () => engine.generateWorld(1, { ...flat, width: 0 }),
    () => engine.generateWorld(1, { ...flat, metersPerCell: Number.NaN }),
    () => engine.generateWorld(1, { ...flat, preset: "crater" }),
    () => engine.buildWorld({ ...ground, height: 8 }),
    () =>
      engine.buildWorld({
        ...ground,
        samples: [{ ...first, elevationMeters: Number.NaN }, ...rest],
      }),
    () =>
      engine.buildWorld({
        ...ground,
        samples: [{ ...first, soilClass: "cheese" }, ...rest],
      }),
  ];
  for (const attempt of worldCases)
    assert.throws(attempt, /^Error: Prism world: /u);
  // A rejected storm must not affect the next one.
  compareWorld("after rejection", world);
  return cases.length;
}

compareWorld("1x1", mosaicWorld(1, 1, 1, 0));
compareWorld("1x1 water", mosaicWorld(1, 1, 1, 1));
for (const seed of [2, 3, 4])
  compareWorld(`mosaic ${seed}`, mosaicWorld(seed, 47, 31));
for (const preset of WORLD_FORM_PRESETS)
  for (const seed of [0, 7, 42, -3, 90210])
    compareWorld(`${preset} ${seed}`, generatedWorld(preset, seed, 40, 24));
for (const [width, height] of [
  [1, 1],
  [1, 9],
  [9, 1],
  [2, 2],
  [23, 57],
])
  for (const preset of WORLD_FORM_PRESETS)
    compareWorld(
      `${preset} ${width}x${height}`,
      generatedWorld(preset, 11, width, height),
      STORMS.slice(2, 3),
    );
compareWorld("starter", generatedWorld("river_valley", 42, 120, 72));
compareWorld(
  "large generated",
  generatedWorld("coastal_lowland", 5, 400, 400),
  STORMS.slice(2, 3),
);
compareWorld("large", mosaicWorld(6, 400, 400), STORMS.slice(1, 3));
/** Loads a save on both sides, then compares the land and every storm on it. */
function compareSavedCity(name, save) {
  const text = JSON.stringify(save);
  const core = hydrateCore(JSON.parse(text));
  const { world, clock } = core;
  const city = engine.loadCity(text);
  assertSame(`${name} save`, wholeSave(core), city.save());
  assertSame(`${name} tick`, clock.tick, city.tick);
  assertSame(
    `${name} terrain`,
    world.terrain.snapshotAuthoritative(),
    engine.worldTerrain(city.world),
  );
  assertSame(
    `${name} drainage`,
    world.hydrology.snapshotAuthoritative(),
    engine.worldHydrology(city.world),
  );
  const surface = sealedSurface(clock.tick + 1, world.terrain);
  for (const sealed of [undefined, surface]) {
    const { impervious } = floodCells(world.terrain, world.hydrology, sealed);
    for (const storm of STORMS) {
      assertSame(
        `${name}/${storm.id}`,
        world.runDesignStorm(storm, sealed),
        engine.floodWorld(city.world, storm, impervious),
      );
      seen.comparisons += 1;
    }
  }
  engine.freeCity(city);
}

/** The game's own saves, with ground reshaped so that drainage has to follow. */
function compareSavedCities() {
  const names = [];
  const compare = (name, save) => {
    compareSavedCity(`saved ${name}`, save);
    names.push(name);
  };
  for (const [index, preset] of WORLD_FORM_PRESETS.entries()) {
    const core = new SimulationCore({
      seed: 90 + index,
      startingFunds: 1e9,
      worldConfig: { width: 33, height: 21, preset },
    });
    core.step(index * 5);
    compare(preset, serializeCore(core));
    let edits = 0;
    for (let y = 2; y < 21; y += 4)
      for (let x = 2; x < 33; x += 4) {
        const operation = (x + y) % 8 ? "raise" : "lower";
        const request = { x, y, radius: 1, operation, amountMeters: 1 };
        edits += core.sculptTerrain(request, core.quoteTerrainSculpt(request))
          .ok
          ? 1
          : 0;
      }
    assert.ok(edits > 0, `${preset} was never reshaped`);
    const reshaped = serializeCore(core);
    compare(`${preset} reshaped`, reshaped);
    compare(`${preset} V34`, serializeLegacyCore(core));

    // Unlike what the ground gives, so working drainage out again would show.
    const altered = structuredClone(reshaped);
    assert.ok(altered.world.hydrology.channels.length > 0, preset);
    for (const channel of altered.world.hydrology.channels)
      channel.capacityVolumeM3 /= 3;
    compare(`${preset} altered drainage`, altered);
  }
  return `${names.length} saved cities`;
}

/** Adds a utility to a save, and returns its levels. */
function addPlant(city, type) {
  const facilityId = "utility:1";
  city.utilities.facilities.push({ id: facilityId, type, x: 1, y: 1 });
  city.utilities.nextId = 2;
  const levels = [
    { facilityId, storageUnits: 150 },
    { facilityId, pendingUnits: 0 },
  ];
  if (type === "water") {
    city.waterSupply.facilities.push(levels[0]);
    city.wastewater.facilities.push(levels[1]);
  }
  return levels;
}

/**
 * Adds a hospital, a school and a landfill to a save, and returns what it holds
 * about them.
 */
function addServices(city) {
  const kinds = {
    hospital: "healthcare",
    elementary_school: "education",
    landfill: "garbage",
  };
  const { facilities } = city.services;
  const { civicInstitutions, civicResidentStaff } = city;
  for (const [type, department] of Object.entries(kinds)) {
    const id = `service:${facilities.length + 1}`;
    facilities.push({ id, type, department, x: facilities.length, y: 1 });
    civicInstitutions.facilities.push({
      facilityId: id,
      staff: 5,
      condition: 100,
      fleetCondition: 0,
    });
    civicResidentStaff.push({ facilityId: id, residents: 5 });
  }
  city.services.nextFacilityId = 4;
  civicInstitutions.waste.facilities.push({
    facilityId: "service:3",
    intake: 1,
    residue: 1,
    landfillUsed: 150_000,
  });
  const patients = { facilityId: "service:1", patients: 1 };
  const { stays, waiting } = civicInstitutions.healthcare;
  stays.push({ ...patients, releaseTick: 9 });
  waiting.push({ ...patients, arrivedTick: 0, stayTicks: 9 });
  return {
    services: city.services,
    residents: civicResidentStaff,
    staff: civicInstitutions.facilities,
    ...civicInstitutions.healthcare,
    ...civicInstitutions,
  };
}

/** Adds a crossing where a car waits, another may go, and signals are timed. */
function addCrossing(city) {
  const middle = "j:legacy:4,4";
  const cells = [
    [3, 4],
    [4, 4],
    [5, 4],
    [4, 3],
    [4, 5],
  ];
  city.roads.cells = cells.map(([x, y]) => ({ x, y, type: "local" }));
  // The game does not look at roads again if their number of changes is 0.
  city.roads.revision = 1;
  const east = `m:${middle}:c:s:legacy:3,4>4,4:j:legacy:3,4>${middle}>c:s:legacy:4,4>5,4:${middle}>j:legacy:5,4`;
  const { intersections } = city.transportation3R;
  const timing = {
    cycleTicks: 8,
    horizontalThroughTicks: 2,
    horizontalLeftTicks: 2,
    verticalThroughTicks: 2,
    verticalLeftTicks: 2,
    phaseOffsetTicks: 0,
  };
  Object.assign(intersections, {
    controls: [{ junctionId: middle, controlType: "signal" }],
    signalTimings: [{ junctionId: middle, timing }],
    queues: [
      {
        movementId: east,
        entries: [{ vehicleId: "a", travelerWeight: 1, queuedTick: 0 }],
      },
    ],
    pendingReleased: [
      {
        junctionId: middle,
        releases: [{ vehicleId: "b", movementId: east }],
      },
    ],
    serviceCredits: [{ movementId: east, credit: 0 }],
    lastSteppedTicks: [
      { junctionId: middle, tick: 0 },
      { junctionId: "j:legacy:0,0", tick: 0 },
    ],
  });
  return {
    ...intersections,
    timing,
    car: intersections.queues[0].entries[0],
    releases: intersections.pendingReleased[0].releases,
  };
}

/** Adds a car that waits at a crossing on its way across. */
function addCar(city) {
  addCrossing(city);
  const edgeIds = ["e:n:3,4>n:4,4", "e:n:4,4>n:5,4"];
  const car = {
    id: "vehicle:1",
    tripId: "trip:1",
    purpose: "commute",
    travelerWeight: 1,
    originBuildingId: "a",
    destinationBuildingId: "b",
    edgeIds,
    currentEdgeIndex: 0,
    edgeProgressTicks: 5,
    departureTick: 0,
    accumulatedDelayTicks: 0,
    freeFlowTicks: 12,
    status: "queued",
    queuedNodeId: "n:4,4",
  };
  Object.assign(city.traffic, { vehicles: [car], nextVehicleId: 2 });
  return car;
}

function compareBrokenSaves() {
  const save = serializeCore(new SimulationCore({ width: 12, height: 9 }));
  const breaks = {
    format: (city) => (city.saveFormat = 2),
    size: (city) => city.world.terrain.samples.pop(),
    soil: (city) => (city.world.terrain.samples[0].soilClass = "cheese"),
    receiver: (city) => (city.world.hydrology.receiver[0] = 5000),
    earthworks: (city) => delete city.terrainSculpting,
    revision: (city) => (city.terrainSculpting.revision = -1),
    permission: (city) =>
      (city.terrainSculpting.buildablePermissions[0] = false),
    debt: (city) => (city.treasury.balance = -1),
    turns: (city) => delete city.privateCarLeftTurnBans,
    ban: (city) => (city.privateCarLeftTurnBans = ["m:nowhere"]),
    fleet: (city) => delete city.transitFleet,
    zone: (city) => city.zoning.cells.push({ x: 0, y: -1, zone: "commercial" }),
    parcel: (city) =>
      city.zoningV2.parcelAssignments.push({
        parcelId: "parcel:0,0",
        districtId: "R2",
        overlayIds: [],
      }),
    road: (city) => city.roads.cells.push({ x: 12, y: 0, type: "local" }),
    storage: (city) => delete city.waterSupply,
    sewage: (city) => delete city.wastewater,
    isolation: (city) => delete city.isolatedAlternatePowerPlantIds,
    "no such plant": (city) =>
      city.isolatedAlternatePowerPlantIds.push("utility:1"),
    "isolated twice": (city) => {
      addPlant(city, "power");
      city.isolatedAlternatePowerPlantIds.push("utility:1", "utility:1");
    },
    "isolated water": (city) => {
      addPlant(city, "water");
      city.isolatedAlternatePowerPlantIds.push("utility:1");
    },
    "no number left": (city) => (city.utilities.nextId = 0),
    "number in use": (city) => {
      addPlant(city, "power");
      city.utilities.nextId = 1;
    },
    "same name": (city) => {
      addPlant(city, "power");
      addPlant(city, "power");
    },
    "too much stored": (city) =>
      (addPlant(city, "water")[0].storageUnits = 151),
    "too much waiting": (city) =>
      (addPlant(city, "water")[1].pendingUnits = 151),
    "less than nothing": (city) =>
      (addPlant(city, "water")[0].storageUnits = -1),
    "level left out": (city) => {
      addPlant(city, "water");
      city.waterSupply.facilities = [];
    },
    "level of nothing": (city) =>
      city.wastewater.facilities.push({ facilityId: "a", pendingUnits: 0 }),
    "level twice": (city) =>
      city.wastewater.facilities.push(addPlant(city, "water")[1]),
    institutions: (city) => delete city.civicInstitutions,
    "resident staff": (city) => delete city.civicResidentStaff,
    traffic: (city) => delete city.traffic,
    "no car number left": (city) => (city.traffic.nextVehicleId = 0),
    "car number in use": (city) => {
      addCar(city);
      city.traffic.nextVehicleId = 1;
    },
    "same car": (city) => {
      const car = addCar(city);
      city.traffic.vehicles.push(car);
    },
    "car without a way": (city) => (addCar(city).edgeIds = []),
    "car nowhere": (city) => (addCar(city).currentEdgeIndex = 2),
    "car before its way": (city) => (addCar(city).currentEdgeIndex = -1),
    "car off the street": (city) => (addCar(city).edgeIds[1] = "e:n:5,4>n:6,4"),
    "car off the map": (city) => (addCar(city).edgeIds[1] = "e:n:5,4>n:99,4"),
    "car to no name": (city) => (addCar(city).edgeIds[1] = "nowhere"),
    "car waits nowhere": (city) => delete addCar(city).queuedNodeId,
    "car waits off the street": (city) => (addCar(city).queuedNodeId = "n:0,0"),
  };
  const serviceBreaks = {
    "no service number left": ({ services }) => (services.nextFacilityId = 0),
    "service number in use": ({ services }) => (services.nextFacilityId = 3),
    "same service name": ({ services }) =>
      (services.facilities[1].id = "service:1"),
    "more residents than staff": ({ residents }) =>
      (residents[0].residents = 6),
    "residents left out": ({ residents }) => residents.pop(),
    "residents twice": ({ residents }) => residents.push(residents[0]),
    "residents of nothing": ({ residents }) =>
      (residents[0].facilityId = "service:9"),
    "staff of nothing": ({ staff }) => (staff[0].facilityId = "service:9"),
    "staff twice": ({ staff }) => staff.push(staff[0]),
    "part of a person": ({ staff }) => (staff[0].staff = 5.5),
    "better than new": ({ staff }) => (staff[0].condition = 100.1),
    "worse than ruined": ({ staff }) => (staff[0].fleetCondition = -0.1),
    "shift before time": (held, city) =>
      (city.civicInstitutions.lastShiftTick = -2),
    "patients at school": ({ stays }) => (stays[0].facilityId = "service:2"),
    "nobody in bed": ({ stays }) => (stays[0].patients = 0),
    "nobody waiting": ({ waiting }) => (waiting[0].patients = 0),
    "waiting at the landfill": ({ waiting }) =>
      (waiting[0].facilityId = "service:3"),
    "waited too long": ({ healthcare }) => (healthcare.recentWaitTicks = 240.1),
    "waste at school": ({ waste }) =>
      (waste.facilities[0].facilityId = "service:2"),
    "waste twice": ({ waste }) => waste.facilities.push(waste.facilities[0]),
    "overfull landfill": ({ waste }) =>
      (waste.facilities[0].landfillUsed = 150_000.1),
    "negative waste": ({ waste }) => (waste.facilities[0].residue = -1),
    "negative recycling": ({ waste }) => (waste.recycled = -1),
  };
  for (const [name, damage] of Object.entries(serviceBreaks))
    breaks[name] = (city) => damage(addServices(city), city);
  const nowhere = "j:legacy:0,0";
  const junctionBreaks = {
    transportation: (held, city) => delete city.transportation3R,
    "control nowhere": ({ controls }) => (controls[0].junctionId = nowhere),
    "unknown control": ({ controls }) => (controls[0].controlType = "yield"),
    "timing nowhere": ({ signalTimings }) =>
      (signalTimings[0].junctionId = nowhere),
    "timed twice": ({ signalTimings }) => signalTimings.push(signalTimings[0]),
    "timings of null": (held, city) =>
      (city.transportation3R.intersections.signalTimings = null),
    "wrong cycle": ({ timing }) => (timing.cycleTicks = 9),
    "late cycle": ({ timing }) => (timing.phaseOffsetTicks = 8),
    "no green": ({ timing }) =>
      Object.assign(timing, { verticalLeftTicks: 0, cycleTicks: 6 }),
    "queue nowhere": ({ queues }) => (queues[0].movementId = "m:nowhere"),
    "no name": ({ car }) => (car.vehicleId = ""),
    "no weight": ({ car }) => (car.travelerWeight = 0),
    "before time": ({ car }) => (car.queuedTick = -1),
    "released nowhere": ({ pendingReleased }) =>
      (pendingReleased[0].junctionId = nowhere),
    "released elsewhere": ({ pendingReleased }) =>
      (pendingReleased[0].junctionId = "j:legacy:3,4"),
    "released to nowhere": ({ releases }) =>
      (releases[0].movementId = "m:nowhere"),
    "waiting and released": ({ releases }) => (releases[0].vehicleId = "a"),
    "credit nowhere": ({ serviceCredits }) =>
      (serviceCredits[0].movementId = "m:nowhere"),
    "negative credit": ({ serviceCredits }) => (serviceCredits[0].credit = -1),
    "step before time": ({ lastSteppedTicks }) =>
      (lastSteppedTicks[0].tick = -1),
  };
  for (const [name, damage] of Object.entries(junctionBreaks))
    breaks[name] = (city) => damage(addCrossing(city), city);
  for (const [name, damage] of Object.entries(breaks)) {
    const city = structuredClone(save);
    damage(city);
    const text = JSON.stringify(city);
    assert.throws(() => hydrateCore(JSON.parse(text)), Error, name);
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: /u, name);
  }
  // They are only broken where intended.
  for (const add of [
    (city) => addPlant(city, "power"),
    (city) => addPlant(city, "water"),
    addServices,
    addCrossing,
    addCar,
  ]) {
    const city = structuredClone(save);
    add(city);
    const text = JSON.stringify(city);
    const core = hydrateCore(JSON.parse(text));
    const { intersections } = core.transportation3R;
    const held = engine.loadCity(text);
    assertSame("cars", core.traffic.snapshotState(), held.traffic());
    assertSame("junctions", intersections.snapshot(), held.junctions());
    engine.freeCity(held);
  }
  for (const text of ["", "{", "null", '"\u00e9"'])
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: save/u);
  return Object.keys(breaks).length;
}

const CLOSING_TOWNS = 120;

/** Towns with many landfills, some of which close, and with worn services. */
function compareClosings() {
  const random = new SeededRandom(5_113);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < CLOSING_TOWNS; town++) {
    let core = townWithServices(random, town);
    for (let site = 0; site < 12; site++) {
      const { x, y } = pick(core.roads.list());
      core.placeServiceFacility("landfill", x + pick([-1, 1]), y);
      core.placeServiceFacility("landfill", x, y + pick([-1, 1]));
    }
    const run = (ticks) => {
      for (; ticks > 0; ticks--) {
        const tick = ++core.clock.tick;
        stepFieldServices(core, tick);
        if (tick % 10 === 0) core.evaluateServiceLoop();
      }
    };
    if (random.nextInt(2)) run(100 + random.nextInt(200));
    const save = structuredClone(serializeCore(core));
    changeServices(random, save);
    const { waste } = save.civicInstitutions;
    waste.facilities = waste.facilities.flatMap((site) => {
      const amount = pick(["intake", "residue", "landfillUsed"]);
      const empty = { ...site, intake: 0, residue: 0, landfillUsed: 0 };
      if (random.nextInt(3) === 0) return [];
      return random.nextInt(5) ? empty : { ...empty, [amount]: site[amount] };
    });
    // Some landfills are staffed alike, so that one can take over from another.
    if (random.nextInt(2))
      for (const row of save.civicInstitutions.facilities)
        Object.assign(row, { staff: 60, condition: 90, fleetCondition: 90 });
    const text = JSON.stringify(save);
    core = hydrateCore(JSON.parse(text));
    const city = engine.loadCity(text);
    const compare = (name) => {
      assertSame(name, fieldServices(core), city.fieldServices());
      assertSame(`${name} saved`, savedServices(core), city.services());
      return compareServiceReports(name, core, city);
    };
    for (const { id, type } of core.services.listFacilities()) {
      const name = `closing ${town}, ${id}`;
      const closed = core.decommissionEmptyLandfill(id);
      assertSame(name, closed, city.closeLandfill(id));
      if (type === "landfill") count(closed.reason ?? "landfill closed");
      else assert.ok(!closed.ok);
      const { renewals } = compare(`${name} afterwards`);
      if (renewals.total > 12) count("many renewals");
    }
    // What is left still belongs to the right facilities.
    for (let step = 0; step < 20; step++) {
      const tick = core.clock.tick + 1;
      core.clock.tick = tick;
      core.pathfinding.cache.clear();
      const labor = { unemployedResidents: 40, residents: 900 };
      core.civicInstitutions.advance(tick, labor);
      core.civicInstitutions.advanceIntake(tick);
      city.runServices(tick, labor);
      stepFieldServices(core, tick);
      city.stepFieldServices(tick);
      compare(`closing ${town}, step ${step}`);
    }
    engine.freeCity(city);
  }
  for (const what of [
    "landfill closed",
    "many renewals",
    ...CLOSING_REFUSALS.slice(1),
  ])
    assert.ok(happened.get(what) > 10, `${what} is covered`);
  return `${CLOSING_TOWNS} towns with landfills`;
}

const PEOPLE_TOWNS = 60;
const PEOPLE_STEPS = 60;

/** What the game knows about people, as in `PeopleReport` of `abi.rs`. */
function peopleReport(core) {
  const { width } = core.terrain;
  const { byBuilding } = core.housingTenureSnapshot;
  // Buildings are in the order of their names, which `sort` knows.
  const list = (byBuilding) =>
    Object.keys(byBuilding)
      .sort()
      .map((id) => {
        const { buildingId, ...rest } = byBuilding[id];
        return { cell: buildingCell(id, width), ...rest };
      });
  const lists = ({ byBand, byBuilding, ...rest }) => ({
    ...rest,
    byBand: Object.values(byBand),
    byBuilding: list(byBuilding),
  });
  const pupils = [...core.households.elementaryPupilsByHome()];
  return {
    homes: Object.keys(byBuilding)
      .sort()
      .map((id) => [
        buildingCell(id, width),
        byBuilding[id].rentalCapacity,
        byBuilding[id].ownershipCapacity,
        byBuilding[id].impliedPurchasePrice,
        byBuilding[id].monthlyOwnerCost,
      ]),
    housing: lists(core.housingRelocationSnapshot),
    affordability: lists(
      core.housingChoice.evaluateFromRelocation(
        core.population.population,
        core.housingTenureSnapshot.options,
        core.housingRelocation.snapshotState(),
        core.housingRelocationSnapshot,
      ),
    ),
    summary: core.peopleSummary(),
    pupils: Object.fromEntries(
      pupils.map(([id, count]) => [buildingCell(id, width), count]),
    ),
  };
}

/** Towns where people come, move, have children and lose their homes. */
function comparePeople() {
  const random = new SeededRandom(8_123);
  const pick = (items) => items[random.nextInt(items.length)];
  const share = () => random.nextInt(1_000) / 999;
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < PEOPLE_TOWNS; town++) {
    let core = townWithServices(random, town);
    const { width } = core.terrain;
    const homes = () =>
      core.buildings.occupied().filter(({ zone }) => zone === "residential");
    const capacity = core.buildings.residentialCapacity();
    core.population.restore(Math.floor(capacity * share() * 1.2));
    core.restoreHousingState();
    if (random.nextInt(3)) core.reconcileHouseholds();
    // Older saves do not know households, and new ones count everyone as new.
    const save = random.nextInt(3) ? serializeCore : serializeCoreV11;
    let city;
    const reload = (save) => {
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
    };
    core.reconcileHouseholds();
    reload(save(core));
    if (save === serializeCoreV11) {
      // While it loads such a save, the game houses people twice, which counts them
      // twice. Rust forms households once.
      const none = { cohorts: [], formedHouseholds: 0, lastSettledTick: -1 };
      core.households.restore(none);
      core.reconcileHouseholds();
      count("older saves");
    }

    // Most rents are fair for someone, and some for nobody.
    const [cheap, dear] = [
      100 + random.nextInt(900),
      200 + random.nextInt(4e3),
    ];
    const newRent = () =>
      random.nextInt(12) ? cheap + dear * share() ** 2 : pick([0, 1e4]);
    const rents = new Map();
    const quote = () => {
      const interestRate = pick([0, 0.01, 0.05, 0.08, 0.2, share() / 9]);
      // The game quotes all homes. Others are as good as gone.
      const quoted = homes().filter(() => random.nextInt(60));
      const inputs = quoted.map((building) => {
        const definition = BUILDING_DEFINITION_BY_ID[building.definitionId];
        const { id } = building;
        if (!rents.has(id) || random.nextInt(4) === 0) rents.set(id, newRent());
        return {
          buildingId: id,
          intensity: definition.intensity,
          capacity: definition.residentCapacity,
          askingRent: rents.get(id),
          personAccessibility: share() * 1.1,
          serviceQuality: share(),
          neighborhoodQuality: share() - 0.05,
          utilityRatio: share(),
        };
      });
      core.housingTenure.evaluate(interestRate, inputs);
      const quotes = inputs.map(
        ({ buildingId, intensity, capacity, ...rest }) => ({
          cell: buildingCell(buildingId, width),
          ...rest,
        }),
      );
      if (random.nextInt(2)) quotes.reverse();
      city.quoteHomes({ interestRate, quotes });
      count("homes without a quote", homes().length - quoted.length);
    };
    const settle = (moves) => {
      const { population } = core.population;
      const { options } = core.housingTenureSnapshot;
      if (moves === "if needed")
        core.syncHousingPopulationWithoutVoluntaryMoves();
      else
        core.housingRelocation.reconcile({
          population,
          options,
          allowVoluntaryMoves: moves === "free",
        });
      city.settleResidents(moves);
      const { movedResidentsThisCycle: moved, ...report } =
        core.housingRelocationSnapshot;
      if (moved > 0) count(`${moves} moves`);
      if (report.rehousedDisplacedResidentsThisCycle) count("new homes");
      if (report.failedSearchResidentsThisCycle) count("failed searches");
    };
    const compare = (name) => {
      const { population } = core.population;
      assertSame(
        name,
        {
          population,
          housingState: core.housingRelocation.snapshotState(),
          households: core.households.snapshot(),
          householdLifeCycle: core.households.lifeCycleSnapshot(),
        },
        city.people(),
      );
      const employment = core.employmentRate();
      assertSame(name, peopleReport(core), city.peopleReport(employment));
    };
    quote();
    settle("if needed");

    let tick = core.clock.tick;
    for (let step = 0; step < PEOPLE_STEPS; step++) {
      const name = `people ${town}, step ${step}`;
      tick += 50;
      core.clock.tick = tick;
      const workforce = random.nextInt(3) * 100;
      const employed = random.nextInt(workforce + 20);
      core.employmentSnapshot = {
        ...core.employmentSnapshot,
        workforce,
        employed,
      };
      if (random.nextInt(25) === 0 && homes().length) {
        const { id, x, y } = pick(homes());
        const lost = core.housingRelocation.displaceBuilding(id);
        core.buildings.removeAt(x, y);
        city.bulldozeAt(x, y);
        if (lost > 0) count("homes torn down");
        quote();
        settle("forced");
      }
      if (random.nextInt(40) === 0) {
        core.reconcileHouseholds();
        const taken = new Set(core.buildings.list().map(({ lotId }) => lotId));
        const lots = core.lots.list().filter((lot) => !taken.has(lot.id));
        for (const lot of lots)
          if (random.nextInt(2))
            placeBuilding(
              random,
              core,
              0,
              lot,
              pick(BUILDING_VARIANTS[lot.zone]),
            );
        reload(serializeCore(core));
        quote();
        settle("if needed");
        count("saves loaded");
      }
      if (random.nextInt(3) === 0) quote();
      if (random.nextInt(2)) {
        const attractiveness = pick([share(), share(), 0.3, 1, 0.1]);
        const before = core.population.population;
        core.population.update(
          core.buildings.residentialCapacity(),
          attractiveness,
        );
        city.grow(attractiveness);
        const change = Math.sign(core.population.population - before);
        if (change) count(change > 0 ? "people come" : "people leave");
      }
      settle(pick(["free", "free", "forced", "if needed"]));
      if (random.nextInt(8)) {
        core.reconcileHouseholds();
        city.followResidents();
        if (random.nextInt(2)) {
          core.settleHouseholds();
          city.settleHouseholds(tick, core.employmentRate());
        }
        if (random.nextInt(4)) {
          const ratio = pick([0, 1, share()]);
          core.educationSnapshot = {
            ...core.educationSnapshot,
            eligibleStudents: 10,
            educationServiceRatio: ratio,
          };
          const before = core.households.lifeCycleTotals();
          core.advanceLifeCycle();
          city.runLifeCycle(tick, ratio);
          const after = core.households.lifeCycleTotals();
          if (after.births > before.births) count("births");
          if (after.deaths > before.deaths) count("deaths");
          if (core.population.population === 0) count("ghost towns");
        }
      }
      compare(name);
    }
    if (core.peopleSummary().householdsInDebt > 0) count("towns with debt");
    engine.freeCity(city);
  }
  for (const what of [
    "homes without a quote",
    "saves loaded",
    "people come",
    "people leave",
    "forced moves",
    "free moves",
    "new homes",
    "failed searches",
    "births",
    "deaths",
    "towns with debt",
    "ghost towns",
  ])
    assert.ok(happened.get(what) > 20, `${what} is covered`);
  assert.ok(happened.has("older saves"));
  return `${PEOPLE_TOWNS * PEOPLE_STEPS} rounds of people`;
}

/** Damages a town where some people have no home. */
function compareBrokenPeople() {
  const random = new SeededRandom(79);
  const core = townWithServices(random, 1);
  core.population.restore(core.buildings.residentialCapacity() + 40);
  core.restoreHousingState();
  const home = core.buildings
    .occupied()
    .find((it) => it.zone === "residential");
  core.bulldozeAt(home.x, home.y);
  core.clock.tick = 50;
  core.settleHouseholds();
  core.advanceLifeCycle();
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const nowhere = "building:lot:0,0";
  const shop = core.buildings
    .occupied()
    .find((it) => it.zone !== "residential").id;
  const housing = (damage) => (save) => damage(save.housingState);
  const homeOf = (damage) =>
    housing(({ allocations }) => damage(allocations[0]));
  const lost = (damage) => housing(({ unplaced }) => damage(unplaced[0]));
  const cohort = (damage) => (save) => damage(save.households.cohorts[0]);
  const life = (damage) => (save) => damage(save.householdLifeCycle);
  const breaks = {
    "fewer people than none": (save) => (save.population = -1),
    "home nowhere": homeOf((home) => (home.buildingId = nowhere)),
    "home in a shop": homeOf((home) => (home.buildingId = shop)),
    "home of another band": homeOf((home) => (home.band = "rich")),
    "home of another tenure": homeOf((home) => (home.tenure = "squatter")),
    "less than nobody at home": homeOf((home) => (home.residents *= -1)),
    "home twice": housing(({ allocations }) =>
      allocations.push({ ...allocations[0], residents: 0 }),
    ),
    "full home": (save) => {
      save.housingState.allocations[0].residents += 1e3;
      save.population += 1e3;
    },
    "less than nobody without a home": lost((group) => (group.residents *= -1)),
    "homeless of another band": lost((group) => (group.band = "rich")),
    "lost home without a name": lost((group) => {
      group.displaced = true;
      delete group.displacedFromBuildingId;
    }),
    "less than no moves": housing(({ totals }) => (totals.movedResidents = -1)),
    "less than no lost homes": housing(
      ({ totals }) => (totals.displacedResidents = -1),
    ),
    "less than no new homes": housing(
      ({ totals }) => (totals.rehousedDisplacedResidents = -1),
    ),
    "less than no failures": housing(
      ({ totals }) => (totals.failedSearchResidents = -1),
    ),
    "household nowhere": cohort((it) => (it.buildingId = nowhere)),
    "household of another band": cohort((it) => (it.band = "rich")),
    "household of another kind": cohort((it) => (it.type = "commune")),
    "no households": cohort((it) => (it.households = 0)),
    "too many households": cohort((it) => (it.households *= 1.01)),
    "too much money": cohort((it) => (it.savings = 1e9)),
    "money in parts": cohort((it) => (it.savings = 0.5)),
    "less than no money": cohort((it) => (it.savings = -1)),
    "less than no debt": cohort((it) => (it.debt = -1)),
    "debt in parts": cohort((it) => (it.debt = 0.5)),
    "households twice": ({ households: { cohorts } }) =>
      cohorts.push({ ...cohorts[0], households: 1e-9 }),
    "households without a home": ({ households }) => (households.cohorts = []),
    "less than no households formed": ({ households }) =>
      (households.formedHouseholds = -1),
    "month before time": ({ households }) => (households.lastSettledTick = -2),
    "less than no births": life(({ totals }) => (totals.births = -1)),
    "more retirements than people": life(
      ({ totals }) => (totals.retirements = 1e12),
    ),
    "two births at once": life((it) => (it.carriedBirths = 1.5)),
    "less than no death": life((it) => (it.carriedDeaths = -0.5)),
    "life before time": life((it) => (it.lastMonthTick = -2)),
    "life after now": life((it) => (it.lastMonthTick = 1e6)),
  };
  for (const [name, damage] of Object.entries(breaks)) {
    const broken = structuredClone(save);
    damage(broken);
    const text = JSON.stringify(broken);
    assert.throws(() => hydrateCore(JSON.parse(text)), Error, name);
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: /u, name);
  }
  // The game would let these five move in, with prices that Rust does not know.
  const crowded = JSON.stringify({ ...save, population: save.population + 5 });
  hydrateCore(JSON.parse(crowded));
  assert.throws(() => engine.loadCity(crowded), /Prism city: people/u);
  engine.freeCity(engine.loadCity(JSON.stringify(save)));
  return Object.keys(breaks).length;
}

const FINANCE_TOWNS = 80;
const FINANCE_ROUNDS = 40;

/** What the game knows about its budget and land, as in `FinanceReport` of `abi.rs`. */
function financeReport(core) {
  const { width } = core.terrain;
  const { power, water } = core.utilitySnapshot;
  const { citywideServiceQuality, commercialServiceQuality } =
    core.neighborhoodSnapshot;
  core.refreshLandHousingMarket();
  const { landHousingMarket: market } = core;
  const zones = Object.entries(market.snapshot().zones);
  return {
    taxRates: core.taxes.getRates(),
    policy: core.developmentPolicySnapshot,
    power: power.serviceRatio,
    water: water.serviceRatio,
    waste: core.garbageSnapshot,
    serviceQuality: { citywideServiceQuality, commercialServiceQuality },
    demand: core.demandSnapshot,
    revenue: core.taxRevenue,
    settlement: core.economySnapshot,
    freightAccessibility: core.trafficSnapshot.jobAccessibility,
    waitingWaste: core.garbage.snapshotBacklog(),
    landPrices: Object.fromEntries(
      zones.map(([name, { zone, ...prices }]) => [name, prices]),
    ),
    lots: Object.fromEntries(
      core.lots.list().map((lot) => {
        const conditions = core.localParcelContextForLot(lot);
        const { roadAccessBonus: frontageAccessBonus } = conditions;
        const at = { ...conditions, frontageAccessBonus };
        const prices = market.parcelSignal(lot.zone, at);
        return [lot.x + lot.y * width, [conditions, prices]];
      }),
    ),
  };
}

/** Towns that tax, pay their bills and grow, on what people think of them. */
function compareFinances() {
  const random = new SeededRandom(4_808);
  const pick = (items) => items[random.nextInt(items.length)];
  const share = () => random.nextInt(1_000) / 999;
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < FINANCE_TOWNS; town++) {
    let core = townWithServices(random, town, town % 3 > 0);
    const { width, height } = core.terrain;
    const build = (kind) =>
      core.utilities.restore(
        [
          ...core.utilities.listFacilities(),
          {
            id: `utility:${core.utilities.getNextId()}`,
            type: kind,
            x: random.nextInt(width),
            y: random.nextInt(height),
          },
        ],
        core.utilities.getNextId() + 1,
      );
    for (let plant = random.nextInt(9); plant > 0; plant--)
      build(pick(["power", "water", "landfill"]));
    let city;
    let transit = { operatingCost: 0, fareRevenue: 0 };
    let personAccessibility = 1;
    const setOutlook = () => {
      personAccessibility = pick([share(), share(), 0.52, 1, 0]);
      core.mobilitySnapshot = { ...core.mobilitySnapshot, personAccessibility };
      core.mobility.consumeFiscalDelta = () => transit;
    };
    const load = (change = () => {}) => {
      const save = structuredClone(serializeCore(core));
      change(save);
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
      setOutlook();
    };
    // What the game measures elsewhere, and the city goes on with after it is loaded.
    const shuffle = (save) => {
      const { neighborhood } = save.serviceCached;
      neighborhood.citywideServiceQuality = share();
      neighborhood.commercialServiceQuality = share();
      const { employment } = save.economyDomain;
      employment.workforce = random.nextInt(4) * 90;
      employment.employed = random.nextInt(employment.workforce + 1);
      employment.totalJobs = employment.employed + random.nextInt(3) * 80;
      for (const outcome of save.traffic.outcomes)
        outcome.success = random.nextInt(2) > 0;
      if (random.nextInt(2)) save.treasury.balance = random.nextInt(4_000);
      else save.treasury.balance = 1e6;
    };
    const compare = (name) => {
      assertSame(name, financeReport(core), city.finances(personAccessibility));
      assertSame(
        `${name} money`,
        serializeCore(core).treasury,
        city.treasury(),
      );
      const { housingState, population } = serializeCore(core);
      const { population: residents, housingState: homes } = city.people();
      assertSame(`${name} people`, population, residents);
      assertSame(`${name} homes`, housingState, homes);
    };
    core.population.restore(
      Math.floor(core.buildings.residentialCapacity() * share() * 1.1),
    );
    core.restoreHousingState();
    load(shuffle);
    compare(`finances ${town} loaded`);
    let tick = 0;
    for (let round = 0; round < FINANCE_ROUNDS; round++) {
      const name = `finances ${town}, round ${round}`;
      if (random.nextInt(9) === 0) {
        for (const lot of core.lots.list())
          if (!core.buildings.getAt(lot.x, lot.y) && random.nextInt(4) === 0)
            placeBuilding(
              random,
              core,
              0,
              lot,
              pick(BUILDING_VARIANTS[lot.zone]),
            );
        core.reconcileHouseholds();
        load((save) => {
          shuffle(save);
          shuffleListings(random, save);
        });
        count("saves loaded");
      }
      if (random.nextInt(4) === 0) {
        const rates = {
          residential: share() / 4,
          commercial: share() / 4,
          industrial: pick([0, 0.25, share() / 4]),
        };
        core.taxes.restoreRates(rates);
        city.setTaxes(rates);
      }
      if (random.nextInt(4) === 0) {
        const policy = {
          densityBonus: random.nextInt(2),
          affordableHousingShare: share() * 0.3,
          developmentFeeRate: share() * 0.2,
          permittingCostReduction: share() * 0.5,
          redevelopmentAffordableFloor: 0.75 + share() * 0.25,
          lowerIncomeRelocationProtection: 0.5 + share() * 0.5,
        };
        core.developmentPolicy.restore(policy);
        city.setPolicy(policy);
      }
      if (random.nextInt(3) === 0) {
        transit = {
          operatingCost: pick([0, share() * 900]),
          fareRevenue: pick([0, share() * 900]),
        };
        setOutlook();
      }
      tick += 50;
      core.clock.tick = tick;
      const before = core.population.population;
      const { length: postings } = core.treasury.transactions;
      core.evaluateCoreCityLoop();
      city.runRound(tick, {
        personAccessibility,
        transitCost: transit.operatingCost,
        transitFares: transit.fareRevenue,
      });
      compare(name);
      assertSame(
        `${name} payment`,
        core.services.fiscalPaymentRatio,
        city.services().fiscalPaymentRatio,
      );
      const change = Math.sign(core.population.population - before);
      if (change) count(change > 0 ? "people come" : "people leave");
      const { unpaidOperatingCost, paidOperatingCost } = core.economySnapshot;
      if (unpaidOperatingCost > 0 && paidOperatingCost > 0) count("unpaid");
      if (core.treasury.transactions.length - postings > 2) count("fares");
      const { serviceRatio, processed } = core.garbageSnapshot;
      const isOld = !core.services.listFacilities().length;
      if (isOld && serviceRatio < 1 && processed > 0) count("full landfills");
      for (const lot of core.lots.list())
        count(core.localParcelContextForLot(lot).zoningMaxIntensity);
      core.reconcileHouseholds();
      city.followResidents();
    }
    engine.freeCity(city);
  }
  for (const what of [
    "saves loaded",
    "people come",
    "people leave",
    "fares",
    "unpaid",
    "full landfills",
    "low",
    "medium",
    "high",
  ])
    assert.ok(happened.get(what) > 20, `${what} is covered`);
  return `${FINANCE_TOWNS * FINANCE_ROUNDS} rounds of finances`;
}

/** The numbers of a project that are the same in all that `crowd` adds. */
const PRO_FORMA = {
  landAcquisition: 0,
  demolition: 0,
  hardCost: 0,
  sitePreparation: 0,
  softCost: 0,
  fees: 0,
  delayTicks: 0,
  leaseUpTicks: 100,
  netOperatingIncome: 0,
  capRate: 0.05,
  value: 0,
  equity: 0,
  rate: 0.05,
  debtServiceCoverage: 1,
  irr: 0,
  equityMultiple: 1,
};
/** The names of owners start like this. */
const OWNERS = [
  "firm:",
  "landlord:",
  "investor:",
  "institutional:",
  "household:",
  "developer:other-",
  "city:",
  "municipal-",
  "government:",
];
const BUILDER_TOWNS = 60;
const AUCTIONS = 60;

/** What the last auction in the game was about, in the form that Rust gives it. */
function lastAuction(core, opportunities) {
  const places = opportunities.map(({ lotId, definitionId, candidateId }) =>
    [lotId, definitionId, candidateId].join(),
  );
  const developers = core.developerMarket.listDevelopers().map(({ id }) => id);
  const shorten = (bid) => {
    const { id, zone, buildingId, riskPenalty, ...rest } = bid;
    const { definitionId, lotId, physicalCandidateId, developerId } = bid;
    // Whoever is not ready to take a risk does not bid.
    assert.equal(riskPenalty, 0);
    return {
      ...rest,
      opportunity: places.indexOf(
        [lotId, definitionId, physicalCandidateId].join(),
      ),
      developer: developers.indexOf(developerId),
    };
  };
  const { developerMarket: market } = core;
  return {
    opportunities: opportunities.map((opportunity) => {
      const { definitionId, candidateId, ...project } = opportunity;
      const { typologyId, siteId, zone, ...rest } = project;
      const known = ["lotId", ...PROJECT_FIELDS].map((name) => [
        name,
        rest[name],
      ]);
      const place = candidateId
        ? { definitionId, candidateId }
        : { definitionId };
      return { ...place, ...Object.fromEntries(known) };
    }),
    bids: market.lastBids().map((bid) => {
      const { lotId, definitionId, developerId, ...rest } = shorten(bid);
      const { physicalCandidateId, ...numbers } = rest;
      return numbers;
    }),
    awards: market.lastAwards().map((award) => {
      const { definitionId, awardTick, ...rest } = shorten(award);
      return rest;
    }),
    decisions: market.lastAwards().map(({ lotId }) => {
      const { stage, reason } = market.auditLot(lotId).outcome;
      return stage === "cleared" ? { stage } : { stage, reason };
    }),
  };
}

const PROJECT_FIELDS = [
  "legal",
  "feasible",
  "landValue",
  "accessScore",
  "achievableRent",
  "rentableCapacity",
  "grossPotentialRent",
  "vacancyRate",
  "effectiveGrossIncome",
  "operatingExpenses",
  "propertyTaxes",
  "netOperatingIncome",
  "hardConstructionCost",
  "softCosts",
  "sitePreparationCost",
  "preFinanceDevelopmentCost",
  "marketFinancingCost",
  "totalDevelopmentCost",
  "capRate",
  "stabilizedValue",
  "yieldOnCost",
  "returnOnCost",
  "residualLandValue",
  "riskScore",
  "rejectionReasons",
];

/** Which homes the game would replace, as in `Redevelopment` in Rust. */
function redevelopment(core) {
  core.refreshLandHousingMarket();
  core.refreshHousingTenure();
  core.refreshHousingChoice();
  const { parcels, ...totals } = core.refreshRedevelopmentPressure();
  const { decisions, opportunities, ...room } =
    core.refreshRedevelopmentExecution();
  assert.equal(
    opportunities.length,
    decisions.filter(({ reason }) => reason === "admitted").length,
  );
  return {
    ...totals,
    ...room,
    parcels: parcels.map(
      ({ buildingId, existingDefinitionId, ...parcel }) => parcel,
    ),
    decisions: decisions.map(({ lotId, reason }) => [lotId, reason]),
  };
}

/** Towns where developers compete, build, replace homes and get their money back. */
function compareBuilders() {
  const random = new SeededRandom(9_173);
  const pick = (items) => items[random.nextInt(items.length)];
  const share = () => random.nextInt(1_000) / 999;
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < BUILDER_TOWNS; town++) {
    let core = townWithServices(
      random,
      town,
      town % 4 > 0,
      town % 3 ? "plain" : pick(WORLD_FORM_PRESETS),
    );
    const { width, height } = core.terrain;
    // Room to build. Some towns start empty.
    const isKept = () => town % 4 !== 1 && random.nextInt(3);
    core.buildings.restore(core.buildings.list().filter(isKept));
    core.utilities.restore(
      ["power", "water"].map((type, at) => ({
        id: `utility:${at + 1}`,
        type,
        x: random.nextInt(width),
        y: random.nextInt(height),
      })),
      3,
    );
    let city;
    let opportunities;
    let personAccessibility = 1;
    const setOutlook = () => {
      core.mobilitySnapshot = { ...core.mobilitySnapshot, personAccessibility };
      const { developerMarket: market } = core;
      const allocate = market.allocate.bind(market);
      market.allocate = (list, context) => {
        opportunities = list;
        return allocate(list, context);
      };
    };
    const load = (change, serialize = serializeCore) => {
      const save = structuredClone(serialize(core));
      change(save);
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
      setOutlook();
    };
    const good = () => (random.nextInt(8) ? 0.8 + share() / 5 : share());
    /** Permits that somebody asked for long ago. */
    const permitSome = ({ planning, clock: { tick } }) => {
      const known = new Set(planning.entitlements.map(({ key }) => key));
      const places = [
        ...core.cadastre.listParcels().map(({ id }) => id),
        ...core.lots.list().map(({ id }) => id),
      ];
      for (const lotId of places)
        for (const zone of ["residential", "commercial", "industrial"])
          for (const { id: definitionId } of BUILDING_VARIANTS[zone]) {
            const key = `${lotId}|${definitionId}`;
            if (known.has(key) || !random.nextInt(4)) continue;
            planning.filed++;
            planning.entitlements.push({
              key,
              lotId,
              definitionId,
              zone,
              variance: false,
              filedTick: tick,
              zoningTick: tick,
              reviewTick: tick,
              permitTick: tick,
              expiresTick: tick + 50 + random.nextInt(400),
            });
          }
    };
    const shuffle = (save) => {
      const { neighborhood } = save.serviceCached;
      neighborhood.citywideServiceQuality = good();
      neighborhood.commercialServiceQuality = good();
      for (const name of ["power", "water"])
        save.cached.utilities[name].serviceRatio = good();
      for (const zone of ["residential", "commercial", "industrial"])
        save.cached.demand[zone] = good();
      for (const developer of save.developmentMarket.developers)
        if (random.nextInt(4) === 0) {
          developer.availableCapital = random.nextInt(
            pick([30_000, 60_000, 120_000, 60_000_000]),
          );
          developer.maxConcurrentProjects = 1 + random.nextInt(9);
        }
      shuffleListings(random, save);
      shuffleOwners(random, save);
      permitSome(save);
      crowd(random, save);
    };
    const compare = (name) => {
      const { market, redevelopment: homes } =
        city.projects(personAccessibility);
      assertSame(`${name} homes to replace`, redevelopment(core), homes);
      core.reconcileCanonicalBuildingProjection();
      compareBuildings(name, core, city);
      const save = JSON.parse(JSON.stringify(serializeCore(core)));
      assertSame(`${name} developers`, save.developmentMarket, market);
      assertSame(
        `${name} people`,
        save.housingState,
        city.people().housingState,
      );
      compareProperty(name, save, city);
    };
    core.population.restore(
      Math.floor(core.buildings.residentialCapacity() * pick([1, share()])),
    );
    core.restoreHousingState();
    core.reconcileHouseholds();
    load(shuffle);
    let tick = 0;
    for (let auction = 0; auction < AUCTIONS; auction++) {
      const name = `builders ${town}, auction ${auction}`;
      if (random.nextInt(6) === 0) {
        const old = pick([
          serializeCoreV11,
          serializeCoreV14,
          serializeCoreV21,
        ]);
        if (random.nextInt(4)) load(shuffle);
        else load(forgetConstructionDebts, old);
        count("saves loaded");
      }
      if (random.nextInt(6) === 0) {
        personAccessibility = pick([good(), 0.3, 0.6, 1]);
        setOutlook();
      }
      if (random.nextInt(8) === 0) {
        const rate = () => pick([0, 0.05, share() / 4]);
        const rates = {
          residential: rate(),
          commercial: rate(),
          industrial: rate(),
        };
        core.taxes.restoreRates(rates);
        city.setTaxes(rates);
        const policy = {
          densityBonus: random.nextInt(2),
          affordableHousingShare: pick([0, share() * 0.3]),
          developmentFeeRate: pick([0, share() * 0.2]),
          permittingCostReduction: share() * 0.5,
          redevelopmentAffordableFloor: 0.75 + share() * 0.25,
          lowerIncomeRelocationProtection: 0.5 + share() * 0.5,
        };
        core.developmentPolicy.restore(policy);
        city.setPolicy(policy);
      }
      if (random.nextInt(15) === 0) {
        const building = pick([...core.buildings.list(), undefined]);
        if (building) {
          const { x, y, zone } = building;
          count(`${building.status} torn down`);
          assert.ok(core.bulldozeAt(x, y).ok);
          city.bulldozeAt(x, y);
          if (zone === "residential") {
            city.rehome(personAccessibility);
            compare(`${name} torn down`);
          }
        }
      }
      tick += 10;
      core.clock.tick = tick;
      const stakes = core.developerMarket.listCommitments().length;
      core.buildings.tick(tick);
      core.developerMarket.advance(tick);
      count("paid", stakes - core.developerMarket.listCommitments().length);
      city.advanceProjects(tick);
      if (random.nextInt(3) === 0) {
        core.population.update(core.buildings.residentialCapacity(), 0.9);
        city.grow(0.9);
      }
      const before = core.buildings.list().length;

      core.evaluateDevelopmentMarket();
      city.build(tick, personAccessibility);
      const last = city.projects(personAccessibility).auction;
      const known = lastAuction(core, opportunities);
      for (const part of ["opportunities", "bids", "awards", "decisions"])
        assertSame(`${name} ${part}`, known[part], last[part]);
      core.reconcileCanonicalBuildingProjection();
      city.settleBuildings();
      compare(name);
      if (tick % 50 === 0) {
        core.advanceRealEstate();
        city.runPropertyMonth(tick);
        const save = JSON.parse(JSON.stringify(serializeCore(core)));
        compareProperty(`${name} month`, save, city);
      }
      const { decisions } = last;
      for (const { stage, reason } of decisions) count(reason ?? stage);
      const approved = decisions.filter(({ stage }) => stage === "cleared");
      const added = core.buildings.list().length - before;
      count("replaced", approved.length - added);
      for (const { rejectionReasons } of opportunities)
        for (const reason of rejectionReasons) count(reason);
      for (const [, verdict] of redevelopment(core).decisions) count(verdict);
      core.reconcileHouseholds();
      city.followResidents();
    }
    engine.freeCity(city);
  }
  if (process.env.SEEN) console.log(happened);
  for (const what of [
    "saves loaded",
    "paid",
    "replaced",
    "occupied torn down",
    "construction torn down",
    "concept",
    "variance",
    "planning-review",
    "permit",
    "no-contractor",
    "no-lender",
    "no-equity",
    "lower-income-protection",
    "active-commitment",
    "affordable-capacity",
    "physical-capacity",
    "unplaced-residents",
  ])
    assert.ok(happened.has(what), `${what} is covered`);
  return `${BUILDER_TOWNS * AUCTIONS} auctions`;
}

const RENEWAL_TOWNS = 60;
const RENEWAL_YEARS = 12;

/** How old and worn buildings are. */
function wearDown(random, save) {
  const share = () => random.nextInt(1_000) / 999;
  for (const building of save.buildingsV2) {
    if (random.nextInt(4) === 0) continue;
    const { lifecycle, grossFloorAreaM2: area } = building;
    const worst = random.nextInt(3) ? 0 : 60;
    for (const part of [
      "condition",
      "structuralCondition",
      "systemsCondition",
      "exteriorCondition",
    ])
      lifecycle[part] = worst + share() * (100 - worst);
    lifecycle.effectiveAge = share() * 160;
    lifecycle.ageTicks = random.nextInt(30_000);
    lifecycle.maintenanceBacklog = random.nextInt(2) ? area * share() * 900 : 0;
    lifecycle.deferredMaintenanceTicks = random.nextInt(3) * 50;
    lifecycle.vacancyDurationTicks = random.nextInt(3_000);
    lifecycle.distressScore = share() * 100;
    if (building.status === "occupied" && random.nextInt(12) === 0)
      building.status = random.nextInt(2) ? "vacant" : "abandoned";
  }
}

/** Towns whose buildings age and are renovated, and whose land changes in value. */
function compareRenewal() {
  const random = new SeededRandom(6_421);
  const pick = (items) => items[random.nextInt(items.length)];
  const share = () => random.nextInt(1_000) / 999;
  const happened = new Map();
  const count = (what, times = 1) => {
    if (times) happened.set(what, (happened.get(what) ?? 0) + times);
  };
  for (let town = 0; town < RENEWAL_TOWNS; town++) {
    let core = townWithServices(
      random,
      town,
      town % 4 > 0,
      town % 3 ? "plain" : pick(WORLD_FORM_PRESETS),
    );
    const { width, height } = core.terrain;
    if (town % 5)
      core.utilities.restore(
        ["power", "water"].map((type, at) => ({
          id: `utility:${at + 1}`,
          type,
          x: random.nextInt(width),
          y: random.nextInt(height),
        })),
        3,
      );
    let city;
    let personAccessibility = 1;
    const good = () => (random.nextInt(4) ? 0.8 + share() / 5 : share());
    const load = (change) => {
      const save = structuredClone(serializeCore(core));
      change(save);
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
      core.mobilitySnapshot = { ...core.mobilitySnapshot, personAccessibility };
    };
    const shuffle = (save) => {
      const { neighborhood } = save.serviceCached;
      neighborhood.citywideServiceQuality = good();
      neighborhood.commercialServiceQuality = good();
      for (const name of ["power", "water"])
        save.cached.utilities[name].serviceRatio = good();
      for (const zone of ["residential", "commercial", "industrial"])
        save.cached.demand[zone] = good();
      shuffleOwners(random, save);
      const { holdings } = save.propertyMarket;
      const known = new Set(holdings.map(({ parcelId }) => parcelId));
      for (const { id: parcelId } of core.cadastre.listParcels())
        if (!known.has(parcelId) && random.nextInt(9) === 0)
          holdings.push({
            parcelId,
            ownerId: `${pick(["owner:", "owner:", "firm:"])}${parcelId}`,
            reservationValue: random.nextInt(1_000_000) / 100,
          });
      wearDown(random, save);
    };
    if (random.nextInt(3) === 0)
      core.world.runDesignStorm({
        id: "storm",
        durationHours: 1 + random.nextInt(24),
        rainfallMm: 20 + random.nextInt(300),
      });
    core.population.restore(
      Math.floor(
        core.buildings.residentialCapacity() *
          pick([0, 0.05, 0.1, 0.2, share(), 1]),
      ),
    );
    core.restoreHousingState();
    core.reconcileHouseholds();
    core.reconcileCanonicalBuildingProjection();
    core.developmentPolicy.restore({
      densityBonus: random.nextInt(2),
      affordableHousingShare: 0,
      developmentFeeRate: 0,
      permittingCostReduction: 0.5,
      redevelopmentAffordableFloor: 0.75,
      lowerIncomeRelocationProtection: 0.5,
    });
    load(shuffle);
    const loop = core.urbanFabricLoop;
    assert.ok(loop, "the loop has a name");
    let tick = 0;
    const compare = (name) => {
      const report = city.renewal();
      for (const use of report.highestBestUse) use.bestStrategy ??= "none";
      assertSame(`${name} report`, core.urbanFabricLive, report);
      compareBuildings(name, core, city);
      const save = JSON.parse(JSON.stringify(serializeCore(core)));
      compareProperty(name, save, city);
    };
    for (let step = 1; step <= RENEWAL_YEARS * 25; step++) {
      tick += 10;
      core.clock.tick = tick;
      const name = `renewal ${town}, tick ${tick}`;
      if (random.nextInt(60) === 0) {
        load(random.nextInt(3) ? () => {} : shuffle);
        count("saves loaded");
      }
      if (random.nextInt(60) === 0) {
        personAccessibility = pick([good(), 0.3, 0.6, 1]);
        core.mobilitySnapshot = {
          ...core.mobilitySnapshot,
          personAccessibility,
        };
      }
      if (random.nextInt(40) === 0) {
        const building = pick([...core.buildings.list(), undefined]);
        if (building && core.bulldozeAt(building.x, building.y).ok) {
          city.bulldozeAt(building.x, building.y);
          if (building.zone === "residential") city.rehome(personAccessibility);
          compare(`${name} torn down`);
        }
      }
      core.urbanFabricLoop.advanceRenovations(tick);
      city.advanceRenovations(tick);
      if (tick % 50 === 0) {
        core.urbanFabricLoop.advanceLifecycle(tick);
        city.ageBuildings(tick);
        compare(`${name} aged`);
      }
      if (tick % 250 === 0) {
        const before = { ...core.urbanFabricLive };
        redevelopment(core); // The game keeps old prices until the next city round.
        core.urbanFabricLoop.advanceMarket(tick);
        city.runLandMarket(tick, personAccessibility);
        compare(`${name} market`);
        const { highestBestUse, ...after } = core.urbanFabricLive;
        for (const { bestStrategy, alternatives } of highestBestUse) {
          count(`best is ${bestStrategy}`);
          for (const { strategy, eligible } of alternatives)
            if (eligible) count(`${strategy} is possible`);
        }
        count("assemblies", after.assemblyCandidates);
        for (const what of [
          "renovationsStarted",
          "conversionsStarted",
          "holdingsRegistered",
          "holdingsReleased",
        ])
          count(what, after[what] - before[what]);
        for (const { project } of core.buildings.listV2())
          if (project?.startedTick === tick)
            count(`${project.kind} ${project.renovationScope}`);
      }
      const done = core.urbanFabricLive.renovationsCompleted;
      assert.equal(city.renewal().renovationsCompleted, done);
      if (tick === RENEWAL_YEARS * 250) count("renovationsCompleted", done);
    }
    engine.freeCity(city);
  }
  if (process.env.SEEN) console.log(happened);
  for (const what of [
    "saves loaded",
    "best is none",
    "best is hold",
    "best is renovate",
    "best is convert",
    "best is redevelop",
    "best is assemble",
    "renovation light",
    "renovation major",
    "renovation gut",
    "adaptive-reuse gut",
    "renovationsCompleted",
    "holdingsRegistered",
    "holdingsReleased",
  ])
    assert.ok(happened.has(what), `${what} is covered`);
  return `${RENEWAL_TOWNS * RENEWAL_YEARS} years of buildings and land`;
}

/** What homes ask, and how many were taken a month ago. */
function shuffleListings(random, save) {
  const premium = () => 6_000 + random.nextInt(12_001);
  save.propertyMarkets.listings = save.buildings.items
    .filter(({ zone }) => zone === "residential" && random.nextInt(4))
    .map(({ id }) => ({
      buildingId: id,
      rentPremium: premium(),
      pricePremium: premium(),
      rented: random.nextInt(30),
      owned: random.nextInt(12),
      leases: random.nextInt(9),
      sales: random.nextInt(9),
    }));
}

/** Who owns the parcels under buildings, and sales that are not in the ledger yet. */
function shuffleOwners(random, save) {
  const pick = (items) => items[random.nextInt(items.length)];
  const { propertyMarket: land } = save;
  const parcels = save.buildingsV2.flatMap(({ parcelIds }) => parcelIds);
  const known = new Set(land.holdings.map(({ parcelId }) => parcelId));
  const ownerOf = (parcelId) =>
    pick([
      `owner:${parcelId}`,
      `owner:${parcelId}`,
      `${pick(OWNERS)}${random.nextInt(9)}`,
      pick(save.developmentMarket.developers).id,
    ]);
  for (const parcelId of new Set(parcels))
    if (!known.has(parcelId) && random.nextInt(4))
      land.holdings.push({
        parcelId,
        ownerId: ownerOf(parcelId),
        reservationValue: 1,
      });
  if (!land.holdings.length) return;
  for (let left = random.nextInt(4); left > 0; left--) {
    const holding = pick(land.holdings);
    const buyerId = ownerOf(holding.parcelId);
    if (buyerId === holding.ownerId) continue;
    const price = random.nextInt(9) ? random.nextInt(9_000_000) / 100 : 0;
    land.transactions.push({
      id: `property:tx:${land.nextTransactionId++}`,
      tick: save.clock.tick,
      parcelIds: [holding.parcelId],
      buyerId,
      sellerId: holding.ownerId,
      purpose: "assembly",
      price,
      landValue: price,
      improvementValue: 0,
    });
    holding.ownerId = buyerId;
  }
}

/** Saves before V22 did not have the loans of developers in the ledger. */
function forgetConstructionDebts(save) {
  for (const project of save.developmentFinance?.projects ?? []) {
    delete project.postedDrawCents;
    delete project.postedInterestCents;
  }
  for (const owner of save.realEstate?.owners ?? [])
    delete owner.constructionDebtCents;
}

/** Adds large projects that keep contractors and lenders busy. */
function crowd(random, save) {
  const { developmentFinance: finance, developmentMarket: market } = save;
  const { tick } = save.clock;
  const { contractors, lenders } = DEVELOPMENT_FINANCE_RULES;
  const isFree = (key) => (item) =>
    finance.projects.every((project) => project[key] !== item.id);
  const free = contractors.filter(isFree("contractorId"));
  const banks = lenders.filter(isFree("lenderId"));
  const staked = new Set(market.commitments.map(({ lotId }) => lotId));
  const buildings = save.buildings.items.filter(
    ({ lotId, developerId }) => !staked.has(lotId) && !developerId,
  );
  let left = random.nextInt(6);
  while (left-- && free.length && banks.length && buildings.length) {
    const [building] = buildings.splice(random.nextInt(buildings.length), 1);
    const contractor = free.pop();
    const lender = banks.pop();
    const { id: buildingId, lotId, definitionId } = building;
    const developer =
      market.developers[random.nextInt(market.developers.length)];
    const awardId = `development:crowd:${tick}:${lotId}`;
    finance.admitted++;
    const ticks = 10 + random.nextInt(90);
    const equity = random.nextInt(100_000);
    const loan = lender.maxExposure - random.nextInt(200_000);
    developer.committedCapital += equity;
    const common = { awardId, buildingId, developerId: developer.id };
    market.commitments.push({
      ...common,
      lotId,
      definitionId,
      equity,
      awardTick: tick,
      completionTick: tick + ticks,
      releaseTick: tick + ticks + random.nextInt(60),
      expectedReturn: 0.1,
    });
    finance.projects.push({
      ...common,
      lenderId: lender.id,
      contractorId: contractor.id,
      crews: contractor.crews - random.nextInt(3),
      startTick: tick,
      completionTick: tick + ticks,
      escalation: 0,
      proForma: {
        ...PRO_FORMA,
        loan,
        interestCarry: random.nextInt(300_000),
        totalCost: loan + equity,
        scheduleTicks: ticks,
      },
      postedDrawCents: 0,
      postedInterestCents: 0,
    });
  }
}

function compareProperty(name, save, city) {
  const property = city.property();
  for (const part of Object.keys(property))
    assertSame(`${name} ${part}`, save[part], property[part]);
}

/** Damages the budget of a town. */
function compareBrokenFinances() {
  const random = new SeededRandom(89);
  const core = townWithServices(random, 1, false);
  core.evaluateCoreCityLoop();
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const policy = (name, value) => (save) => {
    save.developmentPolicy[name] = value;
  };
  const breaks = {
    "taxes too high": (save) => (save.taxes.rates.commercial = 0.26),
    "taxes below zero": (save) => (save.taxes.rates.residential = -0.01),
    "taxes without a number": (save) => (save.taxes.rates.industrial = null),
    "half a bonus": policy("densityBonus", 0.5),
    "too many affordable homes": policy("affordableHousingShare", 0.31),
    "fees too high": policy("developmentFeeRate", 0.21),
    "permits too cheap": policy("permittingCostReduction", 0.6),
    "floor too low": policy("redevelopmentAffordableFloor", 0.7),
    "too little protection": policy("lowerIncomeRelocationProtection", 0.4),
    "less than no waste": ({ garbage }) => (garbage.backlog[0][1] = -1),
  };
  for (const [name, damage] of Object.entries(breaks)) {
    const broken = structuredClone(save);
    damage(broken);
    const text = JSON.stringify(broken);
    assert.throws(() => hydrateCore(JSON.parse(text)), Error, name);
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: /u, name);
  }
  engine.freeCity(engine.loadCity(JSON.stringify(save)));
  return Object.keys(breaks).length;
}

/** Saves with owners, homes, loans or permits that cannot be right. */
function compareBrokenProperty() {
  const random = new SeededRandom(101);
  const core = townWithServices(random, 1, false);
  core.reconcileHouseholds();
  core.reconcileCanonicalBuildingProjection();
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  shuffleListings(random, save);
  while (save.propertyMarket.transactions.length < 2)
    shuffleOwners(random, save);
  while (save.developmentFinance.projects.length < 2) crowd(random, save);
  const { transactions } = save.propertyMarket;
  const [{ id: buildingId }] = save.buildings.items.filter(
    ({ zone }) => zone === "residential",
  );
  const owner = (ownerId, rest) => ({
    ownerId,
    kind: "household",
    cash: 0,
    debt: 0,
    constructionDebtCents: 0,
    purchases: 0,
    sales: 0,
    ...rest,
  });
  save.realEstate.owners = [
    owner("firm:a", { kind: "firm", cash: 100, debt: 50 }),
    owner("household:b"),
  ];
  save.realEstate.balances.lenders = -100;
  save.realEstate.lastPostedTransaction = 1;
  save.propertyMarkets.comparables = [
    { tick: 0, buildingId, units: 1, pricePerUnit: 9, appraisalPerUnit: 9 },
  ];
  const mortgage = {
    loanId: "mortgage:1",
    buildingId,
    band: "middle",
    principal: 1_000_000,
    balance: 900_000,
    rate: 50_000,
    payment: 5_000,
    originatedTick: 0,
    monthsPaid: 3,
  };
  save.mortgages.loans = [mortgage, { ...mortgage, loanId: "mortgage:2" }];
  save.mortgages.nextLoan = 3;
  const permit = {
    key: "lot:1,1|residential_cottage",
    lotId: "lot:1,1",
    definitionId: "residential_cottage",
    zone: "residential",
    variance: false,
    filedTick: 1,
    zoningTick: 2,
    reviewTick: 3,
    permitTick: 4,
    expiresTick: 5,
  };
  const approval = {
    awardId: "development:1",
    key: permit.key,
    variance: false,
    filedTick: 1,
    permitTick: 2,
    startTick: 3,
  };
  Object.assign(save.planning, {
    entitlements: [permit],
    approvals: [approval],
    filed: 3,
    variances: 1,
    started: 1,
    expired: 1,
  });
  const eviction = {
    tick: 0,
    buildingId,
    awardId: "development:1",
    displacedRenters: 1,
    displacedOwners: 1,
    assistance: 1,
    buyouts: 1,
    loansRepaid: 1,
  };
  save.redevelopmentSafeguards.cases = [eviction];
  save.redevelopmentSafeguards.approved = 1;

  const set = (path, value) => (save) => {
    const names = path.split(".");
    const last = names.pop();
    names.reduce((part, name) => part[name], save)[last] = value;
  };
  const twice = (path) => (save) => {
    const list = path.split(".").reduce((part, name) => part[name], save);
    list.push(structuredClone(list[0]));
  };
  const crews = (count) => (save) => {
    const { projects } = save.developmentFinance;
    projects[1].contractorId = projects[0].contractorId;
    projects[0].crews = projects[1].crews = count;
  };
  const loans = (save) => {
    const { projects } = save.developmentFinance;
    projects[1].lenderId = projects[0].lenderId;
  };
  const project = "developmentFinance.projects.0";
  const count = (path, highest) => ({
    [`${path} below zero`]: set(path, -1),
    [`half of ${path}`]: set(path, 0.5),
    [`${path} beyond all numbers`]: set(path, 2 ** 53),
    ...(highest === undefined
      ? {}
      : { [`${path} too high`]: set(path, highest) }),
  });
  const breaks = {
    "nothing wrong": () => {},
    ...count("realEstate.owners.0.debt"),
    ...count("realEstate.owners.0.purchases"),
    ...count("realEstate.owners.0.sales"),
    ...count("realEstate.owners.0.constructionDebtCents", 5),
    ...count("realEstate.lastPostedTransaction", transactions.length + 1),
    ...count("realEstate.transfers"),
    ...count("realEstate.transferVolume"),
    ...count("realEstate.transferTaxes"),
    "money from nowhere": set("realEstate.owners.1.cash", 7),
    "money from lenders": set("realEstate.balances.lenders", 7),
    "an owner of no kind": set("realEstate.owners.0.kind", "ghost"),
    "an owner without a name": set("realEstate.owners.1.ownerId", ""),
    "an owner twice": twice("realEstate.owners"),
    ...count("propertyMarkets.listings.0.rentPremium", 18_001),
    ...count("propertyMarkets.listings.0.pricePremium", 5_999),
    ...count("propertyMarkets.listings.0.rented"),
    ...count("propertyMarkets.listings.0.owned"),
    ...count("propertyMarkets.listings.0.leases"),
    ...count("propertyMarkets.listings.0.sales"),
    "a listing twice": twice("propertyMarkets.listings"),
    ...count("propertyMarkets.priceIndex", 16_001),
    "a price index that is too low": set("propertyMarkets.priceIndex", 5_999),
    ...count("propertyMarkets.leasesSigned"),
    ...count("propertyMarkets.homesSold"),
    ...count("propertyMarkets.rentCollected"),
    ...count("propertyMarkets.saleVolume"),
    ...count("propertyMarkets.comparables.0.tick"),
    ...count("propertyMarkets.comparables.0.units", 0),
    ...count("propertyMarkets.comparables.0.pricePerUnit"),
    ...count("propertyMarkets.comparables.0.appraisalPerUnit", 0),
    "too many sales": ({ propertyMarkets: { comparables } }) => {
      while (comparables.length < 49) comparables.push({ ...comparables[0] });
    },
    ...count("mortgages.nextLoan", 2),
    ...count("mortgages.originated"),
    ...count("mortgages.originatedVolume"),
    ...count("mortgages.cashPurchases"),
    ...count("mortgages.interestPaid"),
    ...count("mortgages.principalRepaid"),
    ...count("mortgages.prepaid"),
    ...count("mortgages.rejectedApplications.upper"),
    ...count("mortgages.loans.0.principal", 899_999),
    ...count("mortgages.loans.0.balance", 0),
    ...count("mortgages.loans.0.rate", 1_000_001),
    ...count("mortgages.loans.0.payment", 4_166),
    ...count("mortgages.loans.0.originatedTick"),
    ...count("mortgages.loans.0.monthsPaid", 721),
    "a loan twice": twice("mortgages.loans"),
    "a loan with another name": set("mortgages.loans.0.loanId", "loan:1"),
    "a loan of nobody": set("mortgages.loans.0.band", "rich"),
    ...count(`${project}.crews`, 9),
    ...count(`${project}.startTick`, 1),
    ...count(`${project}.completionTick`, 1),
    ...count(`${project}.postedDrawCents`, 1),
    ...count(`${project}.postedInterestCents`, 1),
    ...count(`${project}.proForma.delayTicks`, 1),
    ...count(`${project}.proForma.scheduleTicks`, 1),
    "too much escalation": set(`${project}.escalation`, 0.31),
    "escalation below zero": set(`${project}.escalation`, -0.1),
    "a loan below zero": set(`${project}.proForma.loan`, -1),
    "a loan for more than the costs": set(`${project}.proForma.totalCost`, 9),
    "interest below zero": set(`${project}.proForma.interestCarry`, -1),
    "more interest than loan": set(`${project}.proForma.interestCarry`, 1e8),
    "a value without a number": set(`${project}.proForma.value`, null),
    "an unknown lender": set(`${project}.lenderId`, "lender:nobody"),
    "an unknown contractor": set(`${project}.contractorId`, "contractor:no"),
    "a project of another developer": set(`${project}.developerId`, "firm:a"),
    "a project without an award": set(`${project}.awardId`, "development:9"),
    "a project twice": twice("developmentFinance.projects"),
    "more crews than there are": crews(5),
    "loans of more than a lender has": loans,
    ...count("developmentFinance.admitted", 1),
    ...count("developmentFinance.completed", 9),
    ...count("developmentFinance.cancelled", 9),
    ...count("developmentFinance.deferredForContractors"),
    ...count("developmentFinance.refusedFinancing"),
    ...count("developmentFinance.refusedEquity"),
    ...count("planning.entitlements.0.filedTick", 3),
    ...count("planning.entitlements.0.zoningTick", 0),
    ...count("planning.entitlements.0.reviewTick", 1),
    ...count("planning.entitlements.0.permitTick", 2),
    ...count("planning.entitlements.0.expiresTick", 3),
    "a permit for another lot": set("planning.entitlements.0.lotId", "lot:2,1"),
    "a permit twice": twice("planning.entitlements"),
    "a permit in no zone": set("planning.entitlements.0.zone", "park"),
    ...count("planning.approvals.0.filedTick", 3),
    ...count("planning.approvals.0.permitTick", 0),
    ...count("planning.approvals.0.startTick", 1),
    "an approval of nothing": set("planning.approvals.0.awardId", ""),
    "an approval twice": twice("planning.approvals"),
    ...count("planning.filed", 2),
    ...count("planning.variances", 4),
    ...count("planning.expired", 2),
    ...count("planning.started", 2),
    ...count("planning.financingFailed"),
    ...count("redevelopmentSafeguards.cases.0.tick"),
    ...count("redevelopmentSafeguards.cases.0.displacedRenters"),
    ...count("redevelopmentSafeguards.cases.0.displacedOwners"),
    ...count("redevelopmentSafeguards.cases.0.assistance"),
    ...count("redevelopmentSafeguards.cases.0.buyouts"),
    ...count("redevelopmentSafeguards.cases.0.loansRepaid"),
    ...count("redevelopmentSafeguards.approved", 0),
    ...count("redevelopmentSafeguards.displacedRenters"),
    ...count("redevelopmentSafeguards.displacedOwners"),
    ...count("redevelopmentSafeguards.assistancePaid"),
    ...count("redevelopmentSafeguards.buyoutsPaid"),
    ...count("redevelopmentSafeguards.blocked.net-loss-of-homes"),
    "too many evictions": ({ redevelopmentSafeguards: safeguards }) => {
      safeguards.approved = 25;
      safeguards.cases = Array(25).fill(eviction);
    },
    "a sale out of order": set("propertyMarket.transactions.0.id", "deal:1"),
    "a sale to the same": set(
      "propertyMarket.transactions.0.buyerId",
      transactions[0].sellerId,
    ),
    "a sale below zero": set("propertyMarket.transactions.0.price", -1),
    "a sale for more than its parts": ({ propertyMarket: land }) => {
      land.transactions[0].price += 0.02;
    },
    "land below zero": ({
      propertyMarket: {
        transactions: [sale],
      },
    }) => {
      sale.landValue = sale.price + 1;
      sale.improvementValue = -1;
    },
    "buildings below zero": ({
      propertyMarket: {
        transactions: [sale],
      },
    }) => {
      sale.landValue = -1;
      sale.improvementValue = sale.price + 1;
    },
    "a sale of nothing": set("propertyMarket.transactions.0.parcelIds", []),
    "a sale of a parcel twice": twice(
      "propertyMarket.transactions.0.parcelIds",
    ),
    "a sale of an unknown parcel": set(
      "propertyMarket.transactions.0.parcelIds",
      ["parcel:nowhere"],
    ),
    "a sale for no reason": set("propertyMarket.transactions.0.purpose", "fun"),
    "a sale to nobody": set("propertyMarket.transactions.0.buyerId", " "),
    "a sale by nobody": set("propertyMarket.transactions.0.sellerId", ""),
    "a sale before time": set("propertyMarket.transactions.0.tick", -1),
    "a sale during a tick": set("propertyMarket.transactions.0.tick", 0.5),
    ...count("propertyMarket.nextTransactionId", 1),
    "a parcel of nobody": set("propertyMarket.holdings.0.ownerId", " "),
    "a parcel with two owners": twice("propertyMarket.holdings"),
    "an owner of an unknown parcel": set(
      "propertyMarket.holdings.0.parcelId",
      "parcel:nowhere",
    ),
    "a parcel worth less than nothing": set(
      "propertyMarket.holdings.0.reservationValue",
      -1,
    ),
    "a parcel without a value": set(
      "propertyMarket.holdings.0.reservationValue",
      null,
    ),
  };
  const harmless = [];
  for (const [name, damage] of Object.entries(breaks)) {
    const broken = structuredClone(save);
    damage(broken);
    const text = JSON.stringify(broken);
    const inGame = isAccepted(() => hydrateCore(JSON.parse(text)));
    const inRust = isAccepted(() => engine.freeCity(engine.loadCity(text)));
    assert.deepEqual([name, inRust], [name, inGame]);
    if (inGame) harmless.push(name);
  }
  assert.deepEqual(harmless, ["nothing wrong"]);
  return Object.keys(breaks).length - harmless.length;
}

function isAccepted(load) {
  try {
    load();
    return true;
  } catch {
    return false;
  }
}

/** Saves with impossible developers, or money in buildings that are not there. */
function compareBrokenDevelopers() {
  const random = new SeededRandom(97);
  const core = townWithServices(random, 1, false);
  core.reconcileHouseholds();
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const [building, other] = save.buildings.items;
  const { developers } = save.developmentMarket;
  const equity = 1_000;
  developers[0].availableCapital -= equity;
  developers[0].committedCapital = equity;
  delete building.developerId;
  save.developmentMarket.commitments = [
    {
      awardId: "development:0",
      buildingId: building.id,
      lotId: building.lotId,
      definitionId: building.definitionId,
      developerId: developers[0].id,
      equity,
      awardTick: 0,
      completionTick: 1,
      releaseTick: 100,
      expectedReturn: 0.1,
    },
  ];
  const developer = (name, value) => (market) => {
    market.developers[1][name] = value;
  };
  const stake = (change) => (market) =>
    Object.assign(market.commitments[0], change);
  const again = (change) => (market) => {
    market.commitments.push({ ...market.commitments[0], ...change });
    market.developers[0].committedCapital += equity;
  };
  const elsewhere = { buildingId: other.id, lotId: other.lotId };
  const breaks = {
    "no money": developer("availableCapital", -1),
    "money without a number": developer("availableCapital", null),
    "money in nothing": developer("committedCapital", 5),
    "hurdle below zero": developer("hurdleRate", -0.1),
    "too much debt": developer("maxLeverage", 1),
    "debt below zero": developer("maxLeverage", -0.1),
    "loans below zero": developer("financingSpread", -0.1),
    "too much risk": developer("riskTolerance", 1.1),
    "half a project": developer("maxConcurrentProjects", 1.5),
    "no projects": developer("maxConcurrentProjects", 0),
    "tiny projects": developer("minimumProjectCost", -1),
    "same developer twice": (market) =>
      market.developers.push(structuredClone(market.developers[1])),
    "nobody's stake": stake({ developerId: "nobody" }),
    "stake in nothing": stake({ buildingId: "building:lot:0,0" }),
    "stake on another lot": stake({ lotId: other.lotId }),
    "stake in another kind": stake({ definitionId: "commercial_tower" }),
    "less than no stake": stake({ equity: -1 }),
    "another stake": stake({ equity: 999 }),
    "award before the start": stake({ awardTick: -1 }),
    "finished before the award": stake({ awardTick: 2 }),
    "paid before the finish": stake({ releaseTick: 0 }),
    "return without a number": stake({ expectedReturn: null }),
    "two stakes in a building": again({ awardId: "development:1" }),
    "the same award twice": again({
      ...elsewhere,
      definitionId: other.definitionId,
    }),
  };
  for (const [name, damage] of Object.entries(breaks)) {
    const broken = structuredClone(save);
    damage(broken.developmentMarket);
    const text = JSON.stringify(broken);
    const inGame = isAccepted(() => hydrateCore(JSON.parse(text)));
    const inRust = isAccepted(() => engine.freeCity(engine.loadCity(text)));
    assert.deepEqual([name, inRust], [name, inGame]);
    assert.ok(!inGame, name);
  }
  hydrateCore(structuredClone(save));
  engine.freeCity(engine.loadCity(JSON.stringify(save)));
  return Object.keys(breaks).length;
}

const ECONOMY_TOWNS = 60;
const ECONOMY_TICKS = 2_000;

/** What the game derives from businesses, as in `BusinessReport` of `abi.rs`. */
function economyReport(core) {
  const { skilledLabor, supplierChoice, economyDomain } = core;
  const firms = economyDomain.firms.list().map(({ id }) => {
    const view = skilledLabor.firmView(id);
    // What a job is follows from the sector.
    const { occupation, ...hiring } = view ?? {};
    const { originFirmId, ...supplier } = supplierChoice.lastSupplier(id) ?? {};
    return {
      id,
      hiring: view ? hiring : null,
      supplier: supplier.originId ? supplier : null,
    };
  });
  const options = { includeStockSpoilage: true };
  const { businessTurnover, ...city } = economyDomain.snapshot(
    core.clock.tick,
    options,
  );
  return {
    city: {
      ...city,
      businessTurnover: {
        ...businessTurnover,
        nextApplicationTick: businessTurnover.nextApplicationTick ?? null,
        latestEconomicExit: businessTurnover.latestEconomicExit ?? null,
      },
    },
    labor: skilledLabor.latest(),
    firms,
  };
}

/** A town of rows of buildings along streets to both ends of the map. */
function townWithBusinesses(random, town) {
  const pick = (items) => items[random.nextInt(items.length)];
  // In long towns, some live too far from work.
  const width = town % 4 ? 8 + random.nextInt(9) : 50 + random.nextInt(9);
  const height = town % 4 ? 8 + random.nextInt(9) : 5;
  const core = new SimulationCore({
    worldConfig: { width, height, preset: "plain" },
    seed: 7_100 + town,
    startingFunds: 1e8,
  });
  const zones = { residential: [], commercial: [], industrial: [] };
  const cells = (y) => Array.from({ length: width }, (_, x) => ({ x, y }));
  for (let y = 1; y + 1 < height; y += 3) {
    core.buildRoad(
      cells(y).slice(random.nextInt(2), width - random.nextInt(2)),
      pick(["local", "arterial"]),
    );
    for (const row of [y - 1, y + 1])
      for (const cell of cells(row)) {
        const isFar = town % 4 === 0 && random.nextInt(8);
        const isHome = isFar ? cell.x > 42 : random.nextInt(2);
        const work = pick(["commercial", "commercial", "industrial"]);
        if (random.nextInt(6)) zones[isHome ? "residential" : work].push(cell);
      }
  }
  for (let way = random.nextInt(3); way > 0; way--) {
    const x = random.nextInt(width);
    const street = Array.from({ length: height }, (_, y) => ({ x, y }));
    core.buildRoad(street, "local");
  }
  for (let service = random.nextInt(4); service > 0; service--)
    core.placeServiceFacility(
      pick(["clinic", "elementary_school", "fire_station"]),
      random.nextInt(width),
      pick([0, 2, 3]),
    );
  for (const [zone, cells] of Object.entries(zones))
    core.paintZone(cells, zone);
  for (const lot of core.lots.list())
    if (random.nextInt(5))
      placeBuilding(random, core, 0, lot, pick(BUILDING_VARIANTS[lot.zone]));
  return core;
}

const { tryLoadFreight } = ParkingAuthoritySystem.prototype;

/** Towns where businesses open, hire, trade and fail. */
function compareEconomy() {
  const random = new SeededRandom(6_421);
  const pick = (items) => items[random.nextInt(items.length)];
  const share = () => random.nextInt(1_000) / 999;
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < ECONOMY_TOWNS; town++) {
    let core = townWithBusinesses(random, town);
    const { width } = core.terrain;
    let city;
    let costs = new Map();
    let climate;
    // Traffic would change them in Rust.
    const sendCosts = () => city.setStreetCosts(streetCosts(core));
    const setCosts = () => {
      const streets = core.transportation3R;
      const { carriageways } = streets.networkSnapshot();
      const scale = pick([1, 1, 2, 12]);
      // Below what the search for routes can tell apart, but costs must still add up.
      const speck = random.nextInt(3) ? 0 : 1e-10;
      const ticks = carriageways.map(() =>
        random.nextInt(60)
          ? (1 + random.nextInt(4)) * scale + random.nextInt(8) * speck
          : -1,
      );
      costs = new Map(
        carriageways.map(({ id }, way) => [
          streets.legacyEdgeIdForCarriageway(id),
          ticks[way] < 0 ? Infinity : ticks[way],
        ]),
      );
      sendCosts();
    };
    const setClimate = () => {
      const isGood = random.nextInt(6) > 0;
      const ratio = () => (isGood ? 0.9 + share() / 5 : share());
      climate = {
        utilityRatio: ratio(),
        serviceRatio: ratio(),
        personAccessibility: ratio(),
        taxRate: isGood ? share() / 9 : share() / 2,
      };
      for (const { x, y } of core.roads.list())
        if (random.nextInt(3) === 0) {
          const rule = pick(["loading", "loading", null]);
          core.setCurbRegulationAt(x, y, rule);
          city.setCurbRule(x, y, rule);
        }
    };
    // Road works that last long, at the border and elsewhere.
    const closeEntrances = () => {
      const { incidents } = core.transportation3R;
      const { segments } = core.transportation3R.networkSnapshot();
      incidents.advance(tick);
      for (const { id, sourceLegacyCells } of segments) {
        const isAtBorder = sourceLegacyCells.some((cell) => {
          const [x, y] = cell.split(",").map(Number);
          return x % (width - 1) === 0 || y % (core.terrain.height - 1) === 0;
        });
        if (random.nextInt(isAtBorder ? 2 : 9)) continue;
        incidents.upsert({
          id: `road-works:${id}`,
          kind: "closure",
          segmentId: id,
          laneIds: [],
          startTick: tick,
          endTick: tick + 1 + random.nextInt(900),
          capacityMultiplier: 0.6,
          traversalPenaltyTicks: 8,
          requiredResponse: "none",
        });
      }
    };
    const load = (serialize, change = () => {}) => {
      closeEntrances();
      const save = structuredClone(serialize(core));
      change(save);
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
      core.roadTravelTime = ({ id, freeFlowTicks }) =>
        costs.get(id) ?? freeFlowTicks;
      // Edits would also find homes for new people, at prices Rust does not know here.
      const { housingRelocationSnapshot } = core;
      core.housingRelocation.reconcile = () => housingRelocationSnapshot;
      setCosts();
      setClimate();
    };
    const people = () => {
      const capacity = core.buildings.residentialCapacity();
      const population = Math.floor(capacity * pick([1, 1, share(), 0]));
      core.population.restore(population);
      core.restoreHousingState();
      core.households.restore({
        cohorts: [],
        formedHouseholds: 0,
        lastSettledTick: -1,
      });
      core.reconcileHouseholds();
    };
    const compare = (name) => {
      assertSame(
        name,
        {
          economyDomain: core.economyDomain.snapshotState(),
          firmAccounts: core.firmAccounts.snapshot(),
          unemploymentDuration: core.unemploymentDuration.snapshot(),
        },
        city.economy(),
      );
      assertSame(`${name} report`, economyReport(core), city.economyReport());
      const { parking } = core.transportation3R;
      assertSame(`${name} parking`, parking.snapshot(), city.parking());
    };
    let tick = 250 * random.nextInt(8);
    core.clock.tick = tick;
    people();
    load(serializeCore);
    compare(`economy ${town} loaded`);
    for (const end = tick + ECONOMY_TICKS; tick < end;) {
      const name = `economy ${town}, tick ${tick + 1}`;
      // The game may reuse a route for up to ten ticks after streets have changed.
      core.pathfinding.cache.clear();
      let isEdited = true;
      if (random.nextInt(250) === 0) {
        const shops = core.buildings.list();
        const { x, y } = pick(
          random.nextInt(3)
            ? core.roads.list()
            : [
                ...shops.filter(({ zone }) => zone !== "residential"),
                { x: 0, y: 0 },
              ],
        );
        const before = core.economyDomain.snapshotState();
        const cleared = core.bulldozeAt(x, y);
        city.bulldozeAt(x, y);
        if (cleared.ok) count(`${cleared.kind} cleared`);
        const after = core.economyDomain.snapshotState();
        const trucks = (state) => state.freightVehicles.vehicles.length;
        count("trucks lost", trucks(before) - trucks(after));
        const gates = (state) => state.trade.gateways.length;
        count("gateways lost", gates(before) - gates(after));
      } else if (random.nextInt(250) === 0) {
        const path = randomPath(random, core.terrain);
        core.buildRoad(path, "local");
        city.buildRoad(path, "local");
      } else if (random.nextInt(400) === 0) {
        const taken = new Set(core.buildings.list().map(({ lotId }) => lotId));
        for (const lot of core.lots.list())
          if (!taken.has(lot.id) && random.nextInt(2))
            placeBuilding(
              random,
              core,
              0,
              lot,
              pick(BUILDING_VARIANTS[lot.zone]),
            );
        people();
        const isOld = random.nextInt(4) === 0;
        if (isOld) count("older saves");
        load(isOld ? serializeCoreV11 : serializeCore, (save) => {
          const { freightVehicles, firms, inventories } = save.economyDomain;
          if (random.nextInt(4) === 0)
            freightVehicles.dispatchCapacity = random.nextInt(4);
          for (const firm of firms.firms)
            if (random.nextInt(20) === 0) firm.cashHealth = share() / 10;
          for (const { record } of inventories.records)
            if (random.nextInt(6) === 0) record.onHand += random.nextInt(60);
          for (const account of save.firmAccounts?.accounts ?? [])
            if (random.nextInt(20) === 0) account.debt += random.nextInt(1e6);
        });
      } else if (random.nextInt(100) === 0) setCosts();
      else if (random.nextInt(400) === 0) setClimate();
      else if (random.nextInt(100) === 0) {
        const attractiveness = share();
        core.population.update(
          core.buildings.residentialCapacity(),
          attractiveness,
        );
        city.grow(attractiveness);
      } else isEdited = false;
      if (isEdited) compare(`${name} edited`);

      tick += 1;
      core.clock.tick = tick;
      const { population } = core.population;
      if (random.nextInt(20) === 0) {
        const { unemployed } = core.economyDomain.snapshotState().employment;
        const labor = {
          unemployedResidents: unemployed,
          residents: population,
        };
        core.civicInstitutions.advance(tick, labor);
        city.runServices(tick, labor);
      }
      const { parking } = core.transportation3R;
      core.advanceParking();
      city.advanceParking(tick);
      parking.tryLoadFreight = (...truck) => {
        const answer = tryLoadFreight.apply(parking, truck);
        count(`bay ${answer}`);
        return answer;
      };
      core.transportation3R.incidents.advance(tick);
      if (tick % 50 === 0)
        for (const gateway of core.economyDomain.trade.listGateways())
          if (core.gatewayImportWorkAllowance(gateway) !== null)
            count("entrances with road works");
      const before = core.economyDomain.snapshot(tick);
      const after = core.economyDomain.tick({
        tick,
        ...(tick % 250 ? {} : { buildings: core.buildings.occupied() }),
        population,
        graph: core.transportationGraph,
        graphRevision: core.economyGraphRevision(),
        pathfinding: core.pathfinding,
        roadTravelTime: (edge) => core.roadTravelTime(edge),
        localDemand: Math.max(0.25, Math.min(2, population / 100)),
        width,
        height: core.terrain.height,
        ...climate,
      });
      city.runEconomy(tick, climate);
      for (const [what, name] of [
        ["businessFormations", "openings"],
        ["businessClosures", "closures"],
        ["cumulativeImports", "imports"],
        ["cumulativeExports", "exports"],
        ["wholesaleThroughput", "wholesale"],
      ])
        if (after[what] > before[what]) count(name);
      if (tick % 50 === 0) {
        const labor = core.skilledLabor.latest();
        if (labor.outOfReachVacancies) count("jobs out of reach");
        if (labor.overqualified) count("overqualified");
      }

      const { junctions, carriageways } =
        core.transportation3R.networkSnapshot();
      core.traffic.step(
        core.transportationGraph,
        core.intersections,
        tick,
        core.mergeEdgeLoads(
          core.serviceVehicles.edgeLoads(),
          core.economyDomain.freightVehicles.edgeLoads(),
        ),
        new Set(),
      );
      city.stepTraffic(tick, {
        loads: carriageways.map(() => 0),
        crossings: junctions.map(() => 0),
      });
      sendCosts();
      if (random.nextInt(8) === 0 || tick % 50 < 2) {
        compare(name);
        assertSame(
          `${name} streets`,
          congestion(core, carriageways),
          city.congestion(),
        );
      }
    }
    const { firms, orders } = core.economyDomain.snapshotState();
    for (const { status, distressReason } of firms.firms)
      count(distressReason ?? status);
    for (const { status } of orders.orders) count(`order ${status}`);
    for (const firm of firms.firms) {
      const supplier = core.supplierChoice.lastSupplier(firm.id);
      if (supplier) count(`supplied by ${supplier.originKind}`);
    }
    engine.freeCity(city);
  }
  for (const what of [
    "entrances with road works",
    "older saves",
    "openings",
    "closures",
    "imports",
    "exports",
    "wholesale",
    "building cleared",
    "road cleared",
    "gateways lost",
    "trucks lost",
    "bay full",
    "bay loaded",
    "bay no-bay",
    "jobs out of reach",
    "overqualified",
    "supplied by firm",
    "supplied by gateway",
    "insolvent: debt above credit limit",
    "sustained negative operating health",
    "building removed",
    "order cancelled",
  ])
    assert.ok(happened.get(what) > 10, `${what} is covered`);
  return `${ECONOMY_TOWNS * ECONOMY_TICKS} ticks of business`;
}

/** Damages a town with businesses, orders and trucks. */
function compareBrokenEconomy() {
  const random = new SeededRandom(83);
  const core = hydrateCore(serializeCore(townWithBusinesses(random, 1)));
  core.roadTravelTime = () => 20;
  for (let tick = 250; tick <= 520; tick++) {
    core.clock.tick = tick;
    core.economyDomain.tick({
      tick,
      ...(tick % 250 ? {} : { buildings: core.buildings.occupied() }),
      population: 900,
      graph: core.transportationGraph,
      graphRevision: core.economyGraphRevision(),
      pathfinding: core.pathfinding,
      roadTravelTime: (edge) => core.roadTravelTime(edge),
      localDemand: 2,
      width: core.terrain.width,
      height: core.terrain.height,
      utilityRatio: 1,
      serviceRatio: 1,
      personAccessibility: 1,
      taxRate: 0.1,
    });
  }
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const nowhere = "building:lot:0,0";
  const economy = (damage) => (save) => damage(save.economyDomain);
  const firm = (damage) => economy(({ firms }) => damage(firms.firms[0]));
  const stock = (damage) =>
    economy(({ inventories }) => damage(inventories.records[0]));
  const cargo = (damage) =>
    economy(({ inventories }) => damage(inventories.cargo[0]));
  const order = (damage) =>
    economy(({ orders }) =>
      damage(orders.orders.find(({ status }) => status === "dispatched")),
    );
  const truck = (damage) =>
    economy(({ freightVehicles }) => damage(freightVehicles.vehicles[0]));
  const shipment = (damage) => truck(({ shipment }) => damage(shipment));
  const gateway = (damage) => economy(({ trade }) => damage(trade.gateways[0]));
  const money = (damage) => economy((it) => damage(it.financials[0]));
  const accounts = (damage) => (save) => damage(save.firmAccounts);
  const account = (damage) => accounts((it) => damage(it.accounts[0]));
  const waiting = (damage) => (save) => damage(save.unemploymentDuration);
  const breaks = {
    "firm nowhere": firm((it) => (it.buildingId = nowhere)),
    "firm in another zone": firm(
      (it) =>
        (it.zone = it.zone === "industrial" ? "commercial" : "industrial"),
    ),
    "firm twice": economy(({ firms }) => firms.firms.push(firms.firms[0])),
    "firm still to come": economy(({ firms }) => (firms.nextId = 1)),
    "no next firm": economy(({ firms }) => (firms.nextId = 0)),
    "stock of nobody": stock((it) => (it.firmId = "firm:999")),
    "less than no goods": stock(({ record }) => (record.onHand = -1)),
    "goods without a number": stock(({ record }) => (record.onHand = null)),
    "cargo of nobody": cargo(({ token }) => (token.sourceFirmId = "firm:999")),
    "cargo without a truck": cargo(({ token }) => (token.shipmentId = "it")),
    "less than no cargo": cargo(({ token }) => (token.quantity = -1)),
    "order for nobody": order((it) => {
      it.destinationKind = "firm";
      it.destinationId = "firm:999";
    }),
    "order for no gateway": order((it) => {
      it.destinationKind = "gateway";
      it.destinationId = "gateway:0:0";
    }),
    "order from nobody": order((it) => (it.originFirmId = "firm:999")),
    "order twice": economy(({ orders }) =>
      orders.orders.push(orders.orders[0]),
    ),
    "order still to come": economy(({ orders }) => (orders.nextOrderId = 1)),
    "truck without an order": shipment((it) => (it.orderId = "order:999")),
    "truck from nobody": shipment((it) => {
      it.originKind = "firm";
      it.originId = "firm:999";
    }),
    "truck from no gateway": shipment((it) => {
      it.originKind = "gateway";
      it.originId = "gateway:0:0";
    }),
    "truck to nobody": shipment((it) => {
      it.destinationKind = "firm";
      it.destinationId = "firm:999";
    }),
    "truck to no gateway": shipment((it) => {
      it.destinationKind = "gateway";
      it.destinationId = "gateway:0:0";
    }),
    "truck off the streets": truck(
      (it) => (it.routeEdgeIds[0] = "e:n:0,0>n:0,1"),
    ),
    "truck twice": economy(({ freightVehicles: { vehicles } }) =>
      vehicles.push(vehicles[0]),
    ),
    "truck still to come": economy(
      ({ freightVehicles }) => (freightVehicles.nextVehicleId = 1),
    ),
    "gateway twice": economy(({ trade: { gateways } }) =>
      gateways.push(gateways[0]),
    ),
    "shipment still to come": economy((it) => (it.nextShipmentId = 1)),
    "money of nobody": money((it) => (it.firmId = "firm:999")),
    "money twice": economy(({ financials }) => financials.push(financials[0])),
    "money without a number": money(({ values }) => (values.revenue = null)),
    "account of nobody": account((it) => (it.firmId = "firm:999")),
    "account twice": accounts((it) => it.accounts.push(it.accounts[0])),
    "account missing": accounts((it) => it.accounts.pop()),
    "account of another sector": account(
      (it) => (it.sector = it.sector === "retail" ? "machinery" : "retail"),
    ),
    "account in debt with itself": account((it) => (it.debt = -1)),
    "cash in parts": account((it) => (it.cash += 0.5)),
    "money from nowhere": account((it) => (it.cash += 1)),
    "less than no revenue": account((it) => (it.cumulativeRevenue = -1)),
    "less than no rent": account(({ last }) => (last.rent = -1)),
    "less than no settlements": account((it) => (it.cycles = -1)),
    "less than no payrolls": accounts(({ flows }) => (flows.payroll = -1)),
    "less than nothing written off": accounts((it) => (it.writtenOff = -1)),
    "less than no failures": accounts((it) => (it.insolvencies = -1)),
    "waiting since later": waiting((it) => (it.lastTick = 1e6)),
    "waiting for less than nothing": waiting((it) => (it.cohorts[0][0] = -1)),
    "waiting for too long": waiting((it) => (it.cohorts[0][0] = 5e3)),
    "nobody waiting": waiting((it) => (it.cohorts[0][1] = 0)),
    "waiting twice": waiting((it) => it.cohorts.push(it.cohorts[0])),
  };
  for (const [name, damage] of Object.entries(breaks)) {
    const broken = structuredClone(save);
    damage(broken);
    const text = JSON.stringify(broken);
    assert.throws(() => hydrateCore(JSON.parse(text)), Error, name);
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: /u, name);
  }
  // The game would load these, and go on with something that cannot be.
  const oddities = {
    "truck past its way": truck((it) => (it.currentEdgeIndex = 1e3)),
    "truck before its way": truck((it) => (it.currentEdgeIndex = -1)),
    "gateway inland": gateway((it) => (it.id = "gateway:3:3")),
    "gateway with more room": gateway((it) => (it.importCapacity = 90)),
    "truck without its cargo": economy(({ inventories }) =>
      inventories.cargo.pop(),
    ),
    "firm with too many jobs": firm((it) => (it.jobCapacity = 99)),
    "firm in too good health": firm((it) => (it.cashHealth = 2)),
  };
  for (const [name, damage] of Object.entries(oddities)) {
    const odd = structuredClone(save);
    damage(odd);
    const text = JSON.stringify(odd);
    hydrateCore(JSON.parse(text));
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: /u, name);
  }
  engine.freeCity(engine.loadCity(JSON.stringify(save)));
  return Object.keys(breaks).length;
}

/** Damages a town with calls, service vehicles and waste. */
function compareBrokenCalls() {
  const random = new SeededRandom(77);
  const core = hydrateCore(serializeCore(townWithServices(random, 0)));
  for (let crash = 0; crash < 6; crash++) reportCrash(random, core);
  core.incidents.createIncident(
    "fire",
    core.buildings.occupied()[0],
    1,
    0,
    core.serviceDispatch,
  );
  for (let tick = 1; tick <= 420; tick++) {
    core.clock.tick = tick;
    stepFieldServices(core, tick);
    if (tick % 10 === 0) core.evaluateServiceLoop();
  }
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const crashCall = ({ jobs }) => jobs.find((job) => job.roadwayTarget);
  const crash = ({ incidents }) => incidents.find((it) => it.roadwayTarget);
  const away = ({ vehicles }) =>
    vehicles.find((it) => it.edgeIds.length > 2 && it.currentJobId);
  const nowhere = "building:lot:0,0";
  const breaks = {
    "call from nowhere": ({ jobs }) => (jobs[0].targetBuildingId = nowhere),
    "call from off the map": ({ jobs }) =>
      (jobs[0].targetBuildingId = "building:lot:99,0"),
    "call to no facility": ({ jobs }) =>
      (jobs[0].assignedFacilityId = "service:99"),
    "call to no vehicle": ({ jobs }) =>
      (jobs[0].assignedVehicleId = "service-vehicle:service:99:1"),
    "vehicle from nowhere": ({ vehicles }) =>
      (vehicles[0].facilityId = "service:99"),
    "vehicle without its call": (it) => (away(it).currentJobId = "job"),
    "vehicle off the streets": (it) => (away(it).edgeIds[0] = "e:n:0,0>n:0,1"),
    "vehicle with a call that is over": (it) => {
      const { currentJobId } = away(it);
      const { jobs } = it;
      jobs.find(({ id }) => id === currentJobId).status = "completed";
    },
    "way back off the streets": (it) =>
      (away(it).returnEdgeIds = ["e:n:0,0>n:0,1"]),
    "emergency nowhere": ({ incidents }) =>
      (incidents[0].targetBuildingId = nowhere),
    "emergency without a call": ({ incidents }) =>
      (incidents[0].serviceJobId = "job"),
    "two emergencies for a call": ({ incidents }) =>
      (incidents[0].serviceJobId = incidents[1].serviceJobId),
    "crash at another place": (it) =>
      (crash(it).roadwayTarget = {
        ...crash(it).roadwayTarget,
        laneIds: ["lane"],
      }),
    "crash without a place": (it) => delete crash(it).roadwayTarget,
    "call without a place": (it) => delete crashCall(it).roadwayTarget,
    "crash of another kind": (it) => {
      crash(it).kind = crash(it).kind === "police" ? "medical" : "police";
    },
    "crash at no junction": (it) => {
      crash(it).roadwayTarget.anchorNodeId = "4,4";
      crashCall(it).roadwayTarget.anchorNodeId = "4,4";
    },
    "too many endings": ({ incidentOutcomes }) => {
      const ending = { kind: "fire", success: true, responseTicks: 1 };
      while (incidentOutcomes.length < 129) incidentOutcomes.push(ending);
    },
    "ending of another kind": ({ incidentOutcomes }) =>
      incidentOutcomes.push({ kind: "?", success: true, responseTicks: 1 }),
    "ending before time": ({ incidentOutcomes }) =>
      incidentOutcomes.push({ kind: "fire", success: true, responseTicks: -1 }),
    "waste nowhere": ({ waste }) => (waste.buildings[0].buildingId = nowhere),
    "less than no waste": ({ waste }) =>
      (waste.buildings[0].currentCollectibleWaste = -1),
    "less than no waste for nobody": ({ waste }) =>
      (waste.processingQueue = -1),
    "cargo without a call": ({ waste }) => (waste.jobCargo = [["job", 1]]),
    "collection without a call": ({ waste }) =>
      (waste.jobAssignments[0][1] = "job"),
    "collection nowhere": ({ waste }) => (waste.jobAssignments[0][0] = nowhere),
  };
  for (const [name, damage] of Object.entries(breaks)) {
    const broken = structuredClone(save);
    damage(broken.services);
    const text = JSON.stringify(broken);
    assert.throws(() => hydrateCore(JSON.parse(text)), Error, name);
    assert.throws(() => engine.loadCity(text), /^Error: Prism city: /u, name);
  }
  // The game would send help of another department. It never saves such calls.
  const confused = structuredClone(save);
  confused.services.jobs[0].department = "education";
  hydrateCore(structuredClone(confused));
  const text = JSON.stringify(confused);
  assert.throws(() => engine.loadCity(text), /Prism city: field services/u);
  engine.freeCity(engine.loadCity(JSON.stringify(save)));
  return Object.keys(breaks).length;
}

const LANDS = 40;
const JOBS = 40;

/** Pollutes the ground, and lets some digs end exactly on a limit. */
function varyGround(random, save) {
  for (const sample of save.world.terrain.samples) {
    sample.contaminationIndex = random.nextInt(5) / 4;
    sample.soilDepthMeters = 1 + random.nextInt(2);
    sample.bedrockDepthMeters = 1 + random.nextInt(12);
    sample.groundwaterDepthMeters = 1 + random.nextInt(4) / 2;
  }
  return save;
}

/** Random jobs, most of them possible and some not, for one stretch of land. */
function randomJob(random, { width, height }) {
  const pick = (items) => items[random.nextInt(items.length)];
  const operation = pick(["raise", "raise", "lower", "lower", "level"]);
  const request = {
    x: random.nextInt(width),
    y: random.nextInt(height),
    radius: random.nextInt(4),
    operation,
  };
  if (operation !== "level")
    request.amountMeters = pick([
      0.001,
      0.5,
      1,
      1,
      2,
      10,
      random.nextInt(3_000) / 1_000,
      random.nextInt(10_000) / 1_000,
    ]);
  const spoil = random.nextInt(60);
  if (spoil === 0) request.x = pick([-1, width, 0.5, Number.NaN]);
  if (spoil === 1) request.radius = pick([-1, 4, 0.5]);
  if (spoil === 2) request.operation = "flatten";
  if (spoil === 3)
    request.amountMeters = pick([0, -1, 10.5, 0.0005, Number.NaN]);
  return request;
}

/** Reshapes land on both sides, comparing each quote and the land after it. */
function compareEarthworks() {
  const random = new SeededRandom(2024);
  const outcomes = new Map();
  let done = 0;
  for (let land = 0; land < LANDS; land++) {
    const size = {
      width: 4 + random.nextInt(36),
      height: 4 + random.nextInt(24),
    };
    // Every fourth land is an old map, where the ground has no extra cost.
    const fresh = new SimulationCore({
      ...(land % 4 === 3
        ? { terrain: TerrainGrid.generate(size.width, size.height, land) }
        : {
            worldConfig: {
              ...size,
              preset: WORLD_FORM_PRESETS[land % WORLD_FORM_PRESETS.length],
            },
          }),
      seed: 500 + land,
    });
    // Land made here must allow building wherever the game does, too.
    const generated = land % 2 === 0;
    const save = serializeCore(fresh);
    const text = JSON.stringify(
      generated ? save : varyGround(random, structuredClone(save)),
    );
    const core = hydrateCore(JSON.parse(text));
    const { world } = core;
    const city = engine.loadCity(text);
    const held = generated
      ? engine.generateWorld(world.seed, world.config)
      : city.world;
    for (let job = 0; job < JOBS; job++) {
      const request = randomJob(random, size);
      const name = `land ${land}, job ${job}`;
      const expected = world.quoteTerrainSculpt(request);
      assertSame(
        `${name} quote`,
        expected,
        engine.quoteEarthworks(held, request),
      );
      world.sculptTerrain(request);
      assertSame(`${name} result`, expected, engine.sculptWorld(held, request));
      assertSame(
        `${name} edits`,
        world.terrainSculptingSnapshot(),
        engine.worldEarthworks(held),
      );
      outcomes.set(expected.reason, (outcomes.get(expected.reason) ?? 0) + 1);
      if (!expected.ok) continue;
      done += 1;
      assertSame(
        `${name} ground`,
        world.terrain.snapshotAuthoritative(),
        engine.worldTerrain(held),
      );
      assertSame(
        `${name} drainage`,
        world.hydrology.snapshotAuthoritative(),
        engine.worldHydrology(held),
      );
    }
    // Saving and loading must not lose what later edits need.
    const reloaded = engine.loadCity(JSON.stringify(serializeCore(core)));
    assertSame(
      `land ${land} reloaded`,
      world.terrainSculptingSnapshot(),
      engine.worldEarthworks(reloaded.world),
    );
    engine.freeCity(reloaded);
    if (generated) engine.freeWorld(held);
    engine.freeCity(city);
  }
  assert.ok(outcomes.size >= 7, "most reasons to refuse are covered");
  return `${done} earthworks (${LANDS * JOBS - done} refused by both)`;
}

const TOWNS = 30;
const LAND_STEPS = 100;

/** A straight road, which may cross others, run off the map or be spoiled. */
function randomPath(random, { width, height }) {
  const upright = random.nextInt(2) === 0;
  const [x, y] = [random.nextInt(width), random.nextInt(height)];
  const path = Array.from({ length: 1 + random.nextInt(8) }, (_, step) =>
    upright ? { x, y: y + step } : { x: x + step, y },
  );
  const spoil = random.nextInt(24);
  if (spoil === 0) path.length = 0;
  if (spoil === 1) path.push(path[0]);
  if (spoil === 2) path.push({ x: x + 0.5, y });
  if (spoil === 3) path.push({ x: -1, y }, path[0]);
  return path;
}

/** Sells a parcel, and then to its first owner. */
function sellParcel(core, parcelId) {
  for (const buyerId of ["owner:2", `owner:${parcelId}`])
    core.propertyMarket.transact({
      tick: 0,
      parcelIds: [parcelId],
      buyerId,
      sellerId: core.propertyMarket.ownerOf(parcelId),
      purpose: "sale",
      price: 1,
      landValue: 1,
      improvementValue: 0,
    });
}

function placeBuilding(random, core, step, { id, x, y, zone }, definition) {
  const isDone = random.nextInt(2) === 0;
  const terms = {
    developerId: random.nextInt(2) ? "developer:1" : "",
    projectCost: random.nextInt(9_000) / 7,
    requiredEquity: 1 / 3,
    awardScore: 0.1,
  };
  core.buildings.restore([
    ...core.buildings.list(),
    {
      id: `building:${id}`,
      lotId: id,
      x,
      y,
      zone,
      definitionId: definition.id,
      status: isDone ? "occupied" : "construction",
      constructionStartedTick: step,
      completionTick: step + definition.constructionTicks,
      ...(random.nextInt(3) ? terms : {}),
    },
  ]);
}

/** Adds something that only the game can place yet. Returns what, or null. */
function placeSomething(random, core, step, { x, y }) {
  const pick = (items) => items[random.nextInt(items.length)];
  const parcel = pick([...core.cadastre.listParcels(), undefined]);
  const kinds = {
    utility: () => core.placeUtility("water", x, y).ok,
    service: () => core.placeServiceFacility("clinic", x, y).ok,
    stop: () => core.transit.placeStop("surface_stop", x, y, core.treasury).ok,
    depot: () => core.placeTransitDepot("bus_depot", x, y).ok,
    rules: () => {
      if (parcel) core.zoning.assignParcel(parcel.id, "R2");
      return parcel;
    },
    holding: () => {
      if (!parcel || core.propertyMarket.ownerOf(parcel.id)) return false;
      core.propertyMarket.registerHolding({
        parcelId: parcel.id,
        ownerId: pick(["owner:1", `owner:${parcel.id}`]),
        reservationValue: 1_000,
      });
      if (random.nextInt(4) === 0) sellParcel(core, parcel.id);
      return true;
    },
    // Nothing in the game sets owners or easements yet, but saves can have them.
    deed: () => {
      if (!parcel) return false;
      const land = core.cadastre.snapshot();
      const change = (item) =>
        item.id === parcel.id
          ? { ...item, ownerId: "firm:1", historicalParentIds: ["parcel:old"] }
          : item;
      core.cadastre.replaceSnapshot({
        ...land,
        parcels: land.parcels.map(change),
      });
      return true;
    },
    easement: () => {
      if (!parcel) return false;
      const land = core.cadastre.snapshot();
      const easement = {
        id: `easement:${land.easements.length}`,
        parcelIds: [parcel.id],
        kind: "utility",
        geometry: [],
      };
      core.cadastre.replaceSnapshot({
        ...land,
        easements: [...land.easements, easement],
      });
      return true;
    },
    split: () => {
      if (!parcel) return false;
      const ring = core.cadastre.parcelPolygon(parcel.id);
      const cut = [ring[0], ring[Math.floor(ring.length / 2)]];
      return core.cadastralMutations.splitParcel(parcel.id, cut).committed;
    },
    building: () => {
      const lot = pick([...core.lots.list(), undefined]);
      if (!lot || core.buildings.getAt(lot.x, lot.y)) return false;
      placeBuilding(random, core, step, lot, pick(BUILDING_VARIANTS[lot.zone]));
      return true;
    },
    completion: () => {
      const buildings = core.buildings.list();
      const building = buildings.find((item) => item.status !== "occupied");
      if (!building) return false;
      building.status = "occupied";
      core.buildings.restore(buildings);
      return true;
    },
    // As when parcels are split or joined.
    renaming: () => {
      const buildings = core.buildings.listV2();
      const building = pick([...buildings, undefined]);
      if (!building) return false;
      building.id = `building:old:${step}`;
      building.status = pick(["construction", "vacant", "abandoned"]);
      core.buildings.restoreV2(buildings);
      return true;
    },
  };
  const kind = pick([
    ...Object.keys(kinds),
    ...["building", "completion", "renaming"].flatMap((k) => [k, k, k, k]),
  ]);
  return kinds[kind]() ? kind : null;
}

/** Makes the same random changes to a stretch of land in both. */
function editLand(town, random, core, area, steps, count) {
  const pick = (items) => items[random.nextInt(items.length)];
  const move = (cells) =>
    cells.map(({ x, y }) => ({ x: x + area.x, y: y + area.y }));
  const randomCell = () =>
    move([
      { x: random.nextInt(area.width), y: random.nextInt(area.height) },
    ])[0];
  const load = () => engine.loadCity(JSON.stringify(serializeCore(core)));
  let city = load();
  compareBuildingTypes(city);
  for (let step = 0; step < steps; step++) {
    const name = `${town}, step ${step}`;
    const choice = random.nextInt(24);
    if (choice < 7) {
      const path = move(randomPath(random, area));
      const type = pick(["local", "collector", "arterial"]);
      const built = core.buildRoad(path, type);
      assertSame(`${name} road`, built, city.buildRoad(path, type));
      count(built.reason ?? "road built");
    } else if (choice < 12) {
      const [x, y] = [area.width, area.height].map((n) => random.nextInt(n));
      const width = 1 + random.nextInt(5);
      const cells = move(
        Array.from({ length: random.nextInt(4) * width }, (_, index) => ({
          x: x + (index % width),
          y: y + Math.floor(index / width),
        })),
      );
      if (random.nextInt(8) === 0) cells.push(...cells.slice(0, 2));
      const zone = pick(["residential", "commercial", "industrial"]);
      const painted = core.paintZone(cells, zone);
      assertSame(`${name} zone`, painted, city.paintZone(cells, zone));
      count(painted.painted ? "zoned" : "nothing zoned");
    } else if (choice < 16) {
      const { x, y } =
        pick([
          core.roads.list(),
          core.zoning.list(),
          core.buildings.list(),
          core.buildings.list().map(({ x, y }) => ({ x, y: y - 1 })),
          [],
        ]).at(random.nextInt(30)) ?? randomCell();
      const cleared = core.bulldozeAt(x, y);
      assertSame(`${name} bulldozed`, cleared, city.bulldozeAt(x, y));
      count(cleared.reason ?? `${cleared.kind} bulldozed`);
    } else if (choice === 16) {
      const amount = random.nextInt(7_000) / 7;
      const reason = pick([
        "Recurring tax revenue",
        "",
        "Se\u00f1al \u{1f6a7}",
      ]);
      core.treasury.credit(amount, reason);
      city.credit(amount, reason);
    } else if (choice === 17) {
      // Reshaped ground can change what is buildable, and prices.
      const job = randomJob(random, area);
      const quote = core.quoteTerrainSculpt(job);
      if (!quote.ok) continue;
      core.world.sculptTerrain(job);
      core.terrain.replaceStateFrom(core.world.legacyTerrain());
      engine.sculptWorld(city.world, job);
      count("reshaped");
    } else {
      const road = core.roads.list().at(random.nextInt(30)) ?? randomCell();
      const beside = pick([
        { x: road.x + 1, y: road.y },
        { x: road.x, y: road.y + 1 },
      ]);
      const placed = placeSomething(random, core, step, beside);
      if (!placed) continue;
      count(placed);
      engine.freeCity(city);
      city = load();
    }
    compareLand(name, core, city);
    if (step % 5 === 0)
      compareBuildingOptions(name, core, city, step % 4, count);
  }
  engine.freeCity(city);
}

/** What some parcels allow under every district, whatever they are zoned for. */
function compareBuildingOptions(name, core, city, first, count) {
  const parcels = core.cadastre.listParcels();
  for (let index = first; index < parcels.length; index += 4) {
    const parcel = parcels[index];
    for (const [id, district] of Object.entries(ZONING_DISTRICTS)) {
      const envelope = core.buildableEnvelopes.evaluate(
        parcel.id,
        core.cadastre,
        district,
      );
      const candidates = core.buildingMassing
        .generate(parcel, envelope, BUILDING_TYPOLOGIES)
        .map(({ zoningLegal, ...candidate }) => candidate);
      const limits = envelope.limitingConstraints.map(({ code }) => code);
      assertSame(
        `${name}, ${parcel.id} as ${id}`,
        { envelope: { ...envelope, limitingConstraints: limits }, candidates },
        city.buildingOptions(index, id),
      );
      count(candidates.length ? "parcel with buildings" : "parcel too small");
      for (const code of limits) count(`limit ${code}`);
      for (const { typologyId } of candidates) count(typologyId);
    }
  }
}

/**
 * Every parcel the game makes has square corners and runs the same way around.
 * This mirrors, turns and stretches them.
 */
function compareTurnedLand(name, town, core, count) {
  const land = core.cadastre.snapshot();
  const [size, angle] = [0.7 + (town % 7) / 5, town * 0.37];
  const [cos, sin] = [Math.cos(angle) * size, Math.sin(angle) * size];
  const mirror = town % 2 ? -1 : 1;
  // Maps have no negative coordinates.
  const turn = ({ x, y }) =>
    normalizePoint({
      x: 5_000 + (x * cos - y * sin) * mirror,
      y: 5_000 + x * sin + y * cos,
    });
  const nodes = land.nodes.map(({ id, point }) => ({ id, point: turn(point) }));
  const points = new Map(nodes.map(({ id, point }) => [id, point]));
  const place = new Map(
    land.nodes.map(({ id, point }) => [`${point.x},${point.y}`, id]),
  );
  const parcels = land.parcels.map((parcel) => {
    const ring = core.cadastre.parcelPolygon(parcel.id);
    const turned = ring.map(({ x, y }) => points.get(place.get(`${x},${y}`)));
    return { ...parcel, areaM2: polygonArea(turned) };
  });
  core.cadastre.replaceSnapshot({ ...land, nodes, parcels, easements: [] });
  const city = engine.loadCity(JSON.stringify(serializeCore(core)));
  for (let first = 0; first < 4; first++)
    compareBuildingOptions(name, core, city, first, count);
  engine.freeCity(city);
}

function compareBuildingTypes(city) {
  const typologies = BUILDING_TYPOLOGIES.map((typology) => {
    const { name, legacyDefinitionId, baseRentPerM2ByUse, ...rest } = typology;
    const [baseRentPerM2, ...others] = Object.values(baseRentPerM2ByUse);
    assert.ok(others.every((rent) => rent === baseRentPerM2));
    return {
      ...rest,
      baseRentPerM2,
      definition: BUILDING_DEFINITION_BY_ID[legacyDefinitionId] ?? null,
    };
  });
  const definitions = Object.values(BUILDING_VARIANTS).flat();
  const expected = { definitions, typologies };
  assertSame("kinds of buildings", expected, city.buildingTypes());
}

function compareLand(name, core, city) {
  const { treasury, roads, zoning, urbanFabric } = serializeCore(core);
  assertSame(`${name} roads`, roads, city.roads());
  assertSame(`${name} treasury`, treasury, city.treasury());
  assertSame(`${name} zones`, zoning, city.zones());
  assertSame(
    `${name} parcels`,
    JSON.parse(JSON.stringify(urbanFabric)),
    withoutNulls(city.parcels()),
  );
  compareBuildings(name, core, city);
}

function compareBuildings(name, core, city) {
  const { width } = core.terrain;
  const lots = core.lots.list().map(({ x, y, zone, frontageRoadKey }) => {
    const [roadX, roadY] = frontageRoadKey.split(",").map(Number);
    return [y * width + x, zone, roadY * width + roadX];
  });
  const buildings = city.buildings();
  assertSame(`${name} lots`, lots, buildings.lots);
  assertSame(
    `${name} buildings on lots`,
    core.buildings.list(),
    buildings.onLots,
  );
  assertSame(
    `${name} standing buildings`,
    core.buildings.listV2(),
    buildings.standing,
  );
}

const withoutNulls = (value) =>
  JSON.parse(JSON.stringify(value), (_, item) => item ?? undefined);

const UTILITY_TOWNS = 240;
const UTILITY_STEPS = 18;

/** What the game says after a pass, in the form that Rust gives it. */
function runUtilities(core, tick) {
  const { utilities } = core;
  const occupied = core.buildings.occupied();
  const cellOf = (x, y) => y * core.terrain.width + x;
  const byCell = (list, rows) =>
    list.map(({ id, x, y }) => ({ cell: cellOf(x, y), ...rows[id] }));
  const byName = occupied.toSorted((a, b) => (a.id < b.id ? -1 : 1));
  core.clock.tick = tick;
  const { perBuilding, ...totals } = utilities.evaluate(
    occupied,
    core.coolingTemperaturesForUtilityPass(occupied),
  );
  const stations = utilities
    .listFacilities()
    .filter(({ type }) => type === "power")
    .map(({ id }) => id)
    .sort()
    .map((facilityId) => {
      const { tick: at, ...view } = utilities.powerMaintenanceView(facilityId);
      assert.equal(at, tick);
      const backup = utilities.powerBackupView(facilityId);
      return { facilityId, ...view, backup };
    });
  core.utilitySnapshot = { ...totals, perBuilding };
  core.advanceWaterSupply(tick);
  core.advanceWastewater(tick);
  const { tick: _w, ...water } = core.waterSupply.lastPass();
  const { tick: _s, ...sewage } = core.wastewater.lastPass();
  assert.equal(sewage.dischargedUnits, sewage.treatedUnits);
  assert.equal(sewage.untreatedDischargeUnits, sewage.uncollectedUnits);
  delete sewage.dischargedUnits;
  delete sewage.untreatedDischargeUnits;
  return {
    rating: { ...totals, buildings: byCell(occupied, perBuilding), stations },
    water: {
      ...water,
      perBuilding: undefined,
      buildings: byCell(byName, water.perBuilding),
      facilities: water.facilities.map(({ intake, ...row }) => {
        if (!intake) return { ...row, intake };
        const { x, y, ...source } = intake;
        return { ...row, intake: { ...source, cell: cellOf(x, y) } };
      }),
    },
    sewage: {
      ...sewage,
      perBuilding: undefined,
      buildings: byCell(byName, sewage.perBuilding),
      facilities: sewage.facilities.map(({ dischargedUnits, ...row }) => {
        assert.equal(dischargedUnits, row.treatedUnits);
        return row;
      }),
    },
  };
}

/** The game's utilities, in the form that Rust gives them. */
function savedUtilities(core) {
  const { utilities, waterSupply, wastewater } = core;
  const levels = (facilities, field) =>
    facilities.map((row) => ({
      facilityId: row.facilityId,
      units: row[field],
    }));
  return {
    facilities: utilities.listFacilities(),
    nextId: utilities.getNextId(),
    isolatedPlants: utilities.alternatePowerIsolationSnapshot(),
    storedWater: levels(waterSupply.snapshot().facilities, "storageUnits"),
    queuedSewage: levels(wastewater.snapshot().facilities, "pendingUnits"),
  };
}

/**
 * Digs lakes and rivers of all depths, where nothing is built. Also puts some
 * towns below sea level, where it gets hotter than anywhere in the game.
 */
function addWater(random, save) {
  const { width, samples } = save.world.terrain;
  const isTaken = new Set(
    [
      ...save.roads.cells,
      ...save.zoning.cells,
      ...save.buildings.items,
      ...save.utilities.facilities,
    ].map(({ x, y }) => y * width + x),
  );
  const { channels } = save.world.hydrology;
  const wells = random.nextInt(30);
  const isCoastal = random.nextInt(4) === 0;
  for (let well = 0; well < wells; well++) {
    const channel = channels[random.nextInt(2 * channels.length + 1)];
    const cell = channel?.fromIndex ?? random.nextInt(samples.length);
    if (isTaken.has(cell)) continue;
    const kinds = ["lake", "river", "coast"];
    samples[cell].surfaceWater = isCoastal
      ? "coast"
      : kinds[random.nextInt(kinds.length)];
    samples[cell].buildable = false;
    samples[cell].elevationMeters -= random.nextInt(70);
  }
  if (random.nextInt(4) === 0)
    for (const sample of samples) sample.elevationMeters -= 1_000;
  // Saves have an older copy of the ground, which must agree.
  const world = WorldFoundation.restore(save.world);
  save.terrain.cells = world.legacyTerrain().snapshot();
}

/**
 * Changes what water plants have stored and waiting, moves a utility, and makes
 * another need maintenance at the same time as the first one.
 */
function changeUtilities(random, save) {
  const { width, height } = save.world.terrain;
  const moved = save.utilities.facilities[random.nextInt(8)];
  if (moved) {
    moved.x = random.nextInt(width);
    moved.y = random.nextInt(height);
  }
  const [first, second] = save.utilities.facilities;
  if (second?.id === "utility:2" && first.type === "power") {
    second.id = "utility:241";
    save.utilities.nextId = Math.max(save.utilities.nextId, 242);
    for (const list of [
      save.waterSupply.facilities,
      save.wastewater.facilities,
    ])
      for (const plant of list)
        if (plant.facilityId === "utility:2") plant.facilityId = second.id;
    save.isolatedAlternatePowerPlantIds =
      save.isolatedAlternatePowerPlantIds.filter((id) => id !== "utility:2");
  }
  const areFull = random.nextInt(4) === 0;
  const level = () =>
    areFull || random.nextInt(3) ? 150 : random.nextInt(151);
  for (const plant of save.waterSupply.facilities) plant.storageUnits = level();
  for (const plant of save.wastewater.facilities) plant.pendingUnits = level();
}

/** Two stations on one street, which together have too little to spare. */
function compareSharedPower() {
  const core = new SimulationCore({
    worldConfig: { width: 24, height: 9, preset: "plain" },
    seed: 3,
    startingFunds: 1e6,
  });
  const row = (y) => Array.from({ length: 24 }, (_, x) => ({ x, y }));
  for (const y of [3, 5]) assert.ok(core.buildRoad(row(y), "local").ok);
  for (const x of [4, 9]) assert.ok(core.placeUtility("power", x, 4).ok);
  core.paintZone([{ x: 2, y: 2 }], "industrial");
  core.paintZone(row(6), "industrial");
  const factory = BUILDING_VARIANTS.industrial.at(-1);
  const random = new SeededRandom(1);
  for (const lot of core.lots.list())
    placeBuilding(random, core, 0, lot, factory);
  const save = structuredClone(serializeCore(core));
  for (const building of save.buildings.items) building.status = "occupied";
  const text = JSON.stringify(save);
  const loaded = hydrateCore(JSON.parse(text));
  const city = engine.loadCity(text);
  const expected = JSON.parse(JSON.stringify(runUtilities(loaded, 200)));
  assertSame("shared power", expected, city.runUtilities(200));
  const shared = expected.rating.stations.map(({ backup }) => backup);
  assert.ok(shared[0] === 180 && shared[1] > 0 && shared[1] < 180, "shares");
  engine.freeCity(city);
}

/**
 * Towns with streets that are joined and cut off again, and buildings between
 * them, whose utilities are built, isolated and run at all times of the year.
 */
function compareUtilities() {
  compareSharedPower();
  const random = new SeededRandom(1880);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what) => happened.set(what, (happened.get(what) ?? 0) + 1);
  for (let town = 0; town < UTILITY_TOWNS; town++) {
    const [width, height] = [10 + random.nextInt(12), 9 + random.nextInt(8)];
    const isOld = town % 6 === 5;
    let core = new SimulationCore({
      ...(isOld
        ? { terrain: TerrainGrid.generate(width, height, town) }
        : {
            worldConfig: {
              width,
              height,
              preset: WORLD_FORM_PRESETS[town % WORLD_FORM_PRESETS.length],
            },
          }),
      seed: 7_000 + town,
      startingFunds: town % 5 ? 1e6 : 60_000,
    });
    const span = town % 3 ? 2 : 2 + random.nextInt(2);
    const streets = [];
    const zones = { residential: [], commercial: [], industrial: [] };
    for (let y = 1; y < height; y += span)
      for (let x = 0; x < width; x++) {
        if (random.nextInt(9) && core.terrain.isBuildable(x, y))
          streets.push({ x, y });
        if (random.nextInt(6) >= town % 5)
          pick(Object.values(zones)).push({ x, y: y + 1 });
      }
    core.buildRoad(streets, "local");
    // In some towns, streets often have water or power to spare for others.
    const spare = [undefined, "water", "power"][town % 3];
    const row = () => 2 + span * random.nextInt(Math.floor(height / span));
    const powered = row();
    for (let plant = 0; spare && plant < 8; plant++) {
      const y = spare === "power" && random.nextInt(4) ? powered : row();
      core.placeUtility(spare, random.nextInt(width), y);
    }
    for (const [zone, cells] of Object.entries(zones))
      core.paintZone(cells, zone);
    for (const lot of core.lots.list()) {
      if (random.nextInt(7) <= town % 7) continue;
      const kinds = BUILDING_VARIANTS[lot.zone];
      // Some towns have only the largest, which need the most water.
      const definition = town % 4 ? pick(kinds) : kinds.at(-1);
      placeBuilding(random, core, 0, lot, definition);
    }

    let city;
    const load = (change) => {
      if (city) engine.freeCity(city);
      const save = structuredClone(serializeCore(core));
      change(random, save);
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      city = engine.loadCity(text);
    };
    load(isOld ? changeUtilities : addWater);
    let tick = random.nextInt(30_000) * 10;
    for (let step = 0; step < UTILITY_STEPS; step++) {
      const name = `utilities ${town}, step ${step}`;
      const stations = core.utilities
        .listFacilities()
        .filter(({ type }) => type === "power");
      const cells = core.terrain.snapshot().map((_, cell) => ({
        x: cell % width,
        y: Math.floor(cell / width),
      }));
      const spot = pick(
        [
          [{ x: random.nextInt(width + 1), y: random.nextInt(height) }],
          core.utilities.listFacilities(),
          cells.filter(
            ({ x, y }) => !core.zoning.get(x, y) && !core.roads.has(x, y),
          ),
          cells.filter(
            ({ x, y }) => !core.zoning.get(x, y) && !core.roads.has(x, y),
          ),
        ]
          .filter(({ length }) => length)
          .map(pick),
      );
      const { x, y } = spot;
      const choice = random.nextInt(16);
      if (choice < 6) {
        const type = pick([
          "power",
          "power",
          "power",
          "water",
          "water",
          "landfill",
        ]);
        const { cost, ...placed } = core.placeUtility(type, x, y);
        assertSame(`${name} placed`, placed, city.placeUtility(type, x, y));
        count(placed.reason ?? "placed");
      } else if (choice < 10) {
        const { x, y } = pick([...stations, ...stations, spot]);
        const isolated = random.nextInt(3) > 0;
        const done = core.setAlternatePowerIsolationAt(x, y, isolated);
        const same = city.isolateStation(x, y, isolated);
        assertSame(`${name} isolated`, done, same);
        count(done.reason ?? "isolated");
      } else if (choice === 10) {
        const cell = pick([{ x, y }, ...core.roads.list()]);
        const cleared = core.bulldozeAt(cell.x, cell.y);
        assertSame(`${name} cleared`, cleared, city.bulldozeAt(cell.x, cell.y));
      } else if (choice === 11) {
        const built = core.buildRoad([{ x, y }], "local");
        assertSame(`${name} road`, built, city.buildRoad([{ x, y }], "local"));
      } else if (choice < 14) {
        load(changeUtilities);
      }
      // Often when a station is due for maintenance.
      const due =
        Number(pick([...stations, undefined])?.id.split(":")[1] ?? 1) - 1;
      tick += 10 * (1 + random.nextInt(4));
      if (random.nextInt(3) === 0)
        tick = (Math.floor(tick / 2_400) + 1) * 2_400 + due * 10;
      if (random.nextInt(20) === 0) tick += random.nextInt(10);
      if (step === 0 && town % 2) tick = random.nextInt(2_400);

      const expected = runUtilities(core, tick);
      const pass = city.runUtilities(tick);
      assertSame(`${name} pass`, JSON.parse(JSON.stringify(expected)), pass);
      assertSame(`${name} saved`, savedUtilities(core), city.utilities());
      for (const { status, backup } of pass.rating.stations) {
        count(status);
        if (backup) count("power sent elsewhere");
      }
      const { water, sewage } = pass;
      if (water.alternateDeliveredUnits) count("water sent elsewhere");
      if (water.spilledUnits) count("water spilled");
      if (water.unservedUnits) count("water missing");
      if (sewage.pendingUnits) count("sewage waiting");
      if (sewage.uncollectedUnits) count("sewage released");
      for (const { intake } of water.facilities)
        count(`from ${intake?.kind ?? "nowhere"}`);
    }
    compareLand(`utilities ${town}`, core, city);
    engine.freeCity(city);
  }
  for (const what of [
    ...UTILITY_REFUSALS.filter((reason) => !reason.includes("ID space")),
    "This station has no alternate feeder frontage.",
    "Select a live power station.",
    "deferred",
    "offline",
    "disconnected",
    "power sent elsewhere",
    "water sent elsewhere",
    "sewage waiting",
    "sewage released",
    "from lake",
    "from river",
    "from channel",
  ])
    assert.ok(happened.has(what), `${what} is covered`);
  return `${UTILITY_TOWNS * UTILITY_STEPS} passes of the utilities`;
}

const SERVICE_TOWNS = 60;
const SERVICE_STEPS = 80;

/** Without what the vehicles, jobs and incidents of a save hold. */
function savedServices(core) {
  const { services, civicInstitutions } = core;
  return {
    residentStaff: civicInstitutions.residentStaffSnapshot(),
    upkeep: civicInstitutions.snapshot(),
    facilities: services.listFacilities(),
    funding: services.fundingSnapshot(),
    fiscalPaymentRatio: services.getFiscalPaymentRatio(),
    nextId: services.getNextId(),
  };
}

/** What `serviceReport` should say, with facilities by name. */
function serviceReport(core) {
  const { services, civicInstitutions } = core;
  const costs = services.operatingCostByDepartment();
  return {
    queuedWaste: civicInstitutions.queuedWaste(),
    departments: DEPARTMENTS.map((department) => ({
      effectiveness: services.fundingEffectiveness(department),
      operatingCost: costs[department],
    })),
    facilities: services.listFacilities().map((facility) => {
      const view = civicInstitutions.view(facility);
      const intake = civicInstitutions.intakeView(facility);
      const renewal = (asset) =>
        civicInstitutions.assessRenewal(facility.id, asset);
      return {
        id: facility.id,
        staffingRatio: view.staffingRatio,
        vehiclesInService: view.vehiclesInService,
        effectiveCapacity: view.effectiveCapacity,
        effectiveness: view.effectiveness,
        limitingFactor: view.limitingFactor,
        classrooms: view.classrooms,
        teachers: view.teachers,
        ...intake,
        buildingRenewal: renewal("building"),
        fleetRenewal: renewal("fleet"),
      };
    }),
  };
}

/** Wears services down, and fills them with patients and waste up to the limits. */
function changeServices(random, save) {
  const pick = (items) => items[random.nextInt(items.length)];
  const { facilities } = save.services;
  const { healthcare, waste } = save.civicInstitutions;
  const { tick } = save.clock;
  const percent = () =>
    pick([0, 39.999, 40, 70, 80, 100, random.nextInt(100_001) / 1_000]);
  const idsOf = (department) =>
    facilities.filter((f) => f.department === department).map(({ id }) => id);
  if (random.nextInt(3))
    for (const row of save.civicInstitutions.facilities) {
      row.staff = random.nextInt(random.nextInt(2) ? 16 : 60);
      row.condition = percent();
      row.fleetCondition = percent();
      const home = save.civicResidentStaff.find(
        ({ facilityId }) => facilityId === row.facilityId,
      );
      home.residents = random.nextInt(row.staff + 1);
    }
  for (const facilityId of idsOf("healthcare")) {
    healthcare.recentWaitTicks = random.nextInt(240_001) / 1_000;
    for (let group = random.nextInt(5); group > 0; group--)
      healthcare.waiting.push({
        facilityId,
        patients: 1 + random.nextInt(30),
        arrivedTick: Math.max(0, tick + 20 - random.nextInt(300)),
        stayTicks: random.nextInt(200),
      });
    if (random.nextInt(3) === 0)
      healthcare.stays.push({
        facilityId,
        patients: 1 + random.nextInt(60),
        releaseTick: tick + random.nextInt(80),
      });
  }
  waste.facilities = idsOf("garbage")
    .filter(() => random.nextInt(4))
    .map((facilityId) => ({
      facilityId,
      intake: random.nextInt(3) ? random.nextInt(300_000) / 700 : 0,
      residue: random.nextInt(2) ? random.nextInt(20_000) / 700 : 0,
      landfillUsed: pick([
        0,
        75_000,
        150_000,
        150_000,
        150_000 - random.nextInt(90_000) / 700,
      ]),
    }));
  // Names do not have to be the game's, or in order.
  if (random.nextInt(2)) {
    const names = facilities.map(({ id }) => id);
    const renamed = JSON.stringify(save).replaceAll(
      /"(service-vehicle:)?service:(\d+)(:\d+)?"/gu,
      (all, before = "", digits, after = "") =>
        names.includes(`service:${digits}`) && digits % 3 === 0
          ? `"${before}Service-${digits * 7}b${after}"`
          : all,
    );
    Object.assign(save, JSON.parse(renamed));
  }
  facilities.sort(() => random.nextInt(3) - 1);
}

/** Towns whose services open, wear down, get renewed, and take patients and waste. */
function compareServices() {
  const random = new SeededRandom(4_112);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what) => happened.set(what, (happened.get(what) ?? 0) + 1);
  for (let town = 0; town < SERVICE_TOWNS; town++) {
    const [width, height] = [10 + random.nextInt(8), 9 + random.nextInt(6)];
    let core = new SimulationCore({
      worldConfig: {
        width,
        height,
        preset: WORLD_FORM_PRESETS[town % WORLD_FORM_PRESETS.length],
      },
      seed: 8_800 + town,
      startingFunds: town % 4 ? 1e7 : 250_000,
    });
    const street = [];
    for (let x = 0; x < width; x++)
      if (core.terrain.isBuildable(x, 4)) street.push({ x, y: 4 });
    core.buildRoad(street, "local");
    core.paintZone([{ x: 2, y: 3 }], "residential");
    let city;
    const load = () => {
      if (city) engine.freeCity(city);
      const save = structuredClone(serializeCore(core));
      changeServices(random, save);
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      city = engine.loadCity(text);
    };
    load();
    // Towns have a few kinds, so that one can be full while others are not.
    const kinds = Object.keys(SERVICE_DEFINITIONS).filter(
      () => random.nextInt(2) === 0,
    );
    if (kinds.length === 0) kinds.push("landfill", "hospital");
    let tick = random.nextInt(3) * random.nextInt(9_000);
    let quotes = [];
    for (let step = 0; step < SERVICE_STEPS; step++) {
      const name = `services ${town}, step ${step}`;
      if (step >= 20 && random.nextInt(14) === 0) load();
      const { civicInstitutions } = core;
      const facilities = core.services.listFacilities();
      const facility = pick([...facilities, undefined]);
      const choice = random.nextInt(step < 20 ? 6 : 16);
      if (choice < 5) {
        const [x, y] = [
          random.nextInt(width + 1),
          random.nextInt(4) ? pick([3, 5]) : random.nextInt(height),
        ];
        const type = pick(kinds);
        const { cost, ...placed } = core.placeServiceFacility(type, x, y);
        assertSame(`${name} placed`, placed, city.placeService(type, x, y));
        count(placed.reason ?? "placed");
      } else if (choice === 5) {
        const department = pick(DEPARTMENTS);
        const percent = pick([0, 50, 100, 150, 200, Number.NaN]);
        assertSame(
          `${name} budget`,
          core.setServiceFunding(department, percent),
          city.setFunding(department, percent),
        );
      } else if (choice === 6) {
        const ratio = pick([0, 0.37, 0.9, 1, 1, 2, Number.NaN]);
        core.services.setFiscalPaymentRatio(ratio);
        city.setPaymentRatio(ratio);
      } else if (choice < 10 && facility) {
        const quote = pick([
          ...quotes,
          core.facilityRenewalQuote(facility.id, "building"),
          core.facilityRenewalQuote(facility.id, "fleet"),
        ]);
        if (quote) {
          const { affordable, ...order } = quote;
          if (random.nextInt(40) === 0) order.facilityId = "service:none";
          const { cost, ...result } = core.renewServiceFacilityAsset(order);
          if (result.ok) result.cost = cost;
          assertSame(`${name} renewed`, result, city.renewService(order));
          count(result.reason ?? `renewed ${order.asset}`);
        }
      }
      quotes = facilities
        .flatMap(({ id }) => [
          core.facilityRenewalQuote(id, "building"),
          core.facilityRenewalQuote(id, "fleet"),
        ])
        .filter((quote) => quote?.eligible);
      for (const { id, x, y } of facilities) {
        if (random.nextInt(3)) continue;
        const amount = pick([0, -1, 0.7, random.nextInt(900) / 7]);
        const delivered = civicInstitutions.deliverWaste(id, amount);
        assertSame(
          `${name} delivered`,
          delivered,
          city.deliverWaste(x, y, amount),
        );
        const severity = pick([-1, 0, 0.123, 0.5, 1, 3]);
        assertSame(
          `${name} patient`,
          civicInstitutions.admitAmbulancePatient(id, city.tick, severity),
          city.admitPatient(x, y, severity),
        );
      }
      tick += pick([1, 5, 10, 25, 25, 30, 60]);
      const residents = pick([0, 20, 90, 700, 9_000, random.nextInt(20_000)]);
      const labor = {
        unemployedResidents: pick([0, 1, 2, 4, 50, residents]),
        residents,
      };
      core.clock.tick = tick;
      const before = civicInstitutions.residentStaffTotal();
      const isShift = civicInstitutions.advance(tick, labor);
      civicInstitutions.advanceIntake(tick);
      assertSame(`${name} shift`, isShift, city.runServices(tick, labor));
      count(isShift ? "shift" : "no shift");
      const after = civicInstitutions.residentStaffTotal();
      if (after > before) count("residents hired");
      if (after < before) count("residents laid off");
      for (let pass = random.nextInt(4); pass > 0; pass--)
        assertSame(
          `${name} waste`,
          civicInstitutions.processWaste(),
          city.processWaste(),
        );

      const report = city.serviceReport();
      const byName = (a, b) => a.id.localeCompare(b.id);
      report.facilities.sort(byName);
      assertSame(`${name} report`, serviceReport(core), report);
      assertSame(`${name} saved`, savedServices(core), city.services());
      for (const row of report.facilities) {
        count(`limited by ${row.limitingFactor}`);
        if (row.waitingPatients) count("patients waiting");
      }
      if (report.queuedWaste) count("waste waiting");
      const { turnedAway } = civicInstitutions.healthcareTotals();
      if (turnedAway) count("patients turned away");
    }
    compareLand(`services ${town}`, core, city);
    engine.freeCity(city);
    // The first did not save upkeep, and the others not who lives in the city.
    for (const save of [serializeCoreV10, serializeCoreV11, serializeCoreV28]) {
      const text = JSON.stringify(save(core));
      const old = engine.loadCity(text);
      assertSame(
        `services ${town}, ${save.name}`,
        savedServices(hydrateCore(JSON.parse(text))),
        old.services(),
      );
      engine.freeCity(old);
    }
  }
  for (const what of [
    ...SERVICE_REFUSALS.filter((reason) => !reason.includes("ID space")),
    ...RENEWAL_REFUSALS,
    "renewed building",
    "renewed fleet",
    "residents hired",
    "residents laid off",
    "limited by staff",
    "limited by condition",
    "limited by fleet",
    "limited by none",
    "patients turned away",
  ])
    assert.ok(happened.has(what), `${what} is covered`);
  return `${SERVICE_TOWNS * SERVICE_STEPS} rounds of services`;
}

const LIMITS = [
  "minimum-area",
  "minimum-frontage",
  "disconnected-envelope",
  "front-setback",
  "rear-setback",
  "side-setback",
  "coverage",
  "parking",
  "far",
  "height",
];

const BUILDING_SITES = 60;
const rangeOf = (values) => [Math.min(...values), Math.max(...values)];
const zoneOf = ({ zoningDistrictId }) => zoningDistrictId;

/**
 * Streets where parcels are joined and split, share buildings of one kind, and
 * have owners. Then everything is bulldozed, a cell at a time.
 */
function compareBuildingSites() {
  const random = new SeededRandom(78);
  const pick = (items) => items[random.nextInt(items.length)];
  const seenHere = { split: 0, shared: 0, legal: 0, illegal: 0, refused: 0 };
  let cleared = 0;
  for (let site = 0; site < BUILDING_SITES; site++) {
    const core = new SimulationCore({
      worldConfig: { width: 18, height: 6, preset: "plain" },
      seed: site,
      startingFunds: 1e6,
    });
    const row = (y) => Array.from({ length: 14 }, (_, x) => ({ x: x + 2, y }));
    core.buildRoad(row(2), "local");
    const cells = [...row(1), ...row(3)];
    for (let start = 0; start < cells.length; start += 7) {
      const zone = pick(["residential", "commercial", "industrial"]);
      core.paintZone(cells.slice(start, start + 7), zone);
    }

    const lots = core.lots.list();
    // The game does not survey split land again, so buildings keep their places.
    const isSplit = site % 4 === 0;
    for (let round = 0; isSplit && round < 3; round++)
      for (const { id } of core.cadastre.listParcels()) {
        const ring = core.cadastre.parcelPolygon(id);
        const [left, right] = rangeOf(ring.map(({ x }) => x));
        const [top, bottom] = rangeOf(ring.map(({ y }) => y));
        // Often through the middle of a cell. Cut along the street, only one
        // half can have a lot.
        const x = left + 10 * (1 + random.nextInt((right - left) / 10));
        const cut = random.nextInt(4)
          ? [
              { x, y: top },
              { x, y: bottom },
            ]
          : [
              { x: left, y: top + 10 },
              { x: right, y: top + 10 },
            ];
        if (random.nextInt(2) && x < right) {
          const split = core.cadastralMutations.splitParcel(id, cut);
          if (split.committed) seenHere.split++;
        }
      }
    const land = core.cadastre.snapshot();
    const parcels = land.parcels.map((parcel) =>
      random.nextInt(4) || !isSplit
        ? parcel
        : { ...parcel, frontageEdgeIds: [] },
    );
    core.cadastre.replaceSnapshot({ ...land, parcels });
    for (const parcel of core.cadastre.listParcels()) {
      const ownerId = pick([undefined, "owner:1", `owner:${parcel.id}`]);
      if (!ownerId) continue;
      const holding = { parcelId: parcel.id, ownerId, reservationValue: 1 };
      core.propertyMarket.registerHolding(holding);
      if (random.nextInt(3) === 0) sellParcel(core, parcel.id);
    }
    core.lots.rebuildFromCadastre(core.cadastre, zoneOf);
    const favorite = random.nextInt(3);
    for (const lot of lots) {
      if (random.nextInt(4) === 0) continue;
      const definition =
        BUILDING_VARIANTS[lot.zone][
          random.nextInt(3) ? favorite : random.nextInt(3)
        ];
      placeBuilding(random, core, site, lot, definition);
    }
    if (!isSplit) {
      core.rebuildCadastreFromLegacyState();
      const standing = core.buildings.listV2();
      for (const building of standing) {
        if (building.entitlement.legalNonconforming) seenHere.illegal++;
        else seenHere.legal++;
        if (building.id.includes("legacy")) seenHere.shared++;
        if (random.nextInt(2)) building.id = `building:${random.nextInt(1e6)}`;
        if (random.nextInt(4) === 0)
          building.footprint = building.footprint.map(({ x, y }) =>
            normalizePoint({ x: x + 0.01, y }),
          );
      }
      core.buildings.restoreV2(standing);
    }

    const city = engine.loadCity(JSON.stringify(serializeCore(core)));
    const name = `site ${site}`;
    compareLand(name, core, city);
    const order = [...cells, ...cells];
    while (order.length) {
      const [{ x, y }] = order.splice(random.nextInt(order.length), 1);
      const result = core.bulldozeAt(x, y);
      assertSame(`${name} bulldozed`, result, city.bulldozeAt(x, y));
      compareLand(`${name} after ${x},${y}`, core, city);
      if (result.ok) cleared++;
      else seenHere.refused++;
    }
    engine.freeCity(city);
  }
  for (const [outcome, times] of Object.entries(seenHere))
    assert.ok(times > 20, `${outcome} buildings are covered`);
  return `${cleared} buildings and zones cleared on ${BUILDING_SITES} shared streets`;
}

/** Changes roads and zones in both, with money coming in and running out. */
function compareLandEdits() {
  const random = new SeededRandom(77);
  const outcomes = new Map();
  const count = (what) => outcomes.set(what, (outcomes.get(what) ?? 0) + 1);
  for (let town = 0; town < TOWNS; town++) {
    const size = {
      width: 6 + random.nextInt(24),
      height: 6 + random.nextInt(16),
    };
    const core = new SimulationCore({
      ...(town % 4 === 3
        ? { terrain: TerrainGrid.generate(size.width, size.height, town) }
        : {
            worldConfig: {
              ...size,
              preset: WORLD_FORM_PRESETS[town % WORLD_FORM_PRESETS.length],
            },
          }),
      seed: 900 + town,
      startingFunds: town % 2 ? 1e6 : random.nextInt(4_000),
    });
    const area = { x: 0, y: 0, ...size };
    editLand(`town ${town}`, random, core, area, LAND_STEPS, count);
    const save = serializeCore(core);
    compareTurnedLand(`town ${town} turned`, town, core, count);
    save.roads.revision += 0.75;
    // Of a cell that is listed twice, the later one counts.
    const [road] = save.roads.cells;
    if (road) save.roads.cells.push({ ...road, type: "arterial" });
    const [zone] = save.zoning.cells;
    if (zone) save.zoning.cells.push({ ...zone, zone: "industrial" });
    const text = JSON.stringify(save);
    const reloaded = engine.loadCity(text);
    compareLand(
      `town ${town} reloaded`,
      hydrateCore(JSON.parse(text)),
      reloaded,
    );
    engine.freeCity(reloaded);
  }
  const lived = SimulationCore.createLivingCity();
  const center = { x: 46, y: 29, width: 22, height: 16 };
  editLand("living city", random, lived, center, LAND_STEPS * 4, count);

  for (const outcome of [
    "road built",
    "road bulldozed",
    "zoned",
    "nothing zoned",
    "zone bulldozed",
    "nothing to bulldoze",
    "road is required frontage",
    "building bulldozed",
    "completion",
    "renaming",
    "reshaped",
    "utility",
    "service",
    "stop",
    "depot",
    "rules",
    "split",
    "deed",
    "holding",
    "easement",
    "building",
    "parcel with buildings",
    "parcel too small",
    ...BUILDING_TYPOLOGIES.map(({ id }) => id),
    ...LIMITS.map((code) => `limit ${code}`),
    ...ROAD_REFUSALS,
  ])
    assert.ok(outcomes.get(outcome) > 2, `${outcome} is covered`);
  const total = (names) =>
    names.reduce((sum, name) => sum + outcomes.get(name), 0);
  const removed = total([
    "road bulldozed",
    "zone bulldozed",
    "building bulldozed",
  ]);
  return `${outcomes.get("road built")} roads built (${total(ROAD_REFUSALS)} refused by both), ${outcomes.get("zoned")} areas zoned and ${removed} cells cleared`;
}

const STREET_PLANS = 30;
const STREET_EDITS = 12;
const TRIPS = 24;
// Order matches TurnKind in engine/prism/city/src/network.rs.
const TURNS = ["through", "right", "left"];

/** The game's street network, with positions in place of names. */
function numberedNetwork(snapshot, width) {
  const positions = (items) =>
    new Map(items.map(({ id }, position) => [id, position]));
  const junctions = positions(snapshot.junctions);
  const carriageways = positions(snapshot.carriageways);
  return {
    junctions: snapshot.junctions.map(({ x, y }) => y * width + x),
    carriageways: snapshot.carriageways.map((way) => [
      junctions.get(way.fromJunctionId),
      junctions.get(way.toJunctionId),
    ]),
    turns: snapshot.movements.map((turn) => [
      carriageways.get(turn.fromCarriagewayId),
      carriageways.get(turn.toCarriagewayId),
      TURNS.indexOf(turn.turnKind),
      turn.permissions,
    ]),
  };
}

/** Asks both sides for the same trips, on empty roads and on random costs. */
function compareTrips(name, random, core, city, count) {
  const streets = core.transportation3R;
  const graph = core.transportationGraph;
  const snapshot = streets.networkSnapshot();
  const topology = buildRoutingTopology(snapshot, buildLaneGroups(snapshot));
  const { junctions, carriageways } = snapshot;
  const position = new Map(carriageways.map(({ id }, index) => [id, index]));
  const wayOf = (edge) =>
    position.get(streets.carriagewayIdForLegacyEdge(edge));
  const turning = new MovementAwarePathfindingSystem();
  if (junctions.length === 0) return;
  for (let trip = 0; trip < TRIPS; trip++) {
    const [start, end] = [0, 0].map(() => random.nextInt(junctions.length));
    const [from, to] = [start, end].map((index) => junctions[index]);
    const nodes = [from, to].map(({ x, y }) => `n:${x},${y}`);
    // Few different costs, so that many routes tie.
    const costs = carriageways.map(
      () => [1, 1, 2, 3, 1 / 3, 7.7, Number.NaN, -1][random.nextInt(8)],
    );
    const edgeCost = (edge) => costs[wayOf(edge.id)];
    const traffic = [
      VEHICLE_PERMISSION.privateCar,
      VEHICLE_PERMISSION.bus,
      VEHICLE_PERMISSION.privateCar | VEHICLE_PERMISSION.bicycle,
    ][random.nextInt(3)];
    const legal = { permissions: traffic, destinationAccessible: true };
    const answers = {
      empty: [
        core.pathfinding.findRoute(graph, ...nodes),
        city.route(start, end),
      ],
      busy: [
        core.pathfinding.findRoute(graph, ...nodes, { edgeCost }),
        city.route(start, end, { costs }),
      ],
      "empty with turns": [
        turning.findRoute(topology, from.id, to.id, {
          permissions: traffic,
          costEpoch: 0,
        }),
        city.route(start, end, { traffic }),
      ],
      "busy with turns": [
        streets.findLegacyRoute(graph, ...nodes, { ...legal, edgeCost }),
        city.route(start, end, { traffic, costs }),
      ],
    };
    for (const [kind, [game, rust]] of Object.entries(answers)) {
      const expected = game && {
        cost: game.totalCost,
        carriageways:
          game.carriagewayIds?.map((id) => position.get(id)) ??
          game.edgeIds.map(wayOf),
      };
      assertSame(`${name}, trip ${trip} ${kind}`, expected, rust);
      count(game ? kind : `no route ${kind}`);
    }
  }
}

/** Builds random streets in both, bans turns, and compares every route. */
function compareStreets() {
  const random = new SeededRandom(4242);
  const outcomes = new Map();
  const count = (what) => outcomes.set(what, (outcomes.get(what) ?? 0) + 1);
  for (let plan = 0; plan < STREET_PLANS; plan++) {
    // Wide enough for names with one, two and three digits.
    const size =
      plan % 10 === 9
        ? { width: 112, height: 4 }
        : { width: 5 + random.nextInt(12), height: 5 + random.nextInt(12) };
    const core = new SimulationCore({
      worldConfig: { ...size, preset: "plain" },
      seed: 40 + plan,
      startingFunds: 1e7,
    });
    const load = () => engine.loadCity(JSON.stringify(serializeCore(core)));
    const city = load();
    const streets = core.transportation3R;
    for (let edit = 0; edit < STREET_EDITS; edit++) {
      const name = `streets ${plan}, edit ${edit}`;
      for (let road = 0; road < 4; road++) {
        const path = randomPath(random, size);
        const type = ["local", "collector", "arterial"][random.nextInt(3)];
        core.buildRoad(path, type);
        city.buildRoad(path, type);
      }
      const old = core.roads.list()[random.nextInt(40)];
      if (old) {
        const before = streets.privateCarLeftTurnSnapshot().length;
        core.bulldozeAt(old.x, old.y);
        city.bulldozeAt(old.x, old.y);
        if (streets.privateCarLeftTurnSnapshot().length < before)
          count("ban removed with its street");
      }
      streets.refreshNetwork(core.roads, core.transportationGraph);
      const { movements, junctions } = streets.networkSnapshot();
      const place = new Map(
        junctions.map(({ id, x, y }) => [id, `n:${x},${y}`]),
      );
      for (let ban = 0; ban < 6 && movements.length > 0; ban++) {
        const turn = random.nextInt(movements.length);
        const { id, junctionId } = movements[turn];
        const banned = random.nextInt(4) > 0;
        const { ok } = streets.setPrivateCarLeftTurn(
          core.roads,
          core.transportationGraph,
          place.get(junctionId),
          id,
          banned,
        );
        assert.equal(city.setTurnBan(turn, banned), ok, name);
        count(ok ? "ban" : "not a left turn");
      }
      assertSame(
        `${name} network`,
        numberedNetwork(streets.networkSnapshot(), size.width),
        city.network(),
      );
      if (edit % 4 === 3) compareTrips(name, random, core, city, count);
    }
    const reloaded = load();
    assertSame(`streets ${plan} saved`, city.network(), reloaded.network());
    engine.freeCity(reloaded);
    engine.freeCity(city);
  }
  const kinds = ["empty", "busy", "empty with turns", "busy with turns"];
  for (const outcome of [
    "ban",
    "not a left turn",
    "ban removed with its street",
    ...kinds.flatMap((kind) => [kind, `no route ${kind}`]),
  ])
    assert.ok(outcomes.get(outcome) > 20, `${outcome} is covered`);
  const found = kinds.reduce((sum, kind) => sum + outcomes.get(kind), 0);
  const lost = kinds.reduce(
    (sum, kind) => sum + outcomes.get(`no route ${kind}`),
    0,
  );
  return `${STREET_PLANS * STREET_EDITS} street networks, ${found} routes (${lost} more have none)`;
}

const JUNCTION_TOWNS = 60;
const JUNCTION_STEPS = 60;

/** Four greens that make a cycle, or now and then something that is not one. */
function randomTiming(random) {
  const greens = Array.from({ length: 4 }, () => 1 + random.nextInt(24));
  const cycleTicks = greens.reduce((sum, green) => sum + green, 0);
  const timing = {
    cycleTicks,
    horizontalThroughTicks: greens[0],
    horizontalLeftTicks: greens[1],
    verticalThroughTicks: greens[2],
    verticalLeftTicks: greens[3],
    phaseOffsetTicks: random.nextInt(cycleTicks),
  };
  const mistakes = [
    { cycleTicks: cycleTicks + 1 },
    { phaseOffsetTicks: cycleTicks },
    { phaseOffsetTicks: -1 },
    { verticalLeftTicks: 0, cycleTicks: cycleTicks - greens[3] },
    { horizontalThroughTicks: greens[0] + 0.5, cycleTicks: cycleTicks + 0.5 },
  ];
  return random.nextInt(5)
    ? timing
    : { ...timing, ...mistakes[random.nextInt(5)] };
}

/** Towns where vehicles wait at junctions while streets and signals change. */
function compareJunctions() {
  const random = new SeededRandom(6_021);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what) => happened.set(what, (happened.get(what) ?? 0) + 1);
  for (let town = 0; town < JUNCTION_TOWNS; town++) {
    const size = {
      width: 4 + random.nextInt(9),
      height: 4 + random.nextInt(4),
    };
    let core = new SimulationCore({
      worldConfig: { ...size, preset: "plain" },
      seed: 6_100 + town,
      startingFunds: 1e7,
    });
    const types = pick([["local"], ["local", "collector", "arterial"]]);
    let city = engine.loadCity(JSON.stringify(serializeCore(core)));
    let tick = random.nextInt(2) * random.nextInt(9_000);
    let vehicles = 0;
    const away = [];
    // Let go, but slow to leave.
    const lingering = [];
    for (let step = 0; step < JUNCTION_STEPS; step++) {
      const name = `junctions ${town}, step ${step}`;
      for (let road = step ? random.nextInt(8) - 6 : 6; road > 0; road--) {
        const path = randomPath(random, size);
        const type = pick(types);
        core.buildRoad(path, type);
        city.buildRoad(path, type);
      }
      const streets = core.transportation3R;
      const { intersections } = streets;
      const refresh = () =>
        streets.refreshNetwork(core.roads, core.transportationGraph);
      const waiting = intersections.queueLength();
      if (random.nextInt(8) === 0) {
        const { x, y } = pick([...core.roads.list(), { x: 0, y: 0 }]);
        const type = core.roads.get(x, y)?.type;
        core.bulldozeAt(x, y);
        city.bulldozeAt(x, y);
        // What was set there and who waited there must not come back.
        if (type && random.nextInt(2)) {
          refresh();
          core.buildRoad([{ x, y }], type);
          city.buildRoad([{ x, y }], type);
          count("street built again");
        }
      }
      refresh();
      if (intersections.queueLength() < waiting)
        count("vehicles gone with their street");
      const { junctions, movements, carriageways } = streets.networkSnapshot();

      for (let choice = 0; choice < 3; choice++) {
        const { x, y } = pick([
          ...junctions,
          { x: random.nextInt(size.width + 1), y: random.nextInt(size.height) },
        ]);
        if (random.nextInt(4) === 0) {
          const control = pick(["stop", "signal"]);
          const result = streets.setJunctionControl(`n:${x},${y}`, control);
          assertSame(
            `${name} control`,
            result,
            city.setJunctionControl(x, y, control),
          );
          count(result.reason ?? control);
        }
        if (random.nextInt(4) === 0) {
          const timing = random.nextInt(6) ? randomTiming(random) : null;
          const result = streets.setJunctionSignalTiming(`n:${x},${y}`, timing);
          if (!result.ok && !CONTROL_REFUSALS.includes(result.reason))
            result.reason = "invalid timing";
          assertSame(
            `${name} timing`,
            result,
            city.setSignalTiming(x, y, timing),
          );
          count(result.reason ?? (timing ? "timed" : "timing taken back"));
        }
      }

      tick += pick([0, 1, 1, 1, 2, 7, 45]);
      for (
        let car = movements.length && random.nextInt(junctions.length);
        car > 0;
        car--
      ) {
        const turn = random.nextInt(movements.length);
        const isKnown = away.length && random.nextInt(5) === 0;
        const kind = pick(["trip", "service-vehicle", "Tram"]);
        const vehicle = {
          vehicleId: isKnown
            ? pick(pick([away, [...lingering, pick(away)]]))
            : `${kind}:${++vehicles}`,
          travelerWeight: pick([
            1,
            1,
            1,
            0.3,
            2.5,
            14,
            random.nextInt(900) / 700 + 0.01,
          ]),
          queuedTick: Math.max(0, tick - random.nextInt(4)),
          ...(random.nextInt(8) ? {} : { priority: "emergency" }),
        };
        intersections.enqueue(movements[turn].id, vehicle);
        city.enqueueVehicle(turn, vehicle);
        away.push(vehicle.vehicleId);
      }
      if (away.length && random.nextInt(3) === 0) {
        const vehicle = pick(away);
        intersections.removeVehicle(vehicle);
        city.removeVehicle(vehicle);
      }

      const shares = new Map();
      for (const { segmentId } of carriageways)
        if (random.nextInt(10) === 0)
          shares.set(segmentId, pick([0, 0.3, 0.5]));
      const openShares = carriageways.map(
        ({ segmentId }) => shares.get(segmentId) ?? 1,
      );
      for (const [junction, { id }] of junctions.entries()) {
        if (random.nextInt(6) === 0) continue;
        const released = intersections.stepJunction(id, tick, {
          capacityMultiplierBySegment: Object.fromEntries(shares),
        });
        assertSame(
          `${name} released at ${id}`,
          released,
          city.stepJunction(junction, tick, openShares),
        );
        if (released.length > 1) count("several released");
        for (const vehicle of released) {
          count(`released at a ${intersections.controlType(id)}`);
          if (random.nextInt(8) === 0) {
            lingering.push(vehicle);
            continue;
          }
          intersections.removeVehicle(vehicle);
          city.removeVehicle(vehicle);
        }
      }
      const snapshot = intersections.snapshot();
      assertSame(`${name} snapshot`, snapshot, city.junctions());

      if (random.nextInt(12) === 0) {
        const save = structuredClone(serializeCore(core));
        // These vehicles make no trips, which this older copy would need.
        save.intersections = {};
        const text = JSON.stringify(save);
        engine.freeCity(city);
        core = hydrateCore(JSON.parse(text));
        city = engine.loadCity(text);
        assertSame(
          `${name} loaded`,
          core.transportation3R.intersections.snapshot(),
          city.junctions(),
        );
        count("loaded");
      }
    }
    engine.freeCity(city);
    // The first did not save junctions this way, and the other no timings.
    for (const save of [serializeCoreV9, serializeCoreV23]) {
      const old = structuredClone(save(core));
      old.intersections = {};
      const text = JSON.stringify(old);
      const held = engine.loadCity(text);
      const { transportation3R } = hydrateCore(JSON.parse(text));
      assertSame(
        `junctions ${town}, ${save.name}`,
        transportation3R.intersections.snapshot(),
        held.junctions(),
      );
      engine.freeCity(held);
    }
  }
  for (const what of [
    ...CONTROL_REFUSALS,
    "stop",
    "signal",
    "timed",
    "timing taken back",
    "vehicles gone with their street",
    "several released",
    "released at a stop",
    "released at a signal",
    "loaded",
  ])
    assert.ok(happened.get(what) > 20, `${what} is covered`);
  return `${JUNCTION_TOWNS * JUNCTION_STEPS} rounds of junctions`;
}

const TRAFFIC_TOWNS = 50;
const TRAFFIC_STEPS = 250;

/** How full streets are in the game, by carriageway. */
function congestion(core, carriageways) {
  const position = new Map(carriageways.map(({ id }, index) => [id, index]));
  const wayOf = (edge) =>
    position.get(core.transportation3R.carriagewayIdForLegacyEdge(edge));
  const streets = [];
  for (const { edgeId, ...metric } of core.traffic.edgeMetrics)
    streets[wayOf(edgeId)] = metric;
  const { edgeMetrics, recentOutcomes, activeVehicles } = core.traffic;
  const report = core.trafficAnalytics.evaluate(
    edgeMetrics,
    recentOutcomes,
    activeVehicles.length,
  );
  const worstBottlenecks = report.worstBottlenecks.map((edge) =>
    Array.from(
      edge.matchAll(/(\d+),(\d+)/g),
      ([, x, y]) => Number(y) * core.terrain.width + Number(x),
    ),
  );
  return { streets, report: { ...report, worstBottlenecks } };
}

/**
 * Sends a car between two nodes on some way through the streets. Returns its edges,
 * or nothing if there is no way.
 */
function sendCar(random, core, city, nodes, trip) {
  const { transportation3R: streets, transportationGraph: graph } = core;
  const costs = new Map();
  const route = streets.findLegacyRoute(graph, ...nodes, {
    permissions: VEHICLE_PERMISSION.privateCar,
    destinationAccessible: true,
    edgeCost: ({ id }) => {
      if (!costs.has(id)) costs.set(id, 1 + random.nextInt(9));
      return costs.get(id);
    },
  });
  if (!route) return undefined;
  const { edgeIds } = route;
  const freeFlowTicks = edgeIds.reduce(
    (sum, id) => sum + graph.getEdge(id).freeFlowTicks,
    0,
  );
  core.traffic.submitTrip(trip, route, core.clock.tick, freeFlowTicks);
  const { carriageways } = streets.networkSnapshot();
  const position = new Map(carriageways.map(({ id }, index) => [id, index]));
  const wayOf = (id) => position.get(streets.carriagewayIdForLegacyEdge(id));
  city.submitTrip({ ...trip, route: edgeIds.map(wayOf) });
  return edgeIds;
}

/** Towns where cars drive, queue and arrive while their streets change. */
function compareTraffic() {
  const random = new SeededRandom(7_707);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < TRAFFIC_TOWNS; town++) {
    const size = {
      width: 6 + random.nextInt(8),
      height: 5 + random.nextInt(8),
    };
    let core = new SimulationCore({
      worldConfig: { ...size, preset: "plain" },
      seed: 7_800 + town,
      startingFunds: 1e7,
    });
    for (let road = 0; road < 9; road++)
      core.buildRoad(
        randomPath(random, size),
        pick(["local", "local", "collector", "arterial"]),
      );
    let tick = random.nextInt(2) * random.nextInt(9_000);
    core.clock.tick = tick;
    blockStreets(random, core, TRAFFIC_STEPS);
    let city = engine.loadCity(JSON.stringify(serializeCore(core)));
    let trips = 0;
    // Some towns are quiet, and in others the streets are full.
    const crowd = pick([1, 4, 40]);
    for (let step = 0; step < TRAFFIC_STEPS; step++) {
      const name = `traffic ${town}, step ${step}`;
      const streets = core.transportation3R;
      const { traffic } = core;
      if (random.nextInt(30) === 0) {
        const { failedTrips } = traffic;
        const queued = streets.intersections.queueLength();
        if (random.nextInt(3)) {
          const { x, y } = pick([...core.roads.list(), { x: 0, y: 0 }]);
          core.bulldozeAt(x, y);
          city.bulldozeAt(x, y);
        } else {
          const path = randomPath(random, size);
          core.buildRoad(path, "local");
          city.buildRoad(path, "local");
        }
        if (traffic.failedTrips > failedTrips) count("street gone");
        if (streets.intersections.queueLength() < queued)
          count("queue gone with its street");
        assertSame(`${name} edited`, traffic.snapshotState(), city.traffic());
      }
      const { junctions, carriageways } = streets.networkSnapshot();
      for (let car = random.nextInt(4) - 1; car > 0 && junctions[0]; car--) {
        const nodes = [pick(junctions), pick(junctions)].map(
          ({ x, y }) => `n:${x},${y}`,
        );
        const route = sendCar(random, core, city, nodes, {
          id: `trip:${++trips}`,
          purpose: pick(["commute", "shopping"]),
          travelerWeight: pick([
            1,
            0,
            0.7,
            (crowd * random.nextInt(900)) / 700,
          ]),
          originBuildingId: `building:${random.nextInt(9)}`,
          destinationBuildingId: `building:${random.nextInt(9)}`,
        });
        if (route) count(route.length ? "sent" : "already there");
      }

      const loads = carriageways.map(() =>
        random.nextInt(9) ? 0 : pick([3, 0.1, random.nextInt(90) / 7]),
      );
      const crossings = junctions.map(() => Number(random.nextInt(12) === 0));
      tick += random.nextInt(40) ? 1 : 1 + random.nextInt(30);
      core.clock.tick = tick;
      streets.incidents.advance(tick);
      const nodeOf = ({ x, y }) => `n:${x},${y}`;
      traffic.step(
        core.transportationGraph,
        core.intersections,
        tick,
        Object.fromEntries(
          carriageways.map(({ id }, way) => [
            streets.legacyEdgeIdForCarriageway(id),
            loads[way],
          ]),
        ),
        new Set(junctions.filter((_, at) => crossings[at]).map(nodeOf)),
      );
      city.stepTraffic(tick, { loads, crossings });
      const state = traffic.snapshotState();
      assertSame(`${name} cars`, state, city.traffic());
      assertSame(
        `${name} junctions`,
        streets.intersections.snapshot(),
        city.junctions(),
      );
      const crowded = congestion(core, carriageways);
      assertSame(`${name} streets`, crowded, city.congestion());
      const known = city.streets().incidents;
      assertSame(`${name} blocks`, streets.incidents.snapshot(), known);
      const held = Object.values(streets.incidentCapacityMultipliers());
      count("streets blocked", held.filter((share) => share < 1).length);
      if (crowded.report.delayedTripShare > 0) count("delayed trips");
      if (crowded.report.worstBottlenecks.length === 5) count("bottlenecks");
      count("queued", state.vehicles.filter((v) => v.queuedNodeId).length);

      if (random.nextInt(40) === 0) {
        blockStreets(random, core, TRAFFIC_STEPS);
        const save = structuredClone(serializeCore(core));
        // Some arrive sooner than on empty roads, or fail before they left.
        for (const car of save.traffic.vehicles) {
          if (random.nextInt(9) === 0) car.freeFlowTicks *= 40;
          if (random.nextInt(9) === 0) car.departureTick += 90;
        }
        // Some cars wait at a junction that has forgotten them.
        if (random.nextInt(2)) {
          save.transportation3R.intersections.queues = [];
          count(
            "forgotten",
            save.traffic.vehicles.filter((v) => v.queuedNodeId).length,
          );
        }
        const text = JSON.stringify(save);
        engine.freeCity(city);
        core = hydrateCore(JSON.parse(text));
        city = engine.loadCity(text);
        assertSame(
          `${name} loaded`,
          core.traffic.snapshotState(),
          city.traffic(),
        );
        assertSame(
          `${name} streets loaded`,
          congestion(
            core,
            core.transportation3R.networkSnapshot().carriageways,
          ),
          city.congestion(),
        );
      }
    }
    count("arrived", core.traffic.completedTrips);
    engine.freeCity(city);
  }
  for (const what of [
    "sent",
    "already there",
    "arrived",
    "queued",
    "street gone",
    "queue gone with its street",
    "forgotten",
    "delayed trips",
    "bottlenecks",
  ])
    assert.ok(happened.get(what) > 20, `${what} is covered`);
  return `${TRAFFIC_TOWNS * TRAFFIC_STEPS} ticks of traffic`;
}

const TRAVEL_TOWNS = 100;
const TRAVEL_TICKS = 700;

/** How people travel in the game, like the city's `travel`. */
function travelReport(core) {
  const { width } = core.terrain;
  const { decisions, crowdingPenaltyTicks, fiscalOperatingCursor } =
    core.mobility.snapshotState();
  const { fiscalFareCursor } = core.mobility.snapshotState();
  const { tripGeneration, crossings } = serializeCore(core);
  return {
    saved: {
      tripGeneration,
      crossings,
      decisions,
      crowdingPenaltyTicks,
      fiscalOperatingCursor,
      fiscalFareCursor,
    },
    report: core.mobilitySnapshot,
    journeys: core.mobility.streetJourneys().map((journey) => ({
      trip: Number(journey.id.split(":")[1]),
      origin: buildingCell(journey.originBuildingId, width),
      destination: buildingCell(journey.destinationBuildingId, width),
      purpose: journey.purpose,
      departed: journey.departureTick,
      isCycling: journey.mode === "cycle",
      weight: journey.travelerWeight,
      cells: journey.path.map(({ x, y }) => x + y * width),
    })),
  };
}

/** Lets people travel in the game for a tick, as its own `runLegacyV7Tick` does. */
function stepTravel(core) {
  const { tick } = core.clock;
  const routeCycle = core.cycleRoutePlanner();
  const crossingControl = core.crossingControl();
  const routeStroll = core.strollPlanner();
  const graph = core.transportationGraph;
  core.mobilitySnapshot = core.mobility.tick({
    routeCycle,
    crossingControl,
    routeStroll,
    tick,
    roadGraph: graph,
    transit: core.transit,
    pathfinding: core.pathfinding,
    roadTravelTime: (edge) => core.roadTravelTime(edge),
    costEpoch: core.transportationCostEpoch(),
    routeCar: (...trip) => core.routeCarTrip(...trip),
    generalizedCost: (...plan) => core.generalizedTravelCost(...plan),
    travelerSegments: (trip) => core.travelerSegments(trip),
    reserveCarTrip: (trip) => core.reserveCarTrip(trip),
    generateTrips: () =>
      tick % 100 === 0
        ? core.personTrips.generate(
            tick,
            core.buildings.occupied(),
            core.population.population,
            core.employmentSnapshot.employed,
            graph,
            core.tripTravelDemand(),
          )
        : [],
    submitCarTrip: (trip, travelerWeight, route) => {
      core.traffic.submitTrip(
        { ...trip, id: trip.sourceTripId, travelerWeight },
        route,
        tick,
        route.edgeIds.reduce(
          (sum, id) => sum + graph.getEdge(id).freeFlowTicks,
          0,
        ),
      );
      core.afterCarTripSubmitted(route, travelerWeight);
    },
  });
}

/** Adds a transit line. Without a headway, it runs as often as the game suggests. */
function addLine(random, core, mode, stops) {
  const { transit } = core;
  const line = transit.createLine(mode, "");
  core.setTransitLineStops(
    line,
    stops.map(({ id }) => id),
  );
  if (random.nextInt(4)) transit.setHeadway(line, 1 + random.nextInt(60));
  if (random.nextInt(2)) transit.setFare(line, random.nextInt(60) / 7);
  transit.setEnabled(line, random.nextInt(9) > 0);
}

/** A long town with a stop at most doors. Some of them are up a slope. */
function townWithLines(random, town) {
  const pick = (items) => items[random.nextInt(items.length)];
  const [width, height] = [16 + random.nextInt(30), 6];
  const core = new SimulationCore({
    worldConfig: { width, height, preset: "plain" },
    seed: 7_600 + town,
    startingFunds: 1e9,
  });
  const cells = (y) => Array.from({ length: width }, (_, x) => ({ x, y }));
  const rows = [1, 4];
  // Transit is the only way across many gaps. Beside them, doors have two stops.
  for (const y of rows) {
    const road = pick(["local", "local", "arterial"]);
    let block = [];
    for (const cell of [...cells(y), null])
      if (cell && random.nextInt(4)) block.push(cell);
      else {
        if (block.length) core.buildRoad(block, road);
        block = [];
      }
  }
  for (let way = random.nextInt(3); way > 0; way--) {
    const x = random.nextInt(width);
    const street = Array.from({ length: height }, (_, y) => ({ x, y }));
    core.buildRoad(street, "local");
  }
  const modes = rows.map(() => pick(TRANSIT_MODES));
  const kindFor = (mode) =>
    mode === "metro" ? "metro_station" : "surface_stop";
  rows.forEach((y, row) => {
    const zones = { residential: [], commercial: [], industrial: [] };
    for (const cell of cells(y - 1))
      zones[pick(["residential", "commercial", "industrial"])].push(cell);
    for (const [zone, cells] of Object.entries(zones))
      core.paintZone(cells, zone);
    for (const { x, y: at } of [...cells(y), ...cells(y + 1)]) {
      if (random.nextInt(8) === 0 || core.roads.get(x, at)) continue;
      if (random.nextInt(3) === 0) {
        const job = { x, y: at, radius: 0, operation: "raise" };
        core.world.sculptTerrain({ ...job, amountMeters: 2 });
        core.terrain.replaceStateFrom(core.world.legacyTerrain());
      }
      const kind = kindFor(random.nextInt(9) ? modes[row] : pick(modes));
      core.transit.placeStop(kind, x, at, core.treasury);
    }
  });
  const stops = core.transit.listStops();
  const stopsFor = (mode) => stops.filter((it) => it.type === kindFor(mode));
  rows.forEach((y, row) => {
    const along = stopsFor(modes[row]).filter(
      (it) => it.y >= y && it.y <= y + 1,
    );
    const wanted = along
      .filter(() => random.nextInt(9))
      .sort((a, b) => a.x - b.x);
    addLine(random, core, modes[row], wanted);
  });
  for (let line = 1 + random.nextInt(3); line > 0; line--) {
    const mode = pick(["metro", ...modes]);
    const wanted = stopsFor(mode).filter(() => random.nextInt(4) === 0);
    addLine(random, core, mode, wanted);
  }
  for (const lot of core.lots.list())
    if (random.nextInt(6))
      placeBuilding(random, core, 0, lot, pick(BUILDING_VARIANTS[lot.zone]));
  return core;
}

const STREET_TOWNS = 40;
const STREET_TICKS = 700;

/** Towns with so much traffic that streets wear down and cars crash. */
function compareObstructions() {
  const random = new SeededRandom(8_118);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < STREET_TOWNS; town++) {
    let core = townWithServices(random, town);
    let city;
    let tick = 50 * random.nextInt(90);
    core.clock.tick = tick;
    const load = () => {
      core.transportation3R.incidents.advance(tick);
      if (random.nextInt(2)) blockStreets(random, core, 200);
      const text = JSON.stringify(serializeCore(core));
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
    };
    const compare = (name) => {
      assertSame(name, streetsReport(core), city.streets());
      assertSame(`${name} calls`, fieldServices(core), city.fieldServices());
      assertSame(
        `${name} junctions`,
        core.transportation3R.intersections.snapshot(),
        city.junctions(),
      );
    };
    const compareCell = (name, { x, y }) => {
      const { pavement, works } = city.streetsAt(x, y);
      assertSame(`${name} wear`, core.pavementMaintenanceAt(x, y), pavement);
      const links = core.roadWorksAt(x, y);
      const known = links.map((link) => ({
        ...link,
        detours: core
          .previewRoadClosureAt(x, y, link.segmentId)
          .directions.map(({ status, hops }) =>
            hops === null ? { status } : { status, hops },
          ),
      }));
      assertSame(`${name} works`, known, works);
      for (const { detours } of known)
        for (const { status } of detours) count(status);
      return links;
    };
    const work = (name) => {
      const at = pick(core.roads.list());
      const links = compareCell(name, at);
      const { x, y } = at;
      const nowhere = { segmentId: "s:legacy:0,0>9,9", x: x + 1, y: y + 1 };
      const link = links.length && random.nextInt(9) ? pick(links) : nowhere;
      const ticks = pick([
        null,
        10,
        120,
        9,
        121,
        30.5,
        10 + random.nextInt(99),
      ]);
      const result = core.setRoadWorksAt(x, y, link.segmentId, ticks);
      const mine = city.setRoadWorks(at, link, ticks);
      assertSame(`${name} changed`, result, mine);
      count(result.reason ?? (ticks ? "works started" : "works stopped"));
      compare(`${name} after`);
    };
    const resurface = (name) => {
      const at = pick([...core.roads.list(), { x: 0, y: 0 }]);
      compareCell(name, at);
      const { balance } = core.treasury;
      if (random.nextInt(4) === 0) {
        core.treasury.balance = 1;
        load();
      }
      const result = core.resurfaceRoadAt(at.x, at.y);
      assertSame(`${name} done`, result, city.resurface(at.x, at.y));
      count(result.reason ?? "resurfaced");
      const { balance: left } = core.treasury;
      assertSame(`${name} paid`, left, city.treasury().balance);
      if (core.treasury.balance < 2) {
        core.treasury.balance = balance;
        load();
      }
      compare(`${name} after`);
    };
    load();
    compare(`streets ${town} loaded`);
    let trips = 0;
    const crowd = pick([5, 50, 200]);
    for (const end = tick + STREET_TICKS; tick < end;) {
      const name = `streets ${town}, tick ${tick + 1}`;
      // The game may reuse a route for up to ten ticks after streets have changed.
      core.pathfinding.cache.clear();
      const chance = random.nextInt(600);
      if (chance < 4) {
        const places = random.nextInt(3) ? core.roads : core.buildings;
        const { x, y } = pick([...places.list(), { x: 0, y: 0 }]);
        const before = core.transportation3R.pavementSnapshot().length;
        const known =
          core.transportation3R.incidents.snapshot().incidents.length;
        // Taking back an edit refreshes the traffic in the game.
        const { ok } = core.bulldozeAt(x, y);
        city.bulldozeAt(x, y);
        const after = core.transportation3R.pavementSnapshot().length;
        const left =
          core.transportation3R.incidents.snapshot().incidents.length;
        count("worn streets gone", before - after);
        count("obstructions gone", known - left);
        if (ok) compare(`${name} cleared`);
      } else if (chance < 6) {
        const path = randomPath(random, core.terrain);
        const { ok } = core.buildRoad(path, "local");
        city.buildRoad(path, "local");
        if (ok) compare(`${name} built`);
      } else if (chance < 9) {
        load();
        compare(`${name} loaded`);
      } else if (chance < 30)
        for (let more = pick([1, 1, 1, 20]); more > 0; more--)
          work(`${name}, ${more} road works`);
      else if (chance < 45) resurface(`${name} resurfacing`);

      const { nodes } = core.transportationGraph;
      const homes = core.buildings.occupied();
      if (random.nextInt(3) === 0 && homes.length && nodes.length)
        sendCar(random, core, city, [pick(nodes).id, pick(nodes).id], {
          id: `trip:${++trips}`,
          purpose: "commute",
          travelerWeight: 1 + random.nextInt(crowd * 4) / 4,
          originBuildingId: pick(homes).id,
          destinationBuildingId: pick(homes).id,
        });

      tick += 1;
      core.clock.tick = tick;
      const labor = { unemployedResidents: 40, residents: 900 };
      core.civicInstitutions.advance(tick, labor);
      core.civicInstitutions.advanceIntake(tick);
      city.runServices(tick, labor);
      core.refreshTransportationGraph();
      core.prepareTransportationRouting();
      city.prepareStreets(tick);
      const { incidents } = core.transportation3R;
      for (const { id, startTick } of incidents.snapshot().incidents)
        if (id.startsWith("crash:") && startTick === tick)
          count(id.split(":").at(-1));
      if (random.nextInt(4) === 0) compare(name);

      for (const { type } of stepFieldServices(core, tick)) count(type);
      city.stepFieldServices(tick);
      const { junctions, carriageways } =
        core.transportation3R.networkSnapshot();
      core.traffic.step(
        core.transportationGraph,
        core.intersections,
        tick,
        core.serviceVehicles.edgeLoads(),
        new Set(),
      );
      city.stepTraffic(tick, {
        loads: carriageways.map(() => 0),
        crossings: junctions.map(() => 0),
      });
      if (tick % 10 === 0) compareServiceRound(random, name, core, city);
      if (random.nextInt(4) === 0) {
        compare(`${name} driven`);
        assertSame(
          `${name} cars`,
          core.traffic.snapshotState(),
          city.traffic(),
        );
      }
    }
    count("worn streets", core.transportation3R.pavementSnapshot().length);
    engine.freeCity(city);
  }
  for (const what of [
    ...RESURFACE_REFUSALS,
    ...WORKS_REFUSALS,
    "works started",
    "works stopped",
    "resurfaced",
    "already-blocked",
    "alternate",
    "no-alternate",
    "minor",
    "major",
    "severe",
    "arrived",
    "completed",
    "worn streets",
    "worn streets gone",
    "obstructions gone",
  ])
    assert.ok(happened.get(what) > 3, `${what} is covered`);
  return `${STREET_TOWNS * STREET_TICKS} ticks of worn and blocked streets`;
}

/** Saves with impossible crashes, road works or wear. */
function compareBrokenObstructions() {
  const random = new SeededRandom(98);
  const core = townWithServices(random, 1);
  core.clock.tick = 500;
  core.transportation3R.incidents.advance(500);
  reportCrash(random, core);
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const segments = core.transportation3R.networkSnapshot().segments;
  save.pavementWear = segments
    .slice(0, 2)
    .map(({ id }, at) => ({ segmentId: id, wearBasisPoints: 40 + at }));
  const all = (damage) => (save) => damage(save.transportation3R.incidents);
  const incident = (damage) => all((it) => damage(it.incidents[0]));
  const wear = (damage) => (save) => damage(save.pavementWear[0]);
  const fire = (damage) => (save) =>
    damage(save.services.incidents.at(-1).roadwayTarget);
  const job = (damage) => (save) =>
    damage(save.services.jobs.at(-1).roadwayTarget);
  const both = (damage) => (save) => {
    fire(damage)(save);
    job(damage)(save);
  };
  const breaks = {
    "nothing wrong": () => {},
    "no obstructions": (save) => delete save.transportation3R.incidents,
    "no list": all((it) => delete it.incidents),
    "null for one": all((it) => (it.incidents = [null])),
    "no tick": all((it) => delete it.currentTick),
    "a tick below zero": all((it) => (it.currentTick = -1)),
    "half a tick": all((it) => (it.currentTick = 4.5)),
    "the same twice": all((it) => it.incidents.push({ ...it.incidents[0] })),
    "no name": incident((it) => (it.id = "")),
    "no segment": incident((it) => (it.segmentId = "")),
    "no lanes": incident((it) => delete it.laneIds),
    "a nameless lane": incident((it) => (it.laneIds = [""])),
    "an end before the start": incident((it) => (it.endTick = it.startTick)),
    "a start at half a tick": incident((it) => (it.startTick += 0.5)),
    "a start below zero": incident((it) => (it.startTick = -1)),
    "an end too late": incident((it) => (it.endTick = 2 ** 53)),
    "more than open": incident((it) => (it.capacityMultiplier = 1.1)),
    "less than closed": incident((it) => (it.capacityMultiplier = -0.1)),
    "no number for open": incident((it) => (it.capacityMultiplier = null)),
    "a negative delay": incident((it) => (it.traversalPenaltyTicks = -1)),
    "an endless delay": incident((it) => (it.traversalPenaltyTicks = null)),
    "no crash for the call": all((it) => (it.incidents = [])),
    "road works for the call": incident((it) => (it.kind = "closure")),
    "another start": incident((it) => (it.startTick += 1)),
    "other help": incident((it) => (it.requiredResponse = "fire")),
    "other lanes": incident((it) => (it.laneIds = [])),
    "another segment": incident((it) => (it.segmentId = segments[1].id)),
    "a street that is gone": incident((it) => {
      it.segmentId = "s:legacy:90,90>91,90";
    }),
    "a badly named crash": both((it) => (it.crashId = "crash:4")),
    "a crash of another kind": both((it) => (it.crashId += "s")),
    "an anchor elsewhere": both((it) => (it.anchorNodeId = "n:0,0")),
    "no lanes for the call": both((it) => (it.laneIds = [])),
    "a lane twice for the call": both((it) => it.laneIds.push(it.laneIds[0])),
    "a call for another segment": both((it) => {
      it.segmentId = segments[1].id;
    }),
    "worn below nothing": wear((it) => (it.wearBasisPoints = -1)),
    "worn by nothing": wear((it) => (it.wearBasisPoints = 0)),
    "half a part worn": wear((it) => (it.wearBasisPoints = 1.5)),
    "worn too much": wear((it) => (it.wearBasisPoints = 6001)),
    "worn without a street": wear((it) => (it.segmentId = "s:legacy:9,9>9,9")),
    "a nameless worn street": wear((it) => delete it.segmentId),
    "worn twice": ({ pavementWear }) =>
      pavementWear.push({ ...pavementWear[0] }),
    "null for wear": (save) => (save.pavementWear = null),
    "no wear": (save) => delete save.pavementWear,
  };
  return compareBroken(save, breaks, {});
}

/** Turns some households into others with as many people, a home at a time. */
function mixHouseholds(random, core) {
  const { cohorts, ...rest } = core.households.snapshot();
  const sameSize = [
    ["young_single", "single", "senior_single"],
    ["couple", "senior_couple"],
  ];
  const mixed = new Map();
  for (const cohort of cohorts) {
    const kinds = sameSize.find((all) => all.includes(cohort.type));
    const type =
      kinds && random.nextInt(2)
        ? kinds[random.nextInt(kinds.length)]
        : cohort.type;
    const key = [cohort.buildingId, cohort.band, cohort.tenure, type].join("|");
    const known = mixed.get(key);
    if (known) known.households += cohort.households;
    else mixed.set(key, { ...cohort, type });
  }
  core.households.restore({ ...rest, cohorts: [...mixed.values()] });
}

/** Towns where people choose how to get to work and to shops. */
function compareTravel() {
  const random = new SeededRandom(3_317);
  const pick = (items) => items[random.nextInt(items.length)];
  const share = () => random.nextInt(1_000) / 999;
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < TRAVEL_TOWNS; town++) {
    const preset = pick(["plain", "plain", "river_valley"]);
    let core =
      town % 2
        ? townWithLines(random, town)
        : town % 4
          ? townWithServices(random, town, false, preset)
          : townWithBusinesses(random, (town % 8 ? 1 : 4) * town);
    const { width } = core.terrain;
    let city;
    // The game forgets the journeys on its map when it takes back an edit.
    let known = 1;
    const forget = () => {
      if (core.mobility.streetJourneys().length) return;
      known = core.tripGeneration.getNextTripId();
      count("journeys forgotten");
    };
    const isQuiet = random.nextInt(3) === 0;
    const load = (change = () => {}) => {
      core.transportation3R.incidents.advance(tick);
      if (!isQuiet) blockStreets(random, core, 250);
      const save = JSON.parse(JSON.stringify(serializeCore(core)));
      change(save);
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
      // Edits would also find homes for new people, at prices Rust does not know here.
      const { housingRelocationSnapshot } = core;
      core.housingRelocation.reconcile = () => housingRelocationSnapshot;
    };
    const people = () => {
      const capacity = core.buildings.residentialCapacity();
      core.population.restore(Math.floor(capacity * pick([1, 1, share(), 0])));
      core.restoreHousingState();
      const { cohorts } = core.households.snapshot();
      if (random.nextInt(4) || !cohorts.length) {
        core.households.restore({
          cohorts: [],
          formedHouseholds: 0,
          lastSettledTick: -1,
        });
        core.reconcileHouseholds();
      }
      // Otherwise every home has all kinds of households in their usual shares.
      if (random.nextInt(3)) mixHouseholds(random, core);
    };
    const compare = (name) => {
      const travel = city.travel();
      travel.journeys = travel.journeys.filter(({ trip }) => trip >= known);
      assertSame(name, travelReport(core), travel);
      assertSame(`${name} transit`, savedTransit(core), city.transit());
      assertSame(`${name} cars`, core.traffic.snapshotState(), city.traffic());
      const { parking } = core.transportation3R;
      assertSame(`${name} parking`, parking.snapshot(), city.parking());
      assertSame(`${name} streets`, streetsReport(core), city.streets());
      assertSame(`${name} calls`, fieldServices(core), city.fieldServices());
    };
    const addLines = () => {
      for (let line = random.nextInt(4); line > 0; line--) {
        const mode = pick(TRANSIT_MODES);
        const kind = mode === "metro" ? "metro_station" : "surface_stop";
        for (let stop = 0; stop < 6; stop++)
          core.transit.placeStop(
            kind,
            random.nextInt(width),
            random.nextInt(core.terrain.height),
            core.treasury,
          );
        const all = core.transit.listStops();
        const stops = all.filter(({ type }) => type === kind);
        const wanted = [];
        for (let left = 2 + random.nextInt(4); left > 0 && stops.length; left--)
          wanted.push(...stops.splice(random.nextInt(stops.length), 1));
        addLine(random, core, mode, wanted);
      }
    };
    let tick = 100 * random.nextInt(9) + pick([0, 0, 97]);
    core.clock.tick = tick;
    core.treasury.balance = 1e9;
    core.setParkingMeterRate(pick([0, 1, 1, 4]));
    addLines();
    people();
    load();
    compare(`travel ${town} loaded`);
    for (const end = tick + TRAVEL_TICKS; tick < end;) {
      const name = `travel ${town}, tick ${tick + 1}`;
      // The game may reuse a route for up to ten ticks after streets have changed.
      core.pathfinding.cache.clear();
      if (random.nextInt(150) === 0) {
        const places = random.nextInt(4) ? core.roads : core.buildings;
        const { x, y } = pick([...places.list(), { x: 0, y: 0 }]);
        const before = core.mobility.crossingWindows().length;
        // Taking back an edit refreshes the traffic in the game.
        const { ok } = core.bulldozeAt(x, y);
        if (ok) count("cleared");
        city.bulldozeAt(x, y);
        forget();
        count(
          "crossings gone",
          before - core.mobility.crossingWindows().length,
        );
        if (ok) compare(`${name} cleared`);
      } else if (random.nextInt(200) === 0) {
        const path = randomPath(random, core.terrain);
        const { ok } = core.buildRoad(path, "local");
        city.buildRoad(path, "local");
        forget();
        if (ok) compare(`${name} built`);
      } else if (random.nextInt(250) === 0) {
        if (random.nextInt(2)) addLines();
        if (random.nextInt(2)) people();
        load(({ transit: { mobility } }) => {
          mobility.crowdingPenaltyTicks = pick([0, 0, random.nextInt(900) / 7]);
          if (random.nextInt(4) === 0) mobility.fiscalFareCursor += 40;
        });
        compare(`${name} loaded`);
        count("loaded");
      } else if (random.nextInt(60) === 0) {
        const { x, y } = pick([...core.roads.list(), { x: 0, y: 0 }]);
        for (const link of core.roadWorksAt(x, y)) {
          const ticks = link.endTick ? null : 10 + random.nextInt(111);
          assertSame(
            `${name} road works`,
            core.setRoadWorksAt(x, y, link.segmentId, ticks),
            city.setRoadWorks({ x, y }, link, ticks),
          );
        }
      }
      if (random.nextInt(50) === 0)
        assertSame(
          `${name} settled`,
          core.mobility.consumeFiscalDelta(),
          city.settleTransit(),
        );

      tick += 1;
      core.clock.tick = tick;
      const streets = core.transportation3R;
      const { junctions, carriageways } = streets.networkSnapshot();
      core.refreshTransportationGraph();
      const loads = () =>
        core.mergeEdgeLoads(
          core.serviceVehicles.edgeLoads(),
          core.mobility.vehicles.edgeLoads(),
          core.economyDomain.freightVehicles.edgeLoads(),
        );
      core.prepareTransportationRouting();
      city.prepareStreets(tick);
      stepFieldServices(core, tick);
      city.stepFieldServices(tick);

      const climate = {
        utilityRatio: 1,
        serviceRatio: 0.9,
        personAccessibility: core.mobilitySnapshot.personAccessibility,
        taxRate: 0.05,
      };
      const { population } = core.population;
      const economy = core.economyDomain.tick({
        tick,
        ...(tick % 250 ? {} : { buildings: core.buildings.occupied() }),
        population,
        graph: core.transportationGraph,
        graphRevision: core.economyGraphRevision(),
        pathfinding: core.pathfinding,
        roadTravelTime: (edge) => core.roadTravelTime(edge),
        localDemand: Math.max(0.25, Math.min(2, population / 100)),
        width,
        height: core.terrain.height,
        ...climate,
      });
      core.employmentSnapshot = economy.employment;
      city.runEconomy(tick, climate);

      stepTravel(core);
      city.stepTravel(tick);
      const { queues } = core.mobility.passengers.snapshot();
      for (const cohort of queues.flatMap((queue) => queue.cohorts))
        if (cohort.enqueuedTick === tick) {
          count("by transit");
          if (cohort.transferLegs.length) count("transfers");
          if (cohort.id.includes("-alt:")) count("another way for some");
        }
      if (tick % 100 === 0 || random.nextInt(9) === 0) compare(name);

      core.traffic.step(
        core.transportationGraph,
        core.intersections,
        tick,
        loads(),
        core.mobility.crossingNodes(tick),
      );
      core.trafficSnapshot = core.trafficAnalytics.evaluate(
        core.traffic.edgeMetrics,
        core.traffic.recentOutcomes,
        core.traffic.activeVehicles.length,
      );
      city.stepTraffic(tick, {
        loads: carriageways.map(() => 0),
        crossings: junctions.map(() => 0),
      });
      if (random.nextInt(9) === 0) {
        compare(`${name} driven`);
        assertSame(
          `${name} congestion`,
          congestion(core, carriageways),
          city.congestion(),
        );
      }
      if (core.mobility.crossingNodes(tick).size) count("crossing");
    }
    for (const { mode } of core.mobility.snapshotState().decisions) count(mode);
    for (const { mode } of core.mobility.streetJourneys())
      count(`journeys by ${mode}`);
    engine.freeCity(city);
  }
  for (const what of [
    "car",
    "transit",
    "by transit",
    "walk",
    "cycle",
    "unmet",
    "journeys by walk",
    "journeys by cycle",
    "crossing",
    "transfers",
    "another way for some",
    "crossings gone",
    "cleared",
    "journeys forgotten",
    "loaded",
  ])
    assert.ok(happened.get(what) > 3, `${what} is covered`);
  return `${TRAVEL_TOWNS * TRAVEL_TICKS} ticks of travel`;
}

/** Damages a town where people travel and cross streets. */
function compareBrokenTravel() {
  const random = new SeededRandom(97);
  const core = townWithServices(random, 1, false);
  const { nodes } = core.transportationGraph;
  const meeting = (isWanted) =>
    nodes.find(({ id }) =>
      isWanted(core.transportationGraph.outgoingEdges(id).length),
    ).id;
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const { tick } = core.clock;
  const node = meeting((streets) => streets >= 3);
  save.crossings = [
    { node, start: tick, end: tick + 9 },
    { node, start: tick + 5, end: tick + 23 },
  ];
  save.transit.mobility.decisions = [
    {
      mode: "walk",
      travelerWeight: 2,
      purpose: "commute",
      chosenCost: 20,
      expectedWaitTicks: 0,
    },
  ];
  const trips = (damage) => (save) => damage(save.tripGeneration);
  const mobility = (damage) => (save) => damage(save.transit.mobility);
  const decision = (damage) => mobility((it) => damage(it.decisions[0]));
  const crossings = (value) => (save) => (save.crossings = value);
  const crossing = (damage) => (save) => damage(save.crossings[0]);
  const breaks = {
    "nothing wrong": () => {},
    "no trips": (save) => delete save.tripGeneration,
    "no number for the next trip": trips((it) => delete it.nextTripId),
    "a trip without a number": trips((it) => (it.nextTripId = 0)),
    "half a trip": trips((it) => (it.nextTripId = 1.5)),
    "too many trips": trips((it) => (it.nextTripId = 2 ** 53)),
    "no decisions": mobility((it) => delete it.decisions),
    "null for decisions": mobility((it) => (it.decisions = null)),
    "an object for decisions": mobility((it) => (it.decisions = {})),
    "null for a decision": mobility((it) => (it.decisions = [null])),
    "an unknown purpose": decision((it) => (it.purpose = "work")),
    "a decision for nobody": decision((it) => delete it.travelerWeight),
    "no crowding": mobility((it) => delete it.crowdingPenaltyTicks),
    "crowds that save time": mobility((it) => (it.crowdingPenaltyTicks = -1)),
    "endless crowds": mobility((it) => (it.crowdingPenaltyTicks = null)),
    "costs below zero": mobility((it) => (it.fiscalOperatingCursor = -1)),
    "no costs": mobility((it) => (it.fiscalOperatingCursor = null)),
    "fares below zero": mobility((it) => (it.fiscalFareCursor = -1)),
    "no fares": mobility((it) => delete it.fiscalFareCursor),
    "no crossings": (save) => delete save.crossings,
    "null for crossings": crossings(null),
    "an object for crossings": crossings({}),
    "null for a crossing": crossings([null]),
    "a crossing nowhere": crossing((it) => delete it.node),
    "a crossing with a number": crossing((it) => (it.node = 4)),
    "a crossing off the map": crossing((it) => (it.node = "n:900,1")),
    "a crossing without a street": crossing((it) => (it.node = "n:0,0")),
    "a crossing along a street": crossing(
      (it) => (it.node = meeting((streets) => streets === 2)),
    ),
    "a crossing without a start": crossing((it) => delete it.start),
    "a crossing without an end": crossing((it) => (it.end = null)),
    "a crossing before the start": crossing((it) => {
      it.start = tick - 9;
      it.end = tick;
    }),
    "a crossing at half a tick": crossing((it) => {
      it.start += 0.5;
      it.end += 0.5;
    }),
    "a short crossing": crossing((it) => (it.end -= 1)),
    "a crossing back in time": crossing((it) => (it.start = it.end + 9)),
    "a crossing too late": crossing((it) => {
      it.start = 2 ** 53 - 9;
      it.end = 2 ** 53;
    }),
    "a crossing twice": ({ crossings }) => crossings.push({ ...crossings[0] }),
  };
  // The game takes these, but never makes them.
  const oddities = {
    "a fraction as the random state": trips((it) => (it.rngState = 4.5)),
    "no random state": trips((it) => delete it.rngState),
    "an unknown way to travel": decision((it) => (it.mode = "boat")),
  };
  return compareBroken(save, breaks, oddities);
}

const PARKING_TOWNS = 60;
const PARKING_TICKS = 700;
const CURB_RULES = [...CURB_REGULATIONS, null];

/** Towns where cars look for a place, stay and leave while kerbs change. */
function compareParking() {
  const random = new SeededRandom(5_150);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what) => happened.set(what, (happened.get(what) ?? 0) + 1);
  for (let town = 0; town < PARKING_TOWNS; town++) {
    let core = townWithServices(random, town, false);
    const { width, height } = core.terrain;
    const inUse = () => core.buildings.occupied();
    let text = JSON.stringify(serializeCore(core));
    core = hydrateCore(JSON.parse(text));
    let city = engine.loadCity(text);
    let tick = random.nextInt(500);
    let trips = 0;
    // In some towns there are far more cars than places.
    const crowd = pick([2, 5, 20]);
    const favorites = [pick(inUse()), pick(inUse()), pick(inUse())];
    const compare = (name) => {
      const { parking } = core.transportation3R;
      assertSame(`${name} parking`, parking.snapshot(), city.parking());
      for (const { id } of core.buildings.list()) {
        const state = core.parkingState(id);
        const supply = state && {
          available: state.available,
          pricePerTrip: state.pricePerTrip,
          searchPenaltyTicks: state.searchPenaltyTicks,
        };
        const cell = buildingCell(id, width);
        assertSame(`${name} at ${id}`, supply, city.parkingSupply(cell));
        if (supply?.available === 0) count("nothing free");
      }
    };
    for (let step = 0; step < PARKING_TICKS; step++) {
      const name = `parking ${town}, step ${step}`;
      const { parking } = core.transportation3R;
      if (random.nextInt(25) === 0) {
        const { x, y } = random.nextInt(9)
          ? pick(core.roads.list())
          : { x: random.nextInt(width), y: random.nextInt(height) };
        const rule = pick(CURB_RULES);
        const changed = core.setCurbRegulationAt(x, y, rule);
        assert.deepEqual(city.setCurbRule(x, y, rule), changed);
        count(changed.reason ?? `rule ${rule}`);
      }
      if (random.nextInt(90) === 0) {
        const rate = pick([0, 0.3, 1, 1.7, 4, -1, 4.1, Number.NaN]);
        const isSet = isAccepted(() => core.setParkingMeterRate(rate));
        assert.equal(city.setMeterRate(rate), isSet);
        count(isSet ? "new rate" : "bad rate");
      }
      if (random.nextInt(60) === 0) {
        const rules = parking.curbRegulationOverrides().length;
        const { failedTrips } = core.traffic;
        const { x, y } = pick([
          ...core.roads.list(),
          ...(random.nextInt(3) ? [] : inUse()),
        ]);
        const path = randomPath(random, { width, height });
        const kind = pick(["local", "arterial"]);
        if (random.nextInt(3)) {
          core.bulldozeAt(x, y);
          city.bulldozeAt(x, y);
        } else {
          core.buildRoad(path, kind);
          city.buildRoad(path, kind);
        }
        if (parking.curbRegulationOverrides().length < rules)
          count("rule gone with its street");
        if (core.traffic.failedTrips > failedTrips) count("lost on the way");
      }

      tick += random.nextInt(60) ? 1 : 1 + random.nextInt(70);
      core.clock.tick = tick;
      core.advanceParking();
      city.advanceParking(tick);
      const held = parking.snapshot();
      for (const it of held.facilities)
        if (!it.legal) count("gone but not empty");
      const streets = core.transportation3R;
      const { junctions, carriageways } = streets.networkSnapshot();
      for (let car = random.nextInt(crowd); car > 0 && junctions[0]; car--) {
        const building = pick(random.nextInt(4) ? favorites : inUse());
        const { id: destinationBuildingId } = building ?? favorites[0];
        const trip = {
          id: `trip:${++trips}`,
          purpose: pick(["commute", "shopping", "shopping"]),
          travelerWeight: 1,
          originBuildingId: "building:lot:0,0",
          destinationBuildingId,
        };
        const cell = buildingCell(destinationBuildingId, width);
        const kept = core.reserveCarTrip({ ...trip, sourceTripId: trip.id });
        assert.equal(city.reserveParking(cell, trip.id), kept);
        count(kept ? "place found" : "no place found");
        if (random.nextInt(9) === 0) count("never left");
        else if (kept) {
          const [start, end] = [pick(junctions), pick(junctions)];
          const route = streets.findLegacyRoute(
            core.transportationGraph,
            `n:${start.x},${start.y}`,
            `n:${end.x},${end.y}`,
            {
              permissions: VEHICLE_PERMISSION.privateCar,
              destinationAccessible: true,
            },
          );
          if (!route) continue;
          const position = new Map(
            carriageways.map(({ id }, index) => [id, index]),
          );
          const ticks = route.edgeIds.map(
            (id) => core.transportationGraph.getEdge(id).freeFlowTicks,
          );
          core.traffic.submitTrip(
            trip,
            route,
            tick,
            ticks.reduce((sum, it) => sum + it, 0),
          );
          city.submitTrip({
            ...trip,
            route: route.edgeIds.map((id) =>
              position.get(streets.carriagewayIdForLegacyEdge(id)),
            ),
          });
        }
      }
      core.traffic.step(
        core.transportationGraph,
        core.intersections,
        tick,
        {},
        new Set(),
      );
      city.stepTraffic(tick, {
        loads: carriageways.map(() => 0),
        crossings: junctions.map(() => 0),
      });
      if (random.nextInt(4) === 0) compare(name);

      if (random.nextInt(120) === 0) {
        const isOld = random.nextInt(4) === 0;
        const serialize = isOld ? serializeCoreV24 : serializeCore;
        const save = structuredClone(serialize(core));
        const { facilities, reservations } = save.transportation3R.parking;
        for (const it of facilities) {
          if (random.nextInt(6) === 0) it.baseSearchTicks = random.nextInt(9);
          if (random.nextInt(6) === 0) it.pricePerTrip /= 3;
          if (random.nextInt(9) === 0) it.occupied = it.capacity;
          if (random.nextInt(9) === 0) it.legal = !it.legal;
        }
        for (const it of reservations)
          if (random.nextInt(9) === 0) it.releaseTick = tick + 9;
        if (random.nextInt(2)) reservations.reverse();
        if (isOld)
          save.transportation3R.parking.curbRegulationOverrides = [
            { segmentId: "0,0", regulation: "permit" },
          ];
        text = JSON.stringify(save);
        engine.freeCity(city);
        core = hydrateCore(JSON.parse(text));
        city = engine.loadCity(text);
        count(isOld ? "loaded an old save" : "loaded");
        compare(`${name} loaded`);
      }
    }
    engine.freeCity(city);
  }
  for (const what of [
    ...CURB_RULES.map((rule) => `rule ${rule}`),
    ...CURB_REFUSALS.slice(0, 2),
    "new rate",
    "bad rate",
    "rule gone with its street",
    "lost on the way",
    "gone but not empty",
    "place found",
    "no place found",
    "never left",
    "nothing free",
    "loaded",
    "loaded an old save",
  ])
    assert.ok(happened.get(what) > 10, `${what} is covered`);
  return `${PARKING_TOWNS * PARKING_TICKS} ticks of parking`;
}

/** Saves with impossible places to park. */
function compareBrokenParking() {
  const random = new SeededRandom(92);
  const core = hydrateCore(serializeCore(townWithServices(random, 1, false)));
  const roads = core.roads.list();
  for (const { x, y } of roads.slice(0, 2)) {
    core.setCurbRegulationAt(x, y, "permit");
    assert.equal(core.curbRegulationOverrideAt(x, y), "permit");
  }
  core.setParkingMeterRate(2);
  const [{ id }] = core.buildings.occupied();
  for (const trip of [1, 2]) {
    const car = { sourceTripId: `trip:${trip}`, destinationBuildingId: id };
    assert.ok(core.reserveCarTrip(car));
  }
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const parking = (damage) => (save) => damage(save.transportation3R.parking);
  const facility = (damage) =>
    parking(({ facilities }) => damage(facilities[0]));
  const reservation = (damage) =>
    parking(({ reservations }) => damage(reservations[0]));
  const rule = (damage) =>
    parking(({ curbRegulationOverrides: [it] }) => damage(it));
  const rules = (value) =>
    parking((it) => (it.curbRegulationOverrides = value));
  const twice = (items) => items.push(structuredClone(items[0]));
  const street = `${roads[0].x},${roads[0].y}`;
  const breaks = {
    "nothing wrong": () => {},
    "no parking": (save) => delete save.transportation3R.parking,
    "no facilities": parking((it) => delete it.facilities),
    "no reservations": parking((it) => delete it.reservations),
    "a facility twice": parking(({ facilities }) => twice(facilities)),
    "a facility without a name": facility((it) => (it.id = "")),
    "a facility for nobody": facility((it) => (it.destinationId = "")),
    "half a place": facility((it) => (it.capacity = 1.5)),
    "fewer places than none": facility((it) => (it.capacity = -1)),
    "too many places": facility((it) => (it.capacity = 2 ** 53)),
    "more cars than places": facility((it) => (it.occupied = it.capacity + 1)),
    "fewer cars than none": facility((it) => (it.occupied = -1)),
    "money for parking": facility((it) => (it.pricePerTrip = -1)),
    "no price": facility((it) => (it.pricePerTrip = null)),
    "a search that saves time": facility((it) => (it.baseSearchTicks = -1)),
    "a search without end": facility((it) => (it.baseSearchTicks = null)),
    "an unknown rule": facility((it) => (it.curbRegulation = "free")),
    "a car twice": parking(({ reservations }) => twice(reservations)),
    "a car without a name": reservation((it) => (it.vehicleId = "")),
    "a car nowhere": reservation((it) => (it.facilityId = "inv:lot:none")),
    "a car at no building": reservation(
      (it) => (it.facilityId = "inv:lot:building:lot:0,0"),
    ),
    "a stay until before the start": reservation((it) => (it.releaseTick = -1)),
    "a stay for half a tick": reservation((it) => (it.releaseTick = 0.5)),
    "a stay without end": reservation((it) => (it.releaseTick = null)),
    "a stay for too long": reservation((it) => (it.releaseTick = 2 ** 53)),
    "cars that take no place": parking(({ facilities }) => {
      for (const it of facilities) it.occupied = Math.min(1, it.occupied);
    }),
    "a low rate": parking((it) => (it.meterRateMultiplier = -0.1)),
    "a high rate": parking((it) => (it.meterRateMultiplier = 4.1)),
    "no rate": parking((it) => (it.meterRateMultiplier = null)),
    "null for rules": rules(null),
    "an object for rules": rules({}),
    "null for a rule": rules([null]),
    "a list for a rule": rules([[]]),
    "a rule nowhere": rule((it) => (it.segmentId = "")),
    "a rule off the map": rule((it) => (it.segmentId = "900,1")),
    "a rule without a street": rule((it) => (it.segmentId = "0,0")),
    "a rule for a junction": rule((it) => (it.segmentId = `n:${street}`)),
    "a rule along an arterial": (save) => {
      const [x, y] = street.split(",").map(Number);
      save.roads.cells.find((it) => it.x === x && it.y === y).type = "arterial";
    },
    "a rule twice": parking(({ curbRegulationOverrides }) =>
      twice(curbRegulationOverrides),
    ),
    "a rule nobody knows": rule((it) => (it.regulation = "free")),
    "no rule": rule((it) => (it.regulation = null)),
  };
  // The game takes these, but never makes them.
  const oddities = {
    "a facility with another name": facility((it) => (it.id = "garage")),
    "a facility for another building": facility(
      (it) => (it.destinationId = "building:lot:0,0"),
    ),
    "a rule with a zero before": rule((it) => (it.segmentId = `0${street}`)),
  };
  return compareBroken(save, breaks, oddities);
}

/** Loads a save with each kind of damage on both sides, and counts them. */
function compareBroken(save, breaks, oddities) {
  for (const [names, isOdd] of [
    [breaks, false],
    [oddities, true],
  ])
    for (const [name, damage] of Object.entries(names)) {
      const broken = structuredClone(save);
      damage(broken);
      const text = JSON.stringify(broken);
      const inGame = isAccepted(() => hydrateCore(JSON.parse(text)));
      const inRust = isAccepted(() => engine.freeCity(engine.loadCity(text)));
      const isFine = name === "nothing wrong";
      assert.deepEqual([name, inGame, inRust], [name, isFine || isOdd, isFine]);
    }
  return Object.keys(breaks).length - 1;
}

const COVERAGE_TOWNS = 80;
const COVERAGE_STEPS = 15;

/**
 * A town with all kinds of buildings and services along several streets, and with rows
 * of open land at its edge if there is `room`.
 */
function townWithServices(
  random,
  town,
  hasServices = true,
  preset = "plain",
  room = 0,
) {
  const pick = (items) => items[random.nextInt(items.length)];
  const [width, height] = [8 + random.nextInt(9), 8 + random.nextInt(7)];
  const core = new SimulationCore({
    worldConfig: { width, height: height + room, preset },
    seed: 9_300 + town,
    startingFunds: 1e8,
  });
  const span = 2 + random.nextInt(2);
  const zones = { residential: [], commercial: [], industrial: [] };
  for (let y = 1; y < height; y += span) {
    const street = [];
    for (let x = 0; x < width; x++) {
      if (random.nextInt(16)) street.push({ x, y });
      const zone = random.nextInt(2)
        ? "residential"
        : pick(["residential", "commercial", "industrial"]);
      if (random.nextInt(5)) zones[zone].push({ x, y: y + 1 });
    }
    core.buildRoad(street, pick(["local", "local", "collector", "arterial"]));
  }
  // Streets between the rows, so that there is more than one way.
  for (let way = 1 + random.nextInt(4); way > 0; way--) {
    const x = random.nextInt(width);
    const cells = Array.from({ length: height }, (_, y) => ({ x, y }));
    core.buildRoad(cells, "local");
  }
  const kinds = Object.keys(SERVICE_DEFINITIONS);
  // Some towns have everything.
  const wanted = town % 4 ? [] : [...kinds, ...kinds, ...kinds];
  for (let service = random.nextInt(16); service > 0; service--)
    wanted.push(random.nextInt(3) ? pick(kinds) : "elementary_school");
  for (const kind of hasServices ? wanted : [])
    core.placeServiceFacility(
      kind,
      random.nextInt(width),
      2 + span * random.nextInt(Math.floor(height / span)),
    );
  for (const [zone, cells] of Object.entries(zones))
    core.paintZone(cells, zone);
  for (const lot of core.lots.list())
    if (random.nextInt(8))
      placeBuilding(random, core, 0, lot, pick(BUILDING_VARIANTS[lot.zone]));
  return core;
}

/** The cell of a building, whose name is like `building:lot:3,4`. */
function buildingCell(id, width) {
  const [x, y] = id.split(":")[2].split(",").map(Number);
  return x + y * width;
}

/** Measures services in the game, in the order of its own service pass. */
function reviewServices(core, input, edgeCost) {
  const { services, transportationGraph: graph, pathfinding } = core;
  const occupied = core.buildings.occupied();
  const demand = core.serviceDemand.evaluate(occupied, {
    ...input,
    priorAccessByBuilding: core.serviceAccessByBuilding,
  });
  const { serviceAccessibility } = core;
  const ends = occupied.flatMap(({ x, y }) =>
    serviceAccessibility.accessNodes(graph, x, y),
  );
  const routeLookup = pathfinding.createWeightedRouteBatch(
    graph,
    ends,
    edgeCost,
  );
  const { utilizationByFacility, wasteByBuilding } = input;
  const accessByBuilding = {};
  for (const building of occupied) {
    const needs = demand.perBuilding[building.id];
    const wanted = {
      ...needs,
      education: needs.educationStudents,
      garbage: Math.max(1, wasteByBuilding[building.id]),
    };
    accessByBuilding[building.id] = Object.fromEntries(
      DEPARTMENTS.map((department) => [
        department,
        serviceAccessibility.evaluateBuilding(
          department,
          building,
          wanted[department],
          services,
          graph,
          pathfinding,
          edgeCost,
          { utilizationByFacility, routeLookup },
        ).serviceAccess,
      ]),
    );
  }
  core.serviceAccessByBuilding = accessByBuilding;
  const schooling = core.education.evaluate(
    occupied,
    demand.eligibleStudents,
    services,
    graph,
    pathfinding,
    edgeCost,
    core.schoolQualityModel(),
    true,
    input.elementaryPupilsByHome,
  );
  const quality = core.neighborhoodQuality.evaluate(occupied, {
    accessByBuilding,
    incidentOutcome: input.incidentOutcome,
    wasteByBuilding,
  });
  const byName = Object.keys(demand.perBuilding);
  const { width } = core.terrain;
  const { perBuilding, ...averages } = quality;
  return {
    cells: byName.map((id) => buildingCell(id, width)),
    needs: byName.map((id) => demand.perBuilding[id]),
    access: byName.map((id) => accessByBuilding[id]),
    schooling,
    neighborhoods: {
      ...averages,
      buildings: byName.map((id) => {
        const { buildingId, ...rest } = perBuilding[id];
        return rest;
      }),
    },
  };
}

/** How well services reach buildings, with random needs and traffic. */
function compareCoverage() {
  const random = new SeededRandom(3_307);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < COVERAGE_TOWNS; town++) {
    let core = hydrateCore(serializeCore(townWithServices(random, town)));
    let city = engine.loadCity(JSON.stringify(serializeCore(core)));
    const { width } = core.terrain;
    let tick = random.nextInt(40_000);
    for (let step = 0; step < COVERAGE_STEPS; step++) {
      const name = `coverage ${town}, step ${step}`;
      if (random.nextInt(8) === 0) {
        const save = structuredClone(serializeCore(core));
        const { accessByBuilding } = save.serviceCached;
        for (const access of Object.values(accessByBuilding))
          if (random.nextInt(4) === 0) delete access[pick(DEPARTMENTS)];
        engine.freeCity(city);
        city = engine.loadCity(JSON.stringify(save));
        core = hydrateCore(save);
      }
      const { x, y } = pick([...core.buildings.occupied(), { x: 0, y: 0 }]);
      if (random.nextInt(6) === 0) {
        core.bulldozeAt(x, y);
        city.bulldozeAt(x, y);
      }
      tick += 25 * random.nextInt(30);
      core.clock.tick = tick;
      const labor = { unemployedResidents: 40, residents: 900 };
      core.civicInstitutions.advance(tick, labor);
      core.civicInstitutions.advanceIntake(tick);
      city.runServices(tick, labor);
      const department = pick(DEPARTMENTS);
      const percent = 50 + random.nextInt(100);
      core.setServiceFunding(department, percent);
      city.setFunding(department, percent);

      const people = {
        residents: random.nextInt(4) * random.nextInt(2_000),
        workforce: random.nextInt(3) * random.nextInt(1_000),
        unemployed: random.nextInt(900),
      };
      const occupied = core.buildings.occupied();
      const situations = {};
      const byBuilding = (value) =>
        Object.fromEntries(
          occupied.map(({ id, x, y }) => [
            id,
            value(situations[x + y * width]),
          ]),
        );
      const hasPupils = random.nextInt(5);
      const isCalm = random.nextInt(3) === 0;
      const some = () =>
        isCalm || random.nextInt(4) ? 0 : random.nextInt(300) / 100;
      for (const { x, y, zone } of occupied)
        situations[x + y * width] = {
          elementaryPupils:
            hasPupils && zone === "residential"
              ? random.nextInt(isCalm ? 3 : pick([40, 400]))
              : 0,
          water: random.nextInt(5) / 4,
          waste: isCalm ? 0 : random.nextInt(3) * random.nextInt(170) * 0.1,
          unresolved: { fire: some(), police: some(), healthcare: some() },
        };
      const facilities = core.services.listFacilities();
      const calls = new Map(
        facilities.map(({ x, y }) => [
          x + y * width,
          isCalm ? 0 : pick([0, 1, 2, 3, 4, 100_000]),
        ]),
      );
      const outcomes = {
        fire: isCalm ? 1 : random.nextInt(5) / 4,
        police: isCalm ? 1 : random.nextInt(7) / 6,
        healthcare: isCalm ? 1 : random.nextInt(9) / 8,
      };
      const { carriageways } = core.transportation3R.networkSnapshot();
      // Two ways are often equally long, up to the last digits.
      const scale = isCalm ? 1 : pick([1, 2.3, 7.1, 30]);
      const streetCosts = carriageways.map(() =>
        random.nextInt(25) ? (1 + random.nextInt(3)) * scale : -1,
      );
      const costOf = new Map(
        carriageways.map(({ id }, way) => [
          core.transportation3R.legacyEdgeIdForCarriageway(id),
          streetCosts[way],
        ]),
      );
      const expected = reviewServices(
        core,
        {
          population: people.residents,
          workforce: people.workforce,
          unemployed: people.unemployed,
          elementaryPupilsByHome: new Map(
            Object.entries(byBuilding((at) => at.elementaryPupils)),
          ),
          utilityByBuilding: byBuilding(({ water }) => ({ power: 1, water })),
          wasteByBuilding: byBuilding(({ waste }) => waste),
          unresolvedByBuilding: byBuilding(({ unresolved }) => unresolved),
          utilizationByFacility: Object.fromEntries(
            facilities.map(({ id, x, y }) => [id, calls.get(x + y * width)]),
          ),
          incidentOutcome: outcomes,
        },
        ({ id }) => costOf.get(id),
      );
      const risks = [
        ...assessFireRisks(occupied, {
          tick,
          population: people.residents,
          unresolvedByBuilding: byBuilding(({ unresolved }) => unresolved),
          accessByBuilding: core.serviceAccessByBuilding,
        }),
      ].map(([id, { buildingId, ...risk }]) => {
        return [buildingCell(id, width), risk];
      });
      city.setStreetCosts(streetCosts);
      const actual = city.reviewServices({
        people,
        situations,
        openCalls: city
          .services()
          .facilities.map(({ x, y }) => calls.get(x + y * width)),
        outcomes,
      });
      assertSame(name, expected, actual);
      const severity = core.terrain
        .snapshot()
        .map((_, cell) => situations[cell]?.unresolved.fire ?? 0);
      const inOrder = (a, b) => a[0] - b[0];
      assertSame(
        `${name} fire risks`,
        risks.sort(inOrder),
        city.fireRisks(people.residents, tick, severity).sort(inOrder),
      );
      for (const [, { band }] of risks) count(`${band} risk`);
      for (const { primaryIssue } of expected.neighborhoods.buildings)
        count(`issue: ${primaryIssue}`);
      for (const access of expected.access)
        for (const share of Object.values(access))
          count(share === 0 ? "out of reach" : "in reach");
      const { schooling } = expected;
      if (schooling.overcrowdedStudents > 0) count("too few seats");
      if (schooling.enrolledStudents > 0) count("schooling");
      if (schooling.reachableStudents < schooling.eligibleStudents)
        count("no way to school");
    }
    engine.freeCity(city);
  }
  for (const what of [
    "low risk",
    "moderate risk",
    "high risk",
    ...[...DEPARTMENTS, "none"].map((issue) => `issue: ${issue}`),
    "out of reach",
    "in reach",
    "too few seats",
    "schooling",
    "no way to school",
  ])
    assert.ok(happened.get(what) > 20, `${what} is covered`);
  return `${COVERAGE_TOWNS * COVERAGE_STEPS} reviews of services`;
}

const CALL_TOWNS = 40;
const CALL_STEPS = 300;

/** As a save's `services`, without the facilities. */
function fieldServices(core) {
  const { serviceDispatch, incidents, wasteCollection } = core;
  return {
    jobs: serviceDispatch.listJobs(),
    nextJobId: serviceDispatch.getNextJobId(),
    vehicles: core.serviceVehicles.listVehicles(),
    incidents: incidents.listIncidents(),
    incidentOutcomes: incidents.snapshotOutcomes(),
    incidentRngState: incidents.getRandomState(),
    nextIncidentId: incidents.getNextIncidentId(),
    waste: wasteCollection.snapshot(),
  };
}

/** Lets a crash happen that needs help. Its street may be gone later. */
function reportCrash(random, core) {
  const pick = (items) => items[random.nextInt(items.length)];
  const { incidents } = core.transportation3R;
  const { segments, carriageways } = core.transportation3R.networkSnapshot();
  const occupied = core.buildings.occupied();
  if (!segments.length || !occupied.length) return;
  const { tick } = core.clock;
  const { id: segmentId } = pick(segments);
  const { laneIds } = pick(
    carriageways.filter((way) => way.segmentId === segmentId),
  );
  const { currentTick, incidents: known } = incidents.snapshot();
  const crash = {
    id: `crash:${tick}:${segmentId}:minor`,
    kind: "crash",
    segmentId,
    laneIds: [...laneIds],
    startTick: tick,
    endTick: tick + 1e6,
    capacityMultiplier: 1,
    traversalPenaltyTicks: 0,
    requiredResponse: pick(["police", "medical"]),
  };
  if (known.some(({ id }) => id === crash.id)) return;
  incidents.restore({ currentTick, incidents: [...known, crash] });
  const ends = segmentId.slice("s:legacy:".length).split(">");
  core.incidents.createIncident(
    crash.requiredResponse,
    pick(occupied),
    pick([0.3, 0.6, 1]),
    tick,
    core.serviceDispatch,
    {
      crashId: crash.id,
      segmentId,
      anchorNodeId: `n:${pick(ends)}`,
      laneIds: crash.laneIds,
    },
  );
}

/** Puts things in the way on many streets, now and in the next ticks. */
function blockStreets(random, core, ticks) {
  const pick = (items) => items[random.nextInt(items.length)];
  const { incidents } = core.transportation3R;
  const { segments, carriageways } = core.transportation3R.networkSnapshot();
  const { tick } = core.clock;
  incidents.advance(tick);
  const known = incidents.snapshot().incidents.length;
  for (let block = random.nextInt(segments.length + 1); block > 0; block--) {
    const { id: segmentId } = pick(segments);
    const ways = carriageways.filter((way) => way.segmentId === segmentId);
    const lanes = ways.flatMap(({ laneIds }) => laneIds);
    const startTick = Math.max(0, tick + random.nextInt(ticks) - 20);
    incidents.upsert({
      id: `${pick(["block", "Block", "10"])}:${known + block}`,
      kind: pick(["breakdown", "closure", "hazard"]),
      segmentId,
      laneIds: pick([
        [],
        lanes,
        [...ways[0].laneIds].reverse(),
        lanes.filter(() => random.nextInt(2)),
      ]),
      startTick,
      endTick: startTick + 1 + random.nextInt(ticks),
      capacityMultiplier: pick([0, 0.4, 0.7, 1]),
      traversalPenaltyTicks: random.nextInt(50) / 3,
      requiredResponse: pick(["none", "road-service"]),
    });
  }
}

/** As `city.streets()`. */
function streetsReport(core) {
  const { transportation3R: streets } = core;
  const { junctions, crashes } = streets.transportMarkers();
  return {
    incidents: streets.incidents.snapshot(),
    pavementWear: streets.pavementSnapshot(),
    costs: streetCosts(core).map((ticks) => (ticks < 0 ? null : ticks)),
    junctions: junctions.map(({ x, y, timing }) => ({ x, y, timing })),
    crashes,
    nextRoadWorksEnd: streets.nextRoadWorksExpiry(core.clock.tick),
  };
}

/** How long each carriageway takes in the game, or -1 if it is closed. */
function streetCosts(core) {
  const { transportation3R: streets, transportationGraph: graph } = core;
  return streets.networkSnapshot().carriageways.map(({ id }) => {
    const edge = graph.getEdge(streets.legacyEdgeIdForCarriageway(id));
    const ticks = core.roadTravelTime(edge);
    return ticks === Infinity ? -1 : ticks;
  });
}

/** The part of the game's tick that moves service vehicles. */
function stepFieldServices(core, tick) {
  core.serviceVehicles.syncFleet(core.services);
  for (const id of core.incidents.takeRestoredExpiredFireJobs()) {
    const job = core.serviceDispatch.getJob(id);
    if (job && job.status !== "completed" && job.status !== "failed")
      core.retireExpiredFireJob(job);
  }
  const events = core.serviceVehicles.step(
    core.transportationGraph,
    core.intersections,
    core.pathfinding,
    (edge) => core.roadTravelTime(edge),
    tick,
  );
  core.serviceDispatch.applyVehicleEvents(events, tick);
  core.afterServiceVehicleEvents(events);
  core.wasteCollection.applyTrackedJobs(
    core.serviceDispatch,
    core.services,
    tick,
  );
  core.incidents.advance(
    tick,
    (id) => core.serviceDispatch.getJob(id),
    core.buildings.occupied(),
    core.serviceDispatch,
    (job) => core.retireExpiredFireJob(job),
  );
  return events;
}

/** What the game measured in its last service pass, as `reviewServices`. */
function lastReview(core) {
  const { perBuilding: needs } = core.serviceDemandSnapshot;
  const { perBuilding, ...averages } = core.neighborhoodSnapshot;
  const byName = Object.keys(needs);
  return {
    cells: byName.map((id) => buildingCell(id, core.terrain.width)),
    needs: byName.map((id) => needs[id]),
    access: byName.map((id) => core.serviceAccessByBuilding[id]),
    schooling: core.educationSnapshot,
    neighborhoods: {
      ...averages,
      buildings: byName.map((id) => {
        const { buildingId, ...rest } = perBuilding[id];
        return rest;
      }),
    },
  };
}

/** What the player can ask about services. Returns the game's answers. */
function compareServiceReports(name, core, city) {
  const reports = core.serviceDistrictReports();
  assertSame(
    `${name} district`,
    reports.map(({ departments, ...report }) => ({
      ...report,
      departments: DEPARTMENTS.map((department) => departments[department]),
    })),
    city.districtReports(),
  );
  const renewals = (district) => {
    const { total, items } = core.serviceProcurementQueue(district);
    return {
      total,
      items: items.map(({ operationalBenefit, quote }) => {
        const { affordable, ...rest } = quote;
        return { quote: rest, operationalBenefit };
      }),
    };
  };
  for (const district of [undefined, reports[0]?.districtId])
    assertSame(`${name} renewals`, renewals(district), city.renewals(district));
  return { reports, renewals: renewals() };
}

/** Lets both look after everyone, with random needs, and send vehicles out. */
function compareServiceRound(random, name, core, city) {
  const { tick } = core.clock;
  const people = {
    residents: random.nextInt(4) * random.nextInt(2_000),
    workforce: random.nextInt(3) * random.nextInt(1_000),
    unemployed: 0,
  };
  people.unemployed = random.nextInt(people.workforce + 1);
  const pupils = {};
  const water = {};
  const pupilsByHome = new Map();
  const utilities = {};
  for (const { id, x, y, zone } of core.buildings.occupied()) {
    const cell = x + y * core.terrain.width;
    water[cell] = random.nextInt(5) / 4;
    utilities[id] = { power: 1, water: water[cell] };
    if (zone !== "residential") continue;
    pupils[cell] = random.nextInt(40);
    pupilsByHome.set(id, pupils[cell]);
  }
  const { employmentSnapshot } = core;
  const { population } = core.population;
  core.population.population = people.residents;
  core.employmentSnapshot = {
    ...employmentSnapshot,
    workforce: people.workforce,
    employed: people.workforce - people.unemployed,
  };
  core.elementaryPupilsByHome = () => pupilsByHome;
  core.serviceDemandUtilities = () => utilities;
  core.evaluateServiceLoop();
  core.population.population = population;
  core.employmentSnapshot = employmentSnapshot;
  const { review, ...waste } = city.runServiceRound(tick, {
    people,
    elementaryPupils: pupils,
    water,
  });
  assertSame(`${name} review`, lastReview(core), review);
  assertSame(
    `${name} waste`,
    {
      generatedWaste: core.lastServiceGeneratedWaste,
      wasteBacklog: core.wasteCollection.totalBacklog(),
      processedWaste: core.wasteCollection.processedTotal,
    },
    waste,
  );
  const { waste: balance, serviceQuality } = city.finances(1);
  const { waste: known, serviceQuality: quality } = financeReport(core);
  assertSame(`${name} balance`, known, balance);
  assertSame(`${name} quality`, quality, serviceQuality);
}

/** Towns where fires, crimes, patients, crashes and waste need vehicles. */
function compareCalls() {
  const random = new SeededRandom(2_911);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < CALL_TOWNS; town++) {
    let core;
    let city;
    // How long streets take in the game, by the names of their edges.
    let costs = new Map();
    const load = (change = () => {}) => {
      blockStreets(random, core, 90);
      for (let crash = random.nextInt(4); crash > 0; crash--)
        reportCrash(random, core);
      const homes = core.buildings.occupied();
      for (let fire = random.nextInt(4); fire > 0 && homes.length; fire--)
        core.incidents.createIncident(
          "fire",
          pick(homes),
          pick([0.2, 0.7, 0.9]),
          core.clock.tick,
          core.serviceDispatch,
        );
      const save = structuredClone(serializeCore(core));
      change(save);
      // Waste that belongs to nobody.
      if (random.nextInt(2))
        save.services.waste.processingQueue = random.nextInt(900) / 7;
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
      const { carriageways } = core.transportation3R.networkSnapshot();
      assertSame(
        `calls ${town} streets loaded`,
        congestion(core, carriageways),
        city.congestion(),
      );
      core.roadTravelTime = ({ id, freeFlowTicks }) =>
        costs.get(id) ?? freeFlowTicks;
      setCosts();
    };
    // Traffic would change them in Rust.
    const sendCosts = () => city.setStreetCosts(streetCosts(core));
    const setCosts = () => {
      const streets = core.transportation3R;
      const { carriageways } = streets.networkSnapshot();
      const scale = pick([1, 1, 4, 25]);
      const ticks = carriageways.map(() =>
        random.nextInt(30) ? (1 + random.nextInt(4)) * scale : -1,
      );
      costs = new Map(
        carriageways.map(({ id }, way) => [
          streets.legacyEdgeIdForCarriageway(id),
          ticks[way] < 0 ? Infinity : ticks[way],
        ]),
      );
      sendCosts();
    };
    core = townWithServices(random, town);
    let tick = random.nextInt(2) * random.nextInt(9_000);
    core.clock.tick = tick;
    load();
    const compare = (name) => {
      assertSame(name, fieldServices(core), city.fieldServices());
      assertSame(
        `${name} junctions`,
        core.transportation3R.intersections.snapshot(),
        city.junctions(),
      );
      assertSame(
        `${name} streets blocked`,
        core.transportation3R.incidents.snapshot(),
        city.streets().incidents,
      );
      assertSame(`${name} saved`, savedServices(core), city.services());
    };
    compare(`calls ${town} loaded`);

    for (let step = 0; step < CALL_STEPS; step++) {
      const name = `calls ${town}, step ${step}`;
      // The game may reuse a route for up to ten ticks after streets have changed.
      core.pathfinding.cache.clear();
      if (random.nextInt(40) === 0) {
        const before = fieldServices(core);
        const { x, y } = pick(
          random.nextInt(3)
            ? core.roads.list()
            : [...core.buildings.list(), { x: 0, y: 0 }],
        );
        const cleared = core.bulldozeAt(x, y);
        city.bulldozeAt(x, y);
        if (cleared.ok) count(`${cleared.kind} cleared`);
        const after = fieldServices(core);
        const missing = before.jobs.length - after.jobs.length;
        count("calls forgotten", missing);
        const failed = ({ jobs }) =>
          jobs.filter((job) => job.status === "failed").length;
        if (!missing) count("crashes cut off", failed(after) - failed(before));
        for (const [at, vehicle] of before.vehicles.entries())
          if (
            vehicle.edgeIds.join() !== after.vehicles[at].edgeIds.join() ||
            vehicle.returnEdgeIds.join() !==
              after.vehicles[at].returnEdgeIds.join()
          )
            count("sent another way");
      } else if (random.nextInt(60) === 0) {
        const path = randomPath(random, core.terrain);
        core.buildRoad(path, "local");
        city.buildRoad(path, "local");
      } else if (random.nextInt(40) === 0) {
        const department = pick(DEPARTMENTS);
        const percent = pick([50, 100, 150]);
        core.setServiceFunding(department, percent);
        city.setFunding(department, percent);
      } else if (random.nextInt(60) === 0) {
        const kind = pick(Object.keys(SERVICE_DEFINITIONS));
        const at = [
          random.nextInt(core.terrain.width),
          random.nextInt(core.terrain.height),
        ];
        core.placeServiceFacility(kind, ...at);
        city.placeService(kind, ...at);
      } else if (random.nextInt(60) === 0) {
        const ratio = pick([0.3, 1]);
        core.services.setFiscalPaymentRatio(ratio);
        core.serviceVehicles.syncFleet(core.services);
        city.setPaymentRatio(ratio);
      } else if (random.nextInt(60) === 0) {
        load((save) => {
          for (const fire of save.services.incidents) {
            if (fire.kind !== "fire" || random.nextInt(2)) continue;
            fire.damage = pick([0.99, 1.2]);
            // Older versions left the calls for such fires open.
            if (fire.damage > 1) {
              fire.status = "resolved";
              count("fires lost in a save");
            }
          }
        });
      } else if (random.nextInt(20) === 0) setCosts();
      compare(`${name} edited`);

      tick += random.nextInt(25) ? 1 : 100 - (tick % 100);
      core.clock.tick = tick;
      const labor = { unemployedResidents: 40, residents: 900 };
      core.civicInstitutions.advance(tick, labor);
      core.civicInstitutions.advanceIntake(tick);
      city.runServices(tick, labor);

      const { junctions, carriageways } =
        core.transportation3R.networkSnapshot();
      core.transportation3R.incidents.advance(tick);
      const events = stepFieldServices(core, tick);
      city.stepFieldServices(tick);
      for (const { type, jobId } of events) {
        count(type);
        const { roadwayTarget } = core.serviceDispatch.getJob(jobId);
        if (type === "arrived" && roadwayTarget) count("crashes reached");
      }
      compare(name);

      // Cars see service vehicles on the same streets.
      core.traffic.step(
        core.transportationGraph,
        core.intersections,
        tick,
        core.serviceVehicles.edgeLoads(),
        new Set(),
      );
      const none = carriageways.map(() => 0);
      const crossings = junctions.map(() => 0);
      city.stepTraffic(tick, { loads: none, crossings });
      sendCosts();
      assertSame(
        `${name} streets`,
        congestion(core, carriageways),
        city.congestion(),
      );

      if (tick % 10 === 0) {
        compareServiceRound(random, name, core, city);
        compare(`${name} round`);
      }
      if (random.nextInt(10) === 0) {
        const { reports } = compareServiceReports(name, core, city);
        for (const { departments, ...report } of reports) {
          count("unassessed", report.unassessedBuildings);
          for (const row of Object.values(departments)) {
            count("local calls", row.localCalls);
            count("calls answered elsewhere", row.servingOtherDistricts);
          }
        }
      }
    }
    const { jobs, incidents, vehicles } = fieldServices(core);
    for (const { type, status } of jobs) count(`${type} ${status}`);
    for (const { kind, spreadTriggered, damage } of incidents) {
      count(kind);
      if (spreadTriggered) count("fires spread");
      if (damage >= 1) count("buildings lost");
    }
    for (const { queuedNodeId } of vehicles) if (queuedNodeId) count("queued");
    engine.freeCity(city);
  }
  for (const what of [
    "crashes reached",
    "crashes cut off",
    "building cleared",
    "calls forgotten",
    "road cleared",
    "sent another way",
    "failed",
    "queued",
    "fires spread",
    "fires lost in a save",
    "buildings lost",
    "unassessed",
    "local calls",
    "calls answered elsewhere",
    "fire_response completed",
    "police_response completed",
    "medical_response completed",
    "garbage_collection completed",
  ])
    assert.ok(happened.get(what) > 10, `${what} is covered`);
  return `${CALL_TOWNS * CALL_STEPS} ticks of calls`;
}

const TRANSIT_TOWNS = 60;
const TRANSIT_STEPS = 500;

/** As the save has it. Lines that never ran have no ledger or schedule there. */
function savedTransit(core) {
  const { passengers, vehicles, operations } = core.mobility;
  const network = core.transit.snapshot();
  const fleet = core.transitFleet.snapshot();
  const ledgers = operations.snapshotState().lines;
  const byLine = (items, usual) =>
    network.lines.map(
      ({ id }) =>
        items.find(({ lineId }) => lineId === id) ?? { lineId: id, ...usual },
    );
  const [none, never] = [
    {
      fleetLimit: 2,
      nextDispatchTick: 0,
      dispatchedRuns: 0,
      missedRuns: 0,
      failedRuns: 0,
      boardings: 0,
      completedPassengerWeight: 0,
      fareRevenue: 0,
      delayTicks: 0,
      vehicleTicks: 0,
      operatingCost: 0,
    },
    {
      pendingSlots: [],
      scheduledRuns: 0,
      missedSlots: 0,
      lateDepartures: 0,
      departureLatenessTicks: 0,
      unitShortTicks: 0,
      arrivals: 0,
      onTimeArrivals: 0,
      arrivalLatenessTicks: 0,
      bunchedArrivals: 0,
      holdTicks: 0,
      leftBehindWeight: 0,
      unitShortfall: 0,
    },
  ];
  return JSON.parse(
    JSON.stringify({
      network,
      passengers: passengers.snapshot(),
      vehicles: vehicles.snapshotState(),
      operations: { lines: byLine(ledgers, none) },
      fleet: { ...fleet, schedules: byLine(fleet.schedules, never) },
    }),
  );
}

/** Lines, stops, depots, vehicles and their passengers, for many ticks. */
function compareTransit() {
  const random = new SeededRandom(6_071);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  const number = (id) => Number(id.slice(id.lastIndexOf(":") + 1));
  for (let town = 0; town < TRANSIT_TOWNS; town++) {
    let core = townWithServices(random, town, town % 3 === 0);
    let city;
    let costs = new Map();
    const setCosts = () => {
      const streets = core.transportation3R;
      const { carriageways } = streets.networkSnapshot();
      const scale = pick([1, 1, 2, 5]);
      const ticks = carriageways.map(() =>
        random.nextInt(30) ? ((1 + random.nextInt(9)) * scale) / 3 : -1,
      );
      costs = new Map(
        carriageways.map(({ id }, way) => [
          streets.legacyEdgeIdForCarriageway(id),
          ticks[way] < 0 ? Infinity : ticks[way],
        ]),
      );
      city.setStreetCosts(ticks);
    };
    const load = (write = serializeCore, change = () => {}) => {
      const save = JSON.parse(JSON.stringify(write(core)));
      change(save);
      const text = JSON.stringify(save);
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
      const { carriageways } = core.transportation3R.networkSnapshot();
      assertSame(
        `transit ${town} streets loaded`,
        congestion(core, carriageways),
        city.congestion(),
      );
      core.roadTravelTime = ({ id, freeFlowTicks }) =>
        costs.get(id) ?? freeFlowTicks;
      setCosts();
    };
    const compare = (name) =>
      assertSame(name, savedTransit(core), city.transit());
    const build = (name, type, x, y) => {
      const isStop = type === "surface_stop" || type === "metro_station";
      const inGame = isStop
        ? core.transit.placeStop(type, x, y, core.treasury)
        : core.placeTransitDepot(type, x, y);
      const inRust = isStop
        ? city.placeStop(type, x, y)
        : city.placeDepot(type, x, y);
      const reason = inGame.ok ? undefined : inGame.reason;
      assert.deepEqual([name, inRust.reason], [name, reason]);
      count(inGame.ok ? type : inGame.reason);
      assertSame(
        `${name} money`,
        serializeCore(core).treasury,
        city.treasury(),
      );
    };
    const spot = () => [
      random.nextInt(core.terrain.width + 1),
      random.nextInt(core.terrain.height),
    ];
    const changeStops = (name, line, stops) => {
      const inGame = core.setTransitLineStops(line, stops);
      const inRust = city.setLineStops(number(line), stops.map(number));
      // The game adds which stop or mode it is about.
      const reason = inGame.reason?.split(/:| for /)[0];
      assert.deepEqual([name, inRust.reason], [name, reason]);
      count(inGame.ok ? "stops of a line changed" : reason);
    };
    const addLine = (name) => {
      const mode = pick(TRANSIT_MODES);
      const title = pick(["", " ", " Harbour\u3000", "\ufeffZoo"]);
      const line = core.transit.createLine(mode, title);
      assert.equal(city.createLine(mode, title), number(line));
      const kind = mode === "metro" ? "metro_station" : "surface_stop";
      const stops = core.transit.listStops().filter((it) => it.type === kind);
      const wanted = [];
      for (let left = 2 + random.nextInt(4); left > 0 && stops.length; left--)
        wanted.push(...stops.splice(random.nextInt(stops.length), 1));
      changeStops(
        name,
        line,
        wanted.map(({ id }) => id),
      );
      setLine(name, line, "enabled", true);
      setLine(name, line, "headway", 1 + random.nextInt(70));
    };
    const setLine = (name, line, setting, value) => {
      const { transit, mobility } = core;
      const set = {
        headway: () => transit.setHeadway(line, value),
        fare: () => transit.setFare(line, value),
        fleetLimit: () => mobility.operations.setFleetLimit(line, value),
        enabled: () => transit.setEnabled(line, value),
      };
      assertSame(
        `${name} ${setting}`,
        set[setting](),
        city.setLine(number(line), setting, value),
      );
    };
    const nodes = () => core.transportationGraph.nodes.map(({ id }) => id);
    let traveler = 0;
    const travel = (name) => {
      const ride = (from) => {
        const lines = core.transit
          .listLines()
          .filter(({ stopIds }) => stopIds.length >= 2);
        const usable = lines.filter(
          ({ stopIds }) => !from || stopIds.includes(from),
        );
        if (!usable.length) return undefined;
        const line = pick(usable);
        const boarding = from
          ? line.stopIds.indexOf(from)
          : random.nextInt(line.stopIds.length);
        const alighting = random.nextInt(line.stopIds.length);
        if (alighting === boarding) return undefined;
        return {
          lineId: line.id,
          directionKey: alighting > boarding ? "forward" : "reverse",
          boardingStopId: line.stopIds[boarding],
          alightingStopId: line.stopIds[alighting],
        };
      };
      const leg = ride();
      if (!leg) return;
      const transferLegs = [];
      let last = leg;
      while (random.nextInt(2) && (last = ride(last.alightingStopId)))
        transferLegs.push(last);
      const id = `transit-passenger:${random.nextInt(3) ? "b" : "a"}${traveler}`;
      traveler++;
      const cohort = {
        id,
        personTripId: `trip:${traveler}`,
        travelerWeight: (1 + random.nextInt(pick([20, 300]))) / pick([1, 3]),
        ...leg,
        destinationRoadNodeId: pick(nodes()),
        enqueuedTick: core.clock.tick,
        transferLegs,
      };
      const { boardingStopId: stop, lineId, directionKey } = leg;
      const { passengers } = core.mobility;
      assert.ok(passengers.enqueue(stop, lineId, directionKey, cohort), name);
      assert.ok(city.queuePassengers(cohort), name);
      if (transferLegs.length) count("transfers");
    };
    core.clock.tick = random.nextInt(2) * random.nextInt(9_000);
    load();
    for (let place = 20 + random.nextInt(60); place > 0; place--)
      build(
        `transit ${town} built`,
        pick([
          "surface_stop",
          "surface_stop",
          "surface_stop",
          "metro_station",
          "bus_depot",
          "rail_yard",
        ]),
        ...spot(),
      );
    for (let line = 1 + random.nextInt(5); line > 0; line--)
      addLine(`transit ${town} line`);
    compare(`transit ${town} started`);

    for (let step = 0; step < TRANSIT_STEPS; step++) {
      const name = `transit ${town}, step ${step}`;
      core.pathfinding.cache.clear();
      const lines = core.transit.listLines();
      const line = pick(lines);
      const before = core.mobility.vehicles.listVehicles().length;
      if (random.nextInt(2)) travel(name);
      if (random.nextInt(60) === 0) {
        const { x, y } = pick(
          random.nextInt(4)
            ? core.roads.list()
            : [...core.buildings.list(), { x: 0, y: 0 }],
        );
        const cleared = core.bulldozeAt(x, y);
        city.bulldozeAt(x, y);
        if (cleared.ok) count(`${cleared.kind} cleared`);
        // A street that is built again starts empty.
        for (const id of costs.keys())
          if (!core.transportationGraph.getEdge(id)) costs.delete(id);
        const left = core.mobility.vehicles.listVehicles().length;
        count("stopped by a cleared road", before - left);
      } else if (random.nextInt(40) === 0) {
        const path = randomPath(random, core.terrain);
        core.buildRoad(path, "local");
        city.buildRoad(path, "local");
      } else if (random.nextInt(25) === 0) {
        const kind = line.mode === "metro" ? "metro_station" : "surface_stop";
        const stops = line.stopIds.map((id) => id);
        const others = core.transit
          .listStops()
          .filter(({ type }) => type === kind || random.nextInt(20) === 0);
        for (let edit = 1 + random.nextInt(3); edit > 0; edit--) {
          const at = random.nextInt(stops.length + 1);
          if (random.nextInt(2)) stops.splice(at, 1);
          else if (others.length) stops.splice(at, 0, pick(others).id);
          if (random.nextInt(6) === 0) stops.reverse();
        }
        if (random.nextInt(30) === 0) stops.push("transit-stop:900");
        changeStops(
          name,
          random.nextInt(40) ? line.id : "transit-line:900",
          stops,
        );
        const left = core.mobility.vehicles.listVehicles().length;
        count("stopped by other stops", before - left);
      } else if (random.nextInt(20) === 0) {
        const setting = pick(["headway", "fare", "fleetLimit", "enabled"]);
        const value = {
          headway: () => pick([random.nextInt(900) / 7, NaN, 1e9]),
          fare: () => pick([random.nextInt(900) / 77, -4, 50, NaN]),
          fleetLimit: () => pick([random.nextInt(30) / 3, -1, NaN]),
          enabled: () => random.nextInt(3) > 0,
        }[setting]();
        setLine(name, line.id, setting, value);
      } else if (random.nextInt(60) === 0) addLine(name);
      else if (random.nextInt(30) === 0) {
        const kinds = ["surface_stop", "metro_station", "bus_depot"];
        build(name, pick(kinds), ...spot());
      } else if (random.nextInt(50) === 0) {
        if (random.nextInt(6) === 0) {
          load(serializeCoreV11);
          count("saves without a fleet");
        } else
          load(serializeCore, (save) => {
            for (const unit of save.transitFleet.units)
              if (random.nextInt(3) === 0)
                unit.condition = 25 + random.nextInt(750) / 10;
            const { constructionCost } = TRANSIT_DEPOT_DEFINITIONS.bus_depot;
            save.treasury.balance = pick([900, constructionCost + 1, 1e8]);
          });
        for (let place = 0; place < 9; place++)
          build(name, "bus_depot", ...spot());
        count("saves loaded");
      } else if (random.nextInt(20) === 0) setCosts();
      compare(`${name} changed`);

      const { mobility } = core;
      const tick = ++core.clock.tick;
      mobility.operations.step(
        tick,
        core.transit,
        mobility.vehicles,
        mobility.passengers,
        core.transportationGraph,
        core.pathfinding,
        (edge) => core.roadTravelTime(edge),
      );
      city.stepTransit(tick);
      compare(name);
    }
    const { operations, fleet, passengers, network } = savedTransit(core);
    for (const [key, value] of [
      ...operations.lines.flatMap(Object.entries),
      ...fleet.schedules.flatMap(Object.entries),
    ])
      if (value > 0) count(key, Math.ceil(value));
    count("groups split", passengers.nextSplitId - 1);
    for (const { mode, id } of network.lines)
      if (operations.lines.find((it) => it.lineId === id).dispatchedRuns)
        count(mode);
    for (const { state, depotId } of fleet.units) {
      count(state);
      if (depotId !== "depot:regional") count("from depots");
    }
    engine.freeCity(city);
  }
  for (const what of [
    "stopped by a cleared road",
    "stopped by other stops",
    "stops of a line changed",
    "duplicate stop in line",
    "line requires at least two stops",
    "incompatible stop type",
    "surface_stop",
    "metro_station",
    "bus_depot",
    "rail_yard",
    "clear the zone first",
    "insufficient funds",
    "would breach operating reserve",
    "saves without a fleet",
    "saves loaded",
    "groups split",
    "transfers",
    "awaiting_bay",
    "maintenance",
    "from depots",
    "missedSlots",
    "lateDepartures",
    "unitShortTicks",
    "unitShortfall",
    "bunchedArrivals",
    "holdTicks",
    "leftBehindWeight",
    "completedPassengerWeight",
    ...TRANSIT_MODES,
  ])
    assert.ok(happened.get(what) > 3, `${what} is covered`);
  return `${TRANSIT_TOWNS * TRANSIT_STEPS} ticks of transit`;
}

/** Damages a town with lines, depots, vehicles and people who wait. */
function compareBrokenTransit() {
  const random = new SeededRandom(71);
  const core = new SimulationCore({
    worldConfig: { width: 14, height: 8, preset: "plain" },
    seed: 11,
    startingFunds: 1e8,
  });
  const street = Array.from({ length: 14 }, (_, x) => ({ x, y: 3 }));
  core.buildRoad(street, "local");
  const { transit, mobility, treasury } = core;
  const addLine = (mode, type, y, places) => {
    const line = transit.createLine(mode, "");
    const stops = places.map((x) => transit.placeStop(type, x, y, treasury).id);
    assert.ok(core.setTransitLineStops(line, stops).ok);
    transit.setEnabled(line, true);
    transit.setHeadway(line, 40);
    return { line, stops };
  };
  assert.ok(core.placeTransitDepot("bus_depot", 7, 2).ok);
  const lines = [
    addLine("bus", "surface_stop", 2, [1, 5, 12]),
    addLine("metro", "metro_station", 4, [2, 11]),
  ];
  const people = (line, from, to, id, transferLegs = []) => ({
    id: `transit-passenger:${id}`,
    personTripId: `trip:${id}`,
    travelerWeight: 900,
    lineId: lines[line].line,
    directionKey: "forward",
    boardingStopId: lines[line].stops[from],
    alightingStopId: lines[line].stops[to],
    destinationRoadNodeId: "n:12,3",
    enqueuedTick: core.clock.tick,
    transferLegs,
  });
  const isReady = () => {
    const { vehicles } = mobility.vehicles.snapshotState();
    const { units } = core.transitFleet.snapshot();
    const isRiding = (mode) => (vehicle) =>
      vehicle.mode === mode &&
      vehicle.state === "moving" &&
      vehicle.onboard.length > 0;
    return (
      vehicles.some(isRiding("bus")) &&
      vehicles.some(isRiding("metro")) &&
      units.some(({ state }) => state !== "in_service") &&
      mobility.passengers.snapshot().queues.length > 1
    );
  };
  for (let tick = 1; !isReady(); tick++) {
    assert.ok(tick < 5_000, "vehicles are on their way");
    core.clock.tick = tick;
    if (tick % 30 === 1) {
      const line = random.nextInt(2);
      const { line: other, stops } = lines[1 - line];
      const change = {
        lineId: other,
        directionKey: "forward",
        boardingStopId: stops[0],
        alightingStopId: stops[1],
      };
      const cohort = people(line, 0, 1, tick, [change]);
      const { boardingStopId, lineId, directionKey } = cohort;
      mobility.passengers.enqueue(boardingStopId, lineId, directionKey, cohort);
    }
    mobility.operations.step(
      tick,
      transit,
      mobility.vehicles,
      mobility.passengers,
      core.transportationGraph,
      core.pathfinding,
      (edge) => core.roadTravelTime(edge),
    );
  }
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  const network = (damage) => (it) => damage(it.transit.network);
  const stop = (damage) => network(({ stops }) => damage(stops[0]));
  const line = (damage) => network((it) => damage(it.lines[0]));
  const waiting = (damage) => (it) => damage(it.transit.mobility.passengers);
  const queue = (damage) => waiting(({ queues }) => damage(queues[0]));
  const group = (damage) => queue(({ cohorts }) => damage(cohorts[0]));
  const vehicles = (damage) => (it) => damage(it.transit.mobility.vehicles);
  const bus = (damage) =>
    vehicles((it) =>
      damage(
        it.vehicles.find(
          ({ mode, state, onboard }) =>
            mode === "bus" && state === "moving" && onboard.length,
        ),
      ),
    );
  const rider = (damage) => bus(({ onboard }) => damage(onboard[0]));
  const ledgers = (damage) => (it) =>
    damage(it.transit.mobility.operations.lines);
  const fleet = (damage) => (it) => damage(it.transitFleet);
  const depot = (damage) => fleet(({ depots }) => damage(depots[0]));
  const unit = (state, damage) =>
    fleet(({ units }) =>
      damage(units.find((it) => (it.state === "in_service") === state)),
    );
  const run = (damage) => fleet(({ runs }) => damage(runs[0]));
  const schedule = (damage) => fleet(({ schedules }) => damage(schedules[0]));
  const again = (items) => items.push(structuredClone(items[0]));
  const breaks = {
    "nothing wrong": () => {},
    "a stop off the map": stop((it) => (it.x = 90)),
    "a stop on a road": stop((it) => (it.y = 3)),
    "a stop away from roads": stop((it) => (it.y = 0)),
    "a stop at part of a cell": stop((it) => (it.x += 0.5)),
    "a stop twice": network(({ stops }) => again(stops)),
    "two stops on a cell": network(({ stops }) => (stops[1].x = stops[0].x)),
    "a stop still to come": network((it) => (it.nextStopId = 2)),
    "no next stop": network((it) => (it.nextStopId = 0)),
    "a stop of another kind": stop((it) => (it.type = "metro_station")),
    "a stop of no kind": stop((it) => (it.type = "harbour")),
    "a line twice": network((it) => again(it.lines)),
    "a line still to come": network((it) => (it.nextLineId = 2)),
    "no next line": network((it) => (it.nextLineId = 0)),
    "a line of no mode": line((it) => (it.mode = "boat")),
    "a line by a stop twice": line(({ stopIds }) => again(stopIds)),
    "a line by a missing stop": line(
      ({ stopIds }) => (stopIds[0] = "transit-stop:90"),
    ),
    "a queue twice": waiting(({ queues }) => again(queues)),
    "people twice": queue(({ cohorts }) => again(cohorts)),
    "people in another queue": group((it) => (it.directionKey = "reverse")),
    "people at another stop": group((it) => (it.boardingStopId = "a")),
    "less than no people": group((it) => (it.travelerWeight = -1)),
    "nobody waiting": group((it) => (it.travelerWeight = 0)),
    "people without a number": group((it) => (it.travelerWeight = null)),
    "people without a name": group((it) => (it.id = "")),
    "people without a trip": group((it) => (it.personTripId = "")),
    "people who go nowhere": group((it) => (it.alightingStopId = "")),
    "people without a destination": group(
      (it) => (it.destinationRoadNodeId = ""),
    ),
    "people since before time": group((it) => (it.enqueuedTick = -1)),
    "people who got money": group((it) => (it.paidFare = -1)),
    "people who change to nothing": group(
      (it) => (it.transferLegs[0].lineId = ""),
    ),
    "people for a line that is not there": group(
      (it) => (it.transferLegs[0].lineId = "transit-line:90"),
    ),
    "people for a stop that is not there": group(
      (it) => (it.alightingStopId = "transit-stop:90"),
    ),
    "a vehicle past the last stop": bus((it) => {
      it.stopIndex = 3;
      it.state = "dwell";
    }),
    "a unit of another mode": unit(
      false,
      (it) => (it.mode = it.mode === "bus" ? "metro" : "bus"),
    ),
    "a stop with another name": stop((it) => (it.id = "transit-stop:01")),
    "no next split": waiting((it) => (it.nextSplitId = 0)),
    "a split still to come": group((it) => (it.id = "passenger-split:900")),
    "a vehicle twice": vehicles((it) => again(it.vehicles)),
    "a vehicle still to come": vehicles((it) => (it.nextVehicleId = 1)),
    "no next vehicle": vehicles((it) => (it.nextVehicleId = 0)),
    "a vehicle of no line": bus((it) => (it.lineId = "transit-line:90")),
    "a vehicle of no mode": bus((it) => (it.mode = "boat")),
    "a vehicle in no direction": bus((it) => (it.directionKey = "up")),
    "a vehicle at no stop": bus((it) => (it.stopIndex = -1)),
    "a vehicle doing nothing known": bus((it) => (it.state = "lost")),
    "a vehicle without seats": bus((it) => (it.capacity = 0)),
    "a vehicle past its way": bus((it) => (it.currentRoadEdgeIndex = 99)),
    "a vehicle off the streets": bus(
      (it) => (it.roadEdgeIds[0] = "e:n:0,0>n:0,1"),
    ),
    "less than no delay": bus((it) => (it.delayTicks = -1)),
    "less than no progress": bus((it) => (it.edgeProgressTicks = -1)),
    "riders twice": bus(({ onboard }) => again(onboard)),
    "riders of another line": rider((it) => (it.lineId = "transit-line:2")),
    "less than no riders": rider((it) => (it.travelerWeight = -1)),
    "riders who got money": rider((it) => (it.paidFare = -1)),
    "riders who also wait": (it) => {
      const { passengers, vehicles } = it.transit.mobility;
      const { onboard } = vehicles.vehicles.find((it) => it.onboard.length);
      passengers.queues[0].cohorts[0].id = onboard[0].id;
    },
    "a ledger twice": ledgers(again),
    "a ledger of no line": ledgers(([it]) => (it.lineId = "transit-line:90")),
    "less than no vehicles": ledgers(([it]) => (it.fleetLimit = -1)),
    "less than no fares": ledgers(([it]) => (it.fareRevenue = -1)),
    "less than no boardings": ledgers(([it]) => (it.boardings = -1)),
    "less than nobody arrived": ledgers(
      ([it]) => (it.completedPassengerWeight = -1),
    ),
    "less than no time lost": ledgers(([it]) => (it.delayTicks = -1)),
    "less than no costs": ledgers(([it]) => (it.operatingCost = -1)),
    "part of a run": ledgers(([it]) => (it.dispatchedRuns = 0.5)),
    "a depot twice": fleet(({ depots }) => again(depots)),
    "a depot off the map": depot((it) => (it.x = 90)),
    "a depot on a road": depot((it) => (it.y = 3)),
    "a depot on a stop": depot((it) => (it.x = 5)),
    "a depot of no kind": depot((it) => (it.type = "harbour")),
    "a depot still to come": fleet((it) => (it.nextDepotId = 1)),
    "no next depot": fleet((it) => (it.nextDepotId = 0)),
    "less than no contract": fleet((it) => (it.contractCapacity = -1)),
    "a unit twice": fleet(({ units }) => again(units)),
    "a unit still to come": fleet((it) => (it.nextUnitId = 1)),
    "no next unit": fleet((it) => (it.nextUnitId = 0)),
    "a unit of no depot": unit(false, (it) => (it.depotId = "a")),
    "a unit of no line": unit(false, (it) => (it.lineId = "transit-line:90")),
    "a unit of another line": unit(true, (it) => (it.lineId = "a")),
    "a unit better than new": unit(false, (it) => (it.condition = 101)),
    "a unit worse than broken": unit(false, (it) => (it.condition = -1)),
    "a ready unit that is not safe": unit(false, (it) => {
      it.state = "ready";
      it.condition = 24;
    }),
    "an idle unit with a vehicle": unit(
      false,
      (it) => (it.vehicleId = "transit-vehicle:1"),
    ),
    "a unit in service without a vehicle": unit(
      true,
      (it) => (it.vehicleId = null),
    ),
    "a unit with another vehicle": unit(
      true,
      (it) => (it.vehicleId = "transit-vehicle:90"),
    ),
    "a run twice": fleet(({ runs }) => again(runs)),
    "a run that is missing": fleet(({ runs }) => runs.pop()),
    "a run of another line": run((it) => (it.lineId = "transit-line:90")),
    "a run of no unit": run((it) => (it.unitId = "transit-unit:90")),
    "a run that left too early": run(
      (it) => (it.slotTick = it.departedTick + 1),
    ),
    "a vehicle without a run": vehicles((it) => it.vehicles.pop()),
    "a schedule twice": fleet(({ schedules }) => again(schedules)),
    "a schedule of no line": schedule((it) => (it.lineId = "")),
    "too many on time": schedule((it) => (it.onTimeArrivals = 1e6)),
    "too many bunched": schedule((it) => (it.bunchedArrivals = 1e6)),
    "too many missed": schedule((it) => (it.missedSlots = 1e6)),
    "less than nobody left behind": schedule(
      (it) => (it.leftBehindWeight = -1),
    ),
    "less than no lateness": schedule((it) => (it.arrivalLatenessTicks = -1)),
    "less than no departures": schedule((it) => (it.scheduledRuns = -1)),
    "a departure before time": schedule(({ pendingSlots }) =>
      pendingSlots.push(-1),
    ),
    "an arrival twice": fleet(({ lastArrivals }) => again(lastArrivals)),
    "an arrival before time": fleet(({ lastArrivals: [it] }) => (it.tick = -1)),
    "an arrival nowhere": fleet(({ lastArrivals: [it] }) => (it.key = "a")),
  };
  // The game would load these, and go on with something that cannot be.
  const oddities = {
    "people for a street that is not there": group(
      (it) => (it.destinationRoadNodeId = "nowhere"),
    ),
    "people with another name": group((it) => (it.id = "passenger-split:01")),
    "a vehicle that leaves the last stop": bus((it) => (it.stopIndex = 2)),
    "a vehicle that leaves the first stop": bus((it) => {
      it.stopIndex = 0;
      it.directionKey = "reverse";
    }),
    "a vehicle of another mode": bus((it) => (it.mode = "tram")),
    "an arrival on no line": fleet(
      ({ lastArrivals: [it] }) => (it.key = "transit-line:90|forward|0"),
    ),
    "an arrival in no direction": fleet(
      ({ lastArrivals: [it] }) => (it.key = "transit-line:1|up|0"),
    ),
    "an arrival at part of a stop": fleet(
      ({ lastArrivals: [it] }) => (it.key = "transit-line:1|forward|00"),
    ),
  };
  return compareBroken(save, breaks, oddities);
}

/** What the game answers, or the word "refused" if it throws. */
function outcome(ask) {
  try {
    return ask();
  } catch {
    return "refused";
  }
}

/** Cooling with height stops at ten degrees, so raise a cell past that. */
function compareMountain() {
  const { world } = new SimulationCore({
    worldConfig: { width: 9, height: 9 },
  });
  const held = engine.generateWorld(world.seed, world.config);
  const job = { x: 4, y: 4, radius: 0, operation: "raise", amountMeters: 10 };
  for (let step = 0; step < 170; step++) {
    assert.ok(world.sculptTerrain(job).ok);
    assert.ok(engine.sculptWorld(held, job).ok);
  }
  assert.ok(world.terrain.getPhysical(4, 4).elevationMeters > 1_600);
  const surveys = engine.surveys(held);
  const weather = world.seasonalWeather(0, 0);
  assertSame(
    "heat on a mountain",
    world.heatExposureAt(4, 4, weather, () => false),
    surveys.heat(4, 4, weather, new Uint8Array(held.count)),
  );
  surveys.free();
  engine.freeWorld(held);
}

/** Asks both sides about every cell of varied land, and about bad cells. */
function compareSurveys() {
  const random = new SeededRandom(77);
  const found = new Set();
  let asked = 0;
  for (let land = 0; land < 40; land++) {
    const size = {
      width: 1 + random.nextInt(30),
      height: 1 + random.nextInt(20),
    };
    const seed = random.nextInt(2 ** 31) - (land % 5 === 0 ? 2 ** 30 : 0);
    const fresh = new SimulationCore({
      seed,
      ...(land % 4 === 3
        ? { terrain: TerrainGrid.generate(size.width, size.height, land) }
        : {
            worldConfig: {
              ...size,
              preset: WORLD_FORM_PRESETS[land % WORLD_FORM_PRESETS.length],
            },
          }),
    });
    const save = structuredClone(serializeCore(fresh));
    if (land % 2) varyGround(random, save);
    const text = JSON.stringify(save);
    const { world } = hydrateCore(JSON.parse(text));
    const city = engine.loadCity(text);
    const surveys = engine.surveys(city.world);
    const count = size.width * size.height;
    const flags = Uint8Array.from({ length: count }, () => {
      const pick = random.nextInt(5);
      return pick > 2 ? 0 : pick;
    });
    const flagAt = (x, y) => flags[y * size.width + x];
    const isFlagged = (x, y) => flagAt(x, y) > 0;
    const barrierAt = (x, y) => [undefined, "road", "building"][flagAt(x, y)];

    const tick = random.nextInt(5_000);
    const wetness = random.nextInt(11) / 10;
    const compare = (question, expected, answer) => {
      const label = `land ${land} ${question}`;
      const game = outcome(expected);
      assertSame(label, game, outcome(answer));
      asked += 1;
      return game;
    };
    for (const [when, wet] of [
      ...Array.from({ length: 24 }, (_, step) => [step * 53, wetness]),
      [-1, 0],
      [0.5, 0],
      [Number.NaN, 0],
      [0, 1.1],
      [0, Number.NaN],
    ])
      compare(
        `weather ${when} ${wet}`,
        () => world.seasonalWeather(when, wet),
        () => surveys.weather(when, wet),
      );

    const weather = world.seasonalWeather(tick, wetness);
    const places = [
      ...Array.from({ length: count }, (_, cell) => [
        cell % size.width,
        Math.floor(cell / size.width),
      ]),
      [-1, 0],
      [0, size.height],
      [0.5, 0],
      [Number.NaN, 0],
    ];
    for (const [x, y] of places) {
      const at = `${x},${y}`;
      const heat = compare(
        `heat ${at}`,
        () => world.heatExposureAt(x, y, weather, isFlagged),
        () => surveys.heat(x, y, weather, flags),
      );
      compare(
        `corridor ${at}`,
        () => world.greenCorridorAt(x, y, barrierAt),
        () => surveys.greenCorridor(x, y, flags),
      )?.reconnectionPoints.forEach(({ barrier }) => found.add(barrier));
      const basin = compare(
        `watershed ${at}`,
        () => world.watershedSurveyAt(x, y),
        () => surveys.watershed(x, y),
      );
      if (basin) found.add(basin.outletKind);
      compare(
        `ground ${at}`,
        () => {
          const survey = world.geologicalSurveyAt(x, y);
          if (!survey) return null;
          survey.constraints.forEach((limit) => found.add(limit));
          const {
            inPlaceVolumeM3,
            dryCutDepthMeters,
            dryCutVolumeM3,
            constraints,
          } = survey;
          return {
            inPlaceVolumeM3,
            dryCutDepthMeters,
            dryCutVolumeM3,
            constraints,
          };
        },
        () => surveys.ground(x, y),
      );
      const advice = compare(
        `suitability ${at}`,
        () => world.suitabilityAt(x, y),
        () => surveys.suitability(x, y),
      );
      if (advice !== "refused")
        for (const reason of [
          advice.status,
          ...advice.rejectionReasons,
          ...advice.constraints,
        ])
          found.add(reason);

      const years = random.nextInt(53) - 1;
      const scenario = ["baseline", "moderate", "high", "extreme"][
        random.nextInt(4)
      ];
      compare(
        `scenario ${scenario} ${years} ${at}`,
        () => compareClimateScenario(tick, years, scenario, () => heat),
        () => surveys.climateScenario(tick, years, scenario, () => heat),
      );
      const request = {
        x,
        y,
        rainfallMm: random.nextInt(310) + (random.nextInt(8) ? 0 : 0.5),
        durationHours: random.nextInt(26),
        proposedImperviousPercent: random.nextInt(4) * 34,
      };
      const preview = compare(
        `paving ${JSON.stringify(request)}`,
        () => world.previewStormSurfaceImpact(request, isFlagged),
        () => surveys.previewPaving(request, flags),
      );
      if (!preview.ok) found.add(preview.reason);
    }
    surveys.free();
    engine.freeCity(city);
  }
  // Previews stop at 20,000 cells.
  for (const [width, allowed] of [
    [200, true],
    [201, false],
  ]) {
    const { world } = new SimulationCore({
      worldConfig: { width, height: 100 },
    });
    const held = engine.generateWorld(world.seed, world.config);
    const surveys = engine.surveys(held);
    const request = {
      x: 5,
      y: 5,
      rainfallMm: 50,
      durationHours: 1,
      proposedImperviousPercent: 40,
    };
    const expected = world.previewStormSurfaceImpact(request, () => false);
    assert.equal(expected.ok, allowed);
    if (!expected.ok) found.add(expected.reason);
    assertSame(
      `preview on ${width} columns`,
      expected,
      surveys.previewPaving(request, new Uint8Array(held.count)),
    );
    surveys.free();
    engine.freeWorld(held);
  }
  compareMountain();
  // Rivers need an imported map. Drainage always finds an edge or water.
  const possible = Object.values(ANSWERS)
    .flat()
    .filter((answer) => answer && !["river", "internal"].includes(answer));
  assert.deepEqual(
    possible.filter((answer) => !found.has(answer)),
    [],
    "every answer that maps can give is covered",
  );
  return asked;
}

const RASTERS = 300;

/** An elevation map as a player might write one, valid or with one mistake. */
function randomRaster(random) {
  const pick = (items) => items[random.nextInt(items.length)];
  const [width, height] = [8 + random.nextInt(25), 8 + random.nextInt(25)];
  const cells = width * height;
  const wet = pick([0, 0, 0.1, 0.6]);
  const relief = pick([0, 3, 60, 900]);
  const raster = {
    format: "civic-foundry-terrain-v1",
    width,
    height,
    metersPerCell: pick([5, 12.5, 30, 250]),
    seed: pick([0, 0xffffffff, random.nextInt(2 ** 31)]),
    elevationMeters: Array.from(
      { length: cells },
      () => random.next() * relief - 100,
    ),
    waterClass: Array.from({ length: cells }, () =>
      random.next() < wet ? pick(["lake", "river", "coast"]) : "none",
    ),
  };
  if (random.nextInt(2)) {
    raster.format = "civic-foundry-terrain-v2";
    const divisor = [8, 6, 5, 4, 3, 2, 1].find(
      (value) => width % value === 0 && height % value === 0,
    );
    const times = divisor * (1 + random.nextInt(3)) + random.nextInt(2);
    raster.targetWidth = (width / divisor) * times;
    raster.targetHeight = (height / divisor) * times;
  }
  const spoilers = [
    () => (raster.format = pick(["civic-foundry-terrain-v3", 1, undefined])),
    () => (raster.extra = 1),
    () => (raster.width = pick([7, 129, 8.5, "8"])),
    () => (raster.metersPerCell = pick([4.9, 250.1, null])),
    () => (raster.seed = pick([-1, 2 ** 32, 0.5, "1"])),
    () => raster.elevationMeters.pop(),
    () => (raster.elevationMeters[3] = pick([-501, 9001, null, "1"])),
    () => (raster.waterClass[3] = pick(["sea", null, 0])),
    () => raster.waterClass.push("none"),
    () => raster.waterClass.fill("lake"),
    // Dry only on one side, which is enough.
    () => {
      const [x, y] = [random.nextInt(width), random.nextInt(height)];
      const cell = pick([
        x,
        (height - 1) * width + x,
        y * width,
        y * width + width - 1,
      ]);
      raster.waterClass.fill("lake")[cell] = "none";
    },
    () => (raster.targetWidth = pick([7, 129, 9.5])),
    () => (raster.targetHeight = 8 + random.nextInt(120)),
  ];
  if (random.nextInt(2) === 0) pick(spoilers)();
  return JSON.stringify(raster);
}

/** Imports the same maps on both sides, and compares what is refused. */
function compareImports() {
  const random = new SeededRandom(31);
  const refused = new Map();
  const outlets = new Set();
  const attempt = (ask) => {
    try {
      return { value: ask() };
    } catch (error) {
      return { reason: error.message };
    }
  };
  const texts = [
    "",
    "[]",
    "null",
    '"\u00e9"',
    " ".repeat(TERRAIN_RASTER_MAX_BYTES + 1),
    ...Array.from({ length: RASTERS }, () => randomRaster(random)),
  ];
  texts.forEach((text, index) => {
    const name = `import ${index}`;
    const game = attempt(() => parseTerrainRaster(text));
    const rust = attempt(() => engine.importWorld(text));
    assertSame(`${name} refusal`, game.reason, rust.reason);
    if (game.reason) {
      refused.set(game.reason, (refused.get(game.reason) ?? 0) + 1);
      return;
    }
    const { seed, scenario } = game.value;
    const held = rust.value;
    assert.equal(held.seed, seed, name);
    const registry = new RandomStreamRegistry(seed);
    const world = WorldFoundation.generate({
      seed,
      config: scenario.generation,
      randomRegistry: registry,
      scenario,
    });
    assertSame(
      `${name} terrain`,
      world.terrain.snapshotAuthoritative(),
      engine.worldTerrain(held),
    );
    assertSame(
      `${name} drainage`,
      world.hydrology.snapshotAuthoritative(),
      engine.worldHydrology(held),
    );
    assertSame(
      `${name} areas`,
      world.geography.snapshot(),
      engine.worldGeography(held),
    );
    assertSame(
      `${name} streams`,
      registry.snapshot(),
      engine.worldStreams(held),
    );
    assertSame(
      `${name} edits`,
      world.terrainSculptingSnapshot(),
      engine.worldEarthworks(held),
    );
    // Unlike other maps, these can have rivers.
    const surveys = engine.surveys(held);
    for (let step = 0; step < 20; step++) {
      const [x, y] = [random.nextInt(held.width), random.nextInt(held.height)];
      const survey = world.watershedSurveyAt(x, y);
      assertSame(
        `${name} watershed ${x},${y}`,
        survey,
        surveys.watershed(x, y),
      );
      outlets.add(survey.outletKind);
      assertSame(
        `${name} suitability ${x},${y}`,
        world.suitabilityAt(x, y),
        surveys.suitability(x, y),
      );
    }
    surveys.free();
    engine.freeWorld(held);
  });
  assert.deepEqual(
    RASTER_ERRORS.filter((reason) => !refused.has(reason)),
    [],
    "every reason to refuse is covered",
  );
  assert.ok(outlets.has("river"));
  const count = [...refused.values()].reduce((sum, value) => sum + value, 0);
  return `${texts.length - count} imported maps (${count} refused by both)`;
}

/** New cities are the same, and go on in the same way. */
function compareNewCities() {
  const random = new SeededRandom(2_024);
  let cities = 0;
  const compare = (name, core, city, ticks) => {
    assertSame(`${name} at first`, wholeSave(core), city.save());
    core.step(ticks);
    for (let tick = 0; tick < ticks; tick++) city.step();
    assertSame(`${name} later`, wholeSave(core), city.save());
    engine.freeCity(city);
    cities++;
  };
  compare(
    "starter city",
    SimulationCore.createStarterCity(),
    engine.scenario(false),
    120,
  );
  compare(
    "living city",
    SimulationCore.createLivingCity(),
    engine.scenario(true),
    600,
  );
  for (const preset of WORLD_FORM_PRESETS) {
    const [width, height] = [random.nextInt(40) + 8, random.nextInt(40) + 8];
    const seed = random.nextInt(2 ** 31) * 2 + 1;
    const how = { seed, width, height, startingFunds: 1e5 };
    const core = new SimulationCore({ ...how, worldConfig: { preset } });
    const city = engine.newCity({ ...how, preset, funds: 1e5 });
    compare(`${preset} city`, core, city, 60);
  }
  for (let imported = 0; imported < 12;) {
    const text = randomRaster(random);
    let draft;
    try {
      draft = parseTerrainRaster(text);
    } catch {
      assert.throws(() => engine.importCity(text), /cannot start/);
      continue;
    }
    const core = new SimulationCore({
      seed: draft.seed,
      startingFunds: 250_000,
      scenarioWorld: draft.scenario,
    });
    core.clock.setSpeed(0);
    compare(`imported city ${++imported}`, core, engine.importCity(text), 60);
  }
  return `${cities} new cities`;
}

/** What the game shows in the panels that Rust can show too. */
const PANEL_TEXTS = {
  economy: (core) =>
    new EconomyPanel().render(
      core.economyDomain.snapshot(core.clock.tick, {
        includeStockSpoilage: true,
      }),
      core.firmAccounts,
      core.skilledLabor.latest(),
      core.economyDomain.firms.list(),
      core.unemploymentDuration.snapshot(),
    ),
  policy: (core) =>
    new DevelopmentPolicyPanel().render(core.developmentPolicySnapshot),
  "transit operations": (core) =>
    new TransitOperationsPanel().render(collectTransitOperations(core)),
  fares: transitFareSettlementText,
  housing: housingText,
  people: (core) =>
    new HouseholdsPeoplePanel().render(collectHouseholdsPeople(core)),
  finance: (core) =>
    new RealEstateFinancePanel().render(collectRealEstateFinance(core)),
  hud: hudText,
};

const HUD_METERS = ["power", "water", "garbage"];
const HUD_DEMAND = ["residential", "commercial", "industrial"];

/** What `HudView` writes on its page, as the lines that Rust gives. */
function hudText(core) {
  const lines = [];
  const element = (dataset) => ({
    dataset,
    set textContent(text) {
      lines.push(`${dataset.hud}\t${text}`);
    },
    style: {
      getPropertyValue: () => "",
      setProperty: (_, level) =>
        lines.push(`${dataset.meter ?? dataset.demand}\t${level}`),
    },
    toggleAttribute() {},
    setAttribute: (_, sign) => lines.push(`trend\t${sign}`),
  });
  const stats = { innerHTML: "" };
  const trend = element({});
  const page = {
    querySelectorAll: (which) =>
      which === "[data-hud]"
        ? [
            "tick",
            ...[...stats.innerHTML.matchAll(/data-hud="([^"]+)"/g)].map(
              ([, hud]) => hud,
            ),
          ].map((hud) => element({ hud }))
        : which === "[data-meter]"
          ? HUD_METERS.map((meter) => element({ meter }))
          : HUD_DEMAND.map((demand) => element({ demand })),
    querySelector: () => trend,
  };
  new HudView(page, stats).update(collectHudMetrics(core));
  return lines.sort().join("\n");
}

// As in `LandHousingUiController`.
function housingText(core) {
  const { tick } = core.clock;
  return new LandHousingPanel().render(
    core.landHousingMarketSnapshot,
    core.housingChoiceSnapshot,
    core.housingTenureSnapshot,
    core.housingRelocationSnapshot,
    core.redevelopmentPressureSnapshot,
    core.redevelopmentExecutionSnapshot,
    {
      ...core.realEstate.summary(),
      units: core.residentialUnitStock(),
      owners: core.realEstate.kindCounts(),
      markets: core.propertyMarkets.summary(),
      mortgages: core.mortgages.summary(),
      development: core.developmentFinance.summary(tick),
      planning: core.planning.summary(tick),
      redevelopment: core.redevelopmentSafeguards.summary(),
    },
    core.peopleSummary(),
  );
}

function comparePanels(name, core, city) {
  // By row, so that a failure shows the one that differs.
  const rows = (html) => html.split(/(?<=<\/div>)/);
  for (const [panel, text] of Object.entries(PANEL_TEXTS)) {
    const inRust = city.panel(panel);
    const shown =
      panel === "hud" ? inRust.split("\n").sort().join("\n") : inRust;
    assertSame(`${name} ${panel}`, rows(text(core)), rows(shown));
  }
}

const INSPECTED = new Set([
  "building",
  "road",
  "terrain",
  "transit-stop",
  "transit-depot",
  "service",
  "utility",
]);

/** Whether the game has measured all traffic that leaves a cell. */
function isMeasured(core, x, y) {
  const graph = core.transportationGraph;
  const node = graph.findNodeAt(x, y);
  const edges = node ? graph.outgoingEdges(node.id) : [];
  const { edgeMetrics } = core.traffic;
  return edges.every(({ id }) => edgeMetrics.some((it) => it.edgeId === id));
}

/** What a player might type about earthworks. */
function earthworksDraft(random) {
  const pick = (list) => list[random.nextInt(list.length)];
  return {
    operation: pick(["raise", "raise", "lower", "lower", "level", "dig"]),
    amountMeters: pick(["1", "0.25", "2.5", "10", "11", "0.0001", "", "<a>"]),
    radius: pick(["0", "0", "1", "3", "4", "0.5", " ", '"']),
  };
}

/** Clicks on cells, `step` apart. */
function compareInspector(name, core, city, step = 1) {
  const { width, height } = core.terrain;
  const random = new SeededRandom(core.clock.tick);
  for (let cell = core.clock.tick % step; cell < width * height; cell += step) {
    const [x, y] = [cell % width, Math.floor(cell / width)];
    // The game remembers how old someone was when a player first looked at a building.
    core.personPlanCache = null;
    const { kind, title, lines } = inspectCell(core, x, y);
    if (random.nextInt(8) === 0)
      assertSame(
        `${name} parcel at ${x}, ${y}`,
        inspectParcelAt(core, x, y),
        city.inspectParcel(cell),
      );
    if (random.nextInt(8) === 0 || core.intersectionControlAt(x, y)) {
      const draft = earthworksDraft(random);
      assertSame(
        `${name} editors at ${x}, ${y}`,
        [
          renderTerrainSculptEditor(core, x, y, draft),
          renderSignalTimingEditor(core, x, y),
          renderCurbRegulationEditor(core, x, y),
        ],
        city.editors(cell, draft),
      );
    }
    if (!INSPECTED.has(kind)) continue;
    let shown = [kind, title, ...lines];
    let inRust = city.inspectCell(cell).split("\n");
    if (kind === "road" && !isMeasured(core, x, y)) {
      // Until the next tick, the game says that traffic stands still on new streets.
      const isFlow = (line) =>
        /^(Traffic volume|Congestion|Average speed): /.test(line);
      shown = shown.filter((line) => !isFlow(line));
      inRust = inRust.filter((line) => !isFlow(line));
    }
    if (
      lines.some((line) =>
        /^Relative road noise: waiting|^Traffic snapshot covers/.test(line),
      )
    ) {
      // The game does not hear new streets until the next tick either.
      const isNoise = (line) =>
        /^(Relative road noise|Strongest nearby road segment): |^Traffic snapshot covers/.test(
          line,
        );
      shown = shown.filter((line) => !isNoise(line));
      inRust = inRust.filter((line) => !isNoise(line));
    }
    assertSame(`${name} inspector at ${x}, ${y}`, shown, inRust);
  }
  assertSame(
    `${name} districts`,
    core.serviceDistrictReports().flatMap(describeServiceDistrict),
    city.districts(),
  );
  const transit = [
    ...core.transit.listLines().map(({ id }) => inspectTransitLine(core, id)),
    ...core.mobility.vehicles
      .listVehicles()
      .map(({ id }) => inspectTransitVehicle(core, id)),
  ];
  for (const { kind, title, lines } of transit) {
    const id = lines[0].slice("ID: ".length);
    assertSame(
      `${name} inspector of ${id}`,
      [kind, title, ...lines],
      city.inspectTransit(id).split("\n"),
    );
  }
}

/** A page element that turns into HTML the way that Rust writes it. */
class Drawn {
  #attributes = new Map();
  children = [];
  listeners = {};
  dataset = new Proxy(
    {},
    {
      set: (_, name, value) => {
        const dashed = name.replace(/[A-Z]/g, (it) => `-${it.toLowerCase()}`);
        this.#attributes.set(`data-${dashed}`, value);
        return true;
      },
    },
  );

  constructor(tag) {
    this.tag = tag;
    for (const [property, attribute] of Object.entries({
      className: "class",
      type: "type",
      disabled: "disabled",
      reversed: "reversed",
      start: "start",
      id: "id",
      tabIndex: "tabindex",
      required: "required",
      min: "min",
      max: "max",
      step: "step",
      checked: "checked",
    }))
      Object.defineProperty(this, property, {
        get: () => {
          const value = this.#attributes.get(attribute) ?? false;
          return value === "" || value;
        },
        set: (value) => {
          if (value === false) this.#attributes.delete(attribute);
          else
            this.#attributes.set(attribute, value === true ? "" : `${value}`);
        },
      });
  }

  setAttribute(name, value) {
    this.#attributes.set(name, value);
  }

  set textContent(text) {
    this.children = text === "" ? [] : [text];
  }

  get textContent() {
    return this.children.map((it) => it.textContent ?? it).join("");
  }

  append(...children) {
    this.children.push(...children);
  }

  add(child) {
    this.append(child);
  }

  remove() {}

  replaceChildren(...children) {
    this.children = children;
  }

  addEventListener(type, listener) {
    this.listeners[type] = listener;
  }

  /** Everything inside, outermost first. */
  *all() {
    for (const child of this.children)
      if (child instanceof Drawn) {
        yield child;
        yield* child.all();
      }
  }

  buttons() {
    return [...this.all()].filter(({ tag }) => tag === "button");
  }

  get inner() {
    return this.children.map((it) => it.html ?? escapeHtml(it)).join("");
  }

  get html() {
    const attributes = [...this.#attributes].map(
      ([name, value]) => ` ${name}="${escapeHtml(value)}"`,
    );
    if (this.isChosen) attributes.push(' selected=""');
    const start = `<${this.tag}${attributes.join("")}>`;
    if (this.tag === "input") return start;
    return `${start}${this.inner}</${this.tag}>`;
  }
}

class DrawnSelect extends Drawn {
  #value = "";

  set value(value) {
    this.#value = value;
    for (const option of this.children)
      option.isChosen = option.value === value;
  }

  get value() {
    return this.#value;
  }
}

class DrawnOption extends Drawn {
  constructor(label, value) {
    super("option");
    this.value = value;
    this.setAttribute("value", value);
    this.textContent = label;
  }
}

/** Runs `use` with the game's own window around a city, without a browser. */
function withApp(core, use) {
  const parts = {};
  const app = Object.create(GameApp.prototype);
  Object.assign(app, {
    core,
    operatingGrade: (settlement) => engine.operatingGrade(settlement),
    inspector: new Drawn("div"),
    required: (name) => (parts[name] ??= new Drawn("div")),
    renderInspector() {},
    flash: (message, kind) => {
      app.message = message;
      app.isRefused = kind === "error";
    },
    focusMapCell: (x, y) => (app.focus = [x, y]),
  });
  const names = ["document", "Option", "HTMLButtonElement"];
  const before = names.map((name) => globalThis[name]);
  globalThis.document = {
    createElement: (tag) => new (tag === "select" ? DrawnSelect : Drawn)(tag),
    createTextNode: (text) => text,
  };
  globalThis.Option = DrawnOption;
  globalThis.HTMLButtonElement = Drawn;
  try {
    return use(app, parts);
  } finally {
    names.forEach((name, index) => (globalThis[name] = before[index]));
  }
}

/** By element, so that a failure shows the one that differs. */
const elements = (html) => html.split(/(?<=<\/\w+>)/);

/** The budget page, with other tax rates now and then. */
function compareBudget(name, core, city, random) {
  const same = (what, shown, inRust) =>
    assertSame(`${name} ${what}`, elements(shown), elements(inRust));
  withApp(core, (app, parts) => {
    app.renderDepotOperatingReserve();
    app.renderRecentCashAudit();
    app.renderRoadAccessAudit();
    const { textContent } = parts["[data-depot-reserve]"];
    assertSame(`${name} reserve`, textContent, city.panel("depot reserve"));
    for (const [part, panel] of [
      ["[data-cash-audit-result]", "cash audit"],
      ["[data-municipal-cash-statement]", "cash statement"],
    ])
      same(panel, parts[part].inner, city.panel(panel));
    const roads = parts["[data-road-access-audit]"];
    const places = [];
    const access = city
      .panel("road access")
      .replace(/ data-x="(\d+)" data-y="(\d+)"/g, (_, x, y) => {
        places.push([Number(x), Number(y)]);
        return "";
      });
    same("road access", roads.inner, access);
    const focus = roads.buttons().map((button) => {
      button.listeners.click();
      return app.focus;
    });
    assertSame(`${name} places without a way out`, focus, places);

    const rate = () => (random.nextInt(9) ? random.nextInt(26) / 100 : 0.26);
    for (const draft of [
      null,
      { residential: rate(), commercial: rate(), industrial: rate() },
    ]) {
      const rates = draft ?? core.taxes.getRates();
      app.renderTaxScenario(rates, draft !== null);
      const { inner } = parts["[data-tax-scenario-summary]"];
      same("taxes", inner, city.taxPreview(draft) ?? "");
    }
  });
}

/** What the game tells by itself, and what the page shows of some lines. */
function compareStatus(name, core, city, random) {
  withApp(core, (app, parts) => {
    app.activeAlertKeys = new Set();
    app.notification = { classList: { contains: () => false } };
    const alerts = [];
    while (app.message !== null) {
      app.message = null;
      app.renderServiceAlerts();
      if (app.message) alerts.push(app.message);
    }
    const keys = [...app.activeAlertKeys];
    const since = Math.max(0, core.clock.tick - random.nextInt(400));
    app.lastAnnouncedCrashTick = since;
    app.announceCrashes();
    const crash = app.message && [app.lastAnnouncedCrashTick, app.message];
    assertSame(
      `${name} alerts`,
      { alerts: alerts.map((text, index) => [keys[index], text]), crash },
      city.alerts(since),
    );

    app.root = { querySelector: app.required };
    const ids = core.transit.listLines().map(({ id }) => id);
    for (const id of ["", ...ids].filter((id) => !id || !random.nextInt(3))) {
      app.required("[data-transit-line]").value = id;
      app.renderTransitPanel();
      const part = (what) => parts[`[data-transit-${what}]`];
      const isOn = (it) => String(it !== false);
      const shown = [
        part("summary").innerHTML,
        part("line").innerHTML,
        part("vehicle").innerHTML,
        part("origin").innerHTML,
        part("origin").value,
        part("destination").value,
        part("append-stop").innerHTML,
        String(part("append-stop").disabled === false),
        part("remove-stop").innerHTML,
        String(part("origin").disabled === false),
        parts["#transit-route-help"].textContent,
        part("headway").value,
        part("fare").value,
        part("fleet").value,
        isOn(part("enabled").checked),
      ];
      const inRust = city.lineForm(Number(id.split(":")[1] ?? 0));
      assertSame(`${name} line ${id}`, shown, inRust.split("\n"));
    }
  });
}

/** Uses a tool from a cell in the game and in Rust. */
function useTool(name, core, city, random, x, y) {
  const { width, height } = core.terrain;
  const tool = TOOLS[random.nextInt(TOOLS.length)];
  const end = {
    x: Math.min(width - 1, Math.max(0, x + random.nextInt(9) - 4)),
    y: Math.min(height - 1, Math.max(0, y + random.nextInt(9) - 4)),
  };
  const start = { x, y };
  const cells = [start, end].map((at) => at.y * width + at.x);
  return withApp(core, (app, parts) => {
    app.message = "";
    app.isRefused = false;
    app.tools = new ToolController();
    app.tools.setTool(tool);
    app.renderTransitPanel = () => {};
    app.renderer = { canvas: { hasPointerCapture: () => false } };
    if (tool.startsWith("zone-")) {
      app.zoneDrag = { start, end, pointer: null };
      app.previewZone(end);
      const [painted, skipped] = city.zoneArea(tool, ...cells);
      assert.equal(
        parts["[data-tool-hint]"].textContent,
        `${painted} to zone, ${skipped} skipped. Enter to apply, Esc to cancel.`,
        name,
      );
      app.commitZone(end);
    } else if (tool.startsWith("road-")) {
      const path = [];
      for (let at = x; at !== end.x; at += Math.sign(end.x - x))
        path.push({ x: at, y });
      for (let at = y; at !== end.y; at += Math.sign(end.y - y))
        path.push({ x: end.x, y: at });
      path.push(end);
      const { ok, reason } = app.tools.applyPath(core, path);
      app.isRefused = !ok;
      app.message = ok ? `Built ${path.length} road cells.` : reason;
    } else app.applyCell(end);
    const inRust = city.useTool(tool, ...cells);
    assertSame(
      `${name} ${tool}`,
      { ok: !app.isRefused, message: app.message },
      inRust,
    );
    return { tool, ok: inRust.ok };
  });
}

/** Changes a line in the game and in Rust, sometimes in ways that are refused. */
function changeLine(name, core, city, random) {
  const pick = (list) => list[random.nextInt(list.length)];
  const panel = new TransitPanelController(core);
  const lines = core.transit.listLines().map(({ id }) => id);
  const stops = core.transit.listStops().map(({ id }) => id);
  const line = pick([...lines, ...lines, "transit-line:999"]);
  const stop = pick([...stops, ...stops, "transit-stop:999"]);
  const number = (id) => Number(id.split(":")[1]);
  const what = pick(["append", "remove", "settings", "settings"]);
  let inGame, inRust;
  if (what === "settings") {
    const settings = {
      headwayTicks: pick([20, 45, 80, 600, 19, 601, 45.5, NaN]),
      fare: pick([0, 1.1, 2.29, 20, 20.01, -1, 2.505, NaN]),
      fleetLimit: pick([0, 1, 3, 50, 51, -1, 1.5]),
      enabled: random.nextInt(3) > 0,
    };
    inGame = panel.applyLineConfig(line, settings);
    inRust = city.configureLine(number(line), settings);
  } else {
    const isKept = what === "append";
    inGame = isKept
      ? panel.appendStop(line, stop)
      : panel.removeStop(line, stop);
    inRust = city.changeLineStop(number(line), number(stop), isKept);
  }
  assert.equal(inRust, inGame.reason ?? "", `${name} line ${what}`);
  return { what, ok: inGame.ok };
}

/** What players can change about some cells. Returns how often there was something. */
function compareControls(name, core, city, random) {
  const { width, height } = core.terrain;
  const found = {};
  const pick = (list) => list[random.nextInt(list.length)];
  const cells = [
    ...core.services.listFacilities(),
    ...core.utilities.listFacilities(),
    ...core.transit.listStops(),
    ...core.economyDomain.trade.listGateways(),
  ].filter(() => random.nextInt(3) === 0);
  const roads = core.roads.list();
  for (let look = 0; look < 5; look++) {
    if (roads.length) cells.push(pick(roads));
    cells.push({ x: random.nextInt(width), y: random.nextInt(height) });
  }
  for (const { x, y } of cells) {
    const cell = y * width + x;
    const where = `${name} at ${x}, ${y}`;
    withApp(core, (app) => {
      app.tools = new ToolController();
      app.selected = { x, y };
      const quotes = inspectCell(core, x, y).renewals;
      const stop = core.transit.getStopAt(x, y);
      const parcel = app.tools.parcelIdAt(core, x, y);
      const binds = {
        renewals: () => quotes?.length && app.bindFacilityRenewals(quotes),
        landfill: () => app.bindLandfillDecommission(x, y),
        resurfacing: () => app.bindRoadMaintenance(),
        "road works": () => app.bindRoadWorksControls(),
        "left turns": () => app.bindPrivateCarTurnControls(),
        feeder: () => app.bindAlternatePowerIsolation(),
        "stop journey": () => stop && app.bindStopJourney(stop.id),
        "parcel journey": () => parcel && app.bindParcelJourney(parcel),
      };
      for (const control of CONTROLS) {
        app.inspector = new Drawn("div");
        binds[control]();
        const { inner } = app.inspector;
        if (inner) found[control] = (found[control] ?? 0) + 1;
        assertSame(
          `${where}, ${control}`,
          elements(inner),
          elements(city.control(control, cell)),
        );
        if (control !== "road works") continue;
        for (const row of app.inspector.children[0]?.children ?? []) {
          if (row.tag !== "div") continue;
          const [, , preview, outcome] = row.children;
          preview.listeners.click();
          const [, toX, toY] = /\((\d+), (\d+)\)/.exec(preview.textContent);
          assertSame(
            `${where}, closure to ${toX}, ${toY}`,
            outcome.textContent,
            city.closure(cell, Number(toY) * width + Number(toX)),
          );
        }
      }

      app.inspector = new Drawn("div");
      app.bindServiceDistricts({ x, y });
      const [page] = app.inspector.children;
      if (!page) {
        assertSame(`${where}, districts`, "", city.districtPage(cell));
        return;
      }
      page.open = true;
      page.listeners.toggle();
      const same = (what, ...shown) =>
        assertSame(
          `${where}, ${what}`,
          elements(page.html),
          elements(city.districtPage(cell, ...shown)),
        );
      same("districts");
      const inside = [...page.all()];
      const select = inside.find(({ tag }) => tag === "select");
      const shown = random.nextInt(select.children.length);
      select.value = select.children[shown].value;
      select.listeners.change();
      const citywide = inside.find(({ tag }) => tag === "input");
      citywide.checked = random.nextInt(2) === 1;
      citywide.listeners.change();
      same("another district", shown, citywide.checked !== false);
      if (page.html.includes("<li>"))
        found.procurement = (found.procurement ?? 0) + 1;
    });
  }
  return found;
}

/**
 * Who wants to build in some cells, and the loans of those who live there. Accepts some
 * cheaper loans. Returns how many of each there were.
 */
function compareProperties(name, core, city, random) {
  const { width, height } = core.terrain;
  const found = { bids: 0, offers: 0, loans: 0 };
  const buildings = core.buildings.list();
  const cells = [];
  for (let look = 0; look < 8; look++) {
    cells.push(random.nextInt(width * height));
    if (!buildings.length) continue;
    const { x, y } = buildings[random.nextInt(buildings.length)];
    cells.push(y * width + x);
  }
  const tools = new ToolController();
  for (const cell of cells) {
    const at = { x: cell % width, y: Math.floor(cell / width) };
    const where = `${name} at ${at.x}, ${at.y}`;
    withApp(core, (app) => {
      const parcel = tools.parcelIdAt(core, at.x, at.y);
      app.bindDevelopmentAuction(at, parcel ?? undefined);
      const [auction] = app.inspector.children;
      auction.open = true;
      auction.listeners.toggle();
      // The game forgets its last auction when it takes back an edit.
      const isKnown = core.developerMarket.auctionTick !== null;
      const inRust = city.auction(cell, parcel);
      if (isKnown || !inRust.includes("Last auction")) {
        if (auction.html.includes("<li>")) found.bids += 1;
        assertSame(
          `${where}, auction`,
          elements(auction.html),
          elements(inRust),
        );
      }

      app.inspector = new Drawn("div");
      app.bindMortgageRefinancing(at);
      const [loans] = app.inspector.children;
      if (!loans) {
        assertSame(`${where}, loans`, "", city.loans(cell, 0));
        return;
      }
      loans.open = true;
      loans.listeners.toggle();
      const pages = Number(/Page 1 of (\d+)/.exec(loans.html)[1]);
      for (let page = 0; page < pages; page++) {
        if (page) loans.buttons().at(-1).listeners.click();
        assertSame(
          `${where}, loans, page ${page}`,
          elements(loans.html),
          elements(city.loans(cell, page)),
        );
        found.loans += 1;
      }
      const { quotes } = core.mortgageRefinancePageAt(at.x, at.y, 0, true);
      const offers = quotes.flatMap((it, index) => (it.eligible ? index : []));
      if (offers.length === 0 || random.nextInt(3)) return;
      const position = offers[random.nextInt(offers.length)];
      const { ok } = core.refinanceMortgageAt(at.x, at.y, quotes[position]);
      assert.ok(ok, `${where}, the offer stands`);
      assert.equal(city.replaceLoan(cell, 0, position), "", where);
      found.offers += 1;
    });
  }
  return found;
}

/** Just enough of a page to use the game's own forms without a browser. */
function openForm(install, core) {
  const made = [];
  const element = () => {
    const parts = {};
    const it = {
      childNodes: [],
      listeners: {},
      addEventListener: (type, listener) => (it.listeners[type] = listener),
      after() {},
      hasChildNodes: () => it.childNodes.length > 0,
      querySelector: (name) => (parts[name] ??= element()),
      replaceChildren: (...children) => (it.childNodes = children),
    };
    return it;
  };
  const page = element();
  page.querySelector('[data-testid="climate-scenario-toggle"]').parentElement =
    element();
  const { document: hadDocument, FormData: hadFormData } = globalThis;
  globalThis.document = {
    createElement() {
      made.push(element());
      return made.at(-1);
    },
  };
  install(
    page,
    () => core,
    () => null,
  );
  const [section] = made;
  return {
    /** The lines that a player sees after they send this. */
    send(values, result) {
      globalThis.FormData = class {
        get = (name) => String(values[name]);
      };
      const { submit } = section.querySelector("form").listeners;
      submit({ preventDefault() {} });
      const { childNodes } = section.querySelector(`[data-testid="${result}"]`);
      return childNodes.map(({ textContent }) => textContent);
    },
    close() {
      globalThis.document = hadDocument;
      globalThis.FormData = hadFormData;
    },
  };
}

/** What a view shows, the way that Rust writes it. */
function gameOverlay(core, view) {
  const [kind, mode] = view.split(" ");
  const at = ({ x, y }) => `${x},${y}`;
  const along = (edges) =>
    [...edges.slice(0, 1).map((id) => id.split(">")[0]), ...edges]
      .map((id, index) => (index ? id.split(">")[1] : id))
      .map((node) => node.match(/\d+,\d+$/)[0])
      .join(" ");
  const { legend, ...marks } = {
    traffic: () =>
      mapTrafficOverlay(
        core.transportationGraph,
        core.traffic.edgeMetrics,
        core.trafficSnapshot,
        mode,
      ),
    service: () => mapServiceOverlay(core, mode),
    transit: () => mapTransitOverlay(core, mode),
    economy: () => mapEconomyOverlay(core, mode),
    housing: () => mapLandHousingOverlay(core, mode),
  }[kind]();
  const row = (place, { value, label }) => `${place}\t${value}\t${label}`;
  const rows = [
    ...(marks.edges ?? []).map((it) => row(along([it.edgeId]), it)),
    ...(marks.cells ?? []).map((it) => row(at(it), it)),
    ...(marks.routes ?? []).map((it) =>
      row(it.edgeIds ? along(it.edgeIds) : it.lineId, it),
    ),
    ...(marks.gateways ?? []).map((it) => row(at(it), it)),
    ...(marks.stops ?? []).map((it) => {
      const roads = it.accessNodes;
      return row(roads ? `${at(it)} / ${roads.map(at).join(" ")}` : at(it), it);
    }),
  ];
  return [legend, ...rows].join("\n").split("\n");
}

/** What maps show, what warming and storms would do, and changes between lines. */
function compareForecasts(name, core, city, random) {
  const pick = (list) => list[random.nextInt(list.length)];
  const { width, height } = core.terrain;
  const buildings = core.buildings.list();
  const place = () =>
    buildings.length && random.nextInt(2)
      ? pick(buildings)
      : { x: random.nextInt(width + 1), y: random.nextInt(height + 1) };
  const climate = openForm(installClimateScenarioPreview, core);
  for (let time = 0; time < 3; time++) {
    const { x, y } = place();
    const horizon = pick([0, 10, 25, 50]);
    const scenario = pick(["baseline", "moderate", "high"]);
    assertSame(
      `${name} warming at ${x}, ${y}`,
      climate.send({ x, y, horizon, scenario }, "climate-scenario-result"),
      city.warming(x, y, horizon, scenario),
    );
  }
  climate.close();
  for (const view of OVERLAYS)
    assertSame(`${name} ${view}`, gameOverlay(core, view), city.overlay(view));
  const storm = openForm(installStormSurfacePreview, core);
  for (let time = 0; time < 2; time++) {
    const { x, y } = place();
    const test = {
      rain: pick([0, 50, 120, 300, 301]),
      hours: pick([1, 2, 24, 0.5]),
      cover: pick([0, 35, 100]),
    };
    assertSame(
      `${name} storm at ${x}, ${y}`,
      storm.send({ x, y, ...test }, "storm-surface-result"),
      city.storm(x, y, test),
    );
  }
  storm.close();
  for (const { id } of core.transit.listStops())
    assertSame(
      `${name} transfers at ${id}`,
      intermodalTransferText(core, id),
      city.transfers(id),
    );
}

/** Journeys between some stops and between some parcels. */
function compareJourneys(name, core, city, random) {
  const pick = (list) => list[random.nextInt(list.length)];
  // The game may keep a map of all journeys after streets were closed.
  core.mobility.previewGraph.sourceRoadRevision = -1;
  core.mobility.parcelPreviewGraph.sourceRoadRevision = -1;
  const stops = core.transit.listStops().map(({ id }) => id);
  const parcels = core.cadastre.listParcels().map(({ id }) => id);
  const kinds = new Set();
  for (let journey = 0; journey < 6; journey++) {
    if (stops.length) {
      const [from, to] = [pick(stops), pick(stops)];
      for (const isGentle of [false, true]) {
        const shown = inspectStopJourney(core, from, to, isGentle);
        kinds.add(shown[0].split(":")[0]);
        assertSame(
          `${name} journey ${from} to ${to}, ${isGentle}`,
          shown,
          city.stopJourney(from, to, isGentle),
        );
      }
    }
    if (parcels.length) {
      const [from, to] = [pick(parcels), pick(parcels)];
      const shown = inspectParcelJourney(core, from, to);
      kinds.add(shown[0].split(":")[0]);
      if (shown.some((line) => line.startsWith("Board"))) kinds.add("ride");
      assertSame(
        `${name} journey ${from} to ${to}`,
        shown,
        city.parcelJourney(from, to),
      );
    }
  }
  return kinds;
}

const SAVED_TOWNS = 60;

/** The save of a city, with the lines that never ran, as Rust writes it. */
function wholeSave(core) {
  const save = JSON.parse(JSON.stringify(serializeCore(core)));
  // Until a line first runs, the game does not save that it never did.
  const { operations, fleet } = savedTransit(core);
  save.transit.mobility.operations = operations;
  save.transitFleet = fleet;
  return save;
}

/** What Rust writes right after it has loaded a save, also an old one. */
function compareWrittenSaves() {
  let saves = 0;
  const random = new SeededRandom(4_402);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < SAVED_TOWNS; town++) {
    let core;
    if (town % 4 === 0) {
      const size = { width: 14, height: 11 };
      const ground = TerrainGrid.generate(size.width, size.height, town);
      core = new SimulationCore({
        terrain: ground,
        seed: town,
        startingFunds: 1e7,
      });
      for (let road = 0; road < 9; road++)
        core.buildRoad(randomPath(random, size), pick(["local", "arterial"]));
      for (const zone of ["residential", "commercial", "industrial"])
        core.paintZone(randomPath(random, size), zone);
    } else {
      const towns = [townWithLines, townWithBusinesses, townWithServices];
      core = towns[(town % 4) - 1](random, town);
    }
    for (const type of ["power", "water", "landfill"])
      for (const { x, y } of core.roads.list())
        if (core.placeUtility(type, x, y + 1).ok) break;
    core.clock.setSpeed(pick([0, 1, 2, 4]));
    for (const { id } of core.cadastre.listParcels())
      if (random.nextInt(4) === 0) {
        const overlays = pick([[], ["b", "a", "b"]]);
        core.zoning.assignParcel(id, "R2", overlays);
        count("parcel rules");
      }
    for (const { x, y } of core.roads.list())
      if (random.nextInt(4) === 0) {
        const streets = core.transportation3R;
        const timing = randomTiming(random);
        const { ok } = streets.setJunctionSignalTiming(`n:${x},${y}`, timing);
        count("timed signals", Number(ok));
      }
    if (random.nextInt(2)) {
      core.world.runDesignStorm(pick(STORMS));
      count("floods");
    }
    core.step(random.nextInt(140));
    for (const { x, y } of core.roads.list()) {
      if (random.nextInt(6) === 0) core.setCurbRegulationAt(x, y, "permit");
      const turns = core.privateCarLeftTurnsAt(x, y);
      for (const { id } of turns)
        if (random.nextInt(4) === 0)
          count(
            "banned turns",
            Number(core.setPrivateCarLeftTurnAt(x, y, id, true).ok),
          );
    }
    if (random.nextInt(2)) core.step(1);
    for (const write of [
      serializeCore,
      serializeCoreV9,
      serializeCoreV11,
      serializeCoreV14,
      serializeCoreV21,
      serializeCoreV24,
      serializeCoreV28,
    ]) {
      const name = `written ${town}, ${write.name}`;
      const save = structuredClone(write(core));
      // Before V10, only their trips say which way those go who wait.
      if (write === serializeCoreV9)
        for (const { entries } of Object.values(save.intersections).flat())
          for (const entry of entries) {
            // Few are let through just when a city is saved.
            if (random.nextInt(2))
              Object.assign(entry, { released: true, travelerWeight: 0 });
            const state = entry.released ? "released" : "waiting";
            count(`${state} before V10`);
          }
      if (save.saveVersion < 22) forgetConstructionDebts(save);
      const text = JSON.stringify(save);
      const city = engine.loadCity(text);
      const written = city.save();
      const expected = wholeSave(hydrateCore(JSON.parse(text)));
      // Before V10, the game only counts from the next tick.
      expected.transportation3R.incidents.currentTick = core.clock.tick;
      assertSame(name, expected, written);
      const loaded = hydrateCore(JSON.parse(text));
      comparePanels(name, loaded, city);
      compareInspector(name, loaded, city);
      const routes = new SeededRandom(saves + 1);
      compareForecasts(name, loaded, city, routes);
      for (const kind of compareJourneys(name, loaded, city, routes))
        count(`journey ${kind}`);
      const again = hydrateCore(structuredClone(written));
      assertSame(`${name} again`, wholeSave(again), written);
      compareBudget(name, loaded, city, routes);
      compareStatus(name, loaded, city, routes);
      const found = {
        ...compareControls(name, loaded, city, routes),
        ...compareProperties(name, loaded, city, routes),
      };
      for (const [what, times] of Object.entries(found)) count(what, times);
      const changed = wholeSave(loaded);
      changed.transportation3R.incidents.currentTick = core.clock.tick;
      assertSame(`${name} with new loans`, changed, city.save());
      engine.freeCity(city);
      saves += 1;
    }
  }
  for (const what of [
    "timed signals",
    "floods",
    "parcel rules",
    "banned turns",
  ])
    assert.ok(happened.get(what) > 20, `${what} are covered`);
  for (const what of ["released before V10", "waiting before V10"])
    assert.ok(happened.has(what), `${what} is covered`);
  return `${saves} saves written`;
}

/**
 * What the game measures again when it takes back an edit: congestion, and the market for
 * homes. It also forgets the journeys on its map. Rust leaves all of them alone.
 */
function measured(core) {
  const { trafficSnapshot, traffic, mobility } = core;
  const { edgeMetrics } = traffic;
  const { traces } = mobility;
  const markets = [
    core.landHousingMarket,
    core.housingChoice,
    core.housingTenure,
    core.housingRelocation,
    core.redevelopmentPressure,
    core.redevelopmentExecution,
  ];
  const kept = markets.map(({ latest, latestCycle, state }) => ({
    latest,
    latestCycle,
    state,
  }));
  const { utilities, waterSupply, wastewater } = core;
  const { maintenanceTopology, latestPowerTopology } = utilities;
  const { meterTopology, lastPassValue: water } = waterSupply;
  const { lastPassValue: sewage } = wastewater;
  const layout = utilities.powerTopologyKey();
  return {
    restore() {
      core.trafficSnapshot = trafficSnapshot;
      mobility.traces = traces;
      traffic.edgeMetrics = edgeMetrics;
      const now = utilities.powerTopologyKey();
      const as = (then) => (then === layout ? now : null);
      utilities.maintenanceTopology = as(maintenanceTopology);
      utilities.latestPowerTopology = as(latestPowerTopology);
      waterSupply.lastPassValue = water;
      waterSupply.meterTopology = as(meterTopology);
      wastewater.lastPassValue = sewage;
      markets.forEach((market, at) => {
        for (const [part, value] of Object.entries(kept[at]))
          if (value !== undefined) market[part] = value;
      });
    },
  };
}

const PASS_A_ASSETS = new AssetRegistry(PASS_A_ASSET_MANIFEST);

/** What the game draws of a sprite, as `scene::text` of Rust has it. */
function spriteText(layer, command, width) {
  const { kind, ...how } = command.fallback;
  const name =
    kind === "road" ? "roadType" : kind === "terrain" ? "biome" : "style";
  const { [name]: which = how.color, height, radius } = how;
  const parts = [kind, which, height ?? radius];
  const { approach } = command;
  let ahead = "";
  if (approach) {
    const [x, y] = approach.node.slice(2).split(",").map(Number);
    ahead = `${y * width + x} ${approach.ticks} ${approach.heading}`;
  }
  return [
    layer,
    command.key,
    command.assetId,
    numberText(command.x),
    numberText(command.y),
    parts.filter((part) => part !== undefined).join(" "),
    command.queued ? "queued" : "",
    ahead,
  ];
}

const numberText = (value) => (Object.is(value, -0) ? "-0" : String(value));

/** The people that Rust knows of on a map that stays open. */
class Show {
  #admissions = new WeakMap();
  #seen;

  constructor(city) {
    this.#seen = city.openSights();
  }

  free() {
    this.#seen.free();
  }

  /** Compares all that is on the map, and returns what people do there. */
  compare(name, core, city, turn, ms) {
    const { width } = core.terrain;
    const assets = PASS_A_ASSETS;
    const vehicles = vehicleCommands(core, assets, turn);
    const layers = {
      ground: terrainCommands(core, assets, turn),
      road: roadCommands(core, turn),
      object: objectCommands(core, assets, turn),
      vehicle: vehicles,
    };
    const game = Object.entries(layers).flatMap(([layer, commands]) =>
      commands.map((command) => spriteText(layer, command, width)),
    );
    const { crashes, junctions } = core.transportation3R.transportMarkers();
    const pose = (what, id, { assetId, x, y, alpha = 1 }, ...more) =>
      game.push([
        what,
        `${id}`,
        assetId,
        ...[x, y, alpha].map(numberText),
        ...more.map(String),
      ]);
    const roads = core.roads.list();
    streetRoutes(roads, core.buildings.list(), crashes).forEach(
      (route, index) =>
        pose("stroll", index, streetPose(route, ms, turn), route.seed),
    );
    const { tick } = core.clock;
    const occupied = crossingTraffic(
      junctions.length ? vehicles : [],
      core.mobility.crossingNodes(tick),
    );
    const done = [];
    for (const trace of core.mobility.streetJourneys()) {
      let admissions = this.#admissions.get(trace);
      if (!admissions) this.#admissions.set(trace, (admissions = new Map()));
      const found = journeyPose(
        trace,
        tick,
        turn,
        (x, y) =>
          core.roads.has(x, y) &&
          !crashes.some((crash) => crash.x === x && crash.y === y),
        (x, y) => {
          const marker = junctions.find((it) => it.x === x && it.y === y);
          return marker?.control === "stop" ? "stop" : (marker?.timing ?? null);
        },
        admissions,
        occupied,
      );
      if (!found) continue;
      const { index, status } = found;
      pose("journey", trace.id.split(":")[1], found, index, status);
      done.push(`person ${status}`);
    }
    const rust = city.scene(this.#seen.at, turn, ms);
    assertSame(`${name} map turned ${turn}`, game, rust);
    return done;
  }
}

/** Pretends to be a browser as far as the renderer of the game needs one. */
function withPage(now, isStill, use) {
  const { window } = globalThis;
  const clock = performance.now;
  globalThis.window = { matchMedia: () => ({ matches: isStill }) };
  performance.now = () => now;
  try {
    return use();
  } finally {
    globalThis.window = window;
    performance.now = clock;
  }
}

/** The renderer of the game, which lists what it draws instead of drawing it. */
class GameMap {
  #renderer;
  #look = { matches: false };
  #screen = { width: 900, height: 600 };
  frames = 0;

  constructor(sheets) {
    const canvas = {
      addEventListener: () => {},
      getBoundingClientRect: () => ({ left: 0, top: 0, ...this.#screen }),
    };
    const { initialize } = GpuWorldRenderer.prototype;
    GpuWorldRenderer.prototype.initialize = async () => {};
    const renderer = withPage(0, false, () => new GpuWorldRenderer(canvas));
    GpuWorldRenderer.prototype.initialize = initialize;
    this.#renderer = renderer;
    renderer.reduceMotion = this.#look;
    const { application, atlases } = renderer;
    Object.defineProperty(application, "renderer", {
      value: { screen: this.#screen, render: () => this.frames++ },
    });
    // As in `initialize`, which cannot be waited for here.
    renderer.world.addChild(
      renderer.terrainBase,
      renderer.terrainLayer,
      renderer.zoningLayer,
      renderer.roadSprites.container,
      renderer.roadLayer,
      renderer.lotSprites.container,
      renderer.shadowSprites.container,
      renderer.shadowLayer,
      renderer.objectSprites.container,
      renderer.frontStreetLayer,
      renderer.vehicleSprites.container,
      renderer.vehicleLayer,
      renderer.brakeLayer,
      renderer.serviceLightLayer,
      renderer.journeyLayer,
      renderer.analyticsLayer,
      renderer.stopAccessLayer,
    );
    const { world, parcelOutline, selectionLayer } = renderer;
    application.stage.addChild(world, parcelOutline, selectionLayer);
    renderer.initialized = true;
    for (const entry of PASS_A_ASSET_MANIFEST.entries) {
      if (!sheets.has(entry.atlasId)) continue;
      const texture = new Texture();
      texture.label = entry.assetId;
      const { width, height } = entry.sourceRect;
      const { x, y } = entry.anchor;
      const anchor = { x: x / width, y: y / height };
      atlases.textures.set(entry.assetId, { entry, texture, anchor });
    }
  }

  move(x, y) {
    this.#renderer.pan(x, y);
  }

  zoom(x, y, factor) {
    this.#renderer.zoomBy(factor, x, y);
  }

  rotate(isClockwise) {
    this.#renderer.rotate(isClockwise ? 1 : -1);
  }

  get canvas() {
    return this.#screen;
  }

  /** What is drawn next, as `frame_text` of Rust has it. */
  frame(core, wish) {
    const { width } = core.terrain;
    const at = (cell) => ({ x: cell % width, y: Math.floor(cell / width) });
    const [layer, mode] = wish.overlay?.split(" ") ?? [];
    const of = (it) => (it === layer ? mode : "none");
    const parcels = core.cadastre.listParcels();
    this.#look.matches = wish.isStill;
    const before = this.frames;
    withPage(wish.now, wish.isStill, () =>
      this.#renderer.draw(
        core,
        of("traffic"),
        wish.selected === undefined ? null : at(wish.selected),
        wish.path.map(at),
        of("service"),
        of("transit"),
        of("economy"),
        wish.parcel === undefined ? "none" : "cadastre",
        parcels[wish.parcel]?.id ?? null,
        wish.tickShare,
      ),
    );
    const { world, camera, application } = this.#renderer;
    const { x, y } = camera.panOffset;
    const head = [
      ...[x, y, camera.zoom].map(numberText),
      camera.quarterTurns,
      this.frames > before,
    ];
    const lines = [head.join(" ")];
    const outside = this.#outside();
    for (const child of application.stage.children)
      drawnParts(child, child === world ? "map" : "screen", lines, outside);
    return lines;
  }

  /** What the game keeps ready just outside the screen, where nobody sees it. */
  #outside() {
    const renderer = this.#renderer;
    const { roadSprites, lotSprites, shadowSprites, objectSprites } = renderer;
    const outside = new Set();
    for (const layer of [roadSprites, lotSprites, shadowSprites, objectSprites])
      for (const [key, { node, part, drawable }] of layer.items) {
        const { bounds, decorative } = drawable;
        const { zoom } = renderer.camera;
        const { view } = renderer;
        if (isRetainedDrawableVisible(bounds, view, zoom, decorative))
          assert.ok(node.visible, `${key} is on the screen`);
        else outside.add(node).add(part);
      }
    return outside;
  }
}

/** Adds what is in a part of the game's scene to the lines. */
function drawnParts(node, space, lines, outside) {
  if (!node.visible || outside.has(node)) return;
  if (node instanceof Graphics) {
    const { x, y } = node.position;
    const place = [space];
    if (space === "map") place.push(...[x, y, node.scale.x].map(numberText));
    for (const { action, data } of node.context.instructions)
      for (const outline of outlines(data.path)) {
        const { color, alpha, width, cap } = data.style;
        const hex = color.toString(16).padStart(6, "0");
        const paint = [action, hex, numberText(alpha)];
        if (action === "stroke") paint.push(numberText(width), cap);
        lines.push([...place, ...paint, outline].join(" "));
      }
  } else if (node instanceof ParticleContainer) {
    for (const { texture, x, y, tint } of node.particleChildren) {
      const place = [x, y].map(numberText).join(" ");
      const hex = tint.toString(16).padStart(6, "0");
      lines.push(`tile ${texture.label} ${place} ${hex}`);
    }
  } else if (node instanceof Sprite) {
    const place = [node.x, node.y, node.alpha].map(numberText).join(" ");
    lines.push(`picture ${node.texture.label} ${place}`);
  }
  for (const child of node.children) drawnParts(child, space, lines, outside);
}

/** Lines count as one outline, everything else on its own. */
function outlines(path) {
  const lines = [];
  const others = [];
  for (const { action, data } of path.instructions) {
    if (action === "moveTo") lines.push([data[0], data[1]]);
    else if (action === "lineTo") lines.at(-1).push(data[0], data[1]);
    else if (action === "poly") {
      const [x, y] = data[0];
      const isClosed = data[0].at(-2) === x && data[0].at(-1) === y;
      others.push(["poly", ...(isClosed ? data[0].slice(0, -2) : data[0])]);
    } else if (action === "circle")
      others.push(["ellipse", ...data.slice(0, 3), data[2]]);
    else if (action === "ellipse")
      others.push(["ellipse", ...data.slice(0, 4)]);
    else if (action === "rect") others.push(["rect", ...data.slice(0, 4)]);
    else throw new Error(`unknown outline: ${action}`);
  }
  const drawn = lines.filter((line) => line.length > 2);
  if (drawn.length) others.unshift(drawn.flatMap((line) => ["line", ...line]));
  return others.map((outline) => outline.map(outlineText).join(" "));
}

const outlineText = (it) => (typeof it === "string" ? it : numberText(it));

/** Rounds numbers, as the last digits depend on the order of additions. */
const roundLine = (line) =>
  line.replace(/-?\d+\.\d+(e-\d+)?|-0\b/g, (it) =>
    String(Number(Number(it).toFixed(6)) + 0),
  );

/** People in the same row are drawn in the order in which they got there in the game. */
function sortPeople(lines) {
  const isPerson = (line) => line?.startsWith("picture street_");
  const sorted = [];
  for (let start = 0; start < lines.length;) {
    let end = start + 1;
    if (isPerson(lines[start])) while (isPerson(lines[end])) end++;
    sorted.push(...lines.slice(start, end).sort());
    start = end;
  }
  return sorted;
}

/** What the map can show, or nothing. Homes are drawn elsewhere. */
const MAP_VIEWS = [
  undefined,
  ...OVERLAYS.filter(
    (view) => view !== "transit none" && !view.startsWith("housing"),
  ),
];

/** The map as players see it, in the game and in Rust, while they look around. */
class MapPair {
  #game;
  #rust;
  #random;
  #now = 0;
  #wish = {};
  #count;
  edits = 0;

  constructor(city, random, count) {
    this.#count = count;
    // Now and then, some pictures cannot be loaded.
    const isMissing = random.nextInt(4) === 0;
    const sheets = PASS_A_ASSET_MANIFEST.atlases.map((it) => it.atlasId);
    const loaded = sheets.map(() => !isMissing || random.nextInt(2) === 0);
    this.#game = new GameMap(new Set(sheets.filter((_, at) => loaded[at])));
    this.#rust = city.openMap();
    loaded.forEach((it, at) => it && this.#rust.loadSheet(at));
    this.#random = random;
  }

  free() {
    this.#rust.free();
  }

  #lookAround() {
    const random = this.#random;
    const { width, height } = this.#game.canvas;
    const [x, y] = [random.nextInt(width), random.nextInt(height)];
    const action = random.nextInt(8);
    if (action === 0) {
      const by = [random.nextInt(601) - 300, random.nextInt(601) - 300];
      this.#game.move(...by);
      this.#rust.move(...by);
    } else if (action === 1) {
      const factor = [0.8, 1.25, 1.6, 0.5][random.nextInt(4)];
      this.#game.zoom(x, y, factor);
      this.#rust.zoom(x, y, factor);
    } else if (action === 2) {
      const isClockwise = random.nextInt(2) === 0;
      this.#game.rotate(isClockwise);
      this.#rust.rotate(width / 2, height / 2, isClockwise);
    }
  }

  #change(core) {
    const random = this.#random;
    const cell = () => random.nextInt(core.terrain.width * core.terrain.height);
    const parcels = core.cadastre.listParcels().length;
    this.#wish = {
      overlay: MAP_VIEWS[random.nextInt(MAP_VIEWS.length)],
      parcel:
        random.nextInt(3) || !parcels ? undefined : random.nextInt(parcels),
      selected: random.nextInt(2) ? cell() : undefined,
      path: Array.from({ length: random.nextInt(3) }, cell),
      isStill: random.nextInt(8) === 0,
    };
  }

  /** Compares two frames, some milliseconds apart. */
  compare(name, core, city) {
    const random = this.#random;
    if (this.#wish.path) this.#lookAround();
    if (random.nextInt(4) === 0 || !this.#wish.path) this.#change(core);
    for (const part of ["first", "second"]) {
      this.#now += random.nextInt(60);
      const wish = {
        ...this.#wish,
        ...this.#game.canvas,
        speed: core.clock.speed,
        tickShare: random.nextInt(100) / 100,
        now: this.#now,
        edits: this.edits,
      };
      const [game, rust] = [
        this.#game.frame(core, wish),
        this.#rust.frame(wish),
      ];
      // The game sometimes draws the same again, and Rust only what is new.
      const wasDrawn = (lines) => {
        const head = lines[0].split(" ");
        const [isNew] = head.splice(4, 1);
        lines[0] = head.join(" ");
        return isNew;
      };
      const [gameDrew, rustDrew] = [wasDrawn(game), wasDrawn(rust)];
      if (gameDrew === "false")
        assertSame(`${name} ${part} frame is new`, gameDrew, rustDrew);
      this.#count("frame");
      this.#count(`map of ${wish.overlay}`);
      for (const kind of ["walk", "cycle", "vehicle", "crane"])
        if (game.some((line) => line.includes(kind)))
          this.#count(`map: ${kind}`);
      const inGame = sortPeople(game.map(roundLine));
      const inRust = sortPeople(rust.map(roundLine));
      // Thousands of lines are only easy to compare from the first one that differs.
      const at = inGame.findIndex((line, index) => line !== inRust[index]);
      if (at >= 0 || inGame.length !== inRust.length)
        assertSame(
          `${name} ${part} frame, from line ${at}`,
          inGame.slice(at).slice(0, 4),
          inRust.slice(at).slice(0, 4),
        );
    }
  }
}

/** All pictures are where the game takes them from. */
function comparePictures(city) {
  const show = city.openSights();
  const game = PASS_A_ASSET_MANIFEST.entries.map((entry) => [
    entry.assetId,
    entry.atlasId,
    `${entry.sourceRect.x}`,
    `${entry.sourceRect.y}`,
  ]);
  assertSame("pictures", game, city.pictures(show.at));
  show.free();
}

const WHOLE_TOWNS = 40;

/** Towns that live on their own, tick after tick, in the game's own order. */
function compareWholeTicks() {
  let ticks = 0;
  const random = new SeededRandom(8_461);
  const pick = (items) => items[random.nextInt(items.length)];
  const happened = new Map();
  const count = (what, times = 1) =>
    happened.set(what, (happened.get(what) ?? 0) + times);
  for (let town = 0; town < WHOLE_TOWNS; town++) {
    const preset = pick(["plain", "plain", ...WORLD_FORM_PRESETS]);
    let core =
      town % 4 === 1
        ? townWithLines(random, town)
        : town % 4 === 2
          ? townWithBusinesses(random, town)
          : townWithServices(random, town, town % 3 > 0, preset, 4);
    const { width, height } = core.terrain;
    let city;
    // Who has a home is also compared with right after the last load.
    let pinned;
    const housingNow = () =>
      captureHousingComparison(core.clock.tick, core.housingRelocationSnapshot);
    let show;
    let map;
    const load = () => {
      // Both go on from what Rust saved, where there is any.
      const text = JSON.stringify(city ? city.save() : serializeCore(core));
      core = hydrateCore(JSON.parse(text));
      if (city) engine.freeCity(city);
      city = engine.loadCity(text);
      show?.free();
      show = new Show(city);
      map?.free();
      map = new MapPair(city, new SeededRandom(town + 1), count);
      if (town === 0) comparePictures(city);
      pinned?.homes.free();
      pinned = { sample: housingNow(), homes: city.pinHousing() };
    };
    const compare = (name) => {
      core.pathfinding.cache.clear();
      compareBuildings(name, core, city);
      const save = JSON.parse(JSON.stringify(serializeCore(core)));
      const { personAccessibility } = core.mobilitySnapshot;
      const { treasury, population, housingState, cached } = save;
      const { households, householdLifeCycle } = save;
      assertSame(`${name} treasury`, treasury.balance, city.treasury().balance);
      assertSame(`${name} utilities`, savedUtilities(core), city.utilities());
      assertSame(`${name} services`, savedServices(core), city.services());
      assertSame(`${name} calls`, fieldServices(core), city.fieldServices());
      assertSame(`${name} economy`, economyReport(core), city.economyReport());
      assertSame(`${name} travel`, travelReport(core), city.travel());
      assertSame(`${name} transit`, savedTransit(core), city.transit());
      assertSame(`${name} cars`, core.traffic.snapshotState(), city.traffic());
      const { parking } = core.transportation3R;
      assertSame(`${name} parking`, parking.snapshot(), city.parking());
      assertSame(`${name} streets`, streetsReport(core), city.streets());
      assertSame(
        `${name} people`,
        { population, housingState, households, householdLifeCycle },
        city.people(),
      );
      const finances = city.finances(personAccessibility);
      const { utilities, garbage, demand, taxRevenue, economy } = cached;
      const known = {
        power: utilities.power.serviceRatio,
        water: utilities.water.serviceRatio,
        waste: garbage,
        demand,
        revenue: taxRevenue,
        settlement: economy,
        freightAccessibility: core.trafficSnapshot.jobAccessibility,
      };
      for (const [part, value] of Object.entries(known))
        assertSame(`${name} ${part}`, value, finances[part]);
      const { market } = city.projects(personAccessibility);
      assertSame(`${name} developers`, save.developmentMarket, market);
      const renewal = city.renewal();
      for (const use of renewal.highestBestUse) use.bestStrategy ??= "none";
      assertSame(`${name} renewal`, core.urbanFabricLive, renewal);
      compareProperty(name, save, city);
      assertSame(`${name} save`, wholeSave(core), city.save());
      comparePanels(name, core, city);
      compareInspector(name, core, city, 7);
      const routes = new SeededRandom(core.clock.tick);
      compareForecasts(name, core, city, routes);
      for (const kind of compareJourneys(name, core, city, routes))
        count(`journey ${kind}`);
      compareBudget(name, core, city, routes);
      compareStatus(name, core, city, routes);
      const { tick } = core.clock;
      for (const what of show.compare(name, core, city, tick % 4, tick * 617))
        count(what);
      const found = {
        ...compareControls(name, core, city, routes),
        ...compareProperties(name, core, city, routes),
      };
      for (const [what, times] of Object.entries(found)) count(what, times);
      assert.equal(
        pinned.homes.changes(),
        renderHousingComparison(pinned.sample, housingNow()),
        `${name} housing since the load`,
      );
    };
    const isKept = () => town % 5 === 0 || random.nextInt(3);
    core.buildings.restore(core.buildings.list().filter(isKept));
    /** Most often an empty cell beside a street. */
    const spot = () => {
      const cell = () => [random.nextInt(width), random.nextInt(height)];
      if (random.nextInt(6) === 0) return cell();
      const isTaken = (x, y) =>
        core.roads.has(x, y) ||
        core.zoning.get(x, y) ||
        core.buildings.getAt(x, y) ||
        core.isNonRoadOccupied(x, y);
      const free = core.roads.list().flatMap(({ x, y }) =>
        [
          [x + 1, y],
          [x - 1, y],
          [x, y + 1],
          [x, y - 1],
        ].filter(([x, y]) => core.terrain.inBounds(x, y) && !isTaken(x, y)),
      );
      return pick([...free, cell()]);
    };
    // The first two are most often where they can reach everyone.
    for (const type of ["power", "water", "power", "water", "landfill"])
      for (let tries = random.nextInt(9); tries > 0; tries--)
        if (core.placeUtility(type, ...spot()).ok) break;
    if (town % 2)
      for (const kind of Object.keys(SERVICE_DEFINITIONS))
        core.placeServiceFacility(kind, ...spot());
    const room = core.buildings.residentialCapacity();
    core.population.restore(Math.floor(room * pick([1, 0.5, 0.9, 0])));
    core.restoreHousingState();
    core.reconcileHouseholds();
    core.reconcileCanonicalBuildingProjection();
    if (town % 10 === 0) {
      const buildingsV2 = structuredClone(core.buildings.listV2());
      wearDown(random, { buildingsV2 });
      core.buildings.restoreV2(buildingsV2);
    }
    core.treasury.balance = pick([1e9, 1e5, 500]);
    load();
    compare(`whole ${town} loaded`);
    const start = core.population.population;
    const share = () => random.nextInt(1_000) / 999;
    /** Does the same in both, and returns whether that worked. */
    const both = (name, what, inGame, inRust) => {
      const ok = inGame.ok ?? true;
      assertSame(`${name} ${what} done`, ok, inRust.ok ?? true);
      count(ok ? what : `${what} refused`);
      return ok;
    };
    const edits = {
      tool: (name, x, y) => {
        const { tool, ok } = useTool(name, core, city, random, x, y);
        count(ok ? `tool ${tool}` : "tool refused");
        return ok;
      },
      line: (name) => {
        const { what, ok } = changeLine(name, core, city, random);
        count(ok ? `line ${what}` : "line refused");
        return ok;
      },
      build: (name, x, y) => {
        const path = random.nextInt(3)
          ? [{ x, y }]
          : randomPath(random, core.terrain);
        const kind = pick(["local", "collector", "arterial"]);
        const built = core.buildRoad(path, kind);
        return both(name, "road", built, city.buildRoad(path, kind));
      },
      clear: (name) => {
        const places = pick([core.roads, core.buildings, core.zoning]);
        const { x, y } = pick([...places.list(), { x: 0, y: 0 }]);
        const cleared = core.bulldozeAt(x, y);
        const kind = `clear ${cleared.kind}`;
        return both(name, kind, cleared, city.tearDown(x, y));
      },
      zone: (name, x, y) => {
        const zone = pick(["residential", "commercial", "industrial"]);
        const cells = [0, 1, 2, 3, 4].map((step) => ({ x: x + step, y }));
        const { painted } = core.paintZone(cells, zone);
        const zoned = city.paintZone(cells, zone).painted;
        return both(name, "zone", { ok: painted > 0 }, { ok: zoned > 0 });
      },
      utility: (name, x, y) => {
        const kind = pick(["power", "water", "landfill"]);
        const placed = core.placeUtility(kind, x, y);
        return both(name, "utility", placed, city.placeUtility(kind, x, y));
      },
      service: (name, x, y) => {
        const kind = pick(Object.keys(SERVICE_DEFINITIONS));
        const placed = core.placeServiceFacility(kind, x, y);
        return both(name, "service", placed, city.placeService(kind, x, y));
      },
      stop: (name, x, y) => {
        const kind = pick(["surface_stop", "metro_station"]);
        const placed = core.transit.placeStop(kind, x, y, core.treasury);
        return both(name, "stop", placed, city.placeStop(kind, x, y));
      },
      taxes: (name) => {
        const rate = () => pick([0, 0.05, 0.1, share() / 4]);
        const rates = {
          residential: rate(),
          commercial: rate(),
          industrial: rate(),
        };
        core.taxes.restoreRates(rates);
        return both(name, "taxes", {}, city.setTaxes(rates) ?? {});
      },
      policy: (name) => {
        const policy = {
          densityBonus: random.nextInt(2),
          affordableHousingShare: pick([0, share() * 0.3]),
          developmentFeeRate: pick([0, share() * 0.2]),
          permittingCostReduction: share() * 0.5,
          redevelopmentAffordableFloor: 0.75 + share() * 0.25,
          lowerIncomeRelocationProtection: 0.5 + share() * 0.5,
        };
        core.setDevelopmentPolicy(policy);
        return both(name, "policy", {}, city.changePolicy(policy) ?? {});
      },
      funding: (name) => {
        const department = pick(DEPARTMENTS);
        const percent = pick([50, 80, 100, 150]);
        core.setServiceFunding(department, percent);
        city.setFunding(department, percent);
        return both(name, "funding", {}, {});
      },
      works: (name) => {
        const { x, y } = pick([...core.roads.list(), { x: 0, y: 0 }]);
        const [link] = core.roadWorksAt(x, y);
        if (!link) return true;
        const ticks = link.endTick ? null : 10 + random.nextInt(111);
        const set = core.setRoadWorksAt(x, y, link.segmentId, ticks);
        return both(
          name,
          "works",
          set,
          city.setRoadWorks({ x, y }, link, ticks),
        );
      },
      dig: (name) => {
        // Most odd drafts are refused, so half of them are ones that a town can pay for.
        const draft = random.nextInt(2)
          ? earthworksDraft(random)
          : {
              operation: pick(["raise", "raise", "lower", "level"]),
              amountMeters: pick(["1", "0.25", "0.05"]),
              radius: pick(["0", "1"]),
            };
        // Towns are full, so it takes a few tries to find room.
        let [x, y, request, quote] = [];
        for (let tries = 0; tries < 60 && !quote?.affordable; tries++) {
          [x, y] = [random.nextInt(width), random.nextInt(height)];
          request = parseTerrainSculptRequest(x, y, draft);
          if (!request) return true;
          quote = core.quoteTerrainSculpt(request);
        }
        const dug = core.sculptTerrain(request, quote);
        const inRust = city.sculpt(x, y, draft);
        assertSame(`${name} dig`, dug.reason, inRust.reason);
        return both(name, "earthworks", dug, inRust);
      },
      load: (name) => {
        load();
        return both(name, "load", {}, {});
      },
    };
    const isQuiet = town % 4 === 3;
    // Land changes hands and buildings are renovated only once in 250 ticks.
    const end = town % 10 ? 500 : 2_500;
    ticks += end;
    for (let tick = 1; tick <= end; tick++) {
      const name = `whole ${town}, tick ${tick}`;
      // The game may reuse a route for up to ten ticks after streets have changed.
      core.pathfinding.cache.clear();
      if (!isQuiet && random.nextInt(12) === 0) {
        const edit = pick(Object.keys(edits));
        const before = measured(core);
        const ok = edits[edit](name, ...spot());
        map.edits++;
        if (!ok) before.restore();
        if (ok) compare(`${name} ${edit}`);
        core.pathfinding.cache.clear();
      }
      core.step(1);
      city.step();
      if (tick % 20 < 3) map.compare(name, core, city);
      if (tick % 50 === 0 || random.nextInt(25) === 0) compare(name);
    }
    const { homesSold, leasesSigned } = serializeCore(core).propertyMarkets;
    count("homes sold", homesSold);
    count("homes let", leasesSigned);
    const live = core.urbanFabricLive;
    count("trips", core.tripGeneration.getNextTripId());
    count("calls", core.serviceDispatch.getNextJobId());
    count("crashes", streetsReport(core).incidents.incidents.length);
    count("renovated", live.renovationsCompleted);
    count("grew", core.population.population > start ? 1 : 0);
    pinned.homes.free();
    engine.freeCity(city);
    show.free();
    map.free();
  }
  for (const what of [
    "road",
    "zone",
    "clear road",
    "clear building",
    "clear zone",
    "utility",
    "service",
    "stop",
    "taxes",
    "policy",
    "funding",
    "works",
    "earthworks",
    "load",
    "crashes",
    "homes sold",
    "homes let",
    "renovated",
    "grew",
  ])
    assert.ok(happened.get(what) > 5, `${what} is covered`);
  for (const what of [...CONTROLS, "procurement", "bids", "loans", "offers"])
    assert.ok(happened.get(what) > 0, `${what} are covered`);
  const maps = MAP_VIEWS.map((view) => `map of ${view}`);
  for (const what of [...maps, "map: walk", "map: cycle", "map: vehicle"])
    assert.ok(happened.get(what) > 20, `${what} is covered`);
  return `${happened.get("frame")} pictures of the map, ${ticks} whole ticks in ${WHOLE_TOWNS} towns`;
}

const cities = compareSavedCities();
const written = compareWrittenSaves();
const imports = compareImports();
const newCities = compareNewCities();
const asked = compareSurveys();
const earthworks = compareEarthworks();
const land = compareLandEdits();
const sites = compareBuildingSites();
const utilities = compareUtilities();
const services = compareServices();
const streets = compareStreets();
const junctions = compareJunctions();
const traffic = compareTraffic();
const coverage = compareCoverage();
const calls = compareCalls();
const closings = compareClosings();
const people = comparePeople();
const economy = compareEconomy();
const finances = compareFinances();
const builders = compareBuilders();
const renewal = compareRenewal();
const parking = compareParking();
const transit = compareTransit();
const travel = compareTravel();
const obstructions = compareObstructions();
const wholeTicks = compareWholeTicks();
const brokenSaves =
  compareBrokenSaves() +
  compareBrokenCalls() +
  compareBrokenPeople() +
  compareBrokenEconomy() +
  compareBrokenFinances() +
  compareBrokenDevelopers() +
  compareBrokenProperty() +
  compareBrokenTransit() +
  compareBrokenTravel() +
  compareBrokenObstructions() +
  compareBrokenParking();
const districts = compareDistricts(1500);
const rejected = compareRejections();

// The cases above only prove something if they reach every branch.
assert.equal(seen.soils.size, SOILS.length, "every soil is covered");
assert.ok(seen.water > 0 && seen.overbank > 0 && seen.exported > 0);
console.log(
  `Parity passed: ${seen.worlds} worlds, ${cities}, ${written}, ${imports}, ${newCities}, ${earthworks}, ${land}, ${sites}, ${utilities}, ${services}, ${streets}, ${junctions}, ${traffic}, ${coverage}, ${calls}, ${closings}, ${people}, ${economy}, ${finances}, ${builders}, ${renewal}, ${parking}, ${transit}, ${travel}, ${obstructions}, ${wholeTicks}, ${asked} questions about cells, ${districts}, ${seen.comparisons} storms and ${seen.values} values identical, ${rejected + brokenSaves} bad inputs rejected by both.`,
);
