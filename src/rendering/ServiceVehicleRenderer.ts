import type {
  ServiceVehicle,
  ServiceVehicleSystem,
} from "../simulation/services/ServiceVehicleSystem.ts";
import type {
  TransportationEdge,
  TransportationGraph,
} from "../simulation/traffic/TransportationGraph.ts";
import type { AssetRegistry } from "./assets/AssetRegistry.ts";
import { SpritePainter } from "./assets/SpritePainter.ts";
import {
  serviceVehicleVariantKey,
  vehicleOrientationFromWorldDelta,
} from "./assets/VehicleVisuals.ts";
import type { IsometricCamera } from "./isometric/IsometricCamera.ts";
import type { WorldSize } from "./isometric/IsometricProjection.ts";

/**
 * The source municipal Blender stage alternates each lens every four frames at
 * 24 fps, repeating every sixteen frames. Preserve that 2/3 second period
 * using forty 60 Hz samples, independent of ticks and renderer refresh rate.
 * Runtime markers are additive art; never use them to set dispatch behavior.
 */
export type ServiceLightKind = "red-white" | "red-blue" | "amber";
export type ServiceLightLobe = Readonly<{
  x: number;
  y: number;
  color: string;
  alpha: number;
}>;
const LIGHT_COLORS: Readonly<
  Record<ServiceLightKind, readonly [string, string]>
> = {
  "red-white": ["#ff786a", "#f8e8d6"],
  "red-blue": ["#ff786a", "#82b6ff"],
  amber: ["#ffbf62", "#ffbf62"],
};
export const SERVICE_LIGHT_MIN_ZOOM = 0.7;

export function serviceLightKind(
  type: ServiceVehicle["vehicleType"],
  state: ServiceVehicle["state"],
): ServiceLightKind | undefined {
  if (type === "garbage_truck")
    return state === "servicing" ? "amber" : undefined;
  if (state !== "outbound" && state !== "servicing") return undefined;
  return type === "ambulance" || type === "fire_engine"
    ? "red-white"
    : type === "patrol_car"
      ? "red-blue"
      : undefined;
}

/** Join on the existing renderer identity; do not create presentation vehicles. */
export function serviceLightCommands(
  vehicles: readonly ServiceVehicle[],
): ReadonlyMap<string, ServiceLightKind> {
  const cues = new Map<string, ServiceLightKind>();
  for (const vehicle of vehicles) {
    const kind = serviceLightKind(vehicle.vehicleType, vehicle.state);
    if (kind) cues.set(`service:${vehicle.id}`, kind);
  }
  return cues;
}

export function serviceLightTimeFrame(elapsedMs: number): number {
  return Number.isFinite(elapsedMs)
    ? Math.floor((Math.max(0, elapsedMs) * 60) / 1000) % 40
    : 0;
}

export function serviceLightSample(
  kind: ServiceLightKind,
  frame: number,
): readonly ServiceLightLobe[] {
  const colors = LIGHT_COLORS[kind];
  const level = (offset: number): number => {
    if (frame < 0) return 0.55;
    // A restrained glow envelope, rather than a flashing full-sprite tint.
    const phase = (((frame + offset) % 40) / 40) * 2 * Math.PI;
    return 0.15 + 0.68 * (0.5 + 0.5 * Math.sin(phase));
  };
  return [
    { x: -2.0, y: -7.6, color: colors[0], alpha: level(0) },
    { x: 2.0, y: -7.6, color: colors[1], alpha: level(10) },
  ];
}

export type ServiceVehiclePosition = Readonly<{ x: number; y: number }>;

/** The road edge it is on. At a scene, the one that it arrived on. */
export function serviceVehicleEdge(
  vehicle: ServiceVehicle,
  graph: TransportationGraph,
): TransportationEdge | undefined {
  const edgeId =
    vehicle.state === "servicing"
      ? vehicle.edgeIds.at(-1)
      : (vehicle.state === "returning"
          ? vehicle.returnEdgeIds
          : vehicle.edgeIds)[vehicle.currentEdgeIndex];
  return edgeId ? graph.getEdge(edgeId) : undefined;
}

export function locateServiceVehicle(
  vehicle: ServiceVehicle,
  graph: TransportationGraph,
  travelTicksByEdge: ReadonlyMap<string, number>,
): ServiceVehiclePosition | null {
  const isDriving =
    vehicle.state === "outbound" || vehicle.state === "returning";
  const edge = isDriving ? serviceVehicleEdge(vehicle, graph) : undefined;
  if (!edge) {
    const node = vehicle.currentNodeId
      ? graph.getNode(vehicle.currentNodeId)
      : undefined;
    return node ? { x: node.x, y: node.y } : null;
  }
  const from = graph.getNode(edge.from);
  const to = graph.getNode(edge.to);
  if (!from || !to) return null;
  const travelTicks = travelTicksByEdge.get(edge.id) ?? edge.freeFlowTicks;
  const progress = Math.max(
    0,
    Math.min(1, vehicle.edgeProgressTicks / Math.max(1, travelTicks)),
  );
  return {
    x: from.x + (to.x - from.x) * progress,
    y: from.y + (to.y - from.y) * progress,
  };
}

export class ServiceVehicleRenderer {
  private readonly painter = new SpritePainter();
  private readonly assets: AssetRegistry;
  private readonly reducedMotion = globalThis.matchMedia?.(
    "(prefers-reduced-motion: reduce)",
  );

  constructor(assets: AssetRegistry) {
    this.assets = assets;
  }

  draw(
    ctx: CanvasRenderingContext2D,
    graph: TransportationGraph,
    vehicles: ServiceVehicleSystem,
    travelTicksByEdge: ReadonlyMap<string, number>,
    camera: IsometricCamera,
    worldSize: WorldSize,
    playing = true,
  ): void {
    const lightFrame =
      playing && !this.reducedMotion?.matches
        ? serviceLightTimeFrame(performance.now())
        : -1;
    const sourceScale = 0.5 * camera.zoom;
    for (const vehicle of vehicles
      .listVehicles()
      .filter(
        (item) =>
          item.state !== "idle" &&
          item.state !== "unavailable" &&
          item.state !== "recovering",
      )) {
      const location = locateServiceVehicle(vehicle, graph, travelTicksByEdge);
      if (!location) continue;
      const edge = serviceVehicleEdge(vehicle, graph);
      const from = edge ? graph.getNode(edge.from) : undefined;
      const to = edge ? graph.getNode(edge.to) : undefined;
      const orientation =
        from && to
          ? vehicleOrientationFromWorldDelta(
              to.x - from.x,
              to.y - from.y,
              camera.quarterTurns,
            )
          : camera.quarterTurns;
      const point = camera.worldToCanvas(location.x, location.y, worldSize);
      this.painter.draw(
        ctx,
        this.assets.resolveVariant(
          serviceVehicleVariantKey(vehicle.vehicleType, vehicle.id),
          orientation,
        ),
        point,
        sourceScale,
        {
          footprintWidth: 1,
          footprintHeight: 1,
          label: vehicle.vehicleType.slice(0, 2),
        },
      );
      const kind = serviceLightKind(vehicle.vehicleType, vehicle.state);
      if (!kind || camera.zoom < SERVICE_LIGHT_MIN_ZOOM) continue;
      ctx.save();
      for (const lobe of serviceLightSample(kind, lightFrame)) {
        ctx.fillStyle = lobe.color;
        ctx.globalAlpha = lobe.alpha;
        ctx.beginPath();
        ctx.arc(
          point.x + lobe.x * camera.zoom,
          point.y + lobe.y * camera.zoom,
          1.12 * camera.zoom,
          0,
          Math.PI * 2,
        );
        ctx.fill();
      }
      ctx.restore();
    }
  }
}
