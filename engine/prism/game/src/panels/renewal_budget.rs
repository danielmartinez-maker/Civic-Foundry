//! What the city spends by itself on worn buildings, vehicles and parks.

use prism_city::city::City;

use super::rows::money;

fn things(count: usize) -> String {
    match count {
        1 => "1 building or fleet".to_owned(),
        _ => format!("{count} buildings and fleets"),
    }
}

fn renewed(count: u32) -> String {
    match count {
        1 => "1 building, fleet or park".to_owned(),
        _ => format!("{count} buildings, fleets and parks"),
    }
}

/// What worn parks would cost, if there are any.
fn parks(city: &City, monthly: f64) -> String {
    let worn = city.worn_parks();
    let costs = money(worn.iter().map(|it| it.cost).sum());
    let count = match worn.len() {
        0 => return String::new(),
        1 => "1 park is".to_owned(),
        many => format!("{many} parks are"),
    };
    let dear = if worn.iter().any(|it| it.cost > monthly) {
        " Some cost more than the budget of a month."
    } else {
        ""
    };
    format!(" {count} worn, and renewal would cost {costs}.{dear}")
}

pub fn status(city: &City) -> String {
    let worn = city.worn_services();
    let costs: f64 = worn.iter().map(|it| it.cost).sum();
    let waiting = if worn.is_empty() {
        "No building or fleet of a service is worn enough to be renewed.".to_owned()
    } else {
        let verb = if worn.len() == 1 { "is" } else { "are" };
        format!(
            "{} of services {verb} worn. To renew all costs {}.",
            things(worn.len()),
            money(costs)
        )
    };
    let budget = city.renewal_budget();
    if budget.monthly() == 0 {
        let parks = parks(city, f64::INFINITY);
        return format!("The city renews nothing by itself. {waiting}{parks}");
    }
    let last = if budget.renewed() == 0 {
        "Nothing was renewed last month.".to_owned()
    } else {
        format!(
            "Last month, {} went into {}.",
            money(budget.spent()),
            renewed(budget.renewed())
        )
    };
    let monthly = f64::from(budget.monthly());
    let too_dear = worn.iter().filter(|it| it.cost > monthly).count();
    let dear = if too_dear == 0 {
        String::new()
    } else {
        let verb = if too_dear == 1 { "costs" } else { "cost" };
        format!(
            " {} {verb} more than the budget of a month, so you have to pay for that yourself in the Inspector.",
            things(too_dear)
        )
    };
    format!("{last} {waiting}{dear}{}", parks(city, monthly))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_is_worn_and_what_was_done() {
        let mut save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        for facility in save["civicInstitutions"]["facilities"]
            .as_array_mut()
            .unwrap()
        {
            facility["condition"] = 40.into();
        }
        let mut city = City::load(save.to_string().as_bytes()).ok().unwrap();
        let text = status(&city);
        assert!(
            text.starts_with("The city renews nothing by itself."),
            "{text}"
        );
        assert!(text.contains("of services are worn"), "{text}");
        city.set_renewal_budget(2_000).ok().unwrap();
        let text = status(&city);
        assert!(
            text.starts_with("Nothing was renewed last month."),
            "{text}"
        );
        assert!(text.contains("more than the budget of a month"), "{text}");
        city.set_renewal_budget(50_000).ok().unwrap();
        while city.renewal_budget().renewed() == 0 {
            assert!(city.tick < 300, "a month has passed");
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.starts_with("Last month, $"), "{text}");
    }
}
