import { ARCHETYPES, ECONOMY_CADENCE, ECONOMY_PRICES, FIRM_ACCOUNT_RULES, LEDGER_ACCOUNTS, SECTORS, SECTOR_IDS, type Commodity, type FirmArchetype, type SectorId } from '../../data/economy.ts';
import type { Building } from '../buildings/BuildingSystem.ts';
import type { EmploymentSnapshot } from '../employment/EmploymentSystem.ts';
import { EmploymentSystem } from '../employment/EmploymentSystem.ts';
import type { PathfindingSystem, RouteResult } from '../traffic/PathfindingSystem.ts';
import type { TransportationEdge, TransportationGraph } from '../traffic/TransportationGraph.ts';
import { FirmSystem, type Firm } from './FirmSystem.ts';
import { LaborMarketSystem } from './LaborMarketSystem.ts';
import { InventorySystem, type InventoryStateSnapshot } from './InventorySystem.ts';
import { ProductionSystem } from './ProductionSystem.ts';
import { TradeSystem, type TradeStateSnapshot } from './TradeSystem.ts';
import { FreightDemandSystem, type FreightCandidate, type FreightDemandStateSnapshot, type FreightMatch, type FreightOrder } from './FreightDemandSystem.ts';
import { FreightVehicleSystem, type FreightShipment, type FreightVehicleStateSnapshot } from './FreightVehicleSystem.ts';
import { BusinessLifecycleSystem, type FirmCycleFinancials } from './BusinessLifecycleSystem.ts';

export type EconomyDomainSnapshot=Readonly<{
  activeFirms:number;formingFirms:number;distressedFirms:number;closedFirms:number;
  employment:EmploymentSnapshot;industrialOutput:number;wholesaleThroughput:number;retailSales:number;shortageRate:number;
  freightVolumeInTransit:number;averageFreightDelay:number;averageLogisticsCost:number;queuedOrders:number;queueDelay:number;
  cumulativeImports:number;cumulativeExports:number;cumulativeImportValue:number;cumulativeExportValue:number;
  businessFormations:number;businessClosures:number;aggregateFirmHealth:number;
}>;
export type EconomySchedulerStateSnapshot=Readonly<{
  firms:ReturnType<FirmSystem['snapshotState']>;inventories:InventoryStateSnapshot;trade:TradeStateSnapshot;orders:FreightDemandStateSnapshot;freightVehicles:FreightVehicleStateSnapshot;
  nextShipmentId:number;lastGraphRevision:number;financials:readonly Readonly<{firmId:string;values:FirmCycleFinancials}>[];businessFormations:number;businessClosures:number;industrialOutput:number;wholesaleThroughput:number;retailSales:number;freightDelayTotal:number;freightDeliveries:number;logisticsCostTotal:number;logisticsShipments:number;employment:EmploymentSnapshot;
}>;
export type EconomyTickInputs=Readonly<{
  /** Revision that gates gateway rebuilds; defaults to graph.revision. */
  graphRevision?:number;
  tick:number;buildings?:readonly Building[];population:number;graph:TransportationGraph;pathfinding:PathfindingSystem;roadTravelTime:(edge:TransportationEdge)=>number;
  utilityRatio:number;serviceRatio:number;personAccessibility:number;localDemand:number;width:number;height:number;taxRate:number;
}>;

type MutableFinancials={revenue:number;inputCost:number;wageCost:number;utilityCost:number;taxCost:number;logisticsCost:number;shortagePenalty:number;operatingMargin:number};
type RoutedCandidate=Readonly<{originNode:string;destinationNode:string;route:RouteResult}>;
const CARDINAL=[[0,-1],[1,0],[0,1],[-1,0]] as const;

export class EconomyScheduler{
  readonly firms:FirmSystem; readonly labor=new LaborMarketSystem(); readonly inventories=new InventorySystem(); readonly production=new ProductionSystem(); readonly trade=new TradeSystem(); readonly freightDemand=new FreightDemandSystem(); readonly freightVehicles=new FreightVehicleSystem(); readonly lifecycle=new BusinessLifecycleSystem();
  private readonly employmentSystem=new EmploymentSystem(); private cachedBuildings=new Map<string,Building>(); private lastGraphRevision=-1; private nextShipmentId=1;
  private financials=new Map<string,MutableFinancials>();
  private industrialOutput=0; private wholesaleThroughput=0; private retailSales=0; private freightDelayTotal=0; private freightDeliveries=0; private logisticsCostTotal=0; private logisticsShipments=0; private businessFormations=0; private businessClosures=0;
  private employment:EmploymentSnapshot;
  private accountsPolicy:FirmAccountsPolicy|null=null;
  constructor(seed:number){this.firms=new FirmSystem(seed);this.employment=this.employmentSystem.evaluate(0,0);}
  /** 6R.3: live-only firm accounts. The frozen V7 oracle never installs one. */
  setAccountsPolicy(policy:FirmAccountsPolicy|null):void{this.accountsPolicy=policy;}
  private laborPolicy:Pick<LaborMarketSystem,'allocateDetailed'>|null=null;
  /** 6R.4: live-only skill-matched labor market. The frozen V7 oracle keeps the homogeneous pool. */
  setLaborPolicy(policy:Pick<LaborMarketSystem,'allocateDetailed'>|null):void{this.laborPolicy=policy;}

  tick(input:EconomyTickInputs):EconomyDomainSnapshot{
    // Gateways rebuild when the network revision changes. Callers may key this to a persisted
    // revision (graphRevision); the frozen V7 oracle keeps the graph's in-memory counter.
    const graphRevision=input.graphRevision??input.graph.revision;
    if(graphRevision!==this.lastGraphRevision){this.trade.rebuildGateways(input.graph,input.width,input.height);this.lastGraphRevision=graphRevision;}
    const events=this.freightVehicles.step(input.graph,input.roadTravelTime,input.tick);this.applyFreightEvents(events);
    if(input.tick%ECONOMY_CADENCE.lifecycle===0&&input.buildings){this.cachedBuildings=new Map(input.buildings.map(b=>[b.id,{...b}]));this.firms.syncEligibleBuildings(input.buildings,input.tick);this.runLifecycle(input);}
    if(input.tick%ECONOMY_CADENCE.production===0){this.allocateLabor(input);this.runProduction(input);}
    if(input.tick%ECONOMY_CADENCE.replenishment===0){this.freightDemand.createReplenishmentOrders(this.firms.list(),this.inventories,input.tick);this.createExportOrders(input);this.dispatchWaitingOrders(input);}
    return this.snapshot(input.tick);
  }

  snapshot(tick=0):EconomyDomainSnapshot{
    const list=this.firms.list();const active=list.filter(f=>f.status==='operating'||f.status==='distressed');
    const shortage=active.length===0?0:active.reduce((s,f)=>s+this.inventories.shortageRatio(f.id),0)/active.length;
    const inTransit=this.freightVehicles.listVehicles().reduce((s,v)=>s+v.shipment.quantity,0);
    return Object.freeze({activeFirms:active.length,formingFirms:list.filter(f=>f.status==='forming').length,distressedFirms:list.filter(f=>f.status==='distressed').length,closedFirms:list.filter(f=>f.status==='closed').length,employment:{...this.employment},industrialOutput:this.industrialOutput,wholesaleThroughput:this.wholesaleThroughput,retailSales:this.retailSales,shortageRate:shortage,freightVolumeInTransit:inTransit,averageFreightDelay:this.freightDeliveries===0?0:this.freightDelayTotal/this.freightDeliveries,averageLogisticsCost:this.logisticsShipments===0?0:this.logisticsCostTotal/this.logisticsShipments,queuedOrders:this.freightDemand.listOrders().filter(o=>o.status==='waiting').length,queueDelay:this.freightDemand.waitingAge(tick),cumulativeImports:this.trade.cumulativeImports,cumulativeExports:this.trade.cumulativeExports,cumulativeImportValue:this.trade.cumulativeImportValue,cumulativeExportValue:this.trade.cumulativeExportValue,businessFormations:this.businessFormations,businessClosures:this.businessClosures,aggregateFirmHealth:active.length===0?0:active.reduce((s,f)=>s+f.cashHealth,0)/active.length});
  }

  removeBuilding(buildingId:string,tick:number):void{const firm=this.firms.getByBuildingId(buildingId);if(!firm)return;if(firm.status!=='closed')this.accountsPolicy?.close(firm.id);this.firms.update(firm.id,{status:'closed',closureTick:tick,filledJobs:0,vacancies:0,distressReason:'building removed'});this.cleanupClosedFirm(firm.id);this.financials.delete(firm.id);this.businessClosures++;}
  getFirmAtBuilding(buildingId:string):Firm|undefined{return this.firms.getByBuildingId(buildingId);}
  getFirmInventories(firmId:string){return this.inventories.listForFirm(firmId);}
  getFirmFinancials(firmId:string):FirmCycleFinancials{const values=this.financials.get(firmId)??this.blankFinancials();return{...values,operatingMargin:values.revenue-values.inputCost-values.wageCost-values.utilityCost-values.taxCost-values.logisticsCost-values.shortagePenalty};}
  snapshotState():EconomySchedulerStateSnapshot{return{firms:this.firms.snapshotState(),inventories:this.inventories.snapshotState(),trade:this.trade.snapshotState(),orders:this.freightDemand.snapshotState(),freightVehicles:this.freightVehicles.snapshotState(),nextShipmentId:this.nextShipmentId,lastGraphRevision:this.lastGraphRevision,financials:[...this.financials.entries()].sort(([a],[b])=>a.localeCompare(b)).map(([firmId,values])=>({firmId,values:{...values}})),businessFormations:this.businessFormations,businessClosures:this.businessClosures,industrialOutput:this.industrialOutput,wholesaleThroughput:this.wholesaleThroughput,retailSales:this.retailSales,freightDelayTotal:this.freightDelayTotal,freightDeliveries:this.freightDeliveries,logisticsCostTotal:this.logisticsCostTotal,logisticsShipments:this.logisticsShipments,employment:{...this.employment}};}
  restoreState(state:EconomySchedulerStateSnapshot):void{this.firms.restoreState(state.firms);this.inventories.restoreState(state.inventories);this.trade.restoreState(state.trade);this.freightDemand.restoreState(state.orders);this.freightVehicles.restoreState(state.freightVehicles);this.nextShipmentId=state.nextShipmentId;this.lastGraphRevision=state.lastGraphRevision;this.financials=new Map(state.financials.map(item=>[item.firmId,{...item.values}]));this.businessFormations=state.businessFormations;this.businessClosures=state.businessClosures;this.industrialOutput=state.industrialOutput;this.wholesaleThroughput=state.wholesaleThroughput;this.retailSales=state.retailSales;this.freightDelayTotal=state.freightDelayTotal;this.freightDeliveries=state.freightDeliveries;this.logisticsCostTotal=state.logisticsCostTotal;this.logisticsShipments=state.logisticsShipments;this.employment={...state.employment};}
  restoreDerivedContext(buildings:readonly Building[]):void{this.cachedBuildings=new Map(buildings.map(building=>[building.id,{...building}]));}

  private runLifecycle(input:EconomyTickInputs):void{
    const gateways=this.trade.listGateways();
    for(const firm of this.firms.list().filter(f=>f.status==='forming')){
      const access=this.accessNodesForFirm(firm,input.graph);
      const reachable=access.some(nodeId=>gateways.some(g=>input.pathfinding.findRoute(input.graph,nodeId,g.nodeId,{costKey:'freight-free-flow'})!==null));
      const score=this.lifecycle.scoreFormation({reachableGateway:reachable,utilityRatio:input.utilityRatio,laborAvailability:this.employment.workforce===0?1:Math.max(0,1-this.employment.unemploymentRate),accessibility:input.personAccessibility,localDemand:Math.min(1,input.localDemand),sectorGap:1,taxRate:input.taxRate});
      if(score>=0.35){this.firms.update(firm.id,{status:'operating',vacancies:firm.jobCapacity});this.inventories.syncFirm({...firm,status:'operating'});this.financials.set(firm.id,this.blankFinancials());this.accountsPolicy?.open(firm);this.businessFormations++;}
    }
    for(const firm of this.firms.list().filter(f=>(f.status==='operating'||f.status==='distressed')&&f.formationTick<input.tick)){
      const accrual=this.financials.get(firm.id)??this.blankFinancials();
      const taxCost=accrual.revenue*Math.max(0,input.taxRate);
      const values={...accrual,taxCost,operatingMargin:accrual.revenue-accrual.inputCost-accrual.wageCost-accrual.utilityCost-taxCost-accrual.logisticsCost-accrual.shortagePenalty};
      const settlement=this.accountsPolicy?.settle(firm,values,{taxRate:input.taxRate,productionCycles:ECONOMY_CADENCE.lifecycle/ECONOMY_CADENCE.production,inventoryValue:this.inventoryValue(firm.id)});
      const evaluated=this.lifecycle.evaluateFirm(firm,values,input.tick);
      const update=settlement?.insolvent?{...evaluated,status:'closed' as const,closureTick:input.tick,distressReason:'insolvent: debt above credit limit'}:evaluated;
      this.firms.update(firm.id,update);
      if(update.status==='closed'){this.accountsPolicy?.close(firm.id);this.cleanupClosedFirm(firm.id);this.businessClosures++;this.financials.delete(firm.id);}else this.financials.set(firm.id,this.blankFinancials());
    }
  }
  private allocateLabor(input:EconomyTickInputs):void{const allocation=(this.laborPolicy??this.labor).allocateDetailed(this.firms.list(),input.population,{accessibility:input.personAccessibility,utilityRatio:input.utilityRatio,tick:input.tick});for(const firm of this.firms.list()){const filled=allocation.filledByFirm[firm.id]??0;if(firm.status==='operating'||firm.status==='distressed')this.firms.update(firm.id,{filledJobs:filled,vacancies:Math.max(0,firm.jobCapacity-filled)});}this.employment=allocation.snapshot;}
  private runProduction(input:EconomyTickInputs):void{for(const firm of this.firms.list().filter(f=>f.status==='operating'||f.status==='distressed')){const result=this.production.runFirmCycle(firm,this.inventories,{utilityRatio:input.utilityRatio,serviceRatio:input.serviceRatio,localDemand:input.localDemand});const acc=this.accrual(firm.id);acc.wageCost+=firm.filledJobs*ECONOMY_PRICES.wagePerJob;acc.utilityCost+=firm.filledJobs*ECONOMY_PRICES.utilityPerJob*(2-Math.max(0,Math.min(1,input.utilityRatio)));acc.shortagePenalty+=result.lostOutputFromInputShortage*2;if(firm.archetype==='retail_local'){const revenue=result.soldConsumerGoods*ECONOMY_PRICES.consumer_goods;this.retailSales+=revenue;acc.revenue+=revenue;}else if(firm.archetype==='wholesale_logistics')this.wholesaleThroughput+=result.throughput;else this.industrialOutput+=result.throughput;this.financials.set(firm.id,acc);}}
  private createExportOrders(input:EconomyTickInputs):void{
    const gateways=this.trade.listGateways().filter(gateway=>gateway.exportCapacity>0);if(gateways.length===0)return;
    for(const firm of this.firms.list().filter(f=>f.status==='operating'&&(f.archetype==='light_manufacturing'||f.archetype==='assembly_manufacturing'))){
      const inv=this.inventories.get(firm.id,'manufactured_goods');const existing=this.freightDemand.listOrders().some(o=>o.originFirmId===firm.id&&o.destinationKind==='gateway'&&(o.status==='waiting'||o.status==='dispatched'));const surplus=Math.max(0,inv.onHand-Math.max(5,inv.targetStock));
      if(existing||surplus<5)continue;
      const starts=this.accessNodesForFirm(firm,input.graph);let best:{gatewayId:string;cost:number}|null=null;
      for(const gateway of gateways){for(const start of starts){const route=input.pathfinding.findRoute(input.graph,start,gateway.nodeId,{edgeCost:input.roadTravelTime,costKey:`freight:${Math.floor(input.tick/10)}`});if(!route)continue;const cost=this.routeCost(route,input);if(!best||cost<best.cost-1e-9||(Math.abs(cost-best.cost)<=1e-9&&gateway.id.localeCompare(best.gatewayId)<0))best={gatewayId:gateway.id,cost};}}
      if(best)this.freightDemand.createExportOrder(firm.id,'manufactured_goods',Math.min(10,surplus),best.gatewayId,input.tick);
    }
  }
  private dispatchWaitingOrders(input:EconomyTickInputs):void{
    for(const order of this.freightDemand.listOrders().filter(o=>o.status==='waiting').sort((a,b)=>b.priority-a.priority||a.id.localeCompare(b.id))){
      if(!this.freightVehicles.hasDispatchCapacity())break;
      const destinationNodes=this.destinationNodes(order,input.graph);if(destinationNodes.length===0)continue;
      const candidates=this.candidates(order);
      const match=this.freightDemand.matchOrder(order,candidates,candidate=>{const routed=this.bestCandidateRoute(candidate,destinationNodes,input);return routed?this.routeCost(routed.route,input):Infinity;});
      if(!match)continue;
      const routed=this.bestCandidateRoute({kind:match.originKind,id:match.originId,available:match.quantity},destinationNodes,input);if(!routed)continue;
      this.dispatchMatch(order,match,routed,input);
    }
  }
  private dispatchMatch(order:FreightOrder,match:FreightMatch,routed:RoutedCandidate,input:EconomyTickInputs):void{
    const shipmentId=`shipment:${this.nextShipmentId++}`;try{if(match.originKind==='firm')this.inventories.dispatchCargo(match.originId,match.commodity,match.quantity,shipmentId);else this.inventories.createExternalCargo(match.commodity,match.quantity,shipmentId);}catch{return;}
    const shipment:FreightShipment={id:shipmentId,orderId:order.id,commodity:match.commodity,quantity:match.quantity,vehicleWeight:Math.max(1,match.quantity/10),originKind:match.originKind,originId:match.originId,destinationKind:match.destinationKind,destinationId:match.destinationId,originNodeId:routed.originNode,destinationNodeId:routed.destinationNode,createdTick:input.tick,generalizedCost:match.generalizedCost};
    this.freightVehicles.dispatch(shipment,routed.route,input.tick);this.freightDemand.markDispatched(order.id,shipmentId);this.logisticsCostTotal+=match.generalizedCost;this.logisticsShipments++;const costTarget=match.destinationKind==='firm'?match.destinationId:(order.originFirmId??'');if(costTarget){const acc=this.accrual(costTarget);acc.logisticsCost+=match.generalizedCost*0.1;this.financials.set(costTarget,acc);}
  }
  private applyFreightEvents(events:ReturnType<FreightVehicleSystem['step']>):void{for(const event of events){const token=this.inventories.getCargo(event.shipment.id);if(!token)continue;if(event.type==='delivered'){if(event.shipment.destinationKind==='firm')this.inventories.receiveCargo(event.shipment.destinationId,token);else this.inventories.completeExport(token);if(event.shipment.originKind==='gateway')this.trade.recordImport(event.shipment.quantity,event.shipment.quantity*ECONOMY_PRICES[event.shipment.commodity]);if(event.shipment.destinationKind==='gateway')this.trade.recordExport(event.shipment.quantity,event.shipment.quantity*ECONOMY_PRICES[event.shipment.commodity]);if(event.shipment.originKind==='firm'){const acc=this.accrual(event.shipment.originId);acc.revenue+=event.shipment.quantity*ECONOMY_PRICES[event.shipment.commodity];this.financials.set(event.shipment.originId,acc);}if(event.shipment.destinationKind==='firm'){const acc=this.accrual(event.shipment.destinationId);acc.inputCost+=event.shipment.quantity*ECONOMY_PRICES[event.shipment.commodity];this.financials.set(event.shipment.destinationId,acc);}this.freightDemand.markDelivered(event.shipment.orderId);this.freightDelayTotal+=event.delayTicks;this.freightDeliveries++;}else{this.inventories.cancelCargo(token);this.freightDemand.retry(event.shipment.orderId);}}}
  /** Market value of the goods a firm holds: collateral against its working-capital debt. */
  inventoryValue(firmId:string):number{const held=this.inventories.listForFirm(firmId);return(Object.keys(held) as Commodity[]).reduce((sum,commodity)=>sum+Math.max(0,held[commodity].onHand)*ECONOMY_PRICES[commodity],0);}
  private accrual(firmId:string):MutableFinancials{return{...(this.financials.get(firmId)??this.blankFinancials())};}
  private blankFinancials():MutableFinancials{return{revenue:0,inputCost:0,wageCost:0,utilityCost:0,taxCost:0,logisticsCost:0,shortagePenalty:0,operatingMargin:0};}
  private cleanupClosedFirm(firmId:string):void{this.freightDemand.cancelForFirm(firmId);for(const vehicle of this.freightVehicles.listVehicles()){const s=vehicle.shipment;if(s.originId!==firmId&&s.destinationId!==firmId)continue;const token=this.inventories.getCargo(s.id);if(token){try{this.inventories.cancelCargo(token);}catch{}}this.freightVehicles.removeForShipment(s.id);this.freightDemand.cancel(s.orderId);}this.inventories.removeFirm(firmId);}
  private candidates(order:FreightOrder):FreightCandidate[]{if(order.destinationKind==='gateway'&&order.originFirmId){const inv=this.inventories.get(order.originFirmId,order.commodity);return[{kind:'firm',id:order.originFirmId,available:inv.onHand}];}const result:FreightCandidate[]=[];if(order.commodity!=='industrial_inputs'){for(const firm of this.firms.list().filter(f=>f.status==='operating'||f.status==='distressed')){if(firm.id===order.destinationId)continue;const available=this.inventories.get(firm.id,order.commodity).onHand;if(available>=order.quantity)result.push({kind:'firm',id:firm.id,available});}}for(const gateway of this.trade.listGateways())result.push({kind:'gateway',id:gateway.id,available:Infinity});return result;}
  private destinationNodes(order:FreightOrder,graph:TransportationGraph):string[]{if(order.destinationKind==='gateway'){const node=this.trade.getGateway(order.destinationId)?.nodeId;return node?[node]:[];}return this.accessNodesForFirm(this.firms.get(order.destinationId),graph);}
  private candidateNodes(id:string,kind:'firm'|'gateway',graph:TransportationGraph):string[]{if(kind==='gateway'){const node=this.trade.getGateway(id)?.nodeId;return node?[node]:[];}return this.accessNodesForFirm(this.firms.get(id),graph);}
  private accessNodesForFirm(firm:Firm|undefined,graph:TransportationGraph):string[]{if(!firm)return[];const building=this.cachedBuildings.get(firm.buildingId);if(!building)return[];return CARDINAL.map(([dx,dy])=>graph.findNodeAt(building.x+dx,building.y+dy)?.id).filter((id):id is string=>id!==undefined).sort();}
  private bestCandidateRoute(candidate:FreightCandidate,destinationNodes:readonly string[],input:EconomyTickInputs):RoutedCandidate|null{const origins=this.candidateNodes(candidate.id,candidate.kind,input.graph);let best:RoutedCandidate|null=null;for(const originNode of origins){for(const destinationNode of destinationNodes){const route=input.pathfinding.findRoute(input.graph,originNode,destinationNode,{edgeCost:input.roadTravelTime,costKey:`freight:${Math.floor(input.tick/10)}`});if(!route)continue;if(!best||route.totalCost<best.route.totalCost-1e-9||(Math.abs(route.totalCost-best.route.totalCost)<=1e-9&&`${originNode}|${destinationNode}`.localeCompare(`${best.originNode}|${best.destinationNode}`)<0))best={originNode,destinationNode,route};}}return best;}
  private routeCost(route:RouteResult,input:EconomyTickInputs):number{return route.edgeIds.reduce((s,id)=>{const edge=input.graph.getEdge(id);return s+(edge?input.roadTravelTime(edge):0);},0);}
}

// ---- 6R.3 firm accounts and the economic ledger.
// Every material cash movement is a transfer between two ledger accounts, held in
// integer cents, so the ledger always sums to zero: money is conserved by
// construction. Firms post the closed lifecycle cycle's accruals (the same ones the
// business lifecycle evaluates) against households, landlords, utilities, lenders,
// the municipality and the wider region. Negative cash is financed by lenders; a firm
// whose debt passes its credit limit is insolvent and closes.
/** inventoryValue: goods on hand at market value, which secures working-capital borrowing. */
export type SettlementContext = Readonly<{ taxRate: number; productionCycles: number; inventoryValue: number }>;
export type FirmAccountsPolicy = {
  open(firm: Firm): void;
  settle(firm: Firm, values: FirmCycleFinancials, context: SettlementContext): Readonly<{ insolvent: boolean }>;
  close(firmId: string): void;
};
export const STATEMENT_LINES = ['revenue', 'inputs', 'payroll', 'rent', 'utilities', 'logistics', 'taxes', 'interest', 'capex'] as const;
export type StatementLine = (typeof STATEMENT_LINES)[number];
export type FirmStatement = Readonly<Record<StatementLine | 'profit', number>>;
type NamedAccount = (typeof LEDGER_ACCOUNTS)[number];
type AccountRecord = {
  firmId: string;
  sector: SectorId;
  cash: number;
  debt: number;
  last: Record<StatementLine, number>;
  cumulativeRevenue: number;
  cumulativeProfit: number;
  cycles: number;
};
export type FirmAccountView = Readonly<{
  firmId: string;
  sector: SectorId;
  sectorLabel: string;
  cash: number;
  debt: number;
  creditLimit: number;
  lastCycle: FirmStatement;
  cumulativeRevenue: number;
  cumulativeProfit: number;
  cycles: number;
}>;
export type SectorSummary = Readonly<{ sector: SectorId; label: string; firms: number; cash: number; debt: number; lastProfit: number }>;
export type FirmAccountsSnapshot = Readonly<{
  accounts: readonly Readonly<AccountRecord>[];
  balances: Readonly<Record<NamedAccount, number>>;
  flows: Readonly<Record<StatementLine, number>>;
  writtenOff: number;
  insolvencies: number;
}>;

const blankLines = (): Record<StatementLine, number> => ({ revenue: 0, inputs: 0, payroll: 0, rent: 0, utilities: 0, logistics: 0, taxes: 0, interest: 0, capex: 0 });
const cents = (value: number): number => (Number.isFinite(value) ? Math.max(0, Math.round(value * 100)) : 0);
const profitOf = (lines: Record<StatementLine, number>): number => lines.revenue - lines.inputs - lines.payroll - lines.rent - lines.utilities - lines.logistics - lines.taxes - lines.interest;
const COUNTERPARTY: Readonly<Record<Exclude<StatementLine, 'revenue'>, NamedAccount>> = { inputs: 'region', payroll: 'households', rent: 'landlords', utilities: 'utilities', logistics: 'region', taxes: 'municipal', interest: 'lenders', capex: 'region' };
const PRODUCTION_CYCLES = ECONOMY_CADENCE.lifecycle / ECONOMY_CADENCE.production;

/** Stable FNV-1a hash: the same firm id always maps to the same sector. */
function stableHash(text: string): number {
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) hash = Math.imul(hash ^ text.charCodeAt(i), 0x01000193) >>> 0;
  return hash;
}
export function sectorCandidates(archetype: FirmArchetype): readonly SectorId[] {
  return SECTOR_IDS.filter((id) => SECTORS[id].operatesAs === 'firm' && SECTORS[id].archetypes.includes(archetype));
}
/** 6R.1 transitional mapping: a V7 firm joins a sector its current goods flows support. */
export function sectorForFirm(firmId: string, archetype: FirmArchetype): SectorId {
  const candidates = sectorCandidates(archetype);
  return candidates[stableHash(firmId) % candidates.length] ?? 'retail';
}

export class FirmAccountsSystem implements FirmAccountsPolicy {
  private accounts = new Map<string, AccountRecord>();
  private balances = new Map<NamedAccount, number>(LEDGER_ACCOUNTS.map((name) => [name, 0]));
  private flows = blankLines();
  private writtenOff = 0;
  private insolvencies = 0;

  open(firm: Firm): void {
    if (this.accounts.has(firm.id)) return;
    // No fabricated history: a new or migrated firm starts with zero cash, zero debt.
    this.accounts.set(firm.id, { firmId: firm.id, sector: sectorForFirm(firm.id, firm.archetype), cash: 0, debt: 0, last: blankLines(), cumulativeRevenue: 0, cumulativeProfit: 0, cycles: 0 });
  }

  settle(firm: Firm, values: FirmCycleFinancials, context: SettlementContext): Readonly<{ insolvent: boolean }> {
    this.open(firm);
    const account = this.accounts.get(firm.id)!;
    const sector = SECTORS[account.sector];
    const cycles = Math.max(0, context.productionCycles);
    const lines = blankLines();
    lines.revenue = cents(values.revenue * sector.priceMultiplier);
    lines.inputs = cents(values.inputCost);
    lines.payroll = cents(values.wageCost * sector.wageMultiplier);
    lines.rent = cents(firm.jobCapacity * sector.rentPerJob * cycles);
    lines.utilities = cents(values.utilityCost * sector.energyIntensity);
    lines.logistics = cents(values.logisticsCost);
    lines.taxes = Math.round(lines.revenue * Math.max(0, context.taxRate));
    lines.interest = Math.round(account.debt * FIRM_ACCOUNT_RULES.interestRatePerCycle);
    lines.capex = cents(firm.jobCapacity * sector.capexPerJob * cycles);
    this.transfer(firm.archetype === 'retail_local' ? 'households' : 'region', account, lines.revenue);
    for (const line of STATEMENT_LINES) {
      if (line === 'revenue') continue;
      this.transfer(account, COUNTERPARTY[line], lines[line]);
    }
    for (const line of STATEMENT_LINES) this.flows[line] += lines[line];
    if (account.cash < 0) {
      const borrow = -account.cash;
      this.transfer('lenders', account, borrow);
      account.debt += borrow;
    } else {
      const repay = Math.min(account.debt, Math.max(0, account.cash - this.payrollCents(firm, account.sector, FIRM_ACCOUNT_RULES.cashBufferPayrollCycles)));
      if (repay > 0) {
        this.transfer(account, 'lenders', repay);
        account.debt -= repay;
      }
    }
    account.last = lines;
    account.cycles++;
    account.cumulativeRevenue += lines.revenue;
    account.cumulativeProfit += profitOf(lines);
    const insolvent = account.debt > this.payrollCents(firm, account.sector, FIRM_ACCOUNT_RULES.creditLimitPayrollCycles) + cents(context.inventoryValue);
    if (insolvent) this.insolvencies++;
    return { insolvent };
  }

  /** Winds a closed firm up: cash repays lenders, unpaid debt is written off, the rest returns to owners. */
  close(firmId: string): void {
    const account = this.accounts.get(firmId);
    if (!account) return;
    const repay = Math.min(Math.max(0, account.cash), account.debt);
    this.transfer(account, 'lenders', repay);
    account.debt -= repay;
    this.writtenOff += account.debt;
    if (account.cash > 0) this.transfer(account, 'households', account.cash);
    this.accounts.delete(firmId);
  }

  /** The sector a firm's account is in, or the stable transitional mapping before it has one. */
  sectorOf(firm: Firm): SectorId {
    return this.accounts.get(firm.id)?.sector ?? sectorForFirm(firm.id, firm.archetype);
  }

  /** Opens zero-balance accounts for active firms and winds up accounts of firms that are gone. */
  reconcile(firms: readonly Firm[]): void {
    const active = new Map(firms.filter((firm) => firm.status === 'operating' || firm.status === 'distressed').map((firm) => [firm.id, firm]));
    for (const firmId of [...this.accounts.keys()].sort()) if (!active.has(firmId)) this.close(firmId);
    for (const firm of [...active.values()].sort((a, b) => a.id.localeCompare(b.id))) this.open(firm);
  }

  view(firm: Firm): FirmAccountView | undefined {
    const account = this.accounts.get(firm.id);
    if (!account) return undefined;
    const last = Object.fromEntries(STATEMENT_LINES.map((line) => [line, account.last[line] / 100])) as Record<StatementLine, number>;
    return Object.freeze({
      firmId: account.firmId,
      sector: account.sector,
      sectorLabel: SECTORS[account.sector].label,
      cash: account.cash / 100,
      debt: account.debt / 100,
      creditLimit: this.payrollCents(firm, account.sector, FIRM_ACCOUNT_RULES.creditLimitPayrollCycles) / 100,
      lastCycle: Object.freeze({ ...last, profit: profitOf(account.last) / 100 }),
      cumulativeRevenue: account.cumulativeRevenue / 100,
      cumulativeProfit: account.cumulativeProfit / 100,
      cycles: account.cycles,
    });
  }

  sectorSummary(): readonly SectorSummary[] {
    const totals = new Map<SectorId, { firms: number; cash: number; debt: number; lastProfit: number }>();
    for (const account of this.accounts.values()) {
      const total = totals.get(account.sector) ?? { firms: 0, cash: 0, debt: 0, lastProfit: 0 };
      total.firms++;
      total.cash += account.cash;
      total.debt += account.debt;
      total.lastProfit += profitOf(account.last);
      totals.set(account.sector, total);
    }
    return SECTOR_IDS.filter((id) => totals.has(id)).map((id) => {
      const total = totals.get(id)!;
      return Object.freeze({ sector: id, label: SECTORS[id].label, firms: total.firms, cash: total.cash / 100, debt: total.debt / 100, lastProfit: total.lastProfit / 100 });
    });
  }

  ledger(): Readonly<{ balances: Readonly<Record<NamedAccount, number>>; firmCash: number; total: number; flows: Readonly<Record<StatementLine, number>>; writtenOff: number; insolvencies: number; firmDebt: number }> {
    const balances = Object.fromEntries(LEDGER_ACCOUNTS.map((name) => [name, (this.balances.get(name) ?? 0) / 100])) as Record<NamedAccount, number>;
    const firmCash = [...this.accounts.values()].reduce((sum, account) => sum + account.cash, 0);
    const firmDebt = [...this.accounts.values()].reduce((sum, account) => sum + account.debt, 0);
    return Object.freeze({ balances, firmCash: firmCash / 100, firmDebt: firmDebt / 100, total: (this.ledgerTotalCents()) / 100, flows: Object.freeze(Object.fromEntries(STATEMENT_LINES.map((line) => [line, this.flows[line] / 100])) as Record<StatementLine, number>), writtenOff: this.writtenOff / 100, insolvencies: this.insolvencies });
  }

  /** Sum of every ledger balance in cents. Zero whenever the ledger is consistent. */
  ledgerTotalCents(): number {
    let total = 0;
    for (const value of this.balances.values()) total += value;
    for (const account of this.accounts.values()) total += account.cash;
    return total;
  }

  snapshot(): FirmAccountsSnapshot {
    return {
      accounts: [...this.accounts.values()].sort((a, b) => a.firmId.localeCompare(b.firmId)).map((account) => ({ ...account, last: { ...account.last } })),
      balances: Object.fromEntries(LEDGER_ACCOUNTS.map((name) => [name, this.balances.get(name) ?? 0])) as Record<NamedAccount, number>,
      flows: { ...this.flows },
      writtenOff: this.writtenOff,
      insolvencies: this.insolvencies,
    };
  }

  restore(snapshot: FirmAccountsSnapshot): void {
    const integer = (value: unknown, label: string, min = -Infinity): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < min) throw new Error(`invalid firm accounts ${label}`);
      return value;
    };
    if (!snapshot || !Array.isArray(snapshot.accounts) || typeof snapshot.balances !== 'object' || typeof snapshot.flows !== 'object') throw new Error('invalid firm accounts snapshot');
    const accounts = new Map<string, AccountRecord>();
    for (const raw of snapshot.accounts as readonly Readonly<AccountRecord>[]) {
      if (typeof raw?.firmId !== 'string' || accounts.has(raw.firmId)) throw new Error('invalid firm accounts firm id');
      if (!SECTOR_IDS.includes(raw.sector) || SECTORS[raw.sector].operatesAs !== 'firm') throw new Error(`invalid firm accounts sector: ${String(raw.sector)}`);
      const last = blankLines();
      for (const line of STATEMENT_LINES) last[line] = integer(raw.last?.[line], `last.${line}`, 0);
      accounts.set(raw.firmId, { firmId: raw.firmId, sector: raw.sector, cash: integer(raw.cash, 'cash'), debt: integer(raw.debt, 'debt', 0), last, cumulativeRevenue: integer(raw.cumulativeRevenue, 'cumulativeRevenue', 0), cumulativeProfit: integer(raw.cumulativeProfit, 'cumulativeProfit'), cycles: integer(raw.cycles, 'cycles', 0) });
    }
    const balances = new Map<NamedAccount, number>(LEDGER_ACCOUNTS.map((name) => [name, integer(snapshot.balances[name], `balance ${name}`)]));
    const flows = blankLines();
    for (const line of STATEMENT_LINES) flows[line] = integer(snapshot.flows[line], `flow ${line}`, 0);
    let total = 0;
    for (const value of balances.values()) total += value;
    for (const account of accounts.values()) total += account.cash;
    if (total !== 0) throw new Error('firm accounts ledger does not balance');
    this.accounts = accounts;
    this.balances = balances;
    this.flows = flows;
    this.writtenOff = integer(snapshot.writtenOff, 'writtenOff', 0);
    this.insolvencies = integer(snapshot.insolvencies, 'insolvencies', 0);
  }

  /** Every account must belong to an active firm of the archetype its sector supports. */
  assertBoundTo(firms: readonly Firm[]): void {
    const byId = new Map(firms.map((firm) => [firm.id, firm]));
    for (const account of this.accounts.values()) {
      const firm = byId.get(account.firmId);
      if (!firm || (firm.status !== 'operating' && firm.status !== 'distressed')) throw new Error(`firm account has no active firm: ${account.firmId}`);
      if (!SECTORS[account.sector].archetypes.includes(firm.archetype)) throw new Error(`firm account sector does not fit its firm: ${account.firmId}`);
    }
  }

  private payrollCents(firm: Firm, sector: SectorId, payrollCycles: number): number {
    return cents(firm.jobCapacity * ECONOMY_PRICES.wagePerJob * SECTORS[sector].wageMultiplier * PRODUCTION_CYCLES * payrollCycles);
  }
  private transfer(from: AccountRecord | NamedAccount, to: AccountRecord | NamedAccount, amount: number): void {
    if (amount <= 0) return;
    if (typeof from === 'string') this.balances.set(from, (this.balances.get(from) ?? 0) - amount);
    else from.cash -= amount;
    if (typeof to === 'string') this.balances.set(to, (this.balances.get(to) ?? 0) + amount);
    else to.cash += amount;
  }
}
