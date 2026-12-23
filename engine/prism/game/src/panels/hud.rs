//! What the bar at the top and the City board show, from `Hud.ts`.

use prism_city::city::City;
use prism_city::utilities::WATER_CAPACITY;
use prism_domain::compat::city_save::{SavedCallStatus, SavedDuty};
use prism_domain::js_math::round;
use prism_domain::obstructions::ObstructionKind;
use prism_world::js_math::clamp01;

use super::rows::percent;
use crate::numbers::{fixed, grouped, whole};

const NONE_YET: &str = "—";

/// What the page has to change. Names are those that the page gives its elements.
#[derive(Clone, Debug, PartialEq)]
pub struct Hud {
    /// Text by `data-hud`.
    pub values: Vec<(&'static str, String)>,
    /// How full bars are, by `data-meter` or `data-demand`, from 0 to 1.
    pub levels: Vec<(&'static str, String)>,
    /// Whether the city earns at least what it spends.
    pub is_rising: bool,
}

fn rounded(value: f64) -> String {
    grouped(round(value), 0, 0)
}

/// Ticks, or a dash if there is nothing to measure.
fn ticks(value: f64) -> String {
    if value > 0.0 {
        fixed(value, 1) + " ticks"
    } else {
        NONE_YET.to_owned()
    }
}

/// Water made of what the waterworks are built for, and where they take it from.
fn waterworks(city: &City) -> [String; 2] {
    let Some(works) = city.waterworks() else {
        return ["Awaiting first pass"; 2].map(str::to_owned);
    };
    let rated = (works.count as u64 * WATER_CAPACITY) as f64;
    [
        format!(
            "{} / {} units",
            grouped(works.production as f64, 0, 3),
            grouped(rated, 0, 3)
        ),
        format!(
            "{} mapped · {} legacy-rated · {} offline",
            works.at_water, works.as_rated, works.offline
        ),
    ]
}

/// Staff that work at services, of those needed.
fn staff(city: &City) -> String {
    let services = || city.services().list().iter();
    let needed: u64 = services()
        .map(|it| u64::from(it.definition.required_staff))
        .sum();
    if needed == 0 {
        return NONE_YET.to_owned();
    }
    let staff: u64 = services().map(|it| it.upkeep.staff).sum();
    format!("{staff} of {needed}")
}

fn patients(city: &City) -> String {
    let patients = city.services().patients();
    let (waiting, wait) = (patients.waiting(), patients.recent_wait());
    if waiting == 0 && wait < 1.0 {
        return "0".to_owned();
    }
    format!("{waiting} · {}-tick wait", whole(wait))
}

impl Hud {
    pub fn of(city: &City) -> Self {
        let tick = city.tick;
        let conditions = city.conditions();
        let demand = conditions.demand;
        let balance = conditions.settlement.net_recurring_balance;
        let waste = conditions.waste;
        let supply = city.supply();
        let economy = city.economy().report(tick);
        let jobs = city.economy().employment();
        let cars = city.traffic_report();
        let travel = city.travel_report();
        let field = city.field_services();
        let vehicles = field.responders().list().iter();
        let vehicles = vehicles.filter(|it| it.duty != SavedDuty::Unavailable);
        let calls = field.calls().open().into_iter();
        let calls = calls.filter(|it| it.status == SavedCallStatus::Waiting);
        let crashes = city.obstructions().active(tick);
        let crashes = crashes.filter(|it| it.kind == ObstructionKind::Crash);
        let [water_made, water_sources] = waterworks(city);
        let sign = if balance >= 0.0 { "+" } else { "−" };
        let level = |value: f64| {
            fixed(
                if value.is_finite() {
                    clamp01(value)
                } else {
                    0.0
                },
                3,
            )
        };
        Self {
            values: vec![
                ("tick", grouped(tick as f64, 0, 0)),
                ("treasury", format!("${}", rounded(city.treasury.balance()))),
                ("population", rounded(city.population())),
                (
                    "demand",
                    [demand.residential, demand.commercial, demand.industrial]
                        .map(|share| fixed(share, 2))
                        .join(" / "),
                ),
                (
                    "jobs",
                    format!(
                        "{}/{} · {} unemp.",
                        jobs.employed,
                        jobs.total_jobs,
                        percent(jobs.unemployment_rate)
                    ),
                ),
                ("power", percent(supply.power.service_ratio)),
                ("water", percent(supply.water.service_ratio)),
                ("water-source-output", water_made),
                ("water-source-count", water_sources),
                (
                    "garbage",
                    format!(
                        "{} · {} backlog",
                        percent(waste.service_ratio),
                        fixed(waste.backlog, 0)
                    ),
                ),
                ("net", format!("{sign}${}", rounded(balance.abs()))),
                ("vehicles", cars.active_vehicle_count.to_string()),
                ("congestion", percent(cars.congestion_index)),
                ("crashes", crashes.count().to_string()),
                ("parking", percent(city.parking().occupancy())),
                ("access", percent(cars.job_accessibility)),
                ("commute", ticks(cars.average_commute_ticks)),
                ("service", percent(conditions.service_quality.homes)),
                ("education", percent(city.schooling().quality)),
                ("service-fleet", vehicles.count().to_string()),
                ("service-jobs", calls.count().to_string()),
                ("civic-staff", staff(city)),
                ("patients", patients(city)),
                (
                    "transit-share",
                    format!(
                        "{} · car {}",
                        percent(travel.transit_mode_share),
                        percent(travel.car_mode_share)
                    ),
                ),
                ("person-access", percent(travel.person_accessibility)),
                ("ridership", rounded(travel.ridership)),
                ("transit-wait", ticks(travel.mean_wait_ticks)),
                ("transit-reliability", percent(travel.reliability)),
                ("transit-crowding", percent(travel.crowding)),
                (
                    "firms",
                    format!(
                        "{} · {} distressed",
                        economy.active_firms, economy.distressed_firms
                    ),
                ),
                ("shortage", percent(economy.shortage_rate)),
                ("freight", fixed(economy.freight_volume_in_transit, 1)),
                (
                    "trade",
                    [economy.cumulative_imports, economy.cumulative_exports]
                        .map(|volume| fixed(volume, 0))
                        .join(" / "),
                ),
            ],
            levels: vec![
                ("power", level(supply.power.service_ratio)),
                ("water", level(supply.water.service_ratio)),
                ("garbage", level(waste.service_ratio)),
                ("residential", level(demand.residential)),
                ("commercial", level(demand.commercial)),
                ("industrial", level(demand.industrial)),
            ],
            is_rising: balance >= 0.0,
        }
    }

    /// One per line: names and what they show, bars after the values, then whether the
    /// balance goes up or down.
    pub fn lines(&self) -> String {
        let shown = self.values.iter().chain(&self.levels);
        let lines = shown.map(|(name, value)| format!("{name}\t{value}\n"));
        let trend = if self.is_rising { "up" } else { "down" };
        lines.collect::<String>() + "trend\t" + trend
    }
}
