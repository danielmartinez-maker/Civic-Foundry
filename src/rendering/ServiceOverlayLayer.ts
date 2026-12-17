import type { SimulationCore } from "../simulation/core/SimulationCore.ts";

export type ServiceOverlayMode =
  | "none"
  | "quality"
  | "fire"
  | "police"
  | "healthcare"
  | "education"
  | "garbage"
  | "landfill-readiness";
export type ServiceOverlayCell = Readonly<{
  x: number;
  y: number;
  value: number;
  label: string;
}> &
  (
    | Readonly<{ buildingId: string; facilityId?: never }>
    | Readonly<{ facilityId: string; buildingId?: never }>
  );
export type ServiceOverlaySnapshot = Readonly<{
  mode: ServiceOverlayMode;
  cells: readonly ServiceOverlayCell[];
  legend: string;
}>;

const clamp01 = (value: number): number =>
  Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0));

const formatWaste = (units: number): string =>
  units > 0 && units < 0.01 ? "<0.01" : String(Number(units.toFixed(2)));

function mapLandfillReadiness(core: SimulationCore): ServiceOverlaySnapshot {
  const mode = "landfill-readiness";
  const sites = core.civicInstitutions.landfillClosureReadiness();
  if (sites.length === 0)
    return Object.freeze({
      mode,
      cells: Object.freeze([]),
      legend:
        "No civic waste depots. Place a Waste depot to assess modeled closure readiness.",
    });

  const labels = {
    "queued-waste": "queued waste to divert",
    "deposited-waste": "buried waste remains",
    "replacement-headroom": "no spare room after diversion",
  } as const;
  const cells = sites.map((site): ServiceOverlayCell => {
    const physicalWaste = site.queued > 0 || site.deposited > 0;
    return {
      facilityId: site.facilityId,
      x: site.x,
      y: site.y,
      value: physicalWaste ? 0 : site.blockers.length > 0 ? 0.5 : 1,
      label: physicalWaste
        ? "Waste on site"
        : site.blockers.length > 0
          ? "No spare"
          : "Review",
    };
  });
  const nearTermLimit = 3;
  const priorities = [...sites].sort(
    (a, b) =>
      b.blockers.length - a.blockers.length ||
      a.facilityId.localeCompare(b.facilityId),
  );
  const details = priorities
    .slice(0, nearTermLimit)
    .map(
      (site) =>
        "(" +
        site.x +
        ", " +
        site.y +
        ") " +
        formatWaste(site.queued) +
        " queued · " +
        formatWaste(site.deposited) +
        "/" +
        formatWaste(site.capacity) +
        " deposited · " +
        formatWaste(site.alternateHeadroom) +
        " spare elsewhere. " +
        (site.blockers.map((blocker) => labels[blocker]).join(", ") ||
          "No modeled storage blocker") +
        ".",
    );
  if (sites.length > nearTermLimit)
    details.push("+" + (sites.length - nearTermLimit) + " other depots.");
  return Object.freeze({
    mode,
    cells: Object.freeze(cells),
    legend:
      "Waste units. " +
      details.join(" ") +
      " Storage estimate, not a closure approval. Haul access and staffing are not assessed.",
  });
}

export function mapServiceOverlay(
  core: SimulationCore,
  mode: ServiceOverlayMode,
): ServiceOverlaySnapshot {
  if (mode === "landfill-readiness") return mapLandfillReadiness(core);
  const cells = core.buildings
    .occupied()
    .map((building) => {
      const quality = core.neighborhoodSnapshot.perBuilding[building.id];
      const value =
        mode === "quality"
          ? (quality?.combinedServiceQuality ?? 0)
          : mode === "fire"
            ? (quality?.fireSafety ?? 0)
            : mode === "police"
              ? (quality?.policeSafety ?? 0)
              : mode === "healthcare"
                ? (quality?.healthcareAccess ?? 0)
                : mode === "education"
                  ? (quality?.educationAccess ?? 0)
                  : mode === "garbage"
                    ? (quality?.garbageCleanliness ?? 0)
                    : 0;
      const normalized = clamp01(value);
      return {
        buildingId: building.id,
        x: building.x,
        y: building.y,
        value: normalized,
        label: `${Math.round(normalized * 100)}%`,
      };
    })
    .sort((a, b) => a.buildingId.localeCompare(b.buildingId));
  const labels: Record<
    Exclude<ServiceOverlayMode, "landfill-readiness">,
    string
  > = {
    none: "Service overlay off.",
    quality: "Combined service quality: 0% unserved → 100% well served.",
    fire: "Fire safety: 0% poor response/access → 100% strong protection.",
    police: "Police safety: 0% poor response/access → 100% strong protection.",
    healthcare:
      "Healthcare access: 0% unreachable/saturated → 100% strong access.",
    education:
      "Education access: 0% unreachable/overcrowded → 100% strong access.",
    garbage:
      "Garbage cleanliness: 0% severe collection failure → 100% reliable collection.",
  };
  return Object.freeze({
    mode,
    cells: Object.freeze(cells),
    legend: labels[mode],
  });
}
