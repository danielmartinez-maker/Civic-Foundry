import test from 'node:test';
import assert from 'node:assert/strict';
import { type TerrainCell, TerrainGrid } from '../src/world/terrain/TerrainGrid.ts';
import { type RoadCell, RoadSystem } from '../src/world/roads/RoadSystem.ts';
import { TransportationGraph } from '../src/simulation/traffic/TransportationGraph.ts';
import { PathfindingSystem } from '../src/simulation/traffic/PathfindingSystem.ts';
import { LegacyRoadNetworkAdapter } from '../src/simulation/transportation/LegacyRoadNetworkAdapter.ts';
import { LegacyTransportationGraphAdapter } from '../src/simulation/transportation/LegacyTransportationGraphAdapter.ts';
import { SimulationCore } from '../src/simulation/core/SimulationCore.ts';
import { LegacySimulationCore } from '../src/simulation/core/LegacySimulationCore.ts';
import { MovementAwareIntersectionAdapter } from '../src/simulation/traffic/IntersectionSystem.ts';

function flatTerrain(width = 12, height = 12): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: 'grass' as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function roads(cells: readonly RoadCell[], revision = 11): RoadSystem {
  const system = new RoadSystem(flatTerrain());
  system.restore(cells, revision);
  return system;
}

function parity(
  roadSystem: RoadSystem,
  startNodeId: string,
  endNodeId: string,
): Readonly<{ direct: TransportationGraph; projected: TransportationGraph }> {
  const direct = new TransportationGraph();
  assert.equal(direct.rebuildIfNeeded(roadSystem), true);

  const legacyProjection = new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(roadSystem);
  const projection = new LegacyTransportationGraphAdapter().project(legacyProjection);
  const projected = new TransportationGraph();
  assert.equal(projected.loadProjection(projection), true);
  assert.equal(projected.loadProjection(projection), false, 'identical compatibility projection must be a no-op');

  assert.deepEqual(projected.nodes, direct.nodes);
  assert.deepEqual(projected.edges, direct.edges);
  assert.equal(projected.sourceRoadRevision, direct.sourceRoadRevision);

  const directRoute = new PathfindingSystem().findRoute(direct, startNodeId, endNodeId);
  const projectedRoute = new PathfindingSystem().findRoute(projected, startNodeId, endNodeId);
  assert.deepEqual(projectedRoute, directRoute);
  return { direct, projected };
}

test('local-road 3R compatibility projection is field-for-field identical to V7 graph', () => {
  parity(roads([
    { x: 1, y: 1, type: 'local' },
    { x: 2, y: 1, type: 'local' },
    { x: 3, y: 1, type: 'local' },
    { x: 4, y: 1, type: 'local' },
  ]), 'n:1,1', 'n:4,1');
});

test('isolated legacy road cell remains a valid V7-compatible isolated node', () => {
  const { direct, projected } = parity(roads([
    { x: 8, y: 8, type: 'arterial' },
  ], 14), 'n:8,8', 'n:8,8');
  assert.deepEqual(direct.nodes, [{ id: 'n:8,8', x: 8, y: 8, roadType: 'arterial' }]);
  assert.deepEqual(projected.nodes, direct.nodes);
  assert.deepEqual(projected.edges, []);
});

test('mixed local collector arterial projection preserves source-cell directional edge semantics', () => {
  const { direct } = parity(roads([
    { x: 2, y: 2, type: 'local' },
    { x: 3, y: 2, type: 'collector' },
    { x: 4, y: 2, type: 'arterial' },
    { x: 5, y: 2, type: 'local' },
  ], 12), 'n:2,2', 'n:5,2');

  const forward = direct.getEdge('e:n:2,2>n:3,2');
  const reverse = direct.getEdge('e:n:3,2>n:2,2');
  assert.ok(forward && reverse);
  assert.equal(forward.roadType, 'local');
  assert.equal(forward.capacityPerMinute, 60);
  assert.equal(reverse.roadType, 'collector');
  assert.equal(reverse.capacityPerMinute, 120);
});

test('four-way intersection projection preserves every V7 node edge and route choice', () => {
  parity(roads([
    { x: 5, y: 4, type: 'collector' },
    { x: 4, y: 5, type: 'local' },
    { x: 5, y: 5, type: 'arterial' },
    { x: 6, y: 5, type: 'collector' },
    { x: 5, y: 6, type: 'local' },
  ], 13), 'n:5,4', 'n:6,5');
});

test('V7 compatibility capacity reconstruction does not enumerate turn movements', () => {
  const source = new LegacyRoadNetworkAdapter().projectAuthorityIfNeeded(roads([
    { x: 5, y: 4, type: 'collector' },
    { x: 4, y: 5, type: 'local' },
    { x: 5, y: 5, type: 'arterial' },
    { x: 6, y: 5, type: 'collector' },
    { x: 5, y: 6, type: 'local' },
  ], 15));
  let movementIterations = 0;
  const movements = new Proxy([...source.authority.movements], {
    get(target, property, receiver) {
      if (property === Symbol.iterator) movementIterations += 1;
      return Reflect.get(target, property, receiver);
    },
  });

  const projection = new LegacyTransportationGraphAdapter().project({
    ...source,
    authority: { ...source.authority, movements },
  });

  assert.ok(projection.edges.length > 0);
  assert.equal(movementIterations, 0, 'V7 graph capacity depends on lanes, not movement enumeration');
});

test('road removal rebuilds both graphs to the same surviving topology and revision source', () => {
  const roadSystem = roads([
    { x: 1, y: 7, type: 'arterial' },
    { x: 2, y: 7, type: 'arterial' },
    { x: 3, y: 7, type: 'collector' },
    { x: 4, y: 7, type: 'local' },
  ], 20);

  parity(roadSystem, 'n:1,7', 'n:4,7');
  assert.ok(roadSystem.remove(4, 7));
  const { direct, projected } = parity(roadSystem, 'n:1,7', 'n:3,7');
  assert.equal(direct.getNode('n:4,7'), undefined);
  assert.equal(projected.getNode('n:4,7'), undefined);
  assert.equal(direct.sourceRoadRevision, 21);
  assert.equal(projected.sourceRoadRevision, 21);
});

// Folded from transport3r-production-cutover.test.ts: block-scoped so its helpers stay local.
{
  function flat(width = 9, height = 9): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass",
    }));
    return new TerrainGrid(width, height, cells);
  }

  test("production SimulationCore cuts intersection authority over while legacy remains an oracle", () => {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
    });
    const legacy = new LegacySimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
    });

    assert.ok(core.intersections instanceof MovementAwareIntersectionAdapter);
    assert.equal(
      legacy.intersections instanceof MovementAwareIntersectionAdapter,
      false,
    );
    assert.ok(core.transportation3R);
  });

  test("production legacy-shaped intersection facade and 3R movement queues are the same live authority", () => {
    const core = new SimulationCore({
      terrain: flat(),
      startingFunds: 1_000_000,
    });
    assert.equal(
      core.buildRoad(
        [
          { x: 2, y: 4 },
          { x: 3, y: 4 },
          { x: 4, y: 4 },
          { x: 5, y: 4 },
          { x: 6, y: 4 },
        ],
        "local",
      ).ok,
      true,
    );
    assert.equal(
      core.buildRoad(
        [
          { x: 4, y: 2 },
          { x: 4, y: 3 },
          { x: 4, y: 4 },
          { x: 4, y: 5 },
          { x: 4, y: 6 },
        ],
        "local",
      ).ok,
      true,
    );
    core.transportation3R.refreshNetwork(core.roads, core.transportationGraph);

    const movement = core.transportation3R
      .networkSnapshot()
      .movements.find(
        (candidate) => candidate.allowed && candidate.turnKind === "through",
      );
    assert.ok(movement);
    const nodeId = core.transportation3R.legacyNodeIdForJunction(
      movement.junctionId,
    );
    const incomingEdgeId = core.transportation3R.legacyEdgeIdForCarriageway(
      movement.fromCarriagewayId,
    );
    const outgoingEdgeId = core.transportation3R.legacyEdgeIdForCarriageway(
      movement.toCarriagewayId,
    );
    assert.ok(nodeId && incomingEdgeId && outgoingEdgeId);

    core.intersections.enqueue(
      nodeId,
      incomingEdgeId,
      {
        vehicleId: "vehicle:cutover",
        travelerWeight: 1,
        queuedTick: 10,
      },
      outgoingEdgeId,
    );

    assert.equal(
      core.transportation3R.intersections.queueLength(movement.junctionId),
      1,
    );
    assert.equal(core.intersections.queueLength(nodeId), 1);
    const legacyProjection = core.intersections.snapshot();
    assert.equal(
      legacyProjection[nodeId]?.[0]?.entries[0]?.vehicleId,
      "vehicle:cutover",
    );
  });
}
