//! Loans, builders, permits and large owners.

use std::collections::BTreeMap;

use prism_city::city::City;
use prism_city::property::construction::{
    ALL_CREWS, BUSY, CrewCalendar, MOST_CREWS, Usage, escalation,
};
use prism_domain::buildings::LotBuildingStatus;
use prism_domain::property::{
    BandCounts, OwnerKind, SavedConstructionFinance, SavedFinancing, SavedHomeMarket,
    SavedMortgages, SavedOwner, SavedProperty,
};

use super::escape;
use super::rows::{
    Row, capitalized, fine_percent, index, integer, joined, money, open_percent, percent,
    planning_stages, rows_html,
};

const PROJECTS_SHOWN: usize = 8;
const HOLDERS_SHOWN: usize = 5;

/// What homes were let and sold for.
pub struct Market {
    pub leases_signed: i64,
    pub homes_sold: i64,
    pub rent_collected: f64,
    pub sale_volume: f64,
    pub price_index: f64,
    /// The average, where 1 is what homes were appraised at.
    pub rent_premium: f64,
    /// Sales that set the index.
    pub comparables: usize,
}

impl Market {
    pub fn of(saved: Option<SavedHomeMarket>) -> Self {
        const SCALE: f64 = 10_000.0;
        let saved = saved.expect("a city always has a market");
        let premiums = saved.listings.iter().map(|it| it.rent_premium);
        let listings = saved.listings.len();
        Self {
            leases_signed: saved.leases_signed,
            homes_sold: saved.homes_sold,
            rent_collected: saved.rent_collected as f64 / 100.0,
            sale_volume: saved.sale_volume as f64 / 100.0,
            price_index: saved.price_index as f64 / SCALE,
            rent_premium: if listings == 0 {
                1.0
            } else {
                premiums.sum::<i64>() as f64 / listings as f64 / SCALE
            },
            comparables: saved.comparables.len(),
        }
    }
}

/// All loans for homes.
pub struct MortgageBook {
    pub active: usize,
    pub owed: f64,
    pub average_rate: f64,
    pub originated: i64,
    pub lent: f64,
    pub cash_purchases: i64,
    pub interest_paid: f64,
    pub principal_repaid: f64,
    pub prepaid: i64,
    rejected: BandCounts,
}

impl MortgageBook {
    pub fn of(saved: Option<SavedMortgages>) -> Self {
        const SCALE: f64 = 1_000_000.0;
        let saved = saved.expect("a city always has a book for mortgages");
        let loans = saved.loans.iter();
        let owed = loans.fold(0.0, |sum, loan| sum + loan.balance as f64);
        let loans = saved.loans.iter();
        let weighted = loans.fold(0.0, |sum, loan| {
            sum + loan.rate as f64 * loan.balance as f64
        });
        let dollars = |cents: i64| cents as f64 / 100.0;
        Self {
            active: saved.loans.len(),
            owed: owed / 100.0,
            average_rate: if owed == 0.0 {
                0.0
            } else {
                weighted / owed / SCALE
            },
            originated: saved.originated,
            lent: dollars(saved.originated_volume),
            cash_purchases: saved.cash_purchases,
            interest_paid: dollars(saved.interest_paid),
            principal_repaid: dollars(saved.principal_repaid),
            prepaid: saved.prepaid,
            rejected: saved.rejected_applications,
        }
    }

    /// Who was refused a loan.
    pub fn turned_down(&self) -> String {
        let BandCounts {
            lower,
            middle,
            upper,
        } = self.rejected;
        let bands = [(lower, "lower"), (middle, "middle"), (upper, "upper")];
        let bands = bands.into_iter().filter(|&(count, _)| count > 0);
        joined(
            bands.map(|(count, band)| format!("{count} {band}-income")),
            "None",
        )
    }

    fn is_empty(&self) -> bool {
        let counts = [
            self.active as i64,
            self.originated,
            self.cash_purchases,
            self.prepaid,
            self.rejected.lower,
            self.rejected.middle,
            self.rejected.upper,
        ];
        let sums = [
            self.owed,
            self.lent,
            self.interest_paid,
            self.principal_repaid,
        ];
        counts.iter().all(|&count| count == 0) && sums.iter().all(|&sum| sum == 0.0)
    }
}

pub fn html(city: &City) -> String {
    let SavedProperty {
        ledger,
        home_market,
        mortgages,
        construction,
        permits,
        ..
    } = city.property().saved();
    let owners = ledger.unwrap_or_default().owners;
    let construction = construction.unwrap_or_default();
    let market = Market::of(home_market);
    let mortgages = MortgageBook::of(mortgages);
    let permits = permits.unwrap_or_default();
    let developers = owners.iter().filter(|it| it.kind == OwnerKind::Developer);
    let developers: Vec<_> = developers.collect();

    let mut rows = construction_rows(city, &construction);
    rows.extend(mortgage_rows(&mortgages));
    rows.extend(market_rows(&market));
    let stages = planning_stages(city.property().permits.by_stage(city.tick as i64));
    rows.extend([
        Row::new(
            "Planning pipeline",
            format!("{} open{stages}", permits.entitlements.len()),
        ),
        Row::new(
            "Permits",
            format!(
                "{} started building · {} lapsed · {} variances · {} financing failures",
                permits.started, permits.expired, permits.variances, permits.financing_failed
            ),
        ),
        Row::new(
            "Developers (property ledger)",
            developer_accounts(&developers),
        ),
    ]);

    let counts = [
        construction.projects.len() as i64,
        construction.admitted,
        construction.completed,
        construction.cancelled,
        construction.deferred_for_contractors,
        construction.refused_financing,
        construction.refused_equity,
        developers.len() as i64,
        market.comparables as i64,
        market.leases_signed,
        market.homes_sold,
        permits.entitlements.len() as i64,
        permits.started,
        permits.expired,
        permits.variances,
        permits.financing_failed,
    ];
    let is_empty = counts.iter().all(|&count| count == 0)
        && mortgages.is_empty()
        && market.rent_collected == 0.0
        && market.sale_volume == 0.0;
    let empty = if is_empty {
        r#"<p class="dashboard-empty">No real-estate finance data yet.</p>"#
    } else {
        ""
    };
    format!(
        r#"<h3 class="dashboard-heading">Real estate &amp; construction finance</h3>{empty}{}{}{}"#,
        rows_html(&rows),
        calendar_html(city, &construction.projects),
        Holdings::of(city, &owners).html()
    )
}

/// How many of the projects have just begun, are half done, almost done and late.
fn count_stages(projects: &[SavedFinancing], tick: i64) -> [i64; 4] {
    let mut counts = [0; 4];
    for project in projects {
        let schedule = project.terms.schedule_ticks;
        let since = (tick - project.start_tick) as f64;
        let done = if schedule > 0.0 {
            (since / schedule).clamp(0.0, 1.0)
        } else if since >= 0.0 {
            1.0
        } else {
            0.0
        };
        let stage = if tick >= project.completion_tick {
            3
        } else if done < 0.25 {
            0
        } else if done < 0.75 {
            1
        } else {
            2
        };
        counts[stage] += 1;
    }
    counts
}

fn construction_rows(city: &City, book: &SavedConstructionFinance) -> Vec<Row> {
    const STAGES: [&str; 4] = [
        "just started",
        "mid-build",
        "finishing",
        "past scheduled completion",
    ];
    let tick = city.tick as i64;
    let loans = &city.property().construction;
    let projects = &book.projects;
    let stages = count_stages(projects, tick).into_iter().zip(STAGES);
    let stages = stages.filter(|&(count, _)| count > 0);
    let delays = projects
        .iter()
        .fold(0.0, |sum, project| sum + project.terms.delay_ticks);
    let drawn = projects
        .iter()
        .map(|it| it.posted_draw_cents + it.posted_interest_cents)
        .sum::<i64>();
    let lending = loans.lending();
    let lent = lending.iter().fold(0.0, |sum, lender| sum + lender.used);
    let crews = loans.crews(tick);
    let busy: i64 = crews.iter().map(|contractor| contractor.used).sum();
    let busy_share = busy as f64 / ALL_CREWS as f64;
    let mut rows = vec![
        Row::new(
            "Development projects",
            format!(
                "{} under way · {} admitted · {} completed · {} cancelled",
                projects.len(),
                book.admitted,
                book.completed,
                book.cancelled
            ),
        ),
        Row::new(
            "By build stage",
            joined(
                stages.map(|(count, name)| format!("{count} {name}")),
                "None under way",
            ),
        ),
        Row::new(
            "Construction finance",
            format!(
                "{} committed · {} drawn as construction debt · {} delay ticks",
                money(lent),
                money(drawn as f64 / 100.0),
                integer(delays)
            ),
        ),
    ];
    rows.extend(lending.iter().map(|lender| {
        Row::new(
            format!("Lender — {}", company_name(lender)),
            format!(
                "{} of {} limit ({})",
                money(lender.used),
                money(lender.most),
                percent(lender.used / lender.most)
            ),
        )
    }));
    rows.extend(crews.iter().map(|contractor| {
        Row::new(
            format!("Contractor — {}", company_name(contractor)),
            format!(
                "{}/{} crews ({})",
                contractor.used,
                contractor.most,
                percent(contractor.used as f64 / contractor.most as f64)
            ),
        )
    }));
    let boom = if busy_share > BUSY {
        " · construction boom"
    } else {
        ""
    };
    rows.extend([
        Row::new(
            "Crew use",
            format!(
                "{busy}/{ALL_CREWS} crews ({}) · boom threshold {}{boom} · costs +{}",
                percent(busy_share),
                percent(BUSY),
                open_percent(escalation(busy_share))
            ),
        ),
        Row::new(
            "Projects stopped",
            format!(
                "{} waiting for contractors · {} refused by lenders · {} short of equity",
                book.deferred_for_contractors, book.refused_financing, book.refused_equity
            ),
        ),
    ]);
    rows
}

/// From a name like `lender:regional_bank`.
fn company_name<T>(company: &Usage<T>) -> String {
    company_label(company.id)
}

pub(crate) fn company_label(id: &str) -> String {
    let (_, name) = id.split_once(':').unwrap_or(("", id));
    capitalized(&name.replace('_', " "))
}

pub(crate) fn crew_fit_label(calendar: &CrewCalendar, crews: i64) -> String {
    let Some(fit) = calendar.first_fit(crews) else {
        return "No contractor of this size".to_owned();
    };
    let date = if fit.tick == calendar.tick {
        "Now".to_owned()
    } else {
        format!("Tick {}", fit.tick)
    };
    let reason = if calendar.is_fragmented_for(crews) {
        " · Free crews split across contractors"
    } else if calendar.free_crews() < crews {
        " · Too few free crews now"
    } else {
        ""
    };
    format!("{date} · {}{reason}", company_label(fit.contractor))
}

/// Content of the Housing contractor calendar. The surrounding disclosure stays open while
/// the city updates this reading.
pub fn crew_dispatch_html(city: &City) -> String {
    use std::fmt::Write;

    let calendar = city.property().construction.crew_calendar(city.tick as i64);
    let mut html = format!(
        r#"<p>{} free crews citywide; {} at the largest available contractor.</p><p>At tick {}. Each project needs its whole crew from one contractor. Existing loan bookings determine releases, which can precede physical openings. This is a crew forecast only: new bookings, the next auction, permits and funding can change when work starts.</p><h4 class="dashboard-heading">Scheduled crew releases</h4><div class="economy-grid">"#,
        calendar.free_crews(),
        calendar.largest_available(),
        calendar.tick,
    );
    for contractor in &calendar.contractors {
        let id = contractor.id.trim_start_matches("contractor:");
        let releases = contractor
            .releases
            .iter()
            .map(|release| {
                let crew = if release.crews == 1 { "crew" } else { "crews" };
                format!("{} {crew} at tick {}", release.crews, release.tick)
            })
            .collect::<Vec<_>>()
            .join("; ");
        let releases = if releases.is_empty() {
            "No future releases booked"
        } else {
            &releases
        };
        let _ = write!(
            html,
            r#"<div class="economy-row" data-testid="crew-release-{}"><span>{}</span><strong>{}/{} free · {releases}</strong></div>"#,
            escape(id),
            escape(&company_label(contractor.id)),
            contractor.free,
            contractor.capacity
        );
    }
    html += r#"</div><h4 class="dashboard-heading">First feasible crew booking</h4><div class="economy-grid">"#;
    for crews in 1..=MOST_CREWS {
        let crew = if crews == 1 { "crew" } else { "crews" };
        let _ = write!(
            html,
            r#"<div class="economy-row" data-testid="crew-fit-{crews}"><span>{crews} {crew}</span><strong>{}</strong></div>"#,
            escape(&crew_fit_label(&calendar, crews)),
        );
    }
    html + "</div>"
}

fn mortgage_rows(book: &MortgageBook) -> [Row; 4] {
    [
        Row::new(
            "Mortgages",
            format!(
                "{} active · {} owed · {} average rate",
                book.active,
                money(book.owed),
                fine_percent(book.average_rate)
            ),
        ),
        Row::new(
            "Mortgage originations",
            format!(
                "{} loans · {} lent · {} cash purchases",
                book.originated,
                money(book.lent),
                book.cash_purchases
            ),
        ),
        Row::new(
            "Mortgage repayment",
            format!(
                "{} interest paid · {} principal repaid · {} prepaid",
                money(book.interest_paid),
                money(book.principal_repaid),
                book.prepaid
            ),
        ),
        Row::new("Loans turned down", book.turned_down()),
    ]
}

fn market_rows(market: &Market) -> [Row; 3] {
    [
        Row::new(
            "Price index",
            format!(
                "{} from {} comparables · rents at {} of appraisal",
                index(market.price_index),
                market.comparables,
                open_percent(market.rent_premium)
            ),
        ),
        Row::new(
            "Rental market",
            format!(
                "{} leases signed · {} collected",
                market.leases_signed,
                money(market.rent_collected)
            ),
        ),
        Row::new(
            "Home sales",
            format!(
                "{} sold · {} volume",
                market.homes_sold,
                money(market.sale_volume)
            ),
        ),
    ]
}

fn developer_accounts(developers: &[&SavedOwner]) -> String {
    if developers.is_empty() {
        return "None registered".to_owned();
    }
    let sum = |amount: fn(&SavedOwner) -> i64| {
        let cents: i64 = developers.iter().map(|it| amount(it)).sum();
        money(cents as f64 / 100.0)
    };
    format!(
        "{} registered · {} cash · {} debt · {} construction debt",
        developers.len(),
        sum(|it| it.cash),
        sum(|it| it.debt),
        sum(|it| it.construction_debt_cents)
    )
}

/// The projects with the longest delays. They are in the order of their awards.
fn calendar_html(city: &City, projects: &[SavedFinancing]) -> String {
    let stakes = city.developers().stakes();
    let width = city.world.terrain().grid.width;
    let mut projects: Vec<_> = projects.iter().collect();
    projects.sort_by(|a, b| {
        let longest = b.terms.delay_ticks.total_cmp(&a.terms.delay_ticks);
        longest.then(a.completion_tick.cmp(&b.completion_tick))
    });
    let entries = projects.into_iter().take(PROJECTS_SHOWN);
    let entries: String = entries
        .filter_map(|project| {
            let stake = stakes.get(project.award_id.as_str())?;
            let building = city.buildings().on_lots().get(&stake.cell)?;
            let is_same = building.construction_started_tick == stake.award_tick
                && building.terms.developer_id.as_deref() == Some(stake.developer_id)
                && building.definition.id == stake.definition.id;
            if !is_same {
                return None;
            }
            let end = if building.status == LotBuildingStatus::Occupied {
                "Construction finished"
            } else {
                "Occupancy ETA"
            };
            let delay = project.terms.delay_ticks;
            let delay = if delay > 0.0 {
                let ticks = if delay == 1.0 { "tick" } else { "ticks" };
                format!(" · {} crew-delay {ticks}", integer(delay))
            } else {
                String::new()
            };
            Some(format!(
                r#"<div class="economy-row" data-testid="construction-calendar-project"><span>{} · ({}, {})</span><strong>{end} tick {} · Lender schedule tick {} · Equity release tick {}{delay}</strong></div>"#,
                escape(building.definition.name),
                stake.cell % width,
                stake.cell / width,
                building.completion_tick,
                project.completion_tick,
                stake.release_tick
            ))
        })
        .collect();
    if entries.is_empty() {
        return entries;
    }
    format!(
        r#"<h4 class="dashboard-heading">Construction calendar</h4><p>Up to eight open projects, longest financed delays first. Occupancy and lender dates can differ.</p><div class="economy-grid" data-testid="construction-calendar">{entries}</div>"#
    )
}

/// Who owns land for others.
struct Holdings {
    parcels: usize,
    area: f64,
    titled: usize,
    /// Parcels whose owner has an account.
    classified: usize,
    held: Holding,
    /// By owner.
    holders: BTreeMap<String, Holding>,
    /// By zoning district.
    districts: BTreeMap<String, Holding>,
}

#[derive(Clone, Copy, Default)]
struct Holding {
    parcels: usize,
    area: f64,
}

impl Holding {
    fn add(&mut self, area: f64) {
        self.parcels += 1;
        self.area += area;
    }
}

impl Holdings {
    fn of(city: &City, owners: &[SavedOwner]) -> Self {
        let kinds: BTreeMap<_, _> = owners
            .iter()
            .map(|owner| (owner.owner_id.as_str(), owner.kind))
            .collect();
        let mut parcels: Vec<_> = city.parcels().list_parcels().iter().collect();
        parcels.sort_by(|a, b| a.id.cmp(&b.id));
        let mut holdings = Self {
            parcels: parcels.len(),
            area: 0.0,
            titled: 0,
            classified: 0,
            held: Holding::default(),
            holders: BTreeMap::new(),
            districts: BTreeMap::new(),
        };
        for parcel in parcels {
            let area = parcel.area_m2;
            holdings.area += area;
            let Some(owner) = city.property().land.owner_of(&parcel.id) else {
                continue;
            };
            holdings.titled += 1;
            let Some(&kind) = kinds.get(owner) else {
                continue;
            };
            holdings.classified += 1;
            if kind != OwnerKind::Institutional {
                continue;
            }
            holdings.held.add(area);
            let holder = holdings.holders.entry(owner.to_owned()).or_default();
            holder.add(area);
            let district = parcel.zoning_district_id.clone();
            holdings.districts.entry(district).or_default().add(area);
        }
        holdings
    }

    fn html(&self) -> String {
        let area = |value: f64| index(value) + " m²";
        let of_all = if self.area > 0.0 {
            format!(
                " · {} of live parcel area",
                percent(self.held.area / self.area)
            )
        } else {
            String::new()
        };
        let mut rows = vec![
            Row::new(
                "Institutional land footprint",
                format!(
                    "{} active holders · {} parcels · {}{of_all}",
                    self.holders.len(),
                    self.held.parcels,
                    area(self.held.area)
                ),
            ),
            Row::new(
                "Title coverage",
                format!(
                    "{} of {} parcels titled · {} no title · {} unclassified titles",
                    self.titled,
                    self.parcels,
                    self.parcels - self.titled,
                    self.titled - self.classified
                ),
            ),
        ];
        rows.extend(largest(&self.holders).map(|(id, holding)| {
            Row::new(
                format!("Holder: {id}"),
                format!(
                    "{} parcels · {} · {} of institutional area",
                    holding.parcels,
                    area(holding.area),
                    percent(holding.area / self.held.area)
                ),
            )
        }));
        rows.extend(largest(&self.districts).map(|(id, holding)| {
            Row::new(
                format!("District: {id}"),
                format!(
                    "{} institutional parcels · {}",
                    holding.parcels,
                    area(holding.area)
                ),
            )
        }));
        format!(
            r#"<section data-testid="institutional-holdings"><h4 class="dashboard-heading">Institutional ownership</h4><p>Current registered parcel titles only. The five largest holders and districts are shown by institutional area.</p>{}</section>"#,
            rows_html(&rows)
        )
    }
}

fn largest(holdings: &BTreeMap<String, Holding>) -> impl Iterator<Item = (&String, &Holding)> {
    let mut list: Vec<_> = holdings.iter().collect();
    list.sort_by(|(_, a), (_, b)| b.area.total_cmp(&a.area));
    list.into_iter().take(HOLDERS_SHOWN)
}
