import type {
  EconomyDomainSnapshot,
  FirmAccountsSystem,
} from "../simulation/economy/EconomyScheduler.ts";
import type {
  SkilledLaborSnapshot,
  UnemploymentDurationSnapshot,
} from "../simulation/economy/LaborMarketSystem.ts";
import {
  ARCHETYPES,
  ECONOMY_CADENCE,
  LABOR_RULES,
  OCCUPATIONS,
  OCCUPATION_LABELS,
} from "../data/economy.ts";
import type { Firm } from "../simulation/economy/FirmSystem.ts";
import { escapeHtml } from "./escapeHtml.ts";

const pct = (value: number) =>
  `${Math.round(Math.max(0, Math.min(1, value)) * 100)}%`;
const number = (value: number) =>
  Number.isFinite(value) ? value.toFixed(value >= 100 ? 0 : 1) : "0";

export type EconomyAdvice = Readonly<{
  id: string;
  priority: "Start here" | "Needs attention" | "Keep watching";
  title: string;
  evidence: string;
  action: string;
  watch: string;
}>;

/** Observations and suggested checks only; this view never predicts or commands an outcome. */
export function deriveEconomyAdvice(
  snapshot: EconomyDomainSnapshot,
  labor?: SkilledLaborSnapshot | null,
): readonly EconomyAdvice[] {
  const { employment, businessTurnover } = snapshot;
  if (snapshot.activeFirms === 0) {
    if (snapshot.formingFirms > 0)
      return [
        {
          id: "forming",
          priority: "Start here",
          title: "Give new businesses time to open",
          evidence: `${snapshot.formingFirms} forming firms · no operating firms yet.`,
          action:
            "Run time at 1×. Inspect new workplaces for road access, power and water before zoning another block.",
          watch:
            "Active firms and filled jobs as business reviews run. Formation does not guarantee that a business will open.",
        },
      ];
    if (businessTurnover && businessTurnover.heldPremises > 0)
      return [
        {
          id: "reletting",
          priority: "Start here",
          title: "Review vacant business premises",
          evidence: `${businessTurnover.heldPremises} premises in a re-letting hold${businessTurnover.nextApplicationTick === null ? "." : ` · earliest new application at tick ${businessTurnover.nextApplicationTick}.`}`,
          action:
            "Check Latest economic closure below, then inspect the vacant workplace’s access and utilities while another business application waits.",
          watch:
            "A new application after the hold ends. A free premises or an elapsed hold does not guarantee a viable business.",
        },
      ];
    return [
      {
        id: "first-business",
        priority: "Start here",
        title: "Build a neighborhood that can work",
        evidence: `No operating or forming firms${employment.workforce > 0 ? ` · ${employment.workforce} workers in the latest labor figures` : ""}.`,
        action:
          "Use Zones for homes, shops and industrial workplaces beside connected roads. Supply power and water, inspect the sites, then run time at 1×. Developers build viable projects over time.",
        watch:
          "Forming firms, then active firms and filled jobs. Empty zones do not produce jobs or tax revenue.",
      },
    ];
  }

  const advice: EconomyAdvice[] = [];
  if (snapshot.shortageRate > 0)
    advice.push({
      id: "inputs",
      priority: "Needs attention",
      title: "Check business supplies",
      evidence: `${snapshot.shortageRate < 0.01 ? "less than 1%" : pct(snapshot.shortageRate)} average input shortage · ${snapshot.queuedOrders} orders waiting.`,
      action:
        "Choose Map layers → Economy → Shortages. Inspect an affected firm’s stock and inbound shipments, then check Gateways and Freight routes for possible supply paths.",
      watch:
        "Input shortage falling as deliveries reach firms. Recheck after a replenishment cycle.",
    });
  if (snapshot.distressedFirms > 0)
    advice.push({
      id: "distress",
      priority: "Needs attention",
      title: "Find why businesses are struggling",
      evidence: `${snapshot.distressedFirms} distressed firms out of ${snapshot.activeFirms} active firms.`,
      action:
        "Choose Map layers → Economy → Firm health and inspect a distressed firm. Compare operating margin, input shortage and cash health before changing policy.",
      watch:
        "Improving operating margin and cash health across business reviews. Recovery takes time.",
    });
  if (labor && employment.workforce > 0 && labor.outOfReachVacancies > 0)
    advice.push({
      id: "commute",
      priority: "Needs attention",
      title: "Bring homes and jobs closer together",
      evidence: `${labor.outOfReachVacancies} open jobs outside qualified workers’ commuting range · labor snapshot at tick ${labor.tick}.`,
      action: `Zone homes closer to workplaces, or workplaces near existing homes. This labor check uses a ${LABOR_RULES.maxCommuteCells}-cell grid distance; check where workers live before adding more distant jobs.`,
      watch:
        "Out of commuting range decreasing and filled jobs increasing in the labor rows below.",
    });
  if (labor && employment.workforce > 0) {
    const shortages = labor.skillShortageVacancies;
    if (shortages.low + shortages.mid + shortages.high > 0)
      advice.push({
        id: "skills",
        priority: "Needs attention",
        title: "Match jobs to available skills",
        evidence: `${shortages.low} low / ${shortages.mid} mid / ${shortages.high} high-skill jobs lack available qualified workers · labor snapshot at tick ${labor.tick}.`,
        action:
          "Compare Low-skill, Mid-skill and High-skill labor below. Inspect the job mix before zoning more workplaces of the same type.",
        watch:
          "Skill shortages falling and more jobs filled in the affected tier.",
      });
  }
  if (employment.vacancies > 0 && employment.workforce === 0)
    advice.push({
      id: "residents",
      priority: "Start here",
      title: "Make room for local workers",
      evidence: `${employment.vacancies} open jobs · no workers in the latest labor figures.`,
      action:
        "Zone homes near these workplaces, check road access and utilities, then run time so housing can develop and residents can settle.",
      watch:
        "Citizens and workforce increasing, followed by filled jobs. Zoned housing is not yet an occupied home.",
    });
  else if (
    employment.unemployed > 0 &&
    employment.totalJobs < employment.workforce
  )
    advice.push({
      id: "jobs",
      priority: "Needs attention",
      title: "Create more places to work",
      evidence: `${employment.unemployed} workers without jobs · ${employment.totalJobs} jobs for ${employment.workforce} workers.`,
      action:
        "Reserve a serviced commercial or industrial block near homes. Inspect project viability and let businesses form before committing to a larger expansion.",
      watch:
        "Total jobs and employed workers increasing. Existing vacancies can still require different skills or a closer home.",
    });
  else if (
    employment.vacancies > 0 &&
    !advice.some((item) => item.id === "skills" || item.id === "commute")
  )
    advice.push({
      id: "hiring",
      priority: "Keep watching",
      title: "Review unfilled jobs",
      evidence: `${employment.vacancies} open jobs · ${employment.unemployed} workers without jobs.`,
      action:
        "Inspect occupied workplaces for utilities and access. Compare the labor rows when available to narrow down why jobs remain open.",
      watch:
        "Filled jobs after the next labor update, rather than immediately after a zoning change.",
    });
  if (advice.length === 0)
    advice.push({
      id: "operating",
      priority: "Keep watching",
      title: "Plan the next block carefully",
      evidence: `${snapshot.activeFirms} active firms · ${employment.employed} employed workers / ${employment.totalJobs} jobs.`,
      action:
        "Inspect a workplace and its supply route, then compare housing and job demand before expanding. Keep room in the budget for services as the city grows.",
      watch:
        "Input shortage, unemployment and distressed firms after each expansion. This briefing covers the economy, not every city system.",
    });
  return advice.slice(0, 3);
}

function renderEconomyAdvice(
  snapshot: EconomyDomainSnapshot,
  labor?: SkilledLaborSnapshot | null,
): string {
  const cards = deriveEconomyAdvice(snapshot, labor)
    .map(
      (item) => `
    <li class="economy-advice" data-advice="${item.id}">
      <p class="economy-advice-priority">${item.priority}</p>
      <h4>${escapeHtml(item.title)}</h4>
      <p class="economy-advice-evidence">${escapeHtml(item.evidence)}</p>
      <dl><dt>What to try</dt><dd>${escapeHtml(item.action)}</dd>
      <dt>Watch for</dt><dd>${escapeHtml(item.watch)}</dd></dl>
    </li>`,
    )
    .join("");
  return `<section class="economy-advisor" data-testid="economy-advisor" aria-labelledby="economy-advisor-title">
    <p class="economy-advisor-label">City briefing</p>
    <h3 id="economy-advisor-title">Economy advisor</h3>
    <p class="economy-advisor-intro">Next steps from your latest economic figures, in priority order.</p>
    ${!labor && snapshot.activeFirms > 0 ? '<p class="economy-advisor-intro">Detailed labor figures are awaiting an update. Run time to refresh skill and commuting checks.</p>' : ""}
    <ol>${cards}</ol>
    <p class="economy-advisor-cadence">Production and regular hiring checks run every ${ECONOMY_CADENCE.production} ticks; business reviews every ${ECONOMY_CADENCE.lifecycle}. Run time to see new results.</p>
  </section>`;
}

export class EconomyPanel {
  /** 6R: sector table and economic ledger, when the live core keeps firm accounts. */
  render(
    snapshot: EconomyDomainSnapshot,
    accounts?: Pick<FirmAccountsSystem, "sectorSummary" | "ledger">,
    labor?: SkilledLaborSnapshot | null,
    firms?: readonly Firm[],
    duration?: UnemploymentDurationSnapshot,
  ): string {
    const rows: [string, string][] = [
      [
        "Active firms",
        `${snapshot.activeFirms} · ${snapshot.distressedFirms} distressed · ${snapshot.formingFirms} forming`,
      ],
      [
        "Employment",
        `${snapshot.employment.employed}/${snapshot.employment.totalJobs} jobs · ${pct(snapshot.employment.unemploymentRate)} unemployment`,
      ],
      ["Industrial output", number(snapshot.industrialOutput)],
      ["Wholesale throughput", number(snapshot.wholesaleThroughput)],
      ["Retail sales", `$${number(snapshot.retailSales)}`],
      ["Input shortage", pct(snapshot.shortageRate)],
      ["Freight in transit", number(snapshot.freightVolumeInTransit)],
      ["Freight delay", `${number(snapshot.averageFreightDelay)} ticks`],
      ["Logistics cost", number(snapshot.averageLogisticsCost)],
      [
        "Queued orders",
        `${snapshot.queuedOrders} · ${number(snapshot.queueDelay)} ticks`,
      ],
      [
        "Imports",
        `${number(snapshot.cumulativeImports)} · $${number(snapshot.cumulativeImportValue)}`,
      ],
      [
        "Exports",
        `${number(snapshot.cumulativeExports)} · $${number(snapshot.cumulativeExportValue)}`,
      ],
      ["Firm health", pct(snapshot.aggregateFirmHealth)],
      [
        "Formation / closure",
        `${snapshot.businessFormations} / ${snapshot.businessClosures}`,
      ],
    ];
    const spoilage = snapshot.projectedStockSpoilage;
    if (spoilage) {
      const quantity =
        spoilage.units > 0 && spoilage.units < 0.01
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
    if (accounts) {
      const ledger = accounts.ledger();
      for (const sector of accounts.sectorSummary())
        rows.push([
          sector.label,
          `${sector.firms} firm${sector.firms === 1 ? "" : "s"} · $${number(sector.cash)} cash · $${number(sector.debt)} debt · $${number(sector.lastProfit)} last cycle`,
        ]);
      rows.push(
        ["Payroll paid", `$${number(ledger.flows.payroll)}`],
        ["Business taxes", `$${number(ledger.flows.taxes)}`],
        [
          "Firm debt",
          `$${number(ledger.firmDebt)} · $${number(ledger.writtenOff)} written off`,
        ],
        ["Insolvencies", String(ledger.insolvencies)],
      );
    }
    if (duration) {
      if (duration.lastTick === null)
        rows.push([
          "Estimated unemployment duration",
          "Awaiting first labor settlement",
        ]);
      else {
        const bands = [0, 0, 0, 0];
        for (const [age, count] of duration.cohorts)
          bands[age < 200 ? 0 : age < 600 ? 1 : age < 1200 ? 2 : 3]! += count;
        rows.push([
          "Estimated unemployment duration",
          `${bands[0]} under 200 ticks · ${bands[1]} at 200–599 · ${bands[2]} at 600–1,199 · ${bands[3]} at 1,200+ (settlement tick ${duration.lastTick}; aggregate counts, not individual spells)`,
        ]);
      }
    }
    if (labor) {
      const skill = (tier: "low" | "mid" | "high") =>
        `${labor.filled[tier]}/${labor.jobs[tier]} jobs · ${labor.employed[tier]} of ${labor.supply[tier]} workers`;
      rows.push(
        ["Low-skill labor", skill("low")],
        ["Mid-skill labor", skill("mid")],
        ["High-skill labor", skill("high")],
      );
      rows.push(
        [
          "Skill shortages",
          `${labor.skillShortageVacancies.low} / ${labor.skillShortageVacancies.mid} / ${labor.skillShortageVacancies.high} open jobs · ${labor.overqualified} overqualified`,
        ],
        [
          "Out of commuting range",
          `${labor.outOfReachVacancies} open jobs · ${number(labor.averageCommuteCells)}-cell average commute`,
        ],
      );
      for (const occupation of OCCUPATIONS)
        if (labor.byOccupation[occupation] > 0)
          rows.push([
            OCCUPATION_LABELS[occupation],
            `${labor.byOccupation[occupation]} employed`,
          ]);
    }
    if (firms) {
      const active = firms.filter(
        (firm) => firm.status === "operating" || firm.status === "distressed",
      );
      const base = active.reduce(
        (sum, firm) => sum + ARCHETYPES[firm.archetype].jobCapacity,
        0,
      );
      const capacity = active.reduce((sum, firm) => sum + firm.jobCapacity, 0);
      rows.push([
        "Job capacity",
        `${capacity} jobs · ${active.filter((firm) => firm.jobCapacity > ARCHETYPES[firm.archetype].jobCapacity).length} expanded · ${active.filter((firm) => firm.jobCapacity < ARCHETYPES[firm.archetype].jobCapacity).length} contracted · base ${base}`,
      ]);
    }
    return `${renderEconomyAdvice(snapshot, labor)}<h3 class="dashboard-heading">Economic indicators</h3><div class="economy-grid">${rows.map(([label, value]) => `<div class="economy-row"><span>${label}</span><strong>${value}</strong></div>`).join("")}</div>`;
  }
}
