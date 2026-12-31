//! What players can aim for, what they have reached, and what they get for it.

use prism_city::city::City;
use prism_city::goals::{
    GOALS, Goal, LEAST_RESIDENTS, MONTHS, Measures, Reward, RewardRefusal, STEPS, reward_money,
    standing, takes_a_year,
};

use crate::tools::{TOOLS, step_of};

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
    if let Some(status) = city.market_street_status() {
        use prism_city::goals::{CharterStatus, MARKET_STREET_DEADLINE, MARKET_STREET_RIDERS};
        let report = match status {
            CharterStatus::Open => {
                let riders = city.market_street_riders().map_or_else(
                    || "No qualifying bus line is running.".to_owned(),
                    |n| format!("Best qualifying line: {} of {MARKET_STREET_RIDERS} completed passenger trips.", grouped(n.floor(), 0, 0)),
                );
                format!(
                    "In Transit, select Market Street, enable service and apply the settings. Keep a bus line with at least three stops running and carry four passengers to their destination. The council checks at each month end through tick {MARKET_STREET_DEADLINE}. {riders}"
                )
            }
            CharterStatus::Won(at) => format!(
                "Charter renewed at tick {at}. Your bus service delivered its passengers. Keep building your city."
            ),
            CharterStatus::Missed => format!(
                "Charter deadline missed at tick {MARKET_STREET_DEADLINE}. The city remains yours to play."
            ),
        };
        html.insert_str(0, &format!(r#"<section data-testid="market-street-charter" aria-label="Market Street charter"><h4>Market Street, 1954</h4><p>{report}</p></section>"#));
    }
    html += &rewards(city);
    html += &steps(city);
    html
}

fn button(action: &str, label: &str) -> String {
    format!(r#"<button type="button" class="plate-btn" data-action="{action}">{label}</button> "#)
}

/// What the player can take for a goal now.
fn rewards(city: &City) -> String {
    let Some(goal) = city.goals().unrewarded() else {
        return String::new();
    };
    let money = grouped(reward_money(city.population()), 0, 0);
    let mut buttons = button("reward-money", &format!("Take ${money}"));
    if city.goals().step() < STEPS {
        buttons += &button("reward-tools", "Take the next tools");
    }
    format!(
        r#"<h4>Reward</h4><p class="legend">The region thanks you for “{}”. Choose one:</p>{buttons}"#,
        title(goal)
    )
}

/// Whether tools come step by step, and which are next.
fn steps(city: &City) -> String {
    let step = city.goals().step();
    if !city.goals().is_step_by_step() {
        let text = "You have all tools. You can also get them step by step, as the city grows. What is built stays and works.";
        let button = button("grow-in-steps", "Get tools step by step");
        return format!(r#"<h4>Tools</h4><p class="legend">{text}</p>{button}"#);
    }
    let next: Vec<_> = tools_of(step + 1).collect();
    let text = if next.is_empty() {
        "You have all tools.".to_owned()
    } else {
        format!("Next tools: {}.", next.join(", "))
    };
    let button = button("grow-freely", "Get all tools now");
    format!(r#"<h4>Tools</h4><p class="legend">{text}</p>{button}"#)
}

fn tools_of(step: u32) -> impl Iterator<Item = &'static str> {
    let tools = TOOLS.iter().filter(move |it| step_of(it.tool) == step);
    tools.map(|it| it.label)
}

/// What the player reads after taking something for a goal.
pub fn taken(reward: Reward, result: Result<Goal, RewardRefusal>) -> Result<String, String> {
    match (result, reward) {
        (Ok(goal), Reward::Money) => Ok(format!("The region paid for “{}”.", title(goal))),
        (Ok(goal), Reward::Tools) => Ok(format!("New tools for “{}”.", title(goal))),
        (Err(RewardRefusal::NoGoal), _) => Err("There is no goal to thank you for.".to_owned()),
        (Err(RewardRefusal::HasTools), _) => Err("You have all tools already.".to_owned()),
    }
}

/// What the player reads after choosing how tools come.
pub fn chosen(is_step_by_step: bool) -> &'static str {
    if is_step_by_step {
        "Tools come step by step now."
    } else {
        "You have all tools now."
    }
}

/// What to tell players about goals that were reached after a tick.
pub fn reached_after(city: &City, tick: u64) -> Option<String> {
    let new = GOALS
        .into_iter()
        .filter(|&it| city.goals().reached(it).is_some_and(|at| at > tick));
    let new: Vec<_> = new.collect();
    let has_grown = new.iter().any(|it| !takes_a_year(*it));
    let titles: Vec<_> = new.into_iter().map(title).collect();
    let mut text = match titles.as_slice() {
        [] => return None,
        [one] => format!("Goal reached: {one}!"),
        all => format!("Goals reached: {}!", all.join(", ")),
    };
    if has_grown && city.goals().is_step_by_step() {
        let tools: Vec<_> = tools_of(city.goals().step()).collect();
        if !tools.is_empty() {
            text += &format!(" New tools: {}.", tools.join(", "));
        }
    }
    Some(text)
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
        let next = html.split("Reached").next().unwrap();
        assert!(!next.contains("Green city") && html.contains("Green city"));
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
        let mut growing = city.clone();
        growing.grow_step_by_step(true);
        let text = reached_after(&growing, 0).unwrap();
        assert!(text.contains(" New tools: Roundabout, "), "{text}");
        assert!(!reached_after(&growing, 50).unwrap().contains("New tools"));
    }

    #[test]
    fn players_choose_rewards_and_how_tools_come() {
        let mut city = with(serde_json::json!({
            "reached": [{ "goal": "work", "tick": 1 }], "underWay": [],
        }));
        let text = html(&city);
        assert!(text.contains("reward-money") && !text.contains("reward-tools"));
        assert!(text.contains("Work for everyone”") && text.contains("grow-in-steps"));
        city.grow_step_by_step(true);
        let text = html(&city);
        assert!(text.contains("reward-tools") && text.contains("grow-freely"));
        assert!(text.contains("Next tools: Roundabout"), "{text}");
        city.choose_reward(Reward::Tools).unwrap();
        let text = html(&city);
        assert!(!text.contains("reward-money"), "{text}");
        assert!(text.contains("Next tools: Apartment zone"), "{text}");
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
