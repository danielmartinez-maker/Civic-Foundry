//! Renters who are behind with their rent, and when owners can evict them.

use prism_city::city::City;
use prism_city::evictions::{Rule, months};

use super::rows::money;
use crate::numbers::{fixed, plain, whole};

/// The rule by which cases are counted if owners cannot evict anyone.
const EXAMPLE: Rule = Rule::ThreeMonths;

pub fn status(city: &City) -> String {
    let rules = city.evictions();
    let limit = months(rules.rule().unwrap_or(EXAMPLE));
    let all = city.arrears(None, rules.rule().unwrap_or(EXAMPLE));
    let mut text = Vec::new();
    if all.behind == 0.0 {
        text.push("Everyone pays the rent.".to_owned());
    } else {
        text.push(format!(
            "{} of {} households that rent are behind and owe {} together. {} of them owe {} months or more.",
            fixed(all.behind, 1),
            fixed(all.renters, 1),
            money(all.owed),
            fixed(all.cases, 1),
            whole(limit),
        ));
    }
    let Some(from) = rules.from() else {
        text.push("Owners cannot evict anyone. They repair less where nobody pays.".to_owned());
        return text.join(" ");
    };
    text.push(if city.tick < from {
        format!("Courts decide from tick {} on.", plain(from as f64))
    } else {
        format!(
            "{} people lost their home last month.",
            fixed(rules.evicted(), 1)
        )
    });
    text.join(" ")
}

/// What the Inspector says of a building where someone is behind with the rent.
pub(crate) fn at(city: &City, cell: usize) -> Option<String> {
    let rule = city.evictions().rule().unwrap_or(EXAMPLE);
    let here = city.arrears(Some(cell), rule);
    (here.behind > 0.0).then(|| {
        format!(
            "Behind with the rent: {} of {} households, who owe {} together",
            fixed(here.behind, 1),
            fixed(here.renters, 1),
            money(here.owed)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_who_is_behind_and_what_happens_to_them() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("Everyone pays the rent. Owners cannot evict anyone."));
        while city.arrears(None, EXAMPLE).cases < 10.0 || !city.tick.is_multiple_of(50) {
            city.step().unwrap();
        }
        let all = city.arrears(None, EXAMPLE);
        let text = status(&city);
        for part in [
            &format!(
                "{} of {} households",
                fixed(all.behind, 1),
                fixed(all.renters, 1)
            ),
            &format!("owe {} together", money(all.owed)),
            &format!("{} of them owe 3 months or more", fixed(all.cases, 1)),
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        let units = city.units();
        let mut cells = units.iter().map(|it| it.address.cell);
        let cell = cells.find(|&cell| city.arrears(Some(cell), EXAMPLE).behind > 0.0);
        let cell = cell.expect("someone is behind");
        let lines = crate::inspect::cell(&mut city, cell).lines.join("\n");
        assert!(lines.contains("Behind with the rent: "), "{lines}");

        city.rule_evictions(Some(Rule::SixMonths));
        let from = plain((city.tick + 50) as f64);
        let text = status(&city);
        assert!(text.contains("owe 6 months or more"), "{text}");
        assert!(
            text.ends_with(&format!("Courts decide from tick {from} on.")),
            "{text}"
        );
        for _ in 0..50 {
            city.step().unwrap();
        }
        assert!(status(&city).ends_with("people lost their home last month."));
    }
}
