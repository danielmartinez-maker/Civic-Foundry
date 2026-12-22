/** A saved city held in Rust. Free it through the engine when done. */

// Order matches RoadKind in engine/prism/city/src/roads.rs. Zero is no road.
export const ROAD_KINDS = [null, "local", "collector", "arterial"];
// Order matches ZoneKind in engine/prism/city/src/zones.rs. Zero is no zone.
const ZONE_KINDS = [null, "residential", "commercial", "industrial"];
// Order matches UtilityKind in engine/prism/city/src/utilities.rs.
const UTILITY_KINDS = [null, "power", "water", "landfill"];
// Order matches DISTRICTS in engine/prism/city/src/zoning_rules.rs.
const DISTRICTS = ["R2", "R5", "MU4", "MU8", "C6", "IND"];
// Order matches prism_city_build_road in engine/prism/city/src/abi.rs, and the
// text matches the game's.
export const ROAD_REFUSALS = [
  "empty path",
  "duplicate cell in path",
  "unbuildable terrain",
  "road already exists",
  "insufficient funds",
  "cell occupied",
  "legacy land edit would change protected canonical parcel topology",
];
// Order matches PlaceUtilityRefusal in engine/prism/city/src/city.rs. The game
// gives no cost for the first two.
export const UTILITY_REFUSALS = [
  "clear the zone first",
  "cell occupied",
  "utility ID space exhausted",
  "unbuildable terrain",
  "road occupies cell",
  "cell occupied",
  "road access required",
  "insufficient funds",
];
// Order matches IsolationRefusal in engine/prism/city/src/city.rs.
const ISOLATION_REFUSALS = [
  "Select a live power station.",
  "This station has no alternate feeder frontage.",
];
// The code for parcels that cannot be made, where the game throws.
const SURVEY_FAILED = ROAD_REFUSALS.length + 1;

export class City {
  #exports;

  constructor(exports, at, world) {
    this.#exports = exports;
    this.at = at;
    this.tick = exports.prism_city_tick(at);
    this.world = world;
  }

  /** As a save's `roads`. */
  roads() {
    const { prism_city_roads, prism_city_road_revision } = this.#exports;
    return {
      revision: prism_city_road_revision(this.at),
      cells: this.#cells(prism_city_roads, "type", ROAD_KINDS),
    };
  }

  /** As a save's `zoning`. */
  zones() {
    const { prism_city_zones } = this.#exports;
    return { cells: this.#cells(prism_city_zones, "zone", ZONE_KINDS) };
  }

  /** The cells that have something, row by row. */
  #cells(write, field, kinds) {
    const { width, count } = this.world;
    return this.#buffer(Math.ceil(count / 8), (out, view) => {
      write(this.at, out);
      return Array.from(view(Uint8Array, count), (kind, cell) => ({
        x: cell % width,
        y: Math.floor(cell / width),
        [field]: kinds[kind],
      })).filter((cell) => cell[field]);
    });
  }

  /** As a save's `urbanFabric`. */
  parcels() {
    const { prism_city_parcels } = this.#exports;
    return this.#text((out) => prism_city_parcels(this.at, out));
  }

  /**
   * The largest building a district would allow on a parcel, and the buildings
   * that would fit, as the game's `ParcelDevelopmentEnvelope` and
   * `DevelopmentCandidate`s. The parcel is given by its position.
   */
  buildingOptions(parcel, districtId) {
    const { prism_city_building_options } = this.#exports;
    const district = DISTRICTS.indexOf(districtId);
    const [envelope, candidates] = this.#text((out) =>
      prism_city_building_options(this.at, parcel, district, out),
    );
    return { envelope, candidates };
  }

  /**
   * Lots as [cell, zone, cell of the road they face]. Buildings on lots are as a
   * save's `buildings.items`, and standing ones as its `buildingsV2`.
   */
  buildings() {
    const { prism_city_buildings } = this.#exports;
    const [lots, onLots, standing] = this.#text((out) =>
      prism_city_buildings(this.at, out),
    );
    return { lots, onLots, standing };
  }

  /** The kinds of buildings, as in `src/data/`. */
  buildingTypes() {
    const [definitions, typologies] = this.#text(
      this.#exports.prism_city_building_types,
    );
    return { definitions, typologies };
  }

  /** Reads the JSON that a call hands over, and frees it. */
  #text(call) {
    const { memory, prism_city_text_free } = this.#exports;
    return this.#buffer(1, (out, view) => {
      const text = call(out);
      if (text === 0) throw new Error("Prism city: nothing to read");
      const [length] = view(Uint32Array, 1);
      try {
        const bytes = new Uint8Array(memory.buffer, text, length);
        return JSON.parse(new TextDecoder().decode(bytes));
      } finally {
        prism_city_text_free(text, length);
      }
    });
  }

  /** As a save's `treasury`. */
  treasury() {
    const { memory, ...calls } = this.#exports;
    return this.#buffer(3, (out, view) => ({
      balance: calls.prism_city_balance(this.at),
      transactions: Array.from(
        { length: calls.prism_city_posting_count(this.at) },
        (_, index) => {
          const reason = calls.prism_city_posting(this.at, index, out);
          const [amount, balanceAfter, length] = view(Float64Array, 3);
          return {
            amount,
            reason: new TextDecoder().decode(
              new Uint8Array(memory.buffer, reason, length),
            ),
            balanceAfter,
          };
        },
      ),
    }));
  }

  /** As the game's `buildRoad`. */
  buildRoad(path, type) {
    const [code, cost] = this.#editCells(
      this.#exports.prism_city_build_road,
      path,
      ROAD_KINDS.indexOf(type),
    );
    return code === 0
      ? { ok: true, cost }
      : { ok: false, cost, reason: ROAD_REFUSALS[code - 1] };
  }

  /** As the game's `paintZone`. */
  paintZone(cells, zone) {
    const [code, painted] = this.#editCells(
      this.#exports.prism_city_paint_zone,
      cells,
      ZONE_KINDS.indexOf(zone),
    );
    return { painted: code === 0 ? painted : 0 };
  }

  /** Passes cells to a call that writes a number and returns a code. */
  #editCells(edit, cells, kind) {
    return this.#buffer(cells.length * 2 + 1, (at, view) => {
      view(Float64Array, cells.length * 2 + 1).set(
        cells.flatMap(({ x, y }) => [x, y]),
        1,
      );
      const code = edit(this.at, at + 8, cells.length, kind, at);
      if (code < 0) throw new Error("Prism city: unknown road or zone");
      if (code === SURVEY_FAILED) throw new Error("Prism city: survey failed");
      return [code, view(Float64Array, 1)[0]];
    });
  }

  /** As the game's `placeUtility`, without the cost. */
  placeUtility(type, x, y) {
    const kind = UTILITY_KINDS.indexOf(type);
    const code = this.#exports.prism_city_place_utility(this.at, kind, x, y);
    if (code < 0) throw new Error("Prism city: unknown utility");
    return code === 0
      ? { ok: true }
      : { ok: false, reason: UTILITY_REFUSALS[code - 1] };
  }

  /** As the game's `setAlternatePowerIsolationAt`. */
  isolateStation(x, y, isolated) {
    const { prism_city_isolate_station } = this.#exports;
    const code = prism_city_isolate_station(this.at, x, y, isolated);
    return code === 0
      ? { ok: true }
      : { ok: false, reason: ISOLATION_REFUSALS[code - 1] };
  }

  /**
   * Supplies buildings at a tick, and moves the clock there. Has a `rating` for
   * the game's `UtilitySnapshot`, a `water` and a `sewage` pass. Buildings and
   * intakes are given by cell.
   */
  runUtilities(tick) {
    const { prism_city_run_utilities } = this.#exports;
    const pass = this.#text((out) =>
      prism_city_run_utilities(this.at, tick, out),
    );
    this.tick = tick;
    return pass;
  }

  /** The utilities, with their levels and isolation, as `SavedUtilities`. */
  utilities() {
    const { prism_city_utilities } = this.#exports;
    return this.#text((out) => prism_city_utilities(this.at, out));
  }

  /** As the game's `bulldozeAt`. */
  bulldozeAt(x, y) {
    const code = this.#exports.prism_city_clear(this.at, x, y);
    if (code === 1) return { ok: true, kind: "road" };
    if (code === 2) return { ok: true, kind: "zone" };
    if (code === 3) return { ok: true, kind: "building" };
    if (code === -SURVEY_FAILED) throw new Error("Prism city: survey failed");
    const reason =
      code === 0
        ? "nothing to bulldoze"
        : code === -2
          ? "road is required frontage"
          : ROAD_REFUSALS[-code - 1];
    return { ok: false, reason };
  }

  /**
   * Junctions as cells, carriageways as pairs of junctions, and turns as
   * [from, to, kind, permissions]. All are in the order of the game's names.
   */
  network() {
    const part = (index, size) => {
      const length = this.#exports.prism_city_network_len(this.at, index);
      return this.#buffer(Math.ceil(length / 2), (out, view) => {
        this.#exports.prism_city_network(this.at, index, out);
        const values = Array.from(view(Uint32Array, length));
        return Array.from({ length: length / size }, (_, item) =>
          values.slice(item * size, (item + 1) * size),
        );
      });
    };
    return {
      junctions: part(0, 1).flat(),
      carriageways: part(1, 2),
      turns: part(2, 4),
    };
  }

  /** Whether that is a left turn, which is the only kind that can be banned. */
  setTurnBan(turn, banned) {
    return this.#exports.prism_city_set_turn_ban(this.at, turn, banned) === 0;
  }

  /**
   * The carriageways of the cheapest route between two junctions, or null.
   * `costs` has one number per carriageway; without it the roads are empty.
   * Turns count if `traffic` is given, as permission bits.
   */
  route(start, end, { traffic = 0, costs = null } = {}) {
    const ways = this.#exports.prism_city_network_len(this.at, 1) / 2;
    if (costs && costs.length !== ways)
      throw new Error("Prism city: one cost per carriageway");
    return this.#buffer(1 + ways + Math.ceil(ways / 2), (at, view) => {
      const route = at + 8 * (1 + ways);
      if (costs) view(Float64Array, 1 + ways).set(costs, 1);
      const steps = this.#exports.prism_city_route(
        this.at,
        start,
        end,
        traffic,
        costs ? at + 8 : 0,
        route,
        at,
      );
      if (steps < 0) return null;
      const bytes = view(Uint8Array, route - at + steps * 4);
      return {
        cost: view(Float64Array, 1)[0],
        carriageways: Array.from(new Uint32Array(bytes.buffer, route, steps)),
      };
    });
  }

  credit(amount, reason) {
    const bytes = new TextEncoder().encode(reason);
    const code = this.#buffer(Math.ceil(bytes.length / 8), (at, view) => {
      view(Uint8Array, bytes.length).set(bytes);
      return this.#exports.prism_city_credit(this.at, amount, at, bytes.length);
    });
    if (code !== 0) throw new Error("Prism city: invalid credit");
  }

  /** Lends `use` a buffer and a way to look at it, which calls can outdate. */
  #buffer(words, use) {
    const { memory, prism_alloc, prism_free } = this.#exports;
    const at = prism_alloc(words);
    try {
      return use(at, (Type, length) => new Type(memory.buffer, at, length));
    } finally {
      prism_free(at, words);
    }
  }
}
