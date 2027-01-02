//! How businesses do and what the player could try.

use prism_city::city::City;
use prism_city::economy::accounts::{Ledger, profit};
use prism_city::economy::firms::{FailureReason, Firm};
use prism_city::economy::labor::LaborReport;
use prism_city::economy::stocks::{ByGood, COMMODITIES};
use prism_city::economy::{Economy, EconomyReport};
use prism_domain::economy::{LoadingOverflow, Sector};
use prism_world::js_math::clamp01;

use super::escape;
use super::shortages;
use super::slumps;
use crate::numbers::{fixed, whole};

/// Advice that shows at once.
const MOST_ADVICE: usize = 3;
const START: &str = "Start here";
const ATTENTION: &str = "Needs attention";
const WATCH: &str = "Keep watching";

const SECTORS: [(Sector, &str); 10] = [
    (Sector::FoodProcessing, "Food processing"),
    (Sector::ConstructionMaterials, "Construction materials"),
    (Sector::SteelMetals, "Steel & metals"),
    (Sector::Machinery, "Machinery"),
    (Sector::Automotive, "Automotive manufacturing"),
    (Sector::LogisticsWarehousing, "Logistics & warehousing"),
    (Sector::Wholesale, "Wholesale"),
    (Sector::Retail, "Retail"),
    (Sector::Hospitality, "Hospitality"),
    (Sector::ProfessionalServices, "Professional services"),
];

pub fn sector_name(sector: Sector) -> &'static str {
    let named = SECTORS.iter().find(|(it, _)| *it == sector);
    named.expect("every sector has a name").1
}

/// Reads the current rule without changing any shipment or booking a bay.
pub fn receiving_status(city: &City) -> String {
    let wait = city.economy().receiving_window().wait(city.tick);
    if wait == 0 {
        format!("Tick {}: receiving is open.", city.tick)
    } else {
        let units = if wait == 1 { "tick" } else { "ticks" };
        format!(
            "Tick {}: receiving is closed. Opens in {wait} {units} (tick {}).",
            city.tick,
            city.tick.saturating_add(wait)
        )
    }
}

/// The current last-mile policy, without reserving a bay or changing a shipment.
pub fn loading_overflow_status(city: &City) -> &'static str {
    match city.economy().loading_overflow() {
        LoadingOverflow::StreetFallback => {
            "Full designated bays: after the existing wait, trucks may unload on the street."
        }
        LoadingOverflow::ReturnAndRetry => {
            "Full designated bays: after the existing wait, trucks return cargo and retry the same order."
        }
    }
}

/// Actual fleet occupancy and the age of requests still waiting for a truck.
pub fn dispatch_status(city: &City) -> String {
    let report = city.economy().freight_pressure(city.tick);
    let backlog = |group: prism_city::economy::DispatchBacklog| {
        group.oldest_age.map_or_else(
            || "0 waiting".to_owned(),
            |age| format!("{} waiting; oldest {} ticks", group.orders, age),
        )
    };
    format!(
        "{} / {} fleet slots occupied. Supply requests: {}. Export requests: {}.",
        report.active_trucks,
        report.fleet_capacity,
        backlog(report.supplies),
        backlog(report.exports)
    )
}

pub fn freight_expansion_status(city: &City) -> String {
    match city.quote_freight_expansion() {
        Ok(quote) => {
            let funds = if city.can_pay(quote.cost) { "" } else { " The city cannot afford this contract." };
            format!("Contract: {} to {} concurrent freight slots for $2,500. Existing loads continue. Trucks dispatch only when real orders and routes permit.{funds}", quote.before, quote.after)
        }
        Err(_) => "No additional contracts are available under the 200-slot limit. Existing fleet capacity is unchanged.".to_owned(),
    }
}

pub fn freight_expansion_refusal(
    reason: prism_city::city::freight_expansion::Refusal,
) -> &'static str {
    use prism_city::city::freight_expansion::Refusal;
    match reason {
        Refusal::Capacity => "The freight capacity limit prevents this contract.",
        Refusal::Changed => "Freight capacity changed. Read the new quote before buying.",
        Refusal::InsufficientFunds => "The city cannot afford this freight contract.",
    }
}

fn percent(share: f64) -> String {
    whole(clamp01(share) * 100.0) + "%"
}

fn number(value: f64) -> String {
    if value.is_finite() {
        fixed(value, usize::from(value < 100.0))
    } else {
        "0".to_owned()
    }
}

/// Cents as dollars.
fn cents(value: i64) -> String {
    number(value as f64 / 100.0)
}

/// Something to look at. It never promises an outcome.
struct Advice {
    id: &'static str,
    priority: &'static str,
    title: &'static str,
    evidence: String,
    action: String,
    watch: &'static str,
}

/// What to do while no business is open.
fn first_steps(report: &EconomyReport) -> Advice {
    let turnover = &report.business_turnover;
    if report.forming_firms > 0 {
        return Advice {
            id: "forming",
            priority: START,
            title: "Give new businesses time to open",
            evidence: format!(
                "{} forming firms · no operating firms yet.",
                report.forming_firms
            ),
            action: "Run time at 1×. Inspect new workplaces for road access, power and water before zoning another block.".into(),
            watch: "Active firms and filled jobs as business reviews run. Formation does not guarantee that a business will open.",
        };
    }
    if turnover.held_premises > 0 {
        let next = turnover.next_application_tick;
        let next = next.map_or(".".to_owned(), |tick| {
            format!(" · earliest new application at tick {tick}.")
        });
        return Advice {
            id: "reletting",
            priority: START,
            title: "Review vacant business premises",
            evidence: format!("{} premises in a re-letting hold{next}", turnover.held_premises),
            action: "Check Latest economic closure below, then inspect the vacant workplace’s access and utilities while another business application waits.".into(),
            watch: "A new application after the hold ends. A free premises or an elapsed hold does not guarantee a viable business.",
        };
    }
    let workforce = report.employment.workforce;
    let workers = if workforce > 0 {
        format!(" · {workforce} workers in the latest labor figures")
    } else {
        String::new()
    };
    Advice {
        id: "first-business",
        priority: START,
        title: "Build a neighborhood that can work",
        evidence: format!("No operating or forming firms{workers}."),
        action: "Use Zones for homes, shops and industrial workplaces beside connected roads. Supply power and water, inspect the sites, then run time at 1×. Developers build viable projects over time.".into(),
        watch: "Forming firms, then active firms and filled jobs. Empty zones do not produce jobs or tax revenue.",
    }
}

/// Where homes and skills do not match jobs.
fn labor_advice(labor: &LaborReport) -> impl Iterator<Item = Advice> {
    let far = (labor.out_of_reach_vacancies > 0).then(|| Advice {
        id: "commute",
        priority: ATTENTION,
        title: "Bring homes and jobs closer together",
        evidence: format!(
            "{} open jobs outside qualified workers’ commuting range · labor snapshot at tick {}.",
            labor.out_of_reach_vacancies, labor.tick
        ),
        action: "Zone homes closer to workplaces, or workplaces near existing homes. This labor check uses a 40-cell grid distance; check where workers live before adding more distant jobs.".into(),
        watch: "Out of commuting range decreasing and filled jobs increasing in the labor rows below.",
    });
    let missing = &labor.skill_shortage_vacancies;
    let unskilled = (missing.low + missing.mid + missing.high > 0).then(|| Advice {
        id: "skills",
        priority: ATTENTION,
        title: "Match jobs to available skills",
        evidence: format!(
            "{} low / {} mid / {} high-skill jobs lack available qualified workers · labor snapshot at tick {}.",
            missing.low, missing.mid, missing.high, labor.tick
        ),
        action: "Compare Low-skill, Mid-skill and High-skill labor below. A college teaches workers the next higher skill. Inspect the job mix before zoning more workplaces of the same type.".into(),
        watch: "Skill shortages falling and more jobs filled in the affected tier.",
    });
    far.into_iter().chain(unskilled)
}

/// Whether there are too few jobs or too few workers.
fn job_advice(report: &EconomyReport, has_reason: bool) -> Option<Advice> {
    let jobs = &report.employment;
    if jobs.vacancies > 0 && jobs.workforce == 0 {
        return Some(Advice {
            id: "residents",
            priority: START,
            title: "Make room for local workers",
            evidence: format!("{} open jobs · no workers in the latest labor figures.", jobs.vacancies),
            action: "Zone homes near these workplaces, check road access and utilities, then run time so housing can develop and residents can settle.".into(),
            watch: "Citizens and workforce increasing, followed by filled jobs. Zoned housing is not yet an occupied home.",
        });
    }
    if jobs.unemployed > 0 && jobs.total_jobs < jobs.workforce {
        return Some(Advice {
            id: "jobs",
            priority: ATTENTION,
            title: "Create more places to work",
            evidence: format!(
                "{} workers without jobs · {} jobs for {} workers.",
                jobs.unemployed, jobs.total_jobs, jobs.workforce
            ),
            action: "Reserve a serviced commercial or industrial block near homes. Inspect project viability and let businesses form before committing to a larger expansion.".into(),
            watch: "Total jobs and employed workers increasing. Existing vacancies can still require different skills or a closer home.",
        });
    }
    (jobs.vacancies > 0 && !has_reason).then(|| Advice {
        id: "hiring",
        priority: WATCH,
        title: "Review unfilled jobs",
        evidence: format!(
            "{} open jobs · {} workers without jobs.",
            jobs.vacancies, jobs.unemployed
        ),
        action: "Inspect occupied workplaces for utilities and access. Compare the labor rows when available to narrow down why jobs remain open.".into(),
        watch: "Filled jobs after the next labor update, rather than immediately after a zoning change.",
    })
}

fn advice(report: &EconomyReport, labor: Option<&LaborReport>) -> Vec<Advice> {
    if report.active_firms == 0 {
        return vec![first_steps(report)];
    }
    let mut advice = Vec::new();
    if report.shortage_rate > 0.0 {
        let share = if report.shortage_rate < 0.01 {
            "less than 1%".to_owned()
        } else {
            percent(report.shortage_rate)
        };
        advice.push(Advice {
            id: "inputs",
            priority: ATTENTION,
            title: "Check business supplies",
            evidence: format!(
                "{share} average input shortage · {} orders waiting.",
                report.queued_orders
            ),
            action: "Choose Map layers → Economy → Shortages. Inspect an affected firm’s stock and inbound shipments, then check Gateways and Freight routes for possible supply paths.".into(),
            watch: "Input shortage falling as deliveries reach firms. Recheck after a replenishment cycle.",
        });
    }
    if report.distressed_firms > 0 {
        advice.push(Advice {
            id: "distress",
            priority: ATTENTION,
            title: "Find why businesses are struggling",
            evidence: format!(
                "{} distressed firms out of {} active firms.",
                report.distressed_firms, report.active_firms
            ),
            action: "Choose Map layers → Economy → Firm health and inspect a distressed firm. Compare operating margin, input shortage and cash health before changing policy.".into(),
            watch: "Improving operating margin and cash health across business reviews. Recovery takes time.",
        });
    }
    let jobs = &report.employment;
    let general = advice.len();
    if let Some(labor) = labor.filter(|_| jobs.workforce > 0) {
        advice.extend(labor_advice(labor));
    }
    let has_reason = advice.len() > general;
    advice.extend(job_advice(report, has_reason));
    if advice.is_empty() {
        advice.push(Advice {
            id: "operating",
            priority: WATCH,
            title: "Plan the next block carefully",
            evidence: format!(
                "{} active firms · {} employed workers / {} jobs.",
                report.active_firms, jobs.employed, jobs.total_jobs
            ),
            action: "Inspect a workplace and its supply route, then compare housing and job demand before expanding. Keep room in the budget for services as the city grows.".into(),
            watch: "Input shortage, unemployment and distressed firms after each expansion. This briefing covers the economy, not every city system.",
        });
    }
    advice.truncate(MOST_ADVICE);
    advice
}

fn advice_html(report: &EconomyReport, labor: Option<&LaborReport>) -> String {
    let cards: String = advice(report, labor)
        .iter()
        .map(|advice| {
            format!(
                r#"
    <li class="economy-advice" data-advice="{}">
      <p class="economy-advice-priority">{}</p>
      <h4>{}</h4>
      <p class="economy-advice-evidence">{}</p>
      <dl><dt>What to try</dt><dd>{}</dd>
      <dt>Watch for</dt><dd>{}</dd></dl>
    </li>"#,
                advice.id,
                advice.priority,
                escape(advice.title),
                escape(&advice.evidence),
                escape(&advice.action),
                escape(advice.watch),
            )
        })
        .collect();
    let pending = if labor.is_none() && report.active_firms > 0 {
        r#"<p class="economy-advisor-intro">Detailed labor figures are awaiting an update. Run time to refresh skill and commuting checks.</p>"#
    } else {
        ""
    };
    format!(
        r#"<section class="economy-advisor" data-testid="economy-advisor" aria-labelledby="economy-advisor-title">
    <p class="economy-advisor-label">City briefing</p>
    <h3 id="economy-advisor-title">Economy advisor</h3>
    <p class="economy-advisor-intro">Next steps from your latest economic figures, in priority order.</p>
    {pending}
    <ol>{cards}</ol>
    <p class="economy-advisor-cadence">Production and regular hiring checks run every 50 ticks; business reviews every 250. Run time to see new results.</p>
  </section>"#
    )
}

type Row = (&'static str, String);

fn activity_rows(report: &EconomyReport) -> Vec<Row> {
    let jobs = &report.employment;
    let mut rows = vec![
        (
            "Active firms",
            format!(
                "{} · {} distressed · {} forming",
                report.active_firms, report.distressed_firms, report.forming_firms
            ),
        ),
        (
            "Employment",
            format!(
                "{}/{} jobs · {} unemployment",
                jobs.employed,
                jobs.total_jobs,
                percent(jobs.unemployment_rate)
            ),
        ),
        ("Industrial output", number(report.industrial_output)),
        ("Wholesale throughput", number(report.wholesale_throughput)),
        ("Retail sales", format!("${}", number(report.retail_sales))),
        ("Input shortage", percent(report.shortage_rate)),
        (
            "Freight in transit",
            number(report.freight_volume_in_transit),
        ),
        (
            "Freight delay",
            format!("{} ticks", number(report.average_freight_delay)),
        ),
        ("Logistics cost", number(report.average_logistics_cost)),
        (
            "Queued orders",
            format!(
                "{} · {} ticks",
                report.queued_orders,
                number(report.queue_delay)
            ),
        ),
        (
            "Imports",
            format!(
                "{} · ${}",
                number(report.cumulative_imports),
                number(report.cumulative_import_value)
            ),
        ),
        (
            "Exports",
            format!(
                "{} · ${}",
                number(report.cumulative_exports),
                number(report.cumulative_export_value)
            ),
        ),
        ("Firm health", percent(report.aggregate_firm_health)),
        (
            "Formation / closure",
            format!(
                "{} / {}",
                report.business_formations, report.business_closures
            ),
        ),
    ];
    let spoilage = &report.projected_stock_spoilage;
    let units = if spoilage.units > 0.0 && spoilage.units < 0.01 {
        "less than 0.01 units".to_owned()
    } else {
        fixed(spoilage.units, 2) + " units"
    };
    rows.push((
        "Projected stock spoilage",
        format!(
            "{units} if stock is unchanged · every {} ticks",
            spoilage.interval_ticks
        ),
    ));
    let turnover = &report.business_turnover;
    rows.push((
        "Business entry holds",
        turnover
            .next_application_tick
            .map_or("None".to_owned(), |tick| {
                format!(
                    "{} vacant firm slots · earliest new application at tick {tick}",
                    turnover.held_premises
                )
            }),
    ));
    if let Some(exit) = turnover.latest_economic_exit {
        let reason = match exit.reason {
            FailureReason::Insolvent => "Credit limit exceeded",
            FailureReason::Losses => "Sustained losses",
        };
        rows.push((
            "Latest economic closure",
            format!("{reason} · tick {}", exit.tick),
        ));
    }
    rows
}

fn account_rows(economy: &Economy) -> Vec<Row> {
    let accounts = || economy.firms().filter_map(|firm| firm.account.as_ref());
    let mut rows = Vec::new();
    for (sector, label) in SECTORS {
        let in_sector = || accounts().filter(|account| account.sector == sector);
        let firms = in_sector().count();
        if firms == 0 {
            continue;
        }
        rows.push((
            label,
            format!(
                "{firms} firm{} · ${} cash · ${} debt · ${} last cycle",
                if firms == 1 { "" } else { "s" },
                cents(in_sector().map(|it| it.cash).sum()),
                cents(in_sector().map(|it| it.debt).sum()),
                cents(in_sector().map(|it| profit(&it.last)).sum()),
            ),
        ));
    }
    let Ledger {
        flows,
        written_off,
        insolvencies,
        ..
    } = economy.ledger();
    rows.extend([
        ("Payroll paid", format!("${}", cents(flows.payroll))),
        ("Business taxes", format!("${}", cents(flows.taxes))),
        (
            "Firm debt",
            format!(
                "${} · ${} written off",
                cents(accounts().map(|it| it.debt).sum()),
                cents(*written_off)
            ),
        ),
        ("Insolvencies", insolvencies.to_string()),
    ]);
    if flows.subsidy > 0 {
        rows.push(("Subsidies", format!("${}", cents(flows.subsidy))));
    }
    if flows.emission_tax > 0 {
        rows.push((
            "Tax on emissions",
            format!("${}", cents(flows.emission_tax)),
        ));
    }
    if flows.profit_tax > 0 {
        rows.push(("Profit tax", format!("${}", cents(flows.profit_tax))));
    }
    rows
}

/// `waiting` has for how many ticks people have been without work, and how many people.
fn unemployment_row(waiting: &[(u64, u64)]) -> Row {
    let mut bands = [0; 4];
    for &(ticks, people) in waiting {
        let band = match ticks {
            0..200 => 0,
            200..600 => 1,
            600..1200 => 2,
            _ => 3,
        };
        bands[band] += people;
    }
    let [new, recent, long, longest] = bands;
    (
        "Time without work",
        format!(
            "{new} under 200 ticks · {recent} at 200–599 · {long} at 600–1,199 · {longest} at 1,200+"
        ),
    )
}

fn labor_rows(labor: &LaborReport) -> Vec<Row> {
    let skill = |[filled, jobs, employed, supply]: [u64; 4]| {
        format!("{filled}/{jobs} jobs · {employed} of {supply} workers")
    };
    let LaborReport {
        supply,
        jobs,
        employed,
        filled,
        skill_shortage_vacancies: missing,
        by_occupation,
        ..
    } = labor;
    let mut rows = vec![
        (
            "Low-skill labor",
            skill([filled.low, jobs.low, employed.low, supply.low]),
        ),
        (
            "Mid-skill labor",
            skill([filled.mid, jobs.mid, employed.mid, supply.mid]),
        ),
        (
            "High-skill labor",
            skill([filled.high, jobs.high, employed.high, supply.high]),
        ),
        (
            "Skill shortages",
            format!(
                "{} / {} / {} open jobs · {} overqualified",
                missing.low, missing.mid, missing.high, labor.overqualified
            ),
        ),
        (
            "Out of commuting range",
            format!(
                "{} open jobs · {}-cell average commute",
                labor.out_of_reach_vacancies,
                number(labor.average_commute_cells)
            ),
        ),
    ];
    let occupations = [
        ("Sales & service", by_occupation.sales_service),
        ("Production", by_occupation.production),
        ("Logistics", by_occupation.logistics),
        ("Professional", by_occupation.professional),
        ("Care & education", by_occupation.care_education),
    ];
    let occupations = occupations.into_iter().filter(|&(_, workers)| workers > 0);
    rows.extend(occupations.map(|(label, workers)| (label, format!("{workers} employed"))));
    rows
}

/// What goods and work cost, compared to usual.
fn price_rows(economy: &Economy) -> [Row; 3] {
    let markets = economy.markets();
    let extras = |prices: &ByGood| {
        let all = economy.goods().list().skip(COMMODITIES.len());
        let texts = all.map(|(commodity, good)| {
            let price = whole(prices[commodity as usize] * 100.0);
            format!(" · {} {price}%", good.name)
        });
        texts.collect::<String>()
    };
    let goods = |prices: ByGood| {
        let [inputs, made, sold] = COMMODITIES.map(|it| prices[it as usize]);
        let share = |price: f64| whole(price * 100.0) + "%";
        format!(
            "raw materials {} · factory goods {} · consumer goods {}{}",
            share(inputs),
            share(made),
            share(sold),
            extras(&prices)
        )
    };
    let wages = markets.wages.map(|wage| whole(wage * 100.0) + "%");
    [
        ("Prices in the city", goods(markets.goods)),
        ("Prices in the region", goods(markets.region)),
        (
            "Wages",
            format!(
                "low skills {} · mid skills {} · high skills {} of usual",
                wages[0], wages[1], wages[2]
            ),
        ),
    ]
}

fn capacity_row(economy: &Economy) -> Row {
    let open = || economy.firms().filter(|firm| firm.is_open());
    let usual = |firm: &Firm| firm.trade().jobs;
    let capacity: u32 = open().map(|firm| firm.job_capacity).sum();
    let base: u32 = open().map(usual).sum();
    let grown = open()
        .filter(|firm| firm.job_capacity > usual(firm))
        .count();
    let shrunk = open()
        .filter(|firm| firm.job_capacity < usual(firm))
        .count();
    (
        "Job capacity",
        format!("{capacity} jobs · {grown} expanded · {shrunk} contracted · base {base}"),
    )
}

pub fn html(city: &City) -> String {
    let economy = city.economy();
    let report = economy.report(city.tick);
    let labor = economy.labor_report();
    let mut rows = activity_rows(&report);
    rows.extend(account_rows(economy));
    rows.push(unemployment_row(&city.households().unemployment(city.tick)));
    rows.extend(labor.map(labor_rows).unwrap_or_default());
    rows.push(capacity_row(economy));
    rows.extend(price_rows(economy));
    let rows: String = rows
        .iter()
        .map(|(label, value)| {
            format!(
                r#"<div class="economy-row"><span>{label}</span><strong>{value}</strong></div>"#
            )
        })
        .collect();
    format!(
        r#"<p data-testid="region-trade">{}</p><p data-testid="region-prices">{}</p>{}<h3 class="dashboard-heading">Economic indicators</h3><div class="economy-grid">{rows}</div>"#,
        slumps::status(city),
        shortages::status(city),
        advice_html(&report, labor)
    ) + &crate::inspect::college::patent_register(city)
        + &crate::inspect::clinical_study_history(city)
}
