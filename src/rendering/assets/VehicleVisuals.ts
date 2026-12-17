import type { AssetOrientation } from "./AssetTypes.ts";
import type { QuarterTurn } from "../isometric/IsometricProjection.ts";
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
