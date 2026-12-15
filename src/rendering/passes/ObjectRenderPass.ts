import type { SimulationCore } from '../../simulation/core/SimulationCore.ts';
import { definitionForBuilding } from '../../simulation/buildings/BuildingSystem.ts';
import { AssetRegistry } from '../assets/AssetRegistry.ts';
import { constructionStageFor } from '../assets/ConstructionVisuals.ts';
import { SpritePainter } from '../assets/SpritePainter.ts';
import { selectBuildingVariantEntry, selectCoordinateVariantEntry, selectStableVariantEntry } from '../assets/VariantSelector.ts';
import { IsometricCamera } from '../isometric/IsometricCamera.ts';
import { isProjectedSpriteVisible, type Viewport } from '../isometric/IsometricCulling.ts';
import { rotateWorldPoint, type QuarterTurn } from '../isometric/IsometricProjection.ts';
import type { AssetQuerySource } from './GroundRenderPass.ts';
import { makeDepthKey, sortSpriteCommands, type SpriteCommand, type SpriteFallback } from './RenderOrder.ts';

const INTENSITY_HEIGHT = Object.freeze({ low: 18, medium: 27, high: 38 });
const NO_FALLBACK: SpriteFallback = Object.freeze({ kind: 'none' });

/**
 * Buildings, construction sites, civic/utility facilities and forest trees in
 * deterministic depth order. Variants come from stable identity (building id,
 * facility id, cell coordinate); camera rotation only selects the orientation.
 */
export function objectCommands(core: SimulationCore, assets: AssetQuerySource, turn: QuarterTurn): SpriteCommand[] {
  const size = { width: core.terrain.width, height: core.terrain.height };
  const commands: SpriteCommand[] = [];
  const buildingEntries = assets.query({ category: 'building' });
  const buildings = core.buildings.list();
  const services = core.services.listFacilities();
  const utilities = core.utilities.listFacilities();
  const depots = core.transitFleet.listDepots();
  const roads = core.roads.list();

  for (const building of buildings) {
    const rotated = rotateWorldPoint(building.x, building.y, size, turn);
    const intensity = definitionForBuilding(building).intensity;
    if (building.status === 'construction') {
      const stage = constructionStageFor(building, core.clock.tick);
      const candidates = assets.query({ category: 'construction', intensity, constructionStage: stage });
      const entry = selectStableVariantEntry(`${building.id}|construction|${stage}`, candidates, turn);
      commands.push({
        key: `building:${building.id}`,
        assetId: entry?.assetId ?? `construction_${intensity}_${stage}`,
        x: building.x, y: building.y,
        depth: makeDepthKey('construction', rotated.x, rotated.y, 0, building.id),
        fallback: { kind: 'block', style: 'construction', height: INTENSITY_HEIGHT[intensity] * 0.55 },
        label: 'CN',
      });
    } else {
      const entry = selectBuildingVariantEntry(building, turn, buildingEntries);
      commands.push({
        key: `building:${building.id}`,
        assetId: entry?.assetId ?? `building:${building.definitionId}`,
        x: building.x, y: building.y,
        depth: makeDepthKey('objects', rotated.x, rotated.y, 0, building.id),
        fallback: { kind: 'block', style: building.zone, height: INTENSITY_HEIGHT[intensity] },
        label: building.zone.slice(0, 1),
      });
    }
  }

  for (const facility of services) {
    const rotated = rotateWorldPoint(facility.x, facility.y, size, turn);
    const entry = selectStableVariantEntry(facility.id, assets.query({ category: 'civic', subcategory: facility.type }), turn);
    commands.push({
      key: `civic:${facility.id}`,
      assetId: entry?.assetId ?? `civic_${facility.type}_01`,
      x: facility.x, y: facility.y,
      depth: makeDepthKey('objects', rotated.x, rotated.y, 0, facility.id),
      fallback: { kind: 'block', style: 'civic', height: 30 },
      label: facility.department.slice(0, 2),
    });
  }

  for (const facility of utilities) {
    const rotated = rotateWorldPoint(facility.x, facility.y, size, turn);
    const entry = selectStableVariantEntry(facility.id, assets.query({ category: 'utility', subcategory: facility.type }), turn);
    commands.push({
      key: `utility:${facility.id}`,
      assetId: entry?.assetId ?? `utility_${facility.type}_01`,
      x: facility.x, y: facility.y,
      depth: makeDepthKey('objects', rotated.x, rotated.y, 0, facility.id),
      fallback: { kind: 'block', style: 'utility', height: 25 },
      label: facility.type.slice(0, 2),
    });
  }

  for (const depot of depots) {
    const rotated = rotateWorldPoint(depot.x, depot.y, size, turn);
    const entry = selectStableVariantEntry(depot.id, assets.query({ category: 'civic', subcategory: depot.type }), turn);
    commands.push({
      key: `depot:${depot.id}`,
      assetId: entry?.assetId ?? `civic_${depot.type}_01`,
      x: depot.x, y: depot.y,
      depth: makeDepthKey('objects', rotated.x, rotated.y, 0, depot.id),
      fallback: { kind: 'block', style: 'civic', height: 28 },
      label: depot.type === 'rail_yard' ? 'RY' : 'BD',
    });
  }

  // 3R road props: intersection control at junctions, crash scenes on blocked segments.
  const markers = core.transportation3R.transportMarkers();
  const crashCells = new Set(markers.crashes.map((crash) => `${crash.x},${crash.y}`));
  for (const junction of markers.junctions) {
    if (crashCells.has(`${junction.x},${junction.y}`)) continue;
    const rotated = rotateWorldPoint(junction.x, junction.y, size, turn);
    commands.push({
      key: `junction:${junction.x},${junction.y}`,
      assetId: `transport_${junction.control}_01_o0`,
      x: junction.x, y: junction.y,
      depth: makeDepthKey('objects', rotated.x, rotated.y, 0, `junction:${junction.x},${junction.y}`),
      fallback: NO_FALLBACK,
      label: junction.control === 'signal' ? 'SG' : 'ST',
    });
  }
  for (const crash of markers.crashes) {
    const rotated = rotateWorldPoint(crash.x, crash.y, size, turn);
    commands.push({
      key: `crash:${crash.id}`,
      assetId: `transport_crash_${crash.severity === 'minor' ? 'minor' : 'severe'}_01_o0`,
      x: crash.x, y: crash.y,
      depth: makeDepthKey('objects', rotated.x, rotated.y, 0, crash.id),
      fallback: NO_FALLBACK,
      label: '!',
    });
  }

  const occupied = new Set<string>();
  for (const item of [...buildings, ...services, ...utilities, ...depots, ...roads]) occupied.add(`${item.x},${item.y}`);
  const trees = assets.query({ category: 'vegetation', subcategory: 'large' });
  for (let y = 0; y < size.height; y += 1) {
    for (let x = 0; x < size.width; x += 1) {
      if (core.terrain.get(x, y).biome !== 'forest' || occupied.has(`${x},${y}`)) continue;
      const entry = selectCoordinateVariantEntry('forest-tree', x, y, trees);
      const rotated = rotateWorldPoint(x, y, size, turn);
      commands.push({
        key: `tree:${x},${y}`,
        assetId: entry?.assetId ?? 'tree_large_missing',
        x, y,
        depth: makeDepthKey('objects', rotated.x, rotated.y, 0, `tree:${x},${y}`),
        fallback: NO_FALLBACK,
        label: 'T',
      });
    }
  }

  return sortSpriteCommands(commands);
}

/**
 * Cheap content signature for retained road/zoning/object layers: changes on
 * placement, demolition, status, construction stage or camera rotation, never
 * on pan/zoom or simulation state that does not affect these sprites.
 */
export function staticSceneSignature(core: SimulationCore, turn: QuarterTurn): string {
  const parts: string[] = [`t${turn}`, `${core.terrain.width}x${core.terrain.height}`];
  for (const road of core.roads.list()) parts.push(`r${road.x},${road.y},${road.type}`);
  for (const zone of core.zoning.list()) parts.push(`z${zone.x},${zone.y},${zone.zone}`);
  for (const building of core.buildings.list()) {
    const stage = building.status === 'construction' ? constructionStageFor(building, core.clock.tick) : 'done';
    parts.push(`b${building.id},${building.x},${building.y},${building.zone},${building.definitionId},${stage}`);
  }
  for (const facility of core.services.listFacilities()) parts.push(`s${facility.id},${facility.type},${facility.x},${facility.y}`);
  for (const facility of core.utilities.listFacilities()) parts.push(`u${facility.id},${facility.type},${facility.x},${facility.y}`);
  for (const depot of core.transitFleet.listDepots()) parts.push(`d${depot.id},${depot.type},${depot.x},${depot.y}`);
  const markers = core.transportation3R.transportMarkers();
  for (const junction of markers.junctions) parts.push(`j${junction.x},${junction.y},${junction.control}`);
  for (const crash of markers.crashes) parts.push(`k${crash.id}`);
  return parts.join('|');
}

export class ObjectRenderPass {
  private readonly painter = new SpritePainter();
  private readonly assets: AssetRegistry;

  constructor(assets: AssetRegistry) { this.assets = assets; }

  draw(ctx: CanvasRenderingContext2D, core: SimulationCore, camera: IsometricCamera, viewport: Viewport): void {
    const worldSize = { width: core.terrain.width, height: core.terrain.height };
    const sourceScale = 0.5 * camera.zoom;
    for (const command of objectCommands(core, this.assets, camera.quarterTurns)) {
      const center = camera.tileCenter(command.x, command.y, worldSize);
      const resolution = this.assets.resolveAssetId(command.assetId);
      if (resolution.kind === 'sprite' && !isProjectedSpriteVisible(center, resolution.entry, sourceScale, viewport)) continue;
      this.painter.draw(ctx, resolution, center, sourceScale, { footprintWidth: 1, footprintHeight: 1, label: command.label });
    }
  }
}
