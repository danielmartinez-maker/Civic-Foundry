import type { AssetManifest, AssetManifestEntry, AssetOrientation } from './AssetTypes.ts';

export const PASS_A_ART_BIBLE = Object.freeze({
  grass: '#7f956e', forestGround: '#647d59', rock: '#7d7f7d', water: '#5f88a4',
  asphalt: '#3f454a', sidewalk: '#b9b1a5', concrete: '#aaa79f',
  laneWhite: '#e3e0d5', laneYellow: '#d9be69', shadow: 'rgba(38,45,48,.24)',
} as const);

// Same row-major layout as the source generator in tools/isometric_art.py.
export const PASS_A_STYLE_COUNT = 10;

const layout = {
  terrain: { columns: 8, width: 128, height: 64, anchor: { x: 64, y: 32 } },
  roads: { columns: 16, width: 128, height: 64, anchor: { x: 64, y: 32 } },
  buildings: { columns: 32, width: 128, height: 192, anchor: { x: 64, y: 160 } },
  construction: { columns: 16, width: 128, height: 192, anchor: { x: 64, y: 160 } },
  civic: { columns: 16, width: 128, height: 192, anchor: { x: 64, y: 160 } },
  utilities: { columns: 8, width: 128, height: 192, anchor: { x: 64, y: 160 } },
  vegetation: { columns: 10, width: 96, height: 160, anchor: { x: 48, y: 144 } },
  vehicles: { columns: 48, width: 80, height: 64, anchor: { x: 40, y: 43 } },
} as const;
type AtlasId = keyof typeof layout;

export function artVariantKey(base: string, style: number): string {
  return style === 0 ? base : `${base}_v${String(style + 1).padStart(2, '0')}`;
}

function variants<T>(items: readonly T[]) {
  return Array.from({ length: PASS_A_STYLE_COUNT }, (_, style) =>
    items.map((item, index) => ({ item, style, slot: style * items.length + index })),
  ).flat();
}

function frame(atlasId: AtlasId, slot: number) {
  const { columns, width, height, anchor } = layout[atlasId];
  return {
    atlasId,
    sourceRect: { x: slot % columns * width, y: Math.floor(slot / columns) * height, width, height },
    footprint: { width: 1, height: 1 },
    anchor,
  };
}

const terrainBiomes = ['grass', 'grass', 'forest', 'forest', 'rock', 'rock', 'water', 'water'] as const;
const terrainEntries: AssetManifestEntry[] = variants(terrainBiomes).map(({ item: biome, slot }) => {
  const variantKey = `terrain_${biome}_${String(Math.floor(slot / terrainBiomes.length) * 2 + slot % 2 + 1).padStart(2, '0')}`;
  return { assetId: variantKey, variantKey, ...frame('terrain', slot), category: 'terrain',
    subcategory: biome, orientation: 0, weight: 1, tags: ['symmetric'] };
});

const roadTypes = ['local', 'collector', 'arterial', 'highway'] as const;
const roadMasks = roadTypes.flatMap((type) => Array.from({ length: 16 }, (_, mask) => ({ type, mask })));
const roadEntries: AssetManifestEntry[] = variants(roadMasks).map(({ item: { type, mask }, style, slot }) => {
  const variantKey = artVariantKey(`road_${type}_mask_${String(mask).padStart(2, '0')}`, style);
  return { assetId: variantKey, variantKey, ...frame('roads', slot), category: 'road',
    subcategory: type, orientation: 0, weight: 1, tags: [`mask:${mask}`, 'symmetric-camera-mask'] };
});

export const PASS_A_BUILDING_VARIANTS = Object.freeze([
  ['res_low_detached_01','residential','low'], ['res_low_detached_02','residential','low'], ['res_low_detached_03','residential','low'],
  ['res_mid_rowhouse_01','residential','medium'], ['res_mid_walkup_01','residential','medium'], ['res_mid_courtyard_01','residential','medium'],
  ['res_high_slab_01','residential','high'], ['res_high_podium_01','residential','high'], ['res_high_tower_01','residential','high'],
  ['com_low_corner_01','commercial','low'], ['com_low_strip_01','commercial','low'], ['com_low_office_01','commercial','low'],
  ['com_mid_block_01','commercial','medium'], ['com_mid_office_01','commercial','medium'], ['com_mid_hotel_01','commercial','medium'],
  ['com_high_office_01','commercial','high'], ['com_high_hotel_01','commercial','high'], ['com_high_corporate_01','commercial','high'],
  ['ind_low_workshop_01','industrial','low'], ['ind_low_repair_01','industrial','low'], ['ind_low_warehouse_01','industrial','low'],
  ['ind_mid_distribution_01','industrial','medium'], ['ind_mid_logistics_01','industrial','medium'], ['ind_mid_factory_01','industrial','medium'],
  ['ind_high_plant_01','industrial','high'], ['ind_high_processing_01','industrial','high'], ['ind_high_manufacturing_01','industrial','high'],
] as const);

const buildingEntries: AssetManifestEntry[] = variants(PASS_A_BUILDING_VARIANTS).map(({ item: [key, zone, intensity], style, slot }) => {
  const variantKey = artVariantKey(key, style);
  return { assetId: `${variantKey}_o0`, variantKey, ...frame('buildings', slot), category: 'building',
    zone, intensity, orientation: 0, weight: 1, tags: ['symmetric', 'north-american'] };
});

const constructionStages = ['site', 'foundation', 'structure', 'facade'] as const;
const intensities = ['low', 'medium', 'high'] as const;
const constructionTypes = intensities.flatMap((intensity) => constructionStages.map((stage) => ({ intensity, stage })));
const constructionEntries: AssetManifestEntry[] = variants(constructionTypes).map(({ item: { intensity, stage }, style, slot }) => {
  const variantKey = artVariantKey(`construction_${intensity}_${stage}`, style);
  return { assetId: `${variantKey}_o0`, variantKey, ...frame('construction', slot), category: 'construction',
    intensity, constructionStage: stage, orientation: 0, weight: 1, tags: ['symmetric', 'north-american'] };
});

const civicTypes = ['fire_station', 'police_station', 'clinic', 'elementary_school', 'landfill', 'recycling_center', 'hospital', 'bus_depot', 'rail_yard'] as const;
const utilityTypes = ['power', 'water', 'landfill'] as const;
export const TRANSPORT_MARKER_TYPES = ['signal', 'stop', 'crash_minor', 'crash_severe'] as const;
const utilitiesAndProps = [
  ...utilityTypes.map((type) => ({ type, category: 'utility' })),
  ...TRANSPORT_MARKER_TYPES.map((type) => ({ type, category: 'transport' })),
];

function facilityEntry(atlasId: AtlasId, category: string, type: string, style: number, slot: number): AssetManifestEntry {
  const variantKey = artVariantKey(`${category}_${type}_01`, style);
  return { assetId: `${variantKey}_o0`, variantKey, ...frame(atlasId, slot), category,
    subcategory: type, orientation: 0, weight: 1, tags: ['symmetric', 'north-american'] };
}
const civicEntries = variants(civicTypes).map(({ item, style, slot }) => facilityEntry('civic', 'civic', item, style, slot));
const utilityEntries = variants(utilitiesAndProps).map(({ item, style, slot }) => facilityEntry('utilities', item.category, item.type, style, slot));

const vegetationVariants = [
  ['tree_street_young_01','young'], ['tree_street_young_02','young'],
  ['tree_street_mature_01','mature'], ['tree_street_mature_02','mature'],
  ['tree_large_01','large'], ['tree_large_02','large'], ['tree_large_03','large'],
  ['shrub_01','shrub'], ['shrub_02','shrub'],
] as const;
const vegetationEntries: AssetManifestEntry[] = variants(vegetationVariants).map(({ item: [key, type], style, slot }) => {
  const variantKey = artVariantKey(key, style);
  return { assetId: `${variantKey}_o0`, variantKey, ...frame('vegetation', slot), category: 'vegetation',
    subcategory: type, orientation: 0, weight: 1, tags: ['symmetric'] };
});

const streetFurnitureEntries: AssetManifestEntry[] = variants(['planter', 'recycling', 'bollard'] as const)
  .map(({ item, style, slot }) => {
    const variantKey = artVariantKey(`street_${item}_01`, style);
    return { assetId: `${variantKey}_o0`, variantKey, ...frame('vegetation', vegetationEntries.length + slot),
      category: 'street-furniture', subcategory: item, orientation: 0, weight: 1, tags: ['symmetric', 'blender-authored'] };
  });

const recreationFamilies = [
  "playground",
  "picnic",
  "court",
  "fitness",
  "bike-parking",
  "trailhead",
  "pocket-park",
  "dog-run",
] as const;
const recreationEntries: AssetManifestEntry[] = Array.from(
  { length: 5 },
  (_, style) =>
    recreationFamilies.map((family, index): AssetManifestEntry => {
      const variantKey = artVariantKey(`recreation_${family}_01`, style);
      const slot =
        vegetationEntries.length +
        streetFurnitureEntries.length +
        style * recreationFamilies.length +
        index;
      return {
        assetId: `${variantKey}_o0`,
        variantKey,
        ...frame("vegetation", slot),
        category: "recreation",
        subcategory: family,
        orientation: 0,
        weight: 1,
        tags: ["symmetric", "blender-authored"],
      };
    }),
).flat();

export const PASS_A_VEHICLE_FAMILIES = Object.freeze([
  'vehicle_sedan_01', 'vehicle_suv_01', 'vehicle_delivery_van_01', 'vehicle_box_truck_01',
  'vehicle_freight_truck_01', 'vehicle_bus_01', 'vehicle_brt_01', 'vehicle_tram_01',
  'vehicle_fire_engine_01', 'vehicle_police_01', 'vehicle_ambulance_01', 'vehicle_garbage_truck_01',
] as const);
const vehicleEntries: AssetManifestEntry[] = variants(PASS_A_VEHICLE_FAMILIES).flatMap(({ item, style, slot }) =>
  ([0, 1, 2, 3] as const).map((orientation: AssetOrientation) => {
    const variantKey = artVariantKey(item, style);
    return { assetId: `${variantKey}_o${orientation}`, variantKey, ...frame('vehicles', slot * 4 + orientation),
      category: 'vehicle', subcategory: item.replace(/^vehicle_/, '').replace(/_01$/, ''),
      orientation, weight: 1, tags: ['north-american'] };
  }),
);

// Keep the original fleet slots stable. Each pose has four camera headings.
const streetEntries: AssetManifestEntry[] = [0, 1, 2].flatMap(outfit => (['walk', 'cycle'] as const).flatMap((mode, index) =>
  Array.from({ length: 10 }, (_, pose) => ([0, 1, 2, 3] as const).map(orientation => {
    const variantKey = `street_${mode}_${outfit}_${pose}`;
    const slot = vehicleEntries.length + outfit * 80 + index * 40 + pose * 4 + orientation;
    return { assetId: `${variantKey}_o${orientation}`, variantKey, ...frame('vehicles', slot),
      category: 'street-actor', subcategory: mode, orientation };
  })).flat(),
));

const atlasEntries = {
  terrain: terrainEntries, roads: roadEntries, buildings: buildingEntries, construction: constructionEntries,
  civic: civicEntries, utilities: utilityEntries, vegetation: [...vegetationEntries, ...streetFurnitureEntries, ...recreationEntries], vehicles: [...vehicleEntries, ...streetEntries],
};

export const PASS_A_ASSET_MANIFEST: AssetManifest = Object.freeze({
  schemaVersion: 1,
  atlases: Object.freeze((Object.keys(layout) as AtlasId[]).map((atlasId) => {
    const { columns, width, height } = layout[atlasId];
    return { atlasId, url: `./assets/atlases/${atlasId}.png`, width: columns * width,
      height: Math.ceil(atlasEntries[atlasId].length / columns) * height };
  })),
  entries: Object.freeze(Object.values(atlasEntries).flat()),
});
