//! Help with the rent for households with low incomes: who gets it, and what it costs.

use prism_city::city::City;
use prism_city::homes::{Address, Band, Tenure};
use prism_city::rent_assistance::{CITY_SHARE, Help};

use crate::numbers::{dollars, fixed, whole};

pub fn status(city: &City) -> String {
    let chosen = city.rent_assistance().help();
    let is_example = chosen == Help::None;
    let aided = city.rent_aid(if is_example { Help::Full } else { chosen });
    let fair = dollars(city.incomes().fair_cost(Band::Lower), 0);
    if aided.households == 0.0 {
        let who = "No renter with a low income pays more than";
        return format!("{who} {fair} a month now, so nobody needs help.");
    }
    let households = fixed(aided.households, 1);
    let each = dollars(aided.amount / aided.households, 0);
    let cost = dollars(aided.cost(), 0);
    if is_example {
        return format!(
            "{households} households with low incomes pay more than {fair} rent a month. All of the help would be {each} for each, and cost the city {cost} a month."
        );
    }
    if city.rent_help() == Help::None {
        return "No help now, as the city did not pay all its bills of last month. It goes on when the city pays them.".to_owned();
    }
    format!(
        "{households} households with low incomes get {each} each a month. The city pays {cost} of it, which is {}%, and the country pays the rest.",
        whole(CITY_SHARE * 100.0)
    )
}

/// What renters with low incomes get in a building, if they get anything.
pub(crate) fn at(city: &City, address: Address) -> Option<String> {
    let rental = city.market().offer(address, Tenure::Renter)?;
    let aid = rental.monthly_cost - rental.cost_for(Band::Lower);
    (aid > 0.0).then(|| {
        let amount = dollars(aid, 0);
        format!("Rent assistance: {amount} a month for households with low incomes")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspect;

    /// Changes a number everywhere in a save. Returns how often it was there.
    fn set(save: &mut serde_json::Value, name: &str, value: f64) -> usize {
        let here = save.get_mut(name).map_or(0, |it| {
            *it = value.into();
            1
        });
        let inner = match save {
            serde_json::Value::Object(fields) => {
                fields.values_mut().map(|it| set(it, name, value)).sum()
            }
            serde_json::Value::Array(list) => list.iter_mut().map(|it| set(it, name, value)).sum(),
            _ => 0,
        };
        here + inner
    }

    #[test]
    fn players_see_who_gets_help_and_what_it_costs() {
        let empty = City::starter().ok().unwrap();
        assert!(status(&empty).ends_with("so nobody needs help."));
        let mut city = City::living().ok().unwrap();
        while city.rent_aid(Help::Full).households < 1.0 || !city.tick.is_multiple_of(50) {
            city.step().unwrap();
        }
        let free = status(&city);
        // It follows what work brings.
        let fair = city.incomes().fair_cost(Band::Lower);
        assert!((500.0..700.0).contains(&fair), "{fair}");
        let limit = format!("pay more than {} rent a month", dollars(fair, 0));
        assert!(free.contains(&limit), "{free}");
        assert!(free.contains("would be $"), "{free}");

        let rentals = city.market().buildings();
        let dear = rentals.map(|(rental, ..)| (rental.monthly_cost, rental.address));
        let (_, dearest) = dear.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let line = |city: &mut City| {
            let lines = inspect::cell(city, dearest.cell).lines;
            lines.into_iter().find(|it| it.starts_with("Rent assis"))
        };
        assert_eq!(line(&mut city), None);
        city.assist_renters(Help::Half);
        assert!(line(&mut city).unwrap().contains("$"));
        let helped = status(&city);
        assert!(
            helped.contains("households with low incomes get $"),
            "{helped}"
        );
        assert!(helped.contains("which is 10%"), "{helped}");

        // A city that did not pay its bills gives no help.
        let mut save = serde_json::to_value(city.saved()).unwrap();
        assert!(set(&mut save, "unpaidOperatingCost", 5.0) > 0);
        let poor = City::load(save.to_string().as_bytes()).unwrap();
        assert!(
            status(&poor).starts_with("No help now, "),
            "{}",
            status(&poor)
        );
    }
}
