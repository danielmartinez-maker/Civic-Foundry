export type TransitMode = 'bus' | 'brt' | 'tram' | 'metro';
export type TransitStopType = 'surface_stop' | 'metro_station';

/** Game threshold for the modeled street-to-stop approach, not an accessibility certification. */
export const LOW_GRADIENT_STOP_APPROACH = 0.08;

export type TransitModeDefinition = Readonly<{
  id: TransitMode;
  label: string;
  defaultHeadwayTicks: number;
  defaultFare: number;
  vehicleCapacity: number;
  dwellTicks: number;
  surfaceRunning: boolean;
  stopType: TransitStopType;
}>;

export type TransitStopDefinition = Readonly<{
  id: TransitStopType;
  label: string;
  constructionCost: number;
}>;

export const TRANSIT_MODE_DEFINITIONS: Readonly<Record<TransitMode, TransitModeDefinition>> = Object.freeze({
  bus: Object.freeze({ id: 'bus', label: 'Bus', defaultHeadwayTicks: 80, defaultFare: 2, vehicleCapacity: 60, dwellTicks: 6, surfaceRunning: true, stopType: 'surface_stop' }),
  brt: Object.freeze({ id: 'brt', label: 'BRT', defaultHeadwayTicks: 60, defaultFare: 2.5, vehicleCapacity: 110, dwellTicks: 8, surfaceRunning: true, stopType: 'surface_stop' }),
  tram: Object.freeze({ id: 'tram', label: 'Tram', defaultHeadwayTicks: 90, defaultFare: 2.5, vehicleCapacity: 140, dwellTicks: 10, surfaceRunning: true, stopType: 'surface_stop' }),
  metro: Object.freeze({ id: 'metro', label: 'Metro', defaultHeadwayTicks: 50, defaultFare: 3, vehicleCapacity: 600, dwellTicks: 12, surfaceRunning: false, stopType: 'metro_station' }),
});

// A shared stop gate admits the largest single supported vehicle's full load.
export const STOP_BOARDINGS_PER_TICK: Readonly<Record<TransitStopType, number>> = Object.freeze({
  surface_stop: TRANSIT_MODE_DEFINITIONS.tram.vehicleCapacity,
  metro_station: TRANSIT_MODE_DEFINITIONS.metro.vehicleCapacity,
});

export const TRANSIT_STOP_DEFINITIONS: Readonly<Record<TransitStopType, TransitStopDefinition>> = Object.freeze({
  surface_stop: Object.freeze({ id: 'surface_stop', label: 'Surface Stop', constructionCost: 500 }),
  metro_station: Object.freeze({ id: 'metro_station', label: 'Metro Station', constructionCost: 6_000 }),
});

export const TRANSIT_LIMITS = Object.freeze({
  minHeadwayTicks: 20,
  maxHeadwayTicks: 600,
  minFare: 0,
  maxFare: 20,
});

// ---- 5R.4 depots and fleet. Depots store real vehicle units and own maintenance
// bays; a regional contract operator covers early service at a cost premium.
export type TransitDepotType = 'bus_depot' | 'rail_yard';

export type TransitDepotDefinition = Readonly<{
  id: TransitDepotType;
  label: string;
  modes: readonly TransitMode[];
  storage: number;
  maintenanceBays: number;
  constructionCost: number;
}>;

export const TRANSIT_DEPOT_DEFINITIONS: Readonly<Record<TransitDepotType, TransitDepotDefinition>> = Object.freeze({
  bus_depot: Object.freeze({ id: 'bus_depot', label: 'Bus Depot', modes: Object.freeze(['bus', 'brt', 'tram'] as const), storage: 12, maintenanceBays: 2, constructionCost: 12_000 }),
  rail_yard: Object.freeze({ id: 'rail_yard', label: 'Rail Yard', modes: Object.freeze(['metro'] as const), storage: 8, maintenanceBays: 2, constructionCost: 40_000 }),
});

export const TRANSIT_FLEET_RULES = Object.freeze({
  /** Units the regional contract operator lends a city with no depot of its own. */
  contractUnits: 6,
  contractMaintenanceBays: 2,
  contractCostMultiplier: 1.5,
  /** Condition lost per tick in service (a 200-tick round trip costs 4 points). */
  wearPerServiceTick: 0.02,
  maintenanceThreshold: 60,
  minDispatchCondition: 25,
  maintenanceTicks: 120,
  onTimeToleranceTicks: 5,
  maxHoldTicks: 12,
});
