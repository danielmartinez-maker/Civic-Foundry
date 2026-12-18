import type { EconomyDomainSnapshot, FirmAccountsSystem } from '../simulation/economy/EconomyScheduler.ts';
import type { SkilledLaborSnapshot, UnemploymentDurationSnapshot } from '../simulation/economy/LaborMarketSystem.ts';
import { ARCHETYPES, OCCUPATIONS, OCCUPATION_LABELS } from '../data/economy.ts';
import type { Firm } from '../simulation/economy/FirmSystem.ts';

const pct=(value:number)=>`${Math.round(Math.max(0,Math.min(1,value))*100)}%`;
const number=(value:number)=>Number.isFinite(value)?value.toFixed(value>=100?0:1):'0';

export class EconomyPanel {
  /** 6R: sector table and economic ledger, when the live core keeps firm accounts. */
  render(snapshot:EconomyDomainSnapshot,accounts?:Pick<FirmAccountsSystem,'sectorSummary'|'ledger'>,labor?:SkilledLaborSnapshot|null,firms?:readonly Firm[],duration?:UnemploymentDurationSnapshot):string{
    const rows:[string,string][]=[
      ['Active firms',`${snapshot.activeFirms} · ${snapshot.distressedFirms} distressed · ${snapshot.formingFirms} forming`],
      ['Employment',`${snapshot.employment.employed}/${snapshot.employment.totalJobs} jobs · ${pct(snapshot.employment.unemploymentRate)} unemployment`],
      ['Industrial output',number(snapshot.industrialOutput)],['Wholesale throughput',number(snapshot.wholesaleThroughput)],['Retail sales',`$${number(snapshot.retailSales)}`],
      ['Input shortage',pct(snapshot.shortageRate)],['Freight in transit',number(snapshot.freightVolumeInTransit)],['Freight delay',`${number(snapshot.averageFreightDelay)} ticks`],['Logistics cost',number(snapshot.averageLogisticsCost)],
      ['Queued orders',`${snapshot.queuedOrders} · ${number(snapshot.queueDelay)} ticks`],['Imports',`${number(snapshot.cumulativeImports)} · $${number(snapshot.cumulativeImportValue)}`],['Exports',`${number(snapshot.cumulativeExports)} · $${number(snapshot.cumulativeExportValue)}`],
      ['Firm health',pct(snapshot.aggregateFirmHealth)],['Formation / closure',`${snapshot.businessFormations} / ${snapshot.businessClosures}`],
    ];
    const spoilage = snapshot.projectedStockSpoilage;
    if (spoilage) {
      const quantity = spoilage.units > 0 && spoilage.units < 0.01
        ? "less than 0.01 units"
        : `${spoilage.units.toFixed(2)} units`;
      rows.push([
        "Projected stock spoilage",
        `${quantity} if stock is unchanged · every ${spoilage.intervalTicks} ticks`,
      ]);
    }
    const turnover = snapshot.businessTurnover;
    if (turnover) {
      rows.push([
        "Business entry holds",
        turnover.nextApplicationTick === null
          ? "None"
          : `${turnover.heldPremises} vacant firm slots · earliest new application at tick ${turnover.nextApplicationTick}`,
      ]);
      if (turnover.latestEconomicExit) {
        const { reason, tick } = turnover.latestEconomicExit;
        rows.push([
          "Latest economic closure",
          `${reason === "insolvent" ? "Credit limit exceeded" : "Sustained losses"} · tick ${tick}`,
        ]);
      }
    }
    if(accounts){
      const ledger=accounts.ledger();
      for(const sector of accounts.sectorSummary())rows.push([sector.label,`${sector.firms} firm${sector.firms===1?'':'s'} · $${number(sector.cash)} cash · $${number(sector.debt)} debt · $${number(sector.lastProfit)} last cycle`]);
      rows.push(['Payroll paid',`$${number(ledger.flows.payroll)}`],['Business taxes',`$${number(ledger.flows.taxes)}`],['Firm debt',`$${number(ledger.firmDebt)} · $${number(ledger.writtenOff)} written off`],['Insolvencies',String(ledger.insolvencies)]);
    }
    if(duration){
      if(duration.lastTick===null) rows.push(['Estimated unemployment duration','Awaiting first labor settlement']);
      else {
        const bands=[0,0,0,0];
        for(const [age,count] of duration.cohorts) bands[age<200?0:age<600?1:age<1200?2:3]!+=count;
        rows.push(['Estimated unemployment duration',`${bands[0]} under 200 ticks · ${bands[1]} at 200–599 · ${bands[2]} at 600–1,199 · ${bands[3]} at 1,200+ (settlement tick ${duration.lastTick}; aggregate counts, not individual spells)`]);
      }
    }
    if(labor){
      const skill=(tier:'low'|'mid'|'high')=>`${labor.filled[tier]}/${labor.jobs[tier]} jobs · ${labor.employed[tier]} of ${labor.supply[tier]} workers`;
      rows.push(['Low-skill labor',skill('low')],['Mid-skill labor',skill('mid')],['High-skill labor',skill('high')]);
      rows.push(['Skill shortages',`${labor.skillShortageVacancies.low} / ${labor.skillShortageVacancies.mid} / ${labor.skillShortageVacancies.high} open jobs · ${labor.overqualified} overqualified`],['Out of commuting range',`${labor.outOfReachVacancies} open jobs · ${number(labor.averageCommuteCells)}-cell average commute`]);
      for(const occupation of OCCUPATIONS)if(labor.byOccupation[occupation]>0)rows.push([OCCUPATION_LABELS[occupation],`${labor.byOccupation[occupation]} employed`]);
    }
    if(firms){
      const active=firms.filter(firm=>firm.status==='operating'||firm.status==='distressed');
      const base=active.reduce((sum,firm)=>sum+ARCHETYPES[firm.archetype].jobCapacity,0);
      const capacity=active.reduce((sum,firm)=>sum+firm.jobCapacity,0);
      rows.push(['Job capacity',`${capacity} jobs · ${active.filter(firm=>firm.jobCapacity>ARCHETYPES[firm.archetype].jobCapacity).length} expanded · ${active.filter(firm=>firm.jobCapacity<ARCHETYPES[firm.archetype].jobCapacity).length} contracted · base ${base}`]);
    }
    return `<div class="economy-grid">${rows.map(([label,value])=>`<div class="economy-row"><span>${label}</span><strong>${value}</strong></div>`).join('')}</div>`;
  }
}
