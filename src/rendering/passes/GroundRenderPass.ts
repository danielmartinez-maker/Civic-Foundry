import type { SimulationCore } from '../../simulation/core/SimulationCore.ts';
import type { AssetRegistry } from '../assets/AssetRegistry.ts';
import type { AssetManifestEntry } from '../assets/AssetTypes.ts';
import {
  ROAD_EAST, ROAD_NORTH, ROAD_SOUTH, ROAD_WEST, roadConnectivityMask, rotateRoadMask,
} from '../assets/RoadAutotile.ts';
import { SpritePainter } from '../assets/SpritePainter.ts';
import { artVariantKey, PASS_A_STYLE_COUNT } from '../assets/PassAAssetManifest.ts';
import { selectCoordinateVariantEntry, visualHash32 } from '../assets/VariantSelector.ts';
import type { IsometricCamera } from '../isometric/IsometricCamera.ts';
import { isProjectedDiamondVisible, type Viewport } from '../isometric/IsometricCulling.ts';
import { fillCell, strokeCell } from '../isometric/IsometricOverlayPainter.ts';
import { rotateWorldPoint, type QuarterTurn } from '../isometric/IsometricProjection.ts';
import { makeDepthKey, sortSpriteCommands, type SpriteCommand } from './RenderOrder.ts';

const ZONE_COLORS = { residential: 'rgba(83,181,102,.28)', commercial: 'rgba(73,135,215,.28)', industrial: 'rgba(204,153,70,.30)' } as const;

export type AssetQuerySource = Pick<AssetRegistry, 'query'>;

/** Terrain tile commands: variant chosen from the cell coordinate, independent of camera rotation. */
export function terrainCommands(core: SimulationCore, assets: AssetQuerySource, turn: QuarterTurn): SpriteCommand[] {
  const size = { width: core.terrain.width, height: core.terrain.height };
  const commands: SpriteCommand[] = [];
  const candidatesByBiome = new Map<string, readonly AssetManifestEntry[]>();
  for (let y = 0; y < size.height; y += 1) {
    for (let x = 0; x < size.width; x += 1) {
      const { biome } = core.terrain.get(x, y);
      let candidates = candidatesByBiome.get(biome);
      if (!candidates) {
        candidates = assets.query({ category: 'terrain', subcategory: biome });
        candidatesByBiome.set(biome, candidates);
      }
      const entry = selectCoordinateVariantEntry(`terrain:${biome}`, x, y, candidates);
      const rotated = rotateWorldPoint(x, y, size, turn);
      commands.push({
        key: `terrain:${x},${y}`,
        assetId: entry?.assetId ?? `terrain_${biome}_missing`,
        x, y,
        depth: makeDepthKey('terrain', rotated.x, rotated.y, 0, `terrain:${x},${y}`),
        fallback: { kind: 'terrain', biome },
        label: biome,
      });
    }
  }
  return sortSpriteCommands(commands);
}

/** Road commands: autotile mask from 4-neighbour connectivity, rotated into the camera frame. */
export function roadCommands(core: SimulationCore, turn: QuarterTurn): SpriteCommand[] {
  const size = { width: core.terrain.width, height: core.terrain.height };
  const roads = core.roads.list();
  const roadByCell = new Map(roads.map((road) => [`${road.x},${road.y}`, road] as const));
  const lookup = (x: number, y: number) => roadByCell.get(`${x},${y}`)?.type;
  return sortSpriteCommands(roads.map((road): SpriteCommand => {
      // The trade graph treats edge road nodes as outside gateways. Draw the
      // outward socket without creating road cells or changing graph topology.
      const outside =
        (road.y === 0 ? ROAD_NORTH : 0) |
        (road.x === size.width - 1 ? ROAD_EAST : 0) |
        (road.y === size.height - 1 ? ROAD_SOUTH : 0) |
        (road.x === 0 ? ROAD_WEST : 0);
      const mask = rotateRoadMask(
        roadConnectivityMask(road.x, road.y, lookup) | outside,
        turn,
      );
    const rotated = rotateWorldPoint(road.x, road.y, size, turn);
    return {
      key: `road:${road.x},${road.y}`,
      assetId: artVariantKey(`road_${road.type}_mask_${String(mask).padStart(2, '0')}`,
        visualHash32(`road|${road.x},${road.y}`) % PASS_A_STYLE_COUNT),
      x: road.x, y: road.y,
      depth: makeDepthKey('roads', rotated.x, rotated.y, 0, `road:${road.x},${road.y}`),
      fallback: { kind: 'road', roadType: road.type },
      label: road.type.charAt(0),
    };
  }));
}

export class GroundRenderPass {
  private readonly painter = new SpritePainter();
  private readonly assets: AssetRegistry;

  constructor(assets: AssetRegistry) { this.assets = assets; }

  draw(ctx: CanvasRenderingContext2D, core: SimulationCore, camera: IsometricCamera, viewport: Viewport): void {
    const worldSize = { width: core.terrain.width, height: core.terrain.height };
    const sourceScale = 0.5 * camera.zoom;
    for (const command of terrainCommands(core, this.assets, camera.quarterTurns)) {
      const center = camera.tileCenter(command.x, command.y, worldSize);
      if (!isProjectedDiamondVisible(center, camera.tileWidth, camera.tileHeight, viewport)) continue;
      this.painter.draw(ctx, this.assets.resolveAssetId(command.assetId), center, sourceScale, { footprintWidth: 1, footprintHeight: 1, label: command.label });
      const terrain = core.terrain.get(command.x, command.y);
      if (!terrain.buildable && !terrain.water) fillCell(ctx, camera, command.x, command.y, worldSize, 'rgba(255,255,255,.08)');
    }

    for (const zone of core.zoning.list()) fillCell(ctx, camera, zone.x, zone.y, worldSize, ZONE_COLORS[zone.zone]);

    const roads = roadCommands(core, camera.quarterTurns);
    for (const command of roads) {
      const center = camera.tileCenter(command.x, command.y, worldSize);
      if (!isProjectedDiamondVisible(center, camera.tileWidth, camera.tileHeight, viewport)) continue;
      this.painter.draw(ctx, this.assets.resolveAssetId(command.assetId), center, sourceScale, { footprintWidth: 1, footprintHeight: 1, label: command.label });
    }

    if (camera.zoom >= 1.6) {
      for (const road of roads) strokeCell(ctx, camera, road.x, road.y, worldSize, 'rgba(255,255,255,.035)', 1);
    }
  }
}
