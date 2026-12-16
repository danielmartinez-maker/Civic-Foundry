import type { PolygonRing } from "../../world/cadastre/Geometry.ts";

export type UseType =
  | "residential"
  | "retail"
  | "office"
  | "hospitality"
  | "light-industrial"
  | "heavy-industrial"
  | "logistics"
  | "civic";

/** Minimum off-street parking, in spaces per 100 m² of gross floor area, by use. */
export type ParkingRequirementRates = Readonly<
  Partial<Record<UseType, number>>
>;

export type ZoningDistrict = Readonly<{
  id: string;
  permittedUses: readonly UseType[];
  conditionalUses: readonly UseType[];
  maxFAR: number;
  maxHeightMeters: number;
  maxStories?: number;
  maxCoverageRatio: number;
  frontSetbackMeters: number;
  rearSetbackMeters: number;
  sideSetbackMeters: number;
  minParcelAreaM2: number;
  minFrontageMeters: number;
  maxResidentialUnitsPerHectare?: number;
  parkingSpacesPer100M2ByUse: ParkingRequirementRates;
}>;

export type ZoningOverlayKind =
  | "floodplain"
  | "historic"
  | "airport-height"
  | "transit-oriented"
  | "waterfront"
  | "environmental"
  | "downtown-bonus"
  | "affordable-housing-bonus";

export type ZoningOverlay = Readonly<{
  id: string;
  kind: ZoningOverlayKind;
  parcelIds: readonly string[];
  maxFARMultiplier?: number;
  maxHeightMeters?: number;
  maxCoverageRatio?: number;
  additionalFrontSetbackMeters?: number;
  additionalRearSetbackMeters?: number;
  additionalSideSetbackMeters?: number;
  permittedUseAdditions?: readonly UseType[];
  prohibitedUses?: readonly UseType[];
}>;

export type ParcelZoningAssignment = Readonly<{
  parcelId: string;
  districtId: string;
  overlayIds: readonly string[];
}>;

export type ZoningConstraintCode =
  | "use"
  | "footprint"
  | "far"
  | "height"
  | "stories"
  | "coverage"
  | "parking"
  | "front-setback"
  | "rear-setback"
  | "side-setback"
  | "minimum-area"
  | "minimum-frontage"
  | "disconnected-envelope"
  | "overlay";

export type ZoningConstraint = Readonly<{
  code: ZoningConstraintCode;
  limit: number | string;
  actual?: number | string;
  sourceId?: string;
}>;

export type ParcelDevelopmentEnvelope = Readonly<{
  parcelId: string;
  districtId: string;
  buildableFootprint: PolygonRing;
  parcelAreaM2: number;
  frontageMeters: number;
  maxFootprintAreaM2: number;
  maxGrossFloorAreaM2: number;
  maxHeightMeters: number;
  maxStories: number;
  allowedFAR: number;
  effectiveFAR: number;
  effectiveCoverageRatio: number;
  permittedUses: readonly UseType[];
  parkingSpacesPer100M2ByUse: ParkingRequirementRates;
  /**
   * Spaces required at maxGrossFloorAreaM2 under the highest rate among the
   * permitted uses (the conservative pre-candidate control; a candidate with
   * known use shares is assessed on its weighted requirement instead).
   */
  requiredParkingSpaces: number;
  /**
   * Spaces provided at maxFootprintAreaM2: surface spaces on the
   * uncovered site area plus curb spaces credited from frontageMeters.
   */
  providedParkingSpacesAtMaxFootprint: number;
  limitingConstraints: readonly ZoningConstraint[];
}>;

export type ZoningCandidate = Readonly<{
  footprint: PolygonRing;
  realizedFAR: number;
  coverageRatio: number;
  heightMeters: number;
  stories: number;
  uses: readonly UseType[];
  /** Gross floor area by use, when known; weights the parking requirement. */
  grossFloorAreaByUseM2?: Readonly<Partial<Record<UseType, number>>>;
  /**
   * Spaces provided, derived from uncovered site area plus the curb
   * frontage credit.
   */
  parkingSpaces: number;
}>;

export type ZoningComplianceResult = Readonly<{
  legal: boolean;
  violations: readonly ZoningConstraint[];
  requiredParkingSpaces: number;
  providedParkingSpaces: number;
  parkingShortfallSpaces: number;
}>;
