//! The flu, and vaccinations against it.

use prism_city::city::City;
use prism_city::flu::{
    AGREEMENT_PRICE, CLOSES_AT, CLOSES_EARLY_AT, COST_PER_DOSE, EARLY_NOTICE, FIRST_WITH_WARNING,
    LABORATORY_PRICE, NOTICE, Outbreak, SOLD_TO_FEWER, WARNING, is_season,
};
use prism_domain::flu::Distance;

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

/// What the rule against the flu does.
pub fn distance(city: &City) -> String {
    let from = percent(city.flu().closes_at());
    let what = match city.flu().distance() {
        Distance::None => {
            return format!(
                "The city can close schools while {from} of the residents or more have the flu. Fewer catch it, but pupils learn half as much, and some parents miss work."
            );
        }
        Distance::Schools => "Schools close",
        Distance::SchoolsAndWork => "Schools close and firms send people home",
    };
    if city.closed_by_flu() == Distance::None {
        return format!("{what} once {from} of the residents have the flu. Now all is open.");
    }
    format!(
        "In force now, as many have the flu. Pupils learn at home, half as much, and {} of the work is not done.",
        percent(city.work_lost_by_distance())
    )
}

/// What the rule for shops and parks does.
pub fn guests(city: &City) -> String {
    let less = percent(1.0 - SOLD_TO_FEWER);
    if city.has_few_guests() {
        return format!(
            "In force now, as many have the flu. Shops sell {less} less, and parks are worth half."
        );
    }
    let what = if city.flu().allows_fewer_guests() {
        "Few people may be in shops, and playgrounds and courts close,"
    } else {
        "The city can let fewer people into shops, and close playgrounds and courts,"
    };
    format!(
        "{what} while {} of the residents or more have the flu. Shops then sell {less} less, and parks are worth half to people.",
        percent(city.flu().closes_at())
    )
}

/// What the laboratory does and costs.
pub fn laboratory(city: &City) -> String {
    let price = money(LABORATORY_PRICE);
    let early = percent(CLOSES_EARLY_AT);
    if city.flu().has_laboratory() {
        return format!(
            "People hear of the flu {} before it comes. Schools and firms can close from {early} ill residents on, and clinics vaccinate faster. It costs {price} a month.",
            ticks(EARLY_NOTICE)
        );
    }
    format!(
        "A laboratory looks for the flu in sewage and clinics, for {price} a month. People hear of it {} earlier, and things can close at {early} ill residents instead of {}.",
        ticks(EARLY_NOTICE - NOTICE),
        percent(CLOSES_AT)
    )
}

/// What the cities of the region do for each other, and what it costs.
pub fn agreement(city: &City) -> String {
    let (price, earlier) = (money(AGREEMENT_PRICE), ticks(WARNING));
    let fewer = percent(1.0 - FIRST_WITH_WARNING);
    if city.flu().has_agreement() {
        return format!(
            "The cities of the region warn each other, for {price} a month. People know of the flu {earlier} earlier, and it reaches {fewer} fewer buildings at first."
        );
    }
    format!(
        "For {price} a month, the cities of the region would warn each other. People would know of the flu {earlier} earlier, and it would reach {fewer} fewer buildings at first."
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
    fn players_read_what_closes_and_when() {
        let mut city = City::living().ok().unwrap();
        assert!(distance(&city).starts_with("The city can close schools while 2%"));
        city.keep_distance(Distance::SchoolsAndWork);
        assert!(distance(&city).ends_with("Now all is open."));
        assert!(guests(&city).starts_with("The city can let"));
        city.limit_guests(true);
        assert!(guests(&city).contains("while 2% of the residents"));
        while city.closed_by_flu() == Distance::None {
            city.step().ok().unwrap();
            assert!(city.tick < 5_000, "it never came");
        }
        assert!(guests(&city).starts_with("In force now") && guests(&city).contains("25% less"));
        let text = distance(&city);
        assert!(
            text.starts_with("In force now") && text.contains("% of the work"),
            "{text}"
        );
        assert!(crate::panels::attendance::at_school(&city).starts_with("Closed"));
    }

    #[test]
    fn players_read_what_the_laboratory_does() {
        let mut city = City::living().ok().unwrap();
        let text = laboratory(&city);
        assert!(
            text.contains("$800 a month") && text.contains("60 ticks earlier"),
            "{text}"
        );
        assert!(distance(&city).contains("while 2%"));
        city.run_laboratory(true);
        assert!(laboratory(&city).starts_with("People hear of the flu 180 ticks before"));
        assert!(distance(&city).contains("while 1%"));
    }

    #[test]
    fn players_read_what_cities_do_for_each_other() {
        let mut city = City::living().ok().unwrap();
        let text = agreement(&city);
        assert!(
            text.contains("would warn each other") && text.contains("60% fewer"),
            "{text}"
        );
        city.warn_each_other(true);
        assert!(agreement(&city).starts_with("The cities of the region warn each other, for $300"));
    }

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
        let homes = city.households().housed().keys();
        let mut lines = homes.filter_map(|it| at_home(city.flu().at(it.address.cell)));
        assert!(lines.any(|line| line.starts_with("Flu: ")));
        assert_eq!(at_home(Outbreak::default()), None);
        city.offer_vaccinations(true);
        assert!(vaccinations(&city).starts_with("Vaccinations go on until spring."));
    }
}
