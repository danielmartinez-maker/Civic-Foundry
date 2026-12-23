import {
  ACTIVE_MODE_RULES,
  curbWait,
  type StreetJourney,
} from "../../simulation/mobility/MobilityScheduler.ts";
import type { SignalTiming } from "../../simulation/traffic/IntersectionSystem.ts";

import type { AssetOrientation } from "./AssetTypes.ts";
import type { QuarterTurn } from "../isometric/IsometricProjection.ts";
import type { RoadCell } from "../../world/roads/RoadSystem.ts";
import type { Building } from "../../simulation/buildings/BuildingSystem.ts";
import { artVariantKey, PASS_A_STYLE_COUNT } from "./PassAAssetManifest.ts";
import { stableHash32, visualHash32 } from "./VariantSelector.ts";

export function vehicleOrientationFromWorldDelta(
  dx: number,
  dy: number,
  cameraTurn: QuarterTurn,
): AssetOrientation {
  let base: AssetOrientation;
  if (Math.abs(dx) >= Math.abs(dy)) base = dx >= 0 ? 0 : 2;
  else base = dy >= 0 ? 1 : 3;
  return ((base + cameraTurn) % 4) as AssetOrientation;
}

function vehicleLook(base: string, vehicleId?: string): string {
  return artVariantKey(
    base,
    vehicleId === undefined
      ? 0
      : visualHash32(`vehicle|${vehicleId}`) % PASS_A_STYLE_COUNT,
  );
}

export function privateVehicleVariantKey(vehicleId: string): string {
  return vehicleLook(
    stableHash32(vehicleId) % 3 === 0 ? "vehicle_suv_01" : "vehicle_sedan_01",
    vehicleId,
  );
}

export function serviceVehicleVariantKey(
  type: string,
  vehicleId?: string,
): string {
  const base =
    type === "fire_engine"
      ? "vehicle_fire_engine_01"
      : type === "ambulance"
        ? "vehicle_ambulance_01"
        : type === "patrol_car"
          ? "vehicle_police_01"
          : "vehicle_garbage_truck_01";
  return vehicleLook(base, vehicleId);
}

export function transitVehicleVariantKey(
  mode: string,
  vehicleId?: string,
  lineId?: string,
): string | null {
  if (mode === "bus" || mode === "brt" || mode === "tram")
    return vehicleLook(
      `vehicle_${mode}_01`,
      lineId === undefined ? vehicleId : `line|${lineId}`,
    );
  return null;
}

export function freightVehicleVariantKey(
  vehicleId: string,
  vehicleWeight: number,
  originId?: string,
): string {
  const base =
    vehicleWeight >= 4
      ? "vehicle_freight_truck_01"
      : vehicleWeight >= 2
        ? "vehicle_box_truck_01"
        : "vehicle_delivery_van_01";
  return vehicleLook(
    base,
    originId === undefined ? vehicleId : `origin|${originId}`,
  );
}

/** Presentation samples only. The simulation retains its own tick clock and positions. */
const VEHICLE_SAMPLE_RATE = 60;
export type VehicleMotionProfile = "cruise" | "pullAway" | "brake";

// Normalized position (basis points), sampled from the Sedan Blender actions.
// tools/blender_runtime_motion.py documents the reproducible source projection.
const AUTHORED_VEHICLE_MOTION = {
  pullAway: [
    0, 9, 29, 58, 95, 140, 191, 249, 313, 383, 459, 541, 628, 721, 818, 922,
    1030, 1143, 1261, 1384, 1511, 1644, 1781, 1922, 2068, 2219, 2373, 2533,
    2696, 2864, 3035, 3212, 3392, 3576, 3765, 3957, 4154, 4354, 4558, 4767,
    4979, 5195, 5415, 5638, 5866, 6097, 6332, 6571, 6813, 7059, 7308, 7562,
    7818, 8079, 8343, 8610, 8881, 9156, 9434, 9715, 10000,
  ],
  brake: [
    0, 452, 894, 1323, 1742, 2149, 2546, 2930, 3304, 3666, 4019, 4359, 4690,
    5008, 5317, 5614, 5902, 6178, 6444, 6699, 6945, 7179, 7405, 7619, 7824,
    8018, 8203, 8377, 8543, 8698, 8844, 8980, 9108, 9226, 9335, 9435, 9526,
    9608, 9683, 9748, 9806, 9855, 9897, 9931, 9958, 9977, 9991, 9998, 10000,
    10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000,
    10000,
  ],
} as const;

export function vehicleMotionFrame(
  elapsedMs: number,
  durationMs: number,
  snap: boolean,
): number {
  if (
    snap ||
    !Number.isFinite(durationMs) ||
    durationMs <= 0 ||
    elapsedMs >= durationMs
  )
    return 1;
  if (!Number.isFinite(elapsedMs) || elapsedMs <= 0) return 0;
  return Math.min(
    1,
    Math.floor((elapsedMs * VEHICLE_SAMPLE_RATE) / 1000 + 1e-8) /
      ((durationMs * VEHICLE_SAMPLE_RATE) / 1000),
  );
}

export function traveledVehicleProgress(
  phase: number,
  profile: VehicleMotionProfile,
): number {
  if (profile === "cruise" || phase <= 0 || phase >= 1) return phase;
  const samples = AUTHORED_VEHICLE_MOTION[profile];
  const sample = (samples.length - 1) * phase;
  const i = Math.floor(sample);
  const from = samples[i] ?? 0;
  const to = samples[i + 1] ?? 10000;
  return (from + (to - from) * (sample - i)) / 10000;
}

export type StreetRoute = Readonly<{
  mode: "walk" | "cycle";
  x: number;
  y: number;
  dx: number;
  dy: number;
  distance: number;
  seed: number;
}>;

/** A short straight block of one street, without junctions. */
export type StreetFrontage = Readonly<{
  type: RoadCell["type"];
  x: number;
  y: number;
  dx: number;
  dy: number;
  length: number;
  seed: number;
}>;

/** Changes only with roads and crashes, so callers can keep it. */
export function streetFrontages(
  roads: readonly RoadCell[],
  crashes: readonly Pick<RoadCell, "x" | "y">[] = [],
): StreetFrontage[] {
  const blocked = new Set(crashes.map(({ x, y }) => `${x},${y}`));
  const grid = new Map(roads.map((r) => [`${r.x},${r.y}`, r]));
  const result: StreetFrontage[] = [];
  const ordered = [...roads].sort((a, b) => a.y - b.y || a.x - b.x);
  for (const [dx, dy] of [
    [1, 0],
    [0, 1],
  ] as const) {
    const straight = (x: number, y: number) => {
      if (blocked.has(`${x},${y}`)) return undefined;
      if (grid.has(`${x - dy},${y + dx}`) || grid.has(`${x + dy},${y - dx}`))
        return undefined;
      return grid.get(`${x},${y}`)?.type;
    };
    for (const { x, y, type } of ordered) {
      if (
        type === "arterial" ||
        straight(x, y) !== type ||
        straight(x - dx, y - dy) === type
      )
        continue;
      let count = 1;
      while (straight(x + dx * count, y + dy * count) === type) count++;
      // Split long avenues into short blocks, avoiding one-cell tails.
      for (let start = 0; start < count - 1;) {
        const length = count - start === 7 ? 5 : Math.min(6, count - start);
        const a = x + dx * start,
          b = y + dy * start;
        start += length;
        const seed = visualHash32(`frontage|${a},${b}|${dx}`);
        result.push({ type, x: a, y: b, dx, dy, length, seed });
      }
    }
  }
  return result;
}

// Decorative street life supplements tracked trips on uninterrupted frontages.
export function streetRoutes(
  roads: readonly RoadCell[],
  buildings: readonly Pick<Building, "x" | "y" | "status">[],
  crashes: readonly Pick<RoadCell, "x" | "y">[] = [],
): StreetRoute[] {
  return routesAlong(streetFrontages(roads, crashes), buildings);
}

export function routesAlong(
  frontages: readonly StreetFrontage[],
  buildings: readonly Pick<Building, "x" | "y" | "status">[],
): StreetRoute[] {
  const occupied = new Set(
    buildings
      .filter((b) => b.status === "occupied")
      .map((b) => `${b.x},${b.y}`),
  );
  const result: StreetRoute[] = [];
  if (!occupied.size) return result;
  for (const { type, x, y, dx, dy, length, seed } of frontages) {
    const sides = [1, -1].filter((side) => {
      for (let i = 0; i < length; i++)
        if (occupied.has(`${x + i * dx - side * dy},${y + i * dy + side * dx}`))
          return true;
      return false;
    });
    if (!sides.length) continue;
    const add = (
      mode: StreetRoute["mode"],
      side: number,
      direction: number,
      offset: number,
    ) => {
      const from = direction === 1 ? 0 : length - 1;
      result.push({
        mode,
        x: x + dx * from - dy * side * offset,
        y: y + dy * from + dx * side * offset,
        dx: dx * direction,
        dy: dy * direction,
        distance: length - 1,
        seed: visualHash32(`${seed}|${mode}|${side}`),
      });
    };
    for (const side of sides) add("walk", side, seed % 2 ? side : -side, 0.415);
    if (length >= 3) {
      const direction = seed & 2 ? 1 : -1;
      add("cycle", direction, direction, type === "local" ? 0.21 : 0.27);
    }
  }
  return result;
}

export function streetPose(
  route: StreetRoute,
  elapsedMs: number,
  turn: QuarterTurn,
) {
  const { x, y, dx, dy, seed, distance, mode } = route;
  const walking = mode === "walk";
  const duration = distance * (walking ? 5200 : 1450);
  const time = (elapsedMs + (seed % duration)) % duration;
  const progress = time / duration;
  const frame = Math.floor(time / (walking ? 92 : 70)) % 10;
  const heading = vehicleOrientationFromWorldDelta(dx, dy, turn);
  return {
    x: x + dx * distance * progress,
    y: y + dy * distance * progress,
    alpha: Math.min(1, time / 350, (duration - time) / 350),
    assetId: `street_${mode}_${seed % 3}_${frame}_o${heading}`,
  };
}

// The atlas has through lamps only. Both stay red during protected turns.
export function signalLights(
  timing: SignalTiming,
  tick: number,
  turn: QuarterTurn,
) {
  const horizontal = turn % 2 === 0;
  if (!curbWait(timing, horizontal, tick)) return "horizontal";
  if (!curbWait(timing, !horizontal, tick)) return "vertical";
  return "red";
}

// A single pass per sampled tick covers all traces. Do not extrapolate through
// the next junction: a vehicle can turn, queue or finish its trip there.
export function crossingTraffic(
  vehicles: readonly {
    x: number;
    y: number;
    key?: string;
    approach?: Readonly<{ node: string; ticks: number }>;
  }[],
  priority?: ReadonlySet<string>,
) {
  const arrivals = new Map<string, number>();
  for (const { x, y, approach, key } of vehicles) {
    arrivals.set(`n:${Math.round(x)},${Math.round(y)}`, 0);
    if (approach && key?.startsWith("traffic:") && priority?.has(approach.node))
      continue;
    if (approach && approach.ticks < (arrivals.get(approach.node) ?? Infinity))
      arrivals.set(approach.node, approach.ticks);
  }
  return (x: number, y: number, duration: number) =>
    (arrivals.get(`n:${x},${y}`) ?? Infinity) <= duration;
}

export function journeyPose(
  trace: StreetJourney,
  tick: number,
  turn: QuarterTurn,
  road: (x: number, y: number) => boolean,
  control: (x: number, y: number) => SignalTiming | "stop" | null,
  admissions?: Map<number, number | null>,
  occupied?: (x: number, y: number, duration: number) => boolean,
) {
  const { path, mode, departureTick } = trace;
  if (
    tick < departureTick ||
    path.length < 2 ||
    path.some(({ x, y }) => !road(x, y))
  )
    return null;
  const walk = mode === "walk";
  const step = walk
    ? ACTIVE_MODE_RULES.walkTicksPerCell
    : ACTIVE_MODE_RULES.cycleTicksPerCell;
  const offset = walk ? 0.415 : 0.21;
  let at = departureTick;
  for (let i = 0; i < path.length; i++) {
    const cell = path[i];
    if (!cell) return null;
    const prev = path[i - 1],
      next = path[i + 1];
    const incoming = prev
      ? { x: cell.x - prev.x, y: cell.y - prev.y }
      : undefined;
    const outgoing = next
      ? { x: next.x - cell.x, y: next.y - cell.y }
      : undefined;
    const a = incoming ?? outgoing,
      b = outgoing ?? incoming;
    if (
      !a ||
      !b ||
      Math.abs(a.x) + Math.abs(a.y) !== 1 ||
      Math.abs(b.x) + Math.abs(b.y) !== 1
    )
      return null;
    const junction = prev && next ? control(cell.x, cell.y) : null;
    let enter = at + curbWait(junction, a.x !== 0, at);
    const duration = prev && next ? step : step / 2;
    let yielding = false;
    // A null entry holds the curb across skipped frames. Once admitted, keep
    // the entry time so later traffic cannot send an actor back to the curb.
    if (junction && admissions && occupied) {
      const admitted = admissions.get(i);
      if (typeof admitted === "number") enter = admitted;
      else if (
        tick >= enter &&
        (admitted === null || tick < enter + duration)
      ) {
        if (admitted === null || occupied(cell.x, cell.y, duration)) {
          enter =
            tick +
            (junction === "stop" ? 0 : curbWait(junction, a.x !== 0, tick));
          yielding = enter === tick && occupied(cell.x, cell.y, duration);
          if (yielding) enter++;
          admissions.set(i, enter > tick ? null : enter);
        } else admissions.set(i, enter);
      }
    }
    if (tick < enter + duration) {
      const waiting = tick < enter;
      const t = Math.max(0, (tick - enter) / duration);
      const from = {
        x: cell.x - a.y * offset - a.x * (prev ? 0.5 : 0),
        y: cell.y + a.x * offset - a.y * (prev ? 0.5 : 0),
      };
      const to = {
        x: cell.x - b.y * offset + b.x * (next ? 0.5 : 0),
        y: cell.y + b.x * offset + b.y * (next ? 0.5 : 0),
      };
      const corner = a.x !== b.x || a.y !== b.y;
      const pivot = corner
        ? { x: a.x ? to.x : from.x, y: a.y ? to.y : from.y }
        : { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 };
      const [p, q, dir, f] =
        t < 0.5
          ? ([from, pivot, a, t * 2] as const)
          : ([pivot, to, b, t * 2 - 1] as const);
      const heading = vehicleOrientationFromWorldDelta(dir.x, dir.y, turn);
      const frame = waiting
        ? 0
        : Math.floor(((tick - enter) * 10) / (walk ? 9 : 7)) % 10;
      return {
        trace,
        index: i,
        x: p.x + (q.x - p.x) * f,
        y: p.y + (q.y - p.y) * f,
        alpha: 1,
        status: yielding
          ? "waiting for traffic"
          : waiting
            ? "waiting"
            : junction
              ? "crossing"
              : "moving",
        assetId: `street_${mode}_${visualHash32(trace.id) % 3}_${frame}_o${heading}`,
      };
    }
    at = enter + duration;
  }
  return null;
}
