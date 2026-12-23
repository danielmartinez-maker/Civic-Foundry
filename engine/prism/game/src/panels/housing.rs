//! Homes, the people in them and the market for both, from `LandHousingPanel.ts`.

use std::collections::BTreeMap;

use prism_city::city::City;
use prism_city::homes::{BANDS, Band, BandProfile, Tenure};
use prism_city::land_prices::ZonePrices;
use prism_city::property::construction::{ALL_CREWS, escalation};
use prism_city::property::units::Units;
use prism_city::redevelopment::Verdict;
use prism_domain::js_math::round;
use prism_domain::property::SavedProperty;

use super::rows::{
    Row, capitalized, count_kinds, fine_percent, household_name, index, joined, money, number,
    owner_name, percent, planning_stages, rows_html,
};
use super::rows::{band_name, blocked};
use crate::numbers::{fixed, whole};

/// Kinds of households that are named in the first row.
const KINDS_SHOWN: usize = 3;

pub fn html(city: &mut City) -> String {
    let units = city.units();
    let mut rows = people_rows(city);
    rows.extend(market_rows(city));
    rows.extend(tenure_rows(city));
    rows.extend(redevelopment_rows(city));
    rows.extend(supply_rows(city, &units));
    rows.extend(property_rows(city));
    rows_html(&rows)
}

fn people_rows(city: &City) -> Vec<Row> {
    let people = city.households().summary(city.employment_rate());
    let share = |value: f64, total: f64| {
        let share = if total > 0.0 { value / total } else { 0.0 };
        whole(share * 100.0) + "%"
    };
    let one = |value: f64| fixed(value, 1);

    let mut kinds: Vec<_> = people.by_type.list().into_iter().collect();
    kinds.retain(|&(_, count)| count > 0.0);
    kinds.sort_by(|(a_kind, a), (b_kind, b)| b.total_cmp(a).then(a_kind.cmp(b_kind)));
    let kinds = kinds.iter().take(KINDS_SHOWN);
    let kinds: String = kinds
        .map(|&(kind, count)| format!(" · {} {}", one(count), household_name(kind)))
        .collect();

    let (ages, status) = (&people.by_age, &people.by_status);
    let doing = |value: f64| share(value, people.people);
    let education = &people.by_education;
    let grown_ups = education.basic + education.secondary + education.tertiary;
    let events = &people.life_cycle;
    vec![
        Row::new(
            "Households",
            format!(
                "{} households · {} people each{kinds}",
                one(people.households),
                fixed(people.average_household_size, 2)
            ),
        ),
        Row::new(
            "People by age",
            format!(
                "{} children · {} youth · {} adults · {} seniors",
                one(ages.child),
                one(ages.youth),
                one(ages.adult),
                one(ages.senior)
            ),
        ),
        Row::new(
            "What people do",
            format!(
                "{} working · {} looking for work · {} in school · {} retired",
                doing(status.employed),
                doing(status.unemployed),
                doing(status.student),
                doing(status.retired)
            ),
        ),
        Row::new(
            "Education",
            format!(
                "{} degree · {} secondary · {} basic",
                share(education.tertiary, grown_ups),
                share(education.secondary, grown_ups),
                share(education.basic, grown_ups)
            ),
        ),
        Row::new(
            "Life events",
            format!(
                "{} born · {} died · {} graduated · {} retired · {} left home",
                whole(events.births),
                whole(events.deaths),
                one(events.graduations),
                one(events.retirements),
                one(events.left_home)
            ),
        ),
        Row::new(
            "Household money",
            format!(
                "{} average savings · {} households in debt owing {} · {} cars",
                money(people.average_savings),
                one(people.households_in_debt),
                money(people.total_debt),
                one(people.vehicles)
            ),
        ),
    ]
}

/// What land costs, and how many people can afford a home.
fn market_rows(city: &City) -> Vec<Row> {
    let zone = |name: &str, prices: &ZonePrices| {
        Row::new(
            format!("{name} market"),
            format!(
                "Pressure {} · Rent index {} · Vacancy {} · Land value {}",
                index(prices.market_pressure),
                index(prices.rent_index),
                percent(prices.vacancy_rate),
                index(prices.land_value_index)
            ),
        )
    };
    let prices = &city.outlook().prices;
    let housing = &city.outlook().affordability;
    let mut rows = vec![
        zone("Residential", &prices.residential),
        zone("Commercial", &prices.commercial),
        zone("Industrial", &prices.industrial),
        Row::new("Physical capacity", number(housing.physical_capacity)),
        Row::new(
            "Effective affordable capacity",
            number(housing.effective_affordable_capacity),
        ),
        Row::new(
            "Housed / population",
            format!(
                "{} / {}",
                number(housing.housed_residents),
                number(housing.population)
            ),
        ),
        Row::new("Unplaced residents", number(housing.unplaced_residents)),
        Row::new("Affordability", percent(housing.affordability_index)),
        Row::new(
            "Cost burden",
            format!(
                "{} · {} residents",
                percent(housing.cost_burden_share),
                number(housing.cost_burdened_residents)
            ),
        ),
    ];
    let tenures = &city.residents().report().by_band;
    rows.extend(housing.by_band.iter().zip(tenures).map(|(band, tenures)| {
        Row::new(
            format!("{} income", capitalized(band_name(band.band))),
            format!(
                "{}/{} housed · {} unplaced · {} average rent burden · {} renter / {} owner",
                number(band.assigned_residents),
                number(band.target_residents),
                number(band.unplaced_residents),
                percent(band.average_rent_burden),
                number(tenures.renter_residents),
                number(tenures.owner_residents)
            ),
        )
    }));
    rows
}

/// Who rents, who owns, what that costs, and who moved.
fn tenure_rows(city: &City) -> Vec<Row> {
    let report = city.residents().report();
    let market = city.market();
    let average = |costs: &mut dyn Iterator<Item = f64>| {
        let (sum, count) = costs.fold((0.0, 0.0), |(sum, count), cost| (sum + cost, count + 1.0));
        if count > 0.0 { sum / count } else { 0.0 }
    };
    let rent = average(&mut market.buildings().map(|(rental, ..)| rental.monthly_cost));
    let owned = average(&mut market.buildings().map(|(_, owned, _)| owned.monthly_cost));

    let living: BTreeMap<_, _> = report.by_building.iter().map(|it| (it.cell, it)).collect();
    let poor = BandProfile::of(Band::Lower);
    let offers = market
        .buildings()
        .flat_map(|(rental, owned, _)| [owned, rental]);
    let affordable = offers.filter(|offer| poor.affordability(offer.monthly_cost) > 0.0);
    let slack = affordable.fold(0.0, |sum, offer| {
        let taken = living
            .get(&offer.address.cell)
            .map_or(0.0, |it| match offer.tenure {
                Tenure::Renter => it.renter_residents,
                Tenure::Owner => it.owner_residents,
            });
        sum + f64::max(0.0, offer.capacity - taken)
    });
    let share = |share: f64, residents: f64| {
        format!("{} · {} residents", percent(share), number(residents))
    };
    vec![
        Row::new(
            "Renter share",
            share(report.renter_share, report.renter_residents),
        ),
        Row::new(
            "Owner share",
            share(report.owner_share, report.owner_residents),
        ),
        Row::new("Rental vacancy", percent(report.rental_vacancy_rate)),
        Row::new("Ownership vacancy", percent(report.ownership_vacancy_rate)),
        Row::new("Average asking rent", money(rent)),
        Row::new("Average owner cost", money(owned)),
        Row::new("Financing rate", percent(market.interest_rate)),
        Row::new(
            "Moved this cycle",
            number(report.moved_residents_this_cycle),
        ),
        Row::new(
            "Displaced this cycle",
            number(report.displaced_residents_this_cycle),
        ),
        Row::new(
            "Rehoused displaced",
            number(report.rehoused_displaced_residents_this_cycle),
        ),
        Row::new(
            "Failed searches",
            number(report.failed_search_residents_this_cycle),
        ),
        Row::new("Lower-income affordable slack", number(slack)),
    ]
}

/// Which homes could make way for others, and why most do not.
fn redevelopment_rows(city: &City) -> [Row; 3] {
    let plan = &city.outlook().redevelopment;
    let mut verdicts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut admitted = 0;
    for (_, verdict) in &plan.decisions {
        match blocker_name(*verdict) {
            Some(name) => *verdicts.entry(name).or_default() += 1,
            None => admitted += 1,
        }
    }
    let blockers = verdicts
        .iter()
        .map(|(name, count)| format!("{name} {count}"));
    [
        Row::new(
            "High-pressure parcels",
            format!(
                "{} · average pressure {}",
                plan.high_pressure_count,
                index(plan.average_pressure)
            ),
        ),
        Row::new("Redevelopment ready", admitted.to_string()),
        Row::new("Redevelopment blockers", joined(blockers, "None")),
    ]
}

/// None if nothing is in the way.
pub fn blocker_name(verdict: Verdict) -> Option<&'static str> {
    Some(match verdict {
        Verdict::Admitted => return None,
        Verdict::LowPressure => "Low Pressure",
        Verdict::UnplacedResidents => "Unplaced Residents",
        Verdict::ActiveCommitment => "Active Commitment",
        Verdict::PhysicalCapacity => "Physical Capacity",
        Verdict::AffordableCapacity => "Affordable Capacity",
        Verdict::LowerIncomeRelocation => "Lower Income Relocation",
        Verdict::RedevelopmentEconomics => "Redevelopment Economics",
    })
}

/// Which homes there are, and which of those on the market each band can pay.
fn supply_rows(city: &City, units: &[Units]) -> Vec<Row> {
    let total = |count: fn(&Units) -> i64| units.iter().map(count).sum::<i64>();
    let market = city.market();
    let prices = |building: &Units| {
        let offer = |tenure| market.offer(building.address, tenure);
        let rental = offer(Tenure::Renter)?.monthly_cost;
        Some((rental, offer(Tenure::Owner)?.monthly_cost))
    };
    let (mut unknown_rents, mut unknown_costs) = (0, 0);
    let mut within_budget = BANDS.map(|band| (budget(band), 0, 0));
    for building in units {
        let (rentals, for_sale) = (building.listed_for_rent, building.listed_for_sale);
        let Some((rent, cost)) = prices(building) else {
            unknown_rents += rentals;
            unknown_costs += for_sale;
            continue;
        };
        for (budget, affordable_rentals, affordable_homes) in &mut within_budget {
            if rent <= *budget {
                *affordable_rentals += rentals;
            }
            if cost <= *budget {
                *affordable_homes += for_sale;
            }
        }
    }
    let mut rows = vec![
        Row::new(
            "Housing units",
            format!(
                "{} units · {} owner-occupied · {} rented",
                total(Units::count),
                total(|it| it.owner_occupied),
                total(|it| it.rented)
            ),
        ),
        Row::new(
            "Homes on the market",
            format!(
                "{} for rent · {} for sale",
                total(|it| it.listed_for_rent),
                total(|it| it.listed_for_sale)
            ),
        ),
        Row::new(
            "Empty but off market",
            format!(
                "{} unlisted · {} unavailable",
                total(|it| it.vacant),
                total(|it| it.unavailable)
            ),
        ),
        Row::new(
            "Missing monthly costs",
            format!("{unknown_rents} rental listings · {unknown_costs} sale listings"),
        ),
    ];
    let budgets = BANDS.iter().zip(within_budget);
    rows.extend(budgets.map(|(&band, (budget, rentals, homes))| {
        Row::new(
            format!(
                "{} income budget ({}/mo)",
                capitalized(band_name(band)),
                money(budget)
            ),
            format!("{rentals} rentals · {homes} for sale within estimated monthly budget"),
        )
    }));
    rows
}

/// What a band can spend on a home each month.
fn budget(band: Band) -> f64 {
    let profile = BandProfile::of(band);
    round(profile.monthly_income * profile.fair_burden * 100.0) / 100.0
}

/// Who owns property, who builds and what stops them.
fn property_rows(city: &City) -> Vec<Row> {
    let tick = city.tick as i64;
    let SavedProperty {
        ledger,
        home_market,
        mortgages,
        construction,
        permits,
        displacements,
        ..
    } = city.property().saved();
    let ledger = ledger.unwrap_or_default();
    let owners = count_kinds(&ledger.owners);
    let owners = owners.into_iter().filter(|&(_, count)| count > 0);
    let owners = owners.map(|(kind, count)| format!("{count} {}", owner_name(kind)));
    let mut rows = vec![Row::new(
        "Property owners",
        joined(owners, "None registered"),
    )];

    let market = super::finance::Market::of(home_market);
    rows.push(Row::new(
        "Rental market",
        format!(
            "{} leases signed · rents at {}% of appraisal · {} collected",
            market.leases_signed,
            whole(market.rent_premium * 100.0),
            money(market.rent_collected)
        ),
    ));
    rows.push(Row::new(
        "Home sales",
        format!(
            "{} sold · {} volume · price index {} from {} comparables",
            market.homes_sold,
            money(market.sale_volume),
            fixed(market.price_index, 2),
            market.comparables
        ),
    ));

    let mortgages = super::finance::MortgageBook::of(mortgages);
    rows.push(Row::new(
        "Mortgages",
        format!(
            "{} active · {} owed · {} average rate · {} cash buys",
            mortgages.active,
            money(mortgages.owed),
            fine_percent(mortgages.average_rate),
            mortgages.cash_purchases
        ),
    ));
    rows.push(Row::new("Loans turned down", mortgages.turned_down()));

    let permits = permits.unwrap_or_default();
    let stages = planning_stages(city.property().permits.by_stage(tick));
    rows.push(Row::new(
        "Planning applications",
        format!("{} open{stages}", permits.entitlements.len()),
    ));
    rows.push(Row::new(
        "Permits",
        format!(
            "{} built · {} variances · {} financing failures · {} lapsed",
            permits.started, permits.variances, permits.financing_failed, permits.expired
        ),
    ));

    let displaced = displacements.unwrap_or_default();
    let blocked = |name| blocked(&displaced, name);
    rows.push(Row::new(
        "Redevelopment safeguards",
        format!(
            "{} allowed · {} no room to relocate · {} too few affordable rentals · {} fewer homes",
            displaced.approved,
            blocked("relocation-capacity"),
            blocked("lower-income-protection"),
            blocked("net-loss-of-homes")
        ),
    ));
    rows.push(Row::new(
        "Displacement",
        format!(
            "{} renters · {} owners · {} relocation aid · {} buyouts",
            displaced.displaced_renters,
            displaced.displaced_owners,
            money(displaced.assistance_paid as f64 / 100.0),
            money(displaced.buyouts_paid as f64 / 100.0)
        ),
    ));

    let loans = &city.property().construction;
    let construction = construction.unwrap_or_default();
    let lent = loans.lending().iter().fold(0.0, |sum, it| sum + it.used);
    let crews: i64 = loans.crews(tick).iter().map(|it| it.used).sum();
    let extra = escalation(crews as f64 / ALL_CREWS as f64);
    let extra = if extra > 0.0 {
        format!(" · costs +{}%", whole(extra * 100.0))
    } else {
        String::new()
    };
    rows.push(Row::new(
        "Development pipeline",
        format!(
            "{} projects · {} construction loans · {crews}/{ALL_CREWS} crews{extra}",
            construction.projects.len(),
            money(lent)
        ),
    ));
    rows.push(Row::new(
        "Projects stopped",
        format!(
            "{} waiting for contractors · {} refused by lenders · {} short of equity · {} completed",
            construction.deferred_for_contractors,
            construction.refused_financing,
            construction.refused_equity,
            construction.completed
        ),
    ));
    rows.push(Row::new(
        "Property transfers",
        format!(
            "{} · {} traded · {} transfer tax",
            ledger.transfers,
            money(ledger.transfer_volume as f64 / 100.0),
            money(ledger.transfer_taxes as f64 / 100.0)
        ),
    ));
    rows
}

/// Who had a home at some time, to compare with later.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub tick: u64,
    housed: f64,
    unplaced: f64,
    /// None if nobody has a home.
    burdened_share: Option<f64>,
    /// How many of each band are housed and how many are not.
    bands: [(f64, f64); 3],
}

impl Sample {
    pub fn of(city: &City) -> Self {
        let report = city.residents().report();
        let mut bands = [(0.0, 0.0); 3];
        for band in &report.by_band {
            bands[band.band as usize] = (band.housed_residents, band.unplaced_residents);
        }
        Self {
            tick: city.tick,
            housed: report.housed_residents,
            unplaced: report.unplaced_residents,
            burdened_share: (report.housed_residents > 0.0)
                .then(|| report.cost_burdened_residents / report.housed_residents),
            bands,
        }
    }

    /// What changed until `now`.
    pub fn changes_html(&self, now: &Self) -> String {
        let bands: String = BANDS
            .iter()
            .map(|&band| {
                let name = capitalized(band_name(band));
                let (before, after) = (self.bands[band as usize], now.bands[band as usize]);
                change_html(&format!("{name} income housed"), before.0, after.0)
                    + &change_html(&format!("{name} income unplaced"), before.1, after.1)
            })
            .collect();
        format!(
            "<p>Baseline tick {} → Current tick {} (change)</p>
    <p>Source: Housing Relocation placements. Counts are residents; cost burden share is among housed residents. pp = percentage points.</p>
    {}
    {}
    {}
    {bands}",
            self.tick,
            now.tick,
            change_html("Housed residents", self.housed, now.housed),
            change_html("Unplaced residents", self.unplaced, now.unplaced),
            share_change_html(self.burdened_share, now.burdened_share)
        )
    }
}

fn change_html(label: &str, from: f64, to: f64) -> String {
    let change = signed(to - from);
    comparison_html(label, &fixed(from, 1), &fixed(to, 1), &change)
}

fn share_change_html(from: Option<f64>, to: Option<f64>) -> String {
    let unavailable = || "Unavailable".to_owned();
    let share =
        |value: Option<f64>| value.map_or_else(unavailable, |it| fixed(it * 100.0, 1) + "%");
    let change = from.zip(to);
    let change = change.map_or_else(unavailable, |(from, to)| {
        signed((to - from) * 100.0) + " pp"
    });
    comparison_html("Cost burden share", &share(from), &share(to), &change)
}

fn comparison_html(label: &str, from: &str, to: &str, change: &str) -> String {
    format!(
        r#"<div class="economy-row"><span>{label}</span><strong>{from} → {to} ({change})</strong></div>"#
    )
}

fn signed(change: f64) -> String {
    if change.abs() < 0.05 {
        "0.0".to_owned()
    } else if change > 0.0 {
        format!("+{}", fixed(change, 1))
    } else {
        fixed(change, 1)
    }
}
