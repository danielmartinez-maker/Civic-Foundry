//! What the city emits, and what it can do about it.

use prism_city::carbon::{
    AgreementRefusal, LEAST_RESIDENTS, LEAST_STAY, POWER_PRICE, PRICE, TARGET, clean_power_cost,
};
use prism_city::city::City;

use super::budget::plural;
use super::elections::months;
use super::rows::{money, percent};
use crate::numbers::{fixed, grouped, whole};

/// Power is counted so many times in a month.
const ROUNDS: u8 = 5;

fn tonnes(value: f64) -> String {
    format!("{} t", grouped(value, 0, 0))
}

/// Where emissions come from.
pub fn footprint(city: &City) -> String {
    let Some(month) = city.carbon().last_month() else {
        return "The city measures its emissions once a month.".to_owned();
    };
    let sum = format!(
        "Last month the city emitted {} of carbon dioxide: {} from power stations and {} from driving.",
        tonnes(month.total()),
        tonnes(month.power),
        tonnes(month.driving)
    );
    let sum = if month.heating > 0.0 {
        format!("{sum} Heating plants add {}.", tonnes(month.heating))
    } else {
        sum
    };
    let own = city.own_clean_power();
    let sum = if own > 0.0 {
        let share = percent(own / city.supply().power.served);
        format!("{sum} Now {share} of the power is from the city's wind and sun.")
    } else {
        sum
    };
    let residents = city.population();
    if residents <= 0.0 {
        return sum;
    }
    let each = fixed(month.total() / residents, 2);
    format!("{sum} That is {each} t for each resident.")
}

/// How full batteries are, and what they could do. Empty without wind and sun.
pub fn batteries(city: &City) -> String {
    let storage = city.storage();
    let lost = if storage.wasted >= 1.0 && city.carbon().sells_power() {
        format!(
            " Now the region buys {} units of power from wind and sun that nobody needs or stores.",
            whole(storage.wasted)
        )
    } else if storage.wasted >= 1.0 {
        format!(
            " Now {} units of power from wind and sun are lost, as nobody needs or stores them.",
            whole(storage.wasted)
        )
    } else {
        String::new()
    };
    if storage.batteries == 0 {
        return if lost.is_empty() {
            lost
        } else {
            format!("There are no batteries.{lost} The Inspector offers a battery for each park.")
        };
    }
    let gives = if storage.given >= 1.0 {
        format!(" They give {} units now.", whole(storage.given))
    } else {
        String::new()
    };
    format!(
        "{} with {} of {} units of power.{gives}{lost}",
        plural(storage.batteries, "battery", "batteries"),
        whole(storage.stored),
        whole(storage.size)
    )
}

/// What the region pays for power that is left.
pub fn power_sales(city: &City) -> String {
    let price = money(POWER_PRICE * f64::from(ROUNDS));
    if !city.carbon().sells_power() {
        return format!(
            "The region would buy power from wind and sun that nobody needs or stores here, for {price} a month for each unit."
        );
    }
    format!(
        "The region pays {price} a month for each unit that is left. It owes the city {} so far, and paid {} in the last settlement.",
        money(city.carbon().power_owed()),
        money(city.last_settlement().power_revenue)
    )
}

/// What clean power costs at the present demand.
pub fn clean_power(city: &City) -> String {
    let share = city.carbon().clean_share();
    // Wind parks and solar parks of the city are clean already.
    let served = city.supply().power.served;
    let own = city.own_clean_power();
    let dirty = f64::max(0.0, served - own);
    let cost = |share| money(clean_power_cost(dirty, share));
    if served <= 0.0 {
        return "No power is being supplied. There is no additional clean-power cost.".to_owned();
    }
    if dirty <= 0.0 {
        return "All supplied power is from the city's wind and sun. No additional clean power is needed.".to_owned();
    }
    if own > 0.0 {
        let total = (own + dirty * share) / served;
        return format!(
            "{} of supplied power is clean, including city generation. The city buys {} of the remaining power as clean power, for about {} more each month.",
            percent(total),
            percent(share),
            cost(share)
        );
    }
    if share == 0.0 {
        return format!(
            "All power is from the usual fuel. A quarter of clean power would cost about {} more each month, and all of it {}.",
            cost(0.25),
            cost(1.0)
        );
    }
    format!(
        "{} of the power is clean, for about {} more each month. The larger the share, the more each unit costs.",
        percent(share),
        cost(share)
    )
}

/// What the agreement asks for, and what came of it.
pub fn agreement(city: &City) -> String {
    let carbon = city.carbon();
    let rules = format!(
        "The region allows {} t for each resident in a month. It pays {} for each tonne below that, and the city pays as much for each tonne above.",
        fixed(TARGET, 1),
        money(PRICE)
    );
    if carbon.is_in_agreement() {
        let last = city.last_settlement();
        let result = if last.climate_revenue > 0.0 {
            format!(
                "The region paid {} in the last settlement.",
                money(last.climate_revenue)
            )
        } else if last.climate_charge > 0.0 {
            format!(
                "The city paid {} in the last settlement.",
                money(last.climate_charge)
            )
        } else {
            "Nothing was paid yet.".to_owned()
        };
        return format!("The city is in the climate agreement. {rules} {result}");
    }
    let stay = months(LEAST_STAY);
    let start = format!("The city can join a climate agreement, for {stay} at least. {rules}");
    let Some(month) = carbon.last_month() else {
        return start;
    };
    let payment = month.payment(city.population());
    if payment >= 0.0 {
        format!("{start} Last month it would have got {}.", money(payment))
    } else {
        format!("{start} Last month it would have paid {}.", money(-payment))
    }
}

pub fn why_not(refusal: AgreementRefusal) -> String {
    match refusal {
        AgreementRefusal::TooSmall => {
            format!("The agreement is for cities with {LEAST_RESIDENTS} residents or more.")
        }
        AgreementRefusal::Joined => "The city is in the agreement already.".to_owned(),
        AgreementRefusal::NotJoined => "The city is not in the agreement.".to_owned(),
        AgreementRefusal::TooEarly(left) => {
            format!("The city can leave the agreement in {}.", months(left))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after_a_month(city: &mut City) {
        for _ in 0..50 {
            city.step().unwrap();
        }
    }

    #[test]
    fn players_see_where_emissions_come_from() {
        let mut city = City::starter().ok().unwrap();
        assert_eq!(
            footprint(&city),
            "The city measures its emissions once a month."
        );
        after_a_month(&mut city);
        // Nobody lives there, so there is no share for each.
        assert!(footprint(&city).ends_with("0 t from driving."));
        let mut city = City::living().ok().unwrap();
        after_a_month(&mut city);
        let text = footprint(&city);
        assert!(text.contains("269 t from power stations"), "{text}");
        assert!(text.ends_with("t for each resident."), "{text}");
        assert!(clean_power(&city).contains("$168 more each month, and all of it $2,688"));
        city.set_clean_power(0.5).unwrap();
        assert!(clean_power(&city).starts_with("50% of the power is clean, for about $672 more"));
        after_a_month(&mut city);
        assert!(footprint(&city).contains("134 t from power stations"));
    }

    #[test]
    fn players_read_what_the_region_pays_for_power() {
        let mut city = City::living().ok().unwrap();
        assert!(power_sales(&city).starts_with("The region would buy"));
        city.sell_power(true);
        let text = power_sales(&city);
        assert!(text.contains("It owes the city $0 so far"), "{text}");
    }

    #[test]
    fn players_know_what_the_agreement_brings() {
        let mut city = City::living().ok().unwrap();
        assert!(agreement(&city).starts_with("The city can join a climate agreement, for 12 months at least. The region allows 1.5 t for each resident"));
        after_a_month(&mut city);
        let before = agreement(&city);
        assert!(before.contains("Last month it would have"), "{before}");
        city.join_climate_agreement().unwrap();
        assert!(agreement(&city).ends_with("Nothing was paid yet."));
        after_a_month(&mut city);
        let dirty = agreement(&city);
        assert!(dirty.contains("The city paid $"), "{dirty}");
        city.set_clean_power(1.0).unwrap();
        after_a_month(&mut city);
        let clean = agreement(&city);
        assert!(clean.contains("The region paid $"), "{clean}");
        let refusal = city.leave_climate_agreement().unwrap_err();
        assert_eq!(
            why_not(refusal),
            "The city can leave the agreement in 10 months."
        );
    }
}

#[cfg(test)]
mod dec26_audit {
    use super::*;
    use prism_city::{renewables::Source, utilities::UtilityKind};
    #[test]
    fn all_renewable_power_is_not_conventional() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..50 {
            city.step().unwrap();
        }
        city.treasury.credit(1e6, "test".into());
        let all: Vec<_> = city
            .utilities()
            .of_kind(UtilityKind::Power)
            .into_iter()
            .map(|s| s.cell)
            .collect();
        assert_eq!(city.own_clean_power(), 0.0);
        for cell in all {
            city.change_source(cell, Source::Wind).unwrap();
        }
        for _ in 0..50 {
            city.step().unwrap();
        }
        assert!(city.own_clean_power() > 0.0);
        assert!(footprint(&city).contains("100%"));
        assert!(clean_power(&city).contains("All supplied power is from the city's wind and sun"));
        city.set_clean_power(0.25).unwrap();
        assert!(clean_power(&city).contains("All supplied power is from the city's wind and sun"));
    }
}
