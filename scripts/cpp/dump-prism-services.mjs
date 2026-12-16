import { deepStrictEqual } from "node:assert";
import { readFileSync, writeFileSync } from "node:fs";
import { format } from "prettier";
import { hashServices } from "../../src/native/ShadowSimulationRunner.ts";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";

// Keep the seeded city in sync with servicesCity in native-engine-bridge.test.ts.
const terrain = new TerrainGrid(
  40,
  24,
  Array.from({ length: 960 }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass",
  })),
);
const core = new SimulationCore({
  terrain,
  startingFunds: 1_000_000,
  seed: 77,
});
core.buildRoad(
  Array.from({ length: 40 }, (_, x) => ({ x, y: 12 })),
  "collector",
);
for (let x = 4; x <= 12; x++) core.paintZone([{ x, y: 11 }], "residential");
for (let x = 22; x <= 27; x++) core.paintZone([{ x, y: 11 }], "commercial");
for (let x = 28; x <= 34; x++) core.paintZone([{ x, y: 11 }], "industrial");
for (const [x, y] of [
  [6, 13],
  [10, 13],
  [14, 13],
])
  core.placeUtility("power", x, y);
for (const [x, y] of [
  [18, 13],
  [22, 13],
  [26, 13],
])
  core.placeUtility("water", x, y);
for (const [x, y] of [
  [30, 13],
  [33, 13],
  [36, 13],
])
  core.placeUtility("landfill", x, y);
for (const [type, x] of [
  ["fire_station", 1],
  ["police_station", 2],
  ["clinic", 3],
  ["elementary_school", 5],
  ["landfill", 7],
]) {
  if (!core.placeServiceFacility(type, x, 13).ok)
    throw new Error(`Cannot place ${type}`);
}
const capture = () => {
  const institutions = core.civicInstitutions.snapshot();
  return {
    facilities: {
      facilities: core.services.listFacilities(),
      funding: core.services.fundingSnapshot(),
      fiscalPaymentRatio: core.services.getFiscalPaymentRatio(),
      nextFacilityId: core.services.getNextId(),
    },
    institutions,
    vehicles: { vehicles: core.serviceVehicles.listVehicles() },
    dispatch: {
      jobs: core.serviceDispatch.listJobs(),
      nextJobId: core.serviceDispatch.getNextJobId(),
    },
  };
};
const flatten = () => {
  const hash = hashServices(core);
  return Object.fromEntries(
    Object.entries({ value: hash.value, ...hash.sections }).map(
      ([key, value]) => [key, value.toString()],
    ),
  );
};
const initial = capture();
const initialHash = flatten();
core.step(300);
const after300 = capture();
const after300Hash = flatten();
const hashes = JSON.parse(
  readFileSync(
    new URL("../../tests/fixtures/prism-services/hashes.json", import.meta.url),
    "utf8",
  ),
);
deepStrictEqual({ initial: initialHash, after300: after300Hash }, hashes);
writeFileSync(
  new URL("../../tests/fixtures/prism-services/inputs.json", import.meta.url),
  await format(JSON.stringify({ initial, after300 }), { parser: "json" }),
);
