//! What residents ask of the mayor, and what each answer would change.

use prism_city::city::City;
use prism_city::opinion::{Concern, Opinion};
use prism_city::petitions::{Ending, Memory, PROMISE_TICKS, Petition, TICKS_PER_PETITION};

use super::elections::{months, share};
use super::opinion;
use super::rows::{Row, percent, rows_html};
use crate::numbers::grouped;

/// What the mayor can do for it.
pub(super) fn hint(about: Concern) -> &'static str {
    match about {
        Concern::Safety => "Fire and police stations nearby help.",
        Concern::Health => "Clinics and hospitals nearby help.",
        Concern::Schools => "Schools nearby with free seats help.",
        Concern::Waste => "Waste depots nearby with free trucks and space help.",
        Concern::Supply => "More power stations and water plants help.",
        Concern::Travel => "Shorter ways, less traffic and more transit help.",
        Concern::Parks => "Parks within a walk of homes help.",
        Concern::Taxes => "Lower taxes on homes and cheaper water help.",
        Concern::Work | Concern::Homes => "",
    }
}

pub(super) fn support(opinion: Option<Opinion>) -> String {
    let votes = opinion.map_or((0.0, 0.0), |it| (it.votes_for, it.votes_against));
    share(votes.0, votes.0 + votes.1)
}

/// How satisfied those who asked are now.
fn now(city: &City, petition: &Petition) -> String {
    let opinion = city.public_opinion();
    let here = opinion
        .districts
        .iter()
        .find(|it| it.0 == petition.district);
    let satisfied = here.map_or(0.0, |it| it.1.of(petition.about).satisfaction);
    // Never more than there is, or it would look like enough when it is not.
    percent((satisfied * 100.0 + 1e-6).floor() / 100.0)
}

fn wish(city: &City, petition: &Petition) -> String {
    let name = opinion::name(petition.about);
    let target = percent(petition.target);
    format!(
        "satisfied with {name} at {target}, and are at {} now. {}",
        now(city, petition),
        hint(petition.about)
    )
}

/// What the panel says.
pub fn status(city: &City) -> String {
    let left = |until: u64| months(until.saturating_sub(city.tick));
    let Some(petition) = city.petitions().open() else {
        let next = (city.tick / TICKS_PER_PETITION + 1) * TICKS_PER_PETITION;
        return format!(
            "Nobody asks for anything now. If a district lacks something, it can ask in {}.",
            left(next)
        );
    };
    let district = petition.district + 1;
    let signed = grouped(petition.signed as f64, 0, 0);
    let wish = wish(city, &petition);
    if petition.is_promised {
        return format!(
            "You promised residents of district {district} that they will be {wish} You have {} left.",
            left(petition.until)
        );
    }
    format!(
        "{signed} residents of district {district} signed a petition. They want to be {wish} Answer within {}. If you promise it, you have {} for it.",
        left(petition.until),
        months(PROMISE_TICKS)
    )
}

/// How residents would vote today after each way in which the petition can end. Empty
/// without one.
pub fn votes(city: &City) -> String {
    let Some(petition) = city.petitions().open() else {
        return String::new();
    };
    let ends = if petition.is_promised {
        vec![
            ("If you keep the promise", Ending::Kept),
            ("If you break it", Ending::Broken),
        ]
    } else {
        vec![
            ("If you promise it and keep the promise", Ending::Kept),
            ("If you promise it and break the promise", Ending::Broken),
            ("If you decline", Ending::Declined),
            ("If you do not answer", Ending::Ignored),
        ]
    };
    let row = |(label, ending)| Row::new(label, support(city.votes_after(ending)));
    let rows: Vec<_> = ends.into_iter().map(row).collect();
    format!(
        r#"<p class="legend">Votes for you in the whole city, if it voted today:</p>{}"#,
        rows_html(&rows)
    )
}

/// How the others since the last election ended. `None` if there were none.
pub fn past(city: &City) -> Option<String> {
    let remembered = city.petitions().remembered().iter();
    let ends = remembered.map(|it| {
        let ending = match it.ending {
            Ending::Kept => "promise kept",
            Ending::Declined => "declined",
            Ending::Ignored => "not answered",
            Ending::Broken => "promise broken",
        };
        let name = opinion::name(it.about);
        format!("{name} in district {}: {ending}", it.district + 1)
    });
    let ends: Vec<_> = ends.collect();
    (!ends.is_empty()).then(|| {
        format!(
            "Residents remember until the next election: {}.",
            ends.join("; ")
        )
    })
}

pub fn can_answer(city: &City) -> bool {
    city.petitions().open().is_some_and(|it| !it.is_promised)
}

/// What the player reads after promising something.
pub fn promised(petition: &Petition) -> String {
    format!(
        "You promised district {} to do something about {}.",
        petition.district + 1,
        opinion::name(petition.about)
    )
}

/// What the player reads after declining.
pub fn declined(petition: &Petition) -> String {
    format!(
        "You declined the petition of district {} about {}.",
        petition.district + 1,
        opinion::name(petition.about)
    )
}

/// News of a petition, until the mayor answers it.
pub fn news(city: &City) -> Option<String> {
    let petition = city.petitions().open().filter(|it| !it.is_promised)?;
    Some(format!(
        "Residents of district {} signed a petition about {}. Answer it in the City panel within {}.",
        petition.district + 1,
        opinion::name(petition.about),
        months(petition.until.saturating_sub(city.tick))
    ))
}

/// What to tell players about a petition that ended after a tick, and whether it is good.
/// They know what they declined.
pub fn ended_after(city: &City, tick: u64) -> Option<(String, bool)> {
    let last = city.petitions().remembered().last();
    let Memory {
        district,
        about,
        ending,
        ..
    } = last.filter(|it| it.tick > tick)?;
    let (district, name) = (district + 1, opinion::name(*about));
    let text = match ending {
        Ending::Declined => return None,
        Ending::Kept => {
            format!("You kept your promise about {name}. District {district} will remember it.")
        }
        Ending::Ignored => {
            format!("Nobody answered the petition of district {district} about {name}.")
        }
        Ending::Broken => {
            format!("You broke your promise about {name}. District {district} will remember it.")
        }
    };
    Some((text, *ending == Ending::Kept))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;

    fn at(tick: u64) -> City {
        let mut city = City::living().ok().unwrap();
        run(&mut city, tick);
        city
    }

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn has_news(city: &City) -> bool {
        alerts(city).iter().any(|it| it.name == "petition")
    }

    #[test]
    fn players_read_what_is_asked_and_what_each_answer_does() {
        let mut city = at(150);
        let quiet =
            "Nobody asks for anything now. If a district lacks something, it can ask in 1 month.";
        assert_eq!(status(&city), quiet);
        assert!(!can_answer(&city) && !has_news(&city));
        assert_eq!(votes(&city), "");
        run(&mut city, 200);
        assert!(can_answer(&city) && has_news(&city));
        let text = status(&city);
        let kept = support(city.votes_after(Ending::Kept));
        let broken = support(city.votes_after(Ending::Broken));
        let declined = support(city.votes_after(Ending::Declined));
        assert!(kept != broken && kept != declined);
        for part in [
            "43 residents of district 1 signed a petition.",
            "satisfied with parks at 50%, and are at 0% now.",
            "Parks within a walk of homes help.",
            "Answer within 2 months. If you promise it, you have 8 months for it.",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        let rows = votes(&city);
        for (label, share) in [
            ("If you promise it and keep the promise", kept),
            ("If you decline", declined),
        ] {
            let row = rows_html(&[Row::new(label, share)]);
            let row = row.trim_start_matches(r#"<div class="economy-grid">"#);
            let row = row.trim_end_matches("</div>");
            assert!(rows.contains(row), "{row}: {rows}");
        }
        let petition = city.promise_petition().unwrap();
        let done = "You promised district 1 to do something about parks.";
        assert_eq!(promised(&petition), done);
        let text = status(&city);
        assert!(text.contains("You have 8 months left."), "{text}");
        let rows = votes(&city);
        assert!(rows.contains("If you break it") && !rows.contains("decline"));
        assert!(!can_answer(&city) && !has_news(&city));
    }

    #[test]
    fn players_hear_how_a_petition_ended() {
        let mut city = at(300);
        let (text, is_good) = ended_after(&city, 299).unwrap();
        assert_eq!(
            text,
            "Nobody answered the petition of district 1 about parks."
        );
        assert!(!is_good);
        assert_eq!(ended_after(&city, 300), None, "old news");
        let before =
            "Residents remember until the next election: parks in district 1: not answered.";
        assert_eq!(past(&city).unwrap(), before);
        run(&mut city, 400);
        let petition = city.decline_petition().unwrap();
        let done = "You declined the petition of district 1 about waste collection.";
        assert_eq!(declined(&petition), done);
        assert_eq!(ended_after(&city, 300), None);
        assert!(past(&city).unwrap().contains("declined"));
    }
}
