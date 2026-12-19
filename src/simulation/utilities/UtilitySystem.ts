import type { TerrainField } from '../../world/terrain/TerrainField.ts';
import type { HydrologyModel } from '../../world/hydrology/HydrologyModel.ts';
import type { TerrainGrid } from '../../world/terrain/TerrainGrid.ts';
import type { RoadSystem } from '../../world/roads/RoadSystem.ts';
import type { TreasurySystem } from '../treasury/TreasurySystem.ts';
import type { Building } from '../buildings/BuildingSystem.ts';
import { definitionForBuilding } from '../buildings/BuildingSystem.ts';
import { UTILITY_DEFINITIONS, WASTEWATER_RULES, WATER_INTAKE_RULES, WATER_SUPPLY_RULES, type UtilityFacilityType } from '../../data/utilities.ts';
import { cellKey } from '../core/types.ts';

export type UtilityFacility = Readonly<{ id: string; type: UtilityFacilityType; x: number; y: number }>;
export type ResourceSnapshot = Readonly<{ production: number; demand: number; served: number; unserved: number; serviceRatio: number }>;
export type UtilitySnapshot = Readonly<{
  power: ResourceSnapshot;
  water: ResourceSnapshot;
  perBuilding: Readonly<Record<string, Readonly<{ power: number; water: number }>>>;
}>;

const COOLING_BALANCE_POINT_C = 24;
const COOLING_LOAD_PER_DEGREE = 0.02;
const MAX_COOLING_SHARE = 0.25;

/** Additional power demand in the existing utility model's units, not kWh. */
export function buildingCoolingPowerDemand(
  building: Building,
  temperatureC: number | undefined,
): number {
  if (
    building.status !== "occupied" ||
    building.zone === "industrial" ||
    temperatureC === undefined ||
    !Number.isFinite(temperatureC)
  )
    return 0;
  const share = Math.min(
    MAX_COOLING_SHARE,
    Math.max(0, temperatureC - COOLING_BALANCE_POINT_C) *
      COOLING_LOAD_PER_DEGREE,
  );
  return (
    Math.round(definitionForBuilding(building).powerDemand * share * 100) / 100
  );
}

const CARDINAL = [[0,-1],[1,0],[0,1],[-1,0]] as const;

export type RoadComponentIndex = Readonly<{
  byRoadKey: Map<string, number>;
  adjacentComponent(x: number, y: number): number | undefined;
  adjacentComponents(x: number, y: number): readonly number[];
}>;

export function buildRoadComponentIndex(roads: RoadSystem): RoadComponentIndex {
  const roadList = roads.list();
  const roadKeys = new Set(roadList.map((road) => cellKey(road.x, road.y)));
  const byRoadKey = new Map<string, number>();
  let nextComponent = 1;
  for (const road of roadList) {
    const startKey = cellKey(road.x, road.y);
    if (byRoadKey.has(startKey)) continue;
    const component = nextComponent++;
    const queue: Array<[number, number]> = [[road.x, road.y]];
    byRoadKey.set(startKey, component);
    for (let i = 0; i < queue.length; i++) {
      const current = queue[i];
      if (!current) continue;
      const [x, y] = current;
      for (const [dx, dy] of CARDINAL) {
        const key = cellKey(x + dx, y + dy);
        if (roadKeys.has(key) && !byRoadKey.has(key)) {
          byRoadKey.set(key, component);
          queue.push([x + dx, y + dy]);
        }
      }
    }
  }
  const adjacentComponents = (x: number, y: number): number[] => [...new Set(CARDINAL
    .map(([dx, dy]) => byRoadKey.get(cellKey(x + dx, y + dy)))
    .filter((component): component is number => component !== undefined))].sort((a, b) => a - b);
  return {
    byRoadKey,
    adjacentComponent(x: number, y: number): number | undefined {
      return adjacentComponents(x, y)[0];
    },
    adjacentComponents,
  };
}

export class UtilitySystem {
  private readonly terrain: TerrainGrid;
  private readonly roads: RoadSystem;
  private readonly externallyOccupied: (x: number, y: number) => boolean;
  private readonly facilities: UtilityFacility[] = [];
  private nextId = 1;
  private facilityRevisionValue = 0;
  private alternatePowerFeeders = false;
  private latestPowerBackup: ReadonlyMap<string, number> = new Map();
  private latestPowerTopology: string | null = null;

  private maintenanceTick: (() => number) | undefined;
  private maintenanceRows = new Map<string, Readonly<{ tick: number; status: 'online' | 'offline' | 'deferred' | 'disconnected'; nextTick: number | null; capacity: number }>>();
  private maintenanceTopology: string | null = null;

  enablePowerMaintenance(tick: () => number): void { this.maintenanceTick = tick; }

  powerMaintenanceView(facilityId: string) {
    if (this.maintenanceTopology !== this.powerTopologyKey()) return null;
    return this.maintenanceRows.get(facilityId) ?? null;
  }

  /** Enable spare feeder continuity for the live city, not the compatibility oracle. */
  enableAlternatePowerFeeders(): void {
    this.alternatePowerFeeders = true;
  }

  private isolatedAlternatePlants = new Set<string>();

  alternatePowerIsolationSnapshot(): readonly string[] {
    return Object.freeze([...this.isolatedAlternatePlants].sort(compareIds));
  }

  restoreAlternatePowerIsolation(input: unknown): void {
    if (!Array.isArray(input)) throw new Error('invalid isolated alternate power plant list');
    const plants = new Set(this.facilities.filter(row => row.type === 'power').map(row => row.id));
    const next = new Set<string>();
    for (const id of input) {
      if (typeof id !== 'string' || !plants.has(id) || next.has(id)) throw new Error('invalid or duplicate isolated alternate power plant');
      next.add(id);
    }
    this.isolatedAlternatePlants = next;
    this.latestPowerTopology = null;
    this.maintenanceTopology = null;
  }

  alternatePowerIsolationAt(x: number, y: number) {
    const plant = this.facilities.find(row => row.type === 'power' && row.x === x && row.y === y);
    if (!plant || !this.alternatePowerFeeders) return null;
    const isolated = this.isolatedAlternatePlants.has(plant.id);
    const alternateCount = Math.max(0, buildRoadComponentIndex(this.roads).adjacentComponents(x, y).length - 1);
    return { isolated, alternateCount };
  }

  setAlternatePowerIsolationAt(x: number, y: number, isolated: boolean): { ok: boolean; reason?: string } {
    const view = this.alternatePowerIsolationAt(x, y);
    if (!view || typeof isolated !== 'boolean') return { ok: false, reason: 'Select a live power station.' };
    if (view.isolated === isolated) return { ok: true };
    if (isolated && view.alternateCount === 0) return { ok: false, reason: 'This station has no alternate feeder frontage.' };
    const plant = this.facilities.find(row => row.type === 'power' && row.x === x && row.y === y);
    if (!plant) return { ok: false, reason: 'Select a live power station.' };
    if (isolated) this.isolatedAlternatePlants.add(plant.id);
    else this.isolatedAlternatePlants.delete(plant.id);
    this.latestPowerTopology = null;
    this.maintenanceTopology = null;
    return { ok: true };
  }

  private powerTopologyKey(): string {
    return `${this.roads.geometryRevision}:${this.facilityRevision}`;
  }

  powerBackupView(facilityId: string): number | null {
    if (this.latestPowerTopology !== this.powerTopologyKey()) return null;
    return this.latestPowerBackup.get(facilityId) ?? null;
  }

  get facilityRevision(): number { return this.facilityRevisionValue; }

  constructor(terrain: TerrainGrid, roads: RoadSystem, externallyOccupied: (x: number, y: number) => boolean = () => false) {
    this.terrain = terrain;
    this.roads = roads;
    this.externallyOccupied = externallyOccupied;
  }

  placeFacility(type: UtilityFacilityType, x: number, y: number, treasury: TreasurySystem): { ok: boolean; cost: number; reason?: string } {
    const definition = UTILITY_DEFINITIONS[type];
    if (this.nextId >= Number.MAX_SAFE_INTEGER) return { ok: false, cost: definition.constructionCost, reason: 'utility ID space exhausted' };
    if (!this.terrain.isBuildable(x, y)) return { ok: false, cost: definition.constructionCost, reason: 'unbuildable terrain' };
    if (this.roads.has(x, y)) return { ok: false, cost: definition.constructionCost, reason: 'road occupies cell' };
    if (this.externallyOccupied(x, y) || this.facilities.some((facility) => facility.x === x && facility.y === y)) return { ok: false, cost: definition.constructionCost, reason: 'cell occupied' };
    const components = buildRoadComponentIndex(this.roads);
    if (components.adjacentComponents(x, y).length === 0) return { ok: false, cost: definition.constructionCost, reason: 'road access required' };
    if (!treasury.tryDebit(definition.constructionCost, `Build ${type}`)) return { ok: false, cost: definition.constructionCost, reason: 'insufficient funds' };
    this.facilityRevisionValue++;
    this.facilities.push({ id: `utility:${this.nextId++}`, type, x, y });
    return { ok: true, cost: definition.constructionCost };
  }

  listFacilities(): UtilityFacility[] {
    return this.facilities.map((facility) => ({ ...facility }));
  }

  operatingCost(): number {
    return this.facilities.reduce((sum, facility) => sum + UTILITY_DEFINITIONS[facility.type].operatingCost, 0);
  }

  getNextId(): number {
    return this.nextId;
  }

  restore(facilities: readonly UtilityFacility[], nextId: number): void {
    if (!Number.isSafeInteger(nextId) || nextId < 1) throw new Error('invalid utility ID counter');
    const ids = new Set<string>();
    for (const facility of facilities) {
      if (ids.has(facility.id)) throw new Error('duplicate utility ID');
      ids.add(facility.id);
      const match = /^utility:([1-9]\d*)$/.exec(facility.id);
      if (match && (!Number.isSafeInteger(Number(match[1])) || Number(match[1]) >= nextId)) throw new Error('invalid utility ID counter');
    }
    this.facilityRevisionValue++;
    this.facilities.length = 0;
    this.facilities.push(...facilities.map((facility) => ({ ...facility })));
    this.isolatedAlternatePlants.clear();
    this.nextId = nextId;
  }

  evaluate(
    buildings: readonly Building[],
    temperatureAt?: (x: number, y: number) => number | undefined,
    alternatePowerFeeders = this.alternatePowerFeeders,
  ): UtilitySnapshot {
    const components = buildRoadComponentIndex(this.roads);
    const componentPower = new Map<number, number>();
    const componentWater = new Map<number, number>();
    const tick = this.maintenanceTick?.();
    const cycle = 2400;
    const window = 10;
    const powerPlants = this.facilities.filter(row => row.type === 'power');
    let offlineId: string | undefined;
    this.maintenanceRows.clear();
    this.maintenanceTopology = tick === undefined ? null : this.powerTopologyKey();
    if (tick !== undefined) {
      const facilities = powerPlants.map(plant => ({
        plant,
        grids: components.adjacentComponents(plant.x, plant.y),
      })).sort((a, b) => compareIds(a.plant.id, b.plant.id));
      for (const { plant, grids } of facilities) {
        const ordinal = /^utility:([1-9][0-9]*)$/.exec(plant.id)?.[1];
        const phase = ordinal === undefined ? null : ((Number(ordinal) - 1) % (cycle / window)) * window;
        const start = phase === null ? null : cycle + phase;
        const due = start !== null && tick >= start && (tick - start) % cycle < window;
        const covered = due && offlineId === undefined && grids.length > 0 &&
          facilities.some(other => other.plant.id !== plant.id && other.grids[0] === grids[0] &&
            (this.isolatedAlternatePlants.has(plant.id) || grids.length === 1 ||
              (!this.isolatedAlternatePlants.has(other.plant.id) && grids.every(grid => other.grids.includes(grid)))));
        if (covered) offlineId = plant.id;
        const status = grids.length === 0 ? 'disconnected' : covered ? 'offline' : due ? 'deferred' : 'online';
        const nextTick = start === null ? null : tick < start ? start : start + (Math.floor((tick - start) / cycle) + 1) * cycle;
        this.maintenanceRows.set(plant.id, { tick, status, nextTick, capacity: status === 'disconnected' || status === 'offline' ? 0 : UTILITY_DEFINITIONS.power.capacity });
      }
    }
    for (const facility of this.facilities) {
      if (facility.id === offlineId) continue;
      const component = components.adjacentComponent(facility.x, facility.y);
      if (component === undefined) continue;
      if (facility.type === 'power') componentPower.set(component, (componentPower.get(component) ?? 0) + UTILITY_DEFINITIONS.power.capacity);
      if (facility.type === 'water') componentWater.set(component, (componentWater.get(component) ?? 0) + UTILITY_DEFINITIONS.water.capacity);
    }

    const occupied = buildings.filter((building) => building.status === 'occupied');
    const powerAssignment = new Map<string, number>();
    const waterAssignment = new Map<string, number>();
    const powerDemandByComponent = new Map<number, number>();
    const waterDemandByComponent = new Map<number, number>();
    const adjustedPowerDemands = temperatureAt === undefined ? null : new Map<string, number>();
    let totalPowerDemand = 0;
    let totalWaterDemand = 0;
    for (const building of occupied) {
      const definition = definitionForBuilding(building);
      const additionalCooling = building.zone === 'industrial' ? 0 : buildingCoolingPowerDemand(building, temperatureAt?.(building.x, building.y));
      const powerDemand = definition.powerDemand + additionalCooling;
      if (additionalCooling > 0) adjustedPowerDemands?.set(building.id, powerDemand);
      totalPowerDemand += powerDemand;
      totalWaterDemand += definition.waterDemand;
      const candidates = components.adjacentComponents(building.x, building.y);
      const powerComponent = this.bestComponent(candidates, componentPower);
      const waterComponent = this.bestComponent(candidates, componentWater);
      if (powerComponent !== undefined) {
        powerAssignment.set(building.id, powerComponent);
        powerDemandByComponent.set(powerComponent, (powerDemandByComponent.get(powerComponent) ?? 0) + powerDemand);
      }
      if (waterComponent !== undefined) {
        waterAssignment.set(building.id, waterComponent);
        waterDemandByComponent.set(waterComponent, (waterDemandByComponent.get(waterComponent) ?? 0) + definition.waterDemand);
      }
    }

    // Compute spare/shortage from primary allocation *before* any import.
    // Imports never replenish donor budgets or connect road components.
    const suppliedByBackup = new Map<number, number>();
    const backupByFacility = new Map<string, number>();
    if (alternatePowerFeeders) {
      const spareByGrid = new Map<number, number>();
      const shortageByGrid = new Map<number, number>();
      for (const [grid, capacity] of componentPower) {
        spareByGrid.set(grid, Math.max(0, Math.round((capacity - (powerDemandByComponent.get(grid) ?? 0)) * 100)));
      }
      for (const [grid, demand] of powerDemandByComponent) {
        shortageByGrid.set(grid, Math.max(0, Math.round((demand - (componentPower.get(grid) ?? 0)) * 100)));
      }
      for (const facility of powerPlants.sort((a, b) => compareIds(a.id, b.id))) {
        if (facility.id === offlineId || this.isolatedAlternatePlants.has(facility.id)) { backupByFacility.set(facility.id, 0); continue; }
        const [primary, ...alternates] = components.adjacentComponents(facility.x, facility.y);
        let exported = 0;
        let spare = primary === undefined ? 0 : (spareByGrid.get(primary) ?? 0);
        const plantLimit = UTILITY_DEFINITIONS.power.capacity * 100;
        if (primary !== undefined) {
          for (const target of alternates) {
            const shortage = shortageByGrid.get(target) ?? 0;
            const transfer = Math.min(spare, shortage, plantLimit - exported);
            if (transfer <= 0) continue;
            shortageByGrid.set(target, shortage - transfer);
            suppliedByBackup.set(target, (suppliedByBackup.get(target) ?? 0) + transfer);
            spare -= transfer;
            exported += transfer;
          }
          spareByGrid.set(primary, spare);
        }
        backupByFacility.set(facility.id, exported / 100);
      }
    }
    this.latestPowerBackup = backupByFacility;
    this.latestPowerTopology = alternatePowerFeeders ? this.powerTopologyKey() : null;

    const perBuilding: Record<string, { power: number; water: number }> = {};
    let servedPower = 0;
    let servedWater = 0;
    for (const building of occupied) {
      const powerComponent = powerAssignment.get(building.id);
      const waterComponent = waterAssignment.get(building.id);
      const powerDemand = powerComponent === undefined ? 0 : powerDemandByComponent.get(powerComponent) ?? 0;
      const waterDemand = waterComponent === undefined ? 0 : waterDemandByComponent.get(waterComponent) ?? 0;
      const powerRatio = powerComponent === undefined ? 0 : powerDemand === 0 ? 1 : Math.min(1, ((componentPower.get(powerComponent) ?? 0) + (suppliedByBackup.get(powerComponent) ?? 0) / 100) / powerDemand);
      const waterRatio = waterComponent === undefined ? 0 : waterDemand === 0 ? 1 : Math.min(1, (componentWater.get(waterComponent) ?? 0) / waterDemand);
      perBuilding[building.id] = { power: powerRatio, water: waterRatio };
      const definition = definitionForBuilding(building);
      servedPower += (adjustedPowerDemands?.get(building.id) ?? definition.powerDemand) * powerRatio;
      servedWater += definition.waterDemand * waterRatio;
    }

    const productionPower = [...componentPower.values()].reduce((a, b) => a + b, 0);
    const productionWater = [...componentWater.values()].reduce((a, b) => a + b, 0);
    return {
      power: {
        production: productionPower,
        demand: totalPowerDemand,
        served: servedPower,
        unserved: Math.max(0, totalPowerDemand - servedPower),
        serviceRatio: totalPowerDemand === 0 ? 1 : servedPower / totalPowerDemand,
      },
      water: {
        production: productionWater,
        demand: totalWaterDemand,
        served: servedWater,
        unserved: Math.max(0, totalWaterDemand - servedWater),
        serviceRatio: totalWaterDemand === 0 ? 1 : servedWater / totalWaterDemand,
      },
      perBuilding,
    };
  }

  private bestComponent(candidates: readonly number[], capacity: ReadonlyMap<number, number>): number | undefined {
    return [...candidates].sort((a, b) => (capacity.get(b) ?? 0) - (capacity.get(a) ?? 0) || a - b)[0];
  }
}

export type WaterFacilityState = Readonly<{ facilityId: string; storageUnits: number }>;
export type WaterSupplySnapshot = Readonly<{ facilities: readonly WaterFacilityState[] }>;
export type WaterIntake = Readonly<{
  kind: 'lake' | 'river' | 'channel';
  x: number;
  y: number;
  liftMeters: number;
  sourceYieldUnits: number;
  pumpLimitUnits: number;
}>;
type WaterIntakeMap = Readonly<{ terrain: TerrainField; hydrology: HydrologyModel }>;

export type WaterFacilityPassRow = Readonly<{
  facilityId: string;
  connected: boolean;
  intake: WaterIntake | null;
  productionUnits: number;
  deliveredUnits: number;
  alternateDeliveredUnits: number;
  spilledUnits: number;
  storageUnits: number;
  zoneDemandUnits: number;
  zoneDeliveredUnits: number;
}>;
export type WaterSupplyPass = Readonly<{
  tick: number;
  perBuilding: Readonly<Record<string, Readonly<{
    demandUnits: number;
    deliveredUnits: number;
    alternateDeliveredUnits: number;
    ratio: number;
  }>>>;
  facilities: readonly WaterFacilityPassRow[];
  productionUnits: number;
  deliveredUnits: number;
  alternateDeliveredUnits: number;
  unservedUnits: number;
  spilledUnits: number;
}>;
export type WaterSupplyDiagnostics = Readonly<{ passes: number; componentIndexBuilds: number; lastPassTick: number | null }>;

function compareIds(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function assertSafeUnitCount(value: number, label: string): void {
  if (!Number.isSafeInteger(value) || value < 0) throw new Error(`${label} must be a non-negative safe integer: ${String(value)}`);
}

/** Largest-remainder apportionment in integers; sums exactly to totalUnits. */
export function apportionWaterUnits(
  entries: readonly Readonly<{ buildingId: string; demandUnits: number }>[],
  totalUnits: number,
): ReadonlyMap<string, number> {
  assertSafeUnitCount(totalUnits, 'water apportionment total');
  const seen = new Set<string>();
  let totalDemand = 0;
  for (const entry of entries) {
    if (!entry || typeof entry !== 'object' || typeof entry.buildingId !== 'string' || entry.buildingId.length === 0) {
      throw new Error('water apportionment entry must name a building');
    }
    if (seen.has(entry.buildingId)) throw new Error(`duplicate building in water apportionment: ${entry.buildingId}`);
    seen.add(entry.buildingId);
    assertSafeUnitCount(entry.demandUnits, `water demand for ${entry.buildingId}`);
    totalDemand += entry.demandUnits;
    if (!Number.isSafeInteger(totalDemand)) throw new Error('water apportionment demand total is not a safe integer');
  }
  if (totalUnits > totalDemand) throw new Error(`water apportionment total ${totalUnits} exceeds demand ${totalDemand}`);
  const result = new Map<string, number>(entries.map((entry) => [entry.buildingId, 0]));
  if (entries.length === 0 || totalDemand === 0) return result;
  const demandBig = BigInt(totalDemand);
  const remainders: Array<{ buildingId: string; remainder: bigint }> = [];
  let floorSum = 0;
  for (const entry of entries) {
    const numerator = BigInt(entry.demandUnits) * BigInt(totalUnits);
    const floor = Number(numerator / demandBig);
    result.set(entry.buildingId, floor);
    floorSum += floor;
    remainders.push({ buildingId: entry.buildingId, remainder: numerator % demandBig });
  }
  remainders.sort((a, b) => (a.remainder === b.remainder ? compareIds(a.buildingId, b.buildingId) : a.remainder > b.remainder ? -1 : 1));
  const leftover = totalUnits - floorSum;
  for (let i = 0; i < leftover; i++) {
    const target = remainders[i];
    if (!target) break;
    result.set(target.buildingId, (result.get(target.buildingId) ?? 0) + 1);
  }
  return result;
}

type WaterBackupDemand = Readonly<{
  buildingId: string;
  deficit: number;
  alternateComponents: readonly number[];
}>;

type WaterBackupEdge = { to: WaterBackupNode; remaining: number; reverseIndex: number };
type WaterBackupNode = { edges: WaterBackupEdge[]; level: number; cursor: number };

function allocateWaterBackup(
  demands: readonly WaterBackupDemand[],
  spareByZone: ReadonlyMap<number, number>,
): { byBuilding: Map<string, number>; byZone: Map<number, number> } {
  const byBuilding = new Map<string, number>();
  const byZone = new Map<number, number>();
  if (demands.length === 0) return { byBuilding, byZone };

  // Source → spare road components → unmet, directly adjacent buildings → sink.
  // Reverse residual edges only change a provisional backup choice; a
  // building cannot carry water to another building or alter primary service.
  const nodes: WaterBackupNode[] = [];
  function node(): WaterBackupNode {
    const created = { edges: [], level: -1, cursor: 0 };
    nodes.push(created);
    return created;
  }
  function connect(from: WaterBackupNode, to: WaterBackupNode, units: number): WaterBackupEdge {
    const edge = { to, remaining: units, reverseIndex: to.edges.length };
    to.edges.push({ to: from, remaining: 0, reverseIndex: from.edges.length });
    from.edges.push(edge);
    return edge;
  }

  const source = node();
  const sink = node();
  const zoneEdges = new Map<number, { units: number; edge: WaterBackupEdge }>();
  const buildingEdges = new Map<string, { units: number; edge: WaterBackupEdge }>();
  const zones = new Map<number, WaterBackupNode>();
  // Inputs are stable: occupied building IDs are sorted and adjacent
  // component IDs enumerate the row-major road topology.
  for (const component of [...new Set(demands.flatMap(({ alternateComponents }) => alternateComponents))].sort((a, b) => a - b)) {
    const zone = node();
    const units = spareByZone.get(component) ?? 0;
    zones.set(component, zone);
    zoneEdges.set(component, { units, edge: connect(source, zone, units) });
  }
  for (const { buildingId, deficit: units, alternateComponents } of demands) {
    const consumer = node();
    buildingEdges.set(buildingId, { units, edge: connect(consumer, sink, units) });
    for (const component of alternateComponents) {
      const zone = zones.get(component);
      if (zone) connect(zone, consumer, units);
    }
  }

  // Integer Dinic flow, using an explicit path stack so a long chain of
  // alternative frontage choices cannot overflow the JS call stack.
  for (;;) {
    for (const entry of nodes) {
      entry.level = -1;
      entry.cursor = 0;
    }
    source.level = 0;
    const frontier = [source];
    for (const from of frontier) {
      for (const edge of from.edges) {
        if (edge.remaining <= 0 || edge.to.level >= 0) continue;
        edge.to.level = from.level + 1;
        frontier.push(edge.to);
      }
    }
    if (sink.level < 0) break;
    for (;;) {
      const path: { from: WaterBackupNode; edge: WaterBackupEdge }[] = [];
      let position = source;
      while (position !== sink) {
        const edge = position.edges[position.cursor];
        if (!edge) {
          const previous = path.pop();
          if (!previous) break;
          position = previous.from;
          position.cursor++;
        } else if (edge.remaining > 0 && edge.to.level === position.level + 1) {
          path.push({ from: position, edge });
          position = edge.to;
        } else {
          position.cursor++;
        }
      }
      if (position !== sink) break;
      const allocated = path.reduce((units, { edge }) => Math.min(units, edge.remaining), Number.MAX_SAFE_INTEGER);
      for (const { edge } of path) {
        const reverse = edge.to.edges[edge.reverseIndex];
        if (!reverse) throw new Error('missing reverse water backup edge');
        edge.remaining -= allocated;
        reverse.remaining += allocated;
      }
    }
  }
  for (const [id, { units, edge }] of buildingEdges) byBuilding.set(id, units - edge.remaining);
  for (const [id, { units, edge }] of zoneEdges) byZone.set(id, units - edge.remaining);
  return { byBuilding, byZone };
}

export class WaterSupplySystem {
  private readonly roads: RoadSystem;
  private readonly utilities: UtilitySystem;
  private storage = new Map<string, number>();
  private cacheKey: string | null = null;
  private cachedIndex: RoadComponentIndex | null = null;
  private componentIndexBuildsValue = 0;
  private passesValue = 0;
  private lastPassValue: WaterSupplyPass | null = null;
  private lastPassTickValue: number | null = null;
  private meterTopology: string | null = null;

  private readonly intakeMap: WaterIntakeMap | undefined;
  private channelCells: ReadonlySet<number>;
  private channelStateIdentity: object | null;

  constructor(roads: RoadSystem, utilities: UtilitySystem, intakeMap?: WaterIntakeMap) {
    this.roads = roads;
    this.utilities = utilities;
    this.intakeMap = intakeMap;
    this.channelStateIdentity = intakeMap?.hydrology.stateIdentity ?? null;
    this.channelCells = new Set(intakeMap?.hydrology.channels().flatMap((channel) => [channel.fromIndex, channel.toIndex]));
  }

  /** Existing map data only. Permanent freshwater outranks intermittent
   * channels; within a class prefer the strongest workable nearby intake. */
  intakeAt(x: number, y: number): WaterIntake | null {
    const map = this.intakeMap;
    if (!map || !map.terrain.inBounds(x, y)) return null;
    if (this.channelStateIdentity !== map.hydrology.stateIdentity) {
      this.channelCells = new Set(map.hydrology.channels().flatMap(channel => [channel.fromIndex, channel.toIndex]));
      this.channelStateIdentity = map.hydrology.stateIdentity;
    }
    const site = map.terrain.getPhysical(x, y);
    const { reachCells, ratedLiftMeters, shutoffLiftMeters, yieldPerRootCatchmentCell } = WATER_INTAKE_RULES;
    const rated = UTILITY_DEFINITIONS.water.capacity;
    let best: WaterIntake | null = null;
    let bestPriority = 0;
    let bestYield = -1;
    let bestDistance = Infinity;
    for (let sy = y - reachCells; sy <= y + reachCells; sy++) {
      for (let sx = x - reachCells; sx <= x + reachCells; sx++) {
        const distance = Math.abs(sx - x) + Math.abs(sy - y);
        if (distance === 0 || distance > reachCells || !map.terrain.inBounds(sx, sy)) continue;
        const source = map.terrain.getPhysical(sx, sy);
        if (source.surfaceWater === 'coast') continue;
        const permanent = source.surfaceWater === 'lake' || source.surfaceWater === 'river';
        const kind = permanent ? source.surfaceWater
          : this.channelCells.has(sy * map.terrain.width + sx) ? 'channel' : null;
        if (!kind) continue;
        const priority = permanent ? 2 : 1;
        const liftMeters = Math.max(0, site.elevationMeters - source.elevationMeters);
        if (!Number.isFinite(liftMeters)) continue;
        const attenuation = Math.min(1, Math.max(0, (shutoffLiftMeters - liftMeters) / (shutoffLiftMeters - ratedLiftMeters)));
        const pumpLimitUnits = Math.floor(rated * attenuation);
        const catchmentCells = Math.max(0, map.hydrology.sampleAt(sx, sy).flowAccumulation);
        const sourceYieldUnits = Math.min(rated, Math.floor(yieldPerRootCatchmentCell * Math.sqrt(catchmentCells)));
        const yieldUnits = Math.min(pumpLimitUnits, sourceYieldUnits);
        if (priority < bestPriority || (priority === bestPriority
          && (yieldUnits < bestYield || (yieldUnits === bestYield && distance >= bestDistance)))) continue;
        // Row-major iteration resolves otherwise equal choices deterministically.
        best = Object.freeze({ kind, x: sx, y: sy, liftMeters, sourceYieldUnits, pumpLimitUnits });
        bestPriority = priority;
        bestYield = yieldUnits;
        bestDistance = distance;
      }
    }
    return best;
  }

  private waterFacilities(): UtilityFacility[] {
    return this.utilities.listFacilities()
      .filter((facility) => facility.type === 'water')
      .sort((a, b) => compareIds(a.id, b.id));
  }

  private componentIndex(): RoadComponentIndex {
    const key = this.topologyKey();
    if (this.cachedIndex === null || this.cacheKey !== key) {
      this.cachedIndex = buildRoadComponentIndex(this.roads);
      this.cacheKey = key;
      this.componentIndexBuildsValue++;
    }
    return this.cachedIndex;
  }

  private topologyKey(): string {
    return `${this.roads.geometryRevision}:${this.utilities.facilityRevision}`;
  }

  /** Property deliveries measured by the last completed pass, never a preview. */
  meterView(buildingId: string) {
    const pass = this.lastPassValue;
    if (
      !pass ||
      this.meterTopology !== this.topologyKey() ||
      !Object.hasOwn(pass.perBuilding, buildingId)
    )
      return null;
    const reading = pass.perBuilding[buildingId];
    if (!reading) return null;
    const { demandUnits, deliveredUnits, alternateDeliveredUnits } = reading;
    return Object.freeze({
      tick: pass.tick,
      demandUnits,
      deliveredUnits,
      alternateDeliveredUnits,
      primaryDeliveredUnits: deliveredUnits - alternateDeliveredUnits,
      unmetUnits: demandUnits - deliveredUnits,
    });
  }

  advance(tick: number, buildings: readonly Building[]): WaterSupplyPass {
    const pass = this.preview(tick, buildings);
    this.storage = new Map(pass.facilities.map((row) => [row.facilityId, row.storageUnits]));
    this.lastPassValue = pass;
    this.meterTopology = this.topologyKey();
    this.lastPassTickValue = tick;
    this.passesValue++;
    return pass;
  }

  /** Derive today's allocation from current authorized storage without consuming reserves. */
  preview(tick: number, buildings: readonly Building[]): WaterSupplyPass {
    assertSafeUnitCount(tick, 'water supply tick');
    const facilities = this.waterFacilities();
    const index = this.componentIndex();
    const capacity = UTILITY_DEFINITIONS.water.capacity;
    const storageCapacity = WATER_SUPPLY_RULES.storageCapacityPerFacility;

    const occupied = buildings.filter((building) => building.status === 'occupied')
      .sort((a, b) => compareIds(a.id, b.id));
    const seenBuildings = new Set<string>();
    for (const building of occupied) {
      if (seenBuildings.has(building.id)) throw new Error(`duplicate occupied building in water pass: ${building.id}`);
      seenBuildings.add(building.id);
      assertSafeUnitCount(definitionForBuilding(building).waterDemand, `water demand for ${building.id}`);
    }

    const componentProduction = new Map<number, number>();
    const spareByZone = new Map<number, number>();
    const intakeRemaining = new Map<string, number>();
    // Facilities are in stable ID order. One mapped intake cell has one
    // production budget, even when tapped from separate distribution zones.
    const facilityPlans = facilities.map((facility) => {
      const component = index.adjacentComponent(facility.x, facility.y);
      const intake = this.intakeAt(facility.x, facility.y);
      if (component === undefined) return { facility, component, intake, productionUnits: 0 };
      let productionUnits = capacity;
      if (intake) {
        const key = cellKey(intake.x, intake.y);
        const remaining = intakeRemaining.get(key) ?? intake.sourceYieldUnits;
        productionUnits = Math.min(remaining, intake.pumpLimitUnits);
        intakeRemaining.set(key, remaining - productionUnits);
      }
      componentProduction.set(component, (componentProduction.get(component) ?? 0) + productionUnits);
      spareByZone.set(component, (spareByZone.get(component) ?? 0) + this.storageOf(facility.id) + productionUnits);
      return { facility, component, intake, productionUnits };
    });

    const assignment = new Map<string, number>();
    const alternateFrontages = new Map<string, { demand: number; components: readonly number[] }>();
    const zoneEntries = new Map<number, Array<{ buildingId: string; demandUnits: number }>>();
    const zoneDemandTotals = new Map<number, number>();
    let totalDemand = 0;
    for (const building of occupied) {
      const demand = definitionForBuilding(building).waterDemand;
      totalDemand += demand;
      const candidates = index.adjacentComponents(building.x, building.y);
      const best = candidates.length === 0
        ? undefined
        : [...candidates].sort((a, b) => (componentProduction.get(b) ?? 0) - (componentProduction.get(a) ?? 0) || a - b)[0];
      if (best !== undefined) {
        assignment.set(building.id, best);
        if (candidates.length > 1) {
          alternateFrontages.set(building.id, { demand, components: candidates.filter((component) => component !== best) });
        }
        const entries = zoneEntries.get(best) ?? [];
        entries.push({ buildingId: building.id, demandUnits: demand });
        zoneEntries.set(best, entries);
        zoneDemandTotals.set(best, (zoneDemandTotals.get(best) ?? 0) + demand);
      }
    }

    const deliveredByBuilding = new Map<string, number>();
    const zoneDelivered = new Map<number, number>();
    let totalPrimaryDelivered = 0;
    for (const component of [...zoneEntries.keys()].sort((a, b) => a - b)) {
      const entries = zoneEntries.get(component) ?? [];
      const zoneDemand = zoneDemandTotals.get(component) ?? 0;
      const available = spareByZone.get(component) ?? 0;
      const deliveredTotal = Math.min(zoneDemand, available);
      totalPrimaryDelivered += deliveredTotal;
      if (available > 0) spareByZone.set(component, available - deliveredTotal);
      zoneDelivered.set(component, deliveredTotal);
      for (const [buildingId, units] of apportionWaterUnits(entries, deliveredTotal)) deliveredByBuilding.set(buildingId, units);
    }

    const backupDemands: WaterBackupDemand[] = [];
    // The usual fully served or exclusively single-fronted city never
    // constructs a flow graph. Missing/fully used components add no edges.
    if (alternateFrontages.size > 0 && totalPrimaryDelivered < totalDemand && [...spareByZone.values()].some((units) => units > 0)) {
      for (const [buildingId, { demand, components }] of alternateFrontages) {
        const deficit = demand - (deliveredByBuilding.get(buildingId) ?? 0);
        if (deficit <= 0) continue;
        const alternateComponents = components.filter((component) => (spareByZone.get(component) ?? 0) > 0);
        if (alternateComponents.length > 0) backupDemands.push({ buildingId, deficit, alternateComponents });
      }
    }
    const backup = allocateWaterBackup(backupDemands, spareByZone);
    const remainingByZone = new Map(zoneDelivered);
    const remainingBackupByZone = new Map(backup.byZone);
    const rows: WaterFacilityPassRow[] = [];
    for (const { facility, component, intake, productionUnits } of facilityPlans) {
      const storageBefore = this.storageOf(facility.id);
      if (component === undefined) {
        rows.push(Object.freeze({
          facilityId: facility.id, connected: false, intake, productionUnits: 0, deliveredUnits: 0, alternateDeliveredUnits: 0, spilledUnits: 0,
          storageUnits: storageBefore, zoneDemandUnits: 0, zoneDeliveredUnits: 0,
        }));
        continue;
      }
      const available = storageBefore + productionUnits;
      const remaining = remainingByZone.get(component) ?? 0;
      const drawn = Math.min(available, remaining);
      remainingByZone.set(component, remaining - drawn);
      const remainingBackup = remainingBackupByZone.get(component) ?? 0;
      const alternateDeliveredUnits = Math.min(available - drawn, remainingBackup);
      remainingBackupByZone.set(component, remainingBackup - alternateDeliveredUnits);
      const beforeCap = available - drawn - alternateDeliveredUnits;
      const storageAfter = Math.min(storageCapacity, beforeCap);
      const spilled = beforeCap - storageAfter;
      rows.push(Object.freeze({
        facilityId: facility.id, connected: true, intake, productionUnits, deliveredUnits: drawn + alternateDeliveredUnits,
        alternateDeliveredUnits, spilledUnits: spilled, storageUnits: storageAfter, zoneDemandUnits: zoneDemandTotals.get(component) ?? 0,
        zoneDeliveredUnits: zoneDelivered.get(component) ?? 0,
      }));
    }

    const perBuilding: Record<string, WaterSupplyPass['perBuilding'][string]> = {};
    let deliveredTotal = 0;
    let alternateDeliveredTotal = 0;
    for (const building of occupied) {
      const demand = definitionForBuilding(building).waterDemand;
      const alternateDeliveredUnits = backup.byBuilding.get(building.id) ?? 0;
      const delivered = (deliveredByBuilding.get(building.id) ?? 0) + alternateDeliveredUnits;
      deliveredTotal += delivered;
      alternateDeliveredTotal += alternateDeliveredUnits;
      const assigned = assignment.has(building.id);
      perBuilding[building.id] = Object.freeze({
        demandUnits: demand,
        deliveredUnits: delivered,
        alternateDeliveredUnits,
        ratio: assigned ? (demand === 0 ? 1 : delivered / demand) : 0,
      });
    }

    return Object.freeze({
      tick,
      perBuilding: Object.freeze(perBuilding),
      facilities: Object.freeze(rows),
      productionUnits: rows.reduce((sum, row) => sum + row.productionUnits, 0),
      deliveredUnits: deliveredTotal,
      alternateDeliveredUnits: alternateDeliveredTotal,
      unservedUnits: Math.max(0, totalDemand - deliveredTotal),
      spilledUnits: rows.reduce((sum, row) => sum + row.spilledUnits, 0),
    });
  }

  /** Stored level, or the full starting level for a facility no pass has synced yet. Pure read: never writes the map. */
  private storageOf(facilityId: string): number {
    return this.storage.get(facilityId) ?? WATER_SUPPLY_RULES.storageCapacityPerFacility;
  }

  /**
   * Pure read: derives records from the current facility list without
   * seeding or pruning the authoritative map. Only `advance` and `restore`
   * commit changes to storage, so reads on
   * the Inspector/invariant/serialize paths cannot mutate stored levels.
   */
  snapshot(): WaterSupplySnapshot {
    const facilities = this.waterFacilities();
    return Object.freeze({
      facilities: Object.freeze(facilities.map((facility) => Object.freeze({
        facilityId: facility.id,
        storageUnits: this.storageOf(facility.id),
      }))),
    });
  }

  restore(snapshot: WaterSupplySnapshot, facilities: readonly UtilityFacility[]): void {
    const input = snapshot as unknown;
    if (!input || typeof input !== 'object' || Array.isArray(input)) throw new Error('invalid water supply snapshot');
    const rawFacilities = (input as { facilities?: unknown }).facilities;
    if (!Array.isArray(rawFacilities)) throw new Error('invalid water supply snapshot: facilities must be an array');
    const waterIds = new Set(facilities.filter((facility) => facility.type === 'water').map((facility) => facility.id));
    const replacement = new Map<string, number>();
    for (const entry of rawFacilities as unknown[]) {
      if (!entry || typeof entry !== 'object' || Array.isArray(entry)) throw new Error('invalid water supply facility record');
      const record = entry as { facilityId?: unknown; storageUnits?: unknown };
      if (typeof record.facilityId !== 'string' || !waterIds.has(record.facilityId)) {
        throw new Error(`water supply record references unknown water facility: ${String(record.facilityId)}`);
      }
      if (replacement.has(record.facilityId)) throw new Error(`duplicate water supply record for facility: ${record.facilityId}`);
      if (typeof record.storageUnits !== 'number' || !Number.isSafeInteger(record.storageUnits)
        || record.storageUnits < 0 || record.storageUnits > WATER_SUPPLY_RULES.storageCapacityPerFacility) {
        throw new Error(`invalid water storage for facility ${record.facilityId}: ${String(record.storageUnits)}`);
      }
      replacement.set(record.facilityId, record.storageUnits);
    }
    // Coverage must be exact: a payload that omits a placed water facility
    // would otherwise reseed it full on the next sync and silently forgive
    // a drained reservoir. Migration seeds full storage by not calling
    // restore at all (pre-V26 envelopes), never by omitting records here.
    for (const facilityId of [...waterIds].sort(compareIds)) {
      if (!replacement.has(facilityId)) throw new Error(`water supply missing record for facility: ${facilityId}`);
    }
    this.storage = replacement;
    this.lastPassValue = null;
    this.meterTopology = null;
    this.lastPassTickValue = null;
  }

  facilityView(facilityId: string): WaterFacilityPassRow | null {
    const facility = this.waterFacilities().find((candidate) => candidate.id === facilityId);
    if (!facility) return null;
    const storageUnits = this.storageOf(facilityId);
    const row = this.lastPassValue?.facilities.find((candidate) => candidate.facilityId === facilityId);
    if (row) return Object.freeze({ ...row, storageUnits });
    return Object.freeze({
      facilityId, connected: CARDINAL.some(([dx, dy]) => this.roads.has(facility.x + dx, facility.y + dy)),
      intake: this.intakeAt(facility.x, facility.y),
      productionUnits: 0, deliveredUnits: 0, alternateDeliveredUnits: 0, spilledUnits: 0,
      storageUnits, zoneDemandUnits: 0, zoneDeliveredUnits: 0,
    });
  }

  lastPass(): WaterSupplyPass | null {
    return this.lastPassValue;
  }

  /** Read only the completed allocation; the facility preview can be synthetic. */
  sourceAllocationView(facilityId: string) {
    const pass = this.lastPassValue;
    if (
      !pass ||
      !this.waterFacilities().some((facility) => facility.id === facilityId)
    )
      return null;
    const index = pass.facilities.findIndex(
      (candidate) => candidate.facilityId === facilityId,
    );
    const row = pass.facilities[index];
    if (!row) return null;
    const base = {
      tick: pass.tick,
      connected: row.connected,
      productionUnits: row.productionUnits,
    };
    const intake = row.intake;
    if (!intake) return Object.freeze({ ...base, kind: "unmapped" as const });
    let usedUnits = 0;
    let priorUnits = 0;
    let connectedPumps = 0;
    for (const [order, peer] of pass.facilities.entries()) {
      if (
        !peer.connected ||
        peer.intake?.x !== intake.x ||
        peer.intake.y !== intake.y
      )
        continue;
      usedUnits += peer.productionUnits;
      connectedPumps++;
      if (order < index) priorUnits += peer.productionUnits;
    }
    const capUnits = intake.sourceYieldUnits;
    const availableBeforeUnits = capUnits - priorUnits;
    return Object.freeze({
      ...base,
      kind: "mapped" as const,
      source: intake.kind,
      capUnits,
      usedUnits,
      remainingUnits: capUnits - usedUnits,
      availableBeforeUnits,
      connectedPumps,
      pumpLimitUnits: intake.pumpLimitUnits,
      sourceLimited:
        row.connected && availableBeforeUnits < intake.pumpLimitUnits,
      liftDerated:
        row.connected &&
        intake.pumpLimitUnits < UTILITY_DEFINITIONS.water.capacity,
    });
  }

  diagnostics(): WaterSupplyDiagnostics {
    return Object.freeze({
      passes: this.passesValue,
      componentIndexBuilds: this.componentIndexBuildsValue,
      lastPassTick: this.lastPassTickValue,
    });
  }
}

/**
 * Pure kernel-invariant check over public snapshots only; throws on any
 * conservation or coverage violation. Rows for facilities placed after the
 * last pass are absent from `lastPass` by construction and are not required;
 * snapshot records, by contrast, must exactly cover placed water facilities.
 *
 * Same-tick assumption: each row's `storageUnits` is pinned to the snapshot
 * record for that facility. That is sound only because the registration
 * check runs in the same tick immediately after the `water-supply` system
 * (kernel invariants run after systems each tick at the aligned 10-tick
 * cadence), so the pass is the last writer of storage. Facilities placed
 * between the pass and the check have no row (allowed subset above) and
 * derive a full snapshot record; a row naming a facility removed since the
 * pass is reported as a missing facility instead of pinning stale storage.
 */
export function validateWaterSupply(input: Readonly<{
  facilities: readonly UtilityFacility[];
  snapshot: WaterSupplySnapshot;
  lastPass: WaterSupplyPass | null;
}>): void {
  const storageCapacity = WATER_SUPPLY_RULES.storageCapacityPerFacility;
  const productionCapacity = UTILITY_DEFINITIONS.water.capacity;
  const waterIds = new Set(input.facilities.filter((facility) => facility.type === 'water').map((facility) => facility.id));

  const storageByFacility = new Map<string, number>();
  for (const record of input.snapshot.facilities) {
    if (!waterIds.has(record.facilityId)) throw new Error(`water supply record references missing facility: ${record.facilityId}`);
    if (storageByFacility.has(record.facilityId)) throw new Error(`duplicate water supply record for facility: ${record.facilityId}`);
    if (!Number.isSafeInteger(record.storageUnits) || record.storageUnits < 0 || record.storageUnits > storageCapacity) {
      throw new Error(`water supply storage out of bounds for facility ${record.facilityId}: ${String(record.storageUnits)}`);
    }
    storageByFacility.set(record.facilityId, record.storageUnits);
  }
  for (const facilityId of waterIds) {
    if (!storageByFacility.has(facilityId)) throw new Error(`water supply missing record for facility: ${facilityId}`);
  }

  const pass = input.lastPass;
  if (pass === null) return;
  assertSafeUnitCount(pass.tick, 'water pass tick');
  assertSafeUnitCount(pass.productionUnits, 'water pass production');
  assertSafeUnitCount(pass.deliveredUnits, 'water pass delivered');
  assertSafeUnitCount(pass.alternateDeliveredUnits, 'water pass alternate delivery');
  assertSafeUnitCount(pass.unservedUnits, 'water pass unserved');
  assertSafeUnitCount(pass.spilledUnits, 'water pass spilled');

  let demandTotal = 0;
  let buildingDeliveredTotal = 0;
  let buildingAlternateTotal = 0;
  for (const [buildingId, row] of Object.entries(pass.perBuilding)) {
    assertSafeUnitCount(row.demandUnits, `water pass demand for ${buildingId}`);
    assertSafeUnitCount(row.deliveredUnits, `water pass delivered for ${buildingId}`);
    assertSafeUnitCount(row.alternateDeliveredUnits, `water pass alternate delivery for ${buildingId}`);
    if (row.alternateDeliveredUnits > row.deliveredUnits) throw new Error(`alternate water exceeds delivery for building ${buildingId}`);
    if (row.deliveredUnits > row.demandUnits) throw new Error(`water delivered exceeds demand for building ${buildingId}`);
    if (row.demandUnits === 0 && row.deliveredUnits !== 0) throw new Error(`water delivered to zero-demand building ${buildingId}`);
    const expectedRatio = row.demandUnits === 0 ? 1 : row.deliveredUnits / row.demandUnits;
    if (!Number.isFinite(row.ratio) || Math.abs(row.ratio - expectedRatio) > 1e-9) {
      // A zero-demand building may legitimately carry ratio 0 when unconnected.
      if (!(row.demandUnits === 0 && row.ratio === 0)) throw new Error(`water ratio inconsistent for building ${buildingId}`);
    }
    demandTotal += row.demandUnits;
    buildingDeliveredTotal += row.deliveredUnits;
    buildingAlternateTotal += row.alternateDeliveredUnits;
  }
  if (buildingAlternateTotal !== pass.alternateDeliveredUnits) {
    throw new Error('water pass building alternate delivery does not reconcile');
  }
  if (buildingDeliveredTotal !== pass.deliveredUnits) {
    throw new Error(`water pass building delivered ${buildingDeliveredTotal} does not match pass total ${pass.deliveredUnits}`);
  }
  if (demandTotal - buildingDeliveredTotal !== pass.unservedUnits) {
    throw new Error('water pass unserved does not reconcile with building demand and delivery');
  }

  const seenRows = new Set<string>();
  let rowProduction = 0;
  let rowDelivered = 0;
  let rowAlternate = 0;
  let rowSpilled = 0;
  let derivedStorageBefore = 0;
  let storageAfterTotal = 0;
  let anyZoneDelivered = false;
  const intakeBudgets = new Map<string, { cap: number; remaining: number }>();
  for (const row of [...pass.facilities].sort((a, b) => compareIds(a.facilityId, b.facilityId))) {
    if (!waterIds.has(row.facilityId)) throw new Error(`water pass row references missing facility: ${row.facilityId}`);
    if (seenRows.has(row.facilityId)) throw new Error(`duplicate water pass row for facility: ${row.facilityId}`);
    seenRows.add(row.facilityId);
    for (const [label, value] of [
      ['production', row.productionUnits], ['delivered', row.deliveredUnits], ['alternate delivery', row.alternateDeliveredUnits],
      ['spilled', row.spilledUnits], ['storage', row.storageUnits], ['zone demand', row.zoneDemandUnits], ['zone delivered', row.zoneDeliveredUnits],
    ] as const) {
      assertSafeUnitCount(value, `water pass ${label} for ${row.facilityId}`);
    }
    let expectedProduction = row.connected ? productionCapacity : 0;
    if (row.intake) {
      const { x, y, sourceYieldUnits, pumpLimitUnits } = row.intake;
      assertSafeUnitCount(x, 'water intake x');
      assertSafeUnitCount(y, 'water intake y');
      assertSafeUnitCount(sourceYieldUnits, 'water intake source yield');
      assertSafeUnitCount(pumpLimitUnits, 'water intake pump limit');
      if (sourceYieldUnits > productionCapacity || pumpLimitUnits > productionCapacity) {
        throw new Error(`water intake exceeds rated output for ${row.facilityId}`);
      }
      if (row.connected) {
        const key = cellKey(x, y);
        const budget = intakeBudgets.get(key) ?? { cap: sourceYieldUnits, remaining: sourceYieldUnits };
        if (budget.cap !== sourceYieldUnits) throw new Error(`inconsistent intake budget for ${key}`);
        expectedProduction = Math.min(budget.remaining, pumpLimitUnits);
        intakeBudgets.set(key, { cap: budget.cap, remaining: budget.remaining - expectedProduction });
      }
    }
    if (!row.connected && (row.deliveredUnits > 0 || row.zoneDemandUnits > 0 || row.zoneDeliveredUnits > 0 || row.spilledUnits > 0)) {
      throw new Error(`water zone delivered from non-producing facility ${row.facilityId}`);
    }
    if (row.productionUnits !== expectedProduction) {
      if (!row.intake && row.productionUnits === 0 && row.deliveredUnits > 0) {
        throw new Error(`water zone delivered from non-producing facility ${row.facilityId}`);
      }
      throw new Error(`water pass production does not match intake budget for ${row.facilityId}`);
    }
    if (row.storageUnits > storageCapacity) throw new Error(`water pass storage above capacity for ${row.facilityId}`);
    if (storageByFacility.get(row.facilityId) !== row.storageUnits) {
      throw new Error(`water pass storage does not match snapshot for facility ${row.facilityId}`);
    }
    if (row.alternateDeliveredUnits > row.deliveredUnits) throw new Error(`alternate water exceeds delivery for facility ${row.facilityId}`);
    if (row.zoneDeliveredUnits > row.zoneDemandUnits) throw new Error(`water zone delivered exceeds zone demand for ${row.facilityId}`);
    if (row.zoneDeliveredUnits > 0 || row.alternateDeliveredUnits > 0) {
      anyZoneDelivered = true;
    }
    const before = row.deliveredUnits + row.storageUnits + row.spilledUnits - row.productionUnits;
    if (!Number.isSafeInteger(before) || before < 0 || before > storageCapacity) {
      throw new Error(`water pass does not conserve for facility ${row.facilityId}`);
    }
    if (row.spilledUnits > 0 && row.storageUnits !== storageCapacity) {
      throw new Error(`water pass spilled with non-full storage for facility ${row.facilityId}`);
    }
    derivedStorageBefore += before;
    storageAfterTotal += row.storageUnits;
    rowProduction += row.productionUnits;
    rowDelivered += row.deliveredUnits;
    rowAlternate += row.alternateDeliveredUnits;
    rowSpilled += row.spilledUnits;
  }
  if (buildingDeliveredTotal > 0 && !anyZoneDelivered) {
    throw new Error('water delivered to a building with no supplying zone');
  }
  if (rowAlternate !== pass.alternateDeliveredUnits) throw new Error('water pass facility alternate delivery does not reconcile');
  if (rowProduction !== pass.productionUnits || rowDelivered !== pass.deliveredUnits || rowSpilled !== pass.spilledUnits) {
    throw new Error('water pass totals do not match facility rows');
  }
  const deltaStorage = storageAfterTotal - derivedStorageBefore;
  if (pass.productionUnits !== pass.deliveredUnits + deltaStorage + pass.spilledUnits) {
    throw new Error('water pass totals do not conserve');
  }
}

export type WastewaterFacilityState = Readonly<{ facilityId: string; pendingUnits: number }>;
export type WastewaterSnapshot = Readonly<{ facilities: readonly WastewaterFacilityState[] }>;
export type WastewaterFacilityPassRow = Readonly<{
  facilityId: string;
  collectedUnits: number;
  treatedUnits: number;
  dischargedUnits: number;
  pendingUnits: number;
  zoneInflowUnits: number;
  zoneCollectedUnits: number;
  zoneTreatedUnits: number;
}>;
export type WastewaterPass = Readonly<{
  tick: number;
  perBuilding: Readonly<Record<string, Readonly<{
    deliveredWaterUnits: number;
    inflowUnits: number;
    collectedUnits: number;
    treatedUnits: number;
  }>>>;
  facilities: readonly WastewaterFacilityPassRow[];
  inflowUnits: number;
  collectedUnits: number;
  treatedUnits: number;
  dischargedUnits: number;
  untreatedDischargeUnits: number;
  uncollectedUnits: number;
  pendingUnits: number;
}>;
export type WastewaterDiagnostics = Readonly<{ passes: number; componentIndexBuilds: number; lastPassTick: number | null }>;

/** Return flow from delivered water: floor(delivered * 4 / 5), in integers. */
function wastewaterReturnFlow(deliveredUnits: number): number {
  return Number(
    (BigInt(deliveredUnits) * BigInt(WASTEWATER_RULES.returnNumerator))
    / BigInt(WASTEWATER_RULES.returnDenominator),
  );
}

export class WastewaterSystem {
  private readonly roads: RoadSystem;
  private readonly utilities: UtilitySystem;
  private pending = new Map<string, number>();
  private cacheKey: string | null = null;
  private cachedIndex: RoadComponentIndex | null = null;
  private componentIndexBuildsValue = 0;
  private passesValue = 0;
  private lastPassValue: WastewaterPass | null = null;
  private lastPassTickValue: number | null = null;

  constructor(roads: RoadSystem, utilities: UtilitySystem) {
    this.roads = roads;
    this.utilities = utilities;
  }

  private waterFacilities(): UtilityFacility[] {
    return this.utilities.listFacilities()
      .filter((facility) => facility.type === 'water')
      .sort((a, b) => compareIds(a.id, b.id));
  }

  private componentIndex(): RoadComponentIndex {
    const key = `${this.roads.geometryRevision}:${this.utilities.facilityRevision}`;
    if (this.cachedIndex === null || this.cacheKey !== key) {
      this.cachedIndex = buildRoadComponentIndex(this.roads);
      this.cacheKey = key;
      this.componentIndexBuildsValue++;
    }
    return this.cachedIndex;
  }

  advance(tick: number, buildings: readonly Building[], waterPass: WaterSupplyPass | null): WastewaterPass {
    assertSafeUnitCount(tick, 'wastewater tick');
    // Stale-pass guard: the only legal passes are none (fresh core, just
    // after a load/rollback cleared the water pass — zero inflow) or the
    // water pass from this same tick. Anything else is a caller error and
    // throws before any state is touched.
    if (waterPass !== null) {
      assertSafeUnitCount(waterPass.tick, 'wastewater water pass tick');
      if (waterPass.tick !== tick) {
        throw new Error(`stale water pass for wastewater pass at tick ${tick}: water pass tick ${waterPass.tick}`);
      }
    }
    const facilities = this.waterFacilities();
    // Atomic advance: new queues are computed into a local map (seeded from
    // the stored levels, empty for facilities no pass has synced yet, and
    // pruning facilities that no longer exist) and committed only after
    // the whole pass has been built, so a throw anywhere above leaves
    // queues, lastPass and the pass counter unchanged.
    const nextPending = new Map<string, number>(
      facilities.map((facility) => [facility.id, this.pending.get(facility.id) ?? 0] as const),
    );
    const index = this.componentIndex();
    const treatmentCapacity = UTILITY_DEFINITIONS.water.capacity;
    const queueCapacity = WASTEWATER_RULES.queueCapacityPerFacility;

    const occupied = buildings.filter((building) => building.status === 'occupied')
      .sort((a, b) => compareIds(a.id, b.id));
    const seenBuildings = new Set<string>();
    for (const building of occupied) {
      if (seenBuildings.has(building.id)) throw new Error(`duplicate occupied building in wastewater pass: ${building.id}`);
      seenBuildings.add(building.id);
      const delivered = waterPass?.perBuilding[building.id]?.deliveredUnits ?? 0;
      assertSafeUnitCount(delivered, `wastewater delivered water for ${building.id}`);
    }

    const facilityZone = new Map<string, number | undefined>();
    const componentTreatment = new Map<number, number>();
    for (const facility of facilities) {
      const component = index.adjacentComponent(facility.x, facility.y);
      facilityZone.set(facility.id, component);
      if (component !== undefined) componentTreatment.set(component, (componentTreatment.get(component) ?? 0) + treatmentCapacity);
    }

    const buildingInfo = new Map<string, Readonly<{ deliveredWaterUnits: number; inflowUnits: number }>>();
    const zoneEntries = new Map<number, Array<{ buildingId: string; inflowUnits: number }>>();
    const zoneInflowTotals = new Map<number, number>();
    let totalInflow = 0;
    for (const building of occupied) {
      const deliveredWaterUnits = waterPass?.perBuilding[building.id]?.deliveredUnits ?? 0;
      const inflowUnits = wastewaterReturnFlow(deliveredWaterUnits);
      totalInflow += inflowUnits;
      buildingInfo.set(building.id, Object.freeze({ deliveredWaterUnits, inflowUnits }));
      const candidates = index.adjacentComponents(building.x, building.y);
      const best = candidates.length === 0
        ? undefined
        : [...candidates].sort((a, b) => (componentTreatment.get(b) ?? 0) - (componentTreatment.get(a) ?? 0) || a - b)[0];
      if (best !== undefined) {
        const entries = zoneEntries.get(best) ?? [];
        entries.push({ buildingId: building.id, inflowUnits });
        zoneEntries.set(best, entries);
        zoneInflowTotals.set(best, (zoneInflowTotals.get(best) ?? 0) + inflowUnits);
      }
    }

    // Allocate each zone's inflow to its facilities treatment-first (D5):
    // round 1 fills each facility's treatment space (net of its queued
    // backlog) in id order, round 2 fills queue space in id order. A
    // facility never accepts more than treatment + queue space this pass,
    // so its post-treatment queue cannot overflow by construction.
    const collectedByFacility = new Map<string, number>();
    for (const component of [...zoneEntries.keys()].sort((a, b) => a - b)) {
      let remaining = zoneInflowTotals.get(component) ?? 0;
      const zoneFacilities = facilities.filter((facility) => facilityZone.get(facility.id) === component);
      for (const facility of zoneFacilities) {
        const pendingBefore = nextPending.get(facility.id) ?? 0;
        const treatmentSpace = Math.max(0, treatmentCapacity - pendingBefore);
        const collected = Math.min(remaining, treatmentSpace);
        collectedByFacility.set(facility.id, collected);
        remaining -= collected;
      }
      for (const facility of zoneFacilities) {
        const pendingBefore = nextPending.get(facility.id) ?? 0;
        const acceptance = Math.max(0, treatmentCapacity + queueCapacity - pendingBefore);
        const already = collectedByFacility.get(facility.id) ?? 0;
        const extra = Math.min(remaining, Math.max(0, acceptance - already));
        collectedByFacility.set(facility.id, already + extra);
        remaining -= extra;
      }
    }

    const processed = new Map<string, Readonly<{
      collectedUnits: number; treatedUnits: number; pendingUnits: number;
    }>>();
    const zoneCollectedTotals = new Map<number, number>();
    const zoneTreatedTotals = new Map<number, number>();
    // FIFO attribution: treatment first drains the queued backlog, so only
    // treatment beyond a facility's pendingBefore is attributed to this
    // pass's inflow (and apportioned to buildings below). Backlog treatment
    // stays facility-level accounting.
    const zoneTreatedCurrentTotals = new Map<number, number>();
    for (const facility of facilities) {
      const pendingBefore = nextPending.get(facility.id) ?? 0;
      const component = facilityZone.get(facility.id);
      if (component === undefined) {
        processed.set(facility.id, Object.freeze({
          collectedUnits: 0, treatedUnits: 0, pendingUnits: pendingBefore,
        }));
        continue;
      }
      const collected = collectedByFacility.get(facility.id) ?? 0;
      const available = pendingBefore + collected;
      const treated = Math.min(treatmentCapacity, available);
      const remainder = available - treated;
      const pendingAfter = Math.min(queueCapacity, remainder);
      nextPending.set(facility.id, pendingAfter);
      processed.set(facility.id, Object.freeze({
        collectedUnits: collected, treatedUnits: treated, pendingUnits: pendingAfter,
      }));
      zoneCollectedTotals.set(component, (zoneCollectedTotals.get(component) ?? 0) + collected);
      zoneTreatedTotals.set(component, (zoneTreatedTotals.get(component) ?? 0) + treated);
      zoneTreatedCurrentTotals.set(component, (zoneTreatedCurrentTotals.get(component) ?? 0) + Math.max(0, treated - pendingBefore));
    }

    const rows: WastewaterFacilityPassRow[] = facilities.map((facility) => {
      const result = processed.get(facility.id) ?? {
        collectedUnits: 0, treatedUnits: 0, pendingUnits: nextPending.get(facility.id) ?? 0,
      };
      const component = facilityZone.get(facility.id);
      return Object.freeze({
        facilityId: facility.id,
        collectedUnits: result.collectedUnits,
        treatedUnits: result.treatedUnits,
        dischargedUnits: result.treatedUnits,
        pendingUnits: result.pendingUnits,
        zoneInflowUnits: component === undefined ? 0 : zoneInflowTotals.get(component) ?? 0,
        zoneCollectedUnits: component === undefined ? 0 : zoneCollectedTotals.get(component) ?? 0,
        zoneTreatedUnits: component === undefined ? 0 : zoneTreatedTotals.get(component) ?? 0,
      });
    });

    const collectedByBuilding = new Map<string, number>();
    const treatedByBuilding = new Map<string, number>();
    for (const component of [...zoneEntries.keys()].sort((a, b) => a - b)) {
      const entries = (zoneEntries.get(component) ?? []).map((entry) => ({
        buildingId: entry.buildingId, demandUnits: entry.inflowUnits,
      }));
      for (const [buildingId, units] of apportionWaterUnits(entries, zoneCollectedTotals.get(component) ?? 0)) {
        collectedByBuilding.set(buildingId, units);
      }
      for (const [buildingId, units] of apportionWaterUnits(entries, zoneTreatedCurrentTotals.get(component) ?? 0)) {
        treatedByBuilding.set(buildingId, units);
      }
    }

    const perBuilding: Record<string, Readonly<{
      deliveredWaterUnits: number; inflowUnits: number; collectedUnits: number; treatedUnits: number;
    }>> = {};
    for (const building of occupied) {
      const info = buildingInfo.get(building.id) ?? { deliveredWaterUnits: 0, inflowUnits: 0 };
      perBuilding[building.id] = Object.freeze({
        deliveredWaterUnits: info.deliveredWaterUnits,
        inflowUnits: info.inflowUnits,
        collectedUnits: collectedByBuilding.get(building.id) ?? 0,
        treatedUnits: treatedByBuilding.get(building.id) ?? 0,
      });
    }

    const collectedTotal = rows.reduce((sum, row) => sum + row.collectedUnits, 0);
    const treatedTotal = rows.reduce((sum, row) => sum + row.treatedUnits, 0);
    const pass: WastewaterPass = Object.freeze({
      tick,
      perBuilding: Object.freeze(perBuilding),
      facilities: Object.freeze(rows),
      inflowUnits: totalInflow,
      collectedUnits: collectedTotal,
      treatedUnits: treatedTotal,
      dischargedUnits: treatedTotal,
      // Zone excess is the only untreated discharge in 9.2: facility-level
      // overflow cannot occur because acceptance is capped at treatment +
      // queue space, so untreated discharge equals uncollected inflow.
      untreatedDischargeUnits: totalInflow - collectedTotal,
      uncollectedUnits: totalInflow - collectedTotal,
      pendingUnits: rows.reduce((sum, row) => sum + row.pendingUnits, 0),
    });
    // Commit queues and pass together, only now that nothing can throw.
    this.pending = nextPending;
    this.lastPassValue = pass;
    this.lastPassTickValue = tick;
    this.passesValue++;
    return pass;
  }

  /** Stored queue level, or the empty starting level for a facility no pass has synced yet. Pure read. */
  private pendingOf(facilityId: string): number {
    return this.pending.get(facilityId) ?? 0;
  }

  /**
   * Pure read: derives records from the current facility list without
   * seeding or pruning the authoritative map (9.1 review fix). Seeding and
   * pruning happen only in `advance`, so Inspector/invariant/serialize
   * reads cannot mutate stored queues.
   */
  snapshot(): WastewaterSnapshot {
    const facilities = this.waterFacilities();
    return Object.freeze({
      facilities: Object.freeze(facilities.map((facility) => Object.freeze({
        facilityId: facility.id,
        pendingUnits: this.pendingOf(facility.id),
      }))),
    });
  }

  restore(snapshot: WastewaterSnapshot, facilities: readonly UtilityFacility[]): void {
    const input = snapshot as unknown;
    if (!input || typeof input !== 'object' || Array.isArray(input)) throw new Error('invalid wastewater snapshot');
    const rawFacilities = (input as { facilities?: unknown }).facilities;
    if (!Array.isArray(rawFacilities)) throw new Error('invalid wastewater snapshot: facilities must be an array');
    const waterIds = new Set(facilities.filter((facility) => facility.type === 'water').map((facility) => facility.id));
    const replacement = new Map<string, number>();
    for (const entry of rawFacilities as unknown[]) {
      if (!entry || typeof entry !== 'object' || Array.isArray(entry)) throw new Error('invalid wastewater facility record');
      const record = entry as { facilityId?: unknown; pendingUnits?: unknown };
      // V27 compatibility: record order and additional keys were already
      // accepted by the merged restore format. Restore only the authoritative
      // facilityId/pendingUnits fields and validate their values atomically.
      if (typeof record.facilityId !== 'string' || !waterIds.has(record.facilityId)) {
        throw new Error(`wastewater record references unknown water facility: ${String(record.facilityId)}`);
      }
      if (replacement.has(record.facilityId)) throw new Error(`duplicate wastewater record for facility: ${record.facilityId}`);
      if (typeof record.pendingUnits !== 'number' || !Number.isSafeInteger(record.pendingUnits)
        || record.pendingUnits < 0 || record.pendingUnits > WASTEWATER_RULES.queueCapacityPerFacility) {
        throw new Error(`invalid wastewater pending for facility ${record.facilityId}: ${String(record.pendingUnits)}`);
      }
      replacement.set(record.facilityId, record.pendingUnits);
    }
    // Coverage must be exact, as in WaterSupplySystem.restore: an omitted
    // record would silently reseed a facility's queue. Migration derives
    // empty queues by not calling restore at all (pre-V27 envelopes).
    for (const facilityId of [...waterIds].sort(compareIds)) {
      if (!replacement.has(facilityId)) throw new Error(`wastewater missing record for facility: ${facilityId}`);
    }
    this.pending = replacement;
    this.lastPassValue = null;
    this.lastPassTickValue = null;
  }

  facilityView(facilityId: string): WastewaterFacilityPassRow | null {
    const facilities = this.waterFacilities();
    if (!facilities.some((facility) => facility.id === facilityId)) return null;
    const pendingUnits = this.pendingOf(facilityId);
    const row = this.lastPassValue?.facilities.find((candidate) => candidate.facilityId === facilityId);
    if (row) return Object.freeze({ ...row, pendingUnits });
    return Object.freeze({
      facilityId, collectedUnits: 0, treatedUnits: 0, dischargedUnits: 0,
      pendingUnits, zoneInflowUnits: 0, zoneCollectedUnits: 0, zoneTreatedUnits: 0,
    });
  }

  lastPass(): WastewaterPass | null {
    return this.lastPassValue;
  }

  diagnostics(): WastewaterDiagnostics {
    return Object.freeze({
      passes: this.passesValue,
      componentIndexBuilds: this.componentIndexBuildsValue,
      lastPassTick: this.lastPassTickValue,
    });
  }
}

/**
 * Pure kernel-invariant check over public snapshots only; throws on any
 * conservation, coverage, or attribution violation. Same-tick assumption as
 * `validateWaterSupply`: the registration check runs immediately after the
 * `wastewater` system at the aligned 10-tick cadence, so each row's
 * `pendingUnits` is pinned to the snapshot record. Rows for facilities
 * placed after the last pass are absent by construction and allowed;
 * snapshot records must exactly cover placed water facilities.
 */
export function validateWastewater(input: Readonly<{
  facilities: readonly UtilityFacility[];
  snapshot: WastewaterSnapshot;
  lastPass: WastewaterPass | null;
}>): void {
  const queueCapacity = WASTEWATER_RULES.queueCapacityPerFacility;
  const treatmentCapacity = UTILITY_DEFINITIONS.water.capacity;
  const waterIds = new Set(input.facilities.filter((facility) => facility.type === 'water').map((facility) => facility.id));

  const pendingByFacility = new Map<string, number>();
  for (const record of input.snapshot.facilities) {
    if (!waterIds.has(record.facilityId)) throw new Error(`wastewater record references missing facility: ${record.facilityId}`);
    if (pendingByFacility.has(record.facilityId)) throw new Error(`duplicate wastewater record for facility: ${record.facilityId}`);
    if (!Number.isSafeInteger(record.pendingUnits) || record.pendingUnits < 0 || record.pendingUnits > queueCapacity) {
      throw new Error(`wastewater pending out of bounds for facility ${record.facilityId}: ${String(record.pendingUnits)}`);
    }
    pendingByFacility.set(record.facilityId, record.pendingUnits);
  }
  for (const facilityId of waterIds) {
    if (!pendingByFacility.has(facilityId)) throw new Error(`wastewater missing record for facility: ${facilityId}`);
  }

  const pass = input.lastPass;
  if (pass === null) return;
  assertSafeUnitCount(pass.tick, 'wastewater pass tick');
  assertSafeUnitCount(pass.inflowUnits, 'wastewater pass inflow');
  assertSafeUnitCount(pass.collectedUnits, 'wastewater pass collected');
  assertSafeUnitCount(pass.treatedUnits, 'wastewater pass treated');
  assertSafeUnitCount(pass.dischargedUnits, 'wastewater pass discharged');
  assertSafeUnitCount(pass.untreatedDischargeUnits, 'wastewater pass untreated discharge');
  assertSafeUnitCount(pass.uncollectedUnits, 'wastewater pass uncollected');
  assertSafeUnitCount(pass.pendingUnits, 'wastewater pass pending');
  if (pass.dischargedUnits !== pass.treatedUnits) throw new Error('wastewater discharged does not equal treated in 9.2');
  if (pass.collectedUnits > pass.inflowUnits) throw new Error('wastewater collected exceeds inflow');

  let buildingInflowTotal = 0;
  let buildingCollectedTotal = 0;
  let buildingTreatedTotal = 0;
  for (const [buildingId, row] of Object.entries(pass.perBuilding)) {
    assertSafeUnitCount(row.deliveredWaterUnits, `wastewater delivered water for ${buildingId}`);
    assertSafeUnitCount(row.inflowUnits, `wastewater inflow for ${buildingId}`);
    assertSafeUnitCount(row.collectedUnits, `wastewater collected for ${buildingId}`);
    assertSafeUnitCount(row.treatedUnits, `wastewater treated for ${buildingId}`);
    if (row.inflowUnits !== wastewaterReturnFlow(row.deliveredWaterUnits)) {
      throw new Error(`wastewater inflow is not the return flow of delivered water for building ${buildingId}`);
    }
    if (row.collectedUnits > row.inflowUnits) throw new Error(`wastewater collected exceeds inflow for building ${buildingId}`);
    if (row.treatedUnits > row.inflowUnits) throw new Error(`wastewater treated exceeds inflow for building ${buildingId}`);
    buildingInflowTotal += row.inflowUnits;
    buildingCollectedTotal += row.collectedUnits;
    buildingTreatedTotal += row.treatedUnits;
  }
  if (buildingInflowTotal !== pass.inflowUnits) throw new Error('wastewater building inflow does not match pass inflow');
  if (buildingCollectedTotal !== pass.collectedUnits) throw new Error('wastewater building collected does not match pass collected');

  const seenRows = new Set<string>();
  let rowCollected = 0;
  let rowTreated = 0;
  let rowPendingAfter = 0;
  let pendingBeforeTotal = 0;
  let treatedCurrentTotal = 0;
  for (const row of pass.facilities) {
    if (!waterIds.has(row.facilityId)) throw new Error(`wastewater pass row references missing facility: ${row.facilityId}`);
    if (seenRows.has(row.facilityId)) throw new Error(`duplicate wastewater pass row for facility: ${row.facilityId}`);
    seenRows.add(row.facilityId);
    for (const [label, value] of [
      ['collected', row.collectedUnits], ['treated', row.treatedUnits], ['discharged', row.dischargedUnits],
      ['pending', row.pendingUnits],
      ['zone inflow', row.zoneInflowUnits], ['zone collected', row.zoneCollectedUnits], ['zone treated', row.zoneTreatedUnits],
    ] as const) {
      assertSafeUnitCount(value, `wastewater pass ${label} for ${row.facilityId}`);
    }
    if (row.treatedUnits > treatmentCapacity) throw new Error(`wastewater treated above treatment capacity for facility ${row.facilityId}`);
    if (row.pendingUnits > queueCapacity) throw new Error(`wastewater pending above queue capacity for facility ${row.facilityId}`);
    if (pendingByFacility.get(row.facilityId) !== row.pendingUnits) {
      throw new Error(`wastewater pass pending does not match snapshot for facility ${row.facilityId}`);
    }
    if (row.dischargedUnits !== row.treatedUnits) throw new Error(`wastewater discharged does not equal treated for facility ${row.facilityId}`);
    if (row.zoneCollectedUnits > row.zoneInflowUnits) throw new Error(`wastewater zone collected exceeds zone inflow for facility ${row.facilityId}`);
    const pendingBefore = row.treatedUnits + row.pendingUnits - row.collectedUnits;
    if (!Number.isSafeInteger(pendingBefore) || pendingBefore < 0 || pendingBefore > queueCapacity) {
      throw new Error(`wastewater pass does not conserve for facility ${row.facilityId}`);
    }
    if (row.treatedUnits > 0 && row.zoneInflowUnits === 0 && pendingBefore === 0) {
      throw new Error(`wastewater treated with no inflow or backlog for facility ${row.facilityId}`);
    }
    pendingBeforeTotal += pendingBefore;
    treatedCurrentTotal += Math.max(0, row.treatedUnits - pendingBefore);
    rowCollected += row.collectedUnits;
    rowTreated += row.treatedUnits;
    rowPendingAfter += row.pendingUnits;
  }
  if (rowCollected !== pass.collectedUnits || rowTreated !== pass.treatedUnits) {
    throw new Error('wastewater pass totals do not match facility rows');
  }
  if (rowPendingAfter !== pass.pendingUnits) throw new Error('wastewater pass pending total does not match facility rows');
  if (buildingTreatedTotal !== treatedCurrentTotal) {
    throw new Error('wastewater building treated does not match FIFO-attributed treatment');
  }
  if (pass.uncollectedUnits !== pass.inflowUnits - pass.collectedUnits) {
    throw new Error('wastewater uncollected does not reconcile with inflow and collected');
  }
  // In 9.2 untreated discharge is exactly the uncollected zone excess:
  // there is no facility-level overflow term.
  if (pass.untreatedDischargeUnits !== pass.uncollectedUnits) {
    throw new Error('wastewater untreated discharge does not reconcile with uncollected inflow');
  }
  if (pass.inflowUnits + pendingBeforeTotal !== pass.treatedUnits + rowPendingAfter + pass.untreatedDischargeUnits) {
    throw new Error('wastewater pass totals do not conserve');
  }
}
