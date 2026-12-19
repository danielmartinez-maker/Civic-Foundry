import {
  frontageRoadCell,
  roadNoiseExposureAt,
} from "../simulation/traffic/TrafficAnalytics.ts";
import {
  ARCHETYPES,
  DEVELOPMENT_FINANCE_RULES,
  OCCUPATION_LABELS,
  OWNER_KIND_LABELS,
  UNIT_STATES,
  UNIT_STATE_LABELS,
} from "../data/economy.ts";
import {
  HOUSEHOLD_TYPE_LABELS,
  ageYearsOf,
  householdSize,
} from "../simulation/population/PopulationSystem.ts";
import type { HouseholdType } from "../data/economy.ts";
import type { ProForma } from "../simulation/development/PropertyMarketSystem.ts";
import type {
  ServiceRenewalQuote,
  SimulationCore,
} from "../simulation/core/SimulationCore.ts";
import type { ServiceDistrictReport } from "../simulation/services/ServiceAccessibilitySystem.ts";
import type { CurbRegulation } from "../simulation/transportation/TransportNetworkStore.ts";
import { ROAD_DEFINITIONS } from "../data/roads.ts";
import {
  LOW_GRADIENT_STOP_APPROACH,
  STOP_BOARDINGS_PER_TICK,
} from "../data/transit.ts";
import {
  lowGradientStopApproachCount,
  stopRoadAccessNodes,
} from "../simulation/transit/MultimodalRoutingGraph.ts";
import {
  BUILDING_DEFINITIONS,
  BUILDING_DEFINITION_BY_ID,
} from "../data/buildings.ts";
import {
  UTILITY_DEFINITIONS,
  WASTEWATER_RULES,
  WATER_SUPPLY_RULES,
} from "../data/utilities.ts";
import { buildingCoolingPowerDemand } from "../simulation/utilities/UtilitySystem.ts";
import type { LocalHeatExposure } from "../world/foundation/WorldFoundationTypes.ts";
import { SERVICE_DEFINITIONS } from "../data/services.ts";
import { FIRE_RISK_FACTOR_LABELS } from "../simulation/services/ServiceDemandSystem.ts";
import {
  LEGACY_CELL_SIZE_METERS,
  pointInPolygon,
} from "../world/cadastre/Geometry.ts";
import { ParcelInspector } from "./ParcelInspector.ts";
import { escapeHtml } from "./escapeHtml.ts";
import type { TerrainSculptRequest } from "../world/foundation/WorldFoundation.ts";

export type TerrainSculptDraft = Readonly<{
  operation: string;
  amountMeters: string;
  radius: string;
}>;
export function parseTerrainSculptRequest(
  x: number,
  y: number,
  draft: TerrainSculptDraft,
): TerrainSculptRequest | null {
  if (draft.radius.trim() === "" || !Number.isFinite(Number(draft.radius)))
    return null;
  const base = { x, y, radius: Number(draft.radius) };
  if (draft.operation === "level") return { ...base, operation: "level" };
  if (
    (draft.operation !== "raise" && draft.operation !== "lower") ||
    draft.amountMeters.trim() === "" ||
    !Number.isFinite(Number(draft.amountMeters))
  )
    return null;
  return {
    ...base,
    operation: draft.operation,
    amountMeters: Number(draft.amountMeters),
  };
}
export function terrainSculptQuoteText(
  quote: ReturnType<SimulationCore["quoteTerrainSculpt"]> | null,
): string {
  if (!quote) return "Enter a valid operation, radius and step.";
  if (!quote.ok) return quote.reason ?? "Earthworks unavailable.";
  return `${quote.fillVolumeM3.toFixed(3)} m³ fill · ${quote.cutVolumeM3.toFixed(3)} m³ cut · $${quote.cost.toFixed(2)}${quote.affordable ? "" : " · Insufficient funds"}`;
}
export function renderTerrainSculptEditor(
  core: SimulationCore,
  x: number,
  y: number,
  draft: TerrainSculptDraft = {
    operation: "raise",
    amountMeters: "1",
    radius: "0",
  },
): string {
  const request = parseTerrainSculptRequest(x, y, draft);
  const quote = request ? core.quoteTerrainSculpt(request) : null;
  return (
    `<form data-terrain-sculpt-form aria-labelledby="terrain-sculpt-heading"><h4 id="terrain-sculpt-heading" tabindex="-1">Earthworks</h4>` +
    `<label class="field-row">Operation<select data-terrain-field="operation">${["raise", "lower", "level"].map((operation) => `<option value="${operation}"${draft.operation === operation ? " selected" : ""}>${operation === "level" ? "Level to selected height" : operation === "raise" ? "Raise" : "Lower"}</option>`).join("")}</select></label>` +
    `<label class="field-row">Step (m)<input data-terrain-field="amountMeters" type="number" min="0.001" max="10" step="0.001" value="${escapeHtml(draft.amountMeters)}"${draft.operation === "level" ? " disabled" : " required"}></label>` +
    `<label class="field-row">Brush radius (tiles)<input data-terrain-field="radius" type="number" min="0" max="3" step="1" required value="${escapeHtml(draft.radius)}"></label>` +
    `<p data-terrain-quote aria-live="polite">${escapeHtml(terrainSculptQuoteText(quote))}</p><p>Material is hauled in or away. Drainage may change; run a new storm to assess flood exposure.</p>` +
    `<button class="action-btn" type="submit" data-action="apply-terrain-sculpt"${!quote?.ok || !quote.affordable ? " disabled" : ""}>Apply earthworks</button></form>`
  );
}

const FACILITY_LIMIT_COPY = Object.freeze({
  none: "none, running at full strength",
  staff: "short of staff, hiring each shift",
  condition: "building wear, raise department funding",
  fleet: "vehicles off the road, raise funding or hire crews",
});

function institutionLines(
  core: SimulationCore,
  facility: NonNullable<ReturnType<SimulationCore["services"]["getAt"]>>,
  operations: ReturnType<SimulationCore["civicInstitutions"]["view"]>,
): string[] {
  if (facility.department === "healthcare") {
    const intake = core.civicInstitutions.intakeView(facility);
    const wait = Math.round(
      core.civicInstitutions.healthcareTotals().recentWaitTicks,
    );
    const nextCall = core.serviceDispatch.peekMedicalTriage(core.clock.tick);
    return [
      `Beds: ${intake.occupiedBeds} of ${intake.beds} staffed beds in use`,
      `Intake: ${intake.waitingPatients} waiting · typical wait ${wait} ticks`,
      ...(nextCall
        ? [
            `Ambulance triage citywide: ${Math.round(nextCall.priority * 100)}/100 priority after ${nextCall.waitTicks} ticks waiting.`,
            "Older calls gain priority. Dispatch still needs a free ambulance and a road route.",
          ]
        : []),
    ];
  }
  if (facility.department === "garbage") {
    const waste = core.civicInstitutions.wasteView(facility);
    const queued = `Unloaded and waiting: ${Math.round(waste.intake)}`;
    if (waste.recycles)
      return [
        queued,
        `Residue to haul to a landfill: ${Math.round(waste.residue)}`,
      ];
    const fill =
      waste.landfillVolume > 0
        ? Math.round((waste.landfillUsed / waste.landfillVolume) * 100)
        : 0;
    return [
      queued,
      `Landfill: ${fill}% full${fill >= 100 ? ", hauling new waste to other depots" : ""}`,
    ];
  }
  if (facility.type === "elementary_school") {
    const pupils = core.education.enrolledAtLastEvaluation(facility.id);
    const count = (value: number) =>
      value.toLocaleString("en-US", { maximumFractionDigits: 2 });
    const city = core.educationSnapshot;
    const breakdown = `${count(city.enrolledStudents)} enrolled of ${count(city.eligibleStudents)} housed children · ${count(city.reachableStudents)} can reach a school`;
    return [
      `Classrooms: ${operations.teachers} of ${operations.classrooms} have a teacher`,
      ...(pupils === null
        ? [
            "School enrollment: pending next education pass",
            ...(city.eligibleStudents > 0
              ? [`Last city education pass: ${breakdown}`]
              : []),
          ]
        : [
            `Pupils: ${count(pupils)} · average class ${operations.teachers > 0 ? Math.round(pupils / operations.teachers) : 0} (24 is ideal)`,
            `City elementary cohorts: ${breakdown}`,
          ]),
    ];
  }
  return [];
}

/** CIV-03: read-only derived fire-risk rows for an occupied building. */
function fireRiskLines(
  core: SimulationCore,
  building: { id: string; x: number; y: number },
): string[] {
  const risk = core.fireRiskAt(building.id);
  if (!risk) return [];
  const band = `${risk.band[0]?.toUpperCase() ?? ""}${risk.band.slice(1)}`;
  const topFactors = risk.factors
    .filter((factor) => factor.contribution > 0)
    .slice(0, 2)
    .map((factor) => FIRE_RISK_FACTOR_LABELS[factor.name]);
  const district = core.serviceDistrictIdAt(building.x, building.y);
  const mutualAid =
    district !== null &&
    core.serviceDispatch.listActiveJobs().some((job) => {
      if (
        job.type !== "fire_response" ||
        job.targetBuildingId !== building.id ||
        !job.assignedFacilityId ||
        job.status === "returning"
      )
        return false;
      const station = core.services.getFacility(job.assignedFacilityId);
      const source = station
        ? core.serviceDistrictIdAt(station.x, station.y)
        : null;
      return source !== null && source !== district;
    });
  return [
    ...(mutualAid ? ["Fire response: cross-district mutual aid"] : []),
    `Fire risk: ${band} (${Math.round(risk.score * 100)}/100) · building age ${risk.ageYears.toFixed(1)} years`,
    ...(topFactors.length > 0
      ? [`Top fire-risk factors: ${topFactors.join(" · ")}`]
      : []),
  ];
}

export type FirmInspectionDto = Readonly<{
  id: string;
  archetype: string;
  status: string;
  filledJobs: number;
  jobCapacity: number;
  vacancies: number;
  throughput?: number;
  inputShortage: number;
  logisticsCost: number;
  operatingMargin: number;
  cashHealth: number;
  distressReason?: string;
  inventories: Readonly<{
    industrial_inputs: number;
    manufactured_goods: number;
    consumer_goods: number;
  }>;
  inboundShipments: number;
  outboundShipments: number;
}>;

export function renderFirmInspection(firm: FirmInspectionDto): string {
  const pct = (value: number): string =>
    `${Math.round(Math.max(0, Math.min(1, value)) * 100)}%`;
  return [
    `<h3>${firm.id} · ${firm.archetype}</h3>`,
    `<p>Status: ${firm.status}${firm.distressReason ? ` · ${firm.distressReason}` : ""}</p>`,
    `<p>Jobs: ${firm.filledJobs}/${firm.jobCapacity} · ${firm.vacancies} vacancies</p>`,
    `<p>Input shortage: ${pct(firm.inputShortage)}</p>`,
    `<p>Logistics cost: ${firm.logisticsCost.toFixed(2)}</p>`,
    `<p>Operating margin: ${firm.operatingMargin.toFixed(2)}</p>`,
    `<p>Cash health: ${pct(firm.cashHealth)}</p>`,
    `<p>Inventory: inputs ${firm.inventories.industrial_inputs.toFixed(1)} · manufactured ${firm.inventories.manufactured_goods.toFixed(1)} · consumer ${firm.inventories.consumer_goods.toFixed(1)}</p>`,
    `<p>Shipments: ${firm.inboundShipments} inbound · ${firm.outboundShipments} outbound</p>`,
  ].join("");
}

/** Safe, plain-text rows for the on-demand district scorecard. */
export function describeServiceDistrict(
  report: ServiceDistrictReport,
): readonly string[] {
  const departments = [
    ["fire", "Fire"],
    ["police", "Police"],
    ["healthcare", "Healthcare"],
    ["education", "Education"],
    ["garbage", "Waste"],
  ] as const;
  const summary = `${report.occupiedBuildings} occupied buildings · ${report.unassessedBuildings} awaiting assessment`;
  return [
    summary,
    ...departments.map(([key, label]) => {
      const row = report.departments[key];
      const coverage =
        row.coverage === null
          ? "no measured load"
          : `${Math.round(row.coverage * 100)}% measured access`;
      const facilities =
        row.facilities === 1 ? "1 facility" : `${row.facilities} facilities`;
      return `${label}: ${coverage}. ${facilities}, ${row.staff} staff, ${row.effectiveCapacity.toFixed(1)} effective capacity. Calls: ${row.waitingCalls} waiting, ${row.localCalls} local, ${row.servedFromOtherDistricts} from other districts, ${row.servingOtherDistricts} sent out.`;
    }),
  ];
}

export type Inspection = Readonly<{
  kind:
    | "road"
    | "building"
    | "utility"
    | "service"
    | "transit-stop"
    | "transit-depot"
    | "transit-line"
    | "transit-vehicle"
    | "terrain"
    | "person";
  title: string;
  lines: readonly string[];
  renewals?: readonly ServiceRenewalQuote[];
  transitStopId?: string;
}>;

/** A network estimate for the selected pair, not a live departure promise. */
export function inspectStopJourney(
  core: SimulationCore,
  originId: string,
  destinationId: string,
  lowGradientStopApproaches = false,
): readonly string[] {
  const origin = core.transit.getStop(originId);
  const destination = core.transit.getStop(destinationId);
  if (!origin || !destination || originId === destinationId)
    return ["Choose a different existing stop."];
  const explanation = lowGradientStopApproaches
    ? [
        "Only street-to-stop slopes are checked. Other sidewalks and station interiors are not assessed.",
      ]
    : [];
  if (
    lowGradientStopApproaches &&
    [origin, destination].some(
      (stop) =>
        !lowGradientStopApproachCount(
          stop,
          core.transportationGraph,
          core.transit,
        ),
    )
  )
    return [
      "No low-gradient street connection at one or both stops.",
      ...explanation,
    ];
  const plan = core.mobility.previewStopJourney(
    {
      roadGraph: core.transportationGraph,
      transit: core.transit,
      tick: core.clock.tick,
      costEpoch: core.transportation3R.dynamicRouting.costEpoch,
      roadTravelTime: (edge) =>
        core.transportation3R.incidentAdjustedEdgeCost(
          edge,
          core.traffic.getEdgeTravelTime(edge),
        ),
    },
    originId,
    destinationId,
    lowGradientStopApproaches,
  );
  if (!plan)
    return [
      lowGradientStopApproaches
        ? "No route between these stops using only low-gradient approaches."
        : "No route between these stops on the current network.",
      ...explanation,
    ];
  if (plan.boardings === 0)
    return [
      `Walking connection only · ${plan.walkingTicks} ticks · no transit ride.`,
      ...explanation,
    ];
  const elapsed = plan.legs.reduce((sum, leg) => sum + leg.ticks, 0);
  const location = (node: string): string => {
    const stop = core.transit.getStop(node.slice("stop:".length));
    return stop ? `(${stop.x}, ${stop.y})` : node;
  };
  const rows: string[] = [];
  for (const leg of plan.legs) {
    if (leg.kind === "board") {
      const line = leg.lineId ? core.transit.getLine(leg.lineId) : undefined;
      rows.push(
        `Board ${line?.name ?? leg.lineId ?? "transit"} at ${location(leg.from)}`,
      );
    } else if (leg.kind === "alight") {
      rows.push(`Get off at ${location(leg.to)}`);
    }
  }
  return [
    `Estimate: ${elapsed.toFixed(1)} ticks · ${Number(plan.expectedWaitTicks.toFixed(1))} ticks waiting · ${plan.inVehicleTicks.toFixed(1)} riding · ${plan.walkingTicks} walking`,
    `Fare: $${plan.fare.toFixed(2)} · ${plan.transfers} ${plan.transfers === 1 ? "transfer" : "transfers"}`,
    ...rows,
    `Based on the network at tick ${core.clock.tick}, not a live arrival or capacity guarantee. Waits use half the scheduled headway.`,
    ...explanation,
  ];
}

/** Personhood P1 person card: read-only derived person detail; unknown ids report instead of throwing. */
export function inspectPerson(
  core: SimulationCore,
  personId: string,
): Inspection {
  const person = core.personAt(personId);
  if (!person)
    return {
      kind: "person",
      title: "Person",
      lines: [`Unknown person: ${personId}`],
    };
  const housemates = (
    person.homeBuildingId === null
      ? core.unplacedPersons()
      : core.personsInBuilding(person.homeBuildingId)
  ).filter((member) => member.householdId === person.householdId);
  return {
    kind: "person",
    title: person.displayName,
    lines: [
      `ID: ${person.id}`,
      `Age: ${ageYearsOf(person.birthTick, core.clock.tick)} · ${person.ageGroup}`,
      `Status: ${person.status}`,
      `Education: ${person.education}`,
      `Sex: ${person.sex}`,
      `Household: ${person.householdId} · ${person.householdType}`,
      `Household members: ${housemates.map((member) => `${member.displayName} (${member.ageGroup})`).join(" · ")}`,
      `Band: ${person.band} · Tenure: ${person.tenure}`,
      `Home: ${person.homeBuildingId ?? "unplaced"}`,
    ],
  };
}

export function inspectParcelAt(
  core: SimulationCore,
  x: number,
  y: number,
): string | null {
  const point = {
    x: (x + 0.5) * LEGACY_CELL_SIZE_METERS,
    y: (y + 0.5) * LEGACY_CELL_SIZE_METERS,
  };
  const parcel = core.cadastre
    .listParcels()
    .filter((candidate) =>
      pointInPolygon(point, core.cadastre.parcelPolygon(candidate.id)),
    )
    .sort((a, b) => a.id.localeCompare(b.id))[0];
  return parcel ? new ParcelInspector().render(parcel.id, core) : null;
}

/** Estimate a frontage-to-frontage journey; no simulation state is changed. */
export function inspectParcelJourney(
  core: SimulationCore,
  originId: string,
  destinationId: string,
): readonly string[] {
  const origin = core.cadastre.getParcel(originId);
  const destination = core.cadastre.getParcel(destinationId);
  if (!origin || !destination) return ["Choose two existing parcels."];
  if (originId === destinationId)
    return ["Choose a different destination parcel."];
  const frontage = (edgeIds: readonly string[]): string[] => {
    const nodes = new Set<string>();
    for (const id of edgeIds) {
      const cell = frontageRoadCell(core.cadastre.getEdge(id)?.roadRef);
      if (!cell) continue;
      const node = core.transportationGraph.findNodeAt(cell.x, cell.y);
      if (node) nodes.add(node.id);
    }
    return [...nodes].sort();
  };
  const origins = frontage(origin.frontageEdgeIds);
  const destinations = frontage(destination.frontageEdgeIds);
  if (origins.length === 0 || destinations.length === 0)
    return [
      "A parcel has no road frontage connected to the current road network.",
    ];
  const bicycle = core.transportation3R.previewBicycleJourney(
    core.transportationGraph,
    origins,
    destinations,
  );
  const bicycleRow = bicycle
    ? bicycle.distanceMeters === 0
      ? "Cycling: both parcels share an eligible road frontage."
      : `Cycling: ${bicycle.distanceMeters.toFixed(0)} m · ${bicycle.estimatedTicks.toFixed(1)} ticks on local and collector streets.`
    : "Cycling: no connected local or collector route between the frontages.";
  const plan = core.mobility.previewRoadJourney(
    {
      roadGraph: core.transportationGraph,
      transit: core.transit,
      tick: core.clock.tick,
      costEpoch: core.transportation3R.dynamicRouting.costEpoch,
      roadTravelTime: (edge) =>
        core.transportation3R.incidentAdjustedEdgeCost(
          edge,
          core.traffic.getEdgeTravelTime(edge),
        ),
    },
    origins,
    destinations,
  );
  if (!plan)
    return [
      "No walking or transit route between these parcel frontages on the current network.",
      bicycleRow,
    ];
  const elapsed = plan.legs.reduce((sum, leg) => sum + leg.ticks, 0);
  const rows = [
    `Estimate: ${elapsed.toFixed(1)} ticks · ${plan.walkingTicks} walking · ${plan.expectedWaitTicks.toFixed(1)} waiting · ${plan.inVehicleTicks.toFixed(1)} riding`,
    `Fare: $${plan.fare.toFixed(2)} · ${plan.transfers} ${plan.transfers === 1 ? "transfer" : "transfers"}`,
  ];
  for (const leg of plan.legs) {
    if (leg.kind !== "board" && leg.kind !== "alight") continue;
    const node = leg.kind === "board" ? leg.from : leg.to;
    const stop = core.transit.getStop(node.slice("stop:".length));
    const location = stop ? `(${stop.x}, ${stop.y})` : node;
    rows.push(
      leg.kind === "board"
        ? `Board ${core.transit.getLine(leg.lineId ?? "")?.name ?? leg.lineId ?? "transit"} at ${location}`
        : `Get off at ${location}`,
    );
  }
  rows.push(
    bicycleRow,
    "Cycling is a shared-street estimate; dedicated lanes and road safety are not assessed.",
    "Frontage-to-frontage estimate; street walking is assumed and step-free access is not assessed.",
  );
  return rows;
}

/** Player-facing labels for curb regulations; the core owns the enum itself. */
const CURB_REGULATION_LABELS: Readonly<Record<CurbRegulation, string>> =
  Object.freeze({
    none: "free",
    metered: "metered",
    loading: "freight loading only",
    permit: "permit",
    "no-parking": "no parking",
    "time-limited": "time-limited",
  });

/** 3R facts for a road cell: intersection control and any crash scene on it. */
function roadTransportLines(
  core: SimulationCore,
  x: number,
  y: number,
): string[] {
  const lines: string[] = [];
  const control = core.intersectionControlAt(x, y);
  if (control)
    lines.push(
      `Intersection: ${control === "signal" ? "traffic signals" : "all-way stop"} (Traffic signal tool toggles)`,
    );
  if (
    control &&
    core.mobility.crossingNodes(core.clock.tick).has(`n:${x},${y}`)
  )
    lines.push("Crossing priority active. Private cars yield.");
  const curbOverride = core.curbRegulationOverrideAt(x, y);
  if (curbOverride)
    lines.push(
      `Curb parking: ${CURB_REGULATION_LABELS[curbOverride]} on this segment`,
    );
  if (control === "signal") {
    const timing = core.signalTimingAt(x, y);
    if (timing)
      lines.push(
        `Signal cycle: ${timing.cycleTicks} ticks (H through ${timing.horizontalThroughTicks} · H left ${timing.horizontalLeftTicks} · V through ${timing.verticalThroughTicks} · V left ${timing.verticalLeftTicks} · offset ${timing.phaseOffsetTicks})`,
      );
  }
  const crash = core.transportation3R
    .transportMarkers()
    .crashes.find((marker) => marker.x === x && marker.y === y);
  if (crash)
    lines.push(
      `Crash scene: ${crash.severity}${crash.severity === "severe" ? ", road closed" : ", lanes blocked"}`,
    );
  return lines;
}

/** Signal-timing fields in presentation order; the core owns their validation. */
const SIGNAL_TIMING_FIELDS = [
  ["cycleTicks", "Cycle"],
  ["horizontalThroughTicks", "H through"],
  ["horizontalLeftTicks", "H left"],
  ["verticalThroughTicks", "V through"],
  ["verticalLeftTicks", "V left"],
  ["phaseOffsetTicks", "Offset"],
] as const;

export type SignalTimingField = (typeof SIGNAL_TIMING_FIELDS)[number][0];

/** Raw editor values (one string per timing field); parsing defers to the core command. */
export type SignalTimingDraft = Readonly<Record<SignalTimingField, string>>;

/** Effective timing as editor strings, or null unless (x, y) is a signal junction. */
export function signalTimingDraftAt(
  core: SimulationCore,
  x: number,
  y: number,
): SignalTimingDraft | null {
  if (core.intersectionControlAt(x, y) !== "signal") return null;
  const timing = core.signalTimingAt(x, y);
  if (!timing) return null;
  return Object.freeze({
    cycleTicks: String(timing.cycleTicks),
    horizontalThroughTicks: String(timing.horizontalThroughTicks),
    horizontalLeftTicks: String(timing.horizontalLeftTicks),
    verticalThroughTicks: String(timing.verticalThroughTicks),
    verticalLeftTicks: String(timing.verticalLeftTicks),
    phaseOffsetTicks: String(timing.phaseOffsetTicks),
  });
}

/**
 * Applies an editor draft through the typed core command only. The numeric
 * conversion preserves fractions/NaN so the simulation, not this widget,
 * rejects invalid input and reports the reason.
 */
export function applySignalTimingDraft(
  core: SimulationCore,
  x: number,
  y: number,
  draft: SignalTimingDraft,
): { ok: boolean; reason?: string } {
  if (Object.values(draft).some((value) => value.trim() === "")) {
    return {
      ok: false,
      reason: "A number is required for every signal timing field.",
    };
  }
  return core.setIntersectionSignalTiming(x, y, {
    cycleTicks: Number(draft.cycleTicks),
    horizontalThroughTicks: Number(draft.horizontalThroughTicks),
    horizontalLeftTicks: Number(draft.horizontalLeftTicks),
    verticalThroughTicks: Number(draft.verticalThroughTicks),
    verticalLeftTicks: Number(draft.verticalLeftTicks),
    phaseOffsetTicks: Number(draft.phaseOffsetTicks),
  });
}

/** Clears the timing override (posts `null`) so the default timing applies. */
export function resetSignalTimingDraft(
  core: SimulationCore,
  x: number,
  y: number,
): { ok: boolean; reason?: string } {
  return core.setIntersectionSignalTiming(x, y, null);
}

/** Editor markup for an inspected signal junction; empty for every other cell. */
export function renderSignalTimingEditor(
  core: SimulationCore,
  x: number,
  y: number,
): string {
  const draft = signalTimingDraftAt(core, x, y);
  if (!draft) return "";
  const fields = SIGNAL_TIMING_FIELDS.map(
    ([field, label]) =>
      `<label class="field-row signal-timing-row"><span>${escapeHtml(label)}</span>` +
      `<input type="number" step="1" inputmode="numeric" data-signal-timing-field="${field}" data-testid="signal-timing-${field}" value="${escapeHtml(draft[field])}"></label>`,
  ).join("");
  return (
    `<div class="signal-timing-editor" data-testid="signal-timing-editor"><h4>Signal timing (ticks)</h4>${fields}` +
    `<button class="action-btn" type="button" data-action="apply-signal-timing" data-testid="signal-timing-apply">Apply timing</button>` +
    `<button class="action-btn ghost" type="button" data-action="reset-signal-timing" data-testid="signal-timing-reset">Reset to default</button></div>`
  );
}

/** Curb-regulation options in player order; the empty value means the per-building derived default. */
const CURB_REGULATION_OPTIONS: ReadonlyArray<readonly [string, string]> =
  Object.freeze([
    ["", "Default (per building)"],
    ["none", "Free"],
    ["metered", "Metered"],
    ["permit", "Permit"],
    ["no-parking", "No parking"],
    ["time-limited", "Time-limited"],
    ["loading", "Freight loading only"],
  ]);

/**
 * Raw editor value for a curb segment: the set regulation, or `''` when the
 * segment uses each fronting building's derived regulation. Null unless
 * (x, y) is a parking-legal road segment (arterials carry no curb spaces).
 */
export function curbRegulationDraftAt(
  core: SimulationCore,
  x: number,
  y: number,
): string | null {
  const road = core.roads.get(x, y);
  if (!road || road.type === "arterial") return null;
  return core.curbRegulationOverrideAt(x, y) ?? "";
}

/**
 * Applies an editor draft through the typed core command only. The empty
 * draft posts `null`; any other value is handed to the simulation verbatim
 * so the core, not this widget, rejects an unknown regulation.
 */
export function applyCurbRegulationDraft(
  core: SimulationCore,
  x: number,
  y: number,
  draft: string,
): { ok: boolean; reason?: string } {
  return core.setCurbRegulationAt(
    x,
    y,
    draft === "" ? null : (draft as CurbRegulation),
  );
}

/** Clears the segment override (posts `null`) so derived defaults apply again. */
export function resetCurbRegulationDraft(
  core: SimulationCore,
  x: number,
  y: number,
): { ok: boolean; reason?: string } {
  return core.setCurbRegulationAt(x, y, null);
}

/** Editor markup for an inspected parking-legal road segment; empty for every other cell. */
export function renderCurbRegulationEditor(
  core: SimulationCore,
  x: number,
  y: number,
): string {
  const draft = curbRegulationDraftAt(core, x, y);
  if (draft === null) return "";
  const options = CURB_REGULATION_OPTIONS.map(
    ([value, label]) =>
      `<option value="${escapeHtml(value)}"${value === draft ? " selected" : ""}>${escapeHtml(label)}</option>`,
  ).join("");
  return (
    `<div class="curb-regulation-editor" data-testid="curb-regulation-editor"><h4>Curb parking</h4>` +
    `<label class="field-row curb-regulation-row"><span>Regulation</span>` +
    `<select data-curb-regulation-field="regulation" data-testid="curb-regulation-select">${options}</select></label>` +
    `<button class="action-btn" type="button" data-action="apply-curb-regulation" data-testid="curb-regulation-apply">Apply curb regulation</button>` +
    `<button class="action-btn ghost" type="button" data-action="reset-curb-regulation" data-testid="curb-regulation-reset">Reset to default</button></div>`
  );
}

type AppraisalCase = Readonly<{
  valueCents: number;
  costCents: number;
  marginCents: number;
}>;

type ProjectAppraisal = Readonly<{
  base: AppraisalCase;
  valueDown: AppraisalCase;
  hardCostUp: AppraisalCase;
  combined: AppraisalCase;
}>;

/** Static sensitivity around accepted pro forma dollars; no finance re-underwrite. */
export function appraiseDevelopmentProject(
  terms: Pick<ProForma, "value" | "totalCost" | "hardCost">,
): ProjectAppraisal | undefined {
  const cents = (value: number): number | undefined => {
    const rounded = Math.round(value * 100);
    return Number.isSafeInteger(rounded) && value >= 0 ? rounded : undefined;
  };
  const value = cents(terms.value);
  const cost = cents(terms.totalCost);
  const hard = cents(terms.hardCost);
  if (
    value === undefined ||
    cost === undefined ||
    hard === undefined ||
    hard > cost
  )
    return undefined;

  // Round the adverse ten-percent change half up without multiplying a large cent total.
  const tenth = (amount: number): number =>
    Math.floor(amount / 10) + (amount % 10 >= 5 ? 1 : 0);
  const stressedValue = value - tenth(value);
  const stressedCost = cost + tenth(hard);
  if (!Number.isSafeInteger(stressedCost)) return undefined;
  const scenario = (valueCents: number, costCents: number): AppraisalCase => ({
    valueCents,
    costCents,
    marginCents: valueCents - costCents,
  });
  return {
    base: scenario(value, cost),
    valueDown: scenario(stressedValue, cost),
    hardCostUp: scenario(value, stressedCost),
    combined: scenario(stressedValue, stressedCost),
  };
}

function appraisalCurrency(cents: number): string {
  const magnitude = Math.abs(cents);
  return `$${Math.floor(magnitude / 100).toLocaleString("en-US")}.${String(magnitude % 100).padStart(2, "0")}`;
}

function appraisalOutcome(scenario: AppraisalCase): string {
  if (scenario.marginCents === 0) return "break-even";
  return `${appraisalCurrency(scenario.marginCents)} ${scenario.marginCents > 0 ? "surplus" : "shortfall"}`;
}

function developmentAppraisalLines(
  project: NonNullable<ReturnType<SimulationCore["developmentProjectAt"]>>,
): string[] {
  const { proForma, completionTick } = project;
  const report = appraiseDevelopmentProject(proForma);
  if (!report)
    return ["Project appraisal unavailable: invalid pro forma amounts"];
  return [
    `Appraisal basis: project pro forma · scheduled completion tick ${completionTick} · undiscounted value less total cost`,
    `Break-even exit value: ${appraisalCurrency(report.base.costCents)} · base ${appraisalOutcome(report.base)}`,
    `Value −10%: ${appraisalOutcome(report.valueDown)} · Hard cost +10%: ${appraisalOutcome(report.hardCostUp)}`,
    `Both shocks: ${appraisalOutcome(report.combined)} · stressed break-even ${appraisalCurrency(report.combined.costCents)}`,
    "Sensitivity only: financing, schedule, fees and other costs held fixed.",
  ];
}

const TRANSIT_DISPATCH_READINESS = Object.freeze({
  paused: "Line paused",
  limit: "Fleet limit reached",
  ready: "Ready for the next slot",
  maintenance: "No ready units; maintenance or a bay wait",
  "in-service": "No ready units; assigned vehicles are in service",
  "waiting-on-unit": "No dispatch-ready unit",
});

function transitTimetableLines(
  core: SimulationCore,
  line: NonNullable<ReturnType<SimulationCore["transit"]["getLine"]>>,
): readonly string[] {
  const view = core.mobility.operations.peekDispatch(
    line,
    core.mobility.vehicles,
  );
  if (view.nextSlotTick === null) return ["Timetable: paused"];
  return [
    `Next scheduled dispatch: tick ${view.nextSlotTick}`,
    `Waiting slots: ${view.pendingSlots}${view.oldestPendingTick !== null ? ` · oldest due at tick ${view.oldestPendingTick}` : ""}`,
    `Dispatch now: ${TRANSIT_DISPATCH_READINESS[view.readiness]} · ${view.dispatchableUnits} dispatch-ready`,
  ];
}

function localHeatLines(heat: LocalHeatExposure | null): string[] {
  if (!heat) return [];
  const offset = heat.landCoverOffsetC >= 0 ? "+" : "";
  return [
    `Season: ${heat.weather.season} · Regional air: ${heat.weather.referenceTemperatureC.toFixed(1)} °C · Surface wetness: ${Math.round(heat.weather.wetness * 100)}%`,
    `Local air: ${heat.airTemperatureC.toFixed(1)} °C · Land cover: ${offset}${heat.landCoverOffsetC.toFixed(1)} °C · Developed: ${Math.round(heat.developedFraction * 100)}%`,
  ];
}

function greenCorridorLines(
  core: SimulationCore,
  x: number,
  y: number,
): string[] {
  const corridor = core.greenCorridorAt(x, y);
  if (!corridor) return [];
  const candidates = corridor.reconnectionPoints;
  const examples = candidates
    .slice(0, 3)
    .map(({ x, y }) => `(${x}, ${y})`)
    .join(", ");
  const roadCount = candidates.filter(
    ({ barrier }) => barrier === "road",
  ).length;
  return [
    `Green cover: ${corridor.greenCells} of ${corridor.sampledCells} local tiles · ${corridor.patchCount} ${corridor.patchCount === 1 ? "patch" : "patches"} · largest: ${corridor.largestPatchCells} tiles`,
    corridor.selectedPatchCells > 0
      ? `Selected green patch: ${corridor.selectedPatchCells} connected tiles in this neighborhood`
      : "Selected tile is outside green cover",
    candidates.length > 0
      ? `Possible single-tile links: ${candidates.length} (${roadCount} road, ${candidates.length - roadCount} building) · ${examples}${candidates.length > 3 ? ", …" : ""}`
      : "No single-tile road or building link within this neighborhood",
  ];
}

export function inspectCell(
  core: SimulationCore,
  x: number,
  y: number,
): Inspection {
  const depot = core.transitFleet.getDepotAt(x, y);
  const depotView = depot ? core.transitFleet.depotView(depot.id) : undefined;
  if (depotView) {
    const units = core.transitFleet
      .listUnits()
      .filter((unit) => unit.depotId === depotView.id);
    const lineIds = [...new Set(units.map((unit) => unit.lineId))].sort();
    const lineNames = [
      ...new Set(
        lineIds.map((lineId) => core.transit.getLine(lineId)?.name ?? lineId),
      ),
    ].sort();
    const dispatchLines = lineIds.flatMap((lineId) => {
      const line = core.transit.getLine(lineId);
      return line
        ? [`${line.name}:`, ...transitTimetableLines(core, line)]
        : [];
    });
    return {
      kind: "transit-depot",
      title: depotView.label,
      lines: [
        `ID: ${depotView.id}`,
        `Stored units: ${depotView.units}/${depotView.storage}`,
        `In service: ${units.filter((unit) => unit.state === "in_service").length} · ready: ${units.filter((unit) => unit.state === "ready").length}`,
        `Maintenance bays: ${depotView.inMaintenance}/${depotView.maintenanceBays} busy${depotView.awaitingBay > 0 ? ` · ${depotView.awaitingBay} waiting for a bay` : ""}`,
        `Mean fleet condition: ${units.length > 0 ? Math.round(units.reduce((sum, unit) => sum + unit.condition, 0) / units.length) : 100}%`,
        `Lines served: ${lineNames.length > 0 ? lineNames.join(", ") : "none yet"}`,
        ...(dispatchLines.length > 0
          ? ["Line dispatch (all depots and contract units)", ...dispatchLines]
          : []),
      ],
    };
  }
  const transitStop = core.transit.getStopAt(x, y);
  if (transitStop) {
    const servedLines = core.transit
      .listLines()
      .filter((line) => line.stopIds.includes(transitStop.id));
    const queues = core.mobility.passengers
      .snapshot()
      .queues.filter((queue) => queue.stopId === transitStop.id);
    const waiting = queues.reduce(
      (sum, queue) =>
        sum +
        queue.cohorts.reduce(
          (inner, cohort) => inner + cohort.travelerWeight,
          0,
        ),
      0,
    );
    const waitNumerator = queues.reduce(
      (sum, queue) =>
        sum +
        queue.cohorts.reduce(
          (inner, cohort) =>
            inner +
            Math.max(0, core.clock.tick - cohort.enqueuedTick) *
              cohort.travelerWeight,
          0,
        ),
      0,
    );
    const transferWeight = queues.reduce(
      (sum, queue) =>
        sum +
        queue.cohorts.reduce(
          (inner, cohort) =>
            inner +
            (cohort.transferLegs.length > 0 ? cohort.travelerWeight : 0),
          0,
        ),
      0,
    );
    const nearbyVehicles = core.mobility.vehicles
      .listVehicles()
      .filter((vehicle) => {
        const line = core.transit.getLine(vehicle.lineId);
        return line?.stopIds[vehicle.stopIndex] === transitStop.id;
      });
    const boarding = nearbyVehicles
      .flatMap((vehicle) => {
        if (vehicle.state !== "dwell" || !vehicle.stopServiced) return [];
        const line = core.transit.getLine(vehicle.lineId);
        if (!line?.enabled) return [];
        const closeTicks = Math.ceil(vehicle.dwellRemainingTicks) + 1;
        return [
          {
            id: vehicle.id,
            closeTicks,
            label: `Boarding: ${line.name} · ${vehicle.directionKey} · closes in ${closeTicks} ${closeTicks === 1 ? "tick" : "ticks"}`,
          },
        ];
      })
      .sort((a, b) => a.closeTicks - b.closeTicks || a.id.localeCompare(b.id));
    const onboard = nearbyVehicles.reduce(
      (sum, vehicle) =>
        sum +
        vehicle.onboard.reduce(
          (inner, cohort) => inner + cohort.travelerWeight,
          0,
        ),
      0,
    );
    const capacity = nearbyVehicles.reduce(
      (sum, vehicle) => sum + vehicle.capacity,
      0,
    );
    return {
      kind: "transit-stop",
      transitStopId: transitStop.id,
      title:
        transitStop.type === "metro_station" ? "Metro station" : "Transit stop",
      lines: [
        `ID: ${transitStop.id}`,
        `Low-gradient approaches: ${lowGradientStopApproachCount(transitStop, core.transportationGraph, core.transit)} of ${stopRoadAccessNodes(transitStop, core.transportationGraph).length} street connections (up to ${LOW_GRADIENT_STOP_APPROACH * 100}% grade).`,
        `Lines: ${servedLines.length > 0 ? servedLines.map((line) => line.name).join(", ") : "none"}`,
        `Waiting passengers: ${waiting.toFixed(1)}`,
        `Average wait: ${waiting > 0 ? (waitNumerator / waiting).toFixed(1) : "0.0"} ticks`,
        `Waiting transfers: ${transferWeight.toFixed(1)}`,
        `Vehicles at stop: ${nearbyVehicles.length}`,
        ...(boarding.length > 0
          ? boarding.slice(0, 4).map((row) => row.label)
          : ["Boarding: no doors open"]),
        ...(boarding.length > 4
          ? [`Boarding: ${boarding.length - 4} more vehicles`]
          : []),
        `Shared boarding limit: ${STOP_BOARDINGS_PER_TICK[transitStop.type]} passengers per tick`,
        `Onboard load at stop: ${onboard.toFixed(1)} of ${capacity} seats`,
      ],
    };
  }
  const building = core.buildings.getAt(x, y);
  if (building) {
    const definition =
      BUILDING_DEFINITION_BY_ID[building.definitionId] ??
      BUILDING_DEFINITIONS[building.zone];
    const service = core.utilitySnapshot.perBuilding[building.id] ?? {
      power: 0,
      water: 0,
    };
    const heat = core.heatExposureAt(x, y);
    const cooling = buildingCoolingPowerDemand(building, heat?.airTemperatureC);
    const meter =
      building.status === "occupied"
        ? core.waterSupply.meterView(building.id)
        : null;
    const noise =
      building.status === "occupied"
        ? roadNoiseExposureAt(
            core.transportationGraph,
            core.traffic.edgeMetrics,
            x,
            y,
            core.roads.revision,
          )
        : null;
    const noiseLines = !noise
      ? []
      : noise.status === "ready"
        ? [
            `Relative road noise: ${noise.index.toFixed(1)} / 100 (simulation estimate, not dB)`,
            ...(noise.dominantRoad
              ? [`Strongest nearby road segment: ${noise.dominantRoad}`]
              : []),
            ...(noise.observedEdges < noise.nearbyEdges
              ? [
                  `Traffic snapshot covers ${noise.observedEdges} of ${noise.nearbyEdges} nearby directions`,
                ]
              : []),
          ]
        : [
            noise.status === "pending"
              ? "Relative road noise: waiting for a matching traffic snapshot"
              : "Relative road noise: no road segments within three tiles",
          ];
    const firm = core.economyDomain.getFirmAtBuilding(building.id);
    const firmLines: string[] = [];
    const housingLines: string[] = [];
    if (firm) {
      const inventories = core.economyDomain.getFirmInventories(firm.id);
      const financials = core.economyDomain.getFirmFinancials(firm.id);
      const vehicles = core.economyDomain.freightVehicles.listVehicles();
      firmLines.push(
        `Firm: ${firm.id} · ${firm.archetype} · ${firm.status}`,
        `Firm jobs: ${firm.filledJobs}/${firm.jobCapacity} · ${firm.vacancies} vacancies`,
        `Input shortage: ${Math.round(core.economyDomain.inventories.shortageRatio(firm.id) * 100)}%`,
        `Logistics cost: ${financials.logisticsCost.toFixed(2)}`,
        `Operating margin: ${firm.lastOperatingMargin.toFixed(2)}`,
        `Cash health: ${Math.round(firm.cashHealth * 100)}%`,
        `Inventory inputs / manufactured / consumer: ${inventories.industrial_inputs.onHand.toFixed(1)} / ${inventories.manufactured_goods.onHand.toFixed(1)} / ${inventories.consumer_goods.onHand.toFixed(1)}`,
        `Active shipments in / out: ${vehicles.filter((v) => v.shipment.destinationId === firm.id).length} / ${vehicles.filter((v) => v.shipment.originId === firm.id).length}`,
      );
      const account = core.firmAccounts.view(firm);
      if (account)
        firmLines.push(
          `Sector: ${account.sectorLabel}`,
          `Cash / debt: $${account.cash.toFixed(2)} / $${account.debt.toFixed(2)} of $${account.creditLimit.toFixed(2)} credit`,
          `Last cycle: revenue $${account.lastCycle.revenue.toFixed(2)} · payroll $${account.lastCycle.payroll.toFixed(2)} · rent $${account.lastCycle.rent.toFixed(2)} · profit $${account.lastCycle.profit.toFixed(2)}`,
        );
      const base = ARCHETYPES[firm.archetype].jobCapacity;
      firmLines.push(
        `Capacity: ${firm.jobCapacity} jobs${firm.jobCapacity === base ? "" : ` (${firm.jobCapacity > base ? "expanded" : "contracted"} from ${base})`}`,
      );
      if (firm.status === "operating" || firm.status === "distressed") {
        const rated = core.economyDomain.production.ratedThroughput(firm);
        const activity = firm.archetype === "retail_local" ? "sales" : "output";
        firmLines.push(
          `Rated ${activity}: ${rated.toFixed(2)} units per production cycle at full staffing and services, before stock and demand limits.`,
        );
      }
      const supplier = core.supplierChoice.lastSupplier(firm.id);
      if (supplier) {
        firmLines.push(
          `Last dispatched supplier: ${supplier.originKind === "gateway" ? "regional import" : supplier.originId} · selection quote $${supplier.unitDeliveredCost.toFixed(2)} per unit`,
        );
        const quote = supplier.components;
        if (quote) {
          const adjustment = `${quote.supplierAdjustment < 0 ? "-" : "+"}${Math.abs(quote.supplierAdjustment).toFixed(2)}`;
          const handling =
            supplier.originKind === "gateway"
              ? ` · gateway handling ${quote.handlingPerUnit.toFixed(2)}`
              : "";
          firmLines.push(
            `Supplier price ${quote.supplierUnitPrice.toFixed(2)} (${adjustment} against commodity basis${handling}) · route ${quote.routePerUnit.toFixed(2)} · stock risk ${quote.stockRiskPerUnit.toFixed(2)} per unit`,
            `Commodity basis if delivered: $${quote.bookedCommodityBasis.toFixed(2)} per unit, excluding freight accounting.`,
          );
        }
      }
      const labor = core.skilledLabor.firmView(firm.id);
      if (labor)
        firmLines.push(
          `Staff by skill (low / mid / high): ${labor.filled.low}/${labor.jobs.low} · ${labor.filled.mid}/${labor.jobs.mid} · ${labor.filled.high}/${labor.jobs.high}`,
          `Occupation: ${OCCUPATION_LABELS[labor.occupation]} · ${labor.overqualified} overqualified · ${labor.averageCommuteCells.toFixed(1)}-cell commute`,
        );
    }
    if (building.zone === "residential" && building.status === "occupied") {
      const allocation = core.housingChoiceSnapshot.byBuilding[building.id];
      const tenure = core.housingTenureSnapshot.byBuilding[building.id];
      const relocation = core.housingRelocationSnapshot.byBuilding[building.id];
      const pressure = core.redevelopmentPressureSnapshot.parcels.find(
        (item) => item.buildingId === building.id,
      );
      const decision = core.redevelopmentExecutionSnapshot.decisions.find(
        (item) => item.buildingId === building.id,
      );
      if (allocation) {
        housingLines.push(
          `Housing occupancy: ${Math.round(allocation.occupancyRate * 100)}% · ${allocation.assignedResidents.toFixed(1)}/${definition.residentCapacity} residents`,
          `Affordability: ${Math.round(allocation.affordabilityScore * 100)}%`,
          `Average rent burden: ${Math.round(allocation.averageRentBurden * 100)}%`,
          `Cost-burdened residents: ${allocation.costBurdenedResidents.toFixed(1)}`,
        );
      }
      if (relocation) {
        const assigned = Math.max(0, relocation.assignedResidents);
        const renterShare =
          assigned > 0 ? relocation.renterResidents / assigned : 0;
        const ownerShare =
          assigned > 0 ? relocation.ownerResidents / assigned : 0;
        housingLines.push(
          `Tenure mix: ${Math.round(renterShare * 100)}% renter · ${Math.round(ownerShare * 100)}% owner`,
          `Rental occupancy: ${Math.round(relocation.rentalOccupancyRate * 100)}%`,
          `Ownership occupancy: ${Math.round(relocation.ownershipOccupancyRate * 100)}%`,
          `Moved in this cycle: ${relocation.movedInResidentsThisCycle.toFixed(1)}`,
          `Moved out this cycle: ${relocation.movedOutResidentsThisCycle.toFixed(1)}`,
          `Displaced this cycle: ${relocation.displacedResidentsThisCycle.toFixed(1)}`,
        );
      }
      if (tenure) {
        housingLines.push(
          `Asking rent: $${Math.round(tenure.askingRent).toLocaleString()}`,
          `Owner monthly cost: $${Math.round(tenure.monthlyOwnerCost).toLocaleString()}`,
        );
      }
      const households = core.households.householdsIn(building.id);
      if (households.length > 0) {
        const byType = new Map<HouseholdType, number>();
        for (const cohort of households)
          byType.set(
            cohort.type,
            (byType.get(cohort.type) ?? 0) + cohort.households,
          );
        const total = [...byType.values()].reduce(
          (sum, count) => sum + count,
          0,
        );
        const people = households.reduce(
          (sum, cohort) => sum + cohort.households * householdSize(cohort.type),
          0,
        );
        const mix = [...byType.entries()]
          .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
          .slice(0, 3)
          .map(
            ([type, count]) =>
              `${count.toFixed(1)} ${HOUSEHOLD_TYPE_LABELS[type]}`,
          )
          .join(" · ");
        const savings =
          households.reduce(
            (sum, cohort) => sum + cohort.households * cohort.savings,
            0,
          ) /
          total /
          100;
        housingLines.push(
          `Households: ${total.toFixed(1)} · ${people.toFixed(1)} people · ${mix}`,
          `Household savings: $${Math.round(savings).toLocaleString()} on average`,
        );
      }
      const residents = core.personsInBuilding(building.id);
      if (residents.length > 0) {
        housingLines.push(`Residents: ${residents.length} people`);
        for (const person of residents.slice(0, 25)) {
          housingLines.push(
            `${person.displayName} · ${ageYearsOf(person.birthTick, core.clock.tick)} · ${person.ageGroup} · ${person.status}`,
          );
        }
        if (residents.length > 25)
          housingLines.push(`and ${residents.length - 25} more`);
      }
      const stock = core
        .residentialUnitStock()
        .find((item) => item.buildingId === building.id);
      if (stock)
        housingLines.push(
          `Units: ${stock.units} ${stock.unitType} · ${stock.quality} quality`,
          `Unit states: ${UNIT_STATES.filter((state) => stock.states[state] > 0)
            .map(
              (state) => `${stock.states[state]} ${UNIT_STATE_LABELS[state]}`,
            )
            .join(" · ")}`,
        );
      const parcelId = core.buildings.getV2At(building.x, building.y)
        ?.parcelIds[0];
      const ownerId = parcelId
        ? core.propertyMarket.ownerOf(parcelId)
        : undefined;
      const owner = ownerId ? core.realEstate.ownerView(ownerId) : undefined;
      if (owner)
        housingLines.push(
          `Owner: ${OWNER_KIND_LABELS[owner.kind]} · ${owner.purchases} purchases · ${owner.sales} sales`,
        );
      const economics = core.housingTenureSnapshot.byBuilding[building.id];
      const listing = economics
        ? core.propertyMarkets.listingView(
            building.id,
            economics.impliedPurchasePrice,
          )
        : undefined;
      if (listing)
        housingLines.push(
          `Posted rent: ${Math.round(listing.rentPremium * 100)}% of appraisal · ${listing.leases} leases signed`,
          `Asking price: $${Math.round(listing.askingPricePerUnit).toLocaleString()} per home · ${listing.sales} sold`,
        );
      if (listing && stock && stock.states.owner_occupied > 0) {
        const cost = core.mortgages.ownerCost(
          building.id,
          listing.askingPricePerUnit,
        );
        housingLines.push(
          cost.loans > 0
            ? `Mortgages: ${cost.loans} · $${Math.round(cost.outstanding).toLocaleString()} owed · ${(cost.averageRate * 100).toFixed(2)}% average rate`
            : "Mortgages: none · homes owned outright",
          `Owner cost per month: $${Math.round(cost.financing).toLocaleString()} loan · $${Math.round(cost.propertyTax).toLocaleString()} tax · $${Math.round(cost.insurance).toLocaleString()} insurance · $${Math.round(cost.maintenance).toLocaleString()} upkeep`,
        );
      }
      if (stock && stock.states.owner_occupied > 0) {
        const exposure = core.mortgages.equityExposure(
          building.id,
          core.housingTenureSnapshot.byBuilding[building.id]
            ?.impliedPurchasePrice ?? NaN,
        );
        if (exposure.status === "measured") {
          housingLines.push(
            `Estimated equity across financed homes: ${exposure.estimatedEquity < 0 ? "-" : ""}${Math.round(Math.abs(exposure.estimatedEquity)).toLocaleString()} · modeled appraisal ${Math.round(exposure.appraisal).toLocaleString()} per home`,
            `Mortgage exposure: ${exposure.underwater} of ${exposure.loans} underwater · ${exposure.aboveUnderwritingLimit} above the underwriting loan-to-value limit · not a missed-payment or foreclosure assessment`,
          );
        } else if (exposure.status === "appraisal-unavailable") {
          housingLines.push(
            "Mortgage equity unavailable: no current modeled appraisal.",
          );
        }
      }
      housingLines.push(
        `Redevelopment pressure: ${pressure ? pressure.pressure.toFixed(2) : "n/a"}`,
        `Redevelopment status: ${decision ? decision.reason.replaceAll("-", " ") : "not evaluated"}`,
      );
    }
    const developmentLines: string[] = [];
    const approval = core.developmentApprovalAt(building.x, building.y);
    if (approval)
      developmentLines.push(
        `Approval: ${approval.variance ? "variance granted" : "by right"} · filed tick ${approval.filedTick} · permit tick ${approval.permitTick} · ${approval.permitTick - approval.filedTick} ticks in planning`,
      );
    const displacement = core.displacementCaseAt(building.x, building.y);
    if (
      displacement &&
      displacement.displacedRenters + displacement.displacedOwners > 0
    )
      developmentLines.push(
        `Displacement: ${displacement.displacedRenters} renters given $${Math.round(displacement.assistance / 100).toLocaleString()} relocation aid · ${displacement.displacedOwners} owners bought out for $${Math.round(displacement.buyouts / 100).toLocaleString()}${displacement.loansRepaid > 0 ? ` · ${displacement.loansRepaid} mortgages repaid` : ""}`,
      );
    const project = core.developmentProjectAt(building.x, building.y);
    if (project) {
      const terms = project.proForma;
      const lender =
        DEVELOPMENT_FINANCE_RULES.lenders.find(
          (item) => item.id === project.lenderId,
        )?.label ?? project.lenderId;
      const contractor =
        DEVELOPMENT_FINANCE_RULES.contractors.find(
          (item) => item.id === project.contractorId,
        )?.label ?? project.contractorId;
      const dollars = (value: number): string =>
        `$${Math.round(value).toLocaleString()}`;
      developmentLines.push(
        `Pro forma: ${dollars(terms.totalCost)} cost · ${dollars(terms.value)} value · ${(terms.irr * 100).toFixed(1)}% IRR · ${terms.equityMultiple.toFixed(2)}x equity`,
        `Costs: ${dollars(terms.landAcquisition)} land · ${dollars(terms.hardCost)} hard · ${dollars(terms.softCost + terms.fees)} soft and fees · ${dollars(terms.interestCarry)} interest`,
        `Financing: ${lender} · ${dollars(terms.loan)} loan at ${(terms.rate * 100).toFixed(2)}% · ${dollars(terms.equity)} equity · ${terms.debtServiceCoverage.toFixed(2)}x coverage`,
        `Contractor: ${contractor} · ${project.crews} crews · ${terms.scheduleTicks} ticks${terms.delayTicks > 0 ? ` (${terms.delayTicks} late)` : ""}${project.escalation > 0 ? ` · costs +${Math.round(project.escalation * 100)}%` : ""}`,
      );
      developmentLines.push(...developmentAppraisalLines(project));
    }
    return {
      kind: "building",
      title: `${building.zone[0]?.toUpperCase() ?? ""}${building.zone.slice(1)} building`,
      lines: [
        `Status: ${building.status}`,
        ...developmentLines,
        ...firmLines,
        ...housingLines,
        `Residents capacity: ${definition.residentCapacity}`,
        `Jobs capacity: ${definition.jobCapacity}`,
        `Power service: ${Math.round(service.power * 100)}%`,
        ...localHeatLines(heat),
        ...noiseLines,
        ...(building.status === "occupied" && building.zone !== "industrial"
          ? [
              `Cooling load: +${cooling.toFixed(2)} power units at current temperature (power balance updates every 10 ticks)`,
            ]
          : []),
        `Water service: ${Math.round(service.water * 100)}%`,
        ...(building.status !== "occupied"
          ? []
          : meter
            ? [
                `Water meter (tick ${meter.tick}): ${meter.deliveredUnits} of ${meter.demandUnits} units delivered · ${meter.unmetUnits} unmet`,
                `Meter sources: ${meter.primaryDeliveredUnits} primary · ${meter.alternateDeliveredUnits} backup`,
              ]
            : ["Water meter: pending next supply pass"]),
        `Waste backlog: ${core.garbage.getBacklog(building.id).toFixed(1)}`,
        `Service quality: ${Math.round((core.neighborhoodSnapshot.perBuilding[building.id]?.combinedServiceQuality ?? 0) * 100)}%`,
        `Primary service issue: ${core.neighborhoodSnapshot.perBuilding[building.id]?.primaryIssue ?? "none"}`,
        `Fire access: ${Math.round((core.serviceAccessByBuilding[building.id]?.fire ?? 0) * 100)}%`,
        ...fireRiskLines(core, building),
        `Police access: ${Math.round((core.serviceAccessByBuilding[building.id]?.police ?? 0) * 100)}%`,
        `Healthcare access: ${Math.round((core.serviceAccessByBuilding[building.id]?.healthcare ?? 0) * 100)}%`,
        `Education access: ${Math.round((core.serviceAccessByBuilding[building.id]?.education ?? 0) * 100)}%`,
        `Waste access: ${Math.round((core.serviceAccessByBuilding[building.id]?.garbage ?? 0) * 100)}%`,
        `Collectible waste: ${(core.wasteCollection.getBuildingWaste(building.id)?.currentCollectibleWaste ?? 0).toFixed(1)}`,
      ],
    };
  }

  const serviceFacility = core.services.getAt(x, y);
  if (serviceFacility) {
    const definition = SERVICE_DEFINITIONS[serviceFacility.type];
    const jobs = core.serviceDispatch.listJobs();
    const openJobs = jobs.filter(
      (job) =>
        job.assignedFacilityId === serviceFacility.id &&
        !["completed", "failed"].includes(job.status),
    ).length;
    const waitingJobs = jobs.filter(
      (job) =>
        job.department === serviceFacility.department &&
        job.status === "waiting",
    ).length;
    const operations = core.civicInstitutions.view(serviceFacility);
    const recovering = core.serviceVehicles
      .listVehicles()
      .filter(
        (vehicle) =>
          vehicle.facilityId === serviceFacility.id &&
          vehicle.state === "recovering",
      ).length;
    return {
      kind: "service",
      title: definition.label,
      renewals: (["building", "fleet"] as const).flatMap((asset) => {
        const quote = core.facilityRenewalQuote(serviceFacility.id, asset);
        return quote ? [quote] : [];
      }),
      lines: [
        `ID: ${serviceFacility.id}`,
        `Department: ${serviceFacility.department}`,
        `Funding: ${core.services.getFunding(serviceFacility.department)}%`,
        `Fiscal payment: ${Math.round(core.services.getFiscalPaymentRatio() * 100)}%`,
        `Effective staffing: ${operations.staff} of ${operations.staffingRequired} staff (${Math.round(operations.staffingRatio * 100)}%)`,
        `Staff origin: ${operations.residentStaff} residents, ${operations.regionalStaff} regional`,
        `Effective capacity: ${operations.effectiveCapacity.toFixed(1)} of ${operations.physicalCapacity}`,
        `Active vehicles: ${operations.vehiclesInService} of ${operations.fleetSize} in service${recovering > 0 ? ` · ${recovering} restocking at base` : ""}`,
        `Building condition: ${Math.round(operations.condition)}%${operations.fleetSize > 0 ? ` · fleet ${Math.round(operations.fleetCondition)}%` : ""}`,
        `Bottleneck: ${FACILITY_LIMIT_COPY[operations.limitingFactor]}`,
        ...institutionLines(core, serviceFacility, operations),
        `Open jobs: ${openJobs}${waitingJobs > 0 ? ` · ${waitingJobs} waiting citywide` : ""}`,
        `Operating cost: $${Math.round((definition.monthlyOperatingCost * core.services.getFunding(serviceFacility.department)) / 100).toLocaleString()}`,
      ],
    };
  }

  const facility = core.utilities
    .listFacilities()
    .find((item) => item.x === x && item.y === y);
  if (facility) {
    const lines = [
      `ID: ${facility.id}`,
      `Operating cost is included in recurring city expenses.`,
    ];
    if (facility.type === "power") {
      const maintenance = core.utilities.powerMaintenanceView(facility.id);
      if (maintenance) {
        const status = {
          online: "Online",
          offline: "Offline for planned maintenance",
          deferred: "Maintenance deferred to protect feeder coverage",
          disconnected: "No connected feeder",
        }[maintenance.status];
        lines.push(
          `${status}: ${maintenance.capacity} effective of ${UTILITY_DEFINITIONS.power.capacity} rated power units at tick ${maintenance.tick}.`,
        );
        if (maintenance.nextTick !== null)
          lines.push(
            `Next planned maintenance opportunity: tick ${maintenance.nextTick}.`,
          );
      } else {
        lines.push("Power maintenance status: pending next utility pass.");
      }
      const backup = core.utilities.powerBackupView(facility.id);
      lines.push(
        backup === null
          ? "Alternate feeder supply: pending next utility pass"
          : `Alternate feeder supply: ${backup.toFixed(2)} power units in the last utility pass`,
      );
    }
    if (facility.type === "water") {
      const water = core.waterSupplyFacilityAt(x, y);
      if (water) {
        lines.push(
          `Storage: ${water.storageUnits} / ${WATER_SUPPLY_RULES.storageCapacityPerFacility} units`,
        );
        // Flow lines describe the last pass; before the first pass after
        // placement, save load or rollback there is none for this facility,
        // and zero flows would falsely read as an outage next to the
        // pass-derived service ratios shown elsewhere.
        const waterPass = core.waterSupply.lastPass();
        if (
          waterPass?.facilities.some((row) => row.facilityId === facility.id)
        ) {
          lines.push(
            `Production: ${water.productionUnits} units/pass · Delivered: ${water.deliveredUnits} · Spilled: ${water.spilledUnits}`,
            `Zone demand: ${water.zoneDemandUnits} units · Zone delivered: ${water.zoneDeliveredUnits} units`,
            `Backup water supplied: ${water.alternateDeliveredUnits} units (tick ${waterPass.tick})`,
          );
        } else {
          lines.push(`Water flows: pending next pass`);
        }
      }
      const allocation = core.waterSupply.sourceAllocationView(facility.id);
      if (allocation?.kind === "mapped") {
        const count = allocation.connectedPumps;
        lines.push(
          `Mapped ${allocation.source} intake at tick ${allocation.tick}: ${allocation.usedUnits} / ${allocation.capUnits} units used · ${count} connected ${count === 1 ? "pump" : "pumps"} · ${allocation.remainingUnits} unused`,
        );
        if (allocation.connected) {
          lines.push(
            `This pump produced ${allocation.productionUnits} units · ${allocation.availableBeforeUnits} available at its turn · lift limit ${allocation.pumpLimitUnits}${allocation.sourceLimited ? " · Source budget limited production" : ""}${allocation.liftDerated ? " · Lift reduced rated capacity" : ""}`,
          );
        } else {
          lines.push(
            "This pump was disconnected in that pass and used none of the source budget.",
          );
        }
      } else if (allocation?.kind === "unmapped") {
        lines.push(
          `No mapped shared intake in the last water pass (tick ${allocation.tick}).`,
        );
      }
      // 9.2: wastewater read-only lines. The pending line is a pure
      // derivation (empty queue for a facility no pass has synced yet);
      // flow lines describe the last pass only, mirroring the water lines
      // above, so reads never create queue records.
      const wastewater = core.wastewaterFacilityAt(x, y);
      if (wastewater) {
        lines.push(
          `Wastewater pending: ${wastewater.pendingUnits} / ${WASTEWATER_RULES.queueCapacityPerFacility} units`,
        );
        const passRow = core.wastewater
          .lastPass()
          ?.facilities.some((row) => row.facilityId === facility.id);
        if (passRow) {
          lines.push(
            `Wastewater collected: ${wastewater.collectedUnits} units · Treated: ${wastewater.treatedUnits} units · Discharged: ${wastewater.dischargedUnits} units`,
            `Zone wastewater inflow: ${wastewater.zoneInflowUnits} units · Zone treated: ${wastewater.zoneTreatedUnits} units`,
          );
        }
      }
    }
    return {
      kind: "utility",
      title: `${facility.type[0]?.toUpperCase() ?? ""}${facility.type.slice(1)} facility`,
      lines,
    };
  }

  const road = core.roads.get(x, y);
  if (road) {
    core.transportationGraph.rebuildIfNeeded(core.roads);
    const node = core.transportationGraph.findNodeAt(x, y);
    const edges = node ? core.transportationGraph.outgoingEdges(node.id) : [];
    const metricByEdge = new Map(
      core.traffic.edgeMetrics.map((metric) => [metric.edgeId, metric]),
    );
    const metrics = edges
      .map((edge) => metricByEdge.get(edge.id))
      .filter((metric) => metric !== undefined);
    const avg = (
      selector: (metric: NonNullable<(typeof metrics)[number]>) => number,
    ): number =>
      metrics.length === 0
        ? 0
        : metrics.reduce((sum, metric) => sum + selector(metric), 0) /
          metrics.length;
    const definition = ROAD_DEFINITIONS[road.type];
    const pavement = core.pavementMaintenanceAt(x, y);
    const outside = core.economyDomain.trade.getGateway(`gateway:${x}:${y}`);
    return {
      kind: "road",
      title: `${road.type[0]?.toUpperCase() ?? ""}${road.type.slice(1)} road`,
      lines: [
        ...(outside
          ? [
              `Outside road connection: regional freight gateway · Import capacity ${outside.importCapacity} · Export capacity ${outside.exportCapacity}`,
            ]
          : []),
        `Capacity: ${definition.weightedVehicleCapacityPerMinute} weighted vehicles/min`,
        `Free-flow speed: ${definition.freeFlowSpeedCellsPerSecond.toFixed(1)} cells/s`,
        `Traffic volume: ${avg((metric) => metric.weightedVehicles).toFixed(1)}`,
        `Congestion: ${Math.round(avg((metric) => metric.congestion) * 100)}%`,
        `Average speed: ${avg((metric) => metric.averageSpeedCellsPerSecond).toFixed(2)} cells/s`,
        ...(pavement
          ? [
              `Pavement condition: ${(pavement.condition * 100).toFixed(1)}% on the weakest linked segment`,
              `Road maintenance: ${pavement.wornSegments} of ${pavement.linkedSegments} connected links worn`,
            ]
          : ["Road maintenance: no connected links"]),
        ...roadTransportLines(core, x, y),
      ],
    };
  }

  const terrain = core.terrain.get(x, y);
  const physical = core.world.terrainSampleAt(x, y);
  const geology = core.world.geologicalSurveyAt(x, y);
  const watershed = core.world.watershedSurveyAt(x, y);
  return {
    kind: "terrain",
    title: terrain.biome[0]!.toUpperCase() + terrain.biome.slice(1),
    lines: [
      `Elevation: ${physical.elevationMeters.toFixed(3)} m`,
      `Slope: ${(physical.slope * 100).toFixed(1)}%`,
      `Buildable: ${terrain.buildable ? "yes" : "no"}`,
      ...(geology
        ? [
            `Ground material: ${geology.material.replaceAll("_", " ")}`,
            `In-place upper stratum: ${geology.inPlaceVolumeM3.toFixed(1)} m³`,
            `Dry excavation envelope: ${geology.dryCutVolumeM3.toFixed(1)} m³ to ${geology.dryCutDepthMeters.toFixed(3)} m`,
            `Groundwater: ${geology.groundwaterDepthMeters.toFixed(3)} m · Bedrock: ${geology.bedrockDepthMeters.toFixed(3)} m below surface`,
            ...geology.constraints,
            "Survey quantities are in place, not proven reserves or extraction permission.",
          ]
        : ["Geological survey unavailable."]),
      ...(watershed
        ? [
            `Watershed: ${watershed.watershedId}`,
            `Upstream contribution: ${watershed.contributingAreaM2.toFixed(0)} m² · Basin: ${watershed.basinAreaM2.toFixed(0)} m²`,
            `Drainage outlet: (${watershed.outlet.x}, ${watershed.outlet.y}) · ${watershed.outletKind}`,
            `Downstream route: ${watershed.downstreamDistanceMeters.toFixed(1)} m${watershed.nextCell ? ` · Next cell: (${watershed.nextCell.x}, ${watershed.nextCell.y})` : " · At outlet"}`,
            `Basin channels: ${watershed.channelCount} reaches · ${watershed.channelLengthMeters.toFixed(1)} m`,
          ]
        : ["Watershed survey unavailable: drainage topology is inconsistent."]),
      ...localHeatLines(core.heatExposureAt(x, y)),
      ...greenCorridorLines(core, x, y),
    ],
  };
}

export function inspectFreightVehicle(
  core: SimulationCore,
  vehicleId: string,
): Inspection {
  const vehicle = core.economyDomain.freightVehicles.getVehicle(vehicleId);
  if (!vehicle)
    return {
      kind: "road",
      title: "Unknown freight vehicle",
      lines: [`ID: ${vehicleId}`],
    };
  return {
    kind: "road",
    title: "Freight shipment",
    lines: [
      `Vehicle: ${vehicle.id}`,
      `Commodity: ${vehicle.shipment.commodity}`,
      `Quantity: ${vehicle.shipment.quantity.toFixed(1)}`,
      `Origin: ${vehicle.shipment.originId}`,
      `Destination: ${vehicle.shipment.destinationId}`,
      `Route progress: ${vehicle.currentEdgeIndex + 1}/${vehicle.routeEdgeIds.length}`,
      `Delay: ${vehicle.delayTicks.toFixed(1)} ticks`,
      `Logistics cost: ${vehicle.shipment.generalizedCost.toFixed(2)}`,
    ],
  };
}

export function inspectFreightGateway(
  core: SimulationCore,
  gatewayId: string,
): Inspection {
  const gateway = core.economyDomain.trade.getGateway(gatewayId);
  if (!gateway)
    return {
      kind: "road",
      title: "Unknown freight gateway",
      lines: [`ID: ${gatewayId}`],
    };
  const vehicles = core.economyDomain.freightVehicles.listVehicles();
  const inbound = vehicles
    .filter(
      (v) =>
        v.shipment.originKind === "gateway" &&
        v.shipment.originId === gatewayId,
    )
    .reduce((s, v) => s + v.shipment.quantity, 0);
  const outbound = vehicles
    .filter(
      (v) =>
        v.shipment.destinationKind === "gateway" &&
        v.shipment.destinationId === gatewayId,
    )
    .reduce((s, v) => s + v.shipment.quantity, 0);
  return {
    kind: "road",
    title: "Freight gateway",
    lines: [
      `ID: ${gateway.id}`,
      `Import / export capacity: ${gateway.importCapacity} / ${gateway.exportCapacity}`,
      `Current inbound / outbound cargo: ${inbound.toFixed(1)} / ${outbound.toFixed(1)}`,
      `External demand index: ${gateway.externalDemandIndex.toFixed(2)}`,
    ],
  };
}

export function inspectTransitLine(
  core: SimulationCore,
  lineId: string,
): Inspection {
  const line = core.transit.getLine(lineId);
  if (!line)
    return {
      kind: "transit-line",
      title: "Unknown transit line",
      lines: [`ID: ${lineId}`],
    };
  const operations = core.mobility.operations.peekLineWithVehicles(
    line.id,
    core.mobility.vehicles,
  );
  const stopNames = line.stopIds.map(
    (stopId) => core.transit.getStop(stopId)?.id ?? stopId,
  );
  return {
    kind: "transit-line",
    title: line.name,
    lines: [
      `ID: ${line.id}`,
      `Mode: ${line.mode}`,
      `Status: ${line.enabled ? "enabled" : "disabled"}`,
      `Stops: ${stopNames.length} · ${stopNames.join(" → ") || "none"}`,
      `Headway: ${line.headwayTicks} ticks`,
      ...transitTimetableLines(core, line),
      `Fare: $${line.fare.toFixed(2)}`,
      `Fleet: ${operations.activeVehicles} active / ${operations.fleetLimit} limit`,
      `Ridership: ${operations.completedPassengerWeight.toFixed(1)}`,
      `Boardings: ${operations.boardings.toFixed(1)}`,
      `Reliability: ${Math.round(operations.reliability * 100)}%`,
      `Delay: ${operations.delayTicks.toFixed(1)} ticks`,
      `Operating cost: $${operations.operatingCost.toFixed(2)}`,
      `Fare revenue: $${operations.fareRevenue.toFixed(2)}`,
      `Cost recovery: ${Math.round(operations.costRecovery * 100)}%`,
    ],
  };
}

export function inspectTransitVehicle(
  core: SimulationCore,
  vehicleId: string,
): Inspection {
  const vehicle = core.mobility.vehicles.getVehicle(vehicleId);
  if (!vehicle)
    return {
      kind: "transit-vehicle",
      title: "Unknown transit vehicle",
      lines: [`ID: ${vehicleId}`],
    };
  const line = core.transit.getLine(vehicle.lineId);
  const onboard = vehicle.onboard.reduce(
    (sum, cohort) => sum + cohort.travelerWeight,
    0,
  );
  const nextIndex =
    vehicle.state === "moving"
      ? vehicle.stopIndex + (vehicle.directionKey === "forward" ? 1 : -1)
      : vehicle.stopIndex + (vehicle.directionKey === "forward" ? 1 : -1);
  const nextStopId =
    line?.stopIds[nextIndex] ?? line?.stopIds[vehicle.stopIndex];
  const nextStop = nextStopId ? core.transit.getStop(nextStopId) : undefined;
  return {
    kind: "transit-vehicle",
    title: `${vehicle.mode.toUpperCase()} vehicle`,
    lines: [
      `ID: ${vehicle.id}`,
      `Line: ${line?.name ?? vehicle.lineId}`,
      `State: ${vehicle.state}`,
      `Direction: ${vehicle.directionKey}`,
      `Load: ${onboard.toFixed(1)} / ${vehicle.capacity}`,
      `Delay: ${vehicle.delayTicks.toFixed(1)} ticks`,
      `Next stop: ${nextStop?.id ?? "terminus"}`,
    ],
  };
}
