//! What a power station runs on: what it gives now and in other seasons, and the form for
//! rebuilding it.

use prism_city::city::City;
use prism_city::renewables::{SOURCES, Source, SourceRefusal};

use super::controls::{option, paragraph, short_dollars};
use crate::numbers::whole;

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
