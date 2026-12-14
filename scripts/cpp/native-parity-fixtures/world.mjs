// World-foundation fixture sections (geometry, terrain, hydrology).
//
// Every section records the inputs it feeds to the TypeScript implementation
// together with the outputs, so the native suites replay identical inputs.

import { GeometryIndex } from "../../../src/world/geometry/GeometryIndex.ts";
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

export async function buildWorldFixtures(helpers) {
  return {
    "world-geometry.json": buildGeometryFixture(helpers),
  };
}
