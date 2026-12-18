export type SceneLayer = 'terrain' | 'roads' | 'low-props' | 'objects' | 'vehicles' | 'construction' | 'overlays' | 'selection';

const LAYER_RANK: Readonly<Record<SceneLayer, number>> = Object.freeze({
  terrain: 0,
  roads: 1,
  'low-props': 2,
  objects: 3,
  vehicles: 4,
  construction: 5,
  overlays: 6,
  selection: 7,
});

export type DepthKey = Readonly<{
  layerRank: number;
  isoDepth: number;
  elevation: number;
  stableId: string;
}>;

export function makeDepthKey(
  layer: SceneLayer,
  rotatedX: number,
  rotatedY: number,
  elevation: number,
  stableId: string,
): DepthKey {
  return {
    layerRank: LAYER_RANK[layer],
    isoDepth: rotatedX + rotatedY,
    elevation,
    stableId,
  };
}

export function compareDepthKeys(a: DepthKey, b: DepthKey): number {
  return a.layerRank - b.layerRank
    || a.isoDepth - b.isoDepth
    || a.elevation - b.elevation
    || a.stableId.localeCompare(b.stableId);
}

export type BlockStyle = 'residential' | 'commercial' | 'industrial' | 'construction' | 'civic' | 'utility';

/** Primitive drawn in place of a sprite whose texture is unavailable. */
export type SpriteFallback =
  | Readonly<{ kind: 'terrain'; biome: string }>
  | Readonly<{ kind: 'road'; roadType: string }>
  | Readonly<{ kind: 'block'; style: BlockStyle; height: number }>
  | Readonly<{ kind: 'vehicle'; color: string; radius: number }>
  | Readonly<{ kind: 'none' }>;

/**
 * Renderer-agnostic sprite draw command. Built by the pass command builders and
 * consumed by both the Canvas2D passes and the GPU renderer, so both pick the
 * same art and order it identically.
 */
export type SpriteCommand = Readonly<{
  /** Stable presentation identity (retained-sprite key). */
  key: string;
  assetId: string;
  /** World cell coordinates (fractional for vehicles). */
  x: number;
  y: number;
  depth: DepthKey;
  fallback: SpriteFallback;
  /** Short Canvas2D fallback label. */
  label: string;
  /** Private-traffic queue indicator. */
  queued?: boolean;
  /** Current road edge only. Heading follows the camera, node stays in world space. */
  approach?: Readonly<{ node: string; ticks: number; heading: 0 | 1 | 2 | 3 }>;
}>;

export function sortSpriteCommands<T extends Pick<SpriteCommand, 'depth'>>(commands: T[]): T[] {
  return commands.sort((a, b) => compareDepthKeys(a.depth, b.depth));
}
