import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { format } from "prettier";
import { hashUtilities } from "../../src/native/ShadowSimulationRunner.ts";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import {
  WaterSupplySystem,
  WastewaterSystem,
  UtilitySystem,
} from "../../src/simulation/utilities/UtilitySystem.ts";
import { TreasurySystem } from "../../src/simulation/treasury/TreasurySystem.ts";
import { RoadSystem } from "../../src/world/roads/RoadSystem.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";

const terrain = () =>
  new TerrainGrid(
    40,
    10,
    Array.from({ length: 400 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  );
const building = (id, x, zone = "residential") => ({
  id,
  lotId: `lot:${id}`,
  x,
  y: 4,
  zone,
  definitionId: `${zone}_fixture`,
  status: "occupied",
  constructionStartedTick: 0,
  completionTick: 0,
});
function city() {
  const ground = terrain();
  const roads = new RoadSystem(ground);
  const treasury = new TreasurySystem(1_000_000);
  assert.equal(
    roads.placePath(
      Array.from({ length: 36 }, (_, i) => ({ x: i + 2, y: 5 })),
      "local",
      treasury,
    ).ok,
    true,
  );
  const utilities = new UtilitySystem(ground, roads);
  assert.equal(utilities.placeFacility("water", 6, 6, treasury).ok, true);
  return {
    roads,
    water: new WaterSupplySystem(roads, utilities),
    wastewater: new WastewaterSystem(roads, utilities),
  };
}
const snapshot = ({ water, wastewater }) => {
  const result = {
    waterSupply: water.snapshot(),
    wastewater: wastewater.snapshot(),
  };
  const reference = hashUtilities({ waterSupply: water, wastewater });
  assert.equal(reference.value.toString(), hash(result));
  assert.equal(
    reference.sections.waterSupply.toString(),
    hash(result.waterSupply),
  );
  assert.equal(
    reference.sections.wastewater.toString(),
    hash(result.wastewater),
  );
  return result;
};
const surplus = city();
const small = [building("r", 4), building("c", 5, "commercial")];
const surplusPass = surplus.water.advance(10, small);
assert.equal(surplusPass.unservedUnits, 0);
surplus.wastewater.advance(10, small, surplusPass);
const deficit = city();
const large = Array.from({ length: 70 }, (_, i) =>
  building(`r${i}`, 2 + (i % 36)),
);
const deficitPass = deficit.water.advance(10, large);
assert.ok(deficitPass.unservedUnits > 0);
deficit.wastewater.advance(10, large, deficitPass);
const orphan = city();
const medium = Array.from({ length: 40 }, (_, i) =>
  building(`r${i}`, 2 + (i % 36)),
);
const orphanPass = orphan.water.advance(10, medium);
orphan.wastewater.advance(10, medium, orphanPass);
const before = snapshot(orphan);
assert.ok(before.waterSupply.facilities[0].storageUnits < 150);
assert.ok(before.wastewater.facilities[0].pendingUnits > 0);
assert.ok(orphan.roads.remove(6, 5));
const frozenPass = orphan.water.advance(20, medium);
orphan.wastewater.advance(20, medium, frozenPass);
assert.deepEqual(snapshot(orphan), before);
const core = new SimulationCore({
  terrain: terrain(),
  startingFunds: 1_000_000,
  seed: 77,
});
const inputs = {
  deficit: snapshot(deficit),
  surplus: snapshot(surplus),
  orphanFrozen: snapshot(orphan),
  neverRun: snapshot({ water: core.waterSupply, wastewater: core.wastewater }),
};

// Match the native canonical JSON contract: UTF-16 key ordering and UTF-8 FNV-1a.
function canonical(value) {
  if (Array.isArray(value)) return value.map(canonical);
  if (value !== null && typeof value === "object")
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((key) => [key, canonical(value[key])]),
    );
  return value;
}
function hash(value) {
  let result = 14_695_981_039_346_656_037n;
  for (const byte of new TextEncoder().encode(JSON.stringify(canonical(value))))
    result = BigInt.asUintN(64, (result ^ BigInt(byte)) * 1_099_511_628_211n);
  return result.toString();
}
const hashes = Object.fromEntries(
  Object.entries(inputs).map(([name, input]) => [
    name,
    {
      value: hash(input),
      waterSupply: hash(input.waterSupply),
      wastewater: hash(input.wastewater),
    },
  ]),
);
for (const [file, value] of Object.entries({
  "inputs.json": inputs,
  "hashes.json": hashes,
})) {
  writeFileSync(
    new URL(`../../tests/fixtures/prism-utilities/${file}`, import.meta.url),
    await format(JSON.stringify(value), { parser: "json" }),
  );
}
