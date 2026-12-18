export type Commodity = 'industrial_inputs' | 'manufactured_goods' | 'consumer_goods';
export type FirmArchetype = 'retail_local' | 'wholesale_logistics' | 'light_manufacturing' | 'assembly_manufacturing';

export type ArchetypeDefinition = Readonly<{
  zone: 'commercial' | 'industrial';
  jobCapacity: number;
  baseProductivity: number;
  storageCapacity: number;
  targetStock: Partial<Record<Commodity, number>>;
  consumes?: Readonly<{ commodity: Commodity; units: number }>;
  produces?: Readonly<{ commodity: Commodity; units: number }>;
  freightIntensity: number;
}>;

export const ECONOMY_CADENCE = Object.freeze({ production: 50, replenishment: 100, lifecycle: 250 });

/** Fraction of unreserved consumer goods lost per production interval. */
export const CONSUMER_GOODS_SPOILAGE = Object.freeze({
  retail_local: 0.01,
  wholesale_logistics: 0.005,
});
export const ECONOMY_PRICES = Object.freeze({
  industrial_inputs: 8,
  manufactured_goods: 16,
  consumer_goods: 24,
  wagePerJob: 0.35,
  utilityPerJob: 0.08,
  taxRateProxy: 0.08,
  gatewayHandlingPerUnit: 0.4,
  logisticsPerTickUnit: 0.002,
});
export const LIFECYCLE = Object.freeze({
  initialCashHealth: 0.6,
  distressHealth: 0.28,
  closeHealth: 0.08,
  recoverHealth: 0.45,
  lossCyclesToClose: 4,
  recoveryCyclesToOperate: 2,
  formationThreshold: 0.35,
  /** Time a still-occupied building waits before another economic tenancy applies. */
  relettingDelayTicks: ECONOMY_CADENCE.lifecycle * 2,
  healthMarginScale: 0.012,
});

export const ARCHETYPES: Readonly<Record<FirmArchetype, ArchetypeDefinition>> = Object.freeze({
  retail_local: { zone: 'commercial', jobCapacity: 8, baseProductivity: 1, storageCapacity: 40, targetStock: { consumer_goods: 20 }, consumes: { commodity: 'consumer_goods', units: 2 }, freightIntensity: 1 },
  wholesale_logistics: { zone: 'commercial', jobCapacity: 8, baseProductivity: 1, storageCapacity: 80, targetStock: { manufactured_goods: 30, consumer_goods: 20 }, consumes: { commodity: 'manufactured_goods', units: 2 }, produces: { commodity: 'consumer_goods', units: 2 }, freightIntensity: 1.5 },
  light_manufacturing: { zone: 'industrial', jobCapacity: 14, baseProductivity: 1, storageCapacity: 90, targetStock: { industrial_inputs: 30, manufactured_goods: 15 }, consumes: { commodity: 'industrial_inputs', units: 2 }, produces: { commodity: 'manufactured_goods', units: 2 }, freightIntensity: 1.5 },
  assembly_manufacturing: { zone: 'industrial', jobCapacity: 14, baseProductivity: 1.2, storageCapacity: 120, targetStock: { industrial_inputs: 40, manufactured_goods: 20 }, consumes: { commodity: 'industrial_inputs', units: 3 }, produces: { commodity: 'manufactured_goods', units: 3 }, freightIntensity: 2 },
});

// ---- 6R.1/6R.2 sectors. Data driven: each sector names the inputs its recipe
// draws on and the cost structure its firm accounts post every lifecycle cycle.
export type SectorId =
  | 'agriculture_extractive' | 'food_processing' | 'construction_materials' | 'steel_metals' | 'machinery'
  | 'automotive' | 'logistics_warehousing' | 'wholesale' | 'retail' | 'hospitality' | 'finance'
  | 'professional_services' | 'software_technology' | 'healthcare' | 'education' | 'culture_entertainment';

export type SkillMix = Readonly<{ low: number; mid: number; high: number }>;
export type RecipeInput = Readonly<{ input: string; share: number }>;
export type SectorDefinition = Readonly<{
  id: SectorId;
  label: string;
  /** V7 archetypes whose physical goods flows this sector runs on, during the transition. */
  archetypes: readonly FirmArchetype[];
  /** Where the sector operates today: as city firms, as gateway supply, or as civic institutions. */
  operatesAs: 'firm' | 'external_supply' | 'civic_institution' | 'catalogued';
  skills: SkillMix;
  recipe: readonly RecipeInput[];
  /** Multiplies the transitional commodity price on sales. */
  priceMultiplier: number;
  /** Multiplies the transitional wage per filled job. */
  wageMultiplier: number;
  rentPerJob: number;
  capexPerJob: number;
  energyIntensity: number;
}>;

const sector = (definition: SectorDefinition): SectorDefinition => Object.freeze({ ...definition, archetypes: Object.freeze([...definition.archetypes]), recipe: Object.freeze(definition.recipe.map((input) => Object.freeze({ ...input }))) });

export const SECTORS: Readonly<Record<SectorId, SectorDefinition>> = Object.freeze({
  agriculture_extractive: sector({ id: 'agriculture_extractive', label: 'Agriculture & extraction', archetypes: [], operatesAs: 'external_supply', skills: { low: 0.7, mid: 0.25, high: 0.05 }, recipe: [{ input: 'land', share: 0.4 }, { input: 'labor', share: 0.3 }, { input: 'energy', share: 0.15 }, { input: 'machinery', share: 0.15 }], priceMultiplier: 1, wageMultiplier: 0.8, rentPerJob: 0.05, capexPerJob: 0.06, energyIntensity: 1.2 }),
  food_processing: sector({ id: 'food_processing', label: 'Food processing', archetypes: ['light_manufacturing'], operatesAs: 'firm', skills: { low: 0.55, mid: 0.35, high: 0.1 }, recipe: [{ input: 'agriculture_extractive', share: 0.45 }, { input: 'labor', share: 0.25 }, { input: 'energy', share: 0.15 }, { input: 'logistics', share: 0.15 }], priceMultiplier: 0.95, wageMultiplier: 0.9, rentPerJob: 0.08, capexPerJob: 0.06, energyIntensity: 1.3 }),
  construction_materials: sector({ id: 'construction_materials', label: 'Construction materials', archetypes: ['light_manufacturing'], operatesAs: 'firm', skills: { low: 0.5, mid: 0.4, high: 0.1 }, recipe: [{ input: 'agriculture_extractive', share: 0.4 }, { input: 'energy', share: 0.25 }, { input: 'labor', share: 0.2 }, { input: 'logistics', share: 0.15 }], priceMultiplier: 1.05, wageMultiplier: 1, rentPerJob: 0.07, capexPerJob: 0.09, energyIntensity: 1.6 }),
  steel_metals: sector({ id: 'steel_metals', label: 'Steel & metals', archetypes: ['assembly_manufacturing'], operatesAs: 'firm', skills: { low: 0.4, mid: 0.45, high: 0.15 }, recipe: [{ input: 'agriculture_extractive', share: 0.35 }, { input: 'energy', share: 0.3 }, { input: 'labor', share: 0.2 }, { input: 'machinery', share: 0.15 }], priceMultiplier: 1.1, wageMultiplier: 1.1, rentPerJob: 0.08, capexPerJob: 0.14, energyIntensity: 2.2 }),
  machinery: sector({ id: 'machinery', label: 'Machinery', archetypes: ['assembly_manufacturing'], operatesAs: 'firm', skills: { low: 0.25, mid: 0.5, high: 0.25 }, recipe: [{ input: 'steel_metals', share: 0.4 }, { input: 'labor', share: 0.35 }, { input: 'energy', share: 0.1 }, { input: 'logistics', share: 0.15 }], priceMultiplier: 1.25, wageMultiplier: 1.25, rentPerJob: 0.09, capexPerJob: 0.12, energyIntensity: 1.2 }),
  automotive: sector({ id: 'automotive', label: 'Automotive manufacturing', archetypes: ['assembly_manufacturing'], operatesAs: 'firm', skills: { low: 0.3, mid: 0.45, high: 0.25 }, recipe: [{ input: 'steel_metals', share: 0.3 }, { input: 'machinery', share: 0.15 }, { input: 'labor', share: 0.3 }, { input: 'energy', share: 0.1 }, { input: 'logistics', share: 0.15 }], priceMultiplier: 1.35, wageMultiplier: 1.3, rentPerJob: 0.1, capexPerJob: 0.16, energyIntensity: 1.4 }),
  logistics_warehousing: sector({ id: 'logistics_warehousing', label: 'Logistics & warehousing', archetypes: ['wholesale_logistics'], operatesAs: 'firm', skills: { low: 0.6, mid: 0.3, high: 0.1 }, recipe: [{ input: 'labor', share: 0.4 }, { input: 'energy', share: 0.2 }, { input: 'commercial_space', share: 0.25 }, { input: 'machinery', share: 0.15 }], priceMultiplier: 0.95, wageMultiplier: 0.9, rentPerJob: 0.12, capexPerJob: 0.07, energyIntensity: 1.1 }),
  wholesale: sector({ id: 'wholesale', label: 'Wholesale', archetypes: ['wholesale_logistics'], operatesAs: 'firm', skills: { low: 0.4, mid: 0.45, high: 0.15 }, recipe: [{ input: 'manufactured_goods', share: 0.6 }, { input: 'labor', share: 0.2 }, { input: 'logistics', share: 0.15 }, { input: 'commercial_space', share: 0.05 }], priceMultiplier: 1, wageMultiplier: 1, rentPerJob: 0.1, capexPerJob: 0.04, energyIntensity: 0.8 }),
  retail: sector({ id: 'retail', label: 'Retail', archetypes: ['retail_local'], operatesAs: 'firm', skills: { low: 0.65, mid: 0.3, high: 0.05 }, recipe: [{ input: 'consumer_goods', share: 0.55 }, { input: 'labor', share: 0.25 }, { input: 'commercial_space', share: 0.15 }, { input: 'energy', share: 0.05 }], priceMultiplier: 1, wageMultiplier: 0.85, rentPerJob: 0.14, capexPerJob: 0.03, energyIntensity: 0.7 }),
  hospitality: sector({ id: 'hospitality', label: 'Hospitality', archetypes: ['retail_local'], operatesAs: 'firm', skills: { low: 0.7, mid: 0.25, high: 0.05 }, recipe: [{ input: 'food_processing', share: 0.4 }, { input: 'labor', share: 0.35 }, { input: 'commercial_space', share: 0.15 }, { input: 'energy', share: 0.1 }], priceMultiplier: 1.15, wageMultiplier: 0.85, rentPerJob: 0.15, capexPerJob: 0.04, energyIntensity: 1 }),
  finance: sector({ id: 'finance', label: 'Finance', archetypes: [], operatesAs: 'catalogued', skills: { low: 0.1, mid: 0.4, high: 0.5 }, recipe: [{ input: 'labor', share: 0.55 }, { input: 'commercial_space', share: 0.25 }, { input: 'software_technology', share: 0.2 }], priceMultiplier: 1.5, wageMultiplier: 1.6, rentPerJob: 0.2, capexPerJob: 0.05, energyIntensity: 0.5 }),
  professional_services: sector({ id: 'professional_services', label: 'Professional services', archetypes: [], operatesAs: 'catalogued', skills: { low: 0.1, mid: 0.45, high: 0.45 }, recipe: [{ input: 'labor', share: 0.6 }, { input: 'commercial_space', share: 0.25 }, { input: 'software_technology', share: 0.15 }], priceMultiplier: 1.35, wageMultiplier: 1.4, rentPerJob: 0.18, capexPerJob: 0.03, energyIntensity: 0.5 }),
  software_technology: sector({ id: 'software_technology', label: 'Software & technology', archetypes: [], operatesAs: 'catalogued', skills: { low: 0.05, mid: 0.35, high: 0.6 }, recipe: [{ input: 'labor', share: 0.65 }, { input: 'commercial_space', share: 0.2 }, { input: 'energy', share: 0.15 }], priceMultiplier: 1.6, wageMultiplier: 1.7, rentPerJob: 0.18, capexPerJob: 0.06, energyIntensity: 0.9 }),
  healthcare: sector({ id: 'healthcare', label: 'Healthcare', archetypes: [], operatesAs: 'civic_institution', skills: { low: 0.25, mid: 0.4, high: 0.35 }, recipe: [{ input: 'labor', share: 0.6 }, { input: 'machinery', share: 0.15 }, { input: 'energy', share: 0.1 }, { input: 'commercial_space', share: 0.15 }], priceMultiplier: 1.2, wageMultiplier: 1.3, rentPerJob: 0.12, capexPerJob: 0.08, energyIntensity: 1 }),
  education: sector({ id: 'education', label: 'Education', archetypes: [], operatesAs: 'civic_institution', skills: { low: 0.15, mid: 0.4, high: 0.45 }, recipe: [{ input: 'labor', share: 0.7 }, { input: 'commercial_space', share: 0.2 }, { input: 'energy', share: 0.1 }], priceMultiplier: 1, wageMultiplier: 1.1, rentPerJob: 0.1, capexPerJob: 0.04, energyIntensity: 0.7 }),
  culture_entertainment: sector({ id: 'culture_entertainment', label: 'Culture & entertainment', archetypes: [], operatesAs: 'catalogued', skills: { low: 0.45, mid: 0.4, high: 0.15 }, recipe: [{ input: 'labor', share: 0.5 }, { input: 'commercial_space', share: 0.3 }, { input: 'energy', share: 0.2 }], priceMultiplier: 1.1, wageMultiplier: 0.95, rentPerJob: 0.16, capexPerJob: 0.05, energyIntensity: 0.9 }),
});

export const SECTOR_IDS: readonly SectorId[] = Object.freeze(Object.keys(SECTORS) as SectorId[]);

/** 6R.3 firm accounts: credit, interest and the account names the economic ledger posts between. */
export const FIRM_ACCOUNT_RULES = Object.freeze({
  interestRatePerCycle: 0.02,
  /** Credit limit, in full-capacity payroll cycles of the firm. */
  creditLimitPayrollCycles: 6,
  /** Cash above this many payroll cycles repays debt. */
  cashBufferPayrollCycles: 1,
  productionCyclesPerLifecycle: 5,
});
export const LEDGER_ACCOUNTS = Object.freeze(['households', 'landlords', 'utilities', 'lenders', 'municipal', 'region'] as const);
export type LedgerAccount = (typeof LEDGER_ACCOUNTS)[number] | `firm:${string}`;

// ---- 6R.4 labor market: skills, occupations and commuting.
export type SkillTier = 'low' | 'mid' | 'high';
export const SKILL_TIERS: readonly SkillTier[] = Object.freeze(['low', 'mid', 'high']);
export type Occupation = 'sales_service' | 'production' | 'logistics' | 'professional' | 'care_education';
export const OCCUPATIONS: readonly Occupation[] = Object.freeze(['sales_service', 'production', 'logistics', 'professional', 'care_education']);
export const OCCUPATION_LABELS: Readonly<Record<Occupation, string>> = Object.freeze({ sales_service: 'Sales & service', production: 'Production', logistics: 'Logistics', professional: 'Professional', care_education: 'Care & education' });
export const SECTOR_OCCUPATION: Readonly<Record<SectorId, Occupation>> = Object.freeze({
  agriculture_extractive: 'production', food_processing: 'production', construction_materials: 'production', steel_metals: 'production', machinery: 'production', automotive: 'production',
  logistics_warehousing: 'logistics', wholesale: 'logistics', retail: 'sales_service', hospitality: 'sales_service', culture_entertainment: 'sales_service',
  finance: 'professional', professional_services: 'professional', software_technology: 'professional', healthcare: 'care_education', education: 'care_education',
});
export const LABOR_RULES = Object.freeze({
  /** Workers commute at most this many cells (Manhattan) from home to a job. */
  maxCommuteCells: 40,
  /** Household income band → the skill tier its workers supply. */
  skillByBand: Object.freeze({ lower: 'low', middle: 'mid', upper: 'high' } as const),
  /** Job tier → the worker tiers qualified for it: a worker may take a job at or below their skill, never above it. */
  substitution: Object.freeze({ low: ['low', 'mid', 'high'], mid: ['mid', 'high'], high: ['high'] }) as Readonly<Record<SkillTier, readonly SkillTier[]>>,
});

// ---- 6R.5 business dynamics: entrepreneurs, expansion and contraction.
export const BUSINESS_DYNAMICS = Object.freeze({
  /** Jobs added or shed in one lifecycle step. */
  capacityStep: 2,
  /** Job capacity stays within these multiples of the archetype's base capacity. */
  minCapacityScale: 0.5,
  maxCapacityScale: 2,
  /** Expansion is paid in cash: capexPerJob × this, per job added. */
  expansionCapexMultiple: 50,
  /** A firm expands only with this many payroll cycles of cash left after paying for it. */
  expansionCashBufferPayrollCycles: 2,
  /** A firm contracts when at least this share of its jobs stood vacant. */
  contractionVacancyShare: 0.5,
  /** Retail jobs a resident supports; drives the retail market gap. */
  retailJobsPerResident: 0.06,
  /** Industrial jobs per worker the export market absorbs. */
  industrialJobsPerWorker: 0.5,
  /** Weights of market gap and labor fit in an entrepreneur's opportunity score. */
  marketGapWeight: 0.5,
  laborFitWeight: 0.5,
});

// ---- 6R.6 supplier choice by delivered cost.
export const SUPPLIER_RULES = Object.freeze({
  /** Currency per unit per tick of congested route travel time. */
  transportPerUnitTick: ECONOMY_PRICES.logisticsPerTickUnit * 10,
  /** Unit penalty when a supplier's stock barely covers the order (inventory risk). */
  inventoryRiskPerUnit: 1.5,
  /** Spare stock, as a multiple of the order, above which a supplier carries no inventory risk. */
  comfortableStockMultiple: 2,
  /** Imports arrive at the regional price: the base price times this, plus gateway handling. */
  importPriceMultiplier: 1.15,
});

// ---- 7R Real Estate Capitalism 2.0: ownership, units and the property ledger.
export type OwnerKind = 'household' | 'landlord' | 'developer' | 'firm' | 'institutional' | 'government';
export const OWNER_KINDS: readonly OwnerKind[] = Object.freeze(['household', 'landlord', 'developer', 'firm', 'institutional', 'government']);
export type UnitState = 'owner_occupied' | 'rented' | 'listed_for_rent' | 'listed_for_sale' | 'vacant' | 'unavailable';
export const UNIT_STATES: readonly UnitState[] = Object.freeze(['owner_occupied', 'rented', 'listed_for_rent', 'listed_for_sale', 'vacant', 'unavailable']);
export type UnitType = 'compact' | 'standard' | 'family';
export type UnitQuality = 'basic' | 'standard' | 'premium';
export const REAL_ESTATE_RULES = Object.freeze({
  /** Residents per housing unit: a building's resident capacity becomes weighted units. */
  residentsPerUnit: 2.5,
  /** Unit type by building intensity: dense buildings hold smaller units. */
  unitTypeByIntensity: Object.freeze({ low: 'family', medium: 'standard', high: 'compact' } as const),
  /** Lifecycle condition below which units are basic, and at or above which they are premium. */
  basicConditionBelow: 40,
  premiumConditionFrom: 75,
  /** A landlord holding at least this many units is an institutional investor. */
  institutionalUnits: 40,
  /** Share of every sale price the buyer pays the municipality as transfer tax. */
  transferTaxRate: 0.01,
  /** Kernel cadence (ticks) of owner registration and ledger posting. */
  cadenceTicks: 50,
});
export const OWNER_KIND_LABELS: Readonly<Record<OwnerKind, string>> = Object.freeze({ household: 'Household', landlord: 'Landlord', developer: 'Developer', firm: 'Firm', institutional: 'Institutional investor', government: 'Government' });
export const UNIT_STATE_LABELS: Readonly<Record<UnitState, string>> = Object.freeze({ owner_occupied: 'owner-occupied', rented: 'rented', listed_for_rent: 'for rent', listed_for_sale: 'for sale', vacant: 'vacant', unavailable: 'unavailable' });

// ---- 7R.3 rental market and 7R.4 for-sale market.
export const PROPERTY_MARKET_RULES = Object.freeze({
  /** Rental vacancy a landlord tolerates before cutting, and below which it raises, the posted rent. */
  rentalVacancyCeiling: 0.08,
  rentalVacancyFloor: 0.03,
  /** Largest repricing step per market cycle. */
  maxRepricingStep: 0.03,
  /** Raise applied in a tight rental market. */
  tightMarketRaise: 0.02,
  /** Posted rents and asking prices stay within these multiples of the appraisal. */
  minPremium: 0.6,
  maxPremium: 1.8,
  /** A buyer's offer falls short of the asking price by this much per unit of listed-for-sale share. */
  offerDiscountPerListedShare: 0.25,
  /** A seller accepts no less than this share of the asking price. */
  sellerReservationShare: 0.9,
  /** Listed-for-sale share above which sellers cut, and with none listed raise, the asking premium. */
  saleListingCeiling: 0.1,
  salePremiumStep: 0.01,
  /** Recent sales kept for comparables; at least this many make the index fully transaction-based. */
  comparablesKept: 48,
  comparablesForFullWeight: 8,
  /** Bounds of the transaction-based home price index. */
  minPriceIndex: 0.6,
  maxPriceIndex: 1.6,
});

/**
 * 7R.5 mortgage underwriting. One market cycle (50 ticks) is one month of debt service.
 * Income, savings and target loan-to-value are per household of each income band.
 */
export const MORTGAGE_RULES = Object.freeze({
  termMonths: 360,
  /** Housing payment (debt service plus tax, insurance and maintenance) may not exceed this share of income. */
  maxDebtToIncome: 0.36,
  /** Loan-to-value each band seeks, and the cap no loan exceeds. */
  targetLoanToValue: Object.freeze({ lower: 0.965, middle: 0.9, upper: 0.8 }),
  maxLoanToValue: 0.965,
  /** Down-payment savings, in months of income. */
  savingsMonths: Object.freeze({ lower: 4, middle: 10, upper: 30 }),
  /** Spread over the market rate, plus a premium above the high loan-to-value threshold. */
  baseSpread: 0.005,
  highLoanToValue: 0.8,
  highLoanToValueSpread: 0.0075,
  /** Annual owner carrying costs as shares of the home price; together the V7 1.5% carrying rate. */
  propertyTaxRate: 0.0075,
  insuranceRate: 0.0035,
  maintenanceRate: 0.004,
});

/** 7R.7 lenders that underwrite construction loans, cheapest first when several accept. */
export type LenderProfile = Readonly<{ id: string; label: string; maxLoanToCost: number; minDebtServiceCoverage: number; spread: number; maxExposure: number }>;
/** 7R.7 contractors that supply construction crews. */
export type ContractorProfile = Readonly<{ id: string; label: string; crews: number; markup: number }>;

/**
 * 7R.6/7R.7 development finance. A crew builds this much hard cost at once; city-wide crew
 * use above the boom threshold escalates labor and material costs and stretches schedules.
 */
export const DEVELOPMENT_FINANCE_RULES = Object.freeze({
  lenders: Object.freeze([
    Object.freeze({ id: 'lender:community_bank', label: 'Community bank', maxLoanToCost: 0.65, minDebtServiceCoverage: 1.3, spread: 0.03, maxExposure: 1_500_000 }),
    Object.freeze({ id: 'lender:regional_bank', label: 'Regional bank', maxLoanToCost: 0.75, minDebtServiceCoverage: 1.25, spread: 0.022, maxExposure: 4_000_000 }),
    Object.freeze({ id: 'lender:pension_fund', label: 'Pension fund', maxLoanToCost: 0.75, minDebtServiceCoverage: 1.2, spread: 0.018, maxExposure: 8_000_000 }),
  ] as readonly LenderProfile[]),
  contractors: Object.freeze([
    Object.freeze({ id: 'contractor:corner_builders', label: 'Corner builders', crews: 4, markup: 0.08 }),
    Object.freeze({ id: 'contractor:metro_construction', label: 'Metro construction', crews: 6, markup: 0.06 }),
    Object.freeze({ id: 'contractor:heavy_works', label: 'Heavy works', crews: 8, markup: 0.07 }),
  ] as readonly ContractorProfile[]),
  crewValue: 100_000,
  ticksPerYear: 250,
  amortizationYears: 25,
  permitFeeRate: 0.015,
  /** Construction loans are drawn over the build; on average half is outstanding. */
  averageDrawShare: 0.5,
  boomThreshold: 0.6,
  maxEscalation: 0.3,
  /** Share of the base schedule added at full crew use. */
  maxDelayShare: 0.5,
  leaseUpTicks: 100,
});

/** 7R.8 planning stages a development passes before financing closes and construction starts. */
export type PlanningStage = 'concept' | 'zoning' | 'variance' | 'planning-review' | 'permit' | 'financing';
export const PLANNING_STAGES: readonly PlanningStage[] = Object.freeze(['concept', 'zoning', 'variance', 'planning-review', 'permit', 'financing']);
export const PLANNING_STAGE_LABELS: Readonly<Record<PlanningStage, string>> = Object.freeze({
  concept: 'Concept',
  zoning: 'Zoning check',
  variance: 'Variance hearing',
  'planning-review': 'Planning review',
  permit: 'Permit',
  financing: 'Awaiting financing',
});

/**
 * 7R.8 planning durations, in ticks. A building above its zone's by-right intensity needs a
 * variance hearing instead of a zoning check; the residential density bonus makes high-intensity
 * housing by-right. Low-intensity by-right buildings get administrative approval and skip planning
 * review. The permitting reduction policy shortens review and permit. A permit lapses if financing
 * does not close within its validity.
 */
export const PLANNING_RULES = Object.freeze({
  conceptTicks: 5,
  zoningTicks: 10,
  varianceTicks: 60,
  reviewTicks: 30,
  permitTicks: 10,
  permitValidTicks: 500,
  byRightIntensity: Object.freeze({ residential: 'medium', commercial: 'medium', industrial: 'high' } as const),
});

/**
 * 7R.9 redevelopment safeguards at the unit level, on top of the V7 resident-level checks.
 * Displaced renters receive months of posted rent as relocation assistance; owner-occupants are
 * bought out above the asking price and their mortgages are paid off. Recent cases are kept for
 * the housing panel.
 */
export const REDEVELOPMENT_RULES = Object.freeze({
  /** Open homes elsewhere must cover displaced households by at least this multiple. */
  relocationCoverage: 1,
  assistanceMonths: 3,
  buyoutPremium: 0.1,
  casesKept: 24,
});

/** 8.1 household types, from a young single to a senior couple. */
export const HOUSEHOLD_TYPES = Object.freeze(['young_single', 'single', 'couple', 'family', 'single_parent', 'senior_single', 'senior_couple'] as const);
export type HouseholdType = (typeof HOUSEHOLD_TYPES)[number];
/** 8.1 age groups: children (0-17), youth (18-24), adults (25-64) and seniors (65+). */
export const AGE_GROUPS = Object.freeze(['child', 'youth', 'adult', 'senior'] as const);
export type AgeGroup = (typeof AGE_GROUPS)[number];
export const EDUCATION_LEVELS = Object.freeze(['basic', 'secondary', 'tertiary'] as const);
export type EducationLevel = (typeof EDUCATION_LEVELS)[number];
type ByBand<T> = Readonly<Record<'lower' | 'middle' | 'upper', T>>;

/**
 * 8.1 households and people. Each household type has a fixed membership by age group; each
 * income band has its own mix of household types and adult education. Household finances
 * settle every 50 ticks as one month.
 */
export const HOUSEHOLD_RULES = Object.freeze({
  cadenceTicks: 50,
  members: Object.freeze({
    young_single: Object.freeze({ child: 0, youth: 1, adult: 0, senior: 0 }),
    single: Object.freeze({ child: 0, youth: 0, adult: 1, senior: 0 }),
    couple: Object.freeze({ child: 0, youth: 0, adult: 2, senior: 0 }),
    family: Object.freeze({ child: 2, youth: 0, adult: 2, senior: 0 }),
    single_parent: Object.freeze({ child: 1.5, youth: 0, adult: 1, senior: 0 }),
    senior_single: Object.freeze({ child: 0, youth: 0, adult: 0, senior: 1 }),
    senior_couple: Object.freeze({ child: 0, youth: 0, adult: 0, senior: 2 }),
  }) as Readonly<Record<HouseholdType, Readonly<Record<AgeGroup, number>>>>,
  /** Share of households of each type, by income band. */
  typeMix: Object.freeze({
    lower: Object.freeze({ young_single: 0.14, single: 0.18, couple: 0.1, family: 0.18, single_parent: 0.16, senior_single: 0.14, senior_couple: 0.1 }),
    middle: Object.freeze({ young_single: 0.1, single: 0.16, couple: 0.18, family: 0.28, single_parent: 0.08, senior_single: 0.08, senior_couple: 0.12 }),
    upper: Object.freeze({ young_single: 0.06, single: 0.14, couple: 0.22, family: 0.32, single_parent: 0.04, senior_single: 0.08, senior_couple: 0.14 }),
  }) as ByBand<Readonly<Record<HouseholdType, number>>>,
  /** Highest education of youth, adults and seniors, by income band. */
  education: Object.freeze({
    lower: Object.freeze({ basic: 0.5, secondary: 0.4, tertiary: 0.1 }),
    middle: Object.freeze({ basic: 0.2, secondary: 0.5, tertiary: 0.3 }),
    upper: Object.freeze({ basic: 0.05, secondary: 0.35, tertiary: 0.6 }),
  }) as ByBand<Readonly<Record<EducationLevel, number>>>,
  /** Share of youth still in education rather than the labor force. */
  youthStudentShare: 0.35,
  /** Share of income spent on everything but housing. */
  livingCostShare: Object.freeze({ lower: 0.55, middle: 0.5, upper: 0.4 }) as ByBand<number>,
  /** Working households earn this share of their band's income with nobody employed, rising to all of it at full employment. */
  unemployedIncomeShare: 0.35,
  /** Senior households live on this share of their band's income. */
  pensionShare: 0.6,
  /** Most cars a household keeps, before income-band car ownership. */
  maxVehiclesPerHousehold: 2,
});

/**
 * 8.2 life cycle, as yearly rates applied each 50-tick month. Coming of age, retirement and
 * grown children leaving home move people between household types without changing how many
 * there are; births and senior deaths change the city's population.
 */
export const LIFE_CYCLE_RULES = Object.freeze({
  cadenceTicks: 50,
  monthsPerYear: 12,
  /** Young singles who turn 25 each year. */
  comingOfAge: 1 / 7,
  /** Working-age singles and couples who reach 65 each year. */
  retirement: 1 / 40,
  /** Families and single parents whose children leave home each year. */
  childrenLeaveHome: 1 / 18,
  /** Couples who have children each year; each family has two. */
  coupleBirths: 0.08,
  /** Singles who have children each year, becoming single parents. */
  singleBirths: 0.015,
  /** Seniors who die each year. */
  seniorDeaths: 0.04,
  /** Years youth spend in further education before graduating. */
  studyYears: 4,
  /** Share of the band's starting savings that a child leaving home takes. */
  leavingHomeSavingsShare: 0.25,
});

/**
 * Personhood P1 derived read model tuning (spec 2026-12-15-personhood-design §5.4):
 * stateless per-person hash draws (never a sequential stream, so lazy per-building
 * materialisation agrees with citywide) and generated-on-read display names. The name
 * pools are the PR #72 starter lists (origin/feature/phase-3r-personhood-core,
 * PersonBootstrapSystem) — salvaged as pools only, never stored per person.
 */
export const PERSONHOOD_RULES = Object.freeze({
  ticksPerYear: LIFE_CYCLE_RULES.cadenceTicks * LIFE_CYCLE_RULES.monthsPerYear,
  seniorAgeCapYears: 94,
  hashSalt: Object.freeze({ birth: 0x50e250e2, sex: 0x9e3779b9, name: 0x85ebca6b, education: 0xc2b2ae35, status: 0x27d4eb2f }),
  namePools: Object.freeze({
    first: Object.freeze(['Ana', 'Mateo', 'Sofia', 'Daniel', 'Lucia', 'Tomas', 'Elena', 'Marco', 'Isabel', 'Rafael', 'Camila', 'Luis', 'Maya', 'Noah', 'Aisha', 'David']),
    last: Object.freeze(['Torres', 'Rivera', 'Chen', 'Patel', 'Johnson', 'Garcia', 'Kim', 'Nguyen', 'Martinez', 'Williams', 'Lopez', 'Singh', 'Brown', 'Hernandez', 'Wilson', 'Santos']),
  }),
});

/**
 * Phase 8 travel demand: how household composition shapes trips, car access and
 * reduced mobility. This is a pure derivation over the household registry — no
 * new persisted state, no save version change — plus the legacy band averages
 * it must reproduce exactly at the legacy type mix (`HOUSEHOLD_RULES.typeMix`
 * per band, people-weighted by `residentShares` in PopulationSystem.ts).
 *
 * Scoping decisions for this first slice:
 * - CHANGES: per-home commute/shopping trip weights (workers commute, seniors
 *   do not; families and single parents generate escort and school-run trips),
 *   car availability by household type within each income band, and the
 *   reduced-mobility share by age composition. The live core caches the
 *   derivation and the frozen V7 oracle keeps the aggregate model untouched.
 * - STAYS: trip purposes are still commute/shopping — children's school trips
 *   and the escort trips they require ride the shopping purpose until
 *   education buildings can be trip destinations in a later slice. Shopping
 *   demand is unnormalized (its legacy pool was a flat 25% of population), so
 *   a family-heavy city genuinely generates more shopping trips; commute
 *   demand stays normalized to the employed pool the labor market already
 *   counted, and demographics only distribute those trips among homes.
 *   `peopleSummary().vehicles` keeps the band-average formula this slice.
 *   Housing, labor and service demand are untouched, still to come.
 * - Rates are per-mille integers (1000 = one trip per person per generation);
 *   multipliers derived from them are quantised to 1e-4, like the income mix.
 */
export const TRAVEL_DEMAND_RULES = Object.freeze({
  /** Pre-Phase-8 band car ownership (was TRAVELER_RULES.carOwnership in the live core). */
  legacyCarOwnershipByBand: Object.freeze({ lower: 0.55, middle: 0.85, upper: 0.95 }) as ByBand<number>,
  /** Pre-Phase-8 money weights in ticks per currency (was TRAVELER_RULES.moneyWeightTicksPerCurrency). */
  legacyMoneyWeightTicksPerCurrencyByBand: Object.freeze({ lower: 8, middle: 4, upper: 2 }) as ByBand<number>,
  /** Pre-Phase-8 reduced-mobility share of travelers (was TRAVELER_RULES.reducedMobilityShare). */
  legacyReducedMobilityShare: 0.06,
  /**
   * Commute trips per mille people per generation, by household type: workers
   * (adults plus non-student youth) per person, so seniors are zero. A test
   * pins this table to the membership arithmetic in HOUSEHOLD_RULES.
   */
  commuteTripsPerMilleByType: Object.freeze({
    young_single: 650, single: 1000, couple: 1000, family: 500, single_parent: 400, senior_single: 0, senior_couple: 0,
  }) as Readonly<Record<HouseholdType, number>>,
  /**
   * Shopping trips per mille people per generation, by household type. The
   * legacy flat rate was 250 (the 25%-of-population shopper pool); families
   * and single parents sit above it for escort and school-run trips, seniors
   * below it. Calibrated per band in TripGenerationSystem so the legacy mix
   * reproduces the flat rate exactly.
   */
  shoppingTripsPerMilleByType: Object.freeze({
    young_single: 250, single: 300, couple: 300, family: 450, single_parent: 650, senior_single: 200, senior_couple: 220,
  }) as Readonly<Record<HouseholdType, number>>,
  /**
   * Relative likelihood of NOT having a car, by household type (1000 = the
   * band average over non-reduced travelers). Applied to the band's
   * non-ownership share so no band/type ever exceeds full ownership.
   */
  carNonOwnershipFactorPerMilleByType: Object.freeze({
    young_single: 1300, single: 1100, couple: 850, family: 750, single_parent: 1050, senior_single: 2200, senior_couple: 1800,
  }) as Readonly<Record<HouseholdType, number>>,
  /** Reduced-mobility travelers per mille people of each age group, before band calibration. */
  reducedMobilityPerMilleByAgeGroup: Object.freeze({ child: 20, youth: 20, adult: 40, senior: 300 }) as Readonly<Record<AgeGroup, number>>,
});
