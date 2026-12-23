import {
  Application,
  Container,
  Graphics,
  ImageSource,
  Particle,
  ParticleContainer,
  Rectangle,
  Sprite,
  Texture,
} from "pixi.js";
import type { Building } from "../../simulation/buildings/BuildingSystem.ts";
import type { SimulationCore } from "../../simulation/core/SimulationCore.ts";
import {
  LEGACY_CELL_SIZE_METERS,
  type WorldPoint,
} from "../../world/cadastre/Geometry.ts";
import {
  mapEconomyOverlay,
  type EconomyOverlayMode,
} from "../EconomyOverlayLayer.ts";
import {
  mapServiceOverlay,
  type ServiceOverlayMode,
} from "../ServiceOverlayLayer.ts";
import {
  mapTrafficOverlay,
  type TrafficOverlayMode,
} from "../TrafficOverlayLayer.ts";
import {
  mapTransitOverlay,
  stopAccessColor,
  type TransitOverlayMode,
} from "../TransitOverlayLayer.ts";
import {
  parcelMetersToCellPoint,
  type UrbanFabricOverlayMode,
} from "../CadastralOverlayLayer.ts";
import { PASS_A_ASSET_MANIFEST } from "../assets/PassAAssetManifest.ts";
import {
  craneHeight,
  hoistPose,
  constructionStageFor,
  type ConstructionVisualStage,
} from "../assets/ConstructionVisuals.ts";
import { visualHash32 } from "../assets/VariantSelector.ts";
import { IsometricCamera } from "../isometric/IsometricCamera.ts";
import { isRetainedDrawableVisible } from "../isometric/IsometricCulling.ts";
import type {
  TerrainCell,
  TerrainGrid,
} from "../../world/terrain/TerrainGrid.ts";
import { AssetRegistry } from "../assets/AssetRegistry.ts";
import {
  artScale,
  planManifestFrames,
  type SpriteAnchor,
} from "../assets/AssetManifestValidation.ts";
import type {
  AssetManifest,
  AssetManifestEntry,
} from "../assets/AssetTypes.ts";
import {
  DEFAULT_ISO_METRICS,
  sameCellSelection,
  sameCellPath,
  type Point,
} from "../isometric/IsometricProjection.ts";
import { roadCommands, terrainCommands } from "../passes/GroundRenderPass.ts";
import {
  lotCommands,
  ObjectCommandMemory,
  objectCommands,
  shadowCommands,
  recreationZoningSignature,
} from "../passes/ObjectRenderPass.ts";
import type { BlockStyle, SpriteCommand } from "../passes/RenderOrder.ts";
import { vehicleCommands } from "../VehicleRenderer.ts";
import {
  crossingTraffic,
  journeyPose,
  routesAlong,
  streetFrontages,
  signalLights,
  streetPose,
  type StreetFrontage,
  type StreetRoute,
  traveledVehicleProgress,
  vehicleMotionFrame,
  type VehicleMotionProfile,
} from "../assets/VehicleVisuals.ts";
import {
  SERVICE_LIGHT_MIN_ZOOM,
  serviceLightCommands,
  serviceLightSample,
  type ServiceLightKind,
  serviceLightTimeFrame,
} from "../ServiceVehicleRenderer.ts";

export type GpuPoint = Readonly<{ x: number; y: number }>;
export type CellSelection = Readonly<{ x: number; y: number }> | null;
type RendererWorldSize = Readonly<{ width: number; height: number }>;
type CellCoord = Readonly<{ x: number; y: number }>;
type TransportMarkers = ReturnType<
  SimulationCore["transportation3R"]["transportMarkers"]
>;
type Parcel = ReturnType<SimulationCore["cadastre"]["getParcel"]>;
type Bounds = { left: number; top: number; right: number; bottom: number };
type IndexedDrawable = Readonly<{
  node: Container;
  bounds: Bounds;
  decorative: boolean;
}>;
type SpriteBucket = Bounds & {
  nodes: Set<IndexedDrawable>;
  visible: boolean | null;
};
type TerrainChunk = Bounds & {
  container: Container;
  tiles: ParticleContainer;
  surface: Graphics;
  waterDetail: Graphics;
};
type VehicleMotion = Readonly<{
  sprite: Sprite;
  from: Point;
  to: Point;
  profile: VehicleMotionProfile;
}>;

const EMPTY_PATH: readonly CellCoord[] = [];
const TERRAIN_CHUNK_SIZE = 16;
const SPRITE_BUCKET_SIZE = 384;
/** Share of the view that stays drawn on each side of it. */
const CULL_SPARE = 0.2;
const HALF_TILE_WIDTH = DEFAULT_ISO_METRICS.tileWidth / 2;
const HALF_TILE_HEIGHT = DEFAULT_ISO_METRICS.tileHeight / 2;
const TILE_EDGES = [
  {
    dx: 1,
    dy: 0,
    corners: [
      [0.5, -0.5],
      [0.5, 0.5],
    ],
  },
  {
    dx: 0,
    dy: 1,
    corners: [
      [0.5, 0.5],
      [-0.5, 0.5],
    ],
  },
  {
    dx: -1,
    dy: 0,
    corners: [
      [-0.5, 0.5],
      [-0.5, -0.5],
    ],
  },
  {
    dx: 0,
    dy: -1,
    corners: [
      [-0.5, -0.5],
      [0.5, -0.5],
    ],
  },
] as const;

function removeWhere<T>(list: T[], isGone: (item: T) => boolean): void {
  list.splice(0, list.length, ...list.filter((item) => !isGone(item)));
}

function intersects(a: Bounds, b: Bounds): boolean {
  return (
    a.right >= b.left &&
    a.left <= b.right &&
    a.bottom >= b.top &&
    a.top <= b.bottom
  );
}

const SHORE_RING_ONE = [
  [-1, 0],
  [0, -1],
  [1, 0],
  [0, 1],
] as const;
const SHORE_RING_TWO = [
  [-2, 0],
  [-1, -1],
  [0, -2],
  [1, -1],
  [2, 0],
  [1, 1],
  [0, 2],
  [-1, 1],
] as const;

/** Bounded artistic shore proximity in world cells, not simulated water depth. */
export function coastInfluence(
  x: number,
  y: number,
  isLand: (x: number, y: number) => boolean,
): 0 | 1 | 2 {
  for (const [dx, dy] of SHORE_RING_ONE) if (isLand(x + dx, y + dy)) return 2;
  for (const [dx, dy] of SHORE_RING_TWO) if (isLand(x + dx, y + dy)) return 1;
  return 0;
}

export function waterTerrainTint(elevation: number, coast: 0 | 1 | 2): number {
  const shallowness = Math.max(0, Math.min(1, (elevation - 0.15) / 0.17));
  return (
    (Math.round(116 + 59 * shallowness + 10 * coast) << 16) |
    (Math.round(161 + 60 * shallowness + 9 * coast) << 8) |
    Math.round(205 + 33 * shallowness + 4 * coast)
  );
}

function terrainTint(
  cell: TerrainCell,
  east: TerrainCell,
  south: TerrainCell,
  coast: 0 | 1 | 2,
): number {
  if (cell.water) return waterTerrainTint(cell.elevation, coast);
  const slope = east.elevation + south.elevation - 2 * cell.elevation;
  const light = Math.max(
    0.69,
    Math.min(1, 0.89 + cell.elevation * 0.14 - slope * 0.65),
  );
  return (
    (Math.round(255 * light) << 16) |
    (Math.round(250 * light) << 8) |
    Math.round(235 * light)
  );
}

type BlockPalette = Readonly<{
  top: string;
  left: string;
  right: string;
  outline: string;
}>;

const TERRAIN_COLORS: Readonly<Record<string, string>> = Object.freeze({
  water: "#5f94bd",
  rock: "#aa9d78",
  forest: "#68865f",
  grass: "#8ea86f",
});

const ZONE_COLORS: Readonly<Record<string, string>> = Object.freeze({
  residential: "#53b566",
  commercial: "#4987d7",
  industrial: "#cc9946",
});

const ROAD_COLORS: Readonly<Record<string, string>> = Object.freeze({
  local: "#66584f",
  collector: "#756054",
  arterial: "#8b6754",
  highway: "#795241",
});

const BLOCK_PALETTES: Readonly<Record<BlockStyle, BlockPalette>> =
  Object.freeze({
    residential: Object.freeze({
      top: "#d8dcc9",
      left: "#a8ad9b",
      right: "#bdc2ae",
      outline: "#283033",
    }),
    commercial: Object.freeze({
      top: "#c9d7e1",
      left: "#8fa8b8",
      right: "#a9bdc9",
      outline: "#283033",
    }),
    industrial: Object.freeze({
      top: "#d7c6ac",
      left: "#a99172",
      right: "#bea785",
      outline: "#283033",
    }),
    construction: Object.freeze({
      top: "#d3b67c",
      left: "#9e8152",
      right: "#b89a62",
      outline: "#283033",
    }),
    civic: Object.freeze({
      top: "#d9edf0",
      left: "#79a8af",
      right: "#96bdc2",
      outline: "#244248",
    }),
    utility: Object.freeze({
      top: "#e6d6a7",
      left: "#9e8950",
      right: "#bba66b",
      outline: "#403a27",
    }),
  });

function overlayRatio(value: number, maximum = 1): number {
  return Math.max(0, Math.min(1, Number.isFinite(value) ? value / maximum : 0));
}

type GpuSpriteTexture = Readonly<{
  entry: AssetManifestEntry;
  texture: Texture;
  anchor: SpriteAnchor;
}>;

/**
 * Loads each Pass A atlas once, when a picture of it is first asked for, and
 * caches one sub-rectangle Texture per manifest entry. Missing/failed atlases are
 * recorded as diagnostics; callers fall back to primitive drawing for any asset id
 * without a texture that is not loading either.
 */
class GpuAtlasTextures {
  private readonly manifest: AssetManifest;
  private readonly entries = new Map<string, AssetManifestEntry>();
  private readonly textures = new Map<string, GpuSpriteTexture>();
  private readonly diagnosticSet = new Set<string>();
  private readonly validateSource: (source: ImageSource) => void;
  private readonly requests = new Map<string, Promise<void>>();
  private readonly loading = new Set<string>();
  private plan: ReturnType<typeof planManifestFrames> | null = null;
  private generationValue = 0;

  /**
   * @param validateSource uploads the atlas once to the GPU; throws when the
   *   image cannot become a texture (e.g. cross-origin), so that atlas degrades
   *   to primitive fallback instead of failing inside the render loop.
   */
  constructor(
    manifest: AssetManifest,
    validateSource: (source: ImageSource) => void,
  ) {
    this.manifest = manifest;
    this.validateSource = validateSource;
    for (const entry of manifest.entries)
      if (!this.entries.has(entry.assetId))
        this.entries.set(entry.assetId, entry);
  }

  /**
   * Increments when new textures are there and no others are on their way, so
   * atlases that are needed together cause a single redraw.
   */
  get generation(): number {
    return this.generationValue;
  }

  async loadAll(): Promise<void> {
    await Promise.all(
      this.manifest.atlases.map(({ atlasId }) => this.request(atlasId)),
    );
  }

  /** The texture, if it is there. Otherwise its atlas starts to load. */
  texture(assetId: string): GpuSpriteTexture | null {
    const texture = this.textures.get(assetId);
    if (texture) return texture;
    const entry = this.entries.get(assetId);
    if (entry) void this.request(entry.atlasId);
    return null;
  }

  isLoading(assetId: string): boolean {
    const entry = this.entries.get(assetId);
    return entry !== undefined && this.loading.has(entry.atlasId);
  }

  hasEntry(assetId: string): boolean {
    return this.entries.has(assetId);
  }

  diagnostics(): readonly string[] {
    return Object.freeze([...this.diagnosticSet].sort());
  }

  noteMissingEntry(assetId: string): void {
    this.diagnosticSet.add(`${assetId}: manifest entry missing`);
  }

  private request(atlasId: string): Promise<void> {
    let request = this.requests.get(atlasId);
    if (!request) {
      request = this.load(atlasId);
      this.requests.set(atlasId, request);
    }
    return request;
  }

  private async load(atlasId: string): Promise<void> {
    if (typeof Image === "undefined") {
      this.diagnosticSet.add(
        "Image constructor unavailable; raster atlases cannot load in this environment",
      );
      return;
    }
    this.loading.add(atlasId);
    const source = await this.loadSource(atlasId);
    if (source) this.addTextures(atlasId, source);
    this.loading.delete(atlasId);
    if (!this.loading.size) this.generationValue += 1;
  }

  private async loadSource(atlasId: string): Promise<ImageSource | null> {
    const atlas = this.manifest.atlases.find((it) => it.atlasId === atlasId);
    if (!atlas) return null;
    try {
      const image = await loadImage(atlas.url);
      if (
        image.naturalWidth < atlas.width ||
        image.naturalHeight < atlas.height
      ) {
        this.diagnosticSet.add(
          `atlas ${atlas.atlasId} is ${image.naturalWidth}x${image.naturalHeight}, manifest expects ${atlas.width}x${atlas.height}`,
        );
      }
      const source = new ImageSource({
        resource: image,
        autoGenerateMipmaps: true,
        scaleMode: "linear",
      });
      try {
        this.validateSource(source);
        return source;
      } catch (error) {
        source.destroy();
        this.diagnosticSet.add(
          `atlas not usable as a GPU texture: ${atlas.atlasId} (${atlas.url})${error instanceof Error && error.message ? `: ${error.message}` : ""}`,
        );
      }
    } catch (error) {
      this.diagnosticSet.add(
        `atlas failed to load: ${atlas.atlasId} (${atlas.url})${error instanceof Error && error.message ? `: ${error.message}` : ""}`,
      );
    }
    return null;
  }

  private addTextures(atlasId: string, source: ImageSource): void {
    if (!this.plan) {
      this.plan = planManifestFrames(this.manifest);
      for (const error of this.plan.errors) this.diagnosticSet.add(error);
    }
    for (const [assetId, planned] of this.plan.frames) {
      const entry = this.entries.get(assetId);
      if (planned.atlasId !== atlasId || !entry) continue;
      if (
        planned.frame.x + planned.frame.width > source.width ||
        planned.frame.y + planned.frame.height > source.height
      ) {
        this.diagnosticSet.add(
          `${assetId}: frame outside loaded atlas ${planned.atlasId}`,
        );
        continue;
      }
      const { x, y, width, height } = planned.frame;
      this.textures.set(
        assetId,
        Object.freeze({
          entry,
          texture: new Texture({
            source,
            frame: new Rectangle(x, y, width, height),
          }),
          anchor: planned.anchor,
        }),
      );
    }
  }
}

function needsCorsRequest(url: string): boolean {
  if (typeof document === "undefined" || typeof location === "undefined")
    return false;
  try {
    const resolved = new URL(url, document.baseURI);
    return (
      (resolved.protocol === "http:" || resolved.protocol === "https:") &&
      resolved.origin !== location.origin
    );
  } catch {
    return false;
  }
}

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.decoding = "async";
    // WebGL only accepts cross-origin images fetched with CORS. Same-origin and
    // file:// atlases (Electron loadFile) load without a CORS request.
    if (needsCorsRequest(url)) image.crossOrigin = "anonymous";
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("image request failed"));
    image.src = url;
  });
}

/** People and the parts that are drawn on top of pictures count two pixels for a logical one. */
const SOURCE_ART_SCALE = 0.5;

type LayerItem = {
  command: SpriteCommand;
  /** The picture, or the block in its place. */
  node: Container;
  sprite: Sprite | null;
  /** A moving part that is drawn right above the picture. */
  part: Container | null;
  bucket: SpriteBucket | null;
  drawable: IndexedDrawable | null;
};

type LayerParts = Readonly<{
  inlineFallback?: (command: SpriteCommand, at: Point) => Container | null;
  /** A container that has to lie below this picture and above the last one. */
  below?: (at: Point) => Container | null;
  /** Called again only when the picture of the command changed. */
  above?: (
    sprite: Sprite,
    entry: AssetManifestEntry,
    key: string,
  ) => Container | null;
}>;

// With more moves than this, listing all children again is cheaper.
const MOST_MOVES = 64;

/**
 * Keyed, retained sprite layer. A sync touches only what changed: an unchanged
 * command object keeps its sprite, place and bounds as they are. Children keep
 * the command order, so draw order always equals the deterministic depth order
 * of the command list. Commands whose texture is not available are returned (or
 * materialised inline via `inlineFallback`) so the caller can draw the
 * primitive fallback in their place. While a texture is loading, what was there
 * before stays.
 */
class GpuSpriteLayer {
  readonly container: Container;
  private readonly atlases: GpuAtlasTextures;
  private readonly items = new Map<string, LayerItem>();
  private readonly buckets: Map<string, SpriteBucket> | null;
  private culledView: Bounds | null = null;
  private culledZoom = 0;
  private visibleDrawablesValue = 0;
  private indexedDrawablesValue = 0;
  private sprites = 0;
  private isWaitingValue = false;

  constructor(
    container: Container,
    atlases: GpuAtlasTextures,
    spatialCull = false,
  ) {
    this.container = container;
    // The GPU moves a group as a whole, and a change in one leaves others alone.
    container.enableRenderGroup();
    this.atlases = atlases;
    this.buckets = spatialCull ? new Map() : null;
  }

  /** Whether pictures were still loading at the last sync. */
  get isWaiting(): boolean {
    return this.isWaitingValue;
  }
  get spriteCount(): number {
    return this.sprites;
  }
  get visibleDrawables(): number {
    return this.visibleDrawablesValue;
  }
  get indexedDrawables(): number {
    return this.indexedDrawablesValue;
  }

  sprite(key: string): Sprite | undefined {
    return this.items.get(key)?.sprite ?? undefined;
  }

  sync(
    commands: readonly SpriteCommand[],
    place: (command: SpriteCommand) => Point,
    { inlineFallback, below, above }: LayerParts = {},
  ): SpriteCommand[] {
    this.isWaitingValue = false;
    const misses: SpriteCommand[] = [];
    const order: Container[] = [];
    const seen = new Set<string>();
    this.culledView = null;

    for (const command of commands) {
      const { key } = command;
      let item = this.items.get(key);
      if (item?.sprite && item.command === command) {
        seen.add(key);
        const under = below?.(item.node.position);
        if (under) order.push(under);
        order.push(item.node);
        if (item.part) order.push(item.part);
        continue;
      }
      const at = place(command);
      const under = below?.(at);
      if (under) order.push(under);
      const resolved = this.atlases.texture(command.assetId);
      if (!resolved) {
        if (!this.atlases.hasEntry(command.assetId))
          this.atlases.noteMissingEntry(command.assetId);
        if (this.atlases.isLoading(command.assetId)) {
          this.isWaitingValue = true;
          if (!item?.sprite || item.node.x !== at.x || item.node.y !== at.y)
            continue;
          seen.add(key);
          order.push(item.node);
          if (item.part) order.push(item.part);
          continue;
        }
        misses.push(command);
        this.drop(key);
        const node = inlineFallback?.(command, at) ?? null;
        if (!node) continue;
        node.position.set(at.x, at.y);
        item = {
          command,
          node,
          sprite: null,
          part: null,
          bucket: null,
          drawable: null,
        };
        const h =
          command.fallback.kind === "block" ? command.fallback.height : 0;
        this.index(
          item,
          at,
          HALF_TILE_WIDTH + 1,
          HALF_TILE_HEIGHT + h + 1,
          HALF_TILE_WIDTH + 1,
          HALF_TILE_HEIGHT + 1,
        );
        this.items.set(key, item);
        seen.add(key);
        order.push(node);
        continue;
      }
      seen.add(key);
      if (item && !item.sprite) {
        this.drop(key);
        item = undefined;
      }
      const isSame = item?.command.assetId === command.assetId;
      const sprite = item?.sprite ?? new Sprite(resolved.texture);
      if (!item) {
        item = {
          command,
          node: sprite,
          sprite,
          part: null,
          bucket: null,
          drawable: null,
        };
        this.items.set(key, item);
        this.sprites++;
      }
      item.command = command;
      const scale = artScale(resolved.entry);
      if (!isSame) {
        sprite.texture = resolved.texture;
        sprite.scale.set(scale);
        sprite.anchor.set(resolved.anchor.x, resolved.anchor.y);
        item.part?.destroy();
        item.part = above?.(sprite, resolved.entry, key) ?? null;
      }
      sprite.position.set(at.x, at.y);
      item.part?.position.set(at.x, at.y);
      const w = resolved.entry.sourceRect.width * scale;
      const h = resolved.entry.sourceRect.height * scale;
      this.index(
        item,
        at,
        w * resolved.anchor.x,
        h * resolved.anchor.y,
        w * (1 - resolved.anchor.x),
        h * (1 - resolved.anchor.y),
      );
      order.push(sprite);
      if (item.part) order.push(item.part);
    }

    for (const key of this.items.keys()) if (!seen.has(key)) this.drop(key);
    this.arrange(order);
    return misses;
  }

  private drop(key: string): void {
    const item = this.items.get(key);
    if (!item) return;
    this.unindex(item);
    if (item.sprite) this.sprites--;
    item.part?.destroy();
    item.node.destroy();
    this.items.delete(key);
  }

  /** Makes the children equal to `order` with as few changes as is reasonable. */
  private arrange(order: readonly Container[]): void {
    const { container } = this;
    const wanted = new Set(order);
    const gone = container.children.filter((child) => !wanted.has(child));
    let moves = gone.length;
    if (moves <= MOST_MOVES) {
      for (const child of gone) container.removeChild(child);
      for (let i = 0; i < order.length && moves <= MOST_MOVES; i++) {
        const child = order[i]!;
        if (container.children[i] === child) continue;
        container.addChildAt(child, i);
        moves++;
      }
    }
    if (moves <= MOST_MOVES) return;
    container.removeChildren();
    for (const child of order) container.addChild(child);
  }

  /**
   * Hides what is far outside the view. What lies a bit outside stays, so that
   * small moves of the camera need no change at all.
   */
  cull(view: Bounds, zoom: number): void {
    if (!this.buckets) return;
    const last = this.culledView;
    if (
      last &&
      zoom === this.culledZoom &&
      view.left >= last.left &&
      view.right <= last.right &&
      view.top >= last.top &&
      view.bottom <= last.bottom
    )
      return;
    const spareX = (view.right - view.left) * CULL_SPARE;
    const spareY = (view.bottom - view.top) * CULL_SPARE;
    const wide = {
      left: view.left - spareX,
      right: view.right + spareX,
      top: view.top - spareY,
      bottom: view.bottom + spareY,
    };
    this.culledView = wide;
    this.culledZoom = zoom;
    let visibleDrawables = 0;
    for (const bucket of this.buckets.values()) {
      // Broad-phase rejection avoids scanning stable offscreen buckets.
      if (!intersects(bucket, wide)) {
        if (bucket.visible !== false) {
          for (const item of bucket.nodes) item.node.visible = false;
        }
        bucket.visible = false;
        continue;
      }
      bucket.visible = true;
      // Exact anchor-relative sprite bounds prevent bucket false positives.
      for (const item of bucket.nodes) {
        const visible = isRetainedDrawableVisible(
          item.bounds,
          wide,
          zoom,
          item.decorative,
        );
        if (item.node.visible !== visible) item.node.visible = visible;
        if (visible) visibleDrawables++;
      }
    }
    this.visibleDrawablesValue = visibleDrawables;
  }

  private unindex({ bucket, drawable }: LayerItem): void {
    if (!bucket || !drawable) return;
    bucket.nodes.delete(drawable);
    this.indexedDrawablesValue--;
  }

  // Keep retained painter order while indexing full individual sprite bounds:
  // tall artwork may cross bucket and viewport boundaries above its anchor.
  private index(
    item: LayerItem,
    at: Point,
    left: number,
    top: number,
    right: number,
    bottom: number,
  ): void {
    if (!this.buckets) return;
    this.unindex(item);
    const key = `${Math.floor(at.x / SPRITE_BUCKET_SIZE)},${Math.floor(at.y / SPRITE_BUCKET_SIZE)}`;
    let bucket = this.buckets.get(key);
    if (!bucket) {
      bucket = {
        nodes: new Set(),
        visible: null,
        left: Infinity,
        top: Infinity,
        right: -Infinity,
        bottom: -Infinity,
      };
      this.buckets.set(key, bucket);
    }
    const bounds = {
      left: at.x - left,
      top: at.y - top,
      right: at.x + right,
      bottom: at.y + bottom,
    };
    const { node } = item;
    const decorative = item.command.key.startsWith("tree:");
    item.bucket = bucket;
    item.drawable = { node, bounds, decorative };
    bucket.nodes.add(item.drawable);
    // A new node in a bucket out of view has to be hidden too.
    bucket.visible = null;
    this.indexedDrawablesValue++;
    // Bounds only grow. That can let too much through, but never hides anything.
    bucket.left = Math.min(bucket.left, bounds.left);
    bucket.top = Math.min(bucket.top, bounds.top);
    bucket.right = Math.max(bucket.right, bounds.right);
    bucket.bottom = Math.max(bucket.bottom, bounds.bottom);
  }
}

// Presentation-only scene. World layers use logical map coordinates, while
// selection and parcel outlines remain in canvas space for readable strokes.
export class GpuWorldRenderer {
  readonly canvas: HTMLCanvasElement;
  private readonly camera = new IsometricCamera();
  private readonly application = new Application();
  private readonly assetCatalog = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  private readonly atlases = new GpuAtlasTextures(
    PASS_A_ASSET_MANIFEST,
    (source) => this.application.renderer.texture.initSource(source),
  );
  private readonly world = new Container();
  private readonly terrainLayer = new Container();
  private readonly terrainBase = new Graphics();
  private readonly zoningLayer = new Graphics();
  private readonly roadSprites = new GpuSpriteLayer(
    new Container(),
    this.atlases,
    true,
  );
  private readonly roadLayer = new Graphics();
  private readonly journeyLayer = new Graphics();
  private readonly crossingAdmissions = new WeakMap<
    ReturnType<SimulationCore["mobility"]["streetJourneys"]>[number],
    Map<number, number | null>
  >();
  private journeyTick = -1;
  private journeySource: ReturnType<
    SimulationCore["mobility"]["streetJourneys"]
  > | null = null;
  private journeys: NonNullable<ReturnType<typeof journeyPose>>[] = [];
  private tracked: string | null = null;
  private trackingDirty = false;

  streetJourneys(): readonly NonNullable<ReturnType<typeof journeyPose>>[] {
    return this.journeys;
  }

  trackJourney(key: string | null): void {
    this.tracked = key;
    this.trackingDirty = true;
  }

  private readonly streetBands: { beforeY: number; layer: Container }[] = [];
  private readonly frontStreetLayer = new Container();
  private readonly streetSprites: Sprite[] = [];
  private frontages: readonly StreetFrontage[] = [];
  private frontageCore: SimulationCore | null = null;
  private frontagePaths = "";
  private readonly objectMemory = new ObjectCommandMemory();
  private blockShadows = "";
  private streetBlocks: readonly { route: StreetRoute; bounds: Bounds }[] = [];
  private visibleRoutes: StreetRoute[] = [];
  private motionTime = 0;
  private reduced = false;
  private readonly controls = new Map<
    string,
    TransportMarkers["junctions"][number]
  >();
  private blockedCells = new Set<string>();
  private lastStreetFrame = -1;
  private readonly lotSprites = new GpuSpriteLayer(
    new Container(),
    this.atlases,
    true,
  );
  private readonly shadowSprites = new GpuSpriteLayer(
    new Container(),
    this.atlases,
    true,
  );
  private readonly shadowLayer = new Graphics();
  private readonly objectSprites = new GpuSpriteLayer(
    new Container(),
    this.atlases,
    true,
  );
  private readonly hoists: {
    sprite: Sprite;
    graphic: Graphics;
    height: number;
    offset: number;
    frame: number;
  }[] = [];
  private readonly signals: {
    sprite: Sprite;
    graphic: Graphics;
    node: string;
    scale: number;
    phase: ReturnType<typeof signalLights> | null;
  }[] = [];
  private readonly vehicleSprites = new GpuSpriteLayer(
    new Container(),
    this.atlases,
  );
  private readonly vehicleLayer = new Graphics();
  private readonly brakeLayer = new Graphics();
  private readonly activeCrossings = new Set<string>();
  private readonly serviceLightLayer = new Graphics();
  private readonly analyticsLayer = new Graphics();
  private readonly stopAccessLayer = new Graphics();
  private readonly parcelOutline = new Graphics();
  private readonly selectionLayer = new Graphics();
  private readonly reduceMotion = window.matchMedia(
    "(prefers-reduced-motion: reduce)",
  );
  private initialized = false;
  private readonly initializing: Promise<void>;
  private previousCore: SimulationCore | null = null;
  private terrainKey: Readonly<{
    terrain: TerrainGrid;
    terrainRevision: number;
    turn: number;
    generation: number;
  }> | null = null;
  private terrainIsWaiting = false;
  private artGeneration = 0;
  private readonly terrainChunks = new Map<number, TerrainChunk>();
  private terrainTileCount = 0;
  private visibleTerrainChunks = 0;
  private terrainRebuilds = 0;
  private staticRebuilds = 0;
  private zoningRebuilds = 0;
  private objectRebuilds = 0;
  private renderedFrames = 0;
  private frameDirty = true;
  private view: Bounds = { left: 0, top: 0, right: 0, bottom: 0 };
  private viewWidth = 0;
  private viewHeight = 0;
  private zoneRevision = -1;
  private recreationZones = "";
  private roadRevision = -1;
  private buildingRevision = -1;
  private serviceRevision = -1;
  private utilityRevision = -1;
  private depotRevision = -1;
  private junctions: TransportMarkers["junctions"] | null = null;
  private crashSignature = "";
  private constructionTick = -1;
  private constructionStages: readonly Readonly<{
    building: Building;
    stage: ConstructionVisualStage;
  }>[] = [];
  private vehicleTick = -1;
  private vehicleGraphRevision = -1;
  private vehicleTransitRevision = -1;
  private vehicleCommands: readonly SpriteCommand[] = [];
  private vehicleMisses: readonly SpriteCommand[] = [];
  private vehicleMotions: readonly VehicleMotion[] = [];
  private vehiclePhase = 0;
  private movingVehicleKeys = new Set<string>();
  private vehicleMotionStarted = 0;
  private vehicleMotionDuration = 0;
  private vehicleMarkerZoom = 0;
  private serviceLightsSource: readonly SpriteCommand[] | null = null;
  private serviceLightTargets: readonly {
    command: SpriteCommand;
    kind: ServiceLightKind;
  }[] = [];
  private serviceLightFrame = -2;
  private serviceLightsVisible = false;
  private analyticsKey: readonly unknown[] = [];
  private stopAccessKey: Readonly<{
    core: SimulationCore;
    roadRevision: number;
    transitRevision: number;
    turn: number;
  }> | null = null;
  private outlinedParcel: Parcel = undefined;
  private lastSelected: CellSelection = null;
  private lastPreviewPath: readonly CellCoord[] = EMPTY_PATH;
  private lastWorldSize: RendererWorldSize | null = null;
  private urbanFabricOverlayMode: UrbanFabricOverlayMode = "none";
  private urbanFabricSelectedParcelId: string | null = null;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.canvas.addEventListener("webglcontextrestored", () => {
      this.frameDirty = true;
    });
    this.initializing = this.initialize();
  }

  get cellSize(): number {
    return this.camera.tileWidth;
  }
  get tileWidth(): number {
    return this.camera.tileWidth;
  }
  get tileHeight(): number {
    return this.camera.tileHeight;
  }
  get zoom(): number {
    return this.camera.zoom;
  }
  get quarterTurns(): number {
    return this.camera.quarterTurns;
  }
  get currentUrbanFabricOverlayMode(): UrbanFabricOverlayMode {
    return this.urbanFabricOverlayMode;
  }
  get currentUrbanFabricSelectedParcelId(): string | null {
    return this.urbanFabricSelectedParcelId;
  }

  setUrbanFabricOverlay(
    mode: UrbanFabricOverlayMode,
    selectedParcelId: string | null = null,
  ): void {
    this.urbanFabricOverlayMode = mode;
    this.urbanFabricSelectedParcelId = selectedParcelId;
  }

  focusCell(
    x: number,
    y: number,
    core: SimulationCore,
    animate: boolean,
  ): void {
    const { width, height } = this.canvas.getBoundingClientRect();
    const anchor = { x: width / 2, y: height / 2 };
    this.camera.focusOn(
      { x, y },
      this.worldSize(core),
      anchor,
      animate && this.previousCore === core && !this.reduceMotion.matches
        ? performance.now()
        : undefined,
    );
  }

  cancelFocus(): void {
    this.camera.cancelFocus();
  }

  pan(dx: number, dy: number): void {
    this.camera.pan(dx, dy);
  }
  zoomBy(factor: number, anchorX: number, anchorY: number): void {
    this.camera.zoomBy(factor, anchorX, anchorY);
  }

  rotate(direction: -1 | 1): void {
    const size = this.lastWorldSize;
    const rect = this.canvas.getBoundingClientRect();
    if (size && rect.width > 0 && rect.height > 0) {
      this.camera.rotateAroundCanvasPoint(direction, size, {
        x: rect.width / 2,
        y: rect.height / 2,
      });
      return;
    }
    this.camera.rotate(direction);
  }

  worldToCanvas(x: number, y: number, core: SimulationCore): GpuPoint {
    return this.camera.worldToCanvas(x, y, this.worldSize(core));
  }

  worldMetersToCanvas(point: WorldPoint, core: SimulationCore): GpuPoint {
    return this.worldToCanvas(
      point.x / LEGACY_CELL_SIZE_METERS,
      point.y / LEGACY_CELL_SIZE_METERS,
      core,
    );
  }

  parcelMetersToCanvas(point: WorldPoint, core: SimulationCore): GpuPoint {
    const cell = parcelMetersToCellPoint(point);
    return this.worldToCanvas(cell.x, cell.y, core);
  }

  canvasToCell(
    clientX: number,
    clientY: number,
    core: SimulationCore,
  ): { x: number; y: number } | null {
    const rect = this.canvas.getBoundingClientRect();
    return this.camera.canvasToCell(
      clientX - rect.left,
      clientY - rect.top,
      this.worldSize(core),
    );
  }

  tilePolygon(x: number, y: number, core: SimulationCore): readonly GpuPoint[] {
    return this.camera.tilePolygon(x, y, this.worldSize(core));
  }

  async preloadAssets(): Promise<void> {
    await this.initializing;
    await this.atlases.loadAll();
  }

  assetDiagnostics(): readonly string[] {
    return this.atlases.diagnostics();
  }

  /** Presentation-only introspection for smokes/perf checks. */
  debugSceneStats(): Readonly<Record<string, number>> {
    return Object.freeze({
      atlasGeneration: this.atlases.generation,
      terrainSprites: this.terrainTileCount,
      terrainChunks: this.terrainChunks.size,
      visibleTerrainChunks: this.visibleTerrainChunks,
      roadSprites: this.roadSprites.spriteCount,
      visibleRoadDrawables: this.roadSprites.visibleDrawables,
      culledRoadDrawables:
        this.roadSprites.indexedDrawables - this.roadSprites.visibleDrawables,
      objectSprites: this.objectSprites.spriteCount,
      visibleObjectDrawables: this.objectSprites.visibleDrawables,
      culledObjectDrawables:
        this.objectSprites.indexedDrawables -
        this.objectSprites.visibleDrawables,
      vehicleSprites: this.vehicleSprites.spriteCount,
      terrainRebuilds: this.terrainRebuilds,
      staticRebuilds: this.staticRebuilds,
      zoningRebuilds: this.zoningRebuilds,
      objectRebuilds: this.objectRebuilds,
      renderedFrames: this.renderedFrames,
    });
  }

  resize(): void {
    if (!this.initialized) return;
    const rect = this.canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    this.application.renderer.resize(
      Math.round(rect.width),
      Math.round(rect.height),
    );
    this.frameDirty = true;
  }

  draw(
    core: SimulationCore,
    overlayMode: TrafficOverlayMode,
    selected: CellSelection,
    previewPath: readonly CellCoord[] = EMPTY_PATH,
    serviceOverlayMode: ServiceOverlayMode = "none",
    transitOverlayMode: TransitOverlayMode = "none",
    economyOverlayMode: EconomyOverlayMode = "none",
    urbanFabricOverlayMode?: UrbanFabricOverlayMode,
    selectedParcelId?: string | null,
    tickFraction = 0,
  ): void {
    const size = this.worldSize(core);
    if (!this.initialized) return;

    const coreChanged = core !== this.previousCore;
    this.previousCore = core;
    if (coreChanged) {
      this.camera.cancelFocus();
    } else if (this.camera.focusInProgress) {
      const { width, height } = this.canvas.getBoundingClientRect();
      this.camera.advanceFocus(
        performance.now(),
        size,
        { x: width / 2, y: height / 2 },
        this.reduceMotion.matches,
      );
    }
    const { generation } = this.atlases;
    const hasNewArt = this.artGeneration !== generation;
    this.artGeneration = generation;
    const terrainChanged = this.syncTerrain(core, size);
    const viewChanged = this.syncView(terrainChanged);
    const staticChanged = this.syncStaticScene(
      core,
      size,
      coreChanged || terrainChanged,
      hasNewArt,
    );
    if (viewChanged || staticChanged) {
      this.roadSprites.cull(this.view, this.camera.zoom);
      this.lotSprites.cull(this.view, this.camera.zoom);
      this.shadowSprites.cull(this.view, this.camera.zoom);
      this.objectSprites.cull(this.view, this.camera.zoom);
    }
    if (coreChanged) this.trackJourney(null);
    const motionChanged = this.reduced !== this.reduceMotion.matches;
    this.reduced = this.reduceMotion.matches;
    // GameApp retains the sub-tick remainder while paused and clears it on load.
    if (!this.reduced || coreChanged)
      this.motionTime = (core.clock.tick + tickFraction) * 100;
    const vehiclesChanged = this.syncVehicles(
      core,
      size,
      coreChanged || terrainChanged,
      staticChanged || (hasNewArt && this.vehicleSprites.isWaiting),
    );
    const streetChanged = this.syncStreetLife(
      core,
      size,
      viewChanged || staticChanged || motionChanged || hasNewArt,
    );
    if (vehiclesChanged || streetChanged || viewChanged || staticChanged)
      this.drawBrakeLights();
    const hoistsChanged = this.syncHoists();
    const signalsChanged = this.syncSignals(core);
    const serviceLightsChanged = this.syncServiceLights(
      core,
      size,
      vehiclesChanged || viewChanged,
      core.clock.speed > 0 && !this.reduceMotion.matches,
    );
    const overlaysChanged = this.syncOverlay(
      core,
      size,
      viewChanged || coreChanged || terrainChanged,
      overlayMode,
      serviceOverlayMode,
      transitOverlayMode,
      economyOverlayMode,
      urbanFabricOverlayMode ?? this.urbanFabricOverlayMode,
      selectedParcelId === undefined
        ? this.urbanFabricSelectedParcelId
        : selectedParcelId,
    );
    // Pointer move can rebuild a Manhattan path without leaving the same tile.
    // Keep the existing GPU geometry (and idle frame) for equivalent input.
    const selectionChanged =
      viewChanged ||
      terrainChanged ||
      !sameCellSelection(this.lastSelected, selected) ||
      !sameCellPath(this.lastPreviewPath, previewPath);
    this.lastSelected = selected;
    this.lastPreviewPath = previewPath;
    if (selectionChanged) {
      this.drawSelection(size, selected, previewPath);
    }

    if (
      this.frameDirty ||
      viewChanged ||
      terrainChanged ||
      staticChanged ||
      vehiclesChanged ||
      streetChanged ||
      hoistsChanged ||
      signalsChanged ||
      serviceLightsChanged ||
      overlaysChanged ||
      selectionChanged
    ) {
      this.application.render();
      this.renderedFrames++;
      this.frameDirty = false;
    }
  }

  private async initialize(): Promise<void> {
    await this.application.init({
      canvas: this.canvas,
      preference: "webgl",
      powerPreference: "high-performance",
      antialias: true,
      autoDensity: true,
      resolution: Math.max(1, window.devicePixelRatio || 1),
      autoStart: false,
      background: "#101f2d",
      resizeTo: this.canvas.parentElement ?? window,
    });

    this.world.addChild(
      this.terrainBase,
      this.terrainLayer,
      this.zoningLayer,
      this.roadSprites.container,
      this.roadLayer,
      this.lotSprites.container,
      this.shadowSprites.container,
      this.shadowLayer,
      this.objectSprites.container,
      this.frontStreetLayer,
      this.vehicleSprites.container,
      this.vehicleLayer,
      this.brakeLayer,
      this.serviceLightLayer,
      this.journeyLayer,
      this.analyticsLayer,
      this.stopAccessLayer,
    );
    // The camera moves whole groups, so a pan or zoom leaves every sprite alone.
    this.world.enableRenderGroup();
    this.terrainLayer.enableRenderGroup();
    this.application.stage.addChild(
      this.world,
      this.parcelOutline,
      this.selectionLayer,
    );
    this.initialized = true;
  }

  private logicalPoint(
    command: SpriteCommand,
    size: RendererWorldSize,
  ): GpuPoint {
    return this.camera.worldToLogical(command.x, command.y, size);
  }

  private logicalRect(
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    size: RendererWorldSize,
  ): readonly GpuPoint[] {
    return [
      this.camera.worldToLogical(x1, y1, size),
      this.camera.worldToLogical(x2, y1, size),
      this.camera.worldToLogical(x2, y2, size),
      this.camera.worldToLogical(x1, y2, size),
    ];
  }

  private logicalDiamond(
    x: number,
    y: number,
    size: RendererWorldSize,
  ): readonly GpuPoint[] {
    const center = this.camera.worldToLogical(x, y, size);
    const halfW = this.camera.tileWidth / this.camera.zoom / 2;
    const halfH = this.camera.tileHeight / this.camera.zoom / 2;
    return [
      { x: center.x, y: center.y - halfH },
      { x: center.x + halfW, y: center.y },
      { x: center.x, y: center.y + halfH },
      { x: center.x - halfW, y: center.y },
    ];
  }

  private syncView(terrainChanged: boolean): boolean {
    const { width, height } = this.application.renderer.screen;
    const pan = this.camera.panOffset;
    const zoom = this.camera.zoom;
    const changed =
      this.viewWidth !== width ||
      this.viewHeight !== height ||
      this.world.x !== pan.x ||
      this.world.y !== pan.y ||
      this.world.scale.x !== zoom;
    if (!changed && !terrainChanged) return false;
    this.viewWidth = width;
    this.viewHeight = height;
    this.world.position.set(pan.x, pan.y);
    this.world.scale.set(zoom);

    this.view = {
      left: -pan.x / zoom,
      top: -pan.y / zoom,
      right: (width - pan.x) / zoom,
      bottom: (height - pan.y) / zoom,
    };
    this.visibleTerrainChunks = 0;
    for (const chunk of this.terrainChunks.values()) {
      chunk.container.visible = intersects(chunk, this.view);
      chunk.waterDetail.visible = zoom >= 0.7;
      if (chunk.container.visible) this.visibleTerrainChunks++;
    }
    return changed;
  }

  private syncTerrain(core: SimulationCore, size: RendererWorldSize): boolean {
    const turn = this.camera.quarterTurns;
    const generation = this.atlases.generation;
    const terrainRevision = core.world.terrainEditRevision;
    const key = this.terrainKey;
    if (
      key &&
      key.terrain === core.terrain &&
      key.terrainRevision === terrainRevision &&
      key.turn === turn &&
      (key.generation === generation || !this.terrainIsWaiting)
    )
      return false;
    this.terrainKey = {
      terrain: core.terrain,
      terrainRevision,
      turn,
      generation,
    };
    this.terrainIsWaiting = false;
    this.terrainRebuilds++;
    this.terrainTileCount = 0;
    const isLand = (x: number, y: number): boolean =>
      x >= 0 &&
      y >= 0 &&
      x < size.width &&
      y < size.height &&
      !core.terrain.get(x, y).water;
    this.terrainChunks.clear();
    for (const child of this.terrainLayer.removeChildren())
      child.destroy({ children: true });
    this.terrainBase.clear();
    this.fillPolygon(
      this.terrainBase,
      this.logicalRect(-0.5, -0.5, size.width - 0.5, size.height - 0.5, size),
      "#788565",
      1,
    );
    // Underpaint contiguous water so the atlas diamonds' antialiased edges
    // blend into water even when the tiles rotate or change mip levels.
    for (let y = 0; y < size.height; y++) {
      let x = 0;
      while (x < size.width) {
        if (!core.terrain.get(x, y).water) {
          x++;
          continue;
        }
        const start = x++;
        while (x < size.width && core.terrain.get(x, y).water) x++;
        this.fillPolygon(
          this.terrainBase,
          this.logicalRect(start - 0.5, y - 0.5, x - 0.5, y + 0.5, size),
          "#356282",
          1,
        );
      }
    }

    const columns = Math.ceil(size.width / TERRAIN_CHUNK_SIZE);
    for (const command of terrainCommands(core, this.assetCatalog, turn)) {
      const { x, y } = command;
      const bucket =
        Math.floor(y / TERRAIN_CHUNK_SIZE) * columns +
        Math.floor(x / TERRAIN_CHUNK_SIZE);
      let chunk = this.terrainChunks.get(bucket);
      if (!chunk) {
        chunk = this.createTerrainChunk();
        this.terrainChunks.set(bucket, chunk);
        this.terrainLayer.addChild(chunk.container);
      }

      const at = this.logicalPoint(command, size);
      chunk.left = Math.min(chunk.left, at.x - HALF_TILE_WIDTH - 2);
      chunk.top = Math.min(chunk.top, at.y - HALF_TILE_HEIGHT - 2);
      chunk.right = Math.max(chunk.right, at.x + HALF_TILE_WIDTH + 2);
      chunk.bottom = Math.max(chunk.bottom, at.y + HALF_TILE_HEIGHT + 2);

      const cell = core.terrain.get(x, y);
      const east = x + 1 < size.width ? core.terrain.get(x + 1, y) : cell;
      const south = y + 1 < size.height ? core.terrain.get(x, y + 1) : cell;
      const texture = this.atlases.texture(command.assetId);
      const shoreEdges = this.drawTerrainEdges(
        core.terrain,
        size,
        chunk.surface,
        x,
        y,
        cell.water,
      );
      if (texture) {
        // Options would be copied twice each, which is slow for a whole map.
        const tile = new Particle(texture.texture);
        tile.x = at.x;
        tile.y = at.y;
        tile.anchorX = texture.anchor.x;
        tile.anchorY = texture.anchor.y;
        tile.scaleX = tile.scaleY = artScale(texture.entry);
        tile.tint = terrainTint(
          cell,
          east,
          south,
          cell.water ? coastInfluence(x, y, isLand) : 0,
        );
        chunk.tiles.particleChildren.push(tile);
        this.terrainTileCount++;
      } else {
        if (this.atlases.isLoading(command.assetId))
          this.terrainIsWaiting = true;
        if (!this.atlases.hasEntry(command.assetId))
          this.atlases.noteMissingEntry(command.assetId);
        const biome =
          command.fallback.kind === "terrain"
            ? command.fallback.biome
            : "grass";
        // Draw fallback tiles behind the shoreline geometry, just like atlas tiles.
        this.fillDiamond(
          this.terrainBase,
          this.logicalDiamond(x, y, size),
          TERRAIN_COLORS[biome] ?? "#8ea86f",
          1,
          "#263a3c",
          0.34,
        );
      }

      if (!cell.buildable && !cell.water)
        this.fillDiamond(
          chunk.surface,
          this.logicalDiamond(x, y, size),
          "#e6d7b1",
          0.1,
        );
      if (cell.water && (x * 13 + y * 29) % 11 < 3) {
        const length = 4 + ((x * 7 + y * 3) % 9);
        chunk.waterDetail
          .moveTo(at.x - length, at.y - 1)
          .lineTo(at.x + length, at.y - 1)
          .stroke({
            color: "#c1f5eb",
            alpha: shoreEdges ? 0.45 : 0.23,
            width: 1,
          });
        chunk.waterDetail
          .moveTo(at.x - length / 3, at.y + 3)
          .lineTo(at.x + length / 2, at.y + 3)
          .stroke({ color: "#a5e4df", alpha: 0.21, width: 1 });
      }
    }
    for (const { tiles } of this.terrainChunks.values()) tiles.update();
    return true;
  }

  private createTerrainChunk(): TerrainChunk {
    const container = new Container();
    const tiles = new ParticleContainer({
      dynamicProperties: { position: false },
    });
    const surface = new Graphics();
    const waterDetail = new Graphics();
    container.addChild(tiles, surface, waterDetail);
    return {
      container,
      tiles,
      surface,
      waterDetail,
      left: Infinity,
      top: Infinity,
      right: -Infinity,
      bottom: -Infinity,
    };
  }

  private drawTerrainEdges(
    terrain: TerrainGrid,
    size: RendererWorldSize,
    surface: Graphics,
    x: number,
    y: number,
    water: boolean,
  ): number {
    let shoreEdges = 0;
    for (const {
      dx,
      dy,
      corners: [[ax, ay], [bx, by]],
    } of TILE_EDGES) {
      const nx = x + dx;
      const ny = y + dy;
      const inBounds = terrain.inBounds(nx, ny);
      if (inBounds && (!water || terrain.get(nx, ny).water)) continue;
      const a = this.camera.worldToLogical(x + ax, y + ay, size);
      const b = this.camera.worldToLogical(x + bx, y + by, size);
      const center = this.camera.worldToLogical(x, y, size);
      if (inBounds) {
        shoreEdges++;
        // Keep the shallow bank and foam on the water side of the shared edge.
        const x1 = a.x * 0.8 + center.x * 0.2,
          y1 = a.y * 0.8 + center.y * 0.2;
        const x2 = b.x * 0.8 + center.x * 0.2,
          y2 = b.y * 0.8 + center.y * 0.2;
        surface
          .poly([a.x, a.y, b.x, b.y, x2, y2, x1, y1])
          .fill({ color: "#65bdad", alpha: 0.52 });
        surface
          .moveTo(x1, y1)
          .lineTo(x2, y2)
          .stroke({ color: "#dcf7d7", alpha: 0.66, width: 1.2 });
      } else if ((a.y + b.y) / 2 > center.y) {
        const base = 13;
        this.terrainBase
          .poly([a.x, a.y, b.x, b.y, b.x, b.y + base, a.x, a.y + base])
          .fill(water ? "#174255" : a.y < b.y ? "#635340" : "#413c37");
        this.terrainBase
          .moveTo(a.x, a.y + 5)
          .lineTo(b.x, b.y + 5)
          .stroke({
            color: water ? "#499392" : "#ab8b63",
            alpha: 0.62,
            width: 2,
          });
      }
    }
    return shoreEdges;
  }

  private syncStaticScene(
    core: SimulationCore,
    size: RendererWorldSize,
    reset: boolean,
    hasNewArt: boolean,
  ): boolean {
    const roadsChanged =
      reset ||
      (hasNewArt && this.roadSprites.isWaiting) ||
      this.roadRevision !== core.roads.geometryRevision;
    const zoningChanged =
      reset || this.zoneRevision !== core.zoning.cellRevision;
    const markers = core.transportation3R.transportMarkers();
    const crashes = markers.crashes
      .map(({ id, x, y, severity }) => `${id}:${x},${y}:${severity}`)
      .join("|");
    const tick = core.clock.tick;
    const stageChanged =
      this.constructionTick !== tick &&
      this.constructionStages.some(
        ({ building, stage }) => constructionStageFor(building, tick) !== stage,
      );
    this.constructionTick = tick;
    const recreationZones =
      roadsChanged || zoningChanged
        ? recreationZoningSignature(core)
        : this.recreationZones;
    const recreationChanged = this.recreationZones !== recreationZones;
    this.recreationZones = recreationZones;
    const objectsChanged =
      roadsChanged ||
      recreationChanged ||
      stageChanged ||
      (hasNewArt &&
        (this.lotSprites.isWaiting ||
          this.shadowSprites.isWaiting ||
          this.objectSprites.isWaiting)) ||
      this.buildingRevision !== core.buildings.legacyRevision ||
      this.serviceRevision !== core.services.revision ||
      this.utilityRevision !== core.utilities.facilityRevision ||
      this.depotRevision !== core.transitFleet.depotRevision ||
      this.junctions !== markers.junctions ||
      this.crashSignature !== crashes;

    if (zoningChanged) {
      this.zoneRevision = core.zoning.cellRevision;
      this.zoningRebuilds++;
      this.zoningLayer.clear();
      for (const zone of core.zoning.list()) {
        this.fillDiamond(
          this.zoningLayer,
          this.logicalDiamond(zone.x, zone.y, size),
          ZONE_COLORS[zone.zone] ?? "#ffffff",
          0.28,
        );
      }
    }

    if (roadsChanged) {
      this.roadRevision = core.roads.geometryRevision;
      this.roadLayer.clear();
      const misses = this.roadSprites.sync(
        roadCommands(core, this.camera.quarterTurns),
        (command) => this.logicalPoint(command, size),
      );
      for (const command of misses) {
        const roadType =
          command.fallback.kind === "road"
            ? command.fallback.roadType
            : "local";
        this.fillDiamond(
          this.roadLayer,
          this.logicalDiamond(command.x, command.y, size),
          ROAD_COLORS[roadType] ?? "#66584f",
          1,
          "#c5b7a7",
          0.12,
        );
        const center = this.logicalPoint(command, size);
        this.roadLayer
          .moveTo(center.x - 7.7, center.y)
          .lineTo(center.x + 7.7, center.y)
          .stroke({ color: "#d8d1c8", alpha: 0.2, width: 1 });
      }
    }

    if (
      roadsChanged ||
      this.crashSignature !== crashes ||
      this.buildingRevision !== core.buildings.legacyRevision
    ) {
      this.blockedCells = new Set(
        markers.crashes.map(({ x, y }) => `${x},${y}`),
      );
      const paths = `${core.roads.geometryRevision}|${crashes}`;
      if (this.frontageCore !== core || this.frontagePaths !== paths) {
        this.frontageCore = core;
        this.frontagePaths = paths;
        this.frontages = streetFrontages(core.roads.list(), markers.crashes);
      }
      this.streetBlocks = routesAlong(
        this.frontages,
        core.buildings.list(),
      ).map((route) => {
        const { x, y, dx, dy, distance } = route;
        const a = this.camera.worldToLogical(x, y, size);
        const b = this.camera.worldToLogical(
          x + dx * distance,
          y + dy * distance,
          size,
        );
        return {
          route,
          bounds: {
            left: Math.min(a.x, b.x) - 6,
            right: Math.max(a.x, b.x) + 6,
            top: Math.min(a.y, b.y) - 12,
            bottom: Math.max(a.y, b.y) + 5,
          },
        };
      });
    }
    if (objectsChanged) {
      this.buildingRevision = core.buildings.legacyRevision;
      this.serviceRevision = core.services.revision;
      this.utilityRevision = core.utilities.facilityRevision;
      this.depotRevision = core.transitFleet.depotRevision;
      if (this.junctions !== markers.junctions) {
        this.junctions = markers.junctions;
        this.controls.clear();
        for (const marker of markers.junctions)
          this.controls.set(`n:${marker.x},${marker.y}`, marker);
      }
      this.crashSignature = crashes;
      this.constructionStages = core.buildings
        .list()
        .filter((building) => building.status === "construction")
        .map((building) => ({
          building,
          stage: constructionStageFor(building, tick),
        }));
      this.objectRebuilds++;
      const commands = objectCommands(
        core,
        this.assetCatalog,
        this.camera.quarterTurns,
        this.objectMemory,
      );
      const place = (command: SpriteCommand) =>
        this.logicalPoint(command, size);
      this.lotSprites.sync(lotCommands(commands, this.assetCatalog), place);
      this.shadowSprites.sync(
        shadowCommands(commands, this.assetCatalog),
        place,
      );
      this.drawBuildingShadows(commands, size);
      // Interleave actors with retained object rows so only nearer facades occlude them.
      const priorBands = new Map(
        this.streetBands.map((band) => [band.beforeY, band]),
      );
      this.streetBands.length = 0;
      this.objectSprites.sync(commands, place, {
        inlineFallback: (command) => this.blockFallback(command),
        below: ({ y }) => {
          if (
            !this.streetBlocks.length ||
            y <= (this.streetBands.at(-1)?.beforeY ?? -Infinity)
          )
            return null;
          const band = priorBands.get(y) ?? {
            beforeY: y,
            layer: new Container(),
          };
          priorBands.delete(y);
          this.streetBands.push(band);
          return band.layer;
        },
        above: (sprite, entry, key) => this.movingPart(sprite, entry, key),
      });
      for (const { layer } of priorBands.values()) {
        layer.removeChildren();
        layer.destroy();
      }
      removeWhere(this.hoists, ({ graphic }) => graphic.destroyed);
      removeWhere(this.signals, ({ graphic }) => graphic.destroyed);
    }

    if (!zoningChanged && !roadsChanged && !objectsChanged) return false;
    this.staticRebuilds++;
    return true;
  }

  /** Hoists of cranes and lights of signals. They stay right above their own site. */
  private movingPart(
    sprite: Sprite,
    entry: AssetManifestEntry,
    key: string,
  ): Container | null {
    const height = craneHeight(entry);
    const signal =
      entry.category === "transport" && entry.subcategory === "signal";
    if (height === undefined && !signal) return null;
    const graphic = new Graphics();
    graphic.scale.set(SOURCE_ART_SCALE);
    if (height === undefined) {
      // Match the height variation in isometric_art._utility_variant.
      const style = Number(/_v(\d+)_o/.exec(entry.assetId)?.[1] ?? 1) - 1;
      this.signals.push({
        sprite,
        graphic,
        node: key.replace("junction:", "n:"),
        scale: style ? 0.8 + 0.035 * (style % 6) : 1,
        phase: null,
      });
    } else {
      this.hoists.push({
        sprite,
        graphic,
        height,
        offset: visualHash32(key) % 240,
        frame: -1,
      });
    }
    return graphic;
  }

  private drawBuildingShadows(
    commands: readonly SpriteCommand[],
    size: RendererWorldSize,
  ): void {
    // Rendered buildings bring their own.
    const blocks = commands.filter(
      ({ fallback, key, assetId }) =>
        fallback.kind === "block" &&
        !this.shadowSprites.sprite(key) &&
        !this.atlases.isLoading(assetId),
    );
    const places = `${this.camera.quarterTurns}|${blocks
      .map(({ x, y, fallback }) =>
        fallback.kind === "block" ? `${x},${y},${fallback.height}` : "",
      )
      .join("|")}`;
    if (places === this.blockShadows) return;
    this.blockShadows = places;
    this.shadowLayer.clear();
    for (const command of blocks) {
      if (command.fallback.kind !== "block") continue;
      const { x, y } = this.logicalPoint(command, size);
      const reach = command.fallback.height * 0.82;
      this.shadowLayer
        .poly([
          x - 22,
          y + 4,
          x - 3,
          y - 10,
          x + reach + 18,
          y + 3,
          x + reach,
          y + 13,
          x + 2,
          y + 15,
        ])
        .fill({ color: "#192e3a", alpha: 0.24 });
      this.shadowLayer
        .ellipse(x + 4, y + 4, 23, 8)
        .fill({ color: "#192e3a", alpha: 0.26 });
    }
  }

  /** A plain block around its own origin. */
  private blockFallback(command: SpriteCommand): Graphics | null {
    if (command.fallback.kind !== "block") return null;
    const palette = BLOCK_PALETTES[command.fallback.style];
    const base = [
      { x: 0, y: -HALF_TILE_HEIGHT },
      { x: HALF_TILE_WIDTH, y: 0 },
      { x: 0, y: HALF_TILE_HEIGHT },
      { x: -HALF_TILE_WIDTH, y: 0 },
    ];
    const height = command.fallback.height;
    const top = base.map((point) => ({ x: point.x, y: point.y - height }));
    const eastSide = [base[1]!, base[2]!, top[2]!, top[1]!];
    const westSide = [base[2]!, base[3]!, top[3]!, top[2]!];
    const graphics = new Graphics();
    this.fillPolygon(
      graphics,
      westSide,
      palette.left,
      1,
      palette.outline,
      0.5,
      1,
    );
    this.fillPolygon(
      graphics,
      eastSide,
      palette.right,
      1,
      palette.outline,
      0.5,
      1,
    );
    this.fillPolygon(graphics, top, palette.top, 1, palette.outline, 0.72, 1);
    return graphics;
  }

  private syncVehicles(
    core: SimulationCore,
    size: RendererWorldSize,
    reset: boolean,
    sceneChanged: boolean,
  ): boolean {
    const tick = core.clock.tick;
    const graphRevision = core.transportationGraph.revision;
    const transitRevision = core.transit.revision;
    const now = performance.now();
    let changed = false;
    let markersChanged = false;
    if (
      reset ||
      sceneChanged ||
      tick !== this.vehicleTick ||
      graphRevision !== this.vehicleGraphRevision ||
      transitRevision !== this.vehicleTransitRevision
    ) {
      const commands = vehicleCommands(
        core,
        this.assetCatalog,
        this.camera.quarterTurns,
      );
      const motions: VehicleMotion[] = [];
      const priorMoving = this.movingVehicleKeys;
      const nextMoving = new Set<string>();
      const interpolate =
        !reset &&
        tick === this.vehicleTick + 1 &&
        core.clock.speed > 0 &&
        !this.reduceMotion.matches;
      this.vehicleMisses = this.vehicleSprites.sync(commands, (command) => {
        const to = this.logicalPoint(command, size);
        const sprite = interpolate
          ? this.vehicleSprites.sprite(command.key)
          : undefined;
        if (sprite && this.atlases.texture(command.assetId)) {
          const from = { x: sprite.x, y: sprite.y };
          const distance = Math.hypot(to.x - from.x, to.y - from.y);
          if (
            distance > 0.01 &&
            distance <= DEFAULT_ISO_METRICS.tileWidth * 1.5
          ) {
            const braking =
              command.queued ||
              (command.approach &&
                this.activeCrossings.has(command.approach.node));
            if (!braking) nextMoving.add(command.key);
            const profile = braking
              ? "brake"
              : priorMoving.has(command.key)
                ? "cruise"
                : "pullAway";
            motions.push({ sprite, from, to, profile });
          }
        }
        return to;
      });
      this.vehicleMotions = motions;
      this.movingVehicleKeys = nextMoving;
      this.vehiclePhase = -1;
      this.vehicleMotionStarted = now;
      this.vehicleMotionDuration = 100 / Math.max(1, core.clock.speed);
      this.vehicleTick = tick;
      this.vehicleGraphRevision = graphRevision;
      this.vehicleTransitRevision = transitRevision;
      changed = this.vehicleCommands.length > 0 || commands.length > 0;
      markersChanged = changed;
      this.vehicleCommands = commands;
    }

    if (this.vehicleMotions.length > 0) {
      const phase = vehicleMotionFrame(
        now - this.vehicleMotionStarted,
        this.vehicleMotionDuration,
        core.clock.speed === 0 || this.reduceMotion.matches,
      );
      if (phase !== this.vehiclePhase) {
        for (const { sprite, from, to, profile } of this.vehicleMotions) {
          const travel = traveledVehicleProgress(phase, profile);
          sprite.position.set(
            from.x + (to.x - from.x) * travel,
            from.y + (to.y - from.y) * travel,
          );
        }
        this.vehiclePhase = phase;
        if (phase === 1) this.vehicleMotions = [];
        changed = true;
      }
    }

    if (markersChanged || this.vehicleMarkerZoom !== this.camera.zoom) {
      this.drawVehicleMarkers(size);
    }
    return changed;
  }

  private syncStreetLife(
    core: SimulationCore,
    size: RendererWorldSize,
    refresh: boolean,
  ): boolean {
    if (refresh) {
      this.visibleRoutes = [];
      if (this.camera.zoom >= 0.7) {
        for (const { route, bounds } of this.streetBlocks) {
          if (intersects(bounds, this.view)) this.visibleRoutes.push(route);
          if (this.visibleRoutes.length === 96) break;
        }
      }
    }
    const source = core.mobility.streetJourneys();
    const updateJourneys =
      refresh ||
      this.trackingDirty ||
      this.journeySource !== source ||
      ((this.journeys.length > 0 ||
        this.activeCrossings.size > 0 ||
        core.mobility.crossingWindows().length > 0) &&
        this.journeyTick !== core.clock.tick);
    if (updateJourneys) {
      this.trackingDirty = false;
      this.journeySource = source;
      this.journeyTick = core.clock.tick;
      this.journeys = [];
      this.activeCrossings.clear();
      this.journeyLayer.clear();
      const priority = core.mobility.crossingNodes(core.clock.tick);
      for (const node of priority) this.activeCrossings.add(node);
      const occupied = crossingTraffic(
        source.length && this.controls.size ? this.vehicleCommands : [],
        priority,
      );
      for (const trace of source) {
        let admissions = this.crossingAdmissions.get(trace);
        if (!admissions) {
          admissions = new Map();
          this.crossingAdmissions.set(trace, admissions);
        }
        const pose = journeyPose(
          trace,
          core.clock.tick,
          this.camera.quarterTurns,
          (x, y) => core.roads.has(x, y) && !this.blockedCells.has(`${x},${y}`),
          (x, y) => {
            const marker = this.controls.get(`n:${x},${y}`);
            return marker?.control === "stop"
              ? "stop"
              : (marker?.timing ?? null);
          },
          admissions,
          occupied,
        );
        if (!pose) continue;
        this.journeys.push(pose);
        const cell = trace.path[pose.index];
        if (cell && pose.status === "crossing")
          this.activeCrossings.add(`n:${cell.x},${cell.y}`);
        if (this.tracked !== `${trace.id}/${trace.mode}`) continue;
        trace.path.forEach(({ x, y }, i) => {
          const point = this.camera.worldToLogical(x, y, size);
          if (i === 0) this.journeyLayer.moveTo(point.x, point.y);
          else this.journeyLayer.lineTo(point.x, point.y);
        });
        const marker = this.camera.worldToLogical(pose.x, pose.y, size);
        this.journeyLayer
          .stroke({ width: 2, color: 0x23e5ef, alpha: 0.85 })
          .circle(marker.x, marker.y - 4, 8)
          .stroke({ width: 1.6, color: 0xffe16c });
      }
    }
    const frame = Math.floor(this.motionTime * 0.03);
    if (!updateJourneys && frame === this.lastStreetFrame) return false;
    this.lastStreetFrame = frame;
    let used = 0;
    const poses: ReturnType<typeof streetPose>[] = [];
    if (!this.reduceMotion.matches && this.camera.zoom >= 0.7) {
      for (const pose of this.journeys) {
        const { x, y } = this.camera.worldToLogical(pose.x, pose.y, size);
        if (
          x < this.view.left - 6 ||
          x > this.view.right + 6 ||
          y < this.view.top - 5 ||
          y > this.view.bottom + 12
        )
          continue;
        poses.push(pose);
        if (poses.length === 96) break;
      }
    }
    for (const route of this.visibleRoutes) {
      if (poses.length === 96) break;
      poses.push(
        streetPose(route, (frame * 1000) / 30, this.camera.quarterTurns),
      );
    }
    for (const pose of poses) {
      const art = this.atlases.texture(pose.assetId);
      if (!art) continue;
      let sprite = this.streetSprites[used++];
      if (!sprite) {
        sprite = new Sprite(art.texture);
        sprite.scale.set(SOURCE_ART_SCALE);
        sprite.anchor.set(art.anchor.x, art.anchor.y);
        this.streetSprites.push(sprite);
      }
      sprite.texture = art.texture;
      sprite.position.copyFrom(
        this.camera.worldToLogical(pose.x, pose.y, size),
      );
      const parent =
        this.streetBands.find((band) => sprite.y < band.beforeY)?.layer ??
        this.frontStreetLayer;
      if (sprite.parent !== parent) parent.addChild(sprite);
      sprite.alpha = pose.alpha;
      sprite.visible = true;
    }
    for (const sprite of this.streetSprites.slice(used)) sprite.visible = false;
    return used > 0 || updateJourneys;
  }

  private syncSignals(core: SimulationCore): boolean {
    let changed = false;
    for (const signal of this.signals) {
      const { sprite, graphic, node, scale } = signal;
      graphic.visible = sprite.visible;
      if (!sprite.visible) continue;
      const timing = this.controls.get(node)?.timing;
      const phase = timing
        ? signalLights(timing, core.clock.tick, this.camera.quarterTurns)
        : null;
      if (phase === signal.phase) continue;
      changed = true;
      signal.phase = phase;
      graphic.clear();
      if (!phase) continue;
      // Source-space lenses from transport_signal, including its front-face offset.
      for (const [x, y, axis] of [
        [-0.22, -0.44, "horizontal"],
        [0.22, 0.44, "horizontal"],
        [0.44, -0.22, "vertical"],
      ] as const) {
        const px = (x - y) * 64;
        const py = (x + y + 0.052) * 32;
        const green = phase === axis;
        const lamp = py - (green ? 12.6 : 18.4) * scale;
        const color = green ? 0x43ffae : 0xff493c;
        graphic
          .moveTo(px, py - 18.4 * scale)
          .lineTo(px, py - 12.6 * scale)
          .stroke({ width: 3.6, color: 0x18262e, cap: "round" })
          .circle(px, lamp, 2.9)
          .fill({ color, alpha: 0.28 })
          .circle(px, lamp, 1.7)
          .fill(color);
      }
    }
    return changed;
  }

  private syncHoists(): boolean {
    const frame = Math.floor((this.motionTime % 10000) * 0.024);
    let changed = false;
    for (const rig of this.hoists) {
      const { sprite, graphic, height, offset } = rig;
      graphic.visible = sprite.visible;
      if (!sprite.visible || rig.frame === frame) continue;
      rig.frame = frame;
      const { x, y, drop } = hoistPose(height, frame + offset);
      const hook = y + drop;
      graphic
        .clear()
        .rect(x - 3, y - 2, 6, 4)
        .fill(0x334454)
        .moveTo(x, y)
        .lineTo(x, hook)
        .moveTo(x - 6, hook + 5)
        .lineTo(x, hook)
        .lineTo(x + 6, hook + 5)
        .stroke({ width: 1.4, color: 0x283944 })
        .circle(x, hook, 2)
        .fill(0xffac22)
        .rect(x - 8, hook + 5, 16, 5)
        .fill(0x803f25)
        .rect(x - 8, hook + 5, 16, 2)
        .fill(0xf6bd77)
        .rect(x - 5, hook + 5, 2, 5)
        .rect(x + 3, hook + 5, 2, 5)
        .fill(0x36434c);
      changed = true;
    }
    return changed;
  }

  private syncServiceLights(
    core: SimulationCore,
    size: RendererWorldSize,
    positionChanged: boolean,
    animate: boolean,
  ): boolean {
    const sourceChanged = this.serviceLightsSource !== this.vehicleCommands;
    if (sourceChanged) {
      this.serviceLightsSource = this.vehicleCommands;
      const cues = serviceLightCommands(core.serviceVehicles.listVehicles());
      this.serviceLightTargets = this.vehicleCommands.flatMap((command) => {
        const kind = cues.get(command.key);
        return kind === undefined ? [] : [{ command, kind }];
      });
    }
    const enabled =
      this.camera.zoom >= SERVICE_LIGHT_MIN_ZOOM &&
      this.serviceLightTargets.length > 0;
    if (!enabled) {
      if (!this.serviceLightsVisible) return false;
      this.serviceLightLayer.clear();
      this.serviceLightsVisible = false;
      return true;
    }
    const frame = animate ? serviceLightTimeFrame(performance.now()) : -1;
    if (
      !sourceChanged &&
      !positionChanged &&
      frame === this.serviceLightFrame &&
      this.serviceLightsVisible
    )
      return false;
    const previouslyVisible = this.serviceLightsVisible;
    this.serviceLightFrame = frame;
    this.serviceLightLayer.clear();
    this.serviceLightsVisible = false;
    for (const { command, kind } of this.serviceLightTargets) {
      // Interpolated sprite coordinates keep the glow attached between ticks.
      const position =
        this.vehicleSprites.sprite(command.key) ??
        this.logicalPoint(command, size);
      if (
        position.x < this.view.left - 20 ||
        position.x > this.view.right + 20 ||
        position.y < this.view.top - 20 ||
        position.y > this.view.bottom + 20
      )
        continue;
      for (const lobe of serviceLightSample(kind, frame)) {
        this.serviceLightLayer
          .circle(position.x + lobe.x, position.y + lobe.y, 1.12)
          .fill({ color: lobe.color, alpha: lobe.alpha });
      }
      this.serviceLightsVisible = true;
    }
    return previouslyVisible || this.serviceLightsVisible;
  }

  private drawBrakeLights(): void {
    this.brakeLayer.clear();
    if (this.camera.zoom < SERVICE_LIGHT_MIN_ZOOM || !this.activeCrossings.size)
      return;
    for (const { key, approach } of this.vehicleCommands) {
      if (!approach || !this.activeCrossings.has(approach.node)) continue;
      const sprite = this.vehicleSprites.sprite(key);
      if (!sprite?.visible) continue;
      // Project the rear bumper and axle perpendicular to the isometric heading.
      const dx = approach.heading === 0 || approach.heading === 3 ? 1 : -1;
      const dy = approach.heading < 2 ? 1 : -1;
      // Rendered cars are longer.
      const rear = sprite.scale.x < SOURCE_ART_SCALE ? 6.2 : 4;
      for (const side of [-1, 1]) {
        const x = sprite.x - dx * rear + side * dy * 1.7;
        const y = sprite.y - 2 - (dy * rear) / 2 - side * dx * 0.85;
        this.brakeLayer
          .circle(x, y, 1.5)
          .fill({ color: 0xff321e, alpha: 0.45 })
          .circle(x, y, 0.8)
          .fill(0xff5b42);
      }
    }
  }

  private drawVehicleMarkers(size: RendererWorldSize): void {
    this.vehicleMarkerZoom = this.camera.zoom;
    this.vehicleLayer.clear();
    const misses = new Set(this.vehicleMisses);
    for (const command of this.vehicleCommands) {
      if (misses.has(command) && command.fallback.kind === "vehicle") {
        const point = this.logicalPoint(command, size);
        this.vehicleLayer
          .circle(
            point.x,
            point.y - 2,
            Math.max(1.5 / this.camera.zoom, command.fallback.radius),
          )
          .fill({ color: command.fallback.color, alpha: 0.96 })
          .stroke({ color: "#1d2528", alpha: 0.75, width: 1 });
      } else if (command.queued && this.camera.zoom >= 0.8) {
        const point = this.logicalPoint(command, size);
        this.vehicleLayer
          .circle(point.x, point.y - 7, 2)
          .fill({ color: "#ffd166" });
      }
    }
  }

  private syncOverlay(
    core: SimulationCore,
    size: RendererWorldSize,
    viewChanged: boolean,
    traffic: TrafficOverlayMode,
    service: ServiceOverlayMode,
    transit: TransitOverlayMode,
    economy: EconomyOverlayMode,
    urbanFabric: UrbanFabricOverlayMode,
    selectedParcelId: string | null,
  ): boolean {
    const analyticsChanged = this.syncAnalytics(
      core,
      size,
      traffic,
      service,
      transit,
      economy,
    );
    const parcel =
      urbanFabric !== "none" && selectedParcelId
        ? core.cadastre.getParcel(selectedParcelId)
        : undefined;
    const outlineChanged =
      parcel !== this.outlinedParcel || (parcel !== undefined && viewChanged);
    if (outlineChanged) {
      this.outlinedParcel = parcel;
      this.parcelOutline.clear();
      if (parcel && selectedParcelId) {
        const points = core.cadastre
          .parcelPolygon(selectedParcelId)
          .map((point) => this.parcelMetersToCanvas(point, core));
        if (points.length >= 3)
          this.strokePolygon(this.parcelOutline, points, "#ffe7f7", 3, 0.95);
      }
    }
    const accessChanged = this.syncStopAccess(core, size, transit === "access");
    return analyticsChanged || outlineChanged || accessChanged;
  }

  private syncAnalytics(
    core: SimulationCore,
    size: RendererWorldSize,
    traffic: TrafficOverlayMode,
    service: ServiceOverlayMode,
    transit: TransitOverlayMode,
    economy: EconomyOverlayMode,
  ): boolean {
    const transitActive =
      transit !== "none" &&
      transit !== "access" &&
      transit !== "mode-share" &&
      transit !== "accessibility";
    const active =
      traffic !== "none" ||
      service !== "none" ||
      transitActive ||
      economy !== "none";
    if (!active) {
      if (this.analyticsKey.length === 0) return false;
      this.analyticsKey = [];
      this.analyticsLayer.clear();
      return true;
    }

    // The graphics live in logical space; pan/zoom only changes the existing
    // world container. Refresh for simulation data, topology or a new turn.
    const key = [
      core,
      this.camera.quarterTurns,
      traffic,
      service,
      transit,
      economy,
      core.transportationGraph.revision,
      core.transit.revision,
      core.buildings.legacyRevision,
      core.services.revision,
      core.clock.tick,
      core.traffic.edgeMetrics,
      core.neighborhoodSnapshot,
    ];
    if (
      this.analyticsKey.length === key.length &&
      this.analyticsKey.every((value, index) => value === key[index])
    )
      return false;
    this.analyticsKey = key;
    this.analyticsLayer.clear();
    if (transitActive) this.drawAnalyticTransit(core, size, transit);
    if (service !== "none") {
      for (const item of mapServiceOverlay(core, service).cells) {
        const color = `hsl(${Math.round(120 * item.value)},82%,52%)`;
        this.fillPolygon(
          this.analyticsLayer,
          this.logicalDiamond(item.x, item.y, size),
          color,
          0.62,
        );
      }
    }
    if (traffic !== "none") this.drawAnalyticTraffic(core, size, traffic);
    if (economy !== "none") this.drawAnalyticEconomy(core, size, economy);
    return true;
  }

  private drawAnalyticTraffic(
    core: SimulationCore,
    size: RendererWorldSize,
    mode: Exclude<TrafficOverlayMode, "none">,
  ): void {
    const graph = core.transportationGraph;
    const snapshot = mapTrafficOverlay(
      graph,
      core.traffic.edgeMetrics,
      core.trafficSnapshot,
      mode,
    );
    let maxSpeed = 1;
    let maxVolume = 1;
    for (const edge of graph.edges)
      maxSpeed = Math.max(maxSpeed, edge.freeFlowSpeedCellsPerSecond);
    for (const item of snapshot.edges)
      maxVolume = Math.max(maxVolume, item.value);
    for (const item of snapshot.edges) {
      if (mode === "bottlenecks" && item.value <= 0) continue;
      const from = graph.getNode(item.from);
      const to = graph.getNode(item.to);
      if (!from || !to) continue;
      const normalized = overlayRatio(
        item.value,
        mode === "speed" ? maxSpeed : mode === "volume" ? maxVolume : 1,
      );
      const hue =
        mode === "speed"
          ? 28 + 170 * normalized
          : mode === "volume"
            ? 36 + 250 * normalized
            : 120 - 120 * normalized;
      const color =
        mode === "bottlenecks" ? "#ff5b5b" : `hsl(${Math.round(hue)},85%,57%)`;
      // Directed edges use opposite sides of the road instead of drawing one
      // opaque direction over the other.
      this.analyticSegment(
        size,
        from,
        to,
        color,
        mode === "bottlenecks" ? 4 : 2.7,
        0.9,
        2.4,
      );
    }
  }

  private drawAnalyticTransit(
    core: SimulationCore,
    size: RendererWorldSize,
    mode: TransitOverlayMode,
  ): void {
    const snapshot = mapTransitOverlay(core, mode);
    const routeMax = snapshot.routes.reduce(
      (max, route) => Math.max(max, route.value),
      1,
    );
    const stopMax = snapshot.stops.reduce(
      (max, stop) => Math.max(max, stop.value),
      1,
    );
    if (mode !== "wait") {
      for (const route of snapshot.routes) {
        const line = core.transit.getLine(route.lineId);
        if (!line) continue;
        const ratio = overlayRatio(
          route.value,
          mode === "ridership" ? routeMax : 1,
        );
        const color =
          mode === "crowding"
            ? `hsl(${Math.round(120 * (1 - ratio))},85%,57%)`
            : mode === "reliability"
              ? `hsl(${Math.round(120 * ratio)},85%,57%)`
              : route.mode === "tram"
                ? "#ffb65f"
                : route.mode === "metro"
                  ? "#bb8cff"
                  : route.mode === "brt"
                    ? "#59d8c4"
                    : "#68a8ff";
        const width =
          mode === "routes"
            ? line.enabled
              ? 5
              : 2
            : mode === "ridership"
              ? 2 + 5 * ratio
              : 4;
        const dash =
          route.mode === "tram"
            ? ([3, 4] as const)
            : route.mode === "metro"
              ? ([12, 4] as const)
              : route.mode === "brt"
                ? ([9, 4] as const)
                : undefined;
        // As in the Canvas pass, connect consecutive published stops. This is
        // a schematic route line, not a claim about the path between stops.
        for (let index = 1; index < route.stopIds.length; index++) {
          const from = core.transit.getStop(route.stopIds[index - 1]!);
          const to = core.transit.getStop(route.stopIds[index]!);
          if (from && to)
            this.analyticSegment(
              size,
              from,
              to,
              color,
              width,
              line.enabled ? 0.95 : 0.4,
              0,
              dash,
            );
        }
      }
    }
    for (const stop of snapshot.stops) {
      const p = this.camera.worldToLogical(stop.x, stop.y, size);
      const ratio = overlayRatio(stop.value, stopMax);
      const radius = mode === "wait" ? 3.5 + 6 * ratio : 4;
      const metro = core.transit.getStop(stop.stopId)?.type === "metro_station";
      const marker = metro
        ? this.analyticsLayer.rect(
            p.x - radius,
            p.y - radius,
            radius * 2,
            radius * 2,
          )
        : this.analyticsLayer.circle(p.x, p.y, radius);
      marker
        .fill({
          color:
            mode === "wait"
              ? `hsl(${Math.round(120 * (1 - ratio))},85%,58%)`
              : metro
                ? "#c8a6ff"
                : "#dcebf2",
        })
        .stroke({ color: "#12191d", width: 1.5 });
    }
  }

  private drawAnalyticEconomy(
    core: SimulationCore,
    size: RendererWorldSize,
    mode: Exclude<EconomyOverlayMode, "none">,
  ): void {
    const snapshot = mapEconomyOverlay(core, mode);
    for (const item of snapshot.cells) {
      this.fillPolygon(
        this.analyticsLayer,
        this.logicalDiamond(item.x, item.y, size),
        "#eeb149",
        0.18 + overlayRatio(item.value) * 0.5,
      );
    }
    const graph = core.transportationGraph;
    const routeMax = snapshot.routes.reduce(
      (max, route) => Math.max(max, route.value),
      1,
    );
    for (const route of snapshot.routes) {
      const ratio = overlayRatio(route.value, routeMax);
      for (const id of route.edgeIds) {
        const edge = graph.getEdge(id);
        if (!edge) continue;
        const from = graph.getNode(edge.from);
        const to = graph.getNode(edge.to);
        if (from && to)
          this.analyticSegment(
            size,
            from,
            to,
            mode === "logistics-delay"
              ? `hsl(${Math.round(120 * (1 - ratio))},85%,57%)`
              : "#d9a64a",
            mode === "freight-volume" ? 2 + ratio * 5 : 3,
            0.86,
            0,
            mode === "freight-routes" ? [7, 4] : undefined,
          );
      }
    }
    const gatewayMax = snapshot.gateways.reduce(
      (max, gateway) => Math.max(max, gateway.value),
      1,
    );
    for (const gateway of snapshot.gateways) {
      const p = this.camera.worldToLogical(gateway.x, gateway.y, size);
      const r =
        mode === "trade-flow"
          ? 4 + overlayRatio(gateway.value, gatewayMax) * 8
          : 7;
      this.fillPolygon(
        this.analyticsLayer,
        [
          { x: p.x, y: p.y - r },
          { x: p.x + r, y: p.y },
          { x: p.x, y: p.y + r },
          { x: p.x - r, y: p.y },
        ],
        "#f1c36e",
        0.96,
        "#151b1f",
        0.85,
        1.5,
      );
    }
  }

  private analyticSegment(
    size: RendererWorldSize,
    from: CellCoord,
    to: CellCoord,
    color: string,
    width: number,
    alpha: number,
    side = 0,
    dash?: readonly [number, number],
  ): void {
    const a = this.camera.worldToLogical(from.x, from.y, size);
    const b = this.camera.worldToLogical(to.x, to.y, size);
    const dx = b.x - a.x,
      dy = b.y - a.y;
    const length = Math.hypot(dx, dy);
    if (length === 0) return;
    const x = a.x - (dy / length) * side,
      y = a.y + (dx / length) * side;
    const g = this.analyticsLayer;
    if (dash) {
      for (let start = 0; start < length; start += dash[0] + dash[1]) {
        const low = start / length;
        const high = Math.min(length, start + dash[0]) / length;
        g.moveTo(x + dx * low, y + dy * low).lineTo(
          x + dx * high,
          y + dy * high,
        );
      }
    } else {
      g.moveTo(x, y).lineTo(x + dx, y + dy);
    }
    g.stroke({ color, width, alpha });
  }

  private syncStopAccess(
    core: SimulationCore,
    size: RendererWorldSize,
    active: boolean,
  ): boolean {
    const previous = this.stopAccessKey;
    if (!active) {
      if (!previous) return false;
      this.stopAccessKey = null;
      this.stopAccessLayer.clear();
      return true;
    }
    const roadRevision = core.transportationGraph.revision;
    const transitRevision = core.transit.revision;
    const turn = this.camera.quarterTurns;
    if (
      previous?.core === core &&
      previous.roadRevision === roadRevision &&
      previous.transitRevision === transitRevision &&
      previous.turn === turn
    )
      return false;

    this.stopAccessKey = { core, roadRevision, transitRevision, turn };
    const layer = this.stopAccessLayer;
    layer.clear();
    for (const stop of mapTransitOverlay(core, "access").stops) {
      const point = this.camera.worldToLogical(stop.x, stop.y, size);
      const color = stopAccessColor(stop.value);
      for (const road of stop.accessNodes ?? []) {
        const end = this.camera.worldToLogical(road.x, road.y, size);
        const dx = end.x - point.x;
        const dy = end.y - point.y;
        const length = Math.hypot(dx, dy);
        if (length === 0) continue;
        for (let start = 0; start < length; start += 8) {
          const from = start / length;
          const to = Math.min(length, start + 5) / length;
          layer
            .moveTo(point.x + dx * from, point.y + dy * from)
            .lineTo(point.x + dx * to, point.y + dy * to);
        }
        layer.stroke({ color, width: 3 });
      }
      const radius = 5;
      if (stop.value === 0) {
        layer
          .moveTo(point.x - radius, point.y - radius)
          .lineTo(point.x + radius, point.y + radius)
          .moveTo(point.x - radius, point.y + radius)
          .lineTo(point.x + radius, point.y - radius);
      } else {
        layer.circle(point.x, point.y, radius);
      }
      layer.stroke({ color, width: 3 });
    }
    return true;
  }

  private drawSelection(
    size: RendererWorldSize,
    selected: CellSelection,
    previewPath: readonly CellCoord[],
  ): void {
    this.selectionLayer.clear();
    for (const cell of previewPath) {
      this.fillDiamond(
        this.selectionLayer,
        this.camera.tilePolygon(cell.x, cell.y, size),
        "#f5c45f",
        0.3,
        "#ffe29a",
        0.7,
        Math.max(1, 1.5 * this.camera.zoom),
      );
    }
    if (!selected) return;
    this.fillDiamond(
      this.selectionLayer,
      this.camera.tilePolygon(selected.x, selected.y, size),
      "#ffffff",
      0.08,
      "#ffffff",
      0.95,
      Math.max(1.5, 2 * this.camera.zoom),
    );
  }

  private fillDiamond(
    graphics: Graphics,
    points: readonly GpuPoint[],
    color: string,
    alpha: number,
    strokeColor?: string,
    strokeAlpha = 0,
    strokeWidth = 1,
  ): void {
    this.fillPolygon(
      graphics,
      points,
      color,
      alpha,
      strokeColor,
      strokeAlpha,
      strokeWidth,
    );
  }

  private fillPolygon(
    graphics: Graphics,
    points: readonly GpuPoint[],
    color: string,
    alpha: number,
    strokeColor?: string,
    strokeAlpha = 0,
    strokeWidth = 1,
  ): void {
    if (points.length < 3) return;
    graphics
      .poly(points.flatMap((point) => [point.x, point.y]))
      .fill({ color, alpha });
    if (strokeColor && strokeAlpha > 0) {
      graphics.stroke({
        color: strokeColor,
        alpha: strokeAlpha,
        width: strokeWidth,
      });
    }
  }

  private strokePolygon(
    graphics: Graphics,
    points: readonly GpuPoint[],
    color: string,
    width: number,
    alpha: number,
  ): void {
    if (points.length < 2) return;
    const closed = [...points, points[0]!];
    graphics
      .poly(closed.flatMap((point) => [point.x, point.y]))
      .stroke({ color, width, alpha });
  }

  private worldSize(core: SimulationCore): RendererWorldSize {
    const last = this.lastWorldSize;
    if (
      last?.width === core.terrain.width &&
      last.height === core.terrain.height
    )
      return last;
    this.lastWorldSize = {
      width: core.terrain.width,
      height: core.terrain.height,
    };
    return this.lastWorldSize;
  }
}
