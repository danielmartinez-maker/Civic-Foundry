import type { SimulationCore } from "../../simulation/core/SimulationCore.ts";
import {
  definitionForBuilding,
  type Building,
} from "../../simulation/buildings/BuildingSystem.ts";
import type { AssetRegistry } from "../assets/AssetRegistry.ts";
import { constructionStageFor } from "../assets/ConstructionVisuals.ts";
import { SpritePainter } from "../assets/SpritePainter.ts";
import type { AssetOrientation } from "../assets/AssetTypes.ts";
import {
  selectBuildingVariantEntry,
  selectCoordinateVariantEntry,
  selectStableVariantEntry,
  visualHash32,
} from "../assets/VariantSelector.ts";
import type { IsometricCamera } from "../isometric/IsometricCamera.ts";
import {
  isProjectedSpriteVisible,
  type Viewport,
} from "../isometric/IsometricCulling.ts";
import {
  rotateWorldPoint,
  type QuarterTurn,
} from "../isometric/IsometricProjection.ts";
import type { AssetQuerySource } from "./GroundRenderPass.ts";
import {
  makeDepthKey,
  sortSpriteCommands,
  type SpriteCommand,
  type SpriteFallback,
} from "./RenderOrder.ts";

const INTENSITY_HEIGHT = Object.freeze({ low: 18, medium: 27, high: 38 });
const NO_FALLBACK: SpriteFallback = Object.freeze({ kind: "none" });

const VERGE_NEIGHBORS = [
  [0, 1],
  [0, -1],
  [1, 0],
  [-1, 0],
] as const;

function isRecreationSite(
  core: SimulationCore,
  x: number,
  y: number,
  bucket: number,
): boolean {
  if (bucket !== 4 && bucket !== 5) return false;
  const cell = core.terrain.get(x, y);
  return (
    cell.biome === "grass" &&
    cell.buildable &&
    !core.roads.get(x, y) &&
    VERGE_NEIGHBORS.some(([dx, dy]) => {
      const type = core.roads.get(x + dx, y + dy)?.type;
      return type === "local" || type === "collector";
    })
  );
}

// South, west, north and east, as orientations of buildings count them. A home at a corner
// looks to the front of the unturned map if it can.
const FRONTS = [
  [0, 1, 0],
  [1, 0, 3],
  [0, -1, 2],
  [-1, 0, 1],
] as const;

/** The side of a building that players see, so that its front stays at the street. */
function visibleSide(
  core: SimulationCore,
  x: number,
  y: number,
  turn: QuarterTurn,
): AssetOrientation {
  const front = FRONTS.find(([dx, dy]) => core.roads.get(x + dx, y + dy));
  return (((front?.[2] ?? 0) + turn) % 4) as AssetOrientation;
}

/** Derived only when road geometry or zoning changes, not every frame. */
export function recreationZoningSignature(core: SimulationCore): string {
  return core.zoning
    .list()
    .filter(({ x, y }) =>
      isRecreationSite(core, x, y, visualHash32(`verge|${x},${y}`) % 15),
    )
    .map(({ x, y }) => `${x},${y}`)
    .sort()
    .join("|");
}

type RememberedBuilding = Readonly<{ look: string; command: SpriteCommand }>;

/**
 * Remembers what `objectCommands` made, so that a change to one building does
 * not make all others again. An unchanged object keeps the same command object.
 * One memory belongs to one city and one catalog.
 */
export class ObjectCommandMemory {
  private place = "";
  private terrain: SimulationCore["terrain"] | null = null;
  readonly buildings = new Map<string, RememberedBuilding>();
  readonly planting = new Map<string, SpriteCommand>();

  /** Forgets everything if roads, zones, land or the turn of the map changed. */
  prepare(core: SimulationCore, turn: QuarterTurn): this {
    const place = [
      turn,
      core.roads.geometryRevision,
      core.zoning.cellRevision,
      core.world.terrainEditRevision,
    ].join("|");
    if (place !== this.place || core.terrain !== this.terrain) {
      this.place = place;
      this.terrain = core.terrain;
      this.buildings.clear();
      this.planting.clear();
    }
    return this;
  }
}

/**
 * Buildings, construction sites, civic/utility facilities and forest trees in
 * deterministic depth order. Variants come from stable identity (building id,
 * facility id, cell coordinate); camera rotation only selects the orientation.
 */
export function objectCommands(
  core: SimulationCore,
  assets: AssetQuerySource,
  turn: QuarterTurn,
  memory = new ObjectCommandMemory(),
): SpriteCommand[] {
  memory.prepare(core, turn);
  const size = { width: core.terrain.width, height: core.terrain.height };
  const commands: SpriteCommand[] = [];
  const buildingEntries = assets.query({ category: "building" });
  const buildings = core.buildings.list();
  const services = core.services.listFacilities();
  const utilities = core.utilities.listFacilities();
  const depots = core.transitFleet.listDepots();
  const roads = core.roads.list();

  const remember = (building: Building, look: string, it: SpriteCommand) => {
    memory.buildings.set(building.id, { look, command: it });
    commands.push(it);
  };
  for (const building of buildings) {
    const stage =
      building.status === "construction"
        ? constructionStageFor(building, core.clock.tick)
        : null;
    const look = `${building.x},${building.y}|${building.zone}|${building.definitionId}|${stage}`;
    const known = memory.buildings.get(building.id);
    if (known?.look === look) {
      commands.push(known.command);
      continue;
    }
    const rotated = rotateWorldPoint(building.x, building.y, size, turn);
    const intensity = definitionForBuilding(building).intensity;
    if (stage !== null) {
      const candidates = assets.query({
        category: "construction",
        intensity,
        constructionStage: stage,
      });
      const entry = selectStableVariantEntry(
        `${building.id}|construction`,
        candidates,
        turn,
      );
      remember(building, look, {
        key: `building:${building.id}`,
        assetId: entry?.assetId ?? `construction_${intensity}_${stage}`,
        x: building.x,
        y: building.y,
        depth: makeDepthKey(
          "construction",
          rotated.x,
          rotated.y,
          0,
          building.id,
        ),
        fallback: {
          kind: "block",
          style: "construction",
          height: INTENSITY_HEIGHT[intensity] * 0.55,
        },
        label: "CN",
      });
    } else {
      const entry = selectBuildingVariantEntry(
        building,
        visibleSide(core, building.x, building.y, turn),
        buildingEntries,
      );
      remember(building, look, {
        key: `building:${building.id}`,
        assetId: entry?.assetId ?? `building:${building.definitionId}`,
        x: building.x,
        y: building.y,
        depth: makeDepthKey("objects", rotated.x, rotated.y, 0, building.id),
        fallback: {
          kind: "block",
          style: building.zone,
          height: INTENSITY_HEIGHT[intensity],
        },
        label: building.zone.slice(0, 1),
      });
    }
  }

  // Do not keep buildings that are long gone.
  if (memory.buildings.size > 2 * buildings.length + 64) {
    const standing = new Set(buildings.map(({ id }) => id));
    for (const id of memory.buildings.keys())
      if (!standing.has(id)) memory.buildings.delete(id);
  }

  for (const facility of services) {
    const rotated = rotateWorldPoint(facility.x, facility.y, size, turn);
    const entry = selectStableVariantEntry(
      facility.id,
      assets.query({ category: "civic", subcategory: facility.type }),
      visibleSide(core, facility.x, facility.y, turn),
    );
    commands.push({
      key: `civic:${facility.id}`,
      assetId: entry?.assetId ?? `civic_${facility.type}_01`,
      x: facility.x,
      y: facility.y,
      depth: makeDepthKey("objects", rotated.x, rotated.y, 0, facility.id),
      fallback: { kind: "block", style: "civic", height: 30 },
      label: facility.department.slice(0, 2),
    });
  }

  for (const facility of utilities) {
    const rotated = rotateWorldPoint(facility.x, facility.y, size, turn);
    const entry = selectStableVariantEntry(
      facility.id,
      assets.query({ category: "utility", subcategory: facility.type }),
      visibleSide(core, facility.x, facility.y, turn),
    );
    commands.push({
      key: `utility:${facility.id}`,
      assetId: entry?.assetId ?? `utility_${facility.type}_01`,
      x: facility.x,
      y: facility.y,
      depth: makeDepthKey("objects", rotated.x, rotated.y, 0, facility.id),
      fallback: { kind: "block", style: "utility", height: 25 },
      label: facility.type.slice(0, 2),
    });
  }

  for (const depot of depots) {
    const rotated = rotateWorldPoint(depot.x, depot.y, size, turn);
    const entry = selectStableVariantEntry(
      depot.id,
      assets.query({ category: "civic", subcategory: depot.type }),
      visibleSide(core, depot.x, depot.y, turn),
    );
    commands.push({
      key: `depot:${depot.id}`,
      assetId: entry?.assetId ?? `civic_${depot.type}_01`,
      x: depot.x,
      y: depot.y,
      depth: makeDepthKey("objects", rotated.x, rotated.y, 0, depot.id),
      fallback: { kind: "block", style: "civic", height: 28 },
      label: depot.type === "rail_yard" ? "RY" : "BD",
    });
  }

  // 3R road props: intersection control at junctions, crash scenes on blocked segments.
  const markers = core.transportation3R.transportMarkers();
  const crashCells = new Set(
    markers.crashes.map((crash) => `${crash.x},${crash.y}`),
  );
  for (const junction of markers.junctions) {
    if (crashCells.has(`${junction.x},${junction.y}`)) continue;
    const rotated = rotateWorldPoint(junction.x, junction.y, size, turn);
    const key = `junction:${junction.x},${junction.y}`;
    const entry = selectStableVariantEntry(
      key,
      assets.query({ category: "transport", subcategory: junction.control }),
      turn,
    );
    commands.push({
      key,
      assetId: entry?.assetId ?? `transport_${junction.control}_01_o0`,
      x: junction.x,
      y: junction.y,
      depth: makeDepthKey(
        "objects",
        rotated.x,
        rotated.y,
        0,
        `junction:${junction.x},${junction.y}`,
      ),
      fallback: NO_FALLBACK,
      label: junction.control === "signal" ? "SG" : "ST",
    });
  }
  for (const crash of markers.crashes) {
    const rotated = rotateWorldPoint(crash.x, crash.y, size, turn);
    const type = crash.severity === "minor" ? "crash_minor" : "crash_severe";
    const entry = selectStableVariantEntry(
      crash.id,
      assets.query({ category: "transport", subcategory: type }),
      turn,
    );
    commands.push({
      key: `crash:${crash.id}`,
      assetId: entry?.assetId ?? `transport_${type}_01_o0`,
      x: crash.x,
      y: crash.y,
      depth: makeDepthKey("objects", rotated.x, rotated.y, 0, crash.id),
      fallback: NO_FALLBACK,
      label: "!",
    });
  }

  const occupied = new Set<string>();
  for (const item of [
    ...buildings,
    ...services,
    ...utilities,
    ...depots,
    ...roads,
  ])
    occupied.add(`${item.x},${item.y}`);
  const roadVerge = new Set<number>();
  for (const road of roads) {
    for (const [dx, dy] of VERGE_NEIGHBORS) {
      const x = road.x + dx,
        y = road.y + dy;
      if (!core.terrain.inBounds(x, y)) continue;
      const index = y * size.width + x;
      roadVerge.add(index);
    }
  }
  const trees = assets.query({ category: "vegetation", subcategory: "large" });
  const vergeStyles = (["young", "mature", "shrub"] as const).map(
    (subcategory) => assets.query({ category: "vegetation", subcategory }),
  );
  const streetFurniture = assets.query({ category: "street-furniture" });
  const recreation = assets.query({ category: "recreation" });
  for (let y = 0; y < size.height; y += 1) {
    for (let x = 0; x < size.width; x += 1) {
      const cell = core.terrain.get(x, y);
      if (
        cell.biome !== "forest" &&
        (cell.biome !== "grass" ||
          !cell.buildable ||
          !roadVerge.has(y * size.width + x))
      )
        continue;
      const spot = `${x},${y}`;
      if (occupied.has(spot)) continue;
      const known = memory.planting.get(spot);
      if (known) {
        commands.push(known);
        continue;
      }
      const verge = cell.biome !== "forest";
      const placement = verge ? visualHash32(`verge|${x},${y}`) % 15 : 0;
      // Respect existing flora/furniture buckets. Recreation goes on
      // unzoned local verges and never consumes an authoritative parcel.
      const isRecreation =
        verge &&
        isRecreationSite(core, x, y, placement) &&
        core.zoning.get(x, y) === undefined;
      const furnished = verge && placement === 3;
      const candidates = isRecreation
        ? recreation
        : furnished
          ? streetFurniture
          : verge
            ? vergeStyles[placement]
            : trees;
      if (!candidates) continue;
      const family = isRecreation
        ? "recreation"
        : furnished
          ? "street-furniture"
          : verge
            ? "street-planting"
            : "forest-tree";
      const entry = selectCoordinateVariantEntry(family, x, y, candidates);
      const key = `${isRecreation ? "recreation" : furnished ? "furniture" : "tree"}:${x},${y}`;
      if (!entry) continue;
      const rotated = rotateWorldPoint(x, y, size, turn);
      const command: SpriteCommand = {
        key,
        assetId: entry.assetId,
        x,
        y,
        depth: makeDepthKey("objects", rotated.x, rotated.y, 0, key),
        fallback: NO_FALLBACK,
        label: isRecreation ? "REC" : furnished ? "F" : "T",
      };
      memory.planting.set(spot, command);
      commands.push(command);
    }
  }

  return sortSpriteCommands(commands);
}

// A command that lies below an unchanged object stays the same one.
const lots = new WeakMap<SpriteCommand, SpriteCommand>();
const shadows = new WeakMap<SpriteCommand, SpriteCommand>();

function commandsBelow(
  objects: readonly SpriteCommand[],
  assets: Pick<AssetRegistry, "entry">,
  below: "lotAssetId" | "shadowAssetId",
  known: WeakMap<SpriteCommand, SpriteCommand>,
): SpriteCommand[] {
  return objects.flatMap((command) => {
    const assetId = assets.entry(command.assetId)?.[below];
    if (assetId === undefined) return [];
    let made = known.get(command);
    if (made?.assetId !== assetId) {
      made = { ...command, assetId, fallback: NO_FALLBACK };
      known.set(command, made);
    }
    return [made];
  });
}

/** The gardens and yards of all objects that have one. They lie below all shadows. */
export function lotCommands(
  objects: readonly SpriteCommand[],
  assets: Pick<AssetRegistry, "entry">,
): SpriteCommand[] {
  return commandsBelow(objects, assets, "lotAssetId", lots);
}

/** The rendered shadows of all objects that have one. They lie below all objects. */
export function shadowCommands(
  objects: readonly SpriteCommand[],
  assets: Pick<AssetRegistry, "entry">,
): SpriteCommand[] {
  return commandsBelow(objects, assets, "shadowAssetId", shadows);
}

/**
 * Cheap content signature for retained road/zoning/object layers: changes on
 * placement, demolition, status, construction stage or camera rotation, never
 * on pan/zoom or simulation state that does not affect these sprites.
 */
export function staticSceneSignature(
  core: SimulationCore,
  turn: QuarterTurn,
): string {
  const parts: string[] = [
    `t${turn}`,
    `${core.terrain.width}x${core.terrain.height}`,
  ];
  for (const road of core.roads.list())
    parts.push(`r${road.x},${road.y},${road.type}`);
  for (const zone of core.zoning.list())
    parts.push(`z${zone.x},${zone.y},${zone.zone}`);
  for (const building of core.buildings.list()) {
    const stage =
      building.status === "construction"
        ? constructionStageFor(building, core.clock.tick)
        : "done";
    parts.push(
      `b${building.id},${building.x},${building.y},${building.zone},${building.definitionId},${stage}`,
    );
  }
  for (const facility of core.services.listFacilities())
    parts.push(`s${facility.id},${facility.type},${facility.x},${facility.y}`);
  for (const facility of core.utilities.listFacilities())
    parts.push(`u${facility.id},${facility.type},${facility.x},${facility.y}`);
  for (const depot of core.transitFleet.listDepots())
    parts.push(`d${depot.id},${depot.type},${depot.x},${depot.y}`);
  const markers = core.transportation3R.transportMarkers();
  for (const junction of markers.junctions)
    parts.push(`j${junction.x},${junction.y},${junction.control}`);
  for (const crash of markers.crashes) parts.push(`k${crash.id}`);
  return parts.join("|");
}

export class ObjectRenderPass {
  private readonly painter = new SpritePainter();
  private readonly assets: AssetRegistry;

  constructor(assets: AssetRegistry) {
    this.assets = assets;
  }

  draw(
    ctx: CanvasRenderingContext2D,
    core: SimulationCore,
    camera: IsometricCamera,
    viewport: Viewport,
  ): void {
    const worldSize = {
      width: core.terrain.width,
      height: core.terrain.height,
    };
    const sourceScale = 0.5 * camera.zoom;
    const objects = objectCommands(core, this.assets, camera.quarterTurns);
    const below = [
      ...lotCommands(objects, this.assets),
      ...shadowCommands(objects, this.assets),
    ];
    for (const command of [...below, ...objects]) {
      const center = camera.tileCenter(command.x, command.y, worldSize);
      const resolution = this.assets.resolveAssetId(command.assetId);
      if (
        resolution.kind === "fallback" &&
        this.assets.entry(command.assetId)?.category.match(/^(lot|shadow)$/)
      )
        continue;
      if (
        resolution.kind === "sprite" &&
        !isProjectedSpriteVisible(
          center,
          resolution.entry,
          sourceScale,
          viewport,
        )
      )
        continue;
      this.painter.draw(ctx, resolution, center, sourceScale, {
        footprintWidth: 1,
        footprintHeight: 1,
        label: command.label,
      });
    }
  }
}
