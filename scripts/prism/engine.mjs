import { readFile } from "node:fs/promises";

import { WORLD_FORM_PRESETS } from "../../src/world/generation/WorldGenerationConfig.ts";
import { City } from "./city.mjs";
import { Surveys } from "./surveys.mjs";

export const PRISM_WASM = new URL(
  "../../engine/prism/target/wasm32-unknown-unknown/release/prism_game.wasm",
  import.meta.url,
);

// Order matches SoilClass::from_code in engine/prism/world/src/soil.rs.
export const SOILS = [
  "rock",
  "gravel",
  "sand",
  "loam",
  "clay",
  "alluvium",
  "peat",
  "fill_disturbed",
];
// Order matches the enums in engine/prism/world/src/terrain.rs.
const VEGETATION = ["none", "grass", "forest", "scrub", "wetland"];
const SURFACE_WATER = ["none", "lake", "river", "coast"];
const NO_RECEIVER = -1;

// Order matches FloodError in engine/prism/world/src/flood.rs.
const ERRORS = [
  "rainfall",
  "duration",
  "saturation",
  "dimensions",
  "impervious",
  "soil",
  "receiver",
  "receiver-cycle",
];

// Order matches WorldError in engine/prism/world/src/world.rs.
const WORLD_ERRORS = ["terrain", "preset", "drainage", "geography"];
// Order matches RasterError in engine/prism/domain/src/world/raster.rs, and the
// text matches the game's.
export const RASTER_ERRORS = [
  "Terrain raster exceeds the 1 MiB size limit.",
  "Terrain raster must be valid JSON.",
  "Terrain raster must be a JSON object.",
  "Unsupported terrain raster format or field.",
  "Terrain raster width and height must each be 8–128 cells.",
  "Terrain raster cell spacing must be 5–250 meters.",
  "Terrain raster seed must be an unsigned 32-bit integer.",
  "Supply one finite elevation per cell, between −500 and 9,000 meters.",
  "Supply one explicit water class per cell: none, lake, river, or coast.",
  "Terrain raster target width and height must each be 8–128 cells.",
  "Terrain raster target must keep the source aspect ratio.",
  "Terrain raster target cell spacing must be 5–250 meters.",
  "Leave at least one land cell on the map boundary for a regional road.",
];
// Order matches CityError in engine/prism/city/src/city.rs.
const CITY_ERRORS = [
  "save",
  "terrain",
  "drainage",
  "roads",
  "turn bans",
  "zones",
  "zoning rules",
  "buildings",
  "utilities",
  "services",
  "junctions",
  "traffic",
  "field services",
  "people",
  "economy",
  "finances",
  "developers",
  "property",
  "transit",
  "parking",
  "travel",
  "obstructions",
];
// Order matches Streams in engine/prism/world/src/terrain_generator.rs.
const STREAMS = [
  "world.topography",
  "world.soils",
  "world.groundwater",
  "world.vegetation",
  "world.boundaries",
];
// Order matches Kind in engine/prism/world/src/geography.rs.
const AREA_KINDS = [
  "region",
  "municipality",
  "district",
  "neighborhood",
  "block",
];

// Order matches Operation codes in engine/prism/world/src/abi.rs.
const EARTHWORKS = ["raise", "lower", "level"];
// Order matches Refusal in engine/prism/world/src/earthworks.rs, and the text
// matches the game's.
const REFUSALS = [
  "invalid earthworks coordinates, brush or operation",
  "terrain edit revision exhausted",
  "step must be 0.001 to 10 meters in millimeters",
  "earthworks are limited to 10 meters per cell and elevations -1000 to 8000 meters",
  "permanent water occupies the work area",
  "excavation would cross soil, bedrock or groundwater limits",
  "earthwork volume exceeds safe bounds",
  "earthwork cost or volume exceeds safe bounds",
  "terrain is already at the requested elevation",
  "the new ground has no valid drainage",
];

const flag = {
  encode: (value) => Number(value),
  decode: (value) => value === 1,
};
const named = (names) => ({
  encode: (name) => {
    const code = names.indexOf(name);
    if (code < 0) throw new Error(`Prism world: unknown ${name}`);
    return code;
  },
  decode: (code) => names[code],
});
// Order matches prism_terrain_column and prism_world_column in abi.rs.
const TERRAIN_COLUMNS = [
  ["elevationMeters", Float64Array],
  ["slope", Float64Array],
  ["aspectRadians", Float64Array],
  ["soilClass", Uint8Array, named(SOILS)],
  ["soilDepthMeters", Float64Array],
  ["bearingCapacityKpa", Float64Array],
  ["bedrockDepthMeters", Float64Array],
  ["groundwaterDepthMeters", Float64Array],
  ["vegetationClass", Uint8Array, named(VEGETATION)],
  ["contaminationIndex", Float64Array],
  ["landPreparationMultiplier", Float64Array],
  ["surfaceWater", Uint8Array, named(SURFACE_WATER)],
  ["buildable", Uint8Array, flag],
];
const COLUMN = {
  conditionedElevation: 13,
  receiver: 14,
  accumulation: 15,
  watershed: 16,
  susceptibility: 17,
  channelCapacity: 18,
  watershedOutlet: 19,
  watershedMembers: 20,
  watershedPrimaryChannel: 21,
  areaKind: 22,
  areaParent: 23,
  areaOrdinal: 24,
  areaPointStarts: 25,
  areaPoints: 26,
  permission: 27,
};

/** Flattens the game's terrain and drainage into the arrays Rust reads. */
export function floodCells(terrain, hydrology, surface) {
  const { width, height, metersPerCell } = terrain;
  if (hydrology.width !== width || hydrology.height !== height)
    throw new Error("Prism flood: dimensions");
  const count = width * height;
  const soil = new Uint8Array(count);
  const water = new Uint8Array(count);
  const impervious = surface ? new Float64Array(count) : null;
  for (let y = 0, index = 0; y < height; y++)
    for (let x = 0; x < width; x++, index++) {
      const sample = terrain.getPhysical(x, y);
      const code = SOILS.indexOf(sample.soilClass);
      if (code < 0) throw new Error("Prism flood: soil");
      soil[index] = code;
      water[index] = sample.surfaceWater === "none" ? 0 : 1;
      if (impervious) impervious[index] = surface.imperviousFractionAt(x, y);
    }
  const drainage = hydrology.snapshotAuthoritative();
  const receiver = new Int32Array(count);
  for (let index = 0; index < count; index++)
    receiver[index] = drainage.receiver[index] ?? NO_RECEIVER;
  const channelCapacity = new Float64Array(count).fill(Number.NaN);
  for (const channel of drainage.channels)
    channelCapacity[channel.fromIndex] = channel.capacityVolumeM3;
  return {
    width,
    height,
    metersPerCell,
    soil,
    water,
    receiver,
    channelCapacity,
    impervious,
  };
}

const OWN_MATH = ["sin", "cos", "exp", "log1p", "atan2", "hypot", "pow"];

export async function loadPrismEngine() {
  const { instance } = await WebAssembly.instantiate(
    await readFile(PRISM_WASM),
    {},
  );
  const { prism_math } = instance.exports;
  // Rust brings its own, whose last digits differ from those of the JavaScript engine.
  for (const [number, name] of OWN_MATH.entries())
    Math[name] = (x, y = 0) => prism_math(number, x, y);
  return new PrismEngine(instance.exports);
}

function checkFlood(code) {
  if (code !== 0)
    throw new Error(`Prism flood: ${ERRORS[code - 1] ?? `error ${code}`}`);
}

function watershedId(basin) {
  return `watershed:${String(basin).padStart(4, "0")}`;
}

function channelId(index) {
  return `channel:${String(index).padStart(6, "0")}`;
}

class PrismEngine {
  #exports;
  #capacity = 0;
  #buffers = [];

  constructor(exports) {
    this.#exports = exports;
  }

  /** Copies the inputs in, so `calculate` can be timed on its own. */
  load(cells) {
    const count = cells.width * cells.height;
    const { impervious } = cells;
    for (const values of [
      cells.soil,
      cells.water,
      cells.receiver,
      cells.channelCapacity,
      ...(impervious ? [impervious] : []),
    ])
      if (values.length !== count) throw new Error("Prism flood: dimensions");
    this.#reserve(count);
    const [soil, water, receiver, capacity, sealed] = this.#buffers;
    const { buffer } = this.#exports.memory;
    new Uint8Array(buffer, soil.at, count).set(cells.soil);
    new Uint8Array(buffer, water.at, count).set(cells.water);
    new Int32Array(buffer, receiver.at, count).set(cells.receiver);
    new Float64Array(buffer, capacity.at, count).set(cells.channelCapacity);
    if (impervious) new Float64Array(buffer, sealed.at, count).set(impervious);
    return { ...cells, count };
  }

  /** Generates a world that Rust then holds. Free it when done. */
  generateWorld(seed, { width, height, metersPerCell, preset }) {
    return this.#createWorld(width, height, metersPerCell, (out) =>
      this.#exports.prism_world_generate(
        seed,
        width,
        height,
        metersPerCell,
        WORLD_FORM_PRESETS.indexOf(preset),
        out,
      ),
    );
  }

  /** Copies in a game TerrainField and works out its drainage. */
  buildWorld({ width, height, metersPerCell, samples }) {
    const { prism_terrain_new, prism_terrain_column, prism_world_build } =
      this.#exports;
    const codes = TERRAIN_COLUMNS.map(([field, Type, codec]) =>
      Type.from(samples, (sample) =>
        codec ? codec.encode(sample[field]) : sample[field],
      ),
    );
    if (samples.length !== width * height)
      throw new Error("Prism world: terrain");
    const terrain = prism_terrain_new(width, height, metersPerCell);
    if (terrain === 0) throw new Error("Prism world: terrain");
    codes.forEach((values, column) => {
      const at = prism_terrain_column(terrain, column);
      new values.constructor(
        this.#exports.memory.buffer,
        at,
        values.length,
      ).set(values);
    });
    return this.#createWorld(width, height, metersPerCell, (out) =>
      prism_world_build(terrain, out),
    );
  }

  operatingGrade(s) {
    return this.#exports.prism_operating_grade(
      s.facilityOperatingCost,
      s.unpaidOperatingCost,
      s.netRecurringBalance,
      s.cashBalance,
      s.paidOperatingCost,
      s.taxRevenue,
      s.transitFareRevenue,
    );
  }

  /** Loads the text of a save. Its `world` works like any other held world. */
  loadCity(save) {
    const at = this.#read(save, "prism_city_load", (code) => {
      throw new Error(
        `Prism city: ${CITY_ERRORS[code - 1] ?? `error ${code}`}`,
      );
    });
    return this.#city(at);
  }

  #city(at) {
    if (!at) throw new Error("Prism city: cannot start");
    const world = this.#held(this.#exports.prism_city_world(at));
    return new City(this.#exports, at, world);
  }

  /** Where a new game starts, or the city with people. */
  scenario(isLiving) {
    return this.#city(this.#exports.prism_city_scenario(isLiving ? 1 : 0));
  }

  /** An empty city on a new map. */
  newCity({ seed, width, height, preset, funds }) {
    const { prism_city_found } = this.#exports;
    const code = WORLD_FORM_PRESETS.indexOf(preset);
    return this.#city(prism_city_found(seed, width, height, code, funds));
  }

  /** An empty city on a player's elevation map. */
  importCity(text) {
    const { memory, prism_alloc, prism_free, prism_city_import } =
      this.#exports;
    const bytes = new TextEncoder().encode(text);
    const words = Math.ceil(bytes.length / 8) + 1;
    const input = prism_alloc(words);
    new Uint8Array(memory.buffer, input, bytes.length).set(bytes);
    const at = prism_city_import(input, bytes.length);
    prism_free(input, words);
    return this.#city(at);
  }

  /** Makes a world from the text of a player's elevation map. */
  importWorld(text) {
    const at = this.#read(text, "prism_world_import", (code) => {
      throw new Error(RASTER_ERRORS[code - 1] ?? "Prism world: import");
    });
    return {
      ...this.#held(at),
      seed: this.#exports.prism_world_seed(at) >>> 0,
    };
  }

  /** Releases a city and its world. */
  freeCity(city) {
    this.#exports.prism_city_free(city.at);
  }

  freeWorld(world) {
    this.#exports.prism_world_free(world.at);
  }

  worldTerrain(world) {
    const { width, height, metersPerCell, count } = world;
    const columns = TERRAIN_COLUMNS.map(([field, Type, codec], column) => [
      field,
      this.#column(world, column, Type, count),
      codec,
    ]);
    const samples = Array.from({ length: count }, (_, index) => {
      const sample = {};
      for (const [field, values, codec] of columns)
        sample[field] = codec ? codec.decode(values[index]) : values[index];
      return sample;
    });
    return { width, height, metersPerCell, samples };
  }

  /** Questions about cells of a held world. Free the result when done. */
  surveys(world) {
    return new Surveys(this.#exports, world);
  }

  /** As the game's `terrainSculptingSnapshot`. */
  worldEarthworks(world) {
    return {
      revision: this.#exports.prism_world_terrain_revision(world.at),
      buildablePermissions: Array.from(
        this.#column(world, COLUMN.permission, Uint8Array, world.count),
        flag.decode,
      ),
    };
  }

  /** As the game's `quoteTerrainSculpt`. Changes nothing. */
  quoteEarthworks(world, request) {
    return this.#earthworks("prism_world_quote", world, request);
  }

  /** As the game's `WorldFoundation.sculptTerrain`. */
  sculptWorld(world, request) {
    return this.#earthworks("prism_world_sculpt", world, request);
  }

  /** The held drainage, in the shape of the game's HydrologySnapshot. */
  worldHydrology(world) {
    const { width, height, count } = world;
    const cells = (column, Type) =>
      Array.from(this.#column(world, column, Type, count));
    const basins = this.#exports.prism_world_watershed_count(world.at);
    const perBasin = (column, Type) =>
      this.#column(world, column, Type, basins);
    const flowAccumulation = cells(COLUMN.accumulation, Float64Array);
    const receiver = cells(COLUMN.receiver, Int32Array).map((target) =>
      target === NO_RECEIVER ? null : target,
    );
    const capacity = cells(COLUMN.channelCapacity, Float64Array);
    const members = perBasin(COLUMN.watershedMembers, Uint32Array);
    const primary = perBasin(COLUMN.watershedPrimaryChannel, Int32Array);
    return {
      width,
      height,
      conditionedElevationMeters: cells(
        COLUMN.conditionedElevation,
        Float64Array,
      ),
      receiver,
      watersheds: Array.from(
        perBasin(COLUMN.watershedOutlet, Uint32Array),
        (outletIndex, basin) => ({
          id: watershedId(basin),
          outletIndex,
          memberCount: members[basin],
          upstreamAreaCells: flowAccumulation[outletIndex],
          primaryChannelId:
            primary[basin] < 0 ? null : channelId(primary[basin]),
        }),
      ),
      channels: capacity.flatMap((capacityVolumeM3, index) =>
        Number.isNaN(capacityVolumeM3)
          ? []
          : [
              {
                id: channelId(index),
                fromIndex: index,
                toIndex: receiver[index],
                accumulation: flowAccumulation[index],
                capacityVolumeM3,
              },
            ],
      ),
      flowAccumulation,
      watershedIds: cells(COLUMN.watershed, Uint32Array).map(watershedId),
      floodSusceptibility: cells(COLUMN.susceptibility, Float64Array),
    };
  }

  /** The held districts, in the shape of the game's GeographySnapshot. */
  worldGeography(world) {
    const areas = this.#exports.prism_world_area_count(world.at);
    const kinds = this.#column(world, COLUMN.areaKind, Uint8Array, areas);
    const parents = this.#column(world, COLUMN.areaParent, Int32Array, areas);
    const ordinals = this.#column(
      world,
      COLUMN.areaOrdinal,
      Uint32Array,
      areas,
    );
    const starts = this.#column(
      world,
      COLUMN.areaPointStarts,
      Uint32Array,
      areas + 1,
    );
    const points = this.#column(
      world,
      COLUMN.areaPoints,
      Float64Array,
      starts[areas] * 2,
    );
    const entities = [];
    kinds.forEach((code, area) => {
      const kind = AREA_KINDS[code];
      const parent = entities[parents[area]];
      const ordinal = String(ordinals[area]).padStart(3, "0");
      entities.push({
        id: parent ? `${kind}:${parent.id}:${ordinal}` : "region:0",
        kind,
        parentId: parent?.id ?? null,
        boundary: {
          points: Array.from(
            { length: starts[area + 1] - starts[area] },
            (_, offset) => {
              const at = (starts[area] + offset) * 2;
              return { x: points[at], y: points[at + 1] };
            },
          ),
        },
        sortKey: `${parent?.sortKey ?? ""}.${ordinal}`,
      });
    });
    return { entities };
  }

  /** Position in `worldGeography` of the narrowest area here, or -1. */
  areaAt(world, { x, y }, kind) {
    return this.#exports.prism_world_area_at(
      world.at,
      x,
      y,
      kind === undefined ? -1 : AREA_KINDS.indexOf(kind),
    );
  }

  /** Random stream states after generation, keyed as the game names them. */
  worldStreams(world) {
    return Object.fromEntries(
      STREAMS.map((name, stream) => [
        name,
        this.#exports.prism_world_stream_state(world.at, stream) >>> 0,
      ]),
    );
  }

  /** Runs a storm on held data, so only sealing and results are copied. */
  floodWorld(world, event, impervious = null) {
    const { count } = world;
    if (impervious && impervious.length !== count)
      throw new Error("Prism flood: dimensions");
    this.#reserve(count);
    const [, , , , sealed, depth, totals] = this.#buffers;
    if (impervious)
      new Float64Array(this.#exports.memory.buffer, sealed.at, count).set(
        impervious,
      );
    checkFlood(
      this.#exports.prism_world_flood(
        world.at,
        event.rainfallMm,
        event.durationHours,
        event.saturationFactor ?? 1,
        impervious ? sealed.at : 0,
        depth.at,
        totals.at,
      ),
    );
    return this.read(world, event);
  }

  calculate(loaded, event) {
    const [soil, water, receiver, capacity, sealed, depth, totals] =
      this.#buffers;
    const code = this.#exports.prism_flood_run(
      loaded.width,
      loaded.height,
      loaded.metersPerCell,
      event.rainfallMm,
      event.durationHours,
      event.saturationFactor ?? 1,
      soil.at,
      water.at,
      receiver.at,
      capacity.at,
      loaded.impervious ? sealed.at : 0,
      depth.at,
      totals.at,
    );
    checkFlood(code);
  }

  read(loaded, event) {
    const { buffer } = this.#exports.memory;
    const [, , , , , depth, totals] = this.#buffers;
    const [
      rainfallVolume,
      infiltrationVolume,
      retainedChannelSurfaceVolume,
      overbankFloodVolume,
      exportedVolume,
      balanceError,
    ] = new Float64Array(buffer, totals.at, 6);
    return {
      eventId: event.id,
      depthMeters: Array.from(new Float64Array(buffer, depth.at, loaded.count)),
      rainfallVolume,
      infiltrationVolume,
      retainedChannelSurfaceVolume,
      overbankFloodVolume,
      exportedVolume,
      balanceError,
    };
  }

  run(event, cells) {
    const loaded = this.load(cells);
    this.calculate(loaded, event);
    return this.read(loaded, event);
  }

  /** Passes text to a call that makes something, and returns its address. */
  #read(text, call, fail) {
    const { memory, prism_alloc, prism_free } = this.#exports;
    const bytes = new TextEncoder().encode(text);
    const words = Math.ceil(bytes.length / 8) + 1;
    const input = prism_alloc(words);
    const out = prism_alloc(1);
    try {
      new Uint8Array(memory.buffer, input, bytes.length).set(bytes);
      const code = this.#exports[call](input, bytes.length, out);
      if (code !== 0) fail(code);
      return new Uint32Array(memory.buffer, out, 1)[0];
    } finally {
      prism_free(input, words);
      prism_free(out, 1);
    }
  }

  #held(at) {
    const {
      prism_world_height,
      prism_world_meters_per_cell,
      prism_world_width,
    } = this.#exports;
    const width = prism_world_width(at);
    const height = prism_world_height(at);
    return {
      at,
      width,
      height,
      metersPerCell: prism_world_meters_per_cell(at),
      count: width * height,
    };
  }

  #earthworks(call, world, request) {
    const { memory, prism_alloc, prism_free, prism_quote_len } = this.#exports;
    const words = prism_quote_len();
    const out = prism_alloc(words);
    try {
      const code = this.#exports[call](
        world.at,
        request.x,
        request.y,
        request.radius,
        EARTHWORKS.indexOf(request.operation),
        request.amountMeters ?? 0,
        out,
      );
      const ok = code === 0;
      const [
        revision,
        cost,
        cutVolumeM3,
        fillVolumeM3,
        edits,
        impacts,
        ...rows
      ] = ok
        ? new Float64Array(memory.buffer, out, words)
        : [this.worldEarthworks(world).revision, 0, 0, 0, 0, 0];
      const list = (from, count, size, fields) =>
        Array.from({ length: count }, (_, index) => {
          const [cell, ...values] = rows.slice(from + index * size);
          return {
            x: cell % world.width,
            y: Math.floor(cell / world.width),
            ...Object.fromEntries(
              fields.map((field, at) => [field, values[at]]),
            ),
          };
        });
      return {
        ok,
        reason: ok ? null : (REFUSALS[code - 1] ?? `error ${code}`),
        request,
        revision,
        cost,
        cutVolumeM3,
        fillVolumeM3,
        edits: list(0, edits, 2, ["elevationMeters"]),
        impacts: list(edits * 2, impacts, 3, ["slope", "aspectRadians"]),
      };
    } finally {
      prism_free(out, words);
    }
  }

  #createWorld(width, height, metersPerCell, create) {
    const { prism_alloc, prism_free, memory } = this.#exports;
    const out = prism_alloc(1);
    try {
      const code = create(out);
      if (code !== 0)
        throw new Error(
          `Prism world: ${WORLD_ERRORS[code - 1] ?? `error ${code}`}`,
        );
      const at = new Uint32Array(memory.buffer, out, 1)[0];
      return { at, width, height, metersPerCell, count: width * height };
    } finally {
      prism_free(out, 1);
    }
  }

  #column(world, column, Type, length) {
    const at = this.#exports.prism_world_column(world.at, column);
    return new Type(this.#exports.memory.buffer, at, length);
  }

  #reserve(count) {
    if (count <= this.#capacity) return;
    const { prism_alloc, prism_free } = this.#exports;
    for (const { at, words } of this.#buffers) prism_free(at, words);
    this.#capacity = 0;
    const bytes = Math.ceil(count / 8);
    const halves = Math.ceil(count / 2);
    this.#buffers = [bytes, bytes, halves, count, count, count, 6].map(
      (words) => ({ at: prism_alloc(words), words }),
    );
    this.#capacity = count;
  }
}
