import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_ISO_METRICS,
  inverseProjectPoint,
  inverseRotateWorldPoint,
  projectRotatedPoint,
  rotateWorldPoint,
  sameCellSelection,
  sameCellPath,
} from "../src/rendering/isometric/IsometricProjection.ts";
import { IsometricCamera } from "../src/rendering/isometric/IsometricCamera.ts";
import * as Culling from "../src/rendering/isometric/IsometricCulling.ts";

const size = { width: 40, height: 24 } as const;

test("uses the 64x32 2:1 contract", () => {
  assert.deepEqual(DEFAULT_ISO_METRICS, { tileWidth: 64, tileHeight: 32 });
  assert.deepEqual(projectRotatedPoint(1, 0), { x: 32, y: 16 });
  assert.deepEqual(projectRotatedPoint(0, 1), { x: -32, y: 16 });
});

test("projection round-trips fractional points", () => {
  const p = projectRotatedPoint(7.25, 11.75);
  const world = inverseProjectPoint(p.x, p.y);
  assert.ok(Math.abs(world.x - 7.25) < 1e-9);
  assert.ok(Math.abs(world.y - 11.75) < 1e-9);
});

test("all quarter turns round-trip authoritative coordinates", () => {
  for (const turn of [0, 1, 2, 3] as const) {
    const r = rotateWorldPoint(6, 9, size, turn);
    assert.deepEqual(inverseRotateWorldPoint(r.x, r.y, size, turn), {
      x: 6,
      y: 9,
    });
  }
});

test("camera projected centers pick the same authoritative cell across rotations", () => {
  const camera = new IsometricCamera();
  const cells = [
    { x: 0, y: 0 },
    { x: 39, y: 0 },
    { x: 0, y: 23 },
    { x: 39, y: 23 },
    { x: 6, y: 9 },
  ];
  for (let turn = 0; turn < 4; turn += 1) {
    for (const cell of cells) {
      const p = camera.tileCenter(cell.x, cell.y, size);
      assert.deepEqual(camera.canvasToCell(p.x, p.y, size), cell);
    }
    camera.rotate(1);
  }
});

test("viewport-focused rotation keeps the focus world point at the same canvas position", () => {
  const camera = new IsometricCamera();
  const focusWorld = { x: 10, y: 15 };
  const focusCanvas = camera.worldToCanvas(focusWorld.x, focusWorld.y, size);
  camera.rotateAroundCanvasPoint(1, size, focusCanvas);
  const after = camera.worldToCanvas(focusWorld.x, focusWorld.y, size);
  assert.ok(Math.abs(after.x - focusCanvas.x) < 1e-9);
  assert.ok(Math.abs(after.y - focusCanvas.y) < 1e-9);
  assert.deepEqual(camera.canvasToCell(after.x, after.y, size), focusWorld);
});

test("camera rejects points outside the projected map", () => {
  const camera = new IsometricCamera();
  assert.equal(camera.canvasToCell(-1000, -1000, size), null);
});

test("zoom remains clamped and cursor anchored", () => {
  const camera = new IsometricCamera();
  const anchor = camera.tileCenter(6, 9, size);
  camera.zoomBy(1.12, anchor.x, anchor.y);
  const after = camera.tileCenter(6, 9, size);
  assert.ok(Math.abs(after.x - anchor.x) < 1e-9);
  assert.ok(Math.abs(after.y - anchor.y) < 1e-9);
  camera.zoomBy(100, anchor.x, anchor.y);
  assert.equal(camera.zoom, 2.5);
  camera.zoomBy(0.0001, anchor.x, anchor.y);
  assert.equal(camera.zoom, 0.45);
});

test("selection geometry ignores equivalent pointer updates but detects visible changes", () => {
  const start = { x: 4, y: 2 };
  const end = { x: 5, y: 2 };
  assert.equal(sameCellSelection(start, { ...start }), true);
  assert.equal(sameCellSelection(start, end), false);
  assert.equal(sameCellSelection(start, null), false);
  assert.equal(sameCellSelection(null, null), true);
  assert.equal(sameCellPath([start, end], [{ ...start }, { ...end }]), true);
  assert.equal(sameCellPath([start, end], [end, start]), false);
  assert.equal(sameCellPath([start, end], [start]), false);
  assert.equal(sameCellPath([], []), true);
});

type LogicalBounds = Readonly<{
  left: number;
  top: number;
  right: number;
  bottom: number;
}>;

function drawableVisibility(): (
  bounds: LogicalBounds,
  view: LogicalBounds,
  zoom: number,
  decorative: boolean,
) => boolean {
  const candidate: unknown = Reflect.get(Culling, "isRetainedDrawableVisible");
  assert.equal(
    typeof candidate,
    "function",
    "the retained drawable culling contract must be exported",
  );
  return candidate as (
    bounds: LogicalBounds,
    view: LogicalBounds,
    zoom: number,
    decorative: boolean,
  ) => boolean;
}

test("retained drawables cull by actual sprite bounds, including tall sprites and touching edges", () => {
  const visible = drawableVisibility();
  const view = { left: 100, top: 50, right: 300, bottom: 200 };
  assert.equal(
    visible({ left: 130, top: 60, right: 180, bottom: 90 }, view, 1, false),
    true,
  );
  assert.equal(
    visible({ left: 80, top: -150, right: 120, bottom: 51 }, view, 1, false),
    true,
    "tall art crossing the viewport remains visible",
  );
  assert.equal(
    visible({ left: 0, top: 0, right: 100, bottom: 50 }, view, 1, false),
    true,
    "touching the boundary is visible",
  );
  assert.equal(
    visible({ left: 0, top: 0, right: 99.99, bottom: 49.99 }, view, 1, false),
    false,
  );
  assert.equal(
    visible({ left: 310, top: 60, right: 330, bottom: 100 }, view, 1, false),
    false,
  );
});

test("zoom level of detail only hides decorative sprites and does not mutate culling inputs", () => {
  const visible = drawableVisibility();
  const view = Object.freeze({ left: 0, top: 0, right: 100, bottom: 100 });
  const inside = Object.freeze({ left: 20, top: 20, right: 40, bottom: 40 });
  const snapshot = JSON.stringify({ view, inside });
  assert.equal(
    visible(inside, view, 0.45, false),
    true,
    "buildings and roads remain visible at minimum zoom",
  );
  assert.equal(
    visible(inside, view, 0.45, true),
    false,
    "trees drop out at overview zoom",
  );
  assert.equal(visible(inside, view, 0.6499, true), false);
  assert.equal(
    visible(inside, view, 0.65, true),
    true,
    "decorative detail returns at the threshold",
  );
  assert.equal(visible(inside, view, 2.5, true), true);
  assert.equal(
    visible(
      { left: -100, top: -100, right: -10, bottom: -10 },
      view,
      2.5,
      true,
    ),
    false,
  );
  assert.equal(
    JSON.stringify({ view, inside }),
    snapshot,
    "culling never changes input state",
  );
  for (let i = 0; i < 10; i += 1)
    assert.equal(
      visible(inside, view, 0.65, true),
      true,
      "repeated calculations are stable",
    );
});

function assertCanvasPoint(
  actual: { x: number; y: number },
  expected: { x: number; y: number },
): void {
  assert.ok(
    Math.abs(actual.x - expected.x) < 1e-8 &&
      Math.abs(actual.y - expected.y) < 1e-8,
    `expected (${expected.x}, ${expected.y}), got (${actual.x}, ${actual.y})`,
  );
}

test("map focus eases between positions and uses the current viewport center", () => {
  const camera = new IsometricCamera();
  const target = { x: 12, y: 7 };
  const center = { x: 600, y: 360 };
  camera.rotate(1);
  camera.zoomBy(1.3, center.x, center.y);
  const before = camera.worldToCanvas(target.x, target.y, size);
  assert.equal(
    typeof camera.focusOn,
    "function",
    "camera must support map focus",
  );
  camera.focusOn(target, size, center, 100);
  assertCanvasPoint(camera.worldToCanvas(target.x, target.y, size), before);
  camera.advanceFocus(240, size, center);
  assertCanvasPoint(camera.worldToCanvas(target.x, target.y, size), {
    x: (before.x + center.x) / 2,
    y: (before.y + center.y) / 2,
  });

  const resized = { x: 420, y: 275 };
  camera.advanceFocus(450, size, resized);
  assert.equal(camera.focusInProgress, false);
  const end = camera.worldToCanvas(target.x, target.y, size);
  assertCanvasPoint(end, resized);
  assert.deepEqual(camera.canvasToCell(end.x, end.y, size), target);
  assert.equal(camera.zoom, 1.3);
  assert.equal(camera.quarterTurns, 1);

  const finished = camera.panOffset;
  camera.advanceFocus(600, size, center);
  assert.deepEqual(
    camera.panOffset,
    finished,
    "idle focus cannot move the view",
  );
});

test("retargeted focus starts without a jump and reduced motion snaps to its destination", () => {
  const camera = new IsometricCamera();
  const center = { x: 560, y: 350 };
  camera.focusOn({ x: 26, y: 3 }, size, center, 100);
  camera.advanceFocus(240, size, center);
  const beforeRetarget = camera.panOffset;
  const next = { x: 10, y: 12 };
  camera.focusOn(next, size, center, 240);
  assert.deepEqual(camera.panOffset, beforeRetarget);
  camera.advanceFocus(250, size, center, true);
  assert.equal(camera.focusInProgress, false);
  assertCanvasPoint(camera.worldToCanvas(next.x, next.y, size), center);

  const snap = { x: 1, y: 1 };
  camera.focusOn(snap, size, center);
  assert.equal(camera.focusInProgress, false);
  assertCanvasPoint(camera.worldToCanvas(snap.x, snap.y, size), center);
});

test("manual pan, zoom, rotation and cancellation leave no focus motion behind", () => {
  const target = { x: 26, y: 3 };
  const center = { x: 560, y: 350 };
  for (const interrupt of [
    (camera: IsometricCamera) => camera.pan(28, -4),
    (camera: IsometricCamera) => camera.zoomBy(1.12, center.x, center.y),
    (camera: IsometricCamera) =>
      camera.rotateAroundCanvasPoint(1, size, center),
    (camera: IsometricCamera) => camera.cancelFocus(),
  ]) {
    const camera = new IsometricCamera();
    camera.focusOn(target, size, center, 100);
    camera.advanceFocus(240, size, center);
    assert.equal(camera.focusInProgress, true);
    interrupt(camera);
    assert.equal(camera.focusInProgress, false);
    const stopped = camera.worldToCanvas(target.x, target.y, size);
    camera.advanceFocus(700, size, center);
    assert.deepEqual(camera.worldToCanvas(target.x, target.y, size), stopped);
  }
});
