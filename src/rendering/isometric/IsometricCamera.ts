import {
  DEFAULT_ISO_METRICS,
  diamondContains,
  inverseProjectPoint,
  inverseRotateWorldPoint,
  projectRotatedPoint,
  rotateWorldPoint,
  rotatedWorldSize,
  type IsoMetrics,
  type Point,
  type QuarterTurn,
  type WorldSize,
} from './IsometricProjection.ts';

const FOCUS_DURATION_MS = 280;

type FocusMove = Readonly<{
  target: Point;
  startOffset: Point;
  startedAtMs: number;
}>;

export class IsometricCamera {
  private readonly metrics: IsoMetrics;
  private zoomValue = 1;
  private quarterTurnValue: QuarterTurn = 0;
  private panX = 36;
  private panY = 36;
  private focusMove: FocusMove | null = null;

  constructor(metrics: IsoMetrics = DEFAULT_ISO_METRICS) {
    if (!(metrics.tileWidth > 0) || !(metrics.tileHeight > 0)) throw new Error('isometric tile metrics must be positive');
    this.metrics = metrics;
  }

  get zoom(): number { return this.zoomValue; }
  get quarterTurns(): QuarterTurn { return this.quarterTurnValue; }
  get tileWidth(): number { return this.metrics.tileWidth * this.zoomValue; }
  get tileHeight(): number { return this.metrics.tileHeight * this.zoomValue; }

  get focusInProgress(): boolean { return this.focusMove !== null; }

  /** Place a world point at a viewport anchor, immediately or with timed pan only. */
  focusOn(target: Point, size: WorldSize, anchor: Point, startedAtMs?: number): void {
    if (![target.x, target.y, anchor.x, anchor.y].every(Number.isFinite)) return;
    const point = this.worldToCanvas(target.x, target.y, size);
    const startOffset = { x: point.x - anchor.x, y: point.y - anchor.y };
    if (startedAtMs === undefined || !Number.isFinite(startedAtMs) ||
      (startOffset.x === 0 && startOffset.y === 0)) {
      this.cancelFocus();
      this.placeFocus(target, size, anchor, startOffset, 0);
      return;
    }
    this.focusMove = { target: { ...target }, startOffset, startedAtMs };
  }

  advanceFocus(nowMs: number, size: WorldSize, anchor: Point, reduceMotion = false): void {
    const move = this.focusMove;
    if (!move || !Number.isFinite(nowMs) || !Number.isFinite(anchor.x) || !Number.isFinite(anchor.y)) return;
    const t = reduceMotion ? 1 : Math.min(1, Math.max(0, (nowMs - move.startedAtMs) / FOCUS_DURATION_MS));
    // Smoothstep eases both the start and stop without overshooting.
    this.placeFocus(move.target, size, anchor, move.startOffset, 1 - t * t * (3 - 2 * t));
    if (t === 1) this.cancelFocus();
  }

  cancelFocus(): void { this.focusMove = null; }

  private placeFocus(target: Point, size: WorldSize, anchor: Point, offset: Point, remaining: number): void {
    const logical = this.worldToLogical(target.x, target.y, size);
    this.panX = anchor.x + offset.x * remaining - logical.x * this.zoomValue;
    this.panY = anchor.y + offset.y * remaining - logical.y * this.zoomValue;
  }

  pan(dx: number, dy: number): void {
    if (!Number.isFinite(dx) || !Number.isFinite(dy)) return;
    this.cancelFocus();
    this.panX += dx;
    this.panY += dy;
  }

  zoomBy(factor: number, anchorX: number, anchorY: number): void {
    if (!(factor > 0) || !Number.isFinite(factor) || !Number.isFinite(anchorX) || !Number.isFinite(anchorY)) return;
    this.cancelFocus();
    const before = this.zoomValue;
    const next = Math.max(0.45, Math.min(2.5, before * factor));
    if (next === before) return;
    const ratio = next / before;
    this.zoomValue = next;
    this.panX = anchorX - (anchorX - this.panX) * ratio;
    this.panY = anchorY - (anchorY - this.panY) * ratio;
  }

  rotate(direction: -1 | 1): void {
    this.cancelFocus();
    this.quarterTurnValue = (((this.quarterTurnValue + direction) % 4 + 4) % 4) as QuarterTurn;
  }

  rotateAroundCanvasPoint(direction: -1 | 1, size: WorldSize, anchor: Point): void {
    if (!Number.isFinite(anchor.x) || !Number.isFinite(anchor.y)) {
      this.rotate(direction);
      return;
    }
    const worldAnchor = this.canvasToWorldPoint(anchor.x, anchor.y, size);
    this.rotate(direction);
    const after = this.worldToCanvas(worldAnchor.x, worldAnchor.y, size);
    this.panX += anchor.x - after.x;
    this.panY += anchor.y - after.y;
  }

  worldToCanvas(x: number, y: number, size: WorldSize): Point {
    if (!Number.isFinite(x) || !Number.isFinite(y)) return { x: Number.NaN, y: Number.NaN };
    const rotated = rotateWorldPoint(x, y, size, this.quarterTurnValue);
    const projected = projectRotatedPoint(rotated.x, rotated.y, this.metrics);
    const offset = this.logicalMapOffset(size);
    return {
      x: this.panX + (offset.x + projected.x) * this.zoomValue,
      y: this.panY + (offset.y + projected.y) * this.zoomValue,
    };
  }

  /**
   * Zoom- and pan-independent map position (canvas = pan + logical * zoom).
   * Retained GPU layers place sprites in this frame and apply pan/zoom as a
   * single container transform, so camera moves never rebuild the scene.
   */
  worldToLogical(x: number, y: number, size: WorldSize): Point {
    const rotated = rotateWorldPoint(x, y, size, this.quarterTurnValue);
    const projected = projectRotatedPoint(rotated.x, rotated.y, this.metrics);
    const offset = this.logicalMapOffset(size);
    return { x: offset.x + projected.x, y: offset.y + projected.y };
  }

  /** Translation applied after scaling logical coordinates by `zoom`. */
  get panOffset(): Point { return { x: this.panX, y: this.panY }; }

  canvasToCell(canvasX: number, canvasY: number, size: WorldSize): { x: number; y: number } | null {
    if (!Number.isFinite(canvasX) || !Number.isFinite(canvasY)) return null;
    const offset = this.logicalMapOffset(size);
    const logicalX = (canvasX - this.panX) / this.zoomValue - offset.x;
    const logicalY = (canvasY - this.panY) / this.zoomValue - offset.y;
    const continuous = inverseProjectPoint(logicalX, logicalY, this.metrics);
    const rx = Math.floor(continuous.x + 0.5);
    const ry = Math.floor(continuous.y + 0.5);
    const rotatedSize = rotatedWorldSize(size, this.quarterTurnValue);
    if (rx < 0 || ry < 0 || rx >= rotatedSize.width || ry >= rotatedSize.height) return null;

    const center = projectRotatedPoint(rx, ry, this.metrics);
    if (!diamondContains(logicalX - center.x, logicalY - center.y, this.metrics)) return null;
    const world = inverseRotateWorldPoint(rx, ry, size, this.quarterTurnValue);
    const x = Math.round(world.x);
    const y = Math.round(world.y);
    return x >= 0 && y >= 0 && x < size.width && y < size.height ? { x, y } : null;
  }

  tileCenter(x: number, y: number, size: WorldSize): Point {
    return this.worldToCanvas(x, y, size);
  }

  tilePolygon(x: number, y: number, size: WorldSize): readonly Point[] {
    const center = this.tileCenter(x, y, size);
    const halfW = this.tileWidth / 2;
    const halfH = this.tileHeight / 2;
    return Object.freeze([
      { x: center.x, y: center.y - halfH },
      { x: center.x + halfW, y: center.y },
      { x: center.x, y: center.y + halfH },
      { x: center.x - halfW, y: center.y },
    ]);
  }

  private canvasToWorldPoint(canvasX: number, canvasY: number, size: WorldSize): Point {
    const offset = this.logicalMapOffset(size);
    const logicalX = (canvasX - this.panX) / this.zoomValue - offset.x;
    const logicalY = (canvasY - this.panY) / this.zoomValue - offset.y;
    const rotated = inverseProjectPoint(logicalX, logicalY, this.metrics);
    return inverseRotateWorldPoint(rotated.x, rotated.y, size, this.quarterTurnValue);
  }

  private logicalMapOffset(size: WorldSize): Point {
    const rotated = rotatedWorldSize(size, this.quarterTurnValue);
    return {
      x: rotated.height * this.metrics.tileWidth / 2,
      y: this.metrics.tileHeight / 2,
    };
  }
}
