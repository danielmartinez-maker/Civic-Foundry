import assert from "node:assert/strict";
import test from "node:test";

import { DrainageGraph } from "../src/world/hydrology/DrainageGraph.ts";
import { buildWatersheds } from "../src/world/hydrology/WatershedModel.ts";
import { HydrologyModel } from "../src/world/hydrology/HydrologyModel.ts";
import { TerrainField } from "../src/world/terrain/TerrainField.ts";
import type { TerrainPhysicalSample } from "../src/world/terrain/TerrainTypes.ts";

function funnelTerrain(
  width = 7,
  height = 7,
): { terrain: TerrainField; conditioned: Float64Array } {
  const samples: TerrainPhysicalSample[] = [];
  const elevation = new Float64Array(width * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const e = 100 + Math.abs(x - 3) * 10 + (height - 1 - y);
      elevation[y * width + x] = e;
      samples.push({
        elevationMeters: e,
        slope: 0.05,
        aspectRadians: 0,
        soilClass: "loam",
        soilDepthMeters: 2,
        bearingCapacityKpa: 160,
        bedrockDepthMeters: 5,
        groundwaterDepthMeters: 3,
        vegetationClass: "grass",
        contaminationIndex: 0,
        landPreparationMultiplier: 1,
        surfaceWater: "none",
        buildable: true,
      });
    }
  }
  return {
    terrain: TerrainField.fromSamples(width, height, 30, samples),
    conditioned: elevation,
  };
}

test("hydrology model assigns every cell to one watershed and conserves accumulation downstream", () => {
  const { terrain, conditioned } = funnelTerrain();
  const model = HydrologyModel.build(terrain, conditioned);
  const snapshot = model.snapshotAuthoritative();
  assert.equal(snapshot.watershedIds.length, 49);
  assert.equal(
    snapshot.watershedIds.every((id) => id.length > 0),
    true,
  );
  assert.equal(
    snapshot.watersheds.reduce((sum, item) => sum + item.memberCount, 0),
    49,
  );
  for (let index = 0; index < snapshot.receiver.length; index++) {
    const receiver = snapshot.receiver[index];
    if (receiver !== null && receiver !== undefined) {
      assert.ok(
        snapshot.flowAccumulation[receiver]! >=
          snapshot.flowAccumulation[index]!,
      );
    }
  }
});

test("terrain-derived channels follow drainage receivers and include the high-accumulation trunk", () => {
  const { terrain, conditioned } = funnelTerrain();
  const model = HydrologyModel.build(terrain, conditioned);
  const snapshot = model.snapshotAuthoritative();
  assert.ok(snapshot.channels.length > 0);
  for (const channel of snapshot.channels)
    assert.equal(channel.toIndex, snapshot.receiver[channel.fromIndex]);
  assert.ok(snapshot.channels.some((channel) => channel.accumulation >= 12));
});

test("static flood susceptibility is higher in the convergent lowland than on a ridge cell", () => {
  const { terrain, conditioned } = funnelTerrain();
  const model = HydrologyModel.build(terrain, conditioned);
  const lowland = model.sampleAt(3, 5);
  const ridge = model.sampleAt(1, 1);
  assert.ok(lowland.flowAccumulation > ridge.flowAccumulation);
  assert.ok(lowland.floodSusceptibility > ridge.floodSusceptibility);
  assert.ok(
    lowland.floodSusceptibility >= 0 && lowland.floodSusceptibility <= 1,
  );
});

test("hydrology snapshot restores exactly", () => {
  const { terrain, conditioned } = funnelTerrain();
  const snapshot = HydrologyModel.build(
    terrain,
    conditioned,
  ).snapshotAuthoritative();
  const restored = HydrologyModel.restore(snapshot);
  assert.deepEqual(restored.snapshotAuthoritative(), snapshot);
});

test("large hydrology fields build without argument limits and conserve watershed membership", () => {
  const { terrain, conditioned } = funnelTerrain(360, 360);
  const snapshot = HydrologyModel.build(
    terrain,
    conditioned,
  ).snapshotAuthoritative();
  assert.equal(snapshot.watershedIds.length, 129600);
  assert.equal(
    snapshot.watersheds.reduce(
      (sum, watershed) => sum + watershed.memberCount,
      0,
    ),
    129600,
  );
  assert.equal(
    snapshot.watersheds.reduce(
      (sum, watershed) => sum + watershed.upstreamAreaCells,
      0,
    ),
    129600,
  );
});

test(
  "large hydrology generation meets an explicitly configured time budget",
  { skip: !process.env.CIVIC_HYDROLOGY_BUDGET_MS },
  () => {
    const { terrain, conditioned } = funnelTerrain(360, 360);
    const start = performance.now();
    const snapshot = HydrologyModel.build(
      terrain,
      conditioned,
    ).snapshotAuthoritative();
    assert.equal(snapshot.watershedIds.length, 360 * 360);
    const elapsed = performance.now() - start;
    assert.ok(
      elapsed <= Number(process.env.CIVIC_HYDROLOGY_BUDGET_MS),
      `hydrology took ${elapsed.toFixed(1)} ms`,
    );
  },
);

test("susceptibility matches the channel endpoint distance definition", () => {
  for (const [width, height] of [
    [7, 7],
    [13, 9],
    [3, 3],
  ] as const) {
    const { terrain, conditioned } = funnelTerrain(width, height);
    const snapshot = HydrologyModel.build(
      terrain,
      conditioned,
    ).snapshotAuthoritative();
    const min = Math.min(...conditioned);
    const range = Math.max(1e-9, Math.max(...conditioned) - min);
    const maxAccumulation = Math.max(1, ...snapshot.flowAccumulation);
    for (let index = 0; index < width * height; index++) {
      let distance = Infinity;
      for (const channel of snapshot.channels) {
        for (const endpoint of [channel.fromIndex, channel.toIndex]) {
          distance = Math.min(
            distance,
            Math.max(
              Math.abs((index % width) - (endpoint % width)),
              Math.abs(
                Math.floor(index / width) - Math.floor(endpoint / width),
              ),
            ),
          );
        }
      }
      const channelFactor =
        distance === 0 ? 1 : distance === 1 ? 0.65 : distance === 2 ? 0.3 : 0;
      const value =
        (Math.log1p(snapshot.flowAccumulation[index]!) /
          Math.log1p(maxAccumulation)) *
          0.52 +
        (1 - (conditioned[index]! - min) / range) * 0.3 +
        channelFactor * 0.18;
      assert.equal(
        snapshot.floodSusceptibility[index],
        Number(Math.max(0, Math.min(1, value)).toFixed(6)),
        `cell ${index} on ${width}x${height}`,
      );
    }
  }
});

test(
  "watershed summaries meet an opt-in many-outlet time budget",
  { skip: !process.env.CIVIC_WATERSHED_BUDGET_MS },
  () => {
    const size = 160;
    const graph = DrainageGraph.build(
      size,
      size,
      new Float64Array(size * size),
      new Uint8Array(size * size).fill(1),
    );
    const start = performance.now();
    const result = buildWatersheds(graph, 30);
    assert.equal(result.watersheds.length, size * size);
    assert.ok(
      performance.now() - start <=
        Number(process.env.CIVIC_WATERSHED_BUDGET_MS),
      "many-outlet aggregation exceeded budget",
    );
  },
);

test("watershed summaries agree with membership and primary-channel reference", () => {
  for (const [width, height] of [
    [7, 7],
    [13, 9],
    [3, 3],
  ] as const) {
    const { terrain, conditioned } = funnelTerrain(width, height);
    const snapshot = HydrologyModel.build(
      terrain,
      conditioned,
    ).snapshotAuthoritative();
    for (const watershed of snapshot.watersheds) {
      const members = snapshot.watershedIds.filter((id) => id === watershed.id);
      const candidates = snapshot.channels
        .filter(
          (channel) =>
            snapshot.watershedIds[channel.fromIndex] === watershed.id,
        )
        .sort(
          (a, b) => b.accumulation - a.accumulation || a.id.localeCompare(b.id),
        );
      assert.equal(watershed.memberCount, members.length);
      assert.equal(watershed.primaryChannelId, candidates[0]?.id ?? null);
      assert.equal(
        watershed.upstreamAreaCells,
        snapshot.flowAccumulation[watershed.outletIndex],
      );
    }
  }
});
