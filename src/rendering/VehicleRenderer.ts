import type { SimulationCore } from "../simulation/core/SimulationCore.ts";
import type { TrafficSystem } from "../simulation/traffic/TrafficSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "../simulation/traffic/TransportationGraph.ts";
import type { AssetRegistry } from "./assets/AssetRegistry.ts";
import { SpritePainter } from "./assets/SpritePainter.ts";
import type { AssetOrientation } from "./assets/AssetTypes.ts";
import { resolveVariantEntry } from "./assets/VariantSelector.ts";
import {
  freightVehicleVariantKey,
  privateVehicleVariantKey,
  serviceVehicleVariantKey,
  transitVehicleVariantKey,
  vehicleOrientationFromWorldDelta,
} from "./assets/VehicleVisuals.ts";
import { locateFreightVehicle } from "./FreightVehicleRenderer.ts";
import type { IsometricCamera } from "./isometric/IsometricCamera.ts";
import {
  rotateWorldPoint,
  type QuarterTurn,
  type WorldSize,
} from "./isometric/IsometricProjection.ts";
import type { AssetQuerySource } from "./passes/GroundRenderPass.ts";
import {
  makeDepthKey,
  sortSpriteCommands,
  type SpriteCommand,
  type SpriteFallback,
} from "./passes/RenderOrder.ts";
import { locateServiceVehicle } from "./ServiceVehicleRenderer.ts";
import { locateTransitVehicle } from "./TransitVehicleRenderer.ts";

function vehicleAssetId(
  assets: AssetQuerySource,
  variantKey: string,
  orientation: AssetOrientation,
): string {
  const entry = resolveVariantEntry(
    assets.query({ variantKey }),
    variantKey,
    orientation,
  );
  return entry?.assetId ?? `${variantKey}_o${orientation}`;
}

/**
 * Every visible moving vehicle (private traffic, service, surface transit,
 * freight) as a depth-sorted sprite command. Variant comes from the stable
 * vehicle id / type; orientation from the travel direction in the camera frame.
 */
export function vehicleCommands(
  core: SimulationCore,
  assets: AssetQuerySource,
  turn: QuarterTurn,
): SpriteCommand[] {
  const size = { width: core.terrain.width, height: core.terrain.height };
  const graph = core.transportationGraph;
  const travelTicks = new Map(
    core.traffic.edgeMetrics.map(
      (metric) => [metric.edgeId, metric.travelTimeTicks] as const,
    ),
  );
  const commands: SpriteCommand[] = [];
  const push = (
    key: string,
    variantKey: string,
    x: number,
    y: number,
    dx: number,
    dy: number,
    fallback: SpriteFallback,
    label: string,
    queued = false,
    edge?: TransportationEdge,
    progressTicks = 0,
  ): void => {
    const orientation = vehicleOrientationFromWorldDelta(dx, dy, turn);
    const rotated = rotateWorldPoint(x, y, size, turn);
    // The destination cell begins halfway along a one-cell road edge.
    const travel = edge ? (travelTicks.get(edge.id) ?? edge.freeFlowTicks) : 0;
    const entryTicks = Math.max(0, travel / 2 - progressTicks);
    commands.push({
      key,
      assetId: vehicleAssetId(assets, variantKey, orientation),
      x,
      y,
      depth: makeDepthKey("vehicles", rotated.x, rotated.y, 0, key),
      fallback,
      label,
      ...(queued ? { queued } : {}),
      ...(edge && progressTicks < travel && !queued
        ? {
            approach: {
              node: edge.to,
              ticks: entryTicks,
              heading: orientation,
            },
          }
        : {}),
    });
  };

  for (const vehicle of core.traffic.activeVehicles) {
    const edgeId = vehicle.edgeIds[vehicle.currentEdgeIndex];
    const edge = edgeId ? graph.getEdge(edgeId) : undefined;
    if (!edge) continue;
    const from = graph.getNode(edge.from);
    const to = graph.getNode(edge.to);
    if (!from || !to) continue;
    const ticks = travelTicks.get(edge.id) ?? edge.freeFlowTicks;
    const queued = vehicle.status === "queued";
    const progress = queued
      ? 1
      : Math.max(
          0,
          Math.min(1, vehicle.edgeProgressTicks / Math.max(1, ticks)),
        );
    push(
      `traffic:${vehicle.id}`,
      privateVehicleVariantKey(vehicle.id),
      from.x + (to.x - from.x) * progress,
      from.y + (to.y - from.y) * progress,
      to.x - from.x,
      to.y - from.y,
      { kind: "vehicle", color: queued ? "#ffd166" : "#f5f5f4", radius: 2.6 },
      "V",
      queued,
      edge,
      vehicle.edgeProgressTicks,
    );
  }

  for (const vehicle of core.serviceVehicles.listVehicles()) {
    if (
      vehicle.state === "idle" ||
      vehicle.state === "unavailable" ||
      vehicle.state === "recovering"
    )
      continue;
    const location = locateServiceVehicle(vehicle, graph, travelTicks);
    if (!location) continue;
    const edgeId = vehicle.edgeIds[vehicle.currentEdgeIndex];
    const edge = edgeId ? graph.getEdge(edgeId) : undefined;
    const from = edge ? graph.getNode(edge.from) : undefined;
    const to = edge ? graph.getNode(edge.to) : undefined;
    push(
      `service:${vehicle.id}`,
      serviceVehicleVariantKey(vehicle.vehicleType, vehicle.id),
      location.x,
      location.y,
      from && to ? to.x - from.x : 1,
      from && to ? to.y - from.y : 0,
      { kind: "vehicle", color: "#56cfe1", radius: 3.2 },
      vehicle.vehicleType.slice(0, 2),
      false,
      vehicle.state === "servicing" ? undefined : edge,
      vehicle.edgeProgressTicks,
    );
  }

  for (const vehicle of core.mobility.vehicles.listVehicles()) {
    if (vehicle.state === "out_of_service" || vehicle.mode === "metro")
      continue;
    const variantKey = transitVehicleVariantKey(
      vehicle.mode,
      vehicle.id,
      vehicle.lineId,
    );
    if (!variantKey) continue;
    const location = locateTransitVehicle(
      vehicle,
      core.transit,
      graph,
      travelTicks,
    );
    if (!location) continue;
    const edgeId = vehicle.roadEdgeIds[vehicle.currentRoadEdgeIndex];
    const edge = edgeId ? graph.getEdge(edgeId) : undefined;
    const from = edge ? graph.getNode(edge.from) : undefined;
    const to = edge ? graph.getNode(edge.to) : undefined;
    let dx = 1;
    let dy = 0;
    if (from && to) {
      dx = to.x - from.x;
      dy = to.y - from.y;
    } else {
      const line = core.transit.getLine(vehicle.lineId);
      const hereId = line?.stopIds[vehicle.stopIndex];
      const nextId =
        line?.stopIds[
          vehicle.stopIndex + (vehicle.directionKey === "forward" ? 1 : -1)
        ];
      const here = hereId ? core.transit.getStop(hereId) : undefined;
      const next = nextId ? core.transit.getStop(nextId) : undefined;
      if (here && next) {
        dx = next.x - here.x;
        dy = next.y - here.y;
      }
    }
    push(
      `transit:${vehicle.id}`,
      variantKey,
      location.x,
      location.y,
      dx,
      dy,
      { kind: "vehicle", color: "#9b8afb", radius: 3.5 },
      vehicle.mode.slice(0, 2),
      false,
      vehicle.state === "dwell" ? undefined : edge,
      vehicle.edgeProgressTicks,
    );
  }

  for (const vehicle of core.economyDomain.freightVehicles.listVehicles()) {
    const location = locateFreightVehicle(vehicle, graph, travelTicks);
    if (!location) continue;
    const edgeId = vehicle.routeEdgeIds[vehicle.currentEdgeIndex];
    const edge = edgeId ? graph.getEdge(edgeId) : undefined;
    const from = edge ? graph.getNode(edge.from) : undefined;
    const to = edge ? graph.getNode(edge.to) : undefined;
    if (!from || !to) continue;
    push(
      `freight:${vehicle.id}`,
      freightVehicleVariantKey(
        vehicle.id,
        vehicle.shipment.vehicleWeight,
        vehicle.shipment.originId,
      ),
      location.x,
      location.y,
      to.x - from.x,
      to.y - from.y,
      { kind: "vehicle", color: "#f0a35e", radius: 3.8 },
      "FR",
      false,
      edge,
      vehicle.edgeProgressTicks,
    );
  }

  return sortSpriteCommands(commands);
}

export class VehicleRenderer {
  private readonly painter = new SpritePainter();
  private readonly assets: AssetRegistry;

  constructor(assets: AssetRegistry) {
    this.assets = assets;
  }

  draw(
    ctx: CanvasRenderingContext2D,
    graph: TransportationGraph,
    traffic: TrafficSystem,
    camera: IsometricCamera,
    worldSize: WorldSize,
  ): void {
    const metricByEdge = new Map(
      traffic.edgeMetrics.map((metric) => [metric.edgeId, metric]),
    );
    const sourceScale = 0.5 * camera.zoom;
    for (const vehicle of traffic.activeVehicles) {
      const edgeId = vehicle.edgeIds[vehicle.currentEdgeIndex];
      if (!edgeId) continue;
      const edge = graph.getEdge(edgeId);
      if (!edge) continue;
      const from = graph.getNode(edge.from);
      const to = graph.getNode(edge.to);
      if (!from || !to) continue;
      const travelTicks =
        metricByEdge.get(edge.id)?.travelTimeTicks ?? edge.freeFlowTicks;
      const progress =
        vehicle.status === "queued"
          ? 1
          : Math.max(
              0,
              Math.min(1, vehicle.edgeProgressTicks / Math.max(1, travelTicks)),
            );
      const x = from.x + (to.x - from.x) * progress;
      const y = from.y + (to.y - from.y) * progress;
      const point = camera.worldToCanvas(x, y, worldSize);
      const orientation = vehicleOrientationFromWorldDelta(
        to.x - from.x,
        to.y - from.y,
        camera.quarterTurns,
      );
      const variantKey = privateVehicleVariantKey(vehicle.id);
      this.painter.draw(
        ctx,
        this.assets.resolveVariant(variantKey, orientation),
        point,
        sourceScale,
        { footprintWidth: 1, footprintHeight: 1, label: "V" },
      );
      if (vehicle.status === "queued" && camera.zoom >= 0.8) {
        ctx.save();
        ctx.fillStyle = "#ffd166";
        ctx.beginPath();
        ctx.arc(
          point.x,
          point.y - 7 * camera.zoom,
          Math.max(1.5, 2 * camera.zoom),
          0,
          Math.PI * 2,
        );
        ctx.fill();
        ctx.restore();
      }
    }
  }
}
