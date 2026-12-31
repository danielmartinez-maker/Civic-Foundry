//! Fraud in city hall: what players notice, what they can do, and what it costs in votes.

use prism_city::city::City;
use prism_city::oversight::{BACK, BELIEVED, CLEAR, End, HONEST, LIED, PROOF, PROVEN, Scandal};

use super::elections::months;
use super::rows::{money, percent};

/// Votes that scandals cost, as players read them.
fn votes(share: f64) -> String {
    let count = percent(share);
    format!("{} of 100 votes", count.trim_end_matches('%'))
}

/// Auditors, and costs that nobody can explain.
pub fn status(city: &City) -> String {
    let settlement = &city.conditions().settlement;
    let gone = settlement.unexplained_cost;
    let price = money(city.auditors_price());
    let mut text = if gone > 0.0 {
        format!(
            "Last month the city paid {} that nobody can explain.",
            money(gone)
        )
    } else {
        "All costs of the last month are explained.".to_owned()
    };
    text += &if city.oversight().has_auditors() {
        format!(" Auditors look at the books for {price} each month.")
    } else {
        format!(" Auditors would cost {price} each month and find fraud before newspapers do.")
    };
    let distrust = city.oversight().distrust();
    if distrust >= 0.005 {
        text += &format!(
            " Scandals cost you {} now. People forget them with time, and sooner with auditors.",
            votes(distrust)
        );
    }
    text
}

fn left(city: &City, scandal: &Scandal) -> String {
    months((scandal.since + CLEAR).saturating_sub(city.tick))
}

/// The scandal of now, or how the last fraud ended. Empty if there never was any.
pub fn scandal(city: &City) -> String {
    let oversight = city.oversight();
    if let Some(it) = oversight.scandal() {
        let gone = money(it.taken);
        let left = left(city, &it);
        let proof = percent(PROOF);
        if it.denied {
            return format!(
                "Newspapers write that {gone} are gone, and you said that this is not true. Reporters find a proof within {left} with a chance of {proof}. That would cost {}.",
                votes(LIED)
            );
        }
        return format!(
            "Newspapers write that somebody in city hall took {gone}. If you admit it, you win {} back, and the city gets {}. If you deny it, you win {} back. But reporters find a proof within {left} with a chance of {proof}. That costs {} if you denied it, and {} if you say nothing.",
            votes(HONEST),
            money(it.taken * BACK),
            votes(BELIEVED),
            votes(LIED),
            votes(PROVEN)
        );
    }
    let Some(last) = oversight.last() else {
        return String::new();
    };
    ended(last.end, last.returned)
}

fn ended(end: End, returned: f64) -> String {
    let returned = money(returned);
    match end {
        End::Audited => format!(
            "Auditors found an official who took money. The city got {returned} back, and newspapers did not hear of it."
        ),
        End::Admitted => {
            format!("You admitted that an official took money. The city got {returned} back.")
        }
        End::Proven => {
            "Reporters found a proof that an official took money of the city.".to_owned()
        }
        End::Forgotten => {
            "Nobody could prove that money of the city was gone, and people talk of other things."
                .to_owned()
        }
    }
}

pub fn can_answer(city: &City) -> bool {
    city.oversight().scandal().is_some_and(|it| !it.denied)
}

/// What the player reads after an answer.
pub fn admitted(returned: f64) -> String {
    ended(End::Admitted, returned)
}

pub const DENIED: &str = "You said that no money is gone. Now reporters look for a proof.";

/// News of a scandal, until the mayor says something.
pub fn news(city: &City) -> Option<String> {
    let scandal = city.oversight().scandal().filter(|it| !it.denied)?;
    Some(format!(
        "Newspapers write that somebody in city hall took {}. Admit or deny it in the City panel.",
        money(scandal.taken)
    ))
}

/// What to tell players about a fraud that ended after a tick, and whether it is good. They
/// know what they admitted.
pub fn ended_after(city: &City, tick: u64) -> Option<(String, bool)> {
    let last = city.oversight().last().filter(|it| it.tick > tick)?;
    let is_known = last.end == End::Admitted;
    (!is_known).then(|| (ended(last.end, last.returned), last.end != End::Proven))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;

    fn town(oversight: &serde_json::Value) -> City {
        let mut save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        save["oversight"] = oversight.clone();
        City::load(save.to_string().as_bytes()).ok().unwrap()
    }

    #[test]
    fn players_read_what_nobody_can_explain() {
        let mut city = City::living().ok().unwrap();
        assert!(
            status(&city).starts_with("All costs of the last month are explained. Auditors would")
        );
        assert_eq!(scandal(&city), "");
        city.pay_auditors(true);
        assert!(status(&city).contains("Auditors look at the books for $"));
        let mut city = town(&serde_json::json!({ "fraud": { "since": 0, "taken": 0.0 } }));
        for _ in 0..100 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("that nobody can explain."), "{text}");
        let due = super::super::budget::cash_statement(&city);
        assert!(due.contains("nobody can explain"), "{due}");
    }

    #[test]
    fn players_answer_a_scandal_and_read_how_it_ends() {
        let mut city = town(&serde_json::json!({
            "scandal": { "since": 0, "taken": 900.0 }, "distrust": 0.05
        }));
        assert!(can_answer(&city));
        assert!(alerts(&city).iter().any(|it| it.name == "scandal"));
        let text = scandal(&city);
        assert!(
            text.contains(
                "took $900. If you admit it, you win 3 of 100 votes back, and the city gets $450."
            ),
            "{text}"
        );
        assert!(status(&city).contains("Scandals cost you 5 of 100 votes now."));
        let mut honest = city.clone();
        let text = admitted(honest.admit_fraud().unwrap());
        assert_eq!(text, scandal(&honest));
        assert_eq!(ended_after(&honest, 0), None, "players know that");
        city.deny_fraud().unwrap();
        assert!(!can_answer(&city) && news(&city).is_none());
        assert!(scandal(&city).contains("you said that this is not true"));
        for _ in 0..CLEAR {
            city.step().ok().unwrap();
        }
        assert!(ended_after(&city, 0).is_some());
        assert_eq!(ended_after(&city, city.tick), None);
    }
}
