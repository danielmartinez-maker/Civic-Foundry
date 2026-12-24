//! The flu, and vaccinations against it.

use prism_city::city::City;
use prism_city::flu::{COST_PER_DOSE, Outbreak, is_season};

use super::escape;
use super::rows::{Row, money, percent, rows_html};
use super::weather::ticks;
use crate::numbers::grouped;

/// Worth a message from this share of residents on.
const MANY: f64 = 0.02;

/// What people know of the flu that is there or will come. `None` if there is nothing to
/// say.
pub fn news(city: &City) -> Option<String> {
    let sick = city.flu_report().sick;
    if sick >= MANY * city.population() && sick >= 1.0 {
        return Some(format!(
            "The flu is in the city: {} residents are ill. They need care and cannot work.",
            grouped(sick, 0, 0)
        ));
    }
    let coming = city.coming_flu()?;
    Some(format!(
        "The flu will come in {}. Vaccinations take some time to reach everyone.",
        ticks(coming - city.tick)
    ))
}

/// How those who live in a building do. `None` if none of them are ill or immune.
pub fn at_home(outbreak: Outbreak) -> Option<String> {
    (outbreak != Outbreak::default()).then(|| {
        format!(
            "Flu: {} are ill · {} are immune",
            percent(outbreak.sick),
            percent(outbreak.immune)
        )
    })
}

pub fn html(city: &City) -> String {
    let report = city.flu_report();
    let share = |count: f64| percent(count / f64::max(1.0, city.population()));
    let rows = [
        Row::new("Residents with flu", share(report.sick)),
        Row::new("Immune residents", share(report.immune)),
        Row::new("Workers who are ill", percent(report.sick_workers)),
        Row::new("Pupils who are ill", percent(report.sick_pupils)),
    ];
    let news = news(city).unwrap_or_else(|| "No flu in sight.".to_owned());
    format!(
        r#"<p class="legend" role="status">{}</p>{}"#,
        escape(&news),
        rows_html(&rows)
    )
}

/// What vaccinations do and cost.
pub fn vaccinations(city: &City) -> String {
    let dose = money(COST_PER_DOSE);
    if !city.flu().is_vaccinating() {
        return format!(
            "Clinics and hospitals can vaccinate up to 60% of those they reach, for {dose} each."
        );
    }
    let when = if is_season(city.tick) {
        "Vaccinations go on until spring."
    } else {
        "Vaccinations start in autumn."
    };
    format!(
        "{when} Each costs {dose}. Not paid yet: {}.",
        money(city.flu().owed())
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;

    #[test]
    fn players_hear_of_the_flu_before_and_while_it_is_there() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&city).contains("No flu in sight."));
        assert!(vaccinations(&city).contains("$5"));
        let has = |city: &City, name| alerts(city).iter().any(|it| it.name == name);
        while city.coming_flu().is_none() {
            assert!(!has(&city, "flu-forecast"));
            city.step().unwrap();
            assert!(city.tick < 10_000, "no flu");
        }
        assert!(html(&city).contains("The flu will come in 120 ticks"));
        assert!(has(&city, "flu-forecast"));
        while !html(&city).contains("The flu is in the city") {
            city.step().unwrap();
            assert!(city.tick < 10_000, "no flu");
        }
        assert!(has(&city, "flu") && !has(&city, "flu-forecast"));
        let homes = city.residents().housed().keys();
        let mut lines = homes.filter_map(|it| at_home(city.flu().at(it.address.cell)));
        assert!(lines.any(|line| line.starts_with("Flu: ")));
        assert_eq!(at_home(Outbreak::default()), None);
        city.offer_vaccinations(true);
        assert!(vaccinations(&city).starts_with("Vaccinations go on until spring."));
    }
}
