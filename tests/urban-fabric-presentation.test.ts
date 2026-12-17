import test from "node:test";
import assert from "node:assert/strict";
import { SimulationCore } from "../src/simulation/core/SimulationCore.ts";
import { mapCadastralOverlay } from "../src/rendering/CadastralOverlayLayer.ts";
import { mapZoningEnvelope } from "../src/rendering/ZoningEnvelopeLayer.ts";
import { WorldRenderer } from "../src/rendering/WorldRenderer.ts";
import { OverlayRenderPass } from "../src/rendering/passes/OverlayRenderPass.ts";
import { IsometricCamera } from "../src/rendering/isometric/IsometricCamera.ts";
import { inspectParcelAt, inspectParcelJourney } from "../src/ui/Inspector.ts";
import { ParcelInspector } from "../src/ui/ParcelInspector.ts";
import { ToolController } from "../src/ui/ToolController.ts";
import {
  TerrainGrid,
  type TerrainCell,
} from "../src/world/terrain/TerrainGrid.ts";
import { serializeCore } from "../src/save/save.ts";

function flatTerrain(width = 8, height = 8): TerrainGrid {
  const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
    elevation: 0.5,
    water: false,
    buildable: true,
    biome: "grass" as const,
  }));
  return new TerrainGrid(width, height, cells);
}

function coreFixture(): SimulationCore {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 150_000,
    seed: 17,
  });
  assert.equal(core.buildRoad([{ x: 3, y: 4 }], "local").ok, true);
  assert.equal(core.paintZone([{ x: 3, y: 3 }], "residential").painted, 1);
  const parcel = core.cadastre.listParcels()[0];
  assert.ok(parcel);
  core.zoning.assignParcel(parcel.id, "R2");
  return core;
}

function canvasStub(): HTMLCanvasElement {
  return {
    getContext: () => ({}) as CanvasRenderingContext2D,
    getBoundingClientRect: () => ({
      x: 0,
      y: 0,
      left: 0,
      top: 0,
      right: 800,
      bottom: 600,
      width: 800,
      height: 600,
      toJSON: () => ({}),
    }),
  } as unknown as HTMLCanvasElement;
}

function recordingContext(): Readonly<{
  ctx: CanvasRenderingContext2D;
  strokes: () => number;
  fills: () => number;
  labels: () => readonly string[];
}> {
  let strokeCount = 0;
  let fillCount = 0;
  const text: string[] = [];
  const ctx = {
    save: () => undefined,
    restore: () => undefined,
    beginPath: () => undefined,
    closePath: () => undefined,
    moveTo: () => undefined,
    lineTo: () => undefined,
    arc: () => undefined,
    stroke: () => {
      strokeCount += 1;
    },
    fill: () => {
      fillCount += 1;
    },
    fillRect: () => {
      fillCount += 1;
    },
    strokeRect: () => {
      strokeCount += 1;
    },
    fillText: (value: string) => {
      text.push(value);
    },
    setLineDash: () => undefined,
    globalAlpha: 1,
    fillStyle: "",
    strokeStyle: "",
    lineWidth: 1,
    font: "",
    textAlign: "center",
    textBaseline: "middle",
  } as unknown as CanvasRenderingContext2D;
  return {
    ctx,
    strokes: () => strokeCount,
    fills: () => fillCount,
    labels: () => text,
  };
}

test("meter coordinates project consistently with legacy cell coordinates", () => {
  const core = coreFixture();
  const renderer = new WorldRenderer(canvasStub());
  const meters = renderer.worldMetersToCanvas({ x: 20, y: 40 }, core);
  const cells = renderer.worldToCanvas(1, 2, core);
  assert.deepEqual(meters, cells);
});

test("parcel meter edges project around the legacy cell center", () => {
  const core = coreFixture();
  const renderer = new WorldRenderer(canvasStub());
  assert.deepEqual(
    renderer.parcelMetersToCanvas({ x: 30, y: 50 }, core),
    renderer.worldToCanvas(1, 2, core),
  );
  assert.deepEqual(
    renderer.parcelMetersToCanvas({ x: 20, y: 40 }, core),
    renderer.worldToCanvas(0.5, 1.5, core),
  );
});

test("parcel inspector exposes zoning capacity condition and redevelopment drivers", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;
  const html = new ParcelInspector().render(parcel.id, core);

  for (const label of [
    "Area",
    "Frontage",
    "District",
    "Allowed FAR",
    "Effective FAR",
    "Height",
    "Coverage",
    "Condition",
    "Redevelopment pressure",
    "Lineage",
  ]) {
    assert.match(html, new RegExp(label, "i"));
  }
  assert.match(html, /R2/);
});

test("parcel inspector escapes dynamic ownership text", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;
  core.propertyMarket.restore({
    holdings: [
      {
        parcelId: parcel.id,
        ownerId: "<script>alert(1)</script>",
        reservationValue: 125_000,
      },
    ],
    transactions: [],
    nextTransactionId: 1,
  });

  const html = new ParcelInspector().render(parcel.id, core);
  assert.doesNotMatch(html, /<script>alert\(1\)<\/script>/);
  assert.match(html, /&lt;script&gt;alert\(1\)&lt;\/script&gt;/);
});

test("parcel inspector reports live road frontage without changing the city", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;
  const before = JSON.stringify(serializeCore(core));
  const html = new ParcelInspector().render(parcel.id, core);
  assert.match(html, /Road frontage status/);
  assert.match(html, /Referenced road present/);
  assert.match(html, /does not establish route connectivity/i);
  assert.equal(JSON.stringify(serializeCore(core)), before);

  core.roads.remove(3, 4);
  const afterRemoval = new ParcelInspector().render(parcel.id, core);
  assert.match(afterRemoval, /Referenced road missing/);
  assert.match(afterRemoval, /inspect or restore the road/i);
});

test("parcel inspector distinguishes absent recorded frontage from a missing road", () => {
  const core = coreFixture();
  const snapshot = core.cadastre.snapshot();
  const parcel = snapshot.parcels[0]!;
  core.cadastre.replaceSnapshot({
    ...snapshot,
    parcels: snapshot.parcels.map((item) =>
      item.id === parcel.id
        ? { ...item, frontageEdgeIds: [], accessEdgeIds: [] }
        : item,
    ),
  });
  const html = new ParcelInspector().render(parcel.id, core);
  assert.match(html, /No recorded road frontage/);
  assert.match(html, /does not rule out other access/i);
});

test("inspect tool resolves the canonical parcel beneath a legacy cell", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;
  const tools = new ToolController();

  assert.equal(tools.parcelIdAt(core, 3, 3), parcel.id);
  assert.equal(tools.parcelIdAt(core, 0, 0), null);
});

test("TRN-07 parcel journey uses real frontage and stays read-only", () => {
  const core = coreFixture();
  assert.equal(
    core.buildRoad(
      [
        { x: 4, y: 4 },
        { x: 5, y: 4 },
      ],
      "local",
    ).ok,
    true,
  );
  assert.equal(core.paintZone([{ x: 5, y: 3 }], "residential").painted, 1);
  core.step(1);
  const tools = new ToolController();
  const origin = tools.parcelIdAt(core, 3, 3);
  const destination = tools.parcelIdAt(core, 5, 3);
  assert.ok(origin && destination && origin !== destination);
  const before = serializeCore(core);
  const rows = inspectParcelJourney(core, origin, destination);
  assert.match(rows.join(" "), /walking/i);
  assert.match(rows.join(" "), /36/);
  assert.match(rows.join(" "), /Cycling: 20 m/);
  assert.deepEqual(serializeCore(core), before);
  assert.match(
    inspectParcelJourney(core, origin, "missing").join(" "),
    /parcel/i,
  );
  assert.match(
    inspectParcelJourney(core, origin, origin).join(" "),
    /different/i,
  );
  const snapshot = core.cadastre.snapshot();
  core.cadastre.replaceSnapshot({
    ...snapshot,
    parcels: snapshot.parcels.map((parcel) =>
      parcel.id === destination
        ? { ...parcel, frontageEdgeIds: [], accessEdgeIds: [] }
        : parcel,
    ),
  });
  assert.match(
    inspectParcelJourney(core, origin, destination).join(" "),
    /no road frontage/i,
  );
});

test("inspector routes a clicked parcel to canonical parcel details", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;

  const html = inspectParcelAt(core, 3, 3);
  assert.ok(html);
  assert.match(
    html,
    new RegExp(parcel.id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")),
  );
  assert.match(html, /R2/);
  assert.equal(inspectParcelAt(core, 0, 0), null);
});

test("cadastral overlay exposes deterministic parcel boundaries and frontage", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;
  const snapshot = mapCadastralOverlay(core);
  const presented = snapshot.parcels.find(
    (item) => item.parcelId === parcel.id,
  );

  assert.ok(presented);
  assert.deepEqual(presented.boundary, core.cadastre.parcelPolygon(parcel.id));
  assert.equal(presented.frontage.length, parcel.frontageEdgeIds.length);
  assert.equal(snapshot.parcels[0]?.parcelId, parcel.id);
});

test("zoning envelope overlay exposes legal footprint and dimensional capacity", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;
  const snapshot = mapZoningEnvelope(core, parcel.id);

  assert.equal(snapshot.parcelId, parcel.id);
  assert.equal(snapshot.districtId, "R2");
  assert.deepEqual(
    snapshot.parcelBoundary,
    core.cadastre.parcelPolygon(parcel.id),
  );
  assert.ok(snapshot.buildableFootprint.length > 0);
  assert.ok(snapshot.maxHeightMeters > 0);
  assert.ok(snapshot.effectiveFAR > 0);
});

test("urban fabric overlay pass draws canonical cadastre and selected zoning envelope", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;
  const pass = new OverlayRenderPass();
  const camera = new IsometricCamera();

  const cadastre = recordingContext();
  pass.draw(
    cadastre.ctx,
    core,
    camera,
    "none",
    "none",
    "none",
    "none",
    "cadastre",
    parcel.id,
  );
  assert.ok(
    cadastre.strokes() > 0,
    "cadastre mode should stroke canonical parcel/frontage geometry",
  );

  const zoning = recordingContext();
  pass.draw(
    zoning.ctx,
    core,
    camera,
    "none",
    "none",
    "none",
    "none",
    "zoning-envelope",
    parcel.id,
  );
  assert.ok(
    zoning.strokes() > 0,
    "zoning envelope should stroke parcel and legal footprint",
  );
  assert.ok(
    zoning.fills() > 0,
    "zoning envelope should fill setback/buildable areas",
  );
  assert.ok(
    zoning.labels().some((label) => /m$/.test(label)),
    "zoning envelope should label legal height",
  );
});

test("parcel inspector shows derived parking required provided and shortfall", () => {
  const core = coreFixture();
  const parcel = core.cadastre.listParcels()[0]!;
  const html = new ParcelInspector().render(parcel.id, core);
  // R2 on the 400 m2 parcel: max GFA 352 m2 at 1 space/100 m2 -> 4 required;
  // uncovered area at max footprint provides 8 surface spaces plus 3 curb
  // spaces from the 20 m frontage, so no shortfall.
  assert.match(html, /Parking required \(max envelope\)<\/dt><dd>4 spaces/);
  assert.match(html, /Parking provided \(max footprint\)<\/dt><dd>11 spaces/);
  assert.match(html, /Parking provided \(curb frontage\)<\/dt><dd>3 spaces/);
  assert.match(html, /Parking shortfall \(max envelope\)<\/dt><dd>0 spaces/);
});

test("MOB-04 plans a ride over existing neighborhood roads without mutating the city", () => {
  const core = new SimulationCore({
    terrain: flatTerrain(),
    startingFunds: 150_000,
  });
  assert.ok(
    core.buildRoad(
      [
        { x: 1, y: 3 },
        { x: 2, y: 3 },
      ],
      "local",
    ).ok,
  );
  assert.ok(core.buildRoad([{ x: 3, y: 3 }], "arterial").ok);
  assert.ok(
    core.buildRoad(
      [
        { x: 4, y: 3 },
        { x: 5, y: 3 },
      ],
      "local",
    ).ok,
  );
  const graph = core.transportationGraph;
  const routing = core.transportation3R;
  const from = ["n:1,3"];
  const to = ["n:5,3"];
  assert.equal(routing.previewBicycleJourney(graph, from, to), null);
  assert.ok(
    core.buildRoad(
      [
        { x: 2, y: 4 },
        { x: 3, y: 4 },
        { x: 4, y: 4 },
      ],
      "collector",
    ).ok,
  );
  const before = serializeCore(core);
  const plan = routing.previewBicycleJourney(graph, from, to);
  assert.ok(plan);
  assert.equal(plan.distanceMeters, 60);
  assert.ok(plan.estimatedTicks > 0);
  assert.deepEqual(plan.nodeIds, [
    "n:1,3",
    "n:2,3",
    "n:2,4",
    "n:3,4",
    "n:4,4",
    "n:4,3",
    "n:5,3",
  ]);
  assert.deepEqual(
    routing.previewBicycleJourney(graph, ["invalid", ...from], to),
    plan,
  );
  assert.deepEqual(serializeCore(core), before);
  const closed = routing.carriagewayIdForLegacyEdge("e:n:2,4>n:3,4");
  assert.ok(closed);
  routing.dynamicRouting.updateState({ blockedCarriagewayIds: [closed] });
  assert.equal(routing.previewBicycleJourney(graph, from, to), null);
  assert.ok(routing.previewBicycleJourney(graph, to, from));
  assert.equal(routing.previewBicycleJourney(graph, ["n:3,3"], to), null);
});
