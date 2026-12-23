import type {
  AssetManifest,
  AssetManifestEntry,
  AssetOrientation,
} from "./AssetTypes.ts";

export const PASS_A_ART_BIBLE = Object.freeze({
  grass: "#7f956e",
  forestGround: "#647d59",
  rock: "#7d7f7d",
  water: "#5f88a4",
  asphalt: "#3f454a",
  sidewalk: "#b9b1a5",
  concrete: "#aaa79f",
  laneWhite: "#e3e0d5",
  laneYellow: "#d9be69",
  shadow: "rgba(38,45,48,.24)",
} as const);

// Same row-major layout as the source generator in tools/isometric_art.py.
export const PASS_A_STYLE_COUNT = 10;

const layout = {
  terrain: { columns: 8, width: 128, height: 64, anchor: { x: 64, y: 32 } },
  roads: { columns: 16, width: 128, height: 64, anchor: { x: 64, y: 32 } },
  utilities: { columns: 8, width: 128, height: 192, anchor: { x: 64, y: 160 } },
  vehicles: { columns: 48, width: 80, height: 64, anchor: { x: 40, y: 43 } },
  // Rendered by engine/prism/art, from the same table in engine/prism/game/src/scene/art.rs.
  ground: {
    columns: 20,
    width: 198,
    height: 102,
    anchor: { x: 99, y: 51 },
    pixelsPerUnit: 3,
  },
  streets: {
    columns: 20,
    width: 198,
    height: 102,
    anchor: { x: 99, y: 51 },
    pixelsPerUnit: 3,
  },
  homes: {
    columns: 20,
    width: 192,
    height: 192,
    anchor: { x: 96, y: 138 },
    pixelsPerUnit: 3,
  },
  shops: {
    columns: 20,
    width: 192,
    height: 192,
    anchor: { x: 96, y: 138 },
    pixelsPerUnit: 3,
  },
  flora: {
    columns: 20,
    width: 144,
    height: 192,
    anchor: { x: 72, y: 156 },
    pixelsPerUnit: 3,
  },
  cars: {
    columns: 20,
    width: 120,
    height: 96,
    anchor: { x: 60, y: 64 },
    pixelsPerUnit: 3,
  },
  lots: {
    columns: 20,
    width: 198,
    height: 102,
    anchor: { x: 99, y: 51 },
    pixelsPerUnit: 3,
  },
  shadows: {
    columns: 27,
    width: 144,
    height: 72,
    anchor: { x: 51, y: 45 },
    pixelsPerUnit: 1.5,
  },
  midrise: {
    columns: 20,
    width: 192,
    height: 228,
    anchor: { x: 96, y: 174 },
    pixelsPerUnit: 3,
  },
  workshops: {
    columns: 20,
    width: 192,
    height: 228,
    anchor: { x: 96, y: 174 },
    pixelsPerUnit: 3,
  },
  factories: {
    columns: 20,
    width: 192,
    height: 276,
    anchor: { x: 96, y: 222 },
    pixelsPerUnit: 3,
  },
  towers: {
    columns: 20,
    width: 192,
    height: 336,
    anchor: { x: 96, y: 282 },
    pixelsPerUnit: 3,
  },
  offices: {
    columns: 20,
    width: 192,
    height: 336,
    anchor: { x: 96, y: 282 },
    pixelsPerUnit: 3,
  },
  public: {
    columns: 20,
    width: 192,
    height: 228,
    anchor: { x: 96, y: 174 },
    pixelsPerUnit: 3,
  },
  sites: {
    columns: 20,
    width: 192,
    height: 336,
    anchor: { x: 96, y: 282 },
    pixelsPerUnit: 3,
  },
  yards: {
    columns: 20,
    width: 198,
    height: 102,
    anchor: { x: 99, y: 51 },
    pixelsPerUnit: 3,
  },
  shades: {
    columns: 18,
    width: 222,
    height: 84,
    anchor: { x: 51, y: 54 },
    pixelsPerUnit: 1.5,
  },
} as const;
type AtlasId = keyof typeof layout;

/** Sheets of large buildings, whose styles take turns between two forms. */
const LARGE_SHEETS = [
  "midrise",
  "workshops",
  "factories",
  "towers",
  "offices",
  "public",
  "sites",
] as const satisfies AtlasId[];
const LARGE_STYLE_COUNT = 5;
const PUBLIC_STYLE_COUNT = 2;

/** Sheets that are kept in assets/rendered instead of being drawn during the build. */
export const RENDERED_SHEETS: readonly string[] = Object.freeze([
  "ground",
  "streets",
  "homes",
  "shops",
  "flora",
  "cars",
  "lots",
  "shadows",
  ...LARGE_SHEETS,
  "yards",
  "shades",
] satisfies AtlasId[]);
const SIDES = [0, 1, 2, 3] as const;

export function artVariantKey(base: string, style: number): string {
  return style === 0 ? base : `${base}_v${String(style + 1).padStart(2, "0")}`;
}

/** The names of the lot and the shadow that all styles of a form share. */
function belowLarge(key: string, style: number, orientation: number) {
  const assetId = `${artVariantKey(key, style % 2)}_o${orientation}`;
  return {
    lotAssetId: `lot_${assetId}`,
    shadowAssetId: `shadow_${assetId}`,
  };
}

function variants<T>(items: readonly T[], styles = PASS_A_STYLE_COUNT) {
  return Array.from({ length: styles }, (_, style) =>
    items.map((item, index) => ({
      item,
      style,
      slot: style * items.length + index,
    })),
  ).flat();
}

function frame(atlasId: AtlasId, slot: number) {
  const { columns, width, height, anchor, ...scale } = layout[atlasId];
  return {
    atlasId,
    sourceRect: {
      x: (slot % columns) * width,
      y: Math.floor(slot / columns) * height,
      width,
      height,
    },
    footprint: { width: 1, height: 1 },
    anchor,
    ...scale,
  };
}

const terrainBiomes = [
  "grass",
  "grass",
  "forest",
  "forest",
  "rock",
  "rock",
  "water",
  "water",
] as const;
const terrainEntries: AssetManifestEntry[] = variants(terrainBiomes).map(
  ({ item: biome, slot, style }) => {
    const twin = style * 2 + (slot % 2);
    const art =
      biome === "grass"
        ? frame("ground", twin)
        : biome === "forest"
          ? frame("ground", PASS_A_STYLE_COUNT * 2 + twin)
          : frame("terrain", slot);
    const variantKey = `terrain_${biome}_${String(twin + 1).padStart(2, "0")}`;
    return {
      assetId: variantKey,
      variantKey,
      ...art,
      category: "terrain",
      subcategory: biome,
      orientation: 0,
      weight: 1,
      tags: ["symmetric"],
    };
  },
);

const roadTypes = ["local", "collector", "arterial", "highway"] as const;
const roadMasks = roadTypes.flatMap((type) =>
  Array.from({ length: 16 }, (_, mask) => ({ type, mask })),
);
const roadEntries: AssetManifestEntry[] = variants(roadMasks).map(
  ({ item: { type, mask }, style, slot }) => {
    const variantKey = artVariantKey(
      `road_${type}_mask_${String(mask).padStart(2, "0")}`,
      style,
    );
    const row = type === "local" ? 0 : type === "collector" ? 1 : null;
    const art =
      row === null
        ? frame("roads", slot)
        : frame("streets", (style * 2 + row) * 16 + mask);
    return {
      assetId: variantKey,
      variantKey,
      ...art,
      category: "road",
      subcategory: type,
      orientation: 0,
      weight: 1,
      tags: [`mask:${mask}`, "symmetric-camera-mask"],
    };
  },
);

export const PASS_A_BUILDING_VARIANTS = Object.freeze([
  ["res_low_detached_01", "residential", "low"],
  ["res_low_detached_02", "residential", "low"],
  ["res_low_detached_03", "residential", "low"],
  ["res_mid_rowhouse_01", "residential", "medium"],
  ["res_mid_walkup_01", "residential", "medium"],
  ["res_mid_courtyard_01", "residential", "medium"],
  ["res_high_slab_01", "residential", "high"],
  ["res_high_podium_01", "residential", "high"],
  ["res_high_tower_01", "residential", "high"],
  ["com_low_corner_01", "commercial", "low"],
  ["com_low_strip_01", "commercial", "low"],
  ["com_low_office_01", "commercial", "low"],
  ["com_mid_block_01", "commercial", "medium"],
  ["com_mid_office_01", "commercial", "medium"],
  ["com_mid_hotel_01", "commercial", "medium"],
  ["com_high_office_01", "commercial", "high"],
  ["com_high_hotel_01", "commercial", "high"],
  ["com_high_corporate_01", "commercial", "high"],
  ["ind_low_workshop_01", "industrial", "low"],
  ["ind_low_repair_01", "industrial", "low"],
  ["ind_low_warehouse_01", "industrial", "low"],
  ["ind_mid_distribution_01", "industrial", "medium"],
  ["ind_mid_logistics_01", "industrial", "medium"],
  ["ind_mid_factory_01", "industrial", "medium"],
  ["ind_high_plant_01", "industrial", "high"],
  ["ind_high_processing_01", "industrial", "high"],
  ["ind_high_manufacturing_01", "industrial", "high"],
] as const);

const largeBuildings = {
  residential: { low: "homes", medium: "midrise", high: "towers" },
  commercial: { low: "shops", medium: "midrise", high: "offices" },
  industrial: { low: "workshops", medium: "workshops", high: "factories" },
} as const;

const buildingEntries: AssetManifestEntry[] = variants(
  PASS_A_BUILDING_VARIANTS,
).flatMap(({ item: [key, zone, intensity], style }): AssetManifestEntry[] => {
  const atlasId = largeBuildings[zone][intensity];
  const isSmall = atlasId === "homes" || atlasId === "shops";
  if (!isSmall && style >= LARGE_STYLE_COUNT) return [];
  const alike = PASS_A_BUILDING_VARIANTS.filter(
    (it) => largeBuildings[it[1]][it[2]] === atlasId,
  );
  const design = alike.findIndex((it) => it[0] === key);
  const variantKey = artVariantKey(key, style);
  return SIDES.map((orientation) => {
    const assetId = `${variantKey}_o${orientation}`;
    return {
      assetId,
      variantKey,
      ...frame(atlasId, (style * alike.length + design) * 4 + orientation),
      category: "building",
      zone,
      intensity,
      orientation,
      weight: 1,
      tags: ["north-american", "blender-rendered"],
      ...(isSmall
        ? { lotAssetId: `lot_${assetId}`, shadowAssetId: `shadow_${assetId}` }
        : belowLarge(key, style, orientation)),
    };
  });
});

const constructionStages = [
  "site",
  "foundation",
  "structure",
  "facade",
] as const;
const intensities = ["low", "medium", "high"] as const;
const constructionTypes = intensities.flatMap((intensity) =>
  constructionStages.map((stage) => ({ intensity, stage })),
);
const constructionEntries: AssetManifestEntry[] = variants(
  constructionTypes,
  LARGE_STYLE_COUNT,
).map(({ item: { intensity, stage }, style, slot }) => {
  const key = `construction_${intensity}_${stage}`;
  const variantKey = artVariantKey(key, style);
  return {
    assetId: `${variantKey}_o0`,
    variantKey,
    ...frame("sites", slot),
    category: "construction",
    intensity,
    constructionStage: stage,
    orientation: 0,
    weight: 1,
    tags: ["symmetric", "north-american", "blender-rendered"],
    ...belowLarge(key, style, 0),
  };
});

const civicTypes = [
  "fire_station",
  "police_station",
  "clinic",
  "elementary_school",
  "landfill",
  "recycling_center",
  "hospital",
  "bus_depot",
  "rail_yard",
] as const;
const utilityTypes = ["power", "water", "landfill"] as const;
export const TRANSPORT_MARKER_TYPES = [
  "signal",
  "stop",
  "crash_minor",
  "crash_severe",
] as const;
const publicTypes = [
  ...civicTypes.map((type) => ({ type, category: "civic" })),
  ...utilityTypes.map((type) => ({ type, category: "utility" })),
];
const publicEntries: AssetManifestEntry[] = variants(
  publicTypes,
  PUBLIC_STYLE_COUNT,
).flatMap(({ item: { type, category }, style, slot }) =>
  SIDES.map((orientation) => {
    const key = `${category}_${type}_01`;
    const variantKey = artVariantKey(key, style);
    return {
      assetId: `${variantKey}_o${orientation}`,
      variantKey,
      ...frame("public", slot * 4 + orientation),
      category,
      subcategory: type,
      orientation,
      weight: 1,
      tags: ["north-american", "blender-rendered"],
      ...belowLarge(key, style, orientation),
    };
  }),
);
// Older drawings of the utilities come before them in each style.
const markerEntries: AssetManifestEntry[] = variants([
  ...utilityTypes,
  ...TRANSPORT_MARKER_TYPES,
]).flatMap(({ item: type, style, slot }) => {
  if (slot % 7 < utilityTypes.length) return [];
  const variantKey = artVariantKey(`transport_${type}_01`, style);
  return [
    {
      assetId: `${variantKey}_o0`,
      variantKey,
      ...frame("utilities", slot),
      category: "transport",
      subcategory: type,
      orientation: 0,
      weight: 1,
      tags: ["symmetric", "north-american"],
    },
  ];
});

const vegetationVariants = [
  ["tree_street_young_01", "young"],
  ["tree_street_young_02", "young"],
  ["tree_street_mature_01", "mature"],
  ["tree_street_mature_02", "mature"],
  ["tree_large_01", "large"],
  ["tree_large_02", "large"],
  ["tree_large_03", "large"],
  ["shrub_01", "shrub"],
  ["shrub_02", "shrub"],
] as const;
const vegetationEntries: AssetManifestEntry[] = variants(
  vegetationVariants,
).map(({ item: [key, type], style, slot }) => {
  const variantKey = artVariantKey(key, style);
  return {
    assetId: `${variantKey}_o0`,
    variantKey,
    ...frame("flora", slot),
    category: "vegetation",
    subcategory: type,
    orientation: 0,
    weight: 1,
    tags: ["symmetric"],
    shadowAssetId: `shadow_${variantKey}_o0`,
  };
});

const streetFurnitureEntries: AssetManifestEntry[] = variants([
  "planter",
  "recycling",
  "bollard",
] as const).map(({ item, style, slot }) => {
  const variantKey = artVariantKey(`street_${item}_01`, style);
  return {
    assetId: `${variantKey}_o0`,
    variantKey,
    ...frame("flora", vegetationEntries.length + slot),
    category: "street-furniture",
    subcategory: item,
    orientation: 0,
    weight: 1,
    tags: ["symmetric", "blender-authored"],
    shadowAssetId: `shadow_${variantKey}_o0`,
  };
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
        ...frame("flora", slot),
        category: "recreation",
        subcategory: family,
        orientation: 0,
        weight: 1,
        tags: ["symmetric", "blender-authored"],
        shadowAssetId: `shadow_${variantKey}_o0`,
      };
    }),
).flat();

export const PASS_A_VEHICLE_FAMILIES = Object.freeze([
  "vehicle_sedan_01",
  "vehicle_suv_01",
  "vehicle_delivery_van_01",
  "vehicle_box_truck_01",
  "vehicle_freight_truck_01",
  "vehicle_bus_01",
  "vehicle_brt_01",
  "vehicle_tram_01",
  "vehicle_fire_engine_01",
  "vehicle_police_01",
  "vehicle_ambulance_01",
  "vehicle_garbage_truck_01",
] as const);
const vehicleEntries: AssetManifestEntry[] = variants(
  PASS_A_VEHICLE_FAMILIES,
).flatMap(({ item, style, slot }) =>
  ([0, 1, 2, 3] as const).map((orientation: AssetOrientation) => {
    const variantKey = artVariantKey(item, style);
    const model = PASS_A_VEHICLE_FAMILIES.indexOf(item);
    const art =
      model < 2
        ? frame("cars", (style * 2 + model) * 4 + orientation)
        : frame("vehicles", slot * 4 + orientation);
    return {
      assetId: `${variantKey}_o${orientation}`,
      variantKey,
      ...art,
      category: "vehicle",
      subcategory: item.replace(/^vehicle_/, "").replace(/_01$/, ""),
      orientation,
      weight: 1,
      tags: ["north-american"],
    };
  }),
);

// Keep the original fleet slots stable. Each pose has four camera headings.
const streetEntries: AssetManifestEntry[] = [0, 1, 2].flatMap((outfit) =>
  (["walk", "cycle"] as const).flatMap((mode, index) =>
    Array.from({ length: 10 }, (_, pose) =>
      ([0, 1, 2, 3] as const).map((orientation) => {
        const variantKey = `street_${mode}_${outfit}_${pose}`;
        const slot =
          vehicleEntries.length +
          outfit * 80 +
          index * 40 +
          pose * 4 +
          orientation;
        return {
          assetId: `${variantKey}_o${orientation}`,
          variantKey,
          ...frame("vehicles", slot),
          category: "street-actor",
          subcategory: mode,
          orientation,
        };
      }),
    ).flat(),
  ),
);

/** What lies below a picture that stands, in the order of those. */
function belowEntries(
  category: "lot" | "shadow",
  atlasId: AtlasId,
  above: readonly AssetManifestEntry[],
): AssetManifestEntry[] {
  return above.map(({ assetId, variantKey, orientation = 0 }, slot) => ({
    assetId: `${category}_${assetId}`,
    variantKey: `${category}_${variantKey}`,
    ...frame(atlasId, slot),
    category,
    orientation,
  }));
}
const floraEntries = [
  ...vegetationEntries,
  ...streetFurnitureEntries,
  ...recreationEntries,
];
const renderedBuildings = ["homes", "shops"].flatMap((atlasId) =>
  buildingEntries.filter((entry) => entry.atlasId === atlasId),
);

const modeled = [...buildingEntries, ...constructionEntries, ...publicEntries];
const largeForms = LARGE_SHEETS.flatMap((atlasId) =>
  modeled.filter(
    (entry) =>
      entry.atlasId === atlasId &&
      entry.shadowAssetId === `shadow_${entry.assetId}`,
  ),
);

const entries: readonly AssetManifestEntry[] = Object.freeze([
  ...terrainEntries,
  ...roadEntries,
  ...buildingEntries,
  ...constructionEntries,
  ...publicEntries,
  ...markerEntries,
  ...floraEntries,
  ...vehicleEntries,
  ...streetEntries,
  ...belowEntries("lot", "lots", renderedBuildings),
  ...belowEntries("shadow", "shadows", [...renderedBuildings, ...floraEntries]),
  ...belowEntries("lot", "yards", largeForms),
  ...belowEntries("shadow", "shades", largeForms),
]);

export const PASS_A_ASSET_MANIFEST: AssetManifest = Object.freeze({
  schemaVersion: 1,
  atlases: Object.freeze(
    (Object.keys(layout) as AtlasId[]).map((atlasId) => {
      const { columns, width } = layout[atlasId];
      const ends = entries
        .filter((entry) => entry.atlasId === atlasId)
        .map(({ sourceRect: { y, height } }) => y + height);
      return {
        atlasId,
        url: `./assets/atlases/${atlasId}.png`,
        width: columns * width,
        height: Math.max(...ends),
      };
    }),
  ),
  entries,
});
