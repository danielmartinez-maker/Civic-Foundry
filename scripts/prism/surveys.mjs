/** Climate and surveys of a cell, answered by Rust in the game's shapes. */

// Every list follows the codes of the enum it is named after, in
// engine/prism/world/src/.
const SEASONS = ["winter", "spring", "summer", "autumn"];
const BARRIERS = [undefined, "road", "building"];
const DIG_LIMITS = [
  "permanent water prevents a dry cut",
  "groundwater limits dry excavation",
  "bedrock limits the upper material stratum",
  "contamination requires separate material handling",
];
const OUTLET_KINDS = ["map edge", "internal", "lake", "river", "coast"];
const REJECTIONS = [
  "terrain-surface-water",
  "terrain-steep-slope",
  "terrain-unbuildable",
];
const CONSTRAINTS = [
  "terrain-steep-grading",
  "terrain-weak-bearing",
  "terrain-shallow-groundwater",
  "terrain-contamination",
  "terrain-flood-exposure",
];
const PREVIEW_ERRORS = ["map-too-large", "open-water", "invalid-input"];
/** Every word that surveys can answer with. */
export const ANSWERS = {
  BARRIERS,
  DIG_LIMITS,
  OUTLET_KINDS,
  REJECTIONS,
  CONSTRAINTS,
  PREVIEW_ERRORS,
};
const SCENARIOS = ["baseline", "moderate", "high"];
const NOWHERE = -1;

const listed = (names, bits) => names.filter((_, code) => bits & (1 << code));

export class Surveys {
  #exports;
  #world;
  #out;
  #cells;

  /** `world` is one that the engine holds. Call `free` when done with it. */
  constructor(exports, world) {
    this.#exports = exports;
    this.#world = world;
    this.#out = exports.prism_alloc(exports.prism_survey_len());
    this.#cells = exports.prism_alloc(Math.ceil(world.count / 8));
  }

  free() {
    const { prism_free, prism_survey_len } = this.#exports;
    prism_free(this.#out, prism_survey_len());
    prism_free(this.#cells, Math.ceil(this.#world.count / 8));
  }

  weather(tick, wetness) {
    const [season, referenceTemperatureC] = this.#ask("prism_world_weather", [
      tick,
      wetness,
    ]);
    return { season: SEASONS[season], wetness, referenceTemperatureC };
  }

  /** `developed` has one flag per cell. */
  heat(x, y, weather, developed) {
    const values = this.#ask("prism_world_heat", [
      x,
      y,
      weather.referenceTemperatureC,
      this.#mark(developed),
    ]);
    if (!values) return null;
    const [landCoverOffsetC, developedFraction, airTemperatureC] = values;
    return { weather, landCoverOffsetC, developedFraction, airTemperatureC };
  }

  /** As the game's `compareClimateScenario`. */
  climateScenario(anchorTick, horizonYears, scenario, exposureAt) {
    const outlook = (heat) =>
      this.#call("prism_climate_outlook", [
        SCENARIOS.indexOf(scenario),
        anchorTick,
        horizonYears,
        heat?.weather.referenceTemperatureC ?? 0,
        heat?.airTemperatureC ?? 0,
      ]);
    const [targetTick, warmingC] = outlook();
    const baseline = exposureAt(targetTick);
    if (!baseline) return null;
    const [, , referenceTemperatureC, airTemperatureC] = outlook(baseline);
    return {
      anchorTick,
      targetTick,
      horizonYears,
      scenario,
      warmingC,
      baseline,
      warmed: {
        ...baseline,
        airTemperatureC,
        weather: { ...baseline.weather, referenceTemperatureC },
      },
    };
  }

  /** `barriers` has 1 per cell with a road, 2 for a building and 0 for none. */
  greenCorridor(x, y, barriers) {
    const values = this.#ask("prism_world_green_corridor", [
      x,
      y,
      this.#mark(barriers),
    ]);
    if (!values) return null;
    const [
      sampledCells,
      greenCells,
      patchCount,
      largestPatchCells,
      selectedPatchCells,
      points,
      ...rows
    ] = values;
    return {
      sampledCells,
      greenCells,
      patchCount,
      largestPatchCells,
      selectedPatchCells,
      reconnectionPoints: Array.from({ length: points }, (_, index) => {
        const [cell, barrier, patchesJoined, restoredPatchCells] = rows.slice(
          index * 4,
        );
        return {
          ...this.#place(cell),
          barrier: BARRIERS[barrier],
          patchesJoined,
          restoredPatchCells,
        };
      }),
    };
  }

  /** The calculated part of the game's `geologicalSurveyAt`. */
  ground(x, y) {
    const values = this.#ask("prism_world_ground_survey", [x, y]);
    if (!values) return null;
    const [inPlaceVolumeM3, dryCutDepthMeters, dryCutVolumeM3, limits] = values;
    return {
      inPlaceVolumeM3,
      dryCutDepthMeters,
      dryCutVolumeM3,
      constraints: listed(DIG_LIMITS, limits),
    };
  }

  watershed(x, y) {
    const values = this.#ask("prism_world_watershed_survey", [x, y]);
    if (!values) return null;
    const [
      watershed,
      next,
      outlet,
      outletKind,
      contributingAreaM2,
      basinAreaM2,
      downstreamDistanceMeters,
      channelLengthMeters,
      channelCount,
    ] = values;
    return {
      watershedId: `watershed:${String(watershed).padStart(4, "0")}`,
      nextCell: next < 0 ? null : this.#place(next),
      outlet: this.#place(outlet),
      outletKind: OUTLET_KINDS[outletKind],
      contributingAreaM2,
      basinAreaM2,
      channelCount,
      channelLengthMeters,
      downstreamDistanceMeters,
    };
  }

  suitability(x, y) {
    const [preparationMultiplier, rejected, limited] = this.#ask(
      "prism_world_suitability",
      [x, y],
    );
    return {
      preparationMultiplier,
      status: rejected ? "excluded" : limited ? "conditional" : "suitable",
      rejectionReasons: listed(REJECTIONS, rejected),
      constraints: listed(CONSTRAINTS, limited),
    };
  }

  /** `sealed` has one flag per cell. */
  previewPaving(request, sealed) {
    const code = this.#run("prism_world_preview_paving", [
      this.#world.at,
      request.x,
      request.y,
      request.rainfallMm,
      request.durationHours,
      request.proposedImperviousPercent,
      this.#mark(sealed),
    ]);
    if (code !== 0) {
      const reason =
        code === NOWHERE ? "outside-map" : PREVIEW_ERRORS[code - 1];
      return { ok: false, reason };
    }
    const [rainfallM3, ...values] = this.#answer();
    const reading = (from) => {
      const [
        imperviousPercent,
        depthM,
        infiltrationM3,
        runoffM3,
        overbankM3,
        retainedM3,
        exportedM3,
      ] = values.slice(from);
      return {
        imperviousPercent,
        depthM,
        infiltrationM3,
        runoffM3,
        overbankM3,
        retainedM3,
        exportedM3,
      };
    };
    return { ok: true, rainfallM3, current: reading(0), proposed: reading(7) };
  }

  #place(cell) {
    const { width } = this.#world;
    return { x: cell % width, y: Math.floor(cell / width) };
  }

  #mark(flags) {
    new Uint8Array(
      this.#exports.memory.buffer,
      this.#cells,
      this.#world.count,
    ).set(flags);
    return this.#cells;
  }

  #run(name, inputs) {
    return this.#exports[name](...inputs, this.#out);
  }

  #answer() {
    const { memory, prism_survey_len } = this.#exports;
    return new Float64Array(memory.buffer, this.#out, prism_survey_len());
  }

  /** The answer, or null for a cell that is not on the map. */
  #call(name, inputs) {
    const code = this.#run(name, inputs);
    if (code === NOWHERE) return null;
    if (code !== 0) throw new Error("Prism survey: no answer");
    return this.#answer();
  }

  #ask(name, inputs) {
    return this.#call(name, [this.#world.at, ...inputs]);
  }
}
