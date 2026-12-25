//! The college: what it teaches, for how many, and what that does for the city.

use prism_city::city::City;
use prism_city::college::{COURSES, College, Course, LABEL, NoSuchPlaces, PLACES, upkeep};

use super::Inspection;
use super::controls::{option, short_dollars};
use crate::numbers::whole;
use crate::panels::budget::plural;

/// The college in a cell that has it.
pub fn college(city: &City, college: &College) -> Inspection {
    let mut lines = vec![
        format!(
            "Teaches: {}, with {} places",
            college.course.label().to_lowercase(),
            college.places
        ),
        format!(
            "Students the last time: {}, with classes every 2 months",
            whole(college.students)
        ),
        format!(
            "Upkeep: {} each month",
            short_dollars(upkeep(college.places))
        ),
        learned(city),
    ];
    let more = city.economy().know_how() - 1.0;
    if more > 0.0 {
        lines.push(format!(
            "With them, firms that lack staff get {}% more done.",
            whole(more * 100.0)
        ));
    }
    if !city.can_be_reached(college.cell) {
        lines.push("No open street leads from here out of the city.".to_owned());
    }
    Inspection {
        kind: "college",
        title: LABEL.to_owned(),
        lines,
    }
}

fn learned(city: &City) -> String {
    let [trades, degrees] = city.training().graduates().map(whole);
    format!("Graduates who work: {trades} with a trade, {degrees} with a degree")
}

/// Jobs that nobody can do who is without work and has not learned what a course teaches.
fn open_jobs(city: &City, course: Course) -> Option<u64> {
    let missing = city.economy().labor_report()?.skill_shortage_vacancies;
    Some(match course {
        Course::Trades => missing.mid,
        Course::Degrees => missing.high,
    })
}

/// The form for what the college teaches. Empty for other cells.
pub fn courses(city: &City, cell: usize) -> String {
    let college = city.training().college().filter(|it| it.cell == cell);
    let Some(college) = college else {
        return String::new();
    };
    let courses = COURSES.map(|course| {
        let willing = city.student_forecast(course, u32::MAX).unwrap_or(0.0);
        let jobs = open_jobs(city, course).map_or_else(String::new, |jobs| {
            format!(
                ", {} for them",
                plural(jobs as usize, "open job", "open jobs")
            )
        });
        let label = format!(
            "{}: about {} would come{jobs}",
            course.label(),
            whole(willing)
        );
        option(course.label(), &label, course == college.course)
    });
    let places = PLACES.map(|places| {
        let label = format!(
            "{places} places: {} each month",
            short_dollars(upkeep(places))
        );
        option(&places.to_string(), &label, places == college.places)
    });
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="college" aria-labelledby="college-heading"><h4 id="college-heading" tabindex="-1">Courses</h4><p id="college-detail">Workers come if a street leads here from their homes, also those who have a job. After coming three times, they can do better jobs, and firms that lack staff get more done with them.</p><label class="field-row"><span>Course</span><select data-testid="college-course">{}</select></label><label class="field-row"><span>Places</span><select data-testid="college-places">{}</select></label><button type="button" class="plate-btn" data-testid="college-set-courses" aria-describedby="college-detail">Set courses</button></section>"#,
        courses.concat(),
        places.concat()
    )
}

/// The course with this label.
pub fn course(label: &str) -> Option<Course> {
    COURSES.into_iter().find(|it| it.label() == label)
}

/// What the player reads after changing the courses.
pub fn planned(
    course: Course,
    places: u32,
    result: Result<(), NoSuchPlaces>,
) -> Result<String, String> {
    match result {
        Ok(()) => Ok(format!(
            "The college teaches {} now, with {places} places.",
            course.label().to_lowercase()
        )),
        Err(NoSuchPlaces) => Err("That number of places is not possible.".to_owned()),
    }
}

/// The line about it in the budget, if there is one.
pub fn accounts(city: &City) -> Option<String> {
    let college = city.training().college()?;
    Some(format!(
        "College: ${:.2} upkeep each month, part of the operating bill. {}.",
        upkeep(college.places),
        learned(city)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::news::News;
    use crate::panels::budget;
    use crate::preview;
    use crate::scene::art::{Catalog, Kind};
    use crate::scene::sprites::Stand;
    use crate::search::search;
    use crate::tools::{TOOLS, ToolSpec, drag};

    fn tool(id: &str) -> &'static ToolSpec {
        TOOLS.iter().find(|it| it.id == id).expect("a tool")
    }

    /// A city with a college near its middle.
    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let build = |cell: &usize| drag(&mut city, tool("college"), [*cell, *cell]).is_ok();
        let cell = cells.into_iter().find(build).expect("room for a college");
        (city, cell)
    }

    fn run_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn text(city: &City, cell: usize) -> String {
        super::super::cell(&mut city.clone(), cell).lines.join("\n")
    }

    #[test]
    fn players_see_what_the_college_does() {
        let (mut city, cell) = city();
        let shown = text(&city, cell);
        for part in [
            "Teaches: trades, with 20 places",
            "Students the last time: 0, with classes every 2 months",
            "Upkeep: $500 each month",
            "Graduates who work: 0 with a trade, 0 with a degree",
        ] {
            assert!(shown.contains(part), "{part}: {shown}");
        }
        assert!(!shown.contains("more done"), "{shown}");
        run_to(&mut city, 1050);
        let shown = text(&city, cell);
        let trades = whole(city.training().graduates()[0]);
        let line = format!("Graduates who work: {trades} with a trade, 0 with a degree");
        assert!(trades != "0" && shown.contains(&line), "{line}: {shown}");
        let more = whole((city.economy().know_how() - 1.0) * 100.0);
        let line = format!("With them, firms that lack staff get {more}% more done.");
        assert!(shown.contains(&line), "{line}: {shown}");
    }

    #[test]
    fn players_see_what_each_choice_brings_before_they_make_it() {
        let (mut city, cell) = city();
        run_to(&mut city, 200);
        let form = courses(&city, cell);
        let missing = city.economy().labor_report().unwrap();
        let missing = missing.skill_shortage_vacancies;
        let trades = whole(city.student_forecast(Course::Trades, 80).unwrap());
        let choice = format!(
            r#"<option value="Trades" selected="">Trades: about {trades} would come, {} open jobs for them</option>"#,
            missing.mid
        );
        assert!(form.contains(&choice), "{choice} is not in {form}");
        let choice = format!("{} open jobs for them", missing.high);
        assert!(form.contains(&choice), "{choice} is not in {form}");
        let choice = r#"<option value="40">40 places: $700 each month</option>"#;
        assert!(form.contains(choice), "{choice} is not in {form}");
        assert_eq!(courses(&city, 0), "", "elsewhere");

        let degrees = course("Degrees").unwrap();
        assert_eq!(course("Magic"), None);
        let result = planned(degrees, 40, city.plan_courses(degrees, 40));
        let done = "The college teaches degrees now, with 40 places.";
        assert_eq!(result, Ok(done.to_owned()));
        let form = courses(&city, cell);
        assert!(form.contains(r#"<option value="Degrees" selected="""#));
        assert!(form.contains(r#"<option value="40" selected="""#));
        let result = planned(degrees, 41, city.plan_courses(degrees, 41));
        let refused = "That number of places is not possible.";
        assert_eq!(result, Err(refused.to_owned()));
    }

    #[test]
    fn the_budget_names_what_the_college_costs() {
        let (mut city, _) = city();
        run_to(&mut city, 200);
        let cash = budget::cash_statement(&city);
        let line = "College: $500.00 upkeep each month, part of the operating bill.";
        assert!(cash.contains(line), "{cash}");
        assert!(
            cash.contains("$0.00 · Net $0.00 · 0 postings</dd></dl>"),
            "everything is classified: {cash}"
        );
    }

    #[test]
    fn a_college_is_found_and_players_know_what_building_and_removing_it_does() {
        let (city, cell) = city();
        let found = search(&city, &News::default(), "college");
        assert!(found.shown.iter().any(|it| it.title == "College"));
        let before = City::living().ok().unwrap();
        let shown = preview::of(&before, tool("college"), [cell, cell]).unwrap();
        let people = whole(city.student_forecast(Course::Trades, 20).unwrap());
        let expected = format!("College, about {people} workers would come now: $90,000");
        assert_eq!(shown.text, expected);
        let shown = format!("{:?}", preview::of(&city, tool("bulldoze"), [cell, cell]));
        assert!(shown.contains("Remove college: free"), "{shown}");
    }

    #[test]
    fn a_college_is_drawn_and_stands_on_level_ground() {
        let (mut city, cell) = city();
        let art = Catalog::rich();
        let pictures = art.of(Kind::College);
        assert_ne!(pictures[0], art.of(Kind::Stadium)[0]);
        let count = |city: &City| {
            let stand = Stand {
                city,
                art: &art,
                turn: 0,
            };
            let objects = stand.objects();
            let sheet = pictures[0].sheet;
            objects
                .iter()
                .filter(|it| it.picture.sheet == sheet)
                .count()
        };
        assert_eq!(count(&city), 1);
        city.tear_down(cell).unwrap();
        assert_eq!(count(&city), 0);
    }

    #[test]
    fn students_on_their_way_are_not_shopping() {
        let (mut city, cell) = city();
        run_to(&mut city, 200);
        let mut journeys = city.street_journeys().iter();
        let there = journeys.find(|it| it.destination == cell).unwrap();
        let errand = crate::streets::errand(&city, there.purpose, cell);
        assert_eq!(errand, "class");
    }
}
