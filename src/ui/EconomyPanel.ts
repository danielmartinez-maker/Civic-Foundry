import type { EconomyDomainSnapshot, FirmAccountsSystem } from '../simulation/economy/EconomyScheduler.ts';

const pct=(value:number)=>`${Math.round(Math.max(0,Math.min(1,value))*100)}%`;
const number=(value:number)=>Number.isFinite(value)?value.toFixed(value>=100?0:1):'0';

export class EconomyPanel {
  /** 6R: sector table and economic ledger, when the live core keeps firm accounts. */
  render(snapshot:EconomyDomainSnapshot,accounts?:Pick<FirmAccountsSystem,'sectorSummary'|'ledger'>):string{
    const rows:[string,string][]=[
      ['Active firms',`${snapshot.activeFirms} · ${snapshot.distressedFirms} distressed · ${snapshot.formingFirms} forming`],
      ['Employment',`${snapshot.employment.employed}/${snapshot.employment.totalJobs} jobs · ${pct(snapshot.employment.unemploymentRate)} unemployment`],
      ['Industrial output',number(snapshot.industrialOutput)],['Wholesale throughput',number(snapshot.wholesaleThroughput)],['Retail sales',`$${number(snapshot.retailSales)}`],
      ['Input shortage',pct(snapshot.shortageRate)],['Freight in transit',number(snapshot.freightVolumeInTransit)],['Freight delay',`${number(snapshot.averageFreightDelay)} ticks`],['Logistics cost',number(snapshot.averageLogisticsCost)],
      ['Queued orders',`${snapshot.queuedOrders} · ${number(snapshot.queueDelay)} ticks`],['Imports',`${number(snapshot.cumulativeImports)} · $${number(snapshot.cumulativeImportValue)}`],['Exports',`${number(snapshot.cumulativeExports)} · $${number(snapshot.cumulativeExportValue)}`],
      ['Firm health',pct(snapshot.aggregateFirmHealth)],['Formation / closure',`${snapshot.businessFormations} / ${snapshot.businessClosures}`],
    ];
    if(accounts){
      const ledger=accounts.ledger();
      for(const sector of accounts.sectorSummary())rows.push([sector.label,`${sector.firms} firm${sector.firms===1?'':'s'} · $${number(sector.cash)} cash · $${number(sector.debt)} debt · $${number(sector.lastProfit)} last cycle`]);
      rows.push(['Payroll paid',`$${number(ledger.flows.payroll)}`],['Business taxes',`$${number(ledger.flows.taxes)}`],['Firm debt',`$${number(ledger.firmDebt)} · $${number(ledger.writtenOff)} written off`],['Insolvencies',String(ledger.insolvencies)]);
    }
    return `<div class="economy-grid">${rows.map(([label,value])=>`<div class="economy-row"><span>${label}</span><strong>${value}</strong></div>`).join('')}</div>`;
  }
}
