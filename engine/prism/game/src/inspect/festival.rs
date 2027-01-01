//! Planning a festival in a park, and how it went.

use prism_city::city::City;
use prism_city::festivals::{
    Festival, FestivalRefusal, PRICES, PastFestival, cost, days, places, refund,
};

use super::controls::{off, option, paragraph, short_dollars};
use crate::numbers::whole;
use crate::panels::elections::months;

/// What is chosen at first.
const USUAL_PRICE: u32 = 5;

/// The form for a festival in the park of a cell, or what is planned there.
pub fn festival(city: &City, cell: usize) -> String {
    let Some(kind) = city.parks().at(cell) else {
        return String::new();
    };
    let last = city.festivals().last();
    let last = last.map(|it| paragraph(format!("The last one: {}", went(it))));
    let yearly = city.festivals().yearly().filter(|it| it.cell == cell);
    let yearly = yearly.map(|it| {
        let when = months(it.tick.saturating_sub(city.tick));
        let text = format!(
            "It is held again each year. The next one is in {when}, if the city can pay for it then."
        );
        paragraph(text)
            + r#"<button type="button" class="plate-btn" data-testid="festival-once">No longer each year</button>"#
    });
    let rows = match city.festivals().planned() {
        Some(festival) if festival.cell == cell => coming(city, festival, refund(kind)),
        Some(festival) => {
            let width = city.world.terrain().grid.width;
            paragraph(format!(
                "There is a festival in another park, at ({}, {}), in {}. The city can prepare one at a time.",
                festival.cell % width,
                festival.cell / width,
                months(festival.tick.saturating_sub(city.tick))
            ))
        }
        None => form(city, cell, places(kind), cost(kind)),
    };
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="festival" aria-labelledby="festival-heading"><h4 id="festival-heading" tabindex="-1">Festival</h4>{rows}{}{}</section>"#,
        yearly.unwrap_or_default(),
        last.unwrap_or_default()
    )
}

/// How many people would come, as players see it.
fn guests(city: &City, cell: usize, price: u32) -> f64 {
    city.festival_forecast(cell, price).unwrap_or(0.0).round()
}

fn coming(city: &City, festival: Festival, refund: f64) -> String {
    let ticket = match festival.price {
        0 => "It is free.".to_owned(),
        price => format!("A ticket costs ${price}."),
    };
    let repeat = if city.festivals().yearly().is_some() {
        ""
    } else {
        r#"<button type="button" class="plate-btn" data-testid="festival-yearly">Hold it each year</button>"#
    };
    let text = paragraph(format!(
        "There is a festival here in {}. {ticket} About {} people want to come.",
        months(festival.tick.saturating_sub(city.tick)),
        whole(guests(city, festival.cell, festival.price))
    ));
    format!(
        r#"{text}{repeat}<button type="button" class="plate-btn" data-testid="festival-off">Call it off and get {} back</button>"#,
        short_dollars(refund)
    )
}

fn form(city: &City, cell: usize, room: f64, cost: f64) -> String {
    let days = days(city.tick).map(|tick| {
        let label = format!("In {} (tick {tick})", months(tick - city.tick));
        option(&tick.to_string(), &label, false)
    });
    let prices = PRICES.map(|price| {
        let people = guests(city, cell, price);
        let label = match price {
            0 => format!("Free: about {} people", whole(people)),
            _ => format!(
                "${price}: about {} people, {}",
                whole(people),
                short_dollars(people * f64::from(price))
            ),
        };
        option(&price.to_string(), &label, price == USUAL_PRICE)
    });
    let is_short = cost > city.treasury.balance();
    let warning = if is_short { " Insufficient funds." } else { "" };
    format!(
        r#"<p id="festival-detail">There is room for {} people. Residents and guests of hotels come if a street leads here, and fewer if tickets cost more. In the month before, it brings more visitors to hotels.{warning}</p><label class="field-row"><span>Date</span><select data-testid="festival-date">{}</select></label><label class="field-row"><span>Ticket</span><select data-testid="festival-price">{}</select></label><button type="button" class="plate-btn" data-testid="festival-plan" aria-describedby="festival-detail"{}>Plan it for {}</button>"#,
        whole(room),
        days.concat(),
        prices.concat(),
        off(is_short),
        short_dollars(cost)
    )
}

/// What the player reads after planning one.
pub fn planned(result: Result<f64, FestivalRefusal>) -> Result<String, String> {
    let done = |cost| format!("Festival planned for {}.", short_dollars(cost));
    result.map(done).map_err(refused)
}

/// What the player reads after calling one off.
pub fn called_off(result: Result<f64, FestivalRefusal>) -> Result<String, String> {
    let done = |back| format!("The festival is off. {} came back.", short_dollars(back));
    result.map(done).map_err(refused)
}

/// What the player reads after choosing whether it is held again.
pub fn repeated(result: Result<(), FestivalRefusal>, is_yearly: bool) -> Result<String, String> {
    let done = if is_yearly {
        "The festival is held again each year, as long as the city can pay for it."
    } else {
        "The festival is no longer held each year."
    };
    result.map(|()| done.to_owned()).map_err(refused)
}

fn refused(reason: FestivalRefusal) -> String {
    let text = match reason {
        FestivalRefusal::NoPark => "There is no park here.",
        FestivalRefusal::Planned => "Another festival is planned already.",
        FestivalRefusal::Terms => "That date is too near now. Choose again.",
        FestivalRefusal::InsufficientFunds => "Insufficient funds.",
        FestivalRefusal::NotPlanned => "No festival is planned.",
    };
    text.to_owned()
}

fn went(it: PastFestival) -> String {
    let people = match it.people {
        0 => return "Nobody came to the festival.".to_owned(),
        1 => "1 person".to_owned(),
        people => format!("{} people", whole(people.into())),
    };
    match it.price {
        0 => format!("{people} came to the festival. It was free."),
        _ => format!(
            "{people} came to the festival and paid {} for tickets.",
            short_dollars(it.income())
        ),
    }
}

/// What to tell players about a festival that was held after a tick, and whether people
/// came.
pub fn held_after(city: &City, tick: u64) -> Option<(String, bool)> {
    let last = city.festivals().last().filter(|it| it.tick > tick)?;
    Some((went(last), last.people > 0))
}

#[cfg(test)]
mod tests {
    use prism_city::parks::ParkKind;

    use super::*;
    use crate::panels::budget::cash_statement;

    /// A living city with two playgrounds near its middle.
    fn city() -> (City, [usize; 2]) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let mut parks = cells.into_iter().filter(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            let kind = ParkKind::Playground;
            city.place_park(kind, x as f64, y as f64).is_ok()
        });
        let parks = [parks.next().unwrap(), parks.next().unwrap()];
        (city, parks)
    }

    #[test]
    fn players_see_what_a_festival_brings_before_they_plan_it() {
        let (city, [cell, _]) = city();
        let form = festival(&city, cell);
        assert!(form.contains("room for 240 people"), "{form}");
        assert!(form.contains("Plan it for $980"), "{form}");
        assert!(!form.contains("disabled"), "{form}");
        for tick in days(city.tick) {
            assert!(
                form.contains(&format!(r#"<option value="{tick}""#)),
                "{form}"
            );
        }
        for price in PRICES {
            let people = city.festival_forecast(cell, price).unwrap().round();
            let income = short_dollars(people * f64::from(price));
            let label = match price {
                0 => format!("Free: about {people} people"),
                _ => format!("${price}: about {people} people, {income}"),
            };
            assert!(form.contains(&label), "{label} is not in {form}");
        }
        assert_eq!(festival(&city, 0), "", "no park");
    }

    #[test]
    fn a_city_without_money_reads_why_it_cannot() {
        let (mut city, [cell, _]) = city();
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".to_owned()).unwrap();
        let form = festival(&city, cell);
        assert!(form.contains("Insufficient funds."), "{form}");
        assert!(form.contains(r#"disabled="""#), "{form}");
        let result = planned(city.plan_festival(cell, 300, 5));
        assert_eq!(result, Err("Insufficient funds.".to_owned()));
    }

    #[test]
    fn players_follow_a_festival_from_the_plan_to_its_end() {
        let (mut city, [cell, other]) = city();
        let done = planned(city.plan_festival(cell, 300, 10));
        assert_eq!(done, Ok("Festival planned for $980.".to_owned()));
        let shown = festival(&city, cell);
        assert!(
            shown.contains("in 4 months. A ticket costs $10."),
            "{shown}"
        );
        assert!(!shown.contains("<select"), "{shown}");
        let elsewhere = festival(&city, other);
        assert!(elsewhere.contains("another park"), "{elsewhere}");
        assert!(!elsewhere.contains("<select"), "{elsewhere}");

        while city.tick < 299 {
            city.step().unwrap();
        }
        assert_eq!(held_after(&city, 0), None);
        city.step().unwrap();
        let last = city.festivals().last().unwrap();
        let text = format!(
            "{} people came to the festival and paid {} for tickets.",
            last.people,
            short_dollars(last.income())
        );
        assert_eq!(held_after(&city, 299), Some((text.clone(), true)));
        assert_eq!(held_after(&city, 300), None, "old news");
        assert!(festival(&city, cell).contains(&text));
        assert!(
            cash_statement(&city).contains("$0.00 · Net $0.00 · 0 postings</dd></dl>"),
            "everything is classified"
        );
    }

    #[test]
    fn players_hold_a_festival_each_year_or_call_it_off() {
        let (mut city, [cell, other]) = city();
        assert!(called_off(city.call_off_festival()).is_err());
        city.plan_festival(cell, 300, 0).unwrap();
        let shown = festival(&city, cell);
        assert!(shown.contains("Hold it each year"), "{shown}");
        assert!(shown.contains("get $490 back"), "{shown}");
        repeated(city.repeat_festival(true), true).unwrap();
        let shown = festival(&city, cell);
        assert!(!shown.contains("Hold it each year"), "{shown}");
        assert!(shown.contains("It is held again each year."), "{shown}");
        assert!(!festival(&city, other).contains("each year"));
        let text = called_off(city.call_off_festival()).unwrap();
        assert_eq!(text, "The festival is off. $490 came back.");
        let shown = festival(&city, cell);
        assert!(shown.contains("No longer each year") && shown.contains("Plan it for"));
    }

    #[test]
    fn people_on_their_way_to_a_festival_are_not_shopping() {
        let (mut city, [cell, _]) = city();
        city.plan_festival(cell, 300, 0).unwrap();
        while city.tick < 300 {
            city.step().unwrap();
        }
        let journeys = city.street_journeys().iter();
        let there: Vec<_> = journeys.filter(|it| it.destination == cell).collect();
        assert!(!there.is_empty());
        let grid = city.world.terrain().grid;
        let errands = |cell| crate::streets::errand(&city, there[0].purpose, cell);
        assert_eq!(errands(cell), "festival");
        assert_eq!(errands(grid.len() - 1), "shopping");
    }
}
