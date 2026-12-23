/** A saved city held in Rust. Free it through the engine when done. */

/** What the map can show on top of the city, as `kind mode` of the game's overlays. */
export const OVERLAYS = [
  "traffic congestion",
  "traffic speed",
  "traffic volume",
  "traffic bottlenecks",
  "service quality",
  "service fire",
  "service police",
  "service healthcare",
  "service education",
  "service garbage",
  "service landfill-readiness",
  "transit none",
  "transit routes",
  "transit access",
  "transit ridership",
  "transit crowding",
  "transit wait",
  "transit reliability",
  "transit mode-share",
  "transit accessibility",
  "economy firm-health",
  "economy jobs",
  "economy production",
  "economy shortages",
  "economy freight-volume",
  "economy freight-routes",
  "economy logistics-delay",
  "economy gateways",
  "economy trade-flow",
  "housing affordability",
  "housing occupancy",
  "housing tenure",
  "housing relocation-pressure",
  "housing redevelopment-pressure",
];

// Order matches RoadKind in engine/prism/city/src/roads.rs. Zero is no road.
export const ROAD_KINDS = [null, "local", "collector", "arterial"];
// Order matches ZoneKind in engine/prism/city/src/zones.rs. Zero is no zone.
const ZONE_KINDS = [null, "residential", "commercial", "industrial"];
// Order matches UtilityKind in engine/prism/city/src/utilities.rs.
const UTILITY_KINDS = [null, "power", "water", "landfill"];
// Order matches ServiceKind in engine/prism/city/src/services.rs.
const SERVICE_KINDS = [
  null,
  "fire_station",
  "police_station",
  "clinic",
  "hospital",
  "elementary_school",
  "landfill",
  "recycling_center",
];
// Order matches Department in engine/prism/city/src/services.rs.
export const DEPARTMENTS = [
  "fire",
  "police",
  "healthcare",
  "education",
  "garbage",
];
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
// Order matches PlaceRefusal in engine/prism/city/src/city.rs.
export const SERVICE_REFUSALS = [
  "service facility ID space exhausted",
  "unbuildable terrain",
  "road occupies cell",
  "cell occupied",
  "road access required",
  "insufficient funds",
];
// Order matches prism_city_place_depot in engine/prism/city/src/abi.rs.
export const STOP_REFUSALS = [
  "transit stop ID space exhausted",
  ...SERVICE_REFUSALS.slice(1),
];
export const DEPOT_REFUSALS = [
  "transit depot ID space exhausted",
  ...SERVICE_REFUSALS.slice(1),
  "clear the zone first",
  "would breach operating reserve",
];
// Order matches the kinds in engine/prism/city/src/abi.rs.
const STOP_KINDS = ["surface_stop", "metro_station"];
const DEPOT_KINDS = ["bus_depot", "rail_yard"];
export const TRANSIT_MODES = ["bus", "brt", "tram", "metro"];
const LINE_SETTINGS = ["headway", "fare", "fleetLimit", "enabled"];
// Order matches StopsRefusal in engine/prism/city/src/transit/mod.rs.
export const LINE_STOPS_REFUSALS = [
  "unknown line",
  "line requires at least two stops",
  "duplicate stop in line",
  "unknown stop",
  "incompatible stop type",
];
// Order matches prism_city_set_curb_rule in engine/prism/city/src/abi.rs.
export const CURB_REFUSALS = [
  "not a road segment",
  "arterial streets carry no curb parking",
  "unknown curb regulation",
];
// Order matches RenewalRefusal in engine/prism/city/src/city.rs.
export const RENEWAL_REFUSALS = [
  "asset unavailable",
  "renewal not needed",
  "quote changed",
  "insufficient funds",
];
// Order matches ResurfaceRefusal in engine/prism/city/src/city/streets.rs.
export const RESURFACE_REFUSALS = [
  "no connected road links",
  "no resurfacing needed",
  "insufficient funds",
];
// Order matches WorksRefusal in engine/prism/city/src/obstructions.rs.
export const WORKS_REFUSALS = [
  "Choose a road link touching this cell.",
  "There is no active work zone on this link.",
  "Work zones last 10 to 120 whole simulation ticks.",
  "This link already has a work zone.",
  "At most eight work zones can run at once.",
];
// Order matches ClosingRefusal in engine/prism/city/src/service_reports.rs.
export const CLOSING_REFUSALS = [
  "Landfill unavailable.",
  "Queued or buried waste must remain on site.",
  "A landfill vehicle has not returned to idle service.",
  "A current or retained service job still references this landfill.",
  "Reachable staffed replacement landfill throughput is insufficient.",
];
// Order matches IsolationRefusal in engine/prism/city/src/city.rs.
const ISOLATION_REFUSALS = [
  "Select a live power station.",
  "This station has no alternate feeder frontage.",
];
const JUNCTION_CONTROLS = ["stop", "signal"];
// Order matches ControlRefusal in engine/prism/city/src/junctions.rs, and then
// comes what prism_city_set_signal_timing adds.
export const CONTROL_REFUSALS = [
  "not a road junction",
  "only intersections of three or more roads take signals",
  "invalid timing",
];
// The code for parcels that cannot be made, where the game throws.
const SURVEY_FAILED = ROAD_REFUSALS.length + 1;

// Order matches `prism_game_panel` in engine/prism/game/src/abi.rs.
export const PANELS = [
  "economy",
  "policy",
  "transit operations",
  "fares",
  "housing",
  "people",
  "finance",
  "hud",
  "depot reserve",
  "cash audit",
  "cash statement",
  "road access",
];

// Order matches `TOOLS` in engine/prism/game/src/tools.rs.
export const TOOLS = [
  "inspect",
  "road-local",
  "road-collector",
  "road-arterial",
  "traffic-signal",
  "zone-residential",
  "zone-commercial",
  "zone-industrial",
  "power",
  "water",
  "landfill",
  "service-fire",
  "service-police",
  "service-clinic",
  "service-hospital",
  "service-school",
  "service-landfill",
  "service-recycling",
  "transit-stop",
  "transit-metro-station",
  "transit-bus-depot",
  "transit-rail-yard",
  "bulldoze",
];

// Order matches `prism_game_control` in engine/prism/game/src/abi.rs.
export const CONTROLS = [
  "renewals",
  "landfill",
  "resurfacing",
  "road works",
  "left turns",
  "feeder",
  "stop journey",
  "parcel journey",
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

  /** Reads the JSON that a call hands over. */
  #text(call) {
    return JSON.parse(this.#plainText(call));
  }

  /** Reads the text that a call hands over, and frees it. */
  #plainText(call) {
    const { memory, prism_city_text_free } = this.#exports;
    return this.#buffer(1, (out, view) => {
      const text = call(out);
      if (text === 0) throw new Error("Prism city: nothing to read");
      const [length] = view(Uint32Array, 1);
      try {
        const bytes = new Uint8Array(memory.buffer, text, length);
        return new TextDecoder().decode(bytes);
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

  /** As the game's `placeServiceFacility`, without the cost. */
  placeService(type, x, y) {
    const kind = SERVICE_KINDS.indexOf(type);
    const code = this.#exports.prism_city_place_service(this.at, kind, x, y);
    if (code < 0) throw new Error("Prism city: unknown service");
    return code === 0
      ? { ok: true }
      : { ok: false, reason: SERVICE_REFUSALS[code - 1] };
  }

  /** As the game's `placeStop`, without the cost. */
  placeStop(type, x, y) {
    const kind = STOP_KINDS.indexOf(type);
    const code = this.#exports.prism_city_place_stop(this.at, kind, x, y);
    if (code < 0) throw new Error("Prism city: unknown stop");
    return code === 0
      ? { ok: true }
      : { ok: false, reason: STOP_REFUSALS[code - 1] };
  }

  /** As the game's `placeTransitDepot`, without the cost. */
  placeDepot(type, x, y) {
    const kind = DEPOT_KINDS.indexOf(type);
    const code = this.#exports.prism_city_place_depot(this.at, kind, x, y);
    if (code < 0) throw new Error("Prism city: unknown depot");
    return code === 0
      ? { ok: true }
      : { ok: false, reason: DEPOT_REFUSALS[code - 1] };
  }

  /** The number of a new line. */
  createLine(mode, name = "") {
    const kind = TRANSIT_MODES.indexOf(mode);
    const line = this.#withText(name, (at, length) =>
      this.#exports.prism_city_create_line(this.at, kind, at, length),
    );
    if (line === 0) throw new Error("Prism city: no such line");
    return line;
  }

  /** As the game's `setTransitLineStops`, with numbers for names. */
  setLineStops(line, stops) {
    const code = this.#buffer(Math.max(1, stops.length), (at, view) => {
      view(Float64Array, stops.length).set(stops);
      return this.#exports.prism_city_set_line_stops(
        this.at,
        line,
        at,
        stops.length,
      );
    });
    return code === 0
      ? { ok: true }
      : { ok: false, reason: LINE_STOPS_REFUSALS[code - 1] };
  }

  /** Sets the headway, fare, fleet limit or whether a line runs. Returns it. */
  setLine(line, setting, value) {
    const code = LINE_SETTINGS.indexOf(setting);
    const set = this.#exports.prism_city_set_line(this.at, line, code, value);
    if (Number.isNaN(set)) throw new Error("Prism city: no such line");
    return setting === "enabled" ? set === 1 : set;
  }

  /** Lets a `TransitPassengerCohort` wait. Returns whether it is valid. */
  queuePassengers(cohort) {
    const accepted = this.#withText(JSON.stringify(cohort), (at, length) =>
      this.#exports.prism_city_queue_passengers(this.at, at, length),
    );
    return Boolean(accepted);
  }

  /** Moves the clock to a tick, then runs all lines. */
  stepTransit(tick) {
    if (!this.#exports.prism_city_step_transit(this.at, tick))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /** As a save has it, but with ledgers and schedules for all lines. */
  transit() {
    const { prism_city_transit } = this.#exports;
    return this.#text((out) => prism_city_transit(this.at, out));
  }

  /** Moves the clock to a tick, then lets cars park and leave. */
  advanceParking(tick) {
    if (!this.#exports.prism_city_advance_parking(this.at, tick))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /** As the game's `setParkingMeterRate`. Returns whether the rate is valid. */
  setMeterRate(rate) {
    return Boolean(this.#exports.prism_city_set_meter_rate(this.at, rate));
  }

  /** As the game's `setCurbRegulationAt`. */
  setCurbRule(x, y, rule) {
    const code = this.#withText(JSON.stringify(rule), (at, length) =>
      this.#exports.prism_city_set_curb_rule(this.at, x, y, at, length),
    );
    return code === 0
      ? { ok: true }
      : { ok: false, reason: CURB_REFUSALS[code - 1] };
  }

  /** What a driver finds at the building on a cell, or `null` without limits. */
  parkingSupply(cell) {
    const { prism_city_parking_supply } = this.#exports;
    return this.#buffer(3, (at, view) => {
      if (!prism_city_parking_supply(this.at, cell, at)) return null;
      const [available, pricePerTrip, searchPenaltyTicks] = view(
        Float64Array,
        3,
      );
      return { available, pricePerTrip, searchPenaltyTicks };
    });
  }

  /** Keeps a place at the building on a cell for the car of a trip, if it can. */
  reserveParking(cell, trip) {
    const kept = this.#withText(trip, (at, length) =>
      this.#exports.prism_city_reserve_parking(this.at, cell, at, length),
    );
    return Boolean(kept);
  }

  /** As a save has it. */
  parking() {
    const { prism_city_parking } = this.#exports;
    return this.#text((out) => prism_city_parking(this.at, out));
  }

  /**
   * Moves the clock to a tick, then lets cars park and leave, wears streets down, lets
   * crashes happen, and works out how long streets take now.
   */
  prepareStreets(tick) {
    if (!this.#exports.prism_city_prepare_streets(this.at, tick))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /**
   * `incidents` and `pavementWear` as in a save, how long carriageways take as `costs`,
   * `junctions` and `crashes` for the map, and when the next road works end. Closed
   * streets cost `null`.
   */
  streets() {
    const { prism_city_streets } = this.#exports;
    return this.#text((out) => prism_city_streets(this.at, out));
  }

  /** The wear of the streets at a cell, and `works` for road works with detours. */
  streetsAt(x, y) {
    const { prism_city_streets_at } = this.#exports;
    return this.#text((out) => prism_city_streets_at(this.at, x, y, out));
  }

  /** As the game's `resurfaceRoadAt`. */
  resurface(x, y) {
    return this.#buffer(1, (at, view) => {
      const code = this.#exports.prism_city_resurface(this.at, x, y, at);
      const [cost] = view(Uint32Array, 1);
      return code === 0
        ? { ok: true, cost }
        : { ok: false, cost, reason: RESURFACE_REFUSALS[code - 1] };
    });
  }

  /** Road works between two cells for some ticks, or none any more for `null`. */
  setRoadWorks(from, to, duration) {
    const code = this.#exports.prism_city_set_road_works(
      this.at,
      from.x,
      from.y,
      to.x,
      to.y,
      duration ?? NaN,
    );
    return code === 0
      ? { ok: true }
      : { ok: false, reason: WORKS_REFUSALS[code - 1] };
  }

  /** Moves the clock to a tick, then runs transit and sends people on trips. */
  stepTravel(tick) {
    if (!this.#exports.prism_city_step_travel(this.at, tick))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /**
   * How people travel: `saved` as in a save, the game's mobility snapshot as `report`,
   * and the last `journeys` on foot or by bicycle.
   */
  travel() {
    const { prism_city_travel } = this.#exports;
    return this.#text((out) => prism_city_travel(this.at, out));
  }

  /** As the mobility scheduler's `consumeFiscalDelta`. */
  settleTransit() {
    return this.#buffer(2, (at, view) => {
      this.#exports.prism_city_settle_transit(this.at, at);
      const [operatingCost, fareRevenue] = view(Float64Array, 2);
      return { operatingCost, fareRevenue };
    });
  }

  /** As the game's `setServiceFunding`. */
  setFunding(department, percent) {
    const code = DEPARTMENTS.indexOf(department) + 1;
    return this.#exports.prism_city_set_funding(this.at, code, percent);
  }

  /** The share of the services' running costs that the city could pay. */
  setPaymentRatio(ratio) {
    this.#exports.prism_city_set_payment_ratio(this.at, ratio);
  }

  /**
   * Moves the clock to a tick, runs a shift if one is due and moves patients on.
   * Returns whether there was a shift.
   */
  runServices(tick, { unemployedResidents, residents }) {
    const { prism_city_run_services } = this.#exports;
    const code = prism_city_run_services(
      this.at,
      tick,
      unemployedResidents,
      residents,
    );
    if (code < 0) throw new Error("Prism city: invalid tick or residents");
    this.tick = tick;
    return code === 1;
  }

  /** Whether the facility at a cell took the waste. */
  deliverWaste(x, y, amount) {
    const { prism_city_deliver_waste } = this.#exports;
    return prism_city_deliver_waste(this.at, x, y, amount) === 1;
  }

  /** Works through waste for a tick. Returns how much is gone for good. */
  processWaste() {
    return this.#exports.prism_city_process_waste(this.at);
  }

  /** Whether the facility at a cell took a patient from an ambulance. */
  admitPatient(x, y, severity) {
    const { prism_city_admit_patient } = this.#exports;
    return prism_city_admit_patient(this.at, x, y, severity) === 1;
  }

  /** As the game's `renewServiceFacilityAsset`, with a cost only if it was paid. */
  renewService(quote) {
    const { prism_city_renew_service } = this.#exports;
    const result = this.#withText(JSON.stringify(quote), (at, length) =>
      prism_city_renew_service(this.at, at, length),
    );
    if (result < -RENEWAL_REFUSALS.length)
      throw new Error("Prism city: invalid quote");
    return result < 0
      ? { ok: false, reason: RENEWAL_REFUSALS[-result - 1] }
      : { ok: true, cost: result };
  }

  /** As the game's `decommissionEmptyLandfill`. */
  closeLandfill(name) {
    const { prism_city_close_landfill } = this.#exports;
    const code = this.#withText(name, (at, length) =>
      prism_city_close_landfill(this.at, at, length),
    );
    return code === 0
      ? { ok: true }
      : { ok: false, reason: CLOSING_REFUSALS[code - 1] };
  }

  /**
   * What to renew first, in one district or in the whole city: how many there are,
   * and quotes for the most worn ones.
   */
  renewals(district = "") {
    const { prism_city_renewals } = this.#exports;
    return this.#withText(district, (at, length) =>
      this.#text((out) => prism_city_renewals(this.at, at, length, out)),
    );
  }

  /** How each district is served, with departments in the order of `DEPARTMENTS`. */
  districtReports() {
    const { prism_city_district_reports } = this.#exports;
    return this.#text((out) => prism_city_district_reports(this.at, out));
  }

  /** The services, with staff, patients and waste, as `SavedServices`. */
  services() {
    const { prism_city_services } = this.#exports;
    return this.#text((out) => prism_city_services(this.at, out));
  }

  /**
   * How well each facility, in the order they were built, and each department,
   * in the order of `DEPARTMENTS`, works.
   */
  serviceReport() {
    const { prism_city_service_report } = this.#exports;
    return this.#text((out) => prism_city_service_report(this.at, out));
  }

  /** As the game's `bulldozeAt`, but `rehome` has to find homes for those who lost them. */
  bulldozeAt(x, y) {
    return this.#cleared(this.#exports.prism_city_clear(this.at, x, y));
  }

  /** As the game's `bulldozeAt`. */
  tearDown(x, y) {
    return this.#cleared(this.#exports.prism_city_tear_down(this.at, x, y));
  }

  #cleared(code) {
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

  /** As the game's `setJunctionControl`, by cell. */
  setJunctionControl(x, y, control) {
    const kind = JUNCTION_CONTROLS.indexOf(control);
    const { prism_city_set_junction_control } = this.#exports;
    const code = prism_city_set_junction_control(this.at, x, y, kind);
    if (code < 0) throw new Error("Prism city: unknown control");
    return code === 0
      ? { ok: true }
      : { ok: false, reason: CONTROL_REFUSALS[code - 1] };
  }

  /** As the game's `setJunctionSignalTiming`, with one reason for all timings. */
  setSignalTiming(x, y, timing) {
    const { prism_city_set_signal_timing } = this.#exports;
    const code = this.#withText(JSON.stringify(timing), (at, length) =>
      prism_city_set_signal_timing(this.at, x, y, at, length),
    );
    return code === 0
      ? { ok: true }
      : { ok: false, reason: CONTROL_REFUSALS[code - 1] };
  }

  /** Lets a vehicle wait to make a turn, by position. */
  enqueueVehicle(turn, vehicle) {
    const { prism_city_enqueue_vehicle } = this.#exports;
    const isValid = this.#withText(JSON.stringify(vehicle), (at, length) =>
      prism_city_enqueue_vehicle(this.at, turn, at, length),
    );
    if (!isValid) throw new Error("Prism city: invalid turn or vehicle");
  }

  removeVehicle(name) {
    const { prism_city_remove_vehicle } = this.#exports;
    this.#withText(name, (at, length) =>
      prism_city_remove_vehicle(this.at, at, length),
    );
  }

  /**
   * Lets vehicles through a junction, by position. Returns the names of those that
   * may go. `openShares` has one number per carriageway.
   */
  stepJunction(junction, tick, openShares) {
    const { prism_city_step_junction } = this.#exports;
    return this.#buffer(openShares.length, (at, view) => {
      view(Float64Array, openShares.length).set(openShares);
      return this.#text((out) =>
        prism_city_step_junction(this.at, junction, tick, at, out),
      );
    });
  }

  /** As a save's `transportation3R.intersections`. */
  junctions() {
    const { prism_city_junctions } = this.#exports;
    return this.#text((out) => prism_city_junctions(this.at, out));
  }

  /**
   * Measures how well services reach the buildings in use. `input` is a
   * `ServiceInput` of `city.rs`. Streets are as `setStreetCosts` left them. The lists in the answer belong to its `cells`.
   */
  reviewServices(input) {
    const { prism_city_review_services } = this.#exports;
    return this.#withText(JSON.stringify(input), (at, length) =>
      this.#text((out) => prism_city_review_services(this.at, at, length, out)),
    );
  }

  /**
   * How likely each building in use is to burn, as pairs of a cell and the risk.
   * `unresolved` has the severity of open fires at each cell.
   */
  fireRisks(residents, tick, unresolved) {
    const { prism_city_fire_risks } = this.#exports;
    return this.#buffer(unresolved.length, (at, view) => {
      view(Float64Array, unresolved.length).set(unresolved);
      return this.#text((out) =>
        prism_city_fire_risks(this.at, residents, tick, at, out),
      );
    });
  }

  /** Sets how long each carriageway takes, in ticks. Below zero, it is closed. */
  setStreetCosts(costs) {
    const { prism_city_set_street_costs } = this.#exports;
    const isValid = this.#buffer(costs.length, (at, view) => {
      view(Float64Array, costs.length).set(costs);
      return prism_city_set_street_costs(this.at, at, costs.length);
    });
    if (!isValid) throw new Error("Prism city: one cost per carriageway");
  }

  /** Moves service vehicles on by a tick, with what follows from it. */
  stepFieldServices(tick) {
    if (!this.#exports.prism_city_step_field_services(this.at, tick))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /**
   * What services do every ten ticks: waste piles up, emergencies happen, vehicles
   * leave, and everything is measured. `input` is a `RoundInput` of `city.rs`.
   */
  runServiceRound(tick, input) {
    const { prism_city_run_service_round } = this.#exports;
    const round = this.#withText(JSON.stringify(input), (at, length) =>
      this.#text((out) =>
        prism_city_run_service_round(this.at, tick, at, length, out),
      ),
    );
    this.tick = tick;
    return round;
  }

  /** As a save's `services`, without the facilities. */
  fieldServices() {
    const { prism_city_field_services } = this.#exports;
    return this.#text((out) => prism_city_field_services(this.at, out));
  }

  /** Lets people come or leave, by how attractive the city is, from 0 to 1. */
  grow(attractiveness) {
    this.#exports.prism_city_grow(this.at, attractiveness);
  }

  /** Sets what homes cost. `market` is a `HousingMarket` of `city.rs`. */
  quoteHomes(market) {
    const { prism_city_quote_homes } = this.#exports;
    const isValid = this.#withText(JSON.stringify(market), (at, length) =>
      prism_city_quote_homes(this.at, at, length),
    );
    if (!isValid) throw new Error("Prism city: invalid housing market");
  }

  /** Finds homes for the population, and lets "forced" or "free" ones move. */
  settleResidents(moves = "if needed") {
    const { prism_city_settle_residents } = this.#exports;
    const code = ["if needed", "forced", "free"].indexOf(moves);
    prism_city_settle_residents(this.at, code);
  }

  /** Makes households move with the residents. */
  followResidents() {
    this.#exports.prism_city_follow_residents(this.at);
  }

  /** The month up to a tick, in income and costs. */
  settleHouseholds(tick, employment) {
    const { prism_city_settle_households } = this.#exports;
    if (!prism_city_settle_households(this.at, tick, employment))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /**
   * A month of births, deaths and other events. `schooling` is the share of those who
   * study that can graduate.
   */
  runLifeCycle(tick, schooling) {
    const { prism_city_run_life_cycle } = this.#exports;
    if (!prism_city_run_life_cycle(this.at, tick, schooling))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /** One of the `PANELS`, as HTML or text. */
  panel(name) {
    const { prism_game_panel } = this.#exports;
    const panel = PANELS.indexOf(name);
    return this.#plainText((out) => prism_game_panel(this.at, panel, out));
  }

  /** What the Inspector says about a cell: the kind, the title and the lines. */
  inspectCell(cell) {
    const { prism_game_inspect_cell } = this.#exports;
    return this.#plainText((out) =>
      prism_game_inspect_cell(this.at, cell, out),
    );
  }

  /** The parcel in the middle of a cell as HTML, or null. */
  inspectParcel(cell) {
    const { prism_game_inspect_parcel } = this.#exports;
    const html = this.#plainText((out) =>
      prism_game_inspect_parcel(this.at, cell, out),
    );
    return html || null;
  }

  /** The same as `inspectCell` for a transit line or vehicle by its name. */
  inspectTransit(name) {
    const { prism_game_inspect_transit } = this.#exports;
    const [kind, number] = name.split(":");
    const isVehicle = kind === "transit-vehicle" ? 1 : 0;
    return this.#plainText((out) =>
      prism_game_inspect_transit(this.at, Number(number), isVehicle, out),
    );
  }

  /** The forms for earthworks, signals and parking at a cell. Empty where there is none. */
  editors(cell, draft) {
    const { prism_game_editors } = this.#exports;
    return this.#withDraft(draft, (text, length) =>
      this.#plainText((out) =>
        prism_game_editors(this.at, cell, text, length, out),
      ),
    ).split("\n");
  }

  /** As the game's `sculptTerrain`, for what the player typed. */
  sculpt(x, y, draft) {
    const { prism_game_sculpt } = this.#exports;
    const reason = this.#withDraft(draft, (text, length) =>
      this.#plainText((out) =>
        prism_game_sculpt(this.at, x, y, text, length, out),
      ),
    );
    return reason ? { ok: false, reason } : { ok: true };
  }

  #withDraft({ operation, amountMeters, radius }, use) {
    return this.#withText([operation, amountMeters, radius].join("\n"), use);
  }

  /** How each district is served, six lines each. */
  districts() {
    const { prism_game_districts } = this.#exports;
    const text = this.#plainText((out) => prism_game_districts(this.at, out));
    return text ? text.split("\n") : [];
  }

  /** What a journey between two stops would take now, by line. */
  stopJourney(from, to, isGentle) {
    const { prism_game_stop_journey } = this.#exports;
    const [start, end] = [from, to].map((stop) => Number(stop.split(":")[1]));
    const text = this.#plainText((out) =>
      prism_game_stop_journey(this.at, start, end, isGentle ? 1 : 0, out),
    );
    return text.split("\n");
  }

  /** What a journey between two parcels would take now, by line. */
  parcelJourney(from, to) {
    const { prism_game_parcel_journey } = this.#exports;
    const text = this.#withText(`${from}\n${to}`, (names, length) =>
      this.#plainText((out) =>
        prism_game_parcel_journey(this.at, names, length, out),
      ),
    );
    return text.split("\n");
  }

  /** Where people can change to another mode from a stop, by line. */
  transfers(stop) {
    const { prism_game_transfers } = this.#exports;
    const number = Number(stop.split(":")[1]);
    return this.#plainText((out) =>
      prism_game_transfers(this.at, number, out),
    ).split("\n");
  }

  /** What `years` of warming would do to a cell, by line. */
  warming(x, y, years, scenario) {
    const { prism_game_warming } = this.#exports;
    const code = ["baseline", "moderate", "high"].indexOf(scenario);
    return this.#plainText((out) =>
      prism_game_warming(this.at, x, y, years, code, out),
    ).split("\n");
  }

  /** What a storm would do to a cell with more or less of it sealed, by line. */
  storm(x, y, { rain, hours, cover }) {
    const { prism_game_storm } = this.#exports;
    return this.#plainText((out) =>
      prism_game_storm(this.at, x, y, rain, hours, cover, out),
    ).split("\n");
  }

  /** What a view from `OVERLAYS` shows on the map: the legend, and a mark by line. */
  overlay(view) {
    const { prism_game_overlay } = this.#exports;
    return this.#plainText((out) =>
      prism_game_overlay(this.at, OVERLAYS.indexOf(view), out),
    ).split("\n");
  }

  /**
   * What buildings pay, or would pay with other rates by zone, as HTML. Null if a rate is
   * invalid.
   */
  taxPreview(draft) {
    const { prism_game_taxes } = this.#exports;
    const read = (rates) =>
      this.#plainText((out) => prism_game_taxes(this.at, rates, out));
    if (!draft) return read(0);
    const { residential, commercial, industrial } = draft;
    const rates = [residential, commercial, industrial];
    if (!rates.every((rate) => rate >= 0 && rate <= 0.25)) return null;
    return this.#buffer(rates.length, (at, view) => {
      view(Float64Array, rates.length).set(rates);
      return read(at);
    });
  }

  /** What developers offered for the place in a cell as HTML. `parcel` can be null. */
  auction(cell, parcel) {
    const { prism_game_auction } = this.#exports;
    return this.#withText(parcel ?? "", (name, length) =>
      this.#plainText((out) =>
        prism_game_auction(this.at, cell, name, length, out),
      ),
    );
  }

  /** A page of the loans of those who own homes in a cell, as HTML. */
  loans(cell, page) {
    const { prism_game_loans } = this.#exports;
    return this.#plainText((out) => prism_game_loans(this.at, cell, page, out));
  }

  /** Accepts the offer at a position on such a page. Returns why not, or an empty text. */
  replaceLoan(cell, page, position) {
    const { prism_game_replace_loan } = this.#exports;
    return this.#plainText((out) =>
      prism_game_replace_loan(this.at, cell, page, position, out),
    );
  }

  /**
   * All trouble that players should know about, as names and texts, and the last bad crash
   * after a tick, as the tick and the text.
   */
  alerts(crashTick) {
    const { prism_game_alerts } = this.#exports;
    const text = this.#plainText((out) =>
      prism_game_alerts(this.at, crashTick, out),
    );
    const lines = text.split("\n").map((line) => line.split("\t"));
    const [tick, crash] = lines.pop();
    return { alerts: lines, crash: crash ? [Number(tick), crash] : null };
  }

  /** Uses a tool of `TOOLS` from one cell to another, or on the last one. */
  useTool(tool, from, to) {
    const { prism_game_use_tool } = this.#exports;
    const position = TOOLS.indexOf(tool);
    const text = this.#plainText((out) =>
      prism_game_use_tool(this.at, position, from, to, out),
    );
    return { ok: text.startsWith("+"), message: text.slice(1) };
  }

  /** How many cells between two corners a zone would go on, and how many others. */
  zoneArea(tool, from, to) {
    const { prism_game_zone_area } = this.#exports;
    const position = TOOLS.indexOf(tool);
    return this.#plainText((out) =>
      prism_game_zone_area(this.at, position, from, to, out),
    )
      .split(" ")
      .map(Number);
  }

  /** What the page shows of a line by its number, which may be 0 for none. */
  lineForm(line) {
    const { prism_game_line_form } = this.#exports;
    return this.#plainText((out) => prism_game_line_form(this.at, line, out));
  }

  /** Adds a stop to a line, or takes it out. Returns why not, or nothing. */
  changeLineStop(line, stop, isKept) {
    const { prism_game_line_stop } = this.#exports;
    return this.#plainText((out) =>
      prism_game_line_stop(this.at, line, stop, isKept, out),
    );
  }

  /** Changes all settings of a line. Returns why not, or nothing. */
  configureLine(line, { headwayTicks, fare, fleetLimit, enabled }) {
    const { prism_game_set_line } = this.#exports;
    return this.#plainText((out) =>
      prism_game_set_line(
        this.at,
        line,
        headwayTicks,
        fare,
        fleetLimit,
        enabled,
        out,
      ),
    );
  }

  /** What players can change about a cell as HTML, by a name from `CONTROLS`. */
  control(name, cell) {
    const { prism_game_control } = this.#exports;
    return this.#plainText((out) =>
      prism_game_control(this.at, cell, CONTROLS.indexOf(name), out),
    );
  }

  /** How the district at a position is served and what to renew there, as HTML. */
  districtPage(cell, shown = -1, isCitywide = false) {
    const { prism_game_district_page } = this.#exports;
    return this.#plainText((out) =>
      prism_game_district_page(this.at, cell, shown, isCitywide, out),
    );
  }

  /** What is on the map, as arrays of texts. `show` comes from `openSights`. */
  scene(show, turn, ms) {
    const { prism_game_scene } = this.#exports;
    const text = this.#plainText((out) =>
      prism_game_scene(show, this.at, turn, ms, out),
    );
    return text.split("\n").map((line) => line.split("\t"));
  }

  /** Remembers who crosses which street on the map. */
  openSights() {
    const { prism_game_sights, prism_game_sights_free } = this.#exports;
    const at = prism_game_sights();
    return { at, free: () => prism_game_sights_free(at) };
  }

  /** The map as players see it. `frame` returns what is drawn, by line. */
  openMap() {
    const {
      prism_game_show,
      prism_game_show_free,
      prism_game_look,
      prism_game_frame,
    } = this.#exports;
    const at = prism_game_show();
    const look = (action, x, y, by) =>
      prism_game_look(at, action, x, y, by ?? 0);
    return {
      loadSheet: (sheet) => look(4, sheet, 0),
      move: (x, y) => look(0, x, y),
      zoom: (x, y, factor) => look(1, x, y, factor),
      rotate: (x, y, isClockwise) => look(2, x, y, isClockwise ? 1 : -1),
      frame: (wish) => {
        const numbers = [
          OVERLAYS.indexOf(wish.overlay),
          wish.parcel ?? -1,
          wish.selected ?? -1,
          wish.speed,
          wish.tickShare,
          wish.now,
          wish.isStill ? 1 : 0,
          wish.width,
          wish.height,
          wish.edits,
          ...wish.path,
        ];
        const text = this.#withText(numbers.join(" "), (wish, length) =>
          this.#plainText((out) =>
            prism_game_frame(at, this.at, wish, length, out),
          ),
        );
        return text.split("\n");
      },
      free: () => prism_game_show_free(at),
    };
  }

  /** The names, sheets and places of all pictures. */
  pictures(show) {
    const { prism_game_pictures } = this.#exports;
    const text = this.#plainText((out) => prism_game_pictures(show, out));
    return text.split("\n").map((line) => line.split("\t"));
  }

  /** What closing the street between two cells would mean. */
  closure(from, to) {
    const { prism_game_closure } = this.#exports;
    return this.#plainText((out) => prism_game_closure(this.at, from, to, out));
  }

  /** Remembers who has a home now, and returns what changed since then as HTML. */
  pinHousing() {
    const {
      prism_game_housing,
      prism_game_housing_changes,
      prism_game_housing_free,
    } = this.#exports;
    const before = prism_game_housing(this.at);
    return {
      changes: () =>
        this.#plainText((out) =>
          prism_game_housing_changes(before, this.at, out),
        ),
      free: () => prism_game_housing_free(before),
    };
  }

  /** The whole city as a save that the game can load. */
  save() {
    const { prism_city_save } = this.#exports;
    return this.#text((out) => prism_city_save(this.at, out));
  }

  /** As a save's `population` and its fields about homes and households. */
  people() {
    const { prism_city_people } = this.#exports;
    return this.#text((out) => prism_city_people(this.at, out));
  }

  /** What follows from the people, a `PeopleReport` of `abi.rs`. */
  peopleReport(employment) {
    const { prism_city_people_report } = this.#exports;
    return this.#text((out) =>
      prism_city_people_report(this.at, employment, out),
    );
  }

  /** Businesses, jobs and freight in a tick. `input` is an `EconomyInput` in Rust. */
  runEconomy(tick, input) {
    const { prism_city_run_economy } = this.#exports;
    const isValid = this.#withText(JSON.stringify(input), (at, length) =>
      prism_city_run_economy(this.at, tick, at, length),
    );
    if (!isValid) throw new Error("Prism city: invalid economy input");
    this.tick = tick;
  }

  /** As a save's fields about businesses and unemployment. */
  economy() {
    const { prism_city_economy } = this.#exports;
    return this.#text((out) => prism_city_economy(this.at, out));
  }

  /** What follows from businesses, a `BusinessReport` of `abi.rs`. */
  economyReport() {
    const { prism_city_economy_report } = this.#exports;
    return this.#text((out) => prism_city_economy_report(this.at, out));
  }

  /**
   * Taxes, bills, demand, and people who come, leave or move. `input` is a `CityInput`
   * in Rust.
   */
  runRound(tick, input) {
    const { prism_city_run_round } = this.#exports;
    const isValid = this.#withText(JSON.stringify(input), (at, length) =>
      prism_city_run_round(this.at, tick, at, length),
    );
    if (!isValid) throw new Error("Prism city: invalid round");
    this.tick = tick;
  }

  /**
   * Lets developers compete for places to build, and starts what has a permit and a
   * loan.
   */
  build(tick, personAccessibility) {
    const { prism_city_build } = this.#exports;
    if (!prism_city_build(this.at, tick, personAccessibility))
      throw new Error("Prism city: invalid auction");
    this.tick = tick;
  }

  /** Lets one tick pass. */
  step() {
    if (!this.#exports.prism_city_step(this.at))
      throw new Error("Prism city: the tick failed");
    this.tick += 1;
  }

  /** Finds homes for those whose building is gone. */
  rehome(personAccessibility) {
    if (!this.#exports.prism_city_rehome(this.at, personAccessibility))
      throw new Error("Prism city: invalid accessibility");
  }

  /** A month of land sales, rents and loans. */
  runPropertyMonth(tick) {
    if (!this.#exports.prism_city_run_property_month(this.at, tick))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /** Owners, homes for sale, loans and permits, under their names in a save. */
  property() {
    return this.#text((out) => this.#exports.prism_city_property(this.at, out));
  }

  /** Goes on with renovations. */
  advanceRenovations(tick) {
    if (!this.#exports.prism_city_advance_renovations(this.at, tick))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /** Lets buildings age. */
  ageBuildings(tick) {
    if (!this.#exports.prism_city_age_buildings(this.at, tick))
      throw new Error("Prism city: buildings cannot age");
    this.tick = tick;
  }

  /** A year of the land market. */
  runLandMarket(tick, personAccessibility) {
    const { prism_city_run_land_market } = this.#exports;
    if (!prism_city_run_land_market(this.at, tick, personAccessibility))
      throw new Error("Prism city: the land market cannot run");
    this.tick = tick;
  }

  /** What happened to buildings and land, a `RenewalReport` of `city/renewal.rs`. */
  renewal() {
    return this.#text((out) => this.#exports.prism_city_renewal(this.at, out));
  }

  /** Opens finished buildings, and pays developers back. */
  advanceProjects(tick) {
    if (!this.#exports.prism_city_advance_projects(this.at, tick))
      throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /** Makes what stands on parcels match the buildings on lots, at the end of a tick. */
  settleBuildings() {
    this.#exports.prism_city_settle_buildings(this.at);
  }

  /** Who builds what, a `BuildingReport` of `abi.rs`. */
  projects(personAccessibility) {
    const { prism_city_projects } = this.#exports;
    return this.#text((out) =>
      prism_city_projects(this.at, personAccessibility, out),
    );
  }

  /** Sets the tax rate of each zone. */
  setTaxes(rates) {
    const { prism_city_set_taxes } = this.#exports;
    const isValid = this.#withText(JSON.stringify(rates), (at, length) =>
      prism_city_set_taxes(this.at, at, length),
    );
    if (!isValid) throw new Error("Prism city: invalid taxes");
  }

  /** Sets the rules for builders, all of a save's `developmentPolicy`. */
  setPolicy(policy) {
    const { prism_city_set_policy } = this.#exports;
    const isValid = this.#withText(JSON.stringify(policy), (at, length) =>
      prism_city_set_policy(this.at, at, length),
    );
    if (!isValid) throw new Error("Prism city: invalid policy");
  }

  /** Sets the policy, as the game's `setDevelopmentPolicy`. */
  changePolicy(policy) {
    const { prism_city_change_policy } = this.#exports;
    const isValid = this.#withText(JSON.stringify(policy), (at, length) =>
      prism_city_change_policy(this.at, at, length),
    );
    if (!isValid) throw new Error("Prism city: invalid policy");
  }

  operatingCredit() {
    const { prism_city_operating_credit } = this.#exports;
    return this.#text((out) => prism_city_operating_credit(this.at, out));
  }

  /** The budget and the value of land, a `FinanceReport` of `abi.rs`. */
  finances(personAccessibility) {
    const { prism_city_finances } = this.#exports;
    return this.#text((out) =>
      prism_city_finances(this.at, personAccessibility, out),
    );
  }

  /** Sends a car on a trip, whose `route` has carriageways by position. */
  submitTrip(trip) {
    const { prism_city_submit_trip } = this.#exports;
    const isValid = this.#withText(JSON.stringify(trip), (at, length) =>
      prism_city_submit_trip(this.at, at, length),
    );
    if (!isValid) throw new Error("Prism city: invalid trip");
  }

  /**
   * Moves cars on by a tick. `loads` has the travelers in vehicles that the city does
   * not know of, by carriageway. `crossings` says for each junction whether
   * pedestrians cross.
   */
  stepTraffic(tick, { loads, crossings }) {
    const { prism_city_step_traffic } = this.#exports;
    const words = loads.length + Math.ceil(crossings.length / 8);
    const isValid = this.#buffer(words, (at, view) => {
      view(Float64Array, loads.length).set(loads);
      const flags = loads.length * 8;
      view(Uint8Array, flags + crossings.length).set(crossings, flags);
      return prism_city_step_traffic(this.at, tick, at, at + flags);
    });
    if (!isValid) throw new Error("Prism city: invalid tick");
    this.tick = tick;
  }

  /** As a save's `traffic`. */
  traffic() {
    const { prism_city_traffic } = this.#exports;
    return this.#text((out) => prism_city_traffic(this.at, out));
  }

  /**
   * How full the `streets` are, by carriageway, and the game's traffic snapshot as
   * `report`.
   */
  congestion() {
    const { prism_city_congestion } = this.#exports;
    return this.#text((out) => prism_city_congestion(this.at, out));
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
    const { prism_city_credit } = this.#exports;
    const code = this.#withText(reason, (at, length) =>
      prism_city_credit(this.at, amount, at, length),
    );
    if (code !== 0) throw new Error("Prism city: invalid credit");
  }

  /** Lends `use` a text and its length in bytes. */
  #withText(text, use) {
    const bytes = new TextEncoder().encode(text);
    return this.#buffer(Math.ceil(bytes.length / 8), (at, view) => {
      view(Uint8Array, bytes.length).set(bytes);
      return use(at, bytes.length);
    });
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
