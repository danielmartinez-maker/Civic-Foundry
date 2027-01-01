//! What firms ask of the mayor, and what each answer would change.

use prism_city::appeals::{
    Answer, Appeal, CONTINUANCE_FEE, ContinuanceRefusal, PROMISE_TICKS, TICKS_PER_APPEAL, Wish,
};
use prism_city::city::City;
use prism_city::petitions::Ending;

use super::elections::months;
use super::rows::percent;

/// Trust that is not worth talking about.
const LITTLE: f64 = 0.05;
/// In ticks.
const MONTH: f64 = 50.0;

fn name(wish: Wish) -> &'static str {
    match wish {
        Wish::ProfitTax => "a lower profit tax",
        Wish::PropertyTax => "lower property taxes for shops and industry",
        Wish::Utilities => "enough power and water",
        Wish::Freight => "better roads for deliveries",
    }
}

/// What the mayor has to do, and how it is now.
fn wish(city: &City, appeal: &Appeal) -> String {
    let now = percent(city.burden(appeal.wish));
    // Never less than they want, or players would think that it is enough.
    let target = percent((appeal.target * 100.0 + 1e-6).floor() / 100.0);
    match appeal.wish {
        Wish::ProfitTax => {
            format!("a profit tax of {target} at most. It is {now} now.")
        }
        Wish::PropertyTax => {
            format!(
                "property taxes of {target} at most for shops and industry. The higher one is {now} now."
            )
        }
        Wish::Utilities => {
            format!("no more than {target} of power or water missing. It is {now} now.")
        }
        Wish::Freight => {
            let target = (appeal.target * MONTH + 1e-6).floor();
            format!(
                "better roads, so that deliveries come no more than {target} ticks late on average. In the last months, it was {}.",
                crate::numbers::fixed(city.burden(appeal.wish) * MONTH, 0)
            )
        }
    }
}

/// What the panel says.
pub fn status(city: &City) -> String {
    let left = |until: u64| months(until.saturating_sub(city.tick));
    let Some(appeal) = city.appeals().open() else {
        let next = (city.tick / TICKS_PER_APPEAL + 1) * TICKS_PER_APPEAL;
        return format!(
            "Firms ask for nothing now. If taxes are high, power and water run short or deliveries come late, they can ask in {}.",
            left(next)
        );
    };
    let wish = wish(city, &appeal);
    if appeal.is_promised {
        return format!(
            "You promised firms {wish} You have {} left.",
            left(appeal.until)
        );
    }
    format!(
        "{} firms ask for {wish} Answer within {}. If you promise it, you have {} for it.",
        appeal.firms,
        left(appeal.until),
        months(PROMISE_TICKS)
    )
}

/// How far founders trust the mayor, and what residents think of it.
pub fn trust(city: &City) -> String {
    let trust = city.appeals().trust(city.tick);
    let mut text = if trust >= LITTLE {
        format!(
            "Firms trust you, so more people start one: {} of what is possible.",
            percent(trust)
        )
    } else if trust <= -LITTLE {
        format!(
            "Firms do not trust you, so fewer people start one: {} of what is possible.",
            percent(-trust)
        )
    } else {
        "Firms have no opinion of you.".to_owned()
    };
    let envy = city.appeals().envy(city.tick);
    if envy >= 0.001 {
        text += &format!(
            " You lose {}% of the votes, as residents miss services while firms got lower taxes.",
            crate::numbers::fixed(envy * 100.0, 1)
        );
    }
    text
}

pub fn can_answer(city: &City) -> bool {
    city.appeals().open().is_some_and(|it| !it.is_promised)
}

pub fn continuance_refusal(why: ContinuanceRefusal) -> &'static str {
    match why {
        ContinuanceRefusal::NoUnanswered => "No unanswered firm appeal.",
        ContinuanceRefusal::Expired => "The response deadline has passed.",
        ContinuanceRefusal::AlreadyContinued => {
            "Already continued. No further extension is allowed."
        }
        ContinuanceRefusal::InvalidDeadline => "The appeal has no verifiable filing deadline.",
        ContinuanceRefusal::InsufficientFunds => "There is not enough city cash for the $250 fee.",
    }
}

pub fn continuance_offer(city: &City, offer: Result<Appeal, ContinuanceRefusal>) -> String {
    match offer {
        Ok(appeal) => format!(
            "Pay {} for one written continuance. The new response deadline is tick {}.",
            crate::numbers::dollars(CONTINUANCE_FEE, 2),
            appeal.until
        ),
        Err(ContinuanceRefusal::AlreadyContinued) => city.appeals().open().map_or_else(
            || continuance_refusal(ContinuanceRefusal::AlreadyContinued).to_owned(),
            |appeal| {
                format!(
                    "Already continued. Answer by tick {}. No further extension is allowed.",
                    appeal.until
                )
            },
        ),
        Err(why) => continuance_refusal(why).to_owned(),
    }
}

/// What the player reads after promising something.
pub fn promised(appeal: &Appeal) -> String {
    format!("You promised firms {}.", name(appeal.wish))
}

/// What the player reads after declining.
pub fn declined(appeal: &Appeal) -> String {
    format!("You did not give firms {}.", name(appeal.wish))
}

/// News of an appeal, until the mayor answers it.
pub fn news(city: &City) -> Option<String> {
    let appeal = city.appeals().open().filter(|it| !it.is_promised)?;
    Some(format!(
        "{} firms ask for {}. Answer them in the Economy panel within {}.",
        appeal.firms,
        name(appeal.wish),
        months(appeal.until.saturating_sub(city.tick))
    ))
}

/// What to tell players about an appeal that ended after a tick, and whether it is good.
/// They know what they declined.
pub fn ended_after(city: &City, tick: u64) -> Option<(String, bool)> {
    let last = city.appeals().remembered().last();
    let Answer { wish, ending, .. } = last.filter(|it| it.tick > tick)?;
    let name = name(*wish);
    let text = match ending {
        Ending::Declined => return None,
        Ending::Kept => format!("Firms got {name}, as you promised. They trust you."),
        Ending::Ignored => format!("Nobody answered the firms that asked for {name}."),
        Ending::Broken => format!("You broke your promise of {name}. Firms trust you less."),
    };
    Some((text, *ending == Ending::Kept))
}

#[cfg(test)]
mod tests {
    use prism_city::profit_tax::ProfitRate;

    use super::*;
    use crate::alerts::alerts;

    #[test]
    fn players_read_what_firms_want_and_what_came_of_it() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("Firms ask for nothing now."));
        assert_eq!(trust(&city), "Firms have no opinion of you.");
        let set = |city: &mut City, share| {
            city.set_profit_tax(ProfitRate::new(share, false).unwrap());
        };
        let run = |city: &mut City, tick| {
            while city.tick < tick {
                city.step().unwrap();
            }
        };
        let has_news = |city: &City| alerts(city).iter().any(|it| it.name == "appeal");
        set(&mut city, 0.2);
        run(&mut city, 250);
        assert!(can_answer(&city) && has_news(&city));
        let text = status(&city);
        assert!(
            text.contains(" firms ask for a profit tax of 12% at most. It is 20% now."),
            "{text}"
        );
        let appeal = city.promise_appeal().unwrap();
        assert_eq!(promised(&appeal), "You promised firms a lower profit tax.");
        assert!(!can_answer(&city) && !has_news(&city));
        assert!(status(&city).contains("You have 6 months left."));
        set(&mut city, 0.1);
        run(&mut city, 300);
        let (text, is_good) = ended_after(&city, 299).unwrap();
        assert!(text.contains("as you promised") && is_good);
        assert_eq!(ended_after(&city, 300), None);
        let text = trust(&city);
        assert!(
            text.starts_with("Firms trust you") && text.contains("You lose "),
            "{text}"
        );
    }

    #[test]
    fn players_read_how_late_deliveries_come() {
        let mut city = City::living().ok().unwrap();
        while city.economy().freight().deliveries < 5 {
            city.step().unwrap();
        }
        let freight = city.economy().freight();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        let months =
            serde_json::json!([{ "delay": freight.delay, "deliveries": freight.deliveries }]);
        save["appeals"] = serde_json::json!({
            "open": {
                "wish": "freight",
                "firms": 9,
                "target": 0.25,
                "until": (city.tick + 60) / 50 * 50,
            },
            "freight": months,
        });
        let city = City::load(save.to_string().as_bytes()).ok().unwrap();
        let text = status(&city);
        assert!(
            text.contains("no more than 12 ticks late on average. In the last months, it was 0."),
            "{text}"
        );
        assert!(
            news(&city)
                .unwrap()
                .contains("ask for better roads for deliveries.")
        );
    }
}
