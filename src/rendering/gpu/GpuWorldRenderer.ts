import { Application, Container, Graphics, ImageSource, Rectangle, Sprite, Texture } from 'pixi.js';
import type { SimulationCore } from '../../simulation/core/SimulationCore.ts';
import { LEGACY_CELL_SIZE_METERS, type WorldPoint } from '../../world/cadastre/Geometry.ts';
import type { EconomyOverlayMode } from '../EconomyOverlayLayer.ts';
import type { ServiceOverlayMode } from '../ServiceOverlayLayer.ts';
import type { TrafficOverlayMode } from '../TrafficOverlayLayer.ts';
import type { TransitOverlayMode } from '../TransitOverlayLayer.ts';
import type { UrbanFabricOverlayMode } from '../CadastralOverlayLayer.ts';
import { PASS_A_ASSET_MANIFEST } from '../assets/PassAAssetManifest.ts';
import { IsometricCamera } from '../isometric/IsometricCamera.ts';
import type { TerrainGrid } from '../../world/terrain/TerrainGrid.ts';
import { AssetRegistry } from '../assets/AssetRegistry.ts';
import { planManifestFrames, type SpriteAnchor } from '../assets/AssetManifestValidation.ts';
import type { AssetManifest, AssetManifestEntry } from '../assets/AssetTypes.ts';
import type { Point } from '../isometric/IsometricProjection.ts';
import { roadCommands, terrainCommands } from '../passes/GroundRenderPass.ts';
import { objectCommands, staticSceneSignature } from '../passes/ObjectRenderPass.ts';
import type { BlockStyle, SpriteCommand } from '../passes/RenderOrder.ts';
import { vehicleCommands } from '../VehicleRenderer.ts';

export type GpuPoint = Readonly<{ x: number; y: number }>;
export type CellSelection = Readonly<{ x: number; y: number }> | null;
type RendererWorldSize = Readonly<{ width: number; height: number }>;
type CellCoord = Readonly<{ x: number; y: number }>;

type BlockPalette = Readonly<{ top: string; left: string; right: string; outline: string }>;

const TERRAIN_COLORS: Readonly<Record<string, string>> = Object.freeze({
  water: '#5f94bd',
  rock: '#aa9d78',
  forest: '#68865f',
  grass: '#8ea86f',
});

const ZONE_COLORS: Readonly<Record<string, string>> = Object.freeze({
  residential: '#53b566',
  commercial: '#4987d7',
  industrial: '#cc9946',
});

const ROAD_COLORS: Readonly<Record<string, string>> = Object.freeze({
  local: '#66584f',
  collector: '#756054',
  arterial: '#8b6754',
  highway: '#795241',
});

const BLOCK_PALETTES: Readonly<Record<BlockStyle, BlockPalette>> = Object.freeze({
  residential: Object.freeze({ top: '#d8dcc9', left: '#a8ad9b', right: '#bdc2ae', outline: '#283033' }),
  commercial: Object.freeze({ top: '#c9d7e1', left: '#8fa8b8', right: '#a9bdc9', outline: '#283033' }),
  industrial: Object.freeze({ top: '#d7c6ac', left: '#a99172', right: '#bea785', outline: '#283033' }),
  construction: Object.freeze({ top: '#d3b67c', left: '#9e8152', right: '#b89a62', outline: '#283033' }),
  civic: Object.freeze({ top: '#d9edf0', left: '#79a8af', right: '#96bdc2', outline: '#244248' }),
  utility: Object.freeze({ top: '#e6d6a7', left: '#9e8950', right: '#bba66b', outline: '#403a27' }),
});

const OVERLAY_COLORS = Object.freeze({
  traffic: '#ef6f6c',
  service: '#5bc0be',
  transit: '#8f7ee7',
  economy: '#f3bd59',
  urbanFabric: '#df78c8',
});

type GpuSpriteTexture = Readonly<{ entry: AssetManifestEntry; texture: Texture; anchor: SpriteAnchor }>;

/**
 * Loads each Pass A atlas exactly once and caches one sub-rectangle Texture per
 * manifest entry. Missing/failed atlases are recorded as diagnostics; callers
 * fall back to primitive drawing for any asset id without a texture.
 */
class GpuAtlasTextures {
  private readonly manifest: AssetManifest;
  private readonly entries = new Map<string, AssetManifestEntry>();
  private readonly textures = new Map<string, GpuSpriteTexture>();
  private readonly diagnosticSet = new Set<string>();
  private readonly validateSource: (source: ImageSource) => void;
  private loading: Promise<void> | null = null;
  private generationValue = 0;

  /**
   * @param validateSource uploads the atlas once to the GPU; throws when the
   *   image cannot become a texture (e.g. cross-origin), so that atlas degrades
   *   to primitive fallback instead of failing inside the render loop.
   */
  constructor(manifest: AssetManifest, validateSource: (source: ImageSource) => void) {
    this.manifest = manifest;
    this.validateSource = validateSource;
    for (const entry of manifest.entries) if (!this.entries.has(entry.assetId)) this.entries.set(entry.assetId, entry);
  }

  /** Increments whenever the set of available textures changes; retained layers rebuild on change. */
  get generation(): number { return this.generationValue; }

  load(): Promise<void> {
    this.loading ??= this.loadAll();
    return this.loading;
  }

  texture(assetId: string): GpuSpriteTexture | null {
    return this.textures.get(assetId) ?? null;
  }

  hasEntry(assetId: string): boolean { return this.entries.has(assetId); }

  diagnostics(): readonly string[] { return Object.freeze([...this.diagnosticSet].sort()); }

  noteMissingEntry(assetId: string): void {
    this.diagnosticSet.add(`${assetId}: manifest entry missing`);
  }

  private async loadAll(): Promise<void> {
    const plan = planManifestFrames(this.manifest);
    for (const error of plan.errors) this.diagnosticSet.add(error);
    if (typeof Image === 'undefined') {
      this.diagnosticSet.add('Image constructor unavailable; raster atlases cannot load in this environment');
      return;
    }
    const sources = new Map<string, ImageSource>();
    await Promise.all(this.manifest.atlases.map(async (atlas) => {
      try {
        const image = await loadImage(atlas.url);
        if (image.naturalWidth < atlas.width || image.naturalHeight < atlas.height) {
          this.diagnosticSet.add(`atlas ${atlas.atlasId} is ${image.naturalWidth}x${image.naturalHeight}, manifest expects ${atlas.width}x${atlas.height}`);
        }
        const source = new ImageSource({ resource: image, autoGenerateMipmaps: true, scaleMode: 'linear' });
        try {
          this.validateSource(source);
        } catch (error) {
          source.destroy();
          this.diagnosticSet.add(`atlas not usable as a GPU texture: ${atlas.atlasId} (${atlas.url})${error instanceof Error && error.message ? `: ${error.message}` : ''}`);
          return;
        }
        sources.set(atlas.atlasId, source);
      } catch (error) {
        this.diagnosticSet.add(`atlas failed to load: ${atlas.atlasId} (${atlas.url})${error instanceof Error && error.message ? `: ${error.message}` : ''}`);
      }
    }));

    for (const [assetId, planned] of plan.frames) {
      const source = sources.get(planned.atlasId);
      const entry = this.entries.get(assetId);
      if (!source || !entry) continue;
      if (planned.frame.x + planned.frame.width > source.width || planned.frame.y + planned.frame.height > source.height) {
        this.diagnosticSet.add(`${assetId}: frame outside loaded atlas ${planned.atlasId}`);
        continue;
      }
      const { x, y, width, height } = planned.frame;
      this.textures.set(assetId, Object.freeze({
        entry,
        texture: new Texture({ source, frame: new Rectangle(x, y, width, height) }),
        anchor: planned.anchor,
      }));
    }
    this.generationValue += 1;
  }
}

function needsCorsRequest(url: string): boolean {
  if (typeof document === 'undefined' || typeof location === 'undefined') return false;
  try {
    const resolved = new URL(url, document.baseURI);
    return (resolved.protocol === 'http:' || resolved.protocol === 'https:') && resolved.origin !== location.origin;
  } catch {
    return false;
  }
}

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.decoding = 'async';
    // WebGL only accepts cross-origin images fetched with CORS. Same-origin and
    // file:// atlases (Electron loadFile) load without a CORS request.
    if (needsCorsRequest(url)) image.crossOrigin = 'anonymous';
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error('image request failed'));
    image.src = url;
  });
}

/** Source art is authored at 2x: a 128x64 cell displays as a 64x32 logical tile. */
const SOURCE_ART_SCALE = 0.5;

/**
 * Keyed, retained sprite layer. Sprites are reused across syncs by command key;
 * children are re-inserted in command order so draw order always equals the
 * deterministic depth order of the command list. Commands whose texture is not
 * available are returned (or materialised inline via `inlineFallback`) so the
 * caller can draw the primitive fallback in their place.
 */
class GpuSpriteLayer {
  readonly container: Container;
  private readonly atlases: GpuAtlasTextures;
  private readonly sprites = new Map<string, Sprite>();
  private readonly inlineFallbacks: Container[] = [];

  constructor(container: Container, atlases: GpuAtlasTextures) {
    this.container = container;
    this.atlases = atlases;
  }

  get spriteCount(): number { return this.sprites.size; }

  sync(
    commands: readonly SpriteCommand[],
    place: (command: SpriteCommand) => Point,
    inlineFallback?: (command: SpriteCommand, at: Point) => Container | null,
  ): SpriteCommand[] {
    this.container.removeChildren();
    for (const fallback of this.inlineFallbacks.splice(0)) fallback.destroy();
    const misses: SpriteCommand[] = [];
    const seen = new Set<string>();

    for (const command of commands) {
      const at = place(command);
      const resolved = this.atlases.texture(command.assetId);
      if (!resolved) {
        if (!this.atlases.hasEntry(command.assetId)) this.atlases.noteMissingEntry(command.assetId);
        misses.push(command);
        const inline = inlineFallback?.(command, at) ?? null;
        if (inline) {
          this.inlineFallbacks.push(inline);
          this.container.addChild(inline);
        }
        continue;
      }
      seen.add(command.key);
      let sprite = this.sprites.get(command.key);
      if (!sprite) {
        sprite = new Sprite(resolved.texture);
        sprite.scale.set(SOURCE_ART_SCALE);
        this.sprites.set(command.key, sprite);
      } else if (sprite.texture !== resolved.texture) {
        sprite.texture = resolved.texture;
      }
      sprite.anchor.set(resolved.anchor.x, resolved.anchor.y);
      sprite.position.set(at.x, at.y);
      this.container.addChild(sprite);
    }

    for (const [key, sprite] of this.sprites) {
      if (seen.has(key)) continue;
      sprite.destroy();
      this.sprites.delete(key);
    }
    return misses;
  }
}

// Presentation-only facade. Authoritative state remains inside SimulationCore.
//
// Scene graph (draw order follows RenderOrder):
//   scene
//   ├─ world  (logical map space; pan/zoom is this container's transform)
//   │   ├─ terrain sprites → terrain primitives (fallback + unbuildable tint)
//   │   ├─ zoning tint
//   │   ├─ road sprites → road primitive fallback
//   │   ├─ objects/construction (sprites and inline fallback blocks, depth-sorted)
//   │   └─ vehicle sprites → vehicle primitives (fallback + queue markers)
//   ├─ overlays   (canvas space, redrawn per frame)
//   └─ selection  (canvas space, redrawn per frame)
// Terrain/roads/zoning/objects are retained and rebuilt only when their content
// signature, the camera rotation or the loaded texture set changes.
export class GpuWorldRenderer {
  readonly canvas: HTMLCanvasElement;
  private readonly camera = new IsometricCamera();
  private readonly application = new Application();
  private readonly assetCatalog = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  private readonly atlases = new GpuAtlasTextures(PASS_A_ASSET_MANIFEST, (source) => this.application.renderer.texture.initSource(source));
  private readonly scene = new Container();
  private readonly world = new Container();
  private readonly terrainSprites = new GpuSpriteLayer(new Container(), this.atlases);
  private readonly terrainLayer = new Graphics();
  private readonly zoningLayer = new Graphics();
  private readonly roadSprites = new GpuSpriteLayer(new Container(), this.atlases);
  private readonly roadLayer = new Graphics();
  private readonly objectSprites = new GpuSpriteLayer(new Container(), this.atlases);
  private readonly vehicleSprites = new GpuSpriteLayer(new Container(), this.atlases);
  private readonly vehicleLayer = new Graphics();
  private readonly overlayLayer = new Graphics();
  private readonly selectionLayer = new Graphics();
  private initialized = false;
  private initializing: Promise<void> | null = null;
  private terrainKey: Readonly<{ terrain: TerrainGrid; turn: number; generation: number }> | null = null;
  private staticKey: string | null = null;
  private terrainRebuilds = 0;
  private staticRebuilds = 0;
  private lastWorldSize: RendererWorldSize | null = null;
  private urbanFabricOverlayMode: UrbanFabricOverlayMode = 'none';
  private urbanFabricSelectedParcelId: string | null = null;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.initializing = this.initialize();
    void this.initializing.then(() => this.atlases.load());
  }

  get cellSize(): number { return this.camera.tileWidth; }
  get tileWidth(): number { return this.camera.tileWidth; }
  get tileHeight(): number { return this.camera.tileHeight; }
  get zoom(): number { return this.camera.zoom; }
  get quarterTurns(): number { return this.camera.quarterTurns; }
  get currentUrbanFabricOverlayMode(): UrbanFabricOverlayMode { return this.urbanFabricOverlayMode; }
  get currentUrbanFabricSelectedParcelId(): string | null { return this.urbanFabricSelectedParcelId; }

  setUrbanFabricOverlay(mode: UrbanFabricOverlayMode, selectedParcelId: string | null = null): void {
    this.urbanFabricOverlayMode = mode;
    this.urbanFabricSelectedParcelId = selectedParcelId;
  }

  pan(dx: number, dy: number): void { this.camera.pan(dx, dy); }
  zoomBy(factor: number, anchorX: number, anchorY: number): void { this.camera.zoomBy(factor, anchorX, anchorY); }

  rotate(direction: -1 | 1): void {
    const size = this.lastWorldSize;
    const rect = this.canvas.getBoundingClientRect();
    if (size && rect.width > 0 && rect.height > 0) {
      this.camera.rotateAroundCanvasPoint(direction, size, { x: rect.width / 2, y: rect.height / 2 });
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

  canvasToCell(clientX: number, clientY: number, core: SimulationCore): { x: number; y: number } | null {
    const rect = this.canvas.getBoundingClientRect();
    return this.camera.canvasToCell(clientX - rect.left, clientY - rect.top, this.worldSize(core));
  }

  tilePolygon(x: number, y: number, core: SimulationCore): readonly GpuPoint[] {
    return this.camera.tilePolygon(x, y, this.worldSize(core));
  }

  async preloadAssets(): Promise<void> {
    await this.ready();
    await this.atlases.load();
  }

  assetDiagnostics(): readonly string[] {
    return this.atlases.diagnostics();
  }

  /** Presentation-only introspection for smokes/perf checks. */
  debugSceneStats(): Readonly<Record<string, number>> {
    return Object.freeze({
      atlasGeneration: this.atlases.generation,
      terrainSprites: this.terrainSprites.spriteCount,
      roadSprites: this.roadSprites.spriteCount,
      objectSprites: this.objectSprites.spriteCount,
      vehicleSprites: this.vehicleSprites.spriteCount,
      terrainRebuilds: this.terrainRebuilds,
      staticRebuilds: this.staticRebuilds,
    });
  }

  resize(): void {
    if (!this.initialized) return;
    const rect = this.canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    this.application.renderer.resize(Math.round(rect.width), Math.round(rect.height));
  }

  draw(
    core: SimulationCore,
    overlayMode: TrafficOverlayMode,
    selected: CellSelection,
    previewPath: readonly CellCoord[] = [],
    serviceOverlayMode: ServiceOverlayMode = 'none',
    transitOverlayMode: TransitOverlayMode = 'none',
    economyOverlayMode: EconomyOverlayMode = 'none',
    urbanFabricOverlayMode?: UrbanFabricOverlayMode,
    selectedParcelId?: string | null,
  ): void {
    this.worldSize(core);
    if (!this.initialized) return;

    const pan = this.camera.panOffset;
    this.world.position.set(pan.x, pan.y);
    this.world.scale.set(this.camera.zoom);
    this.overlayLayer.clear();
    this.selectionLayer.clear();
    this.syncTerrain(core);
    this.syncStaticScene(core);
    this.drawVehicles(core);
    this.drawOverlayTint(
      core,
      overlayMode,
      serviceOverlayMode,
      transitOverlayMode,
      economyOverlayMode,
      urbanFabricOverlayMode ?? this.urbanFabricOverlayMode,
      selectedParcelId === undefined ? this.urbanFabricSelectedParcelId : selectedParcelId,
    );
    this.drawSelection(core, selected, previewPath);
  }

  private async initialize(): Promise<void> {
    await this.application.init({
      canvas: this.canvas,
      preference: 'webgl',
      powerPreference: 'high-performance',
      antialias: true,
      autoDensity: true,
      resolution: Math.max(1, window.devicePixelRatio || 1),
      background: '#0c1648',
      resizeTo: this.canvas.parentElement ?? window,
    });

    this.world.addChild(
      this.terrainSprites.container,
      this.terrainLayer,
      this.zoningLayer,
      this.roadSprites.container,
      this.roadLayer,
      this.objectSprites.container,
      this.vehicleSprites.container,
      this.vehicleLayer,
    );
    this.scene.addChild(this.world, this.overlayLayer, this.selectionLayer);
    this.application.stage.addChild(this.scene);
    this.initialized = true;
  }

  private async ready(): Promise<void> {
    if (this.initializing) await this.initializing;
    while (!this.initialized) await new Promise<void>((resolve) => window.setTimeout(resolve, 0));
  }

  private logicalPoint(command: SpriteCommand, size: RendererWorldSize): GpuPoint {
    return this.camera.worldToLogical(command.x, command.y, size);
  }

  private logicalDiamond(x: number, y: number, size: RendererWorldSize): readonly GpuPoint[] {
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

  private syncTerrain(core: SimulationCore): void {
    const turn = this.camera.quarterTurns;
    const generation = this.atlases.generation;
    const key = this.terrainKey;
    if (key && key.terrain === core.terrain && key.turn === turn && key.generation === generation) return;
    this.terrainKey = { terrain: core.terrain, turn, generation };
    this.terrainRebuilds += 1;

    const size = this.worldSize(core);
    const misses = this.terrainSprites.sync(terrainCommands(core, this.assetCatalog, turn), (command) => this.logicalPoint(command, size));
    this.terrainLayer.clear();
    for (const command of misses) {
      const biome = command.fallback.kind === 'terrain' ? command.fallback.biome : 'grass';
      this.fillDiamond(this.terrainLayer, this.logicalDiamond(command.x, command.y, size), TERRAIN_COLORS[biome] ?? '#8ea86f', 1, '#1d2929', 0.34);
    }
    for (let y = 0; y < core.terrain.height; y += 1) {
      for (let x = 0; x < core.terrain.width; x += 1) {
        const terrain = core.terrain.get(x, y);
        if (!terrain.buildable && !terrain.water) this.fillDiamond(this.terrainLayer, this.logicalDiamond(x, y, size), '#ffffff', 0.08);
      }
    }
  }

  private syncStaticScene(core: SimulationCore): void {
    const turn = this.camera.quarterTurns;
    const signature = `${this.atlases.generation}#${staticSceneSignature(core, turn)}`;
    if (signature === this.staticKey) return;
    this.staticKey = signature;
    this.staticRebuilds += 1;
    const size = this.worldSize(core);

    this.zoningLayer.clear();
    for (const zone of core.zoning.list()) {
      this.fillDiamond(this.zoningLayer, this.logicalDiamond(zone.x, zone.y, size), ZONE_COLORS[zone.zone] ?? '#ffffff', 0.28);
    }

    const roadMisses = this.roadSprites.sync(roadCommands(core, turn), (command) => this.logicalPoint(command, size));
    this.roadLayer.clear();
    for (const command of roadMisses) {
      const roadType = command.fallback.kind === 'road' ? command.fallback.roadType : 'local';
      const polygon = this.logicalDiamond(command.x, command.y, size);
      this.fillDiamond(this.roadLayer, polygon, ROAD_COLORS[roadType] ?? '#66584f', 1, '#c5b7a7', 0.12);
      const center = this.camera.worldToLogical(command.x, command.y, size);
      this.roadLayer
        .moveTo(center.x - 7.7, center.y)
        .lineTo(center.x + 7.7, center.y)
        .stroke({ color: '#d8d1c8', alpha: 0.2, width: 1 });
    }

    this.objectSprites.sync(
      objectCommands(core, this.assetCatalog, turn),
      (command) => this.logicalPoint(command, size),
      (command) => this.blockFallback(command, size),
    );
  }

  private blockFallback(command: SpriteCommand, size: RendererWorldSize): Graphics | null {
    if (command.fallback.kind !== 'block') return null;
    const palette = BLOCK_PALETTES[command.fallback.style];
    const base = this.logicalDiamond(command.x, command.y, size);
    const height = command.fallback.height;
    const top = base.map((point) => ({ x: point.x, y: point.y - height }));
    const eastSide = [base[1]!, base[2]!, top[2]!, top[1]!];
    const westSide = [base[2]!, base[3]!, top[3]!, top[2]!];
    const graphics = new Graphics();
    this.fillPolygon(graphics, westSide, palette.left, 1, palette.outline, 0.5, 1);
    this.fillPolygon(graphics, eastSide, palette.right, 1, palette.outline, 0.5, 1);
    this.fillPolygon(graphics, top, palette.top, 1, palette.outline, 0.72, 1);
    return graphics;
  }

  private drawVehicles(core: SimulationCore): void {
    const size = this.worldSize(core);
    const commands = vehicleCommands(core, this.assetCatalog, this.camera.quarterTurns);
    const misses = new Set(this.vehicleSprites.sync(commands, (command) => this.logicalPoint(command, size)));
    this.vehicleLayer.clear();
    for (const command of commands) {
      const point = this.camera.worldToLogical(command.x, command.y, size);
      if (misses.has(command) && command.fallback.kind === 'vehicle') {
        this.vehicleLayer
          .circle(point.x, point.y - 2, Math.max(1.5 / this.camera.zoom, command.fallback.radius))
          .fill({ color: command.fallback.color, alpha: 0.96 })
          .stroke({ color: '#1d2528', alpha: 0.75, width: 1 });
      } else if (command.queued && this.camera.zoom >= 0.8) {
        this.vehicleLayer.circle(point.x, point.y - 7, 2).fill({ color: '#ffd166' });
      }
    }
  }

  private drawOverlayTint(
    core: SimulationCore,
    traffic: TrafficOverlayMode,
    service: ServiceOverlayMode,
    transit: TransitOverlayMode,
    economy: EconomyOverlayMode,
    urbanFabric: UrbanFabricOverlayMode,
    selectedParcelId: string | null,
  ): void {
    const activeColor = traffic !== 'none'
      ? OVERLAY_COLORS.traffic
      : service !== 'none'
        ? OVERLAY_COLORS.service
        : transit !== 'none'
          ? OVERLAY_COLORS.transit
          : economy !== 'none'
            ? OVERLAY_COLORS.economy
            : urbanFabric !== 'none'
              ? OVERLAY_COLORS.urbanFabric
              : null;
    if (!activeColor) return;

    const size = this.worldSize(core);
    for (let y = 0; y < core.terrain.height; y += 1) {
      for (let x = 0; x < core.terrain.width; x += 1) {
        this.fillDiamond(this.overlayLayer, this.camera.tilePolygon(x, y, size), activeColor, 0.055);
      }
    }

    if (urbanFabric !== 'none' && selectedParcelId && core.cadastre.getParcel(selectedParcelId)) {
      const points = core.cadastre
        .parcelPolygon(selectedParcelId)
        .map((point) => this.worldMetersToCanvas(point, core));
      if (points.length >= 3) this.strokePolygon(this.overlayLayer, points, '#ffe7f7', 3, 0.95);
    }
  }

  private drawSelection(core: SimulationCore, selected: CellSelection, previewPath: readonly CellCoord[]): void {
    const size = this.worldSize(core);
    for (const cell of previewPath) {
      this.fillDiamond(
        this.selectionLayer,
        this.camera.tilePolygon(cell.x, cell.y, size),
        '#f5c45f',
        0.3,
        '#ffe29a',
        0.7,
        Math.max(1, 1.5 * this.camera.zoom),
      );
    }
    if (!selected) return;
    this.fillDiamond(
      this.selectionLayer,
      this.camera.tilePolygon(selected.x, selected.y, size),
      '#ffffff',
      0.08,
      '#ffffff',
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
    this.fillPolygon(graphics, points, color, alpha, strokeColor, strokeAlpha, strokeWidth);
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
    graphics.poly(points.flatMap((point) => [point.x, point.y])).fill({ color, alpha });
    if (strokeColor && strokeAlpha > 0) {
      graphics.stroke({ color: strokeColor, alpha: strokeAlpha, width: strokeWidth });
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
    graphics.poly(closed.flatMap((point) => [point.x, point.y])).stroke({ color, width, alpha });
  }

  private worldSize(core: SimulationCore): RendererWorldSize {
    const size = { width: core.terrain.width, height: core.terrain.height };
    this.lastWorldSize = size;
    return size;
  }
}
