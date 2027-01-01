//! The chronicle of a city, the newest year first.

use std::collections::BTreeMap;

use prism_city::chronicle::{
    Happening, LONGEST_NOTE, MOST_NOTES, NoteRefusal, TICKS_PER_YEAR, Year,
};
use prism_city::city::City;

use super::escape;
use super::rows::{integer, money, percent};

const TICKS_PER_MONTH: u64 = 50;

/// What a year of the chronicle has: how it ended, if it did, and what happened.
#[derive(Default)]
struct Entry<'a> {
    end: Option<&'a Year>,
    /// Each with what it says, as HTML.
    events: Vec<(u64, String)>,
}

/// A new city starts in the first year and month.
fn year_of(tick: u64) -> u64 {
    tick.saturating_sub(1) / TICKS_PER_YEAR + 1
}

fn month_of(tick: u64) -> u64 {
    tick.saturating_sub(1) % TICKS_PER_YEAR / TICKS_PER_MONTH + 1
}

fn text(happening: Happening) -> String {
    let text = match happening {
        Happening::Residents { people: 1 } => "The first residents live here",
        Happening::Residents { people } => {
            return format!("{} people live here", integer(f64::from(people)));
        }
        Happening::OpenSeatContinuity => "A new mayor took office on a continuity mandate",
        Happening::OpenSeatChange => "A challenger won the open mayoral seat",
        Happening::ElectionWon => "The mayor won the election",
        Happening::ElectionLost => "The mayor lost the election",
        Happening::VotePassed => "Residents voted yes in a referendum",
        Happening::VoteFailed => "Residents voted no in a referendum",
        Happening::Storm => "A storm came over the city",
        Happening::Flood => "There was a flood",
        Happening::Drought => "A drought began",
        Happening::Earthquake => "The earth shook",
        Happening::Emergency => "The city could not pay its bills for months",
        Happening::BondsUnpaid => "The city did not pay its bonds back",
        Happening::Transit => "The first transit line",
        Happening::Library => "The first library",
        Happening::Hotel => "The first hotel",
        Happening::Shelter => "The first shelter",
        Happening::CityHomes => "The first homes of the city",
        Happening::College => "The college was built",
        Happening::Stadium => "The stadium was built",
    };
    text.to_owned()
}

/// Why the player's note is not there.
pub fn why_not(refusal: NoteRefusal) -> String {
    match refusal {
        NoteRefusal::Empty => "Write something first.".to_owned(),
        NoteRefusal::TooLong => format!("A note has {LONGEST_NOTE} characters at most."),
        NoteRefusal::Full => {
            format!("The chronicle has {MOST_NOTES} notes. Take one out first.")
        }
        NoteRefusal::Unknown => "This note is not there any more.".to_owned(),
    }
}

/// How a year ended.
fn ended(year: &Year) -> String {
    let count = |value: u32| integer(f64::from(value));
    let mut parts = vec![
        format!("{} residents", count(year.people)),
        format!("{} with work", count(year.jobs)),
        money(year.cash),
    ];
    let approval = year.approval;
    parts.extend(approval.map(|it| format!("{} approve of the mayor", percent(it))));
    parts.join(" · ")
}

pub fn html(city: &City) -> String {
    let chronicle = city.chronicle();
    let mut years: BTreeMap<u64, Entry> = BTreeMap::new();
    for year in chronicle.years() {
        years.entry(year_of(year.tick)).or_default().end = Some(year);
    }
    for (tick, happening) in chronicle.events() {
        let year = years.entry(year_of(tick)).or_default();
        year.events.push((tick, text(happening)));
    }
    for (number, note) in chronicle.notes().iter().enumerate() {
        let year = years.entry(year_of(note.tick)).or_default();
        let text = escape(&note.text);
        year.events.push((
            note.tick,
            format!(
                r#"<q>{text}</q> <button type="button" data-remove-note="{number}" aria-label="Take out the note: {text}">Take out</button>"#
            ),
        ));
    }
    for year in years.values_mut() {
        // Notes come after what happened in the same tick.
        year.events.sort_by_key(|it| it.0);
    }
    if years.is_empty() {
        return r#"<p class="legend">Nothing has happened yet.</p>"#.to_owned();
    }
    let write = |(number, Entry { end, events }): (&u64, &Entry)| {
        let end = end.map_or_else(String::new, |it| {
            format!(r#"<p class="legend">{}</p>"#, ended(it))
        });
        let events: String = events
            .iter()
            .map(|(tick, it)| format!("<li>Month {}: {it}</li>", month_of(*tick)))
            .collect();
        let events = if events.is_empty() {
            events
        } else {
            format!("<ul>{events}</ul>")
        };
        format!("<h4>Year {number}</h4>{end}{events}")
    };
    years.iter().rev().map(write).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_and_years_start_at_one() {
        let date = |tick| (year_of(tick), month_of(tick));
        assert_eq!([date(0), date(50), date(51)], [(1, 1), (1, 1), (1, 2)]);
        assert_eq!([date(600), date(601)], [(1, 12), (2, 1)]);
    }

    #[test]
    fn notes_stand_among_what_happened_and_cannot_change_the_page() {
        let mut city = City::living().ok().unwrap();
        city.write_note("<b>Hello</b> & \"welcome\"").unwrap();
        let text = html(&city);
        assert!(!text.contains("<b>"), "{text}");
        assert!(text.contains("<q>&lt;b&gt;Hello"), "{text}");
        assert!(text.contains(r#"data-remove-note="0""#));
        for _ in 0..600 {
            city.step().unwrap();
        }
        city.write_note("Second").unwrap();
        let text = html(&city);
        assert!(text.find("Second").unwrap() < text.find("Hello").unwrap());
        city.remove_note(0).unwrap();
        assert!(!html(&city).contains("Hello"));
        assert_eq!(why_not(NoteRefusal::Empty), "Write something first.");
    }

    #[test]
    fn players_read_what_happened_and_the_newest_year_first() {
        let empty = City::starter().ok().unwrap();
        assert!(html(&empty).contains("Nothing has happened yet."));
        let mut city = City::living().ok().unwrap();
        for _ in 0..1_200 {
            city.step().ok().unwrap();
        }
        let text = html(&city);
        assert!(
            text.contains("<li>Month 1: 100 people live here</li>"),
            "{text}"
        );
        assert!(text.contains(" residents · ") && text.contains(" approve of the mayor"));
        let at = |part: &str| text.find(part).unwrap();
        assert!(at("<h4>Year 2</h4>") < at("<h4>Year 1</h4>"));
    }
}
