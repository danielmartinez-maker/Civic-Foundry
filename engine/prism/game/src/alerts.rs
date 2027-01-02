//! What the game tells players by itself.

use prism_city::city::City;
use prism_city::obstructions::Severity;
use prism_city::tolls::{BUSY, QUIET, factor};
use prism_city::utilities::UtilityKind;
use prism_domain::compat::city_save::SavedCallStatus;
use prism_domain::obstructions::ObstructionKind;

use crate::numbers::{dollars, fixed, plain, whole};
use crate::overlays::Layer;
use crate::panels::rows::money;
use crate::panels::weather::heat_wave;
use crate::panels::{
    air, appeals, casualties, drought, earthquakes, elections, floods, flu, grants, oversight,
    petitions, protests, reconstruction, referendum, rescue, shortages, slumps, storms, stress,
};

/// Trouble that players should know about. The page tells of each once, until it is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    pub name: &'static str,
    pub text: String,
    pub remedy: Remedy,
}

/// Where players can do something about it, or see more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remedy {
    /// A panel, and the part of it if it is not at the top.
    Panel(&'static str, Option<&'static str>),
    Layer(Layer, &'static str),
    Place(usize),
    /// A transit line, by the number in its name.
    Line(u64),
    /// A land-parcel layer, by the value of its choice in Map layers.
    Parcels(&'static str),
}

fn percent(share: f64) -> String {
    whole(share * 100.0) + "%"
}

/// All trouble there is now, the most urgent first.
pub fn alerts(city: &City) -> Vec<Alert> {
    let mut alerts = Vec::new();
    let mut tell = |is_so: bool, name, remedy, text: String| {
        if is_so {
            alerts.push(Alert { name, text, remedy });
        }
    };
    let conditions = city.conditions();
    let travel = city.travel_report();

    let unpaid = conditions.settlement.unpaid_debt_service;
    tell(
        unpaid > 0.0,
        "missed-debt-service",
        Remedy::Panel("budget", Some("bond-status")),
        format!(
            "The city could not pay {} to its lenders. The debt grows until it does.",
            money(unpaid)
        ),
    );
    let news = rescue::news(city);
    let remedy = Remedy::Panel("budget", Some("rescue"));
    tell(
        news.is_some(),
        "emergency",
        remedy,
        news.unwrap_or_default(),
    );
    tell(
        city.is_watched(),
        "election-lost",
        Remedy::Panel("city", Some("opinion")),
        if city
            .elections()
            .results()
            .last()
            .is_some_and(|it| it.open_seat)
        {
            "A challenger won the open seat. The City panel shows the council's current borrowing and tax limits.".to_owned()
        } else {
            "The mayor lost the election. Until the next one, the council allows no new bonds and no higher taxes. The City panel shows what residents want, and lets you ask them to allow it.".to_owned()
        },
    );
    let news = elections::news(city);
    let remedy = Remedy::Panel("city", Some("opinion"));
    tell(news.is_some(), "opponent", remedy, news.unwrap_or_default());
    let news = referendum::news(city);
    let remedy = Remedy::Panel("city", Some("referendum"));
    tell(
        news.is_some(),
        "referendum",
        remedy,
        news.unwrap_or_default(),
    );
    let name = if city.heat_wave().is_some() {
        "heat-wave"
    } else {
        "heat-wave-forecast"
    };
    let heat = heat_wave(city);
    let remedy = Remedy::Panel("city", Some("weather"));
    tell(heat.is_some(), name, remedy, heat.unwrap_or_default());
    let name = if city.drought().is_some() {
        "drought"
    } else {
        "drought-forecast"
    };
    let news = drought::news(city);
    let remedy = Remedy::Panel("city", Some("drought"));
    tell(news.is_some(), name, remedy, news.unwrap_or_default());
    let name = if city.storm().is_some() {
        "storm"
    } else {
        "storm-forecast"
    };
    let news = storms::news(city);
    let remedy = Remedy::Panel("city", Some("storms"));
    tell(news.is_some(), name, remedy, news.unwrap_or_default());
    let name = if city.slump().is_some() {
        "slump"
    } else {
        "slump-forecast"
    };
    let news = slumps::news(city);
    let remedy = Remedy::Panel("economy", None);
    tell(news.is_some(), name, remedy, news.unwrap_or_default());
    let name = if city.shortage().is_some() {
        "shortage"
    } else {
        "shortage-forecast"
    };
    let news = shortages::news(city);
    let remedy = Remedy::Panel("economy", None);
    tell(news.is_some(), name, remedy, news.unwrap_or_default());
    let news = air::news(city);
    let remedy = Remedy::Panel("city", Some("air"));
    tell(news.is_some(), "bad-air", remedy, news.unwrap_or_default());
    let news = earthquakes::news(city);
    let remedy = Remedy::Panel("city", Some("earthquakes"));
    tell(
        news.is_some(),
        "earthquake",
        remedy,
        news.unwrap_or_default(),
    );
    let name = if city.flood().is_some() {
        "flood"
    } else {
        "flood-forecast"
    };
    let news = floods::news(city);
    let remedy = Remedy::Panel("city", Some("floods"));
    tell(news.is_some(), name, remedy, news.unwrap_or_default());
    if let Some((section, text)) = casualties::news(city) {
        let remedy = Remedy::Panel("city", Some(section));
        tell(true, "people-hurt", remedy, text);
    }
    let damage = reconstruction::alert(city);
    let remedy = Remedy::Panel("city", Some("rebuilding"));
    tell(
        damage.is_some(),
        "flood-damage",
        remedy,
        damage.unwrap_or_default(),
    );
    if let Some((cell, text)) = storms::blocked(city) {
        tell(true, "fallen-trees", Remedy::Place(cell), text);
    }
    let name = if city.coming_flu().is_some() {
        "flu-forecast"
    } else {
        "flu"
    };
    let news = flu::news(city);
    let remedy = Remedy::Panel("city", Some("flu"));
    tell(news.is_some(), name, remedy, news.unwrap_or_default());
    let broken = |kind| {
        let all = city.utilities().list().iter();
        let broken = all.filter(|it| it.kind == kind && it.health.is_broken());
        broken.map(|it| it.cell).collect::<Vec<_>>()
    };
    let failures = [
        ("power-breakdown", UtilityKind::Power),
        ("water-breakdown", UtilityKind::Water),
    ];
    for (name, kind) in failures {
        let cells = broken(kind);
        // Players can only help those that are not under water.
        let dry = cells.iter().find(|&&it| !city.is_flooded(it));
        let Some(&first) = dry.or(cells.first()) else {
            continue;
        };
        let count = cells.len();
        let plural = if count == 1 { "" } else { "s" };
        let what = if dry.is_some() {
            "broken down. Click it on the map to hire a faster crew."
        } else {
            "stopped under water. Crews begin once the water is gone."
        };
        let text = format!("{count} {}{plural} {what}", kind.label());
        tell(true, name, Remedy::Place(first), text);
    }
    let calls = city.field_services().calls().open().into_iter();
    let waiting = calls.filter(|it| it.status == SavedCallStatus::Waiting);
    let waiting = waiting.count();
    let plural = if waiting == 1 { "" } else { "s" };
    tell(
        waiting > 0,
        "waiting-jobs",
        Remedy::Layer(Layer::Service, "quality"),
        format!("{waiting} public-service call{plural} waiting for dispatch."),
    );
    let pupils = city.schooling().without_seat;
    tell(
        pupils > 0.0,
        "school-overcrowding",
        Remedy::Layer(Layer::Service, "education"),
        format!("{} students lack effective school seats.", plain(pupils)),
    );
    let funerals = city.funerals();
    let dead = funerals.waiting();
    let (people, wait) = if dead == 1 {
        ("person", "waits")
    } else {
        ("people", "wait")
    };
    let advice = if funerals.list().any(|it| !it.1.is_full()) {
        "Build another cemetery or crematorium, or shorten the ways there."
    } else {
        "Build a cemetery or a crematorium."
    };
    tell(
        dead > 0,
        "funerals",
        Remedy::Panel("housing", None),
        format!(
            "{dead} {people} who died {wait} for a funeral, and their neighbors fall ill. {advice}"
        ),
    );
    let quality = conditions.service_quality.homes;
    tell(
        quality < 0.55,
        "service-quality",
        Remedy::Layer(Layer::Service, "quality"),
        format!(
            "Service quality is {}; inspect the service overlay for the weakest department.",
            percent(quality)
        ),
    );
    let backlog = conditions.waste.backlog;
    tell(
        backlog > 25.0,
        "waste-backlog",
        Remedy::Layer(Layer::Service, "garbage"),
        format!(
            "Waste backlog is {}; add collection/processing capacity or improve access.",
            fixed(backlog, 0)
        ),
    );
    tell(
        travel.crowding > 0.9,
        "transit-crowding",
        Remedy::Layer(Layer::Transit, "crowding"),
        format!(
            "Transit crowding is {}; increase fleet or reduce headways.",
            percent(travel.crowding)
        ),
    );
    let lines = city.transit().lines();
    let missing = lines.values().map(|line| line.schedule.unit_shortfall);
    let missing: u64 = missing.sum();
    tell(
        missing > 0,
        "transit-fleet-short",
        Remedy::Panel("transit", None),
        format!(
            "Transit lines are {missing} vehicles short: the contract operator is full, so build a bus depot or rail yard."
        ),
    );
    tell(
        !lines.is_empty() && travel.reliability < 0.6,
        "transit-reliability",
        Remedy::Layer(Layer::Transit, "reliability"),
        format!(
            "Transit reliability is {}; inspect delayed lines and road congestion.",
            percent(travel.reliability)
        ),
    );
    let news = grants::news(city);
    let remedy = Remedy::Panel("city", Some("grants"));
    tell(
        news.is_some(),
        "grant-offer",
        remedy,
        news.unwrap_or_default(),
    );
    let news = oversight::news(city);
    let remedy = Remedy::Panel("city", Some("oversight"));
    tell(news.is_some(), "scandal", remedy, news.unwrap_or_default());
    let news = protests::news(city);
    let remedy = Remedy::Panel("city", Some("protests"));
    tell(news.is_some(), "protest", remedy, news.unwrap_or_default());
    let news = petitions::news(city);
    let remedy = Remedy::Panel("city", Some("petitions"));
    tell(news.is_some(), "petition", remedy, news.unwrap_or_default());
    let news = appeals::news(city);
    let remedy = Remedy::Panel("economy", Some("appeals"));
    tell(news.is_some(), "appeal", remedy, news.unwrap_or_default());
    let news = stress::news(city);
    let remedy = Remedy::Panel("housing", Some("stress"));
    tell(news.is_some(), "leaving", remedy, news.unwrap_or_default());
    alerts
}

/// What to say of a crash that players should know of.
pub fn crash_text(severity: Severity) -> Option<&'static str> {
    match severity {
        Severity::Minor => None,
        Severity::Major => Some("Crash: lanes blocked, responders dispatched"),
        Severity::Severe => Some("Severe crash: road closed, responders dispatched"),
    }
}

/// When the last bad crash after a tick was, and what to say of it.
pub fn crash_after(city: &City, tick: u64) -> Option<(u64, &'static str)> {
    let crashes = city.obstructions().active(city.tick);
    let bad = crashes
        .filter(|it| it.kind == ObstructionKind::Crash && it.start_tick > tick)
        .filter_map(|it| match it.id.rsplit_once(':')?.1 {
            "severe" => Some((it.start_tick, crash_text(Severity::Severe)?)),
            "major" => Some((it.start_tick, crash_text(Severity::Major)?)),
            _ => None,
        });
    let bad: Vec<_> = bad.collect();
    let last = bad.iter().map(|(start, _)| *start).max()?;
    bad.last().map(|&(_, text)| (last, text))
}

/// How much traffic there is, for those who look into the game.
pub fn traffic(city: &City) -> String {
    let traffic = city.traffic();
    format!(
        "Edges {} · active {} · completed {} · failed {}",
        traffic.streets().len(),
        traffic.trips().count(),
        traffic.finished()[0],
        traffic.finished()[1]
    )
}

/// What a toll point asks, with cents only if there are some.
pub fn toll(price: f64) -> String {
    if price.fract() == 0.0 {
        money(price)
    } else {
        dollars(price, 2)
    }
}

/// How many toll points there are, and what they bring in.
pub fn tolls(city: &City) -> String {
    let tolls = city.tolls();
    let earned = match (tolls.points().count(), city.last_settlement().toll_revenue) {
        (0, 0.0) if tolls.collected() == 0.0 => {
            return "No toll points. Place them on roads with the Toll point tool.".to_owned();
        }
        (1, revenue) => format!("1 toll point. Last settlement: {}", money(revenue)),
        (count, revenue) => format!("{count} toll points. Last settlement: {}", money(revenue)),
    };
    let since = money(tolls.collected());
    let mut text = format!(
        "{earned}. Collected since: {since}. Trucks, transit and service vehicles pass free."
    );
    if tolls.follows_traffic() {
        let rate = tolls.rate();
        text += &format!(
            " Cars pay {} on quiet streets, {} on others and {} on busy ones.",
            toll(rate * factor(0.0)),
            toll(rate * factor(QUIET)),
            toll(rate * factor(BUSY))
        );
    }
    let capped = tolls.capped_points();
    if capped > 0 {
        let label = if capped == 1 {
            "1 toll point has".to_owned()
        } else {
            format!("{capped} toll points have")
        };
        text += &format!(" {label} an individual maximum; ordinary prices are limited there.");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_what_tolls_bring_in() {
        let mut city = City::living().ok().unwrap();
        assert!(tolls(&city).starts_with("No toll points."));
        let roads = city.roads().cells().iter().enumerate();
        let roads: Vec<_> = roads.filter_map(|(cell, it)| it.map(|_| cell)).collect();
        for &cell in &roads {
            city.toggle_toll_point(cell).unwrap();
        }
        for _ in 0..200 {
            city.step().unwrap();
        }
        let revenue = city.last_settlement().toll_revenue;
        assert!(revenue > 0.0);
        let start = format!(
            "{} toll points. Last settlement: {}",
            roads.len(),
            money(revenue)
        );
        assert!(tolls(&city).starts_with(&start), "{}", tolls(&city));
        assert!(!tolls(&city).contains("quiet"));
        city.let_tolls_follow_traffic(true);
        let end = "Cars pay $1 on quiet streets, $2 on others and $4 on busy ones.";
        assert!(tolls(&city).ends_with(end), "{}", tolls(&city));
        city.set_toll_rate(1.0).unwrap();
        assert!(tolls(&city).contains("Cars pay $0.50 on quiet streets"));
        // The Inspector says what the same point asks now.
        let text = crate::inspect::cell(&city, roads[0]).text();
        assert!(
            text.contains(" with the traffic of now (Toll point tool"),
            "{text}"
        );
    }
}
