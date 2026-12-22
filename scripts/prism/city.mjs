/** A saved city held in Rust. Free it through the engine when done. */

// Order matches RoadKind in engine/prism/city/src/roads.rs. Zero is no road.
export const ROAD_KINDS = [null, "local", "collector", "arterial"];
// Order matches prism_city_build_road in engine/prism/city/src/abi.rs, and the
// text matches the game's.
export const ROAD_REFUSALS = [
  "empty path",
  "duplicate cell in path",
  "unbuildable terrain",
  "road already exists",
  "insufficient funds",
];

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
    const { width, count } = this.world;
    return this.#buffer(Math.ceil(count / 8), (out, view) => {
      this.#exports.prism_city_roads(this.at, out);
      const cells = Array.from(view(Uint8Array, count), (kind, cell) => ({
        x: cell % width,
        y: Math.floor(cell / width),
        type: ROAD_KINDS[kind],
      })).filter(({ type }) => type);
      return {
        revision: this.#exports.prism_city_road_revision(this.at),
        cells,
      };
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

  /** As the game's `RoadSystem.placePath`. */
  buildRoad(path, type) {
    return this.#buffer(path.length * 2 + 1, (at, view) => {
      const numbers = view(Float64Array, path.length * 2 + 1);
      numbers.set(
        path.flatMap(({ x, y }) => [x, y]),
        1,
      );
      const code = this.#exports.prism_city_build_road(
        this.at,
        at + 8,
        path.length,
        ROAD_KINDS.indexOf(type),
        at,
      );
      if (code < 0) throw new Error(`Prism city: unknown road ${type}`);
      const [cost] = view(Float64Array, 1);
      return code === 0
        ? { ok: true, cost }
        : { ok: false, cost, reason: ROAD_REFUSALS[code - 1] };
    });
  }

  /** The kind of road that was there, or null. */
  removeRoad(x, y) {
    return ROAD_KINDS[this.#exports.prism_city_remove_road(this.at, x, y)];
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
