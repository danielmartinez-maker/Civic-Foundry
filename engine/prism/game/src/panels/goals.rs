//! What players can aim for, and what they have reached.

use prism_city::city::City;
use prism_city::goals::{GOALS, Goal, LEAST_RESIDENTS, MONTHS, Measures, standing, takes_a_year};

use super::rows::{Row, percent, rows_html};
use crate::numbers::grouped;

fn title(goal: Goal) -> &'static str {
    match goal {
        Goal::Village => "Village",
        Goal::Town => "Town",
        Goal::City => "City",
        Goal::Metropolis => "Metropolis",
        Goal::Budget => "Balanced budget",
        Goal::Work => "Work for everyone",
        Goal::Services => "Good services",
        Goal::Health => "Healthy city",
        Goal::Parks => "Green city",
        Goal::Approval => "Popular mayor",
    }
}

/// What to do, with what the city does now.
fn task(goal: Goal, measures: &Measures) -> String {
    let (value, least) = standing(goal, measures);
    let (now, least_share) = (percent(value), percent(least));
    match goal {
        Goal::Village | Goal::Town | Goal::City | Goal::Metropolis => {
            "Zone homes where there is work, power and water.".to_owned()
        }
        Goal::Budget => {
            let sign = if value < 0.0 { "−" } else { "" };
            format!(
                "Spend no more than comes in. Last month: {sign}${}. Taxes, prices and upkeep are in the Budget panel.",
                grouped(value.abs(), 0, 0)
            )
        }
        Goal::Work => format!(
            "{least_share} of the workforce with work. Now {now}. Shops and industry bring jobs."
        ),
        Goal::Services => format!(
            "Service quality of {least_share}. Now {now}. The service layers show what is missing."
        ),
        Goal::Health => format!(
            "Healthcare that reaches homes at {least_share}. Now {now}. Build clinics and hospitals nearby."
        ),
        Goal::Parks => format!(
            "Parks nearby for {least_share} of residents. Now {now}. Many small parks reach more homes than a big one."
        ),
        Goal::Approval => format!(
            "Approval of {least_share}. Now {now}. Public opinion shows what bothers people."
        ),
    }
}

/// The next step in size, and all that takes a year.
pub fn html(city: &City) -> String {
    let goals = city.goals();
    let measures = city.goal_measures();
    let open = |goal: &Goal| goals.reached(*goal).is_none();
    let size = GOALS.into_iter().find(|it| !takes_a_year(*it) && open(it));
    let years = GOALS.into_iter().filter(|it| takes_a_year(*it) && open(it));
    let is_small = measures.residents < LEAST_RESIDENTS;
    let item = |goal: Goal| {
        let progress = if takes_a_year(goal) {
            format!("{} of {MONTHS} months", goals.months(goal))
        } else {
            let (value, least) = standing(goal, &measures);
            format!(
                "{} of {}",
                grouped(value.floor(), 0, 0),
                grouped(least, 0, 0)
            )
        };
        format!(
            r#"<li>{}<p class="legend">{}</p></li>"#,
            Row::new(title(goal), progress).html(),
            super::escape(&task(goal, &measures))
        )
    };
    let next: String = size.into_iter().chain(years).map(item).collect();
    let mut html = if next.is_empty() {
        r#"<p class="legend">All goals are reached.</p>"#.to_owned()
    } else {
        format!(r#"<ul class="goals">{next}</ul>"#)
    };
    if is_small {
        html += &format!(
            r#"<p class="legend">Months count from {} residents on.</p>"#,
            grouped(LEAST_RESIDENTS, 0, 0)
        );
    }
    let reached = GOALS.into_iter().filter_map(|goal| {
        let tick = goals.reached(goal)?;
        Some(Row::new(
            title(goal),
            format!("tick {}", grouped(tick as f64, 0, 0)),
        ))
    });
    let reached: Vec<_> = reached.collect();
    if !reached.is_empty() {
        html += "<h4>Reached</h4>";
        html += &rows_html(&reached);
    }
    html
}

/// What to tell players about goals that were reached after a tick.
pub fn reached_after(city: &City, tick: u64) -> Option<String> {
    let new = GOALS
        .into_iter()
        .filter(|&it| city.goals().reached(it).is_some_and(|at| at > tick));
    let new: Vec<_> = new.map(title).collect();
    match new.as_slice() {
        [] => None,
        [one] => Some(format!("Goal reached: {one}!")),
        all => Some(format!("Goals reached: {}!", all.join(", "))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(goals: serde_json::Value) -> City {
        let mut save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        save["goals"] = goals;
        City::load(save.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn players_see_what_is_next_and_what_they_have_reached() {
        let html = html(&City::living().ok().unwrap());
        assert!(
            html.contains("Village") && html.contains(" of 250<"),
            "{html}"
        );
        assert!(!html.contains("Metropolis") && !html.contains("Reached"));
        assert!(html.contains("0 of 12 months") && html.contains("Months count from 250"));

        let city = with(serde_json::json!({
            "reached": [{ "goal": "village", "tick": 50 }, { "goal": "parks", "tick": 60 }],
            "underWay": [{ "goal": "budget", "months": 7 }],
        }));
        let html = super::html(&city);
        assert!(
            html.contains("7 of 12 months") && html.contains(" of 1,000<"),
            "{html}"
        );
        assert!(html.contains("Reached") && html.contains("tick 50"));
        assert_eq!(html.matches("Green city").count(), 1);
    }

    #[test]
    fn goals_are_told_once_they_are_reached() {
        let city = with(serde_json::json!({
            "reached": [{ "goal": "village", "tick": 50 }, { "goal": "parks", "tick": 60 }],
            "underWay": [],
        }));
        let told = |tick| reached_after(&city, tick);
        assert_eq!(told(60), None);
        assert_eq!(told(50).as_deref(), Some("Goal reached: Green city!"));
        assert_eq!(
            told(0).as_deref(),
            Some("Goals reached: Village, Green city!")
        );
    }

    #[test]
    fn a_city_with_all_goals_has_none_left() {
        let names = [
            "village",
            "town",
            "city",
            "metropolis",
            "budget",
            "work",
            "services",
            "health",
            "parks",
            "approval",
        ];
        let reached: Vec<_> = names
            .iter()
            .map(|it| serde_json::json!({ "goal": it, "tick": 1 }))
            .collect();
        let city = with(serde_json::json!({ "reached": reached, "underWay": [] }));
        assert!(html(&city).contains("All goals are reached."));
    }
}
