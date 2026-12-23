import type {
  AssetManifest,
  AssetManifestEntry,
  AtlasDescriptor,
} from "./AssetTypes.ts";

/** Only project-owned, relative PNG atlas paths are permitted at preload time. */
export function isLocalAtlasUrl(url: string): boolean {
  return /^\.\/(?:[A-Za-z0-9_-]+\/)*[A-Za-z0-9_-]+\.png$/.test(url);
}

function validPixelRect(rect: AssetManifestEntry["sourceRect"]): boolean {
  return (
    [rect.x, rect.y, rect.width, rect.height].every(Number.isSafeInteger) &&
    rect.x >= 0 &&
    rect.y >= 0 &&
    rect.width > 0 &&
    rect.height > 0
  );
}

function framesOverlap(
  a: AssetManifestEntry["sourceRect"],
  b: AssetManifestEntry["sourceRect"],
): boolean {
  return (
    a.x < b.x + b.width &&
    b.x < a.x + a.width &&
    a.y < b.y + b.height &&
    b.y < a.y + a.height
  );
}

export function validateAssetManifest(manifest: AssetManifest): string[] {
  const errors: string[] = [];
  if (manifest.schemaVersion !== 1)
    errors.push(`unsupported schemaVersion: ${String(manifest.schemaVersion)}`);

  const atlasById = new Map<string, (typeof manifest.atlases)[number]>();
  for (const atlas of manifest.atlases) {
    if (!atlas.atlasId.trim()) errors.push("atlasId must be non-empty");
    if (atlasById.has(atlas.atlasId))
      errors.push(`duplicate atlasId: ${atlas.atlasId}`);
    if (
      !Number.isSafeInteger(atlas.width) ||
      atlas.width <= 0 ||
      !Number.isSafeInteger(atlas.height) ||
      atlas.height <= 0
    ) {
      errors.push(
        `atlas ${atlas.atlasId} dimensions must be finite positive integers`,
      );
    }
    if (!isLocalAtlasUrl(atlas.url))
      errors.push(`atlas ${atlas.atlasId} URL must be a local PNG path`);
    atlasById.set(atlas.atlasId, atlas);
  }

  const entryById = new Map<string, (typeof manifest.entries)[number]>();
  const framesByAtlas = new Map<string, AssetManifestEntry[]>();
  for (const entry of manifest.entries) {
    if (!entry.assetId.trim()) errors.push("assetId must be non-empty");
    if (!entry.variantKey.trim())
      errors.push(
        `asset ${entry.assetId || "<unknown>"} variantKey must be non-empty`,
      );
    if (entryById.has(entry.assetId))
      errors.push(`duplicate assetId: ${entry.assetId}`);
    entryById.set(entry.assetId, entry);

    const atlas = atlasById.get(entry.atlasId);
    if (!atlas) {
      errors.push(
        `asset ${entry.assetId} references unknown atlas: ${entry.atlasId}`,
      );
    } else {
      const r = entry.sourceRect;
      if (!validPixelRect(r)) {
        errors.push(
          `asset ${entry.assetId} sourceRect must use non-negative integer pixels`,
        );
      } else if (r.x + r.width > atlas.width || r.y + r.height > atlas.height) {
        errors.push(
          `asset ${entry.assetId} sourceRect exceeds atlas ${atlas.atlasId}`,
        );
      } else {
        const occupied = framesByAtlas.get(entry.atlasId) ?? [];
        for (const other of occupied) {
          if (framesOverlap(r, other.sourceRect)) {
            errors.push(
              `asset ${entry.assetId} sourceRect overlaps asset ${other.assetId} in atlas ${entry.atlasId}`,
            );
          }
        }
        occupied.push(entry);
        framesByAtlas.set(entry.atlasId, occupied);
      }
    }

    if (
      !Number.isSafeInteger(entry.footprint.width) ||
      entry.footprint.width <= 0 ||
      !Number.isSafeInteger(entry.footprint.height) ||
      entry.footprint.height <= 0
    ) {
      errors.push(
        `asset ${entry.assetId} footprint must use positive integer cells`,
      );
    }
    if (
      !Number.isFinite(entry.anchor.x) ||
      !Number.isFinite(entry.anchor.y) ||
      entry.anchor.x < 0 ||
      entry.anchor.y < 0 ||
      entry.anchor.x > entry.sourceRect.width ||
      entry.anchor.y > entry.sourceRect.height
    ) {
      errors.push(
        `asset ${entry.assetId} anchor must lie inside the sourceRect`,
      );
    }
    if (
      entry.weight !== undefined &&
      (!(entry.weight > 0) || !Number.isFinite(entry.weight))
    ) {
      errors.push(`asset ${entry.assetId} weight must be positive`);
    }
    if (
      entry.pixelsPerUnit !== undefined &&
      (!(entry.pixelsPerUnit > 0) || !Number.isFinite(entry.pixelsPerUnit))
    ) {
      errors.push(`asset ${entry.assetId} pixelsPerUnit must be positive`);
    }
    if (
      entry.orientation !== undefined &&
      ![0, 1, 2, 3].includes(entry.orientation)
    ) {
      errors.push(`asset ${entry.assetId} orientation must be 0..3`);
    }
    if (
      entry.animation &&
      (!Number.isInteger(entry.animation.frames) ||
        entry.animation.frames < 1 ||
        !Number.isInteger(entry.animation.frameTicks) ||
        entry.animation.frameTicks < 1)
    ) {
      errors.push(
        `asset ${entry.assetId} animation must use positive integer frames/frameTicks`,
      );
    }
  }

  for (const entry of manifest.entries) {
    if (
      entry.nightVariantAssetId &&
      !entryById.has(entry.nightVariantAssetId)
    ) {
      errors.push(
        `asset ${entry.assetId} references missing night variant: ${entry.nightVariantAssetId}`,
      );
    }
    if (entry.lotAssetId && !entryById.has(entry.lotAssetId)) {
      errors.push(
        `asset ${entry.assetId} references missing lot: ${entry.lotAssetId}`,
      );
    }
    if (entry.shadowAssetId && !entryById.has(entry.shadowAssetId)) {
      errors.push(
        `asset ${entry.assetId} references missing shadow: ${entry.shadowAssetId}`,
      );
    }
  }

  return errors;
}

// ---- Texture frame planning (shared by raster/GPU atlas loaders) ----

export type SpriteFrame = Readonly<{
  x: number;
  y: number;
  width: number;
  height: number;
}>;
export type SpriteAnchor = Readonly<{ x: number; y: number }>;

export type FramePlan = Readonly<{
  frames: ReadonlyMap<
    string,
    Readonly<{ atlasId: string; frame: SpriteFrame; anchor: SpriteAnchor }>
  >;
  errors: readonly string[];
}>;

/**
 * Sub-rectangle of the atlas a manifest entry occupies, or an error string when
 * the rectangle is degenerate or falls outside the atlas bounds.
 */
export function atlasFrameForEntry(
  entry: AssetManifestEntry,
  atlas: Pick<AtlasDescriptor, "atlasId" | "width" | "height">,
): SpriteFrame | string {
  const { x, y, width, height } = entry.sourceRect;
  if (
    ![x, y, width, height].every(Number.isSafeInteger) ||
    width <= 0 ||
    height <= 0 ||
    x < 0 ||
    y < 0
  ) {
    return `${entry.assetId}: invalid source rect`;
  }
  if (x + width > atlas.width || y + height > atlas.height) {
    return `${entry.assetId}: source rect exceeds atlas ${atlas.atlasId} (${atlas.width}x${atlas.height})`;
  }
  return Object.freeze({ x, y, width, height });
}

/** How large one pixel of the sheet is on the map without zoom. */
export function artScale(entry: AssetManifestEntry): number {
  return 1 / (entry.pixelsPerUnit ?? 2);
}

/** Normalised sprite anchor so the manifest anchor pixel lands on the cell-diamond centre. */
export function normalizedSpriteAnchor(
  entry: AssetManifestEntry,
): SpriteAnchor {
  return Object.freeze({
    x: entry.anchor.x / entry.sourceRect.width,
    y: entry.anchor.y / entry.sourceRect.height,
  });
}

/** Deterministic per-entry frame plan for the whole manifest (one texture per entry). */
export function planManifestFrames(manifest: AssetManifest): FramePlan {
  const atlases = new Map(
    manifest.atlases.map((atlas) => [atlas.atlasId, atlas] as const),
  );
  const frames = new Map<
    string,
    Readonly<{ atlasId: string; frame: SpriteFrame; anchor: SpriteAnchor }>
  >();
  const errors: string[] = [];
  for (const entry of manifest.entries) {
    if (frames.has(entry.assetId)) {
      errors.push(`${entry.assetId}: duplicate asset id`);
      continue;
    }
    const atlas = atlases.get(entry.atlasId);
    if (!atlas) {
      errors.push(`${entry.assetId}: unknown atlas ${entry.atlasId}`);
      continue;
    }
    const frame = atlasFrameForEntry(entry, atlas);
    if (typeof frame === "string") {
      errors.push(frame);
      continue;
    }
    frames.set(
      entry.assetId,
      Object.freeze({
        atlasId: entry.atlasId,
        frame,
        anchor: normalizedSpriteAnchor(entry),
      }),
    );
  }
  return Object.freeze({ frames, errors: Object.freeze(errors.sort()) });
}
