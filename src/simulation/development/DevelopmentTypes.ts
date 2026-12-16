import type { BuildingIntensity } from "../../data/buildings.ts";
import type { UseType } from "../zoning/ZoningTypes.ts";
import type { ZoneType } from "../core/types.ts";

export type DevelopmentParcelContext = Readonly<{
  demand: number;
  taxRate: number;
  personAccessibility: number;
  freightAccessibility: number;
  serviceQuality: number;
  neighborhoodQuality: number;
  utilityRatio: number;
  constructionCostIndex: number;
  marketInterestRate: number;
  zoningMaxIntensity: BuildingIntensity;
  marketPressure: number;
  marketRentMultiplier: number;
  marketVacancyRate: number;
  landValueMultiplier: number;
  policyAffordableHousingShare?: number;
  policyDevelopmentFeeRate?: number;
  policyPermittingCostReduction?: number;
}>;

export type PhysicalDevelopmentContext = Readonly<{
  taxRate: number;
  personAccessibility: number;
  freightAccessibility: number;
  serviceQuality: number;
  neighborhoodQuality: number;
  utilityRatio: number;
  constructionCostIndex: number;
  marketInterestRate: number;
  marketVacancyRate: number;
  landValuePerM2: number;
  marketRentPerM2ByUse: Readonly<Partial<Record<UseType, number>>>;
  demolitionCost: number;
  relocationCost: number;
  sitePreparationCost: number;
  developerLeverage: number;
  financingSpread: number;
  policyAffordableHousingShare?: number | undefined;
  policyDevelopmentFeeRate?: number | undefined;
  policyPermittingCostReduction?: number | undefined;
}>;

export type DevelopmentFeasibilityResult = Readonly<{
  lotId: string;
  definitionId: string;
  zone: ZoneType;
  legal: boolean;
  feasible: boolean;
  landValue: number;
  accessScore: number;
  achievableRent: number;
  rentableCapacity: number;
  grossPotentialRent: number;
  vacancyRate: number;
  effectiveGrossIncome: number;
  operatingExpenses: number;
  propertyTaxes: number;
  netOperatingIncome: number;
  hardConstructionCost: number;
  softCosts: number;
  sitePreparationCost: number;
  preFinanceDevelopmentCost: number;
  marketFinancingCost: number;
  totalDevelopmentCost: number;
  capRate: number;
  stabilizedValue: number;
  yieldOnCost: number;
  returnOnCost: number;
  residualLandValue: number;
  riskScore: number;
  rejectionReasons: readonly string[];
}>;

export type PhysicalDevelopmentFeasibilityResult =
  DevelopmentFeasibilityResult &
    Readonly<{
      siteId: string;
      candidateId: string;
      typologyId: string;
      grossFloorAreaM2: number;
      usableFloorAreaM2: number;
      improvementValue: number;
      demolitionCost: number;
      relocationCost: number;
      constructionTicks: number;
      requiredParkingSpaces: number;
      providedParkingSpaces: number;
      parkingShortfallSpaces: number;
    }>;

export type DeveloperPreferences = Readonly<Record<ZoneType, number>>;

export type DeveloperSeed = Readonly<{
  id: string;
  availableCapital: number;
  hurdleRate: number;
  maxLeverage: number;
  financingSpread: number;
  riskTolerance: number;
  maxConcurrentProjects: number;
  minimumProjectCost: number;
  preferences: DeveloperPreferences;
}>;

export type DeveloperState = DeveloperSeed &
  Readonly<{
    committedCapital: number;
  }>;

export type DeveloperMarketContext = Readonly<{
  tick: number;
  marketInterestRate: number;
}>;

export type DevelopmentBid = Readonly<{
  id: string;
  lotId: string;
  definitionId: string;
  physicalCandidateId?: string;
  zone: ZoneType;
  developerId: string;
  expectedReturn: number;
  expectedReturnMargin: number;
  requiredEquity: number;
  financingCost: number;
  totalDevelopmentCost: number;
  preferenceBonus: number;
  capitalEfficiencyBonus: number;
  residualValueBonus: number;
  riskPenalty: number;
  rankScore: number;
  residualLandValue: number;
}>;

export type DevelopmentAward = DevelopmentBid &
  Readonly<{
    awardId: string;
    buildingId: string;
    awardTick: number;
    completionTick: number;
    releaseTick: number;
  }>;

export type DeveloperCommitment = Readonly<{
  awardId: string;
  buildingId: string;
  lotId: string;
  definitionId: string;
  developerId: string;
  equity: number;
  awardTick: number;
  completionTick: number;
  releaseTick: number;
  expectedReturn: number;
}>;

export type DeveloperMarketStateSnapshot = Readonly<{
  developers: readonly DeveloperState[];
  commitments: readonly DeveloperCommitment[];
}>;
