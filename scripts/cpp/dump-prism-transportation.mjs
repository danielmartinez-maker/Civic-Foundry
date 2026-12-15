import { writeFileSync } from "node:fs";
import { format } from "prettier";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";
import { TerrainGrid } from "../../src/world/terrain/TerrainGrid.ts";

function create(seed) {
  const terrain = new TerrainGrid(
    8,
    6,
    Array.from({ length: 48 }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    })),
  );
  const core = new SimulationCore({ terrain, seed, startingFunds: 300000 });
  if (
    !core.buildRoad(
      Array.from({ length: 5 }, (_, x) => ({ x, y: 2 })),
      "local",
    ).ok
  )
    throw new Error("fixture road failed");
  core.paintZone(
    [
      { x: 1, y: 1 },
      { x: 2, y: 1 },
      { x: 3, y: 1 },
    ],
    "residential",
  );
  core.buildings.restore([
    {
      id: "building:lot:1,1",
      lotId: "lot:1,1",
      x: 1,
      y: 1,
      zone: "residential",
      definitionId: "residential_cottage",
      status: "occupied",
      constructionStartedTick: 0,
      completionTick: 0,
    },
  ]);
  core.rebuildCadastreFromLegacyState();
  if (!core.buildings.listV2().length)
    throw new Error("fixture building missing");
  return core;
}
const core = create(37);
const edge = core.transportationGraph.edges[0];
if (!edge) throw new Error("fixture edge missing");
core.traffic.restoreState({
  vehicles: [
    {
      id: "v1",
      tripId: "t1",
      purpose: "commute",
      travelerWeight: 8,
      originBuildingId: "a",
      destinationBuildingId: "b",
      edgeIds: [edge.id],
      currentEdgeIndex: 0,
      edgeProgressTicks: 0,
      departureTick: 0,
      accumulatedDelayTicks: 0,
      freeFlowTicks: edge.freeFlowTicks,
      status: "moving",
    },
  ],
  outcomes: [],
  nextVehicleId: 2,
  completedTrips: 0,
  failedTrips: 0,
  congestionEpoch: 0,
});
function snapshot() {
  const runtime = core.transportation3R;
  const { junctions, segments, carriageways, lanes, movements } =
    runtime.networkSnapshot();
  return structuredClone({
    network: { junctions, segments, carriageways, lanes, movements },
    control: runtime.intersections.snapshot(),
    routing: runtime.dynamicRouting.snapshot(),
    parking: runtime.parking.snapshot(),
    incidents: runtime.incidents.snapshot(),
  });
}
const initial = snapshot();
core.step(25);
const afterTraffic = snapshot();
writeFileSync(
  new URL(
    "../../tests/fixtures/prism-transportation/inputs.json",
    import.meta.url,
  ),
  await format(JSON.stringify({ initial, afterTraffic }), { parser: "json" }),
);
