//! Who lives in a building, and what homes there cost.

use prism_city::building_types::{Definition, Intensity};
use prism_city::city::City;
use prism_city::city::persons::{Occupation, Person};
use prism_city::homes::{Offer, Taste, Tenure};
use prism_city::people::{Age, Job};
use prism_city::property::mortgages::Upkeep;
use prism_city::property::units::Units;
use prism_domain::households::HouseholdKind;
use prism_domain::js_math::round;

use super::public_homes;
use crate::numbers::{fixed, grouped, whole};
use crate::panels::housing::blocker_name;
use crate::panels::opinion::verdict;
use crate::panels::rows::{capitalized, household_name, money, owner_name};
use crate::panels::{evictions, rent_assistance, rent_limit, reputation, stress, wealth};

/// More people than this are only counted.
const MOST_PEOPLE: usize = 25;
/// The most common kinds of households that are shown.
const MOST_KINDS: usize = 3;
/// Worse homes are basic.
const STANDARD_CONDITION: f64 = 40.0;
const PREMIUM_CONDITION: f64 = 75.0;

fn percent(share: f64) -> String {
    whole(share * 100.0) + "%"
}

pub fn lines(city: &City, cell: usize, definition: &Definition) -> Vec<String> {
    let homes = city.homes();
    let units = homes.iter().find(|it| it.address.cell == cell);
    let units = units.expect("every residential building has homes");
    let mut lines = occupancy(city, cell, definition);
    lines.extend(tenure(city, cell));
    let opinion = city.public_opinion().homes;
    let opinion = opinion.iter().find(|it| it.0 == cell);
    lines.extend(opinion.map(|it| format!("Approval of the city: {}", verdict(&it.1))));
    let is_public = city.public_homes().is_at(cell);
    let offer = |tenure| city.market().offer(units.address, tenure);
    if let (Some(rental), Some(owned)) = (offer(Tenure::Renter), offer(Tenure::Owner)) {
        lines.push(format!("Asking rent: {}", money(rental.monthly_cost)));
        lines.extend(suits(rental));
        lines.push(if is_public {
            public_homes::money(city, cell, definition)
        } else {
            format!("Owner monthly cost: {}", money(owned.monthly_cost))
        });
    }
    lines.extend(rent_limit::at(city, units.address));
    lines.extend(rent_assistance::at(city, units.address));
    lines.extend(evictions::at(city, cell));
    lines.extend(wealth::at(city, cell));
    lines.extend(stress::at(city, cell));
    lines.push(reputation::at(city, cell));
    lines.push(super::park::nearby(city, cell));
    lines.push(super::library::nearby(city, cell));
    lines.extend(super::cemetery::at_home(city, cell));
    lines.extend(super::heritage::nearby(city, cell));
    lines.extend(households(city, cell));
    lines.extend(people(&city.people_in(cell)));
    lines.extend(stock(city, cell, definition, units));
    if is_public {
        // Nobody can buy or replace it.
        return lines;
    }
    lines.extend(property(city, cell, units));
    let (pressure, decision) = city.prospects(cell);
    lines.extend([
        format!(
            "Redevelopment pressure: {}",
            pressure.map_or("n/a".to_owned(), |it| fixed(it.pressure, 2))
        ),
        format!(
            "Redevelopment status: {}",
            decision.map_or("not evaluated".to_owned(), |it| {
                blocker_name(it).unwrap_or("Admitted").to_ascii_lowercase()
            })
        ),
    ]);
    lines
}

fn occupancy(city: &City, cell: usize, definition: &Definition) -> Vec<String> {
    let mut buildings = city.outlook().affordability.by_building.iter();
    let Some(homes) = buildings.find(|it| it.cell == cell) else {
        return Vec::new();
    };
    vec![
        format!(
            "Housing occupancy: {} · {}/{} residents",
            percent(homes.occupancy_rate),
            fixed(homes.assigned_residents, 1),
            definition.resident_capacity
        ),
        format!("Affordability: {}", percent(homes.affordability_score)),
        format!(
            "Average rent burden: {}",
            percent(homes.average_rent_burden)
        ),
        format!(
            "Cost-burdened residents: {}",
            fixed(homes.cost_burdened_residents, 1)
        ),
    ]
}

fn tenure(city: &City, cell: usize) -> Vec<String> {
    let mut buildings = city.residents().report().by_building.iter();
    let Some(homes) = buildings.find(|it| it.cell == cell) else {
        return Vec::new();
    };
    let residents = f64::max(0.0, homes.assigned_residents);
    let share = |part: f64| {
        if residents > 0.0 {
            part / residents
        } else {
            0.0
        }
    };
    vec![
        format!(
            "Tenure mix: {} renter · {} owner",
            percent(share(homes.renter_residents)),
            percent(share(homes.owner_residents))
        ),
        format!("Rental occupancy: {}", percent(homes.rental_occupancy_rate)),
        format!(
            "Ownership occupancy: {}",
            percent(homes.ownership_occupancy_rate)
        ),
        format!(
            "Moved in this cycle: {}",
            fixed(homes.moved_in_residents_this_cycle, 1)
        ),
        format!(
            "Moved out this cycle: {}",
            fixed(homes.moved_out_residents_this_cycle, 1)
        ),
        format!(
            "Displaced this cycle: {}",
            fixed(homes.displaced_residents_this_cycle, 1)
        ),
    ]
}

fn households(city: &City, cell: usize) -> Vec<String> {
    let mut kinds: Vec<(HouseholdKind, f64)> = Vec::new();
    let (mut people, mut savings) = (0.0, 0);
    for (_, household) in city.households().living_at(cell) {
        match kinds.iter_mut().find(|(it, _)| *it == household.kind) {
            Some((_, households)) => *households += 1.0,
            None => kinds.push((household.kind, 1.0)),
        }
        people += household.size();
        savings += household.savings;
    }
    if kinds.is_empty() {
        return Vec::new();
    }
    let total = kinds.iter().fold(0.0, |sum, (_, count)| sum + count);
    kinds.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mix = kinds.iter().take(MOST_KINDS);
    let mix = mix.map(|&(kind, count)| format!("{} {}", whole(count), household_name(kind)));
    vec![
        format!(
            "Households: {} · {} people · {}",
            whole(total),
            whole(people),
            mix.collect::<Vec<_>>().join(" · ")
        ),
        format!(
            "Household savings: {} on average",
            money(savings as f64 / total / 100.0)
        ),
    ]
}

fn people(people: &[Person]) -> Vec<String> {
    if people.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![format!("Residents: {} people", people.len())];
    lines.extend(people.iter().take(MOST_PEOPLE).map(|person| {
        let age = match person.age {
            Age::Child => "child",
            Age::Youth => "youth",
            Age::Adult => "adult",
            Age::Senior => "senior",
        };
        let occupation = match person.occupation {
            Occupation::Student => "student",
            Occupation::Employed(Job::City) => "works for the city",
            Occupation::Employed(Job::Firm(_)) => "employed",
            Occupation::Unemployed => "unemployed",
            Occupation::AtHome => "at home",
            Occupation::Retired => "retired",
        };
        let preparation = person.preparation.map_or_else(String::new, |it| {
            format!(
                " · modeled preparation {:.1}% across {} months",
                it.share() * 100.0,
                it.months
            )
        });
        format!(
            "{} {} · {} · {age} · {occupation} · health {}{preparation}",
            person.first_name, person.last_name, person.years, person.health
        )
    }));
    if people.len() > MOST_PEOPLE {
        lines.push(format!("and {} more", people.len() - MOST_PEOPLE));
    }
    lines
}

fn stock(city: &City, cell: usize, definition: &Definition, units: &Units) -> [String; 2] {
    let condition = city.standing_at(cell).map(|it| it.lifecycle.condition);
    let condition = condition.unwrap_or(100.0);
    let quality = if condition < STANDARD_CONDITION {
        "basic"
    } else if condition < PREMIUM_CONDITION {
        "standard"
    } else {
        "premium"
    };
    let size = match definition.intensity {
        Intensity::Low => "family",
        Intensity::Medium => "standard",
        Intensity::High => "compact",
    };
    let states = [
        (units.owner_occupied, "owner-occupied"),
        (units.rented, "rented"),
        (units.listed_for_rent, "for rent"),
        (units.listed_for_sale, "for sale"),
        (units.vacant, "vacant"),
        (units.unavailable, "unavailable"),
    ];
    let states = states.iter().filter(|(count, _)| *count > 0);
    let states: Vec<_> = states
        .map(|(count, name)| format!("{count} {name}"))
        .collect();
    [
        format!("Units: {} {size} · {quality} quality", units.count()),
        format!("Unit states: {}", states.join(" · ")),
    ]
}

/// Which ages find what they look for there, and which do not. `None` if all like it as much.
fn suits(offer: &Offer) -> Option<String> {
    const GOOD: f64 = 0.6;
    const BAD: f64 = 0.4;
    let tastes = [
        (Taste::Schools, "families", "schools"),
        (Taste::Clinics, "old people", "medical help"),
        (Taste::Jobs, "young singles", "ways to jobs"),
    ];
    let parts = tastes.map(|(taste, who, what)| match offer.liking(taste) {
        it if it >= GOOD => Some(format!("good for {who} (good {what})")),
        it if it <= BAD => Some(format!("bad for {who} (poor {what})")),
        _ => None,
    });
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    (!parts.is_empty()).then(|| format!("As a home: {}", parts.join(" · ")))
}

/// Who owns the homes, and what they ask and owe.
fn property(city: &City, cell: usize, units: &Units) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(owner) = city.owner_at(cell) {
        lines.push(format!(
            "Owner: {} · {} purchases · {} sales",
            capitalized(owner_name(owner.kind)),
            owner.purchases,
            owner.sales
        ));
    }
    let worth = city.market().prices_at(units.address);
    let worth = worth.map(|(_, worth)| worth);
    let asking = worth.and_then(|worth| city.asking_at(cell, worth));
    if let Some(asking) = asking {
        lines.extend([
            format!(
                "Posted rent: {} of appraisal · {} leases signed",
                percent(asking.rent_premium),
                asking.leases
            ),
            format!(
                "Asking price: {} per home · {} sold",
                money(asking.price),
                asking.sales
            ),
        ]);
    }
    if units.owner_occupied == 0 {
        return lines;
    }
    let loans = city.home_loans_at(cell);
    let count = loans.balances.len();
    if let Some(asking) = asking {
        let upkeep = Upkeep::of(asking.price);
        lines.push(if count > 0 {
            format!(
                "Mortgages: {count} · {} owed · {}% average rate",
                money(loans.outstanding),
                fixed(loans.average_rate * 100.0, 2)
            )
        } else {
            "Mortgages: none · homes owned outright".to_owned()
        });
        lines.push(format!(
            "Owner cost per month: {} loan · {} tax · {} insurance · {} upkeep",
            money(loans.average_payment),
            money(upkeep.tax),
            money(upkeep.insurance),
            money(upkeep.maintenance)
        ));
    }
    if count == 0 {
        return lines;
    }
    let Some(worth) = worth.filter(|&worth| worth > 0.0) else {
        lines.push("Mortgage equity unavailable: no current modeled appraisal.".to_owned());
        return lines;
    };
    let equity = loans.equity(worth);
    let amount = |value: f64| grouped(round(value), 0, 0);
    lines.extend([
        format!(
            "Estimated equity across financed homes: {}{} · modeled appraisal {} per home",
            if equity.sum < 0.0 { "-" } else { "" },
            amount(equity.sum.abs()),
            amount(worth)
        ),
        format!(
            "Mortgage exposure: {} of {count} underwater · {} above the underwriting loan-to-value limit · not a missed-payment or foreclosure assessment",
            equity.underwater, equity.above_limit
        ),
    ]);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_whom_a_home_suits() {
        let mut city = City::living().ok().unwrap();
        while city.tick < 500 {
            city.step().unwrap();
        }
        // No clinic is in that town.
        let rentals = city.market().offers().iter();
        let mut rentals = rentals.filter(|it| it.tenure == Tenure::Renter);
        let text = rentals.find_map(suits).unwrap();
        assert!(text.starts_with("As a home: "), "{text}");
        assert!(
            text.contains("bad for old people (poor medical help)"),
            "{text}"
        );
    }
}
