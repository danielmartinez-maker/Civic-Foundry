import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";

import { SeededRandom } from "../src/simulation/core/SeededRandom.ts";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { CadastralGraph } from "../src/world/cadastre/CadastralGraph.ts";
import { CadastralMutationSystem } from "../src/world/cadastre/CadastralMutationSystem.ts";
import { TerrainGrid } from "../src/world/terrain/TerrainGrid.ts";

const executable =
  process.argv[2] ?? "engine/prism/target/debug/prism-city-inspect";
const CITIES = Number(process.env.PRISM_PARCEL_CITIES ?? 12);
const EDITS_PER_CITY = 60;

function parcelsOfCity(seed) {
  const [width, height] = [12, 9];
  const terrain = new TerrainGrid(
    width,
    height,
    Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  );
  const core = new SimulationCore({ terrain, seed, startingFunds: 2_000_000 });
  const row = (y) => Array.from({ length: width }, (_, x) => ({ x, y }));
  const column = (x) => Array.from({ length: height }, (_, y) => ({ x, y }));
  for (const y of [2, 6]) assert.ok(core.buildRoad(row(y), "local").ok);
  for (const x of [3, 8]) assert.ok(core.buildRoad(column(x), "local").ok);
  const cells = [...Array(height).keys()].flatMap(row);
  core.paintZone(
    cells.filter(({ y }) => y < 4),
    "residential",
  );
  core.paintZone(
    cells.filter(({ y }) => y >= 4),
    "commercial",
  );
  core.rebuildCadastreFromLegacyState();
  return core.cadastre.snapshot();
}

const between = (a, b, t) => ({
  x: a.x + (b.x - a.x) * t,
  y: a.y + (b.y - a.y) * t,
});

function randomCommand(random, graph) {
  const pick = (items) => items[random.nextInt(items.length)];
  const parcels = graph.listParcels();
  const parcel = pick(parcels);
  const ring = graph.parcelPolygon(parcel.id);
  const edge = (index) => [
    ring[index % ring.length],
    ring[(index + 1) % ring.length],
  ];
  const fraction = () => pick([0, 0.25, 0.5, 1 / 3, random.next()]);
  const inside = (corners) =>
    between(
      between(corners[0], corners[2 % corners.length], random.next()),
      pick(corners),
      random.next() * 0.5,
    );
  switch (random.nextInt(8)) {
    case 0:
    case 1:
    case 2: {
      const first = random.nextInt(ring.length);
      const second = first + 1 + random.nextInt(ring.length - 1);
      return {
        kind: "split",
        parcelId: parcel.id,
        cutLine: [
          between(...edge(first), fraction()),
          between(...edge(second), fraction()),
        ],
      };
    }
    case 3:
    case 4: {
      const near = graph.adjacentParcelIds(parcel.id);
      const others =
        near.length > 0 && random.next() < 0.9
          ? near
          : parcels.map(({ id }) => id);
      const parcelIds = [parcel.id, pick(others)];
      if (random.next() < 0.3) parcelIds.push(pick(others));
      return { kind: "assemble", parcelIds };
    }
    case 5: {
      const [a, b] = edge(random.nextInt(ring.length));
      const depth = pick([0.1, 0.25, random.next()]);
      const center = ring.reduce(
        (sum, { x, y }) => ({
          x: sum.x + x / ring.length,
          y: sum.y + y / ring.length,
        }),
        { x: 0, y: 0 },
      );
      const [from, to] = random.next() < 0.6 ? [0, 1] : [0.2, 0.7];
      const [near, far] = [between(a, b, from), between(a, b, to)];
      return {
        kind: "right-of-way",
        parcelId: parcel.id,
        geometry: [
          near,
          far,
          between(far, center, depth),
          between(near, center, depth),
        ],
      };
    }
    case 6: {
      // Two parcels often have a gap between them, which must be refused.
      const other = random.next() < 0.5 ? pick(parcels) : parcel;
      return {
        kind: "create-easement",
        parcelIds: [parcel.id, other.id],
        easementKind: pick(["access", "utility", "drainage", "pedestrian"]),
        geometry: [inside(ring), inside(graph.parcelPolygon(other.id))],
      };
    }
    default: {
      const easements = graph.listEasements();
      return {
        kind: "remove-easement",
        easementId: easements.length > 0 ? pick(easements).id : "easement:none",
      };
    }
  }
}

function applyInGame(system, command) {
  switch (command.kind) {
    case "split":
      return system.splitParcel(command.parcelId, command.cutLine);
    case "assemble":
      return system.assembleParcels(command.parcelIds);
    case "create-easement":
      return system.createEasement(
        command.parcelIds,
        command.easementKind,
        command.geometry,
      );
    case "remove-easement":
      return system.removeEasement(command.easementId);
    case "right-of-way":
      return system.dedicateRightOfWay(command.parcelId, command.geometry);
  }
}

/** Refusals that depend on how a slanted cut rounds. Which one comes first may differ. */
const SHAPE_REFUSALS = new Set([
  "assembly-does-not-form-one-contiguous-polygon",
  "open-boolean-boundary",
  "parcel-overlap",
  "parcel-self-intersection",
  "polygon ring collapses below three unique points",
  "right-of-way-area-not-conserved",
  "right-of-way-must-leave-one-residual-parcel",
  "right-of-way-outside-parcel",
  "ring-too-small",
]);
const refusal = ({ rejectionReasons }) => {
  const code = rejectionReasons[0]?.split(":")[0];
  return SHAPE_REFUSALS.has(code) ? "shape" : code;
};
const comparable = ({ result, cadastre }) => ({
  result: { ...result, rejectionReasons: refusal(result) },
  cadastre,
});
const plain = (value) => JSON.parse(JSON.stringify(value));
const withoutNulls = (value) =>
  JSON.parse(JSON.stringify(value), (_, item) =>
    item === null ? undefined : item,
  );

test("random parcel edits leave the same parcels as the game", () => {
  const seen = new Set();
  for (let seed = 1; seed <= CITIES; seed++) {
    const cadastre = parcelsOfCity(seed);
    const graph = new CadastralGraph(cadastre);
    const system = new CadastralMutationSystem(graph);
    const random = new SeededRandom(seed);
    const commands = [];
    const expected = [];
    for (let step = 0; step < EDITS_PER_CITY; step++) {
      const command = plain(randomCommand(random, graph));
      const result = applyInGame(system, command);
      seen.add(`${command.kind} ${result.committed ? "done" : "refused"}`);
      commands.push(command);
      expected.push(plain({ result, cadastre: graph.snapshot() }));
    }
    const output = spawnSync(executable, ["--edit-batch", "-"], {
      input: JSON.stringify({ cadastre, commands }),
      encoding: "utf8",
      maxBuffer: 2 ** 30,
    });
    assert.ifError(output.error);
    assert.equal(output.status, 0, output.stderr);
    const actual = withoutNulls(JSON.parse(output.stdout));
    assert.equal(actual.length, expected.length);
    for (const [step, command] of commands.entries()) {
      assert.deepEqual(
        comparable(actual[step]),
        comparable(expected[step]),
        `city ${seed}, edit ${step}: ${JSON.stringify(command)}`,
      );
    }
  }
  assert.equal(seen.size, 10, "every kind of edit is both made and refused");
});
