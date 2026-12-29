//! How many households move to other income groups, and what would let more rise.

use prism_city::city::City;
use prism_city::mobility::Chances;
use prism_domain::mobility::SavedMoves;

use super::rows::{Row, integer, number, percent, rows_html};

/// The best ways to let more rise that are shown.
const SHOWN_WAYS: usize = 2;
/// Fewer households in a year than this are not worth a line.
const WORTH_SAYING: f64 = 0.05;

fn count(moves: &SavedMoves) -> String {
    format!(
        "{} households rose · {} fell",
        integer(moves.risen),
        integer(moves.fallen)
    )
}

pub fn html(city: &City) -> String {
    let heading = r#"<h3 class="dashboard-heading">Social Mobility</h3>"#;
    if city.wealth().all.households <= 0.0 {
        return format!(r#"{heading}<p class="dashboard-empty">Nobody lives here yet.</p>"#);
    }
    let mobility = city.mobility();
    let mut rows = vec![Row::new("This year", count(&mobility.this_year))];
    rows.extend(
        mobility
            .last_year
            .map(|it| Row::new("Last year", count(&it))),
    );
    let chances = city.chances();
    rows.push(Row::new(
        "What people find here",
        format!(
            "Work for {} · schools at {} · {} of workers from the college · {} of places in reach",
            percent(chances.work),
            percent(chances.schools),
            percent(chances.college),
            percent(chances.reach)
        ),
    ));
    rows.extend(ways(city, &chances));
    rows.push(Row::new(
        "Held back",
        "Debts keep most from rising. Homes of the city are for low incomes, so nobody rises there.",
    ));
    heading.to_owned() + &rows_html(&rows)
}

/// What would let the most households rise, or keep them from a fall.
fn ways(city: &City, now: &Chances) -> Option<Row> {
    let usual = city.moves_with(now);
    let ways = [
        ("work for everyone", Chances { work: 1.0, ..*now }),
        (
            "good schools for all pupils",
            Chances {
                schools: 1.0,
                ..*now
            },
        ),
        (
            "all workers trained at the college",
            Chances {
                college: 1.0,
                ..*now
            },
        ),
        ("every place in reach", Chances { reach: 1.0, ..*now }),
    ];
    let mut ways = ways.map(|(name, chances)| {
        let then = city.moves_with(&chances);
        (name, then.risen - usual.risen, usual.fallen - then.fallen)
    });
    ways.sort_by(|a, b| (b.1 + b.2).total_cmp(&(a.1 + a.2)));
    let ways = ways.into_iter().take(SHOWN_WAYS);
    let ways = ways.filter(|it| it.1 + it.2 >= WORTH_SAYING);
    let ways: Vec<_> = ways
        .map(|(name, more, fewer)| {
            let fewer = if fewer >= WORTH_SAYING {
                format!(" and {} fewer would fall", number(fewer))
            } else {
                String::new()
            };
            format!("With {name}, {} more would rise{fewer}", number(more))
        })
        .collect();
    (!ways.is_empty()).then(|| Row::new("In a year", ways.join(" · ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_city_says_so() {
        let city = City::starter().ok().unwrap();
        assert!(html(&city).contains("Nobody lives here yet."));
    }

    #[test]
    fn players_read_who_moved_and_what_would_help() {
        let mut city = City::living().ok().unwrap();
        while city.mobility().last_year.is_none() {
            city.step().unwrap();
        }
        let text = html(&city);
        let mobility = city.mobility();
        for part in [
            count(&mobility.this_year),
            count(&mobility.last_year.unwrap()),
            "more would rise".to_owned(),
            "of workers from the college".to_owned(),
        ] {
            assert!(text.contains(&part), "{part} is missing in {text}");
        }
    }
}
