//! What a power station runs on: what it gives now and in other seasons, and the form for
//! rebuilding it.

use prism_city::batteries::{BatteryRefusal, FLOW, KEPT, OPERATING_COST, PRICE, SIZE};
use prism_city::city::City;
use prism_city::power::Station;
use prism_city::renewables::{SOURCES, Source, SourceRefusal};

use super::controls::{option, paragraph, short_dollars};
use crate::numbers::whole;
use crate::panels::rows::percent;

/// The middle of winter and of summer.
const WINTER: f64 = -1.0;
const SUMMER: f64 = 1.0;

fn name(source: Source) -> &'static str {
    match source {
        Source::Gas => "Gas",
        Source::Wind => "Wind",
        Source::Sun => "Sun",
    }
}

/// What stands there.
pub(super) fn title(source: Source) -> &'static str {
    match source {
        Source::Gas => "Power facility",
        Source::Wind => "Wind park",
        Source::Sun => "Solar park",
    }
}

fn seasons(source: Source) -> String {
    let [winter, summer] = [WINTER, SUMMER].map(|it| whole(source.usual_output(it)));
    if winter == summer {
        format!("{winter} units of power")
    } else {
        format!("about {winter} units of power in winter and {summer} in summer")
    }
}

/// How the weather changes what it gives. `None` for gas.
pub(super) fn weather(city: &City, source: Source) -> Option<String> {
    source.is_clean().then(|| {
        format!(
            "In this weather it can give {} units of power. That changes: {}.",
            whole(city.skies().output(source)),
            seasons(source)
        )
    })
}

/// How full the battery is and what it did. `None` without one.
pub(super) fn battery(city: &City, cell: usize, station: Option<&Station>) -> Option<String> {
    let stored = city.battery_at(cell)?;
    let flow = station.map_or(String::new(), |it| {
        if it.drawn > 0.0 {
            format!(" It gives {} now.", whole(it.drawn))
        } else if it.charged > 0.0 {
            format!(" It takes in {} now.", whole(it.charged))
        } else {
            " It rests now.".to_owned()
        }
    });
    Some(format!(
        "Battery: {} full, with {} of {} units.{flow}",
        percent(stored / SIZE),
        whole(stored),
        whole(SIZE)
    ))
}

/// The form for a battery. Empty for cells without a wind park or solar park.
pub fn battery_form(city: &City, cell: usize) -> String {
    let is_park = city.source_at(cell).is_some_and(Source::is_clean);
    if !is_park {
        return String::new();
    }
    let what = format!(
        "It stores up to {} units of the power that nobody needs, and gives back {} of it, up to {} units at a time, when wind and sun are not enough.",
        whole(SIZE),
        percent(KEPT),
        whole(FLOW)
    );
    let (text, button) = if city.battery_at(cell).is_some() {
        let text = format!(
            "This park has a battery, which costs {} each month. {what} If you rebuild the station for gas, the battery is gone.",
            short_dollars(OPERATING_COST)
        );
        (text, String::new())
    } else {
        let text = format!(
            "A battery costs {} each month. {what}",
            short_dollars(OPERATING_COST)
        );
        let button = format!(
            r#"<button type="button" class="plate-btn" data-testid="battery-build" aria-describedby="battery-detail">Add a battery for {}</button>"#,
            short_dollars(PRICE)
        );
        (text, button)
    };
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="battery" aria-labelledby="battery-heading"><h4 id="battery-heading" tabindex="-1">Battery</h4><p id="battery-detail">{text}</p>{button}</section>"#
    )
}

/// What the player reads after adding a battery.
pub fn stored(result: Result<(), BatteryRefusal>) -> Result<String, String> {
    match result {
        Ok(()) => Ok(format!(
            "The park has a battery now. That cost {}.",
            short_dollars(PRICE)
        )),
        Err(BatteryRefusal::NoPark) => {
            Err("Only wind parks and solar parks can have a battery.".to_owned())
        }
        Err(BatteryRefusal::Same) => Err("The park has a battery already.".to_owned()),
        Err(BatteryRefusal::Broken) => Err("The park has to be repaired first.".to_owned()),
        Err(BatteryRefusal::InsufficientFunds) => {
            Err("The city does not have enough money for this.".to_owned())
        }
    }
}

/// The form for what a station runs on. Empty for other cells.
pub fn form(city: &City, cell: usize) -> String {
    let Some(source) = city.source_at(cell) else {
        return String::new();
    };
    let others = SOURCES.into_iter().filter(|&it| it != source);
    let choices = others.clone().enumerate().map(|(at, it)| {
        let label = format!("{}, {}", name(it), short_dollars(it.price()));
        option(name(it), &label, at == 0)
    });
    let offers = others.map(|it| {
        paragraph(format!(
            "{}: {}, for {} each month.",
            name(it),
            seasons(it),
            short_dollars(it.operating_cost())
        ))
    });
    let emissions = if source.is_clean() {
        "It emits nothing, and the city uses its power before that of gas."
    } else {
        "It emits carbon dioxide. Wind and sun emit nothing, but give more or less power with the weather."
    };
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="power-source" aria-labelledby="power-source-heading"><h4 id="power-source-heading" tabindex="-1">Energy source</h4><p id="power-source-detail">This station runs on {} and costs {} each month. {emissions}</p>{}<label class="field-row"><span>Rebuild for</span><select data-testid="power-source-select">{}</select></label><button type="button" class="plate-btn" data-testid="power-source-build" aria-describedby="power-source-detail">Rebuild station</button></section>"#,
        name(source).to_lowercase(),
        short_dollars(source.operating_cost()),
        offers.collect::<String>(),
        choices.collect::<String>()
    )
}

/// The source with this name.
pub fn choice(value: &str) -> Option<Source> {
    SOURCES.into_iter().find(|&it| name(it) == value)
}

/// What the player reads after rebuilding a station.
pub fn rebuilt(source: Source, result: Result<(), SourceRefusal>) -> Result<String, String> {
    match result {
        Ok(()) => Ok(format!(
            "The station runs on {} now. That cost {}.",
            name(source).to_lowercase(),
            short_dollars(source.price())
        )),
        Err(SourceRefusal::NoStation) => Err("There is no power station here.".to_owned()),
        Err(SourceRefusal::Same) => Err("The station runs on that already.".to_owned()),
        Err(SourceRefusal::Broken) => Err("The station has to be repaired first.".to_owned()),
        Err(SourceRefusal::InsufficientFunds) => {
            Err("The city does not have enough money for this.".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::carbon;
    use prism_city::utilities::UtilityKind;

    fn town() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(1e6, "Test".to_owned());
        let cell = city.utilities().of_kind(UtilityKind::Power)[0].cell;
        (city, cell)
    }

    fn lines(city: &City, cell: usize) -> String {
        super::super::cell(city, cell).lines.join("\n")
    }

    #[test]
    fn players_compare_what_stations_can_run_on() {
        let (city, cell) = town();
        let form = form(&city, cell);
        assert!(
            form.contains("runs on gas and costs $260 each month"),
            "{form}"
        );
        let wind =
            "Wind: about 156 units of power in winter and 84 in summer, for $110 each month.";
        assert!(form.contains(wind), "{form}");
        assert!(form.contains(">Wind, $14,000</option>"), "{form}");
        assert!(form.contains("Sun: about"), "{form}");
        assert!(!form.contains("Gas: "), "{form}");
        assert!(super::form(&city, 0).is_empty());
        assert!(!lines(&city, cell).contains("weather"));
    }

    #[test]
    fn players_add_a_battery_to_a_park() {
        let (mut city, cell) = town();
        assert!(battery_form(&city, cell).is_empty(), "gas needs none");
        assert!(stored(city.add_battery(cell)).is_err());
        city.change_source(cell, Source::Wind).unwrap();
        let form = battery_form(&city, cell);
        assert!(
            form.contains(">Add a battery for $9,000</button>"),
            "{form}"
        );
        assert!(form.contains("gives back 85% of it"), "{form}");
        assert!(!lines(&city, cell).contains("Battery"));
        let done = stored(city.add_battery(cell)).unwrap();
        assert_eq!(done, "The park has a battery now. That cost $9,000.");
        assert!(!battery_form(&city, cell).contains("<button"));
        for _ in 0..50 {
            city.step().unwrap();
        }
        let text = lines(&city, cell);
        assert!(
            text.contains("Battery: 0% full, with 0 of 1500 units. It rests now."),
            "{text}"
        );
        assert!(carbon::batteries(&city).contains("1 battery"));
    }

    #[test]
    fn players_see_what_a_park_gives_and_saves() {
        let (mut city, cell) = town();
        let result = city.change_source(cell, Source::Wind);
        assert_eq!(
            rebuilt(Source::Wind, result),
            Ok("The station runs on wind now. That cost $14,000.".to_owned())
        );
        assert_eq!(super::super::cell(&city, cell).title, "Wind park");
        assert!(lines(&city, cell).contains("In this weather it can give "));
        for _ in 0..50 {
            city.step().unwrap();
        }
        assert!(lines(&city, cell).contains("of 240 rated power units"));
        let text = carbon::footprint(&city);
        assert!(text.contains("from the city's wind and sun"), "{text}");
        let again = city.change_source(cell, Source::Wind);
        assert!(rebuilt(Source::Wind, again).is_err());
        assert_eq!(choice("Sun"), Some(Source::Sun));
        assert_eq!(choice("Coal"), None);
    }
}
