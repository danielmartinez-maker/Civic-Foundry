import { artScale } from "../assets/AssetManifestValidation.ts";
import type { AssetManifestEntry } from "../assets/AssetTypes.ts";
import type { Point } from "./IsometricProjection.ts";

export type Viewport = Readonly<{ width: number; height: number }>;

export function isProjectedDiamondVisible(
  center: Point,
  tileWidth: number,
  tileHeight: number,
  viewport: Viewport,
  margin = 32,
): boolean {
  const halfW = tileWidth / 2;
  const halfH = tileHeight / 2;
  return (
    center.x + halfW >= -margin &&
    center.x - halfW <= viewport.width + margin &&
    center.y + halfH >= -margin &&
    center.y - halfH <= viewport.height + margin
  );
}

export function isProjectedSpriteVisible(
  anchor: Point,
  entry: AssetManifestEntry,
  displayScale: number,
  viewport: Viewport,
  margin = 32,
): boolean {
  const scale = displayScale * 2 * artScale(entry);
  const left = anchor.x - entry.anchor.x * scale;
  const top = anchor.y - entry.anchor.y * scale;
  const right = left + entry.sourceRect.width * scale;
  const bottom = top + entry.sourceRect.height * scale;
  return (
    right >= -margin &&
    left <= viewport.width + margin &&
    bottom >= -margin &&
    top <= viewport.height + margin
  );
}

/** Logical map-space bounds, independent of camera pan and zoom. */
export type LogicalBounds = Readonly<{
  left: number;
  top: number;
  right: number;
  bottom: number;
}>;

const DECORATIVE_DETAIL_MIN_ZOOM = 0.65;

/**
 * Conservative inclusive AABB test for retained drawables. An individual
 * sprite's full anchor-relative bounds must be tested even when its coarse
 * spatial bucket overlaps the view: tall art can cross bucket boundaries.
 * Decorative objects may be omitted at overview zoom, but infrastructure,
 * buildings and interactive objects remain visible.
 */
export function isRetainedDrawableVisible(
  bounds: LogicalBounds,
  view: LogicalBounds,
  zoom: number,
  decorative: boolean,
): boolean {
  return (
    (!decorative || zoom >= DECORATIVE_DETAIL_MIN_ZOOM) &&
    bounds.right >= view.left &&
    bounds.left <= view.right &&
    bounds.bottom >= view.top &&
    bounds.top <= view.bottom
  );
}
