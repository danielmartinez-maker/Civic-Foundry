import { definitionForBuilding, type Building } from '../../simulation/buildings/BuildingSystem.ts';
import type { AssetManifestEntry, AssetOrientation } from './AssetTypes.ts';

export type WeightedVariant = Readonly<{ variantKey: string; weight?: number }>;

export function stableHash32(value: string): number {
  let hash = 0x811c9dc5;
  for (let i = 0; i < value.length; i += 1) {
    hash ^= value.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  return hash >>> 0;
}

/** Mix the full FNV result so similarly named sequential lots spread across the catalog. */
export function visualHash32(key: string): number {
  let hash = stableHash32(key);
  hash = Math.imul(hash ^ (hash >>> 16), 0x85ebca6b);
  hash = Math.imul(hash ^ (hash >>> 13), 0xc2b2ae35);
  return (hash ^ (hash >>> 16)) >>> 0;
}

type VariantTable = Readonly<{ keys: readonly string[]; limits: readonly number[]; total: number }>;
type AssetVariantTable = Readonly<{
  weights: VariantTable;
  families: ReadonlyMap<string, readonly AssetManifestEntry[]>;
}>;
const tables = new WeakMap<readonly AssetManifestEntry[], AssetVariantTable>();
const buildingSets = new WeakMap<readonly AssetManifestEntry[], ReadonlyMap<string, readonly AssetManifestEntry[]>>();

function prepareWeights(candidates: readonly WeightedVariant[]): VariantTable {
  const sorted = [...candidates].sort((a, b) => a.variantKey.localeCompare(b.variantKey));
  let total = 0;
  const limits = sorted.map((candidate) => (total += Math.max(0, candidate.weight ?? 1)));
  return { keys: sorted.map((candidate) => candidate.variantKey), limits, total };
}

function pickVariant(key: string, { keys, limits, total }: VariantTable): string {
  if (keys.length === 0) throw new Error('variant selection requires at least one candidate');
  if (!(total > 0)) throw new Error('variant selection requires positive total weight');
  const target = visualHash32(key) / 0x1_0000_0000 * total;
  let lo = 0;
  let hi = limits.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (target < limits[mid]!) hi = mid;
    else lo = mid + 1;
  }
  return keys[lo]!;
}

function assetTable(entries: readonly AssetManifestEntry[]): AssetVariantTable {
  const cached = tables.get(entries);
  if (cached) return cached;
  const families = new Map<string, AssetManifestEntry[]>();
  for (const entry of entries) {
    const family = families.get(entry.variantKey);
    if (family) family.push(entry);
    else families.set(entry.variantKey, [entry]);
  }
  const weights = prepareWeights([...families].map(([variantKey, family]) => ({ variantKey, weight: family[0]!.weight ?? 1 })));
  const table = { weights, families };
  tables.set(entries, table);
  return table;
}

export function selectWeightedVariantKey(stableKey: string, candidates: readonly WeightedVariant[]): string {
  return pickVariant(stableKey, prepareWeights(candidates));
}

export function selectVariantFamily(stableKey: string, entries: readonly AssetManifestEntry[]): string {
  return pickVariant(stableKey, assetTable(entries).weights);
}

export function resolveVariantEntry(entries: readonly AssetManifestEntry[], variantKey: string, orientation: AssetOrientation): AssetManifestEntry | undefined {
  const family = assetTable(entries).families.get(variantKey);
  if (!family) return undefined;
  return family.find((entry) => entry.orientation === orientation)
    ?? family.find((entry) => entry.orientation === 0 && entry.tags?.includes('symmetric'));
}

export function selectStableVariantEntry(stableKey: string, entries: readonly AssetManifestEntry[], orientation: AssetOrientation): AssetManifestEntry | undefined {
  if (entries.length === 0) return undefined;
  return resolveVariantEntry(entries, selectVariantFamily(stableKey, entries), orientation);
}

export function selectBuildingVariantEntry(building: Building, orientation: AssetOrientation, entries: readonly AssetManifestEntry[]): AssetManifestEntry | undefined {
  let buckets = buildingSets.get(entries);
  if (!buckets) {
    const index = new Map<string, AssetManifestEntry[]>();
    for (const entry of entries) {
      if (entry.category !== 'building') continue;
      const key = `${entry.zone}:${entry.intensity}`;
      const candidates = index.get(key);
      if (candidates) candidates.push(entry);
      else index.set(key, [entry]);
    }
    buckets = index;
    buildingSets.set(entries, buckets);
  }
  const eligible = buckets.get(`${building.zone}:${definitionForBuilding(building).intensity}`);
  return eligible && selectStableVariantEntry(`${building.id}|${building.definitionId}`, eligible, orientation);
}

export function selectCoordinateVariantEntry(prefix: string, x: number, y: number, entries: readonly AssetManifestEntry[], orientation: AssetOrientation = 0): AssetManifestEntry | undefined {
  return selectStableVariantEntry(`${prefix}|${x},${y}`, entries, orientation);
}
