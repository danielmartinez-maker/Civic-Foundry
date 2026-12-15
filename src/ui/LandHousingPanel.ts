import { OWNER_KINDS, OWNER_KIND_LABELS, PLANNING_STAGES, PLANNING_STAGE_LABELS, type PlanningStage, UNIT_STATES, UNIT_STATE_LABELS, type OwnerKind, type UnitState } from '../data/economy.ts';
import type { BuildingUnits } from '../simulation/development/PropertyMarketSystem.ts';
import { HOUSEHOLD_TYPE_LABELS, type LifeCycleTotals, type PeopleSummary } from '../simulation/population/PopulationSystem.ts';
import type { LandHousingMarketSnapshot } from '../simulation/development/LandHousingMarketSystem.ts';
import type { HousingChoiceSnapshot } from '../simulation/housing/HousingChoiceSystem.ts';
import type { HousingTenureSnapshot } from '../simulation/housing/HousingTenureSystem.ts';
import type { HousingRelocationSnapshot } from '../simulation/housing/HousingRelocationSystem.ts';
import { housingAffordabilityScore } from '../simulation/housing/HousingEconomics.ts';
import type { RedevelopmentPressureSnapshot } from '../simulation/development/RedevelopmentPressureSystem.ts';
import type { RedevelopmentExecutionSnapshot, RedevelopmentExecutionDecisionReason } from '../simulation/development/RedevelopmentExecutionSystem.ts';

const pct = (value: number): string => `${Math.round(Math.max(0, Math.min(1, value)) * 100)}%`;
const index = (value: number): string => Number.isFinite(value) ? value.toFixed(2) : '0.00';
const number = (value: number): string => Number.isFinite(value) ? value.toFixed(value >= 100 ? 0 : 1) : '0';
const money = (value: number): string => `$${Math.round(Number.isFinite(value) ? value : 0).toLocaleString()}`;
const titleCase = (value: string): string => value.split('-').map((part) => part.length > 0 ? part[0]!.toUpperCase() + part.slice(1) : part).join(' ');
const average = (values: readonly number[]): number => values.length > 0 ? values.reduce((sum, value) => sum + value, 0) / values.length : 0;

/** 7R: the city's housing units, owners and property transfers. */
export type RealEstateView = Readonly<{ units: readonly BuildingUnits[]; owners: Readonly<Record<OwnerKind, number>>; transfers: number; transferVolume: number; transferTaxes: number; markets?: PropertyMarketsView; mortgages?: MortgagesView; development?: DevelopmentFinanceView; planning?: PlanningView; redevelopment?: RedevelopmentView }>;

/** 7R.9: redevelopment safeguards and what displaced households were paid. */
export type RedevelopmentView = Readonly<{ approved: number; blocked: Readonly<Record<'relocation-capacity' | 'lower-income-protection' | 'net-loss-of-homes', number>>; displacedRenters: number; displacedOwners: number; assistancePaid: number; buyoutsPaid: number }>;

/** 7R.8: applications moving through the planning stages. */
export type PlanningView = Readonly<{ applications: number; byStage: Readonly<Record<PlanningStage, number>>; variances: number; expired: number; started: number; financingFailed: number }>;

/** 7R.6/7R.7: the development pipeline, its lenders and contractors. */
export type DevelopmentFinanceView = Readonly<{ activeProjects: number; constructionLoans: number; crewsInUse: number; crewCapacity: number; escalation: number; completed: number; cancelled: number; deferredForContractors: number; refusedFinancing: number; refusedEquity: number }>;

/** 7R.5: the household mortgage book. */
export type MortgagesView = Readonly<{ activeLoans: number; outstanding: number; averageRate: number; originated: number; cashPurchases: number; rejectedApplications: Readonly<Record<'lower' | 'middle' | 'upper', number>> }>;

/** 7R.3/7R.4: the rental and for-sale markets. */
export type PropertyMarketsView = Readonly<{ priceIndex: number; averageRentPremium: number; comparables: number; leasesSigned: number; homesSold: number; rentCollected: number; saleVolume: number }>;

export class LandHousingPanel {
  render(
    market: LandHousingMarketSnapshot,
    housing: HousingChoiceSnapshot,
    tenure: HousingTenureSnapshot,
    relocation: HousingRelocationSnapshot,
    pressure: RedevelopmentPressureSnapshot,
    execution: RedevelopmentExecutionSnapshot,
    realEstate?: RealEstateView,
    people?: PeopleSummary & { lifeCycle?: LifeCycleTotals },
  ): string {
    const rows: [string, string][] = [];
    if (people) {
      const decimal = (value: number): string => value.toFixed(1);
      const share = (value: number): string => `${Math.round(people.people > 0 ? (value / people.people) * 100 : 0)}%`;
      const leading = (Object.entries(people.byType) as [keyof typeof HOUSEHOLD_TYPE_LABELS, number][])
        .filter(([, count]) => count > 0)
        .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
        .slice(0, 3)
        .map(([type, count]) => `${decimal(count)} ${HOUSEHOLD_TYPE_LABELS[type]}`)
        .join(' · ');
      const grownUps = people.byEducation.basic + people.byEducation.secondary + people.byEducation.tertiary;
      rows.push(
        ['Households', `${decimal(people.households)} households · ${people.averageHouseholdSize.toFixed(2)} people each${leading ? ` · ${leading}` : ''}`],
        ['People by age', `${decimal(people.byAge.child)} children · ${decimal(people.byAge.youth)} youth · ${decimal(people.byAge.adult)} adults · ${decimal(people.byAge.senior)} seniors`],
        ['What people do', `${share(people.byStatus.employed)} working · ${share(people.byStatus.unemployed)} looking for work · ${share(people.byStatus.student)} in school · ${share(people.byStatus.retired)} retired`],
        ['Education', `${Math.round(grownUps > 0 ? (people.byEducation.tertiary / grownUps) * 100 : 0)}% degree · ${Math.round(grownUps > 0 ? (people.byEducation.secondary / grownUps) * 100 : 0)}% secondary · ${Math.round(grownUps > 0 ? (people.byEducation.basic / grownUps) * 100 : 0)}% basic`],
        ...(people.lifeCycle
          ? [['Life events', `${Math.round(people.lifeCycle.births)} born · ${Math.round(people.lifeCycle.deaths)} died · ${decimal(people.lifeCycle.graduations)} graduated · ${decimal(people.lifeCycle.retirements)} retired · ${decimal(people.lifeCycle.leftHome)} left home`] as [string, string]]
          : []),
        ['Household money', `${money(people.averageSavings)} average savings · ${decimal(people.householdsInDebt)} households in debt owing ${money(people.totalDebt)} · ${decimal(people.vehicles)} cars`],
      );
    }
    for (const zone of ['residential', 'commercial', 'industrial'] as const) {
      const item = market.zones[zone];
      rows.push([
        `${zone[0]!.toUpperCase()}${zone.slice(1)} market`,
        `Pressure ${index(item.marketPressure)} · Rent index ${index(item.rentIndex)} · Vacancy ${pct(item.vacancyRate)} · Land value ${index(item.landValueIndex)}`,
      ]);
    }

    rows.push(
      ['Physical capacity', number(housing.physicalCapacity)],
      ['Effective affordable capacity', number(housing.effectiveAffordableCapacity)],
      ['Housed / population', `${number(housing.housedResidents)} / ${number(housing.population)}`],
      ['Unplaced residents', number(housing.unplacedResidents)],
      ['Affordability', pct(housing.affordabilityIndex)],
      ['Cost burden', `${pct(housing.costBurdenShare)} · ${number(housing.costBurdenedResidents)} residents`],
    );

    for (const band of ['lower', 'middle', 'upper'] as const) {
      const item = housing.byBand[band];
      const relocationBand = relocation.byBand[band];
      rows.push([
        `${band[0]!.toUpperCase()}${band.slice(1)} income`,
        `${number(item.assignedResidents)}/${number(item.targetResidents)} housed · ${number(item.unplacedResidents)} unplaced · ${pct(item.averageRentBurden)} average rent burden · ${number(relocationBand.renterResidents)} renter / ${number(relocationBand.ownerResidents)} owner`,
      ]);
    }

    const tenureBuildings = Object.values(tenure.byBuilding);
    const lowerIncomeAffordableSlack = tenure.options.reduce((sum, option) => {
      if (housingAffordabilityScore(option.monthlyCost, 'lower') <= 0) return sum;
      const building = relocation.byBuilding[option.buildingId];
      const assigned = option.tenure === 'renter' ? (building?.renterResidents ?? 0) : (building?.ownerResidents ?? 0);
      return sum + Math.max(0, option.capacity - assigned);
    }, 0);

    rows.push(
      ['Renter share', `${pct(relocation.renterShare)} · ${number(relocation.renterResidents)} residents`],
      ['Owner share', `${pct(relocation.ownerShare)} · ${number(relocation.ownerResidents)} residents`],
      ['Rental vacancy', pct(relocation.rentalVacancyRate)],
      ['Ownership vacancy', pct(relocation.ownershipVacancyRate)],
      ['Average asking rent', money(average(tenureBuildings.map((item) => item.askingRent)))],
      ['Average owner cost', money(average(tenureBuildings.map((item) => item.monthlyOwnerCost)))],
      ['Financing rate', pct(tenure.marketInterestRate)],
      ['Moved this cycle', number(relocation.movedResidentsThisCycle)],
      ['Displaced this cycle', number(relocation.displacedResidentsThisCycle)],
      ['Rehoused displaced', number(relocation.rehousedDisplacedResidentsThisCycle)],
      ['Failed searches', number(relocation.failedSearchResidentsThisCycle)],
      ['Lower-income affordable slack', number(lowerIncomeAffordableSlack)],
    );

    const reasonCounts = new Map<RedevelopmentExecutionDecisionReason, number>();
    for (const decision of execution.decisions) {
      reasonCounts.set(decision.reason, (reasonCounts.get(decision.reason) ?? 0) + 1);
    }
    const admitted = reasonCounts.get('admitted') ?? 0;
    const blockerSummary = [...reasonCounts.entries()]
      .filter(([reason]) => reason !== 'admitted')
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([reason, count]) => `${titleCase(reason)} ${count}`)
      .join(' · ');

    rows.push(
      ['High-pressure parcels', `${pressure.highPressureCount} · average pressure ${index(pressure.averagePressure)}`],
      ['Redevelopment ready', `${admitted}`],
      ['Redevelopment blockers', blockerSummary || 'None'],
    );

    if (realEstate) {
      const totals = Object.fromEntries(UNIT_STATES.map((state) => [state, 0])) as Record<UnitState, number>;
      let units = 0;
      for (const stock of realEstate.units) {
        units += stock.units;
        for (const state of UNIT_STATES) totals[state] += stock.states[state];
      }
      rows.push(['Housing units', `${units} units · ${UNIT_STATES.filter((state) => totals[state] > 0).map((state) => `${totals[state]} ${UNIT_STATE_LABELS[state]}`).join(' · ') || 'none built'}`]);
      rows.push(['Property owners', OWNER_KINDS.filter((kind) => realEstate.owners[kind] > 0).map((kind) => `${realEstate.owners[kind]} ${OWNER_KIND_LABELS[kind].toLowerCase()}`).join(' · ') || 'None registered']);
      const markets = realEstate.markets;
      if (markets) {
        rows.push(['Rental market', `${markets.leasesSigned} leases signed · rents at ${Math.round(markets.averageRentPremium * 100)}% of appraisal · ${money(markets.rentCollected)} collected`]);
        rows.push(['Home sales', `${markets.homesSold} sold · ${money(markets.saleVolume)} volume · price index ${markets.priceIndex.toFixed(2)} from ${markets.comparables} comparables`]);
      }
      const mortgages = realEstate.mortgages;
      if (mortgages) {
        const rejected = mortgages.rejectedApplications;
        const turnedDown = (['lower', 'middle', 'upper'] as const).filter((band) => rejected[band] > 0).map((band) => `${rejected[band]} ${band}-income`).join(' · ');
        rows.push(['Mortgages', `${mortgages.activeLoans} active · ${money(mortgages.outstanding)} owed · ${(mortgages.averageRate * 100).toFixed(2)}% average rate · ${mortgages.cashPurchases} cash buys`]);
        rows.push(['Loans turned down', turnedDown || 'None']);
      }
      const planning = realEstate.planning;
      if (planning) {
        const stages = PLANNING_STAGES.filter((stage) => planning.byStage[stage] > 0).map((stage) => `${planning.byStage[stage]} ${PLANNING_STAGE_LABELS[stage].toLowerCase()}`).join(' · ');
        rows.push(['Planning applications', `${planning.applications} open${stages ? ` · ${stages}` : ''}`]);
        rows.push(['Permits', `${planning.started} built · ${planning.variances} variances · ${planning.financingFailed} financing failures · ${planning.expired} lapsed`]);
      }
      const redevelopment = realEstate.redevelopment;
      if (redevelopment) {
        const blocked = redevelopment.blocked;
        rows.push(['Redevelopment safeguards', `${redevelopment.approved} allowed · ${blocked['relocation-capacity']} no room to relocate · ${blocked['lower-income-protection']} too few affordable rentals · ${blocked['net-loss-of-homes']} fewer homes`]);
        rows.push(['Displacement', `${redevelopment.displacedRenters} renters · ${redevelopment.displacedOwners} owners · ${money(redevelopment.assistancePaid)} relocation aid · ${money(redevelopment.buyoutsPaid)} buyouts`]);
      }
      const development = realEstate.development;
      if (development) {
        rows.push(['Development pipeline', `${development.activeProjects} projects · ${money(development.constructionLoans)} construction loans · ${development.crewsInUse}/${development.crewCapacity} crews${development.escalation > 0 ? ` · costs +${Math.round(development.escalation * 100)}%` : ''}`]);
        rows.push(['Projects stopped', `${development.deferredForContractors} waiting for contractors · ${development.refusedFinancing} refused by lenders · ${development.refusedEquity} short of equity · ${development.completed} completed`]);
      }
      rows.push(['Property transfers', `${realEstate.transfers} · ${money(realEstate.transferVolume)} traded · ${money(realEstate.transferTaxes)} transfer tax`]);
    }

    return `<div class="economy-grid">${rows.map(([label, value]) => `<div class="economy-row"><span>${label}</span><strong>${value}</strong></div>`).join('')}</div>`;
  }
}
