// World-foundation fixture sections (geometry, terrain, hydrology).
//
// Every section records the inputs it feeds to the TypeScript implementation
// together with the outputs, so the native suites replay identical inputs.

import { RandomStreamRegistry } from "../../../src/simulation/kernel/RandomStreamRegistry.ts";
import {
  WORLD_FORM_PRESETS,
  resolveWorldGenerationConfig,
} from "../../../src/world/generation/WorldGenerationConfig.ts";
import { GeometryIndex } from "../../../src/world/geometry/GeometryIndex.ts";
import { SeededRandom } from "../../../src/simulation/core/SeededRandom.ts";
import { generateAdministrativeHierarchy } from "../../../src/world/geography/AdministrativeBoundaryGenerator.ts";
import { GeographyHierarchy } from "../../../src/world/geography/GeographyHierarchy.ts";
import { resolveDepressions } from "../../../src/world/hydrology/DepressionResolver.ts";
import { DrainageGraph } from "../../../src/world/hydrology/DrainageGraph.ts";
import { FloodModel } from "../../../src/world/hydrology/FloodModel.ts";
import { HydrologyModel } from "../../../src/world/hydrology/HydrologyModel.ts";
import {
  generatedLegacyTerrain,
  physicalTerrainFromLegacy,
  snapshotLegacyTerrain,
} from "../../../src/world/terrain/LegacyTerrainAdapter.ts";
import {
  SOIL_PROPERTIES,
  calculateLandPreparationMultiplier,
} from "../../../src/world/terrain/SoilModel.ts";
import { TerrainField } from "../../../src/world/terrain/TerrainField.ts";
import { generatePhysicalTerrain } from "../../../src/world/terrain/TerrainGenerator.ts";
import { TerrainGrid } from "../../../src/world/terrain/TerrainGrid.ts";
import {
  frontageOverlapLength,
  normalizePolygon,
  pointInPolygon,
  polygonArea,
  polygonBounds,
  polygonCentroid,
  polygonIntersectsBounds,
  polygonPerimeter,
  polygonSignedArea,
} from "../../../src/world/geometry/PolygonMath.ts";
import {
  nearestPointOnSegment,
  pointOnSegment,
  polylineLength,
  segmentsIntersect,
} from "../../../src/world/geometry/SegmentMath.ts";

const round = (value, digits) => Number(value.toFixed(digits));

function attempt(fn, captureError) {
  try {
    return { value: fn() };
  } catch {
    return { error: captureError(fn) };
  }
}

// ---------------------------------------------------------------------------
// W001 geometry

function randomPoint(random, span = 20) {
  // Mix of grid-aligned and arbitrary coordinates to exercise epsilon paths.
  if (random() < 0.4)
    return { x: Math.floor(random() * span), y: Math.floor(random() * span) };
  return {
    x: round((random() - 0.25) * span, 6),
    y: round((random() - 0.25) * span, 6),
  };
}

function starPolygon(random, center, radius, count) {
  const points = [];
  for (let index = 0; index < count; index++) {
    const angle = (index / count) * Math.PI * 2 + random() * 0.3;
    const r = radius * (0.5 + random() * 0.5);
    points.push({
      x: round(center.x + Math.cos(angle) * r, 6),
      y: round(center.y + Math.sin(angle) * r, 6),
    });
  }
  return random() < 0.5 ? points : points.reverse();
}

function buildSegmentCases(random) {
  const cases = [];
  for (let index = 0; index < 400; index++) {
    const a = randomPoint(random);
    const b = random() < 0.1 ? { ...a } : randomPoint(random);
    let c;
    let d;
    const mode = random();
    if (mode < 0.25) {
      // Collinear / touching configurations.
      const t = Math.floor(random() * 5) / 4;
      c = { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
      d = randomPoint(random);
    } else if (mode < 0.4) {
      c = { ...b };
      d = randomPoint(random);
    } else {
      c = randomPoint(random);
      d = randomPoint(random);
    }
    const point =
      random() < 0.3
        ? { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }
        : randomPoint(random);
    cases.push({
      a,
      b,
      c,
      d,
      point,
      pointOnSegment: pointOnSegment(point, { a, b }),
      segmentsIntersect: segmentsIntersect({ a, b }, { a: c, b: d }),
      nearest: nearestPointOnSegment(point, { a, b }),
      polylineLength: polylineLength({ points: [a, b, c, d] }),
    });
  }
  return cases;
}

function buildPolygonCases(random, captureError) {
  const inputs = [
    [
      { x: 0, y: 0 },
      { x: 4, y: 0 },
      { x: 4, y: 3 },
      { x: 0, y: 3 },
      { x: 0, y: 0 },
    ],
    [
      { x: 0, y: 0 },
      { x: 0, y: 3 },
      { x: 4, y: 3 },
      { x: 4, y: 0 },
    ],
    [
      { x: 0, y: 0 },
      { x: 2, y: 2 },
      { x: 0, y: 2 },
      { x: 2, y: 0 },
    ],
    [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
      { x: 2, y: 2 },
    ],
    [
      { x: 0, y: 0 },
      { x: 1, y: 0 },
    ],
    [
      { x: 0, y: 0 },
      { x: 1, y: 0 },
      { x: 1, y: 1 },
      { x: 1, y: 0 },
    ],
    [
      { x: 0, y: 0 },
      { x: 5, y: 0 },
      { x: 5, y: 5 },
      { x: 2.5, y: 2 },
      { x: 0, y: 5 },
    ],
  ];
  for (let index = 0; index < 60; index++) {
    inputs.push(
      starPolygon(
        random,
        randomPoint(random),
        2 + random() * 6,
        3 + Math.floor(random() * 6),
      ),
    );
  }
  for (let index = 0; index < 20; index++) {
    inputs.push([
      randomPoint(random, 8),
      randomPoint(random, 8),
      randomPoint(random, 8),
      randomPoint(random, 8),
    ]);
  }
  return inputs.map((input) => {
    const normalized = attempt(() => normalizePolygon(input), captureError);
    if (normalized.error) return { input, error: normalized.error };
    const polygon = normalized.value;
    const bounds = polygonBounds(polygon);
    const probes = [
      ...polygon.points,
      {
        x: (bounds.minX + bounds.maxX) / 2,
        y: (bounds.minY + bounds.maxY) / 2,
      },
    ];
    for (let index = 0; index < 12; index++) {
      probes.push({
        x: round(
          bounds.minX - 1 + random() * (bounds.maxX - bounds.minX + 2),
          4,
        ),
        y: round(
          bounds.minY - 1 + random() * (bounds.maxY - bounds.minY + 2),
          4,
        ),
      });
    }
    const a = polygon.points[0];
    const b = polygon.points[1];
    probes.push({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
    const boxes = [];
    for (let index = 0; index < 8; index++) {
      const corner = {
        x: bounds.minX - 2 + random() * (bounds.maxX - bounds.minX + 4),
        y: bounds.minY - 2 + random() * (bounds.maxY - bounds.minY + 4),
      };
      boxes.push({
        minX: round(corner.x, 4),
        minY: round(corner.y, 4),
        maxX: round(corner.x + random() * 3, 4),
        maxY: round(corner.y + random() * 3, 4),
      });
    }
    boxes.push({
      minX: bounds.maxX,
      minY: bounds.minY,
      maxX: bounds.maxX + 1,
      maxY: bounds.maxY,
    });
    const frontages = [
      { points: [a, b] },
      { points: [b, a, { x: a.x - (b.x - a.x), y: a.y - (b.y - a.y) }] },
      { points: [polygon.points[polygon.points.length - 1], a, b] },
      { points: [randomPoint(random), randomPoint(random)] },
    ];
    return {
      input,
      points: polygon.points,
      signedArea: polygonSignedArea(polygon),
      area: polygonArea(polygon),
      perimeter: polygonPerimeter(polygon),
      centroid: polygonCentroid(polygon),
      bounds,
      probes: probes.map((point) => ({
        point,
        inside: pointInPolygon(point, polygon),
        insideExcludingBoundary: pointInPolygon(point, polygon, false),
      })),
      boxes: boxes.map((box) => ({
        box,
        intersects: polygonIntersectsBounds(polygon, box),
      })),
      frontages: frontages.map((frontage) => ({
        frontage,
        overlap: frontageOverlapLength(polygon, frontage),
      })),
    };
  });
}

function rect(minX, minY, maxX, maxY) {
  return Object.freeze({
    points: Object.freeze([
      { x: minX, y: minY },
      { x: maxX, y: minY },
      { x: maxX, y: maxY },
      { x: minX, y: maxY },
    ]),
  });
}

function buildGeometryIndexScenario(random, captureError) {
  const worldBounds = { minX: 0, minY: 0, maxX: 24, maxY: 16 };
  const entities = [
    {
      id: "region:0",
      kind: "region",
      parentId: null,
      boundary: rect(0, 0, 24, 16),
      sortKey: "0",
    },
  ];
  entities.push({
    id: "Municipality:0",
    kind: "municipality",
    parentId: "region:0",
    boundary: rect(0, 0, 24, 16),
    sortKey: "0.0",
  });
  for (let d = 0; d < 3; d++) {
    entities.push({
      id: `district:${d}`,
      kind: "district",
      parentId: "Municipality:0",
      boundary: rect(d * 8, 0, d * 8 + 8, 16),
      sortKey: `0.0.${d}`,
    });
    for (let n = 0; n < 2; n++) {
      const nid = `neighborhood_${d}-${n}`;
      entities.push({
        id: nid,
        kind: "neighborhood",
        parentId: `district:${d}`,
        boundary: rect(d * 8, n * 8, d * 8 + 8, n * 8 + 8),
        sortKey: `0.0.${d}.${n}`,
      });
      for (let b = 0; b < 4; b++) {
        const bx = d * 8 + (b % 2) * 4;
        const by = n * 8 + Math.floor(b / 2) * 4;
        // Mixed case and punctuation make localeCompare differ from UTF-16 order.
        const id = b % 2 === 0 ? `block-${d}${n}${b}` : `Block-${d}${n}${b}`;
        entities.push({
          id,
          kind: "block",
          parentId: nid,
          boundary: rect(bx, by, bx + 4, by + 4),
          sortKey: `0.0.${d}.${n}.${b}`,
        });
      }
    }
  }
  entities.push({
    id: "block_tri",
    kind: "block",
    parentId: null,
    boundary: {
      points: [
        { x: 2, y: 2 },
        { x: 11, y: 3 },
        { x: 5, y: 9 },
      ],
    },
    sortKey: "z",
  });
  const channels = [];
  for (let index = 0; index < 18; index++) {
    const from = Math.floor(random() * 24 * 16);
    const to = Math.min(24 * 16 - 1, from + 1 + Math.floor(random() * 25));
    channels.push({
      id:
        index % 3 === 0
          ? `Channel:${index}`
          : `channel:${String(index).padStart(6, "0")}`,
      fromIndex: from,
      toIndex: to,
      accumulation: 12 + index,
      capacityVolumeM3: 1,
    });
  }
  const points = [];
  for (let index = 0; index < 30; index++) {
    points.push({
      id: index % 4 === 0 ? `stop_${index}` : `Stop-${index}`,
      point: { x: round(random() * 24, 3), y: round(random() * 16, 3) },
      category: index % 3 === 0 ? "bus" : "rail",
    });
  }
  const index = new GeometryIndex(worldBounds);
  index.rebuild(entities, channels, points);
  const ids = (list) => list.map((item) => item.id);
  const probes = [];
  for (let n = 0; n < 40; n++) {
    const point =
      n < 6
        ? { x: [0, 4, 8, 24, 12, 3][n], y: [0, 4, 8, 16, 8, 2][n] }
        : { x: round(random() * 26 - 1, 3), y: round(random() * 18 - 1, 3) };
    probes.push({
      point,
      all: ids(index.entitiesAt(point)),
      blocks: ids(index.entitiesAt(point, "block")),
    });
  }
  const queries = [];
  for (let n = 0; n < 30; n++) {
    const minX = round(random() * 24 - 2, 3);
    const minY = round(random() * 16 - 2, 3);
    const bounds = {
      minX,
      minY,
      maxX: round(minX + 0.5 + random() * 8, 3),
      maxY: round(minY + 0.5 + random() * 6, 3),
    };
    queries.push({
      bounds,
      all: ids(index.queryBounds(bounds)),
      neighborhoods: ids(index.queryBounds(bounds, "neighborhood")),
    });
  }
  const nearby = [];
  for (let n = 0; n < 20; n++) {
    const point = { x: round(random() * 24, 3), y: round(random() * 16, 3) };
    const radius = round(random() * 8, 3);
    nearby.push({
      point,
      radius,
      all: ids(index.nearbyPoints(point, radius)),
      bus: ids(index.nearbyPoints(point, radius, "bus")),
      channels: index.channelIdsNear(point, radius),
    });
  }
  const badChannelIndex = new GeometryIndex(worldBounds);
  badChannelIndex.rebuild(
    [],
    [
      {
        id: "channel:bad",
        fromIndex: 0,
        toIndex: 24 * 16,
        accumulation: 1,
        capacityVolumeM3: 1,
      },
    ],
  );
  return {
    worldBounds,
    entities,
    channels,
    points,
    bucketSize: Math.max(4, Math.sqrt((24 * 16) / entities.length)),
    probes,
    queries,
    nearby,
    errors: {
      invalidBounds: captureError(
        () => new GeometryIndex({ minX: 0, minY: 0, maxX: 0, maxY: 1 }),
      ),
      invalidQuery: captureError(() =>
        index.queryBounds({ minX: 1, minY: 1, maxX: 1, maxY: 2 }),
      ),
      negativeRadius: captureError(() =>
        index.nearbyPoints({ x: 0, y: 0 }, -1),
      ),
      duplicate: captureError(() =>
        new GeometryIndex(worldBounds).rebuild([entities[1], entities[1]], []),
      ),
      channelIndex: captureError(() =>
        badChannelIndex.channelIdsNear({ x: 0, y: 0 }, 1),
      ),
    },
  };
}

function buildGeometryFixture({ fixtureRandom, captureError }) {
  const random = fixtureRandom(0x5eed0101);
  return {
    segments: buildSegmentCases(random),
    polygons: buildPolygonCases(random, captureError),
    index: buildGeometryIndexScenario(random, captureError),
  };
}

// ---------------------------------------------------------------------------
// W002 terrain

export const SAMPLE_FIELDS = [
  "elevationMeters",
  "slope",
  "aspectRadians",
  "soilClass",
  "soilDepthMeters",
  "bearingCapacityKpa",
  "bedrockDepthMeters",
  "groundwaterDepthMeters",
  "vegetationClass",
  "contaminationIndex",
  "landPreparationMultiplier",
  "surfaceWater",
  "buildable",
];

/** Physical samples as compact row arrays in SAMPLE_FIELDS order. */
export function encodeSamples(samples) {
  return samples.map((sample) => SAMPLE_FIELDS.map((field) => sample[field]));
}

/** The production stream wiring from WorldGenerator.ts. */
export function terrainStreams(seed) {
  const registry = new RandomStreamRegistry(seed);
  return {
    topography: registry.stream("world.topography"),
    soils: registry.stream("world.soils"),
    groundwater: registry.stream("world.groundwater"),
    vegetation: registry.stream("world.vegetation"),
  };
}

function buildTerrainFixture({ fixtureRandom, captureError }) {
  const random = fixtureRandom(0x5eed0201);
  const soilProperties = Object.entries(SOIL_PROPERTIES).map(
    ([soil, properties]) => ({ soil, ...properties }),
  );
  const soils = Object.keys(SOIL_PROPERTIES);
  const preparation = [];
  for (let index = 0; index < 300; index++) {
    const input = {
      slope: round(random() * 2, 6),
      soilClass: soils[index % soils.length],
      bedrockDepthMeters: round(random() * 25, 5),
      groundwaterDepthMeters: round(random() * 6, 5),
      contaminationIndex: round(random() * 1.4 - 0.2, 4),
      floodSusceptibility: round(random() * 1.4 - 0.2, 4),
    };
    preparation.push({
      input,
      multiplier: calculateLandPreparationMultiplier(input),
    });
  }
  const preparationErrors = [
    {
      slope: -1,
      soilClass: "loam",
      bedrockDepthMeters: 1,
      groundwaterDepthMeters: 1,
      contaminationIndex: 0,
      floodSusceptibility: 0,
    },
    {
      slope: 1,
      soilClass: "loam",
      bedrockDepthMeters: -1,
      groundwaterDepthMeters: 1,
      contaminationIndex: 0,
      floodSusceptibility: 0,
    },
  ].map((input) => ({
    input,
    error: captureError(() => calculateLandPreparationMultiplier(input)),
  }));

  const configs = [
    {},
    { preset: "plain" },
    { width: 1.5 },
    { width: 0 },
    { height: -3 },
    { metersPerCell: 0 },
    { preset: "volcano" },
    { width: 7, height: 3, metersPerCell: 12.5, preset: "basin" },
  ].map((input) => {
    try {
      return { input, config: resolveWorldGenerationConfig(input) };
    } catch {
      return {
        input,
        error: captureError(() => resolveWorldGenerationConfig(input)),
      };
    }
  });

  const generated = [];
  const shapes = [
    [16, 10],
    [1, 1],
    [1, 6],
    [9, 1],
  ];
  for (const preset of WORLD_FORM_PRESETS) {
    for (const [width, height] of shapes) {
      const seed = 1000 + generated.length * 7919;
      const config = resolveWorldGenerationConfig({
        width,
        height,
        metersPerCell: width === 16 ? 30 : 17.5,
        preset,
      });
      generated.push({
        seed,
        config,
        samples: encodeSamples(
          generatePhysicalTerrain(
            config,
            terrainStreams(seed),
          ).snapshotAuthoritative().samples,
        ),
      });
    }
  }
  const defaults = resolveWorldGenerationConfig({});
  generated.push({
    seed: 41,
    config: defaults,
    samples: encodeSamples(
      generatePhysicalTerrain(
        defaults,
        terrainStreams(41),
      ).snapshotAuthoritative().samples,
    ),
  });

  const legacy = [
    [12, 9, 41],
    [1, 1, 0],
    [40, 24, 7],
    [8, 5, -123456],
    [6, 6, 2.75],
    [5, 4, 2 ** 40 + 17],
    [3, 7, 4294967295],
  ].map(([width, height, seed]) => ({
    width,
    height,
    seed,
    cells: TerrainGrid.generate(width, height, seed)
      .snapshot()
      .map((cell) => [cell.elevation, cell.water, cell.buildable, cell.biome]),
  }));

  const base = generatePhysicalTerrain(
    resolveWorldGenerationConfig({ width: 2, height: 1 }),
    terrainStreams(3),
  ).snapshotAuthoritative().samples;
  const mutate = (patch) => [{ ...base[0], ...patch }, base[1]];
  const fieldErrors = [
    ["dimensions", () => TerrainField.fromSamples(0, 1, 30, [])],
    ["metersPerCell", () => TerrainField.fromSamples(2, 1, Infinity, base)],
    ["count", () => TerrainField.fromSamples(3, 1, 30, base)],
    [
      "nonFinite",
      () => TerrainField.fromSamples(2, 1, 30, mutate({ aspectRadians: NaN })),
    ],
    [
      "negativeSlope",
      () => TerrainField.fromSamples(2, 1, 30, mutate({ slope: -0.1 })),
    ],
    [
      "zeroBearing",
      () =>
        TerrainField.fromSamples(2, 1, 30, mutate({ bearingCapacityKpa: 0 })),
    ],
    [
      "contamination",
      () =>
        TerrainField.fromSamples(2, 1, 30, mutate({ contaminationIndex: 1.5 })),
    ],
    [
      "preparation",
      () =>
        TerrainField.fromSamples(
          2,
          1,
          30,
          mutate({ landPreparationMultiplier: 0 }),
        ),
    ],
    [
      "outOfBounds",
      () => TerrainField.fromSamples(2, 1, 30, base).getPhysical(2, 0),
    ],
    ["gridOutOfBounds", () => TerrainGrid.generate(2, 2, 1).get(-1, 0)],
    ["gridDimensions", () => TerrainGrid.generate(0, 2, 1)],
  ].map(([name, fn]) => ({ name, error: captureError(fn) }));
  const derived = TerrainField.fromSamples(2, 1, 30, [
    { ...base[0], slope: 0.71, buildable: true },
    { ...base[1], surfaceWater: "lake", buildable: true },
  ]);
  return {
    sampleFields: SAMPLE_FIELDS,
    soilProperties,
    preparation,
    preparationErrors,
    configs,
    generated,
    legacy,
    fieldErrors,
    derivedBuildable: {
      input: encodeSamples(base),
      output: [derived.isBuildable(0, 0), derived.isBuildable(1, 0)],
    },
  };
}

// ---------------------------------------------------------------------------
// W003 hydrology

/** The input preparation of WorldFoundation.hydrologyForLegacy / WorldGenerator. */
function hydrologyInputs(terrain) {
  const count = terrain.width * terrain.height;
  const elevation = new Float64Array(count);
  const water = new Uint8Array(count);
  for (let y = 0; y < terrain.height; y++) {
    for (let x = 0; x < terrain.width; x++) {
      const sample = terrain.getPhysical(x, y);
      elevation[y * terrain.width + x] = sample.elevationMeters;
      if (sample.surfaceWater !== "none") water[y * terrain.width + x] = 1;
    }
  }
  return { elevation, water };
}

// Impervious-surface callbacks mirrored exactly by the native suite.
export const IMPERVIOUS_SURFACES = {
  striped: { imperviousFractionAt: (x, y) => ((x * 7 + y * 3) % 10) / 10 },
  overRange: { imperviousFractionAt: (x, y) => (x - 3) / 5 + y * 0 },
};

const STORMS = [
  { event: { id: "storm:10y", rainfallMm: 85, durationHours: 6 } },
  {
    event: {
      id: "storm:100y",
      rainfallMm: 210,
      durationHours: 3,
      saturationFactor: 0.35,
    },
  },
  {
    event: {
      id: "cloudburst",
      rainfallMm: 140,
      durationHours: 0.5,
      saturationFactor: 1,
    },
    surface: "striped",
  },
  {
    event: {
      id: "levee-test",
      rainfallMm: 60,
      durationHours: 12,
      saturationFactor: 0,
    },
    surface: "overRange",
  },
  { event: { id: "drizzle", rainfallMm: 0, durationHours: 2 } },
];

function encodeHydrology(snapshot) {
  return {
    conditioned: snapshot.conditionedElevationMeters,
    receiver: snapshot.receiver,
    accumulation: snapshot.flowAccumulation,
    watershedIds: snapshot.watershedIds,
    susceptibility: snapshot.floodSusceptibility,
    watersheds: snapshot.watersheds,
    channels: snapshot.channels,
  };
}

function floodRuns(terrain, hydrology) {
  return STORMS.map(({ event, surface }) => ({
    event,
    surface: surface ?? null,
    result: new FloodModel().run(
      event,
      terrain,
      hydrology,
      surface ? IMPERVIOUS_SURFACES[surface] : undefined,
    ),
  }));
}

function buildHydrologyFixture({ captureError }) {
  const worlds = [];
  for (const preset of WORLD_FORM_PRESETS) {
    const seed = 500 + worlds.length * 104729;
    const config = resolveWorldGenerationConfig({
      width: 24,
      height: 16,
      preset,
    });
    const terrain = generatePhysicalTerrain(config, terrainStreams(seed));
    const { elevation, water } = hydrologyInputs(terrain);
    const conditioned = resolveDepressions(
      terrain.width,
      terrain.height,
      elevation,
      water,
    );
    const hydrology = HydrologyModel.build(terrain, conditioned);
    const graph = DrainageGraph.build(
      terrain.width,
      terrain.height,
      conditioned,
      water,
    );
    worlds.push({
      seed,
      config,
      hydrology: encodeHydrology(hydrology.snapshotAuthoritative()),
      outlets: graph.listOutlets(),
      order: graph.topologicalOrder(),
      floods: floodRuns(terrain, hydrology),
      legacy: generatedLegacyTerrain(terrain, hydrology)
        .snapshot()
        .map((cell) => [
          cell.elevation,
          cell.water,
          cell.buildable,
          cell.biome,
        ]),
    });
  }

  const legacyGrid = TerrainGrid.generate(30, 20, 77);
  const legacySnapshot = snapshotLegacyTerrain(legacyGrid);
  const legacyTerrain = physicalTerrainFromLegacy(legacySnapshot);
  const legacyInputs = hydrologyInputs(legacyTerrain);
  const legacyHydrology = HydrologyModel.build(
    legacyTerrain,
    resolveDepressions(30, 20, legacyInputs.elevation, legacyInputs.water),
  );
  const legacyWorld = {
    width: 30,
    height: 20,
    seed: 77,
    physical: encodeSamples(legacyTerrain.snapshotAuthoritative().samples),
    hydrology: encodeHydrology(legacyHydrology.snapshotAuthoritative()),
    floods: floodRuns(legacyTerrain, legacyHydrology),
  };

  // Hand-built 9x7 basin: a rim, a flat plateau, an interior pit and a lake.
  const width = 9;
  const height = 7;
  const raw = new Float64Array(width * height);
  const lake = new Uint8Array(width * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const edge = x === 0 || y === 0 || x === width - 1 || y === height - 1;
      raw[y * width + x] = edge
        ? 20 + ((x + y) % 3)
        : x >= 5
          ? 12
          : 15 - ((x * y) % 4);
    }
  }
  raw[3 * width + 3] = 4;
  raw[0 * width + 4] = 10;
  lake[2 * width + 6] = 1;
  raw[2 * width + 6] = 11;
  const basinConditioned = resolveDepressions(width, height, raw, lake);
  const basinGraph = DrainageGraph.build(width, height, basinConditioned, lake);
  const basin = {
    width,
    height,
    raw: Array.from(raw),
    lake: Array.from(lake),
    conditioned: Array.from(basinConditioned),
    receiver: basinGraph.snapshotReceivers(),
    outlets: basinGraph.listOutlets(),
    order: basinGraph.topologicalOrder(),
  };

  const errors = {
    resolverDimensions: captureError(() =>
      resolveDepressions(0, 1, new Float64Array(0), new Uint8Array(0)),
    ),
    resolverLength: captureError(() =>
      resolveDepressions(2, 2, new Float64Array(3), new Uint8Array(4)),
    ),
    resolverFinite: captureError(() =>
      resolveDepressions(1, 1, new Float64Array([NaN]), new Uint8Array(1)),
    ),
    undrainedFlat: captureError(() =>
      DrainageGraph.build(width, height, raw, lake),
    ),
    drainageIndex: captureError(() => basinGraph.receiverIndex(width * height)),
    floodId: captureError(() =>
      new FloodModel().run(
        { id: " \t", rainfallMm: 1, durationHours: 1 },
        legacyTerrain,
        legacyHydrology,
      ),
    ),
    floodRain: captureError(() =>
      new FloodModel().run(
        { id: "x", rainfallMm: -1, durationHours: 1 },
        legacyTerrain,
        legacyHydrology,
      ),
    ),
    floodDuration: captureError(() =>
      new FloodModel().run(
        { id: "x", rainfallMm: 1, durationHours: Infinity },
        legacyTerrain,
        legacyHydrology,
      ),
    ),
    floodSaturation: captureError(() =>
      new FloodModel().run(
        { id: "x", rainfallMm: 1, durationHours: 1, saturationFactor: 1.5 },
        legacyTerrain,
        legacyHydrology,
      ),
    ),
    floodDimensions: captureError(() =>
      new FloodModel().run(
        { id: "x", rainfallMm: 1, durationHours: 1 },
        generatePhysicalTerrain(
          resolveWorldGenerationConfig({ width: 3, height: 3 }),
          terrainStreams(1),
        ),
        legacyHydrology,
      ),
    ),
    floodImpervious: captureError(() =>
      new FloodModel().run(
        { id: "x", rainfallMm: 1, durationHours: 1 },
        legacyTerrain,
        legacyHydrology,
        { imperviousFractionAt: () => NaN },
      ),
    ),
    sampleBounds: captureError(() => legacyHydrology.sampleAt(30, 0)),
    buildDimensions: captureError(() =>
      HydrologyModel.build(legacyTerrain, new Float64Array(5)),
    ),
    restoreReceiver: captureError(() =>
      HydrologyModel.restore({
        ...legacyHydrology.snapshotAuthoritative(),
        receiver: legacyHydrology
          .snapshotAuthoritative()
          .receiver.map((r, i) => (i === 0 ? 600 : r)),
      }),
    ),
    restoreSusceptibility: captureError(() =>
      HydrologyModel.restore({
        ...legacyHydrology.snapshotAuthoritative(),
        floodSusceptibility: legacyHydrology
          .snapshotAuthoritative()
          .floodSusceptibility.map((v, i) => (i === 0 ? 1.5 : v)),
      }),
    ),
    legacyDimensions: captureError(() =>
      generatedLegacyTerrain(
        generatePhysicalTerrain(
          resolveWorldGenerationConfig({ width: 3, height: 3 }),
          terrainStreams(1),
        ),
        legacyHydrology,
      ),
    ),
  };
  return { worlds, legacyWorld, basin, errors };
}

// ---------------------------------------------------------------------------
// W004 geography

function geographyRoots(random) {
  const rect = (w, h) => ({
    points: [
      { x: 0, y: 0 },
      { x: w, y: 0 },
      { x: w, y: h },
      { x: 0, y: h },
    ],
  });
  const roots = [
    { name: "square", polygon: rect(100, 100), simple: true },
    { name: "wide", polygon: rect(240, 60), simple: true },
    { name: "tall", polygon: rect(48, 180), simple: true },
    {
      name: "lshape",
      polygon: {
        points: [
          { x: 0, y: 0 },
          { x: 120, y: 0 },
          { x: 120, y: 40 },
          { x: 50, y: 40 },
          { x: 50, y: 110 },
          { x: 0, y: 110 },
        ],
      },
    },
    {
      name: "clockwise",
      simple: true,
      polygon: { points: rect(90, 70).points.slice().reverse() },
    },
  ];
  roots.push({
    name: "triangle",
    polygon: {
      points: [
        { x: 0, y: 0 },
        { x: 150, y: 10 },
        { x: 30, y: 90 },
      ],
    },
  });
  roots.push({
    name: "sliver",
    polygon: {
      points: [
        { x: 0, y: 0 },
        { x: 300, y: 4 },
        { x: 310, y: 12 },
        { x: 5, y: 9 },
      ],
    },
  });
  // Deep spikes make many centroid cuts fail the minimum-area rule.
  const spiky = [];
  for (let index = 0; index < 16; index++) {
    const angle = (index / 16) * Math.PI * 2;
    const r = index % 2 === 0 ? 60 : 9;
    spiky.push({
      x: round(70 + Math.cos(angle) * r, 6),
      y: round(70 + Math.sin(angle) * r, 6),
    });
  }
  roots.push({ name: "spiky", polygon: { points: spiky } });
  // A wide base with a thin spike: cuts near the centroid can leave a sliver
  // smaller than the 8% minimum-area rule.
  for (const [width, top] of [
    [1, 200],
    [2, 160],
    [1.5, 230],
    [1, 400],
    [0.5, 300],
    [3, 600],
  ]) {
    const left = 50 - width / 2;
    const right = 50 + width / 2;
    roots.push({
      name: `pin${width}x${top}`,
      polygon: {
        points: [
          { x: 0, y: 0 },
          { x: 100, y: 0 },
          { x: 100, y: 20 },
          { x: right, y: 20 },
          { x: right, y: top },
          { x: left, y: top },
          { x: left, y: 20 },
          { x: 0, y: 20 },
        ],
      },
    });
  }
  for (let index = 0; index < 3; index++) {
    roots.push({
      name: `star${index}`,
      polygon: {
        points: starPolygon(random, { x: 60, y: 50 }, 55, 7 + index * 3),
      },
    });
  }
  return roots;
}

function geographyQueries(random, hierarchy, entities) {
  const kinds = [
    undefined,
    "region",
    "municipality",
    "district",
    "neighborhood",
    "block",
  ];
  const at = [];
  for (let index = 0; index < 24; index++) {
    // Mix interior samples with exact vertices (boundary inclusion paths).
    const vertexSource = entities[Math.floor(random() * entities.length)];
    const point =
      random() < 0.3
        ? vertexSource.boundary.points[
            Math.floor(random() * vertexSource.boundary.points.length)
          ]
        : {
            x: round(random() * 260 - 10, 4),
            y: round(random() * 200 - 10, 4),
          };
    const kind = kinds[Math.floor(random() * kinds.length)];
    at.push({
      point,
      kind: kind ?? null,
      id: hierarchy.entityAt(point, kind)?.id ?? null,
    });
  }
  const probes = [
    ...entities.map((entity) => entity.id).filter((_, i) => i % 3 === 0),
    "missing",
  ];
  return {
    list: hierarchy.list().map((entity) => entity.id),
    listByKind: Object.fromEntries(
      kinds
        .filter(Boolean)
        .map((kind) => [kind, hierarchy.list(kind).map((entity) => entity.id)]),
    ),
    children: probes.map((id) => ({
      id,
      children: hierarchy.childrenOf(id).map((entity) => entity.id),
      parent: hierarchy.parentOf(id)?.id ?? null,
      exists: hierarchy.get(id) !== undefined,
    })),
    at,
  };
}

function geographyErrorCases(entities, captureError) {
  const clone = () => entities.map((entity) => ({ ...entity }));
  const blockIndex = entities.findIndex((entity) => entity.kind === "block");
  const block = entities[blockIndex];
  const sibling = entities.find(
    (entity, index) =>
      index !== blockIndex &&
      entity.kind === "block" &&
      entity.parentId === block.parentId,
  );
  const cases = {
    blankId: () => clone().map((e, i) => (i === 3 ? { ...e, id: " \t" } : e)),
    duplicate: () => [...clone(), { ...entities[2] }],
    noRoot: () => clone().filter((e) => e.kind !== "region"),
    twoRoots: () => [
      ...clone(),
      { ...entities[0], id: "region:1", sortKey: ".001" },
    ],
    regionParent: () => [
      ...clone(),
      { ...entities[0], id: "region:9", parentId: "region:0" },
    ],
    nullParent: () =>
      clone().map((e, i) => (i === blockIndex ? { ...e, parentId: null } : e)),
    missingParent: () =>
      clone().map((e, i) =>
        i === blockIndex ? { ...e, parentId: "neighborhood:nope" } : e,
      ),
    wrongParentKind: () =>
      clone().map((e, i) =>
        i === blockIndex ? { ...e, parentId: "municipality:region:0:000" } : e,
      ),
    outsideParent: () =>
      clone().map((e, i) =>
        i === blockIndex
          ? {
              ...e,
              boundary: {
                points: e.boundary.points.map((p) => ({
                  x: p.x + 5000,
                  y: p.y,
                })),
              },
            }
          : e,
      ),
    siblingOverlap: () =>
      clone().map((e) =>
        e.id === sibling.id ? { ...e, boundary: block.boundary } : e,
      ),
    zeroAreaChild: () => {
      const p = block.boundary.points;
      const mid = { x: (p[0].x + p[1].x) / 2, y: (p[0].y + p[1].y) / 2 };
      return clone().map((e, i) =>
        i === blockIndex
          ? { ...e, boundary: { points: [p[0], mid, p[1]] } }
          : e,
      );
    },
  };
  const output = {};
  for (const [name, build] of Object.entries(cases)) {
    const input = build();
    output[name] = {
      entities: input,
      error: captureError(() => new GeographyHierarchy(input)),
    };
  }
  return output;
}

function buildGeographyFixture({ fixtureRandom, captureError }) {
  const random = fixtureRandom(0x5eed0400);
  const roots = geographyRoots(random);
  const seeds = [1, 0x9e3779b9, 42, 0];
  const generated = [];
  for (const root of roots) {
    // Plain rectangles add little beyond the first two seeds.
    const rootSeeds = root.simple ? seeds.slice(0, 2) : seeds;
    for (const seed of rootSeeds) {
      const rng = new SeededRandom(seed);
      const entry = { root: root.name, polygon: root.polygon, seed };
      try {
        const entities = generateAdministrativeHierarchy(root.polygon, rng);
        entry.entities = entities;
        entry.rngState = rng.getState();
      } catch (error) {
        entry.error = error.message;
        generated.push(entry);
        continue;
      }
      try {
        // Reverse insertion order exercises validation and canonical sorting.
        const hierarchy = new GeographyHierarchy(
          entry.entities.slice().reverse(),
        );
        entry.queries = geographyQueries(random, hierarchy, entry.entities);
      } catch (error) {
        // Concave roots can yield cuts the hierarchy validator rejects; see
        // docs/cpp/WORLD_FOUNDATION_NATIVE.md.
        entry.hierarchyError = error.message;
      }
      generated.push(entry);
    }
  }
  const base = generated.find((entry) => entry.entities).entities;
  const degenerate = {
    points: [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 20, y: 0 },
    ],
  };
  return {
    generated,
    errors: geographyErrorCases(base, captureError),
    degenerateRoot: {
      polygon: degenerate,
      error: captureError(() =>
        generateAdministrativeHierarchy(degenerate, new SeededRandom(3)),
      ),
    },
  };
}

export async function buildWorldFixtures(helpers) {
  return {
    "world-geometry.json": buildGeometryFixture(helpers),
    "world-terrain.json": buildTerrainFixture(helpers),
    "world-hydrology.json": buildHydrologyFixture(helpers),
    "world-geography.json": buildGeographyFixture(helpers),
  };
}
