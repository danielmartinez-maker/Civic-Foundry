import { readFile } from "node:fs/promises";

export const FLOOD_WASM = new URL(
  "../../engine/prism/target/wasm32-unknown-unknown/release/prism_flood.wasm",
  import.meta.url,
);

// Order matches SoilClass::from_code in engine/prism/flood/src/soil.rs.
const SOIL_CODES = new Map(
  [
    "rock",
    "gravel",
    "sand",
    "loam",
    "clay",
    "alluvium",
    "peat",
    "fill_disturbed",
  ].map((name, code) => [name, code]),
);
const NO_RECEIVER = -1;

// Order matches FloodError in engine/prism/flood/src/model.rs.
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
      const code = SOIL_CODES.get(sample.soilClass);
      if (code === undefined) throw new Error("Prism flood: soil");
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

export async function loadFloodEngine() {
  const { instance } = await WebAssembly.instantiate(
    await readFile(FLOOD_WASM),
  );
  return new FloodEngine(instance.exports);
}

class FloodEngine {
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
    if (code !== 0)
      throw new Error(`Prism flood: ${ERRORS[code - 1] ?? `error ${code}`}`);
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
