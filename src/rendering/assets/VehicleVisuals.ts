import type { AssetOrientation } from './AssetTypes.ts';
import type { QuarterTurn } from '../isometric/IsometricProjection.ts';
import { artVariantKey, PASS_A_STYLE_COUNT } from './PassAAssetManifest.ts';
import { stableHash32, visualHash32 } from './VariantSelector.ts';

export function vehicleOrientationFromWorldDelta(dx: number, dy: number, cameraTurn: QuarterTurn): AssetOrientation {
  let base: AssetOrientation;
  if (Math.abs(dx) >= Math.abs(dy)) base = dx >= 0 ? 0 : 2;
  else base = dy >= 0 ? 1 : 3;
  return ((base + cameraTurn) % 4) as AssetOrientation;
}

function vehicleLook(base: string, vehicleId?: string): string {
  return artVariantKey(base, vehicleId === undefined ? 0 : visualHash32(`vehicle|${vehicleId}`) % PASS_A_STYLE_COUNT);
}

export function privateVehicleVariantKey(vehicleId: string): string {
  return vehicleLook(stableHash32(vehicleId) % 3 === 0 ? 'vehicle_suv_01' : 'vehicle_sedan_01', vehicleId);
}

export function serviceVehicleVariantKey(type: string, vehicleId?: string): string {
  const base = type === 'fire_engine' ? 'vehicle_fire_engine_01' : type === 'ambulance' ? 'vehicle_ambulance_01'
    : type === 'patrol_car' ? 'vehicle_police_01' : 'vehicle_garbage_truck_01';
  return vehicleLook(base, vehicleId);
}

export function transitVehicleVariantKey(mode: string, vehicleId?: string): string | null {
  if (mode === 'bus' || mode === 'brt' || mode === 'tram') return vehicleLook(`vehicle_${mode}_01`, vehicleId);
  return null;
}

export function freightVehicleVariantKey(vehicleId: string, vehicleWeight: number): string {
  const base = vehicleWeight >= 4 ? 'vehicle_freight_truck_01'
    : vehicleWeight >= 2 ? 'vehicle_box_truck_01' : 'vehicle_delivery_van_01';
  return vehicleLook(base, vehicleId);
}
