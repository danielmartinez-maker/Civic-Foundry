import {
  polygonArea,
  polygonDifference,
} from "../../world/cadastre/Geometry.ts";
import type {
  ParcelDevelopmentEnvelope,
  ParkingRequirementRates,
  UseType,
  ZoningCandidate,
  ZoningComplianceResult,
  ZoningConstraint,
} from "./ZoningTypes.ts";

const AREA_TOLERANCE_M2 = 0.01;
const NUMERIC_TOLERANCE = 1e-9;

/**
 * Site area consumed by one surface parking space including its share of
 * aisle and circulation area. Uncovered site area is assumed parkable at
 * this rate, so structured parking is not modelled.
 */
export const PARKING_AREA_PER_SPACE_M2 = 25;

/**
 * Street frontage consumed by one parallel curb parking space, including
 * manoeuvring clearance. Curb spaces are credited against the parking
 * minimum because street-wall development (front setback 0, high
 * coverage) has almost no uncovered site area left for surface spaces,
 * while real main-street retail relies on curb parking; without the
 * credit a whole typology is parking-illegal on a standard parcel. The
 * credit applies in every district: it is physical street supply tied to
 * the parcel's street frontage, while district policy already lives on
 * the requirement side (the per-use rates). It is a derived compliance
 * credit only, not curb inventory: the transportation curb model remains
 * the authority for actual curb facilities and reservations.
 */
export const CURB_SPACE_LENGTH_METERS = 6;

/** Whole curb spaces the street frontage can hold; never negative. */
export function curbParkingSpaces(frontageMeters: number): number {
  if (!Number.isFinite(frontageMeters)) {
    throw new Error("parking frontage must be finite");
  }
  // The tolerance keeps a frontage that is a whole number of spaces up to
  // floating-point edge-length error from flooring one space short.
  return Math.floor(
    (Math.max(0, frontageMeters) + NUMERIC_TOLERANCE) /
      CURB_SPACE_LENGTH_METERS,
  );
}

/**
 * Whole spaces provided: surface spaces on the uncovered site area plus
 * curb spaces credited from the street frontage. Never negative.
 */
export function providedParkingSpaces(
  parcelAreaM2: number,
  footprintAreaM2: number,
  frontageMeters = 0,
): number {
  if (!Number.isFinite(parcelAreaM2) || !Number.isFinite(footprintAreaM2)) {
    throw new Error("parking areas must be finite");
  }
  const uncoveredM2 = Math.max(0, parcelAreaM2 - Math.max(0, footprintAreaM2));
  return (
    Math.floor(uncoveredM2 / PARKING_AREA_PER_SPACE_M2) +
    curbParkingSpaces(frontageMeters)
  );
}

/**
 * Whole spaces required for a gross floor area. When floor area by use is
 * known the requirement is the share-weighted sum of the per-use rates;
 * otherwise the highest rate among the candidate uses applies to the whole
 * floor area (the conservative rule for an unallocated mix). A use with no
 * rate in the district has no parking minimum. Zero floor area requires
 * zero spaces.
 */
export function requiredParkingSpaces(
  grossFloorAreaM2: number,
  uses: readonly UseType[],
  rates: ParkingRequirementRates,
  grossFloorAreaByUseM2?: Readonly<Partial<Record<UseType, number>>>,
): number {
  if (!Number.isFinite(grossFloorAreaM2))
    throw new Error("gross floor area must be finite");
  if (grossFloorAreaByUseM2 !== undefined) {
    let weighted = 0;
    for (const use of [...new Set(uses)].sort()) {
      const areaM2 = grossFloorAreaByUseM2[use] ?? 0;
      if (!Number.isFinite(areaM2) || areaM2 < 0) {
        throw new Error(
          `gross floor area for ${use} must be finite and non-negative`,
        );
      }
      weighted += (areaM2 * parkingRate(rates, use)) / 100;
    }
    return ceilSpaces(weighted);
  }
  if (grossFloorAreaM2 <= 0 || uses.length === 0) return 0;
  const highestRate = Math.max(
    ...[...new Set(uses)].map((use) => parkingRate(rates, use)),
  );
  return ceilSpaces((grossFloorAreaM2 * highestRate) / 100);
}

function parkingRate(rates: ParkingRequirementRates, use: UseType): number {
  const rate = rates[use] ?? 0;
  if (!Number.isFinite(rate) || rate < 0) {
    throw new Error(`parking rate for ${use} must be finite and non-negative`);
  }
  return rate;
}

function ceilSpaces(exact: number): number {
  return Math.max(0, Math.ceil(exact - NUMERIC_TOLERANCE));
}

export class ZoningComplianceSystem {
  evaluate(
    candidate: ZoningCandidate,
    envelope: ParcelDevelopmentEnvelope,
  ): ZoningComplianceResult {
    const violations: ZoningConstraint[] = [];

    if (
      candidate.footprint.length < 3 ||
      envelope.buildableFootprint.length < 3
    ) {
      violations.push(
        violation(
          "footprint",
          "inside-buildable-envelope",
          "no-buildable-footprint",
          envelope.districtId,
        ),
      );
    } else {
      const outside = polygonDifference(
        candidate.footprint,
        envelope.buildableFootprint,
      ).reduce((sum, ring) => sum + polygonArea(ring), 0);
      if (outside > AREA_TOLERANCE_M2) {
        violations.push(
          violation(
            "footprint",
            AREA_TOLERANCE_M2,
            outside,
            envelope.districtId,
          ),
        );
      }
    }

    if (candidate.realizedFAR > envelope.effectiveFAR + NUMERIC_TOLERANCE) {
      violations.push(
        violation(
          "far",
          envelope.effectiveFAR,
          candidate.realizedFAR,
          envelope.districtId,
        ),
      );
    }
    if (
      candidate.coverageRatio >
      envelope.effectiveCoverageRatio + NUMERIC_TOLERANCE
    ) {
      violations.push(
        violation(
          "coverage",
          envelope.effectiveCoverageRatio,
          candidate.coverageRatio,
          envelope.districtId,
        ),
      );
    }
    if (candidate.heightMeters > envelope.maxHeightMeters + NUMERIC_TOLERANCE) {
      violations.push(
        violation(
          "height",
          envelope.maxHeightMeters,
          candidate.heightMeters,
          envelope.districtId,
        ),
      );
    }
    if (candidate.stories > envelope.maxStories) {
      violations.push(
        violation(
          "stories",
          envelope.maxStories,
          candidate.stories,
          envelope.districtId,
        ),
      );
    }

    const permitted = new Set(envelope.permittedUses);
    for (const use of [...new Set(candidate.uses)].sort()) {
      if (!permitted.has(use))
        violations.push(
          violation(
            "use",
            envelope.permittedUses.join(","),
            use,
            envelope.districtId,
          ),
        );
    }

    if (
      !Number.isInteger(candidate.parkingSpaces) ||
      candidate.parkingSpaces < 0
    ) {
      throw new Error("candidate parkingSpaces must be a non-negative integer");
    }
    const required = requiredParkingSpaces(
      candidate.realizedFAR * envelope.parcelAreaM2,
      candidate.uses,
      envelope.parkingSpacesPer100M2ByUse,
      candidate.grossFloorAreaByUseM2,
    );
    const provided = candidate.parkingSpaces;
    if (provided < required) {
      violations.push(
        violation("parking", required, provided, envelope.districtId),
      );
    }

    return Object.freeze({
      legal: violations.length === 0,
      violations: Object.freeze(violations.sort(compareViolations)),
      requiredParkingSpaces: required,
      providedParkingSpaces: provided,
      parkingShortfallSpaces: Math.max(0, required - provided),
    });
  }
}

function violation(
  code: ZoningConstraint["code"],
  limit: number | string,
  actual: number | string,
  sourceId: string,
): ZoningConstraint {
  return Object.freeze({ code, limit, actual, sourceId });
}

function compareViolations(
  left: ZoningConstraint,
  right: ZoningConstraint,
): number {
  return (
    left.code.localeCompare(right.code) ||
    String(left.actual ?? "").localeCompare(String(right.actual ?? ""))
  );
}
