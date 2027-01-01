//! The college: what it teaches, for how many, and what that does for the city.

use prism_city::city::City;
use prism_city::college::{
    COURSES, College, Course, LABEL, NoSuchFee, NoSuchPlaces, PLACES, TUITIONS, upkeep,
};
use prism_city::research::{
    EFFORTS, Effort, NoCollege, PATENT_STAGES, PatentRefusal, PatentStage, boost, in_the_end,
    patent_remaining, price,
};

use super::Inspection;
use super::controls::{option, short_dollars};
use crate::numbers::{fixed, whole};
use crate::panels::budget::plural;
use crate::panels::rows::percent;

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
    if college.tuition > 0 {
        lines.push(format!(
            "Fees: ${} a month for each student, {} in all",
            college.tuition,
            short_dollars(college.fees())
        ));
        if college.helped > 0.0 {
            let helped = whole(college.helped);
            lines.push(format!("Students with a scholarship: {helped}"));
        }
    }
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

/// The form for what students pay. Empty for other cells.
pub fn tuition(city: &City, cell: usize) -> String {
    let college = city.training().college().filter(|it| it.cell == cell);
    let Some(college) = college else {
        return String::new();
    };
    let fees = TUITIONS.map(|fee| {
        let students = city.tuition_forecast(fee).map_or(0.0, |it| it.students);
        let saved = city.tuition_forecast(fee).map_or(0.0, |it| it.saved);
        let label = match fee {
            0 => format!("Free: about {} would come", whole(students)),
            _ => format!(
                "${fee} a month: about {}, who pay {}",
                whole(students),
                short_dollars(saved)
            ),
        };
        option(&fee.to_string(), &label, fee == college.tuition)
    });
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="tuition" aria-labelledby="tuition-heading"><h4 id="tuition-heading" tabindex="-1">Tuition fees</h4><p id="tuition-detail">Fees pay for a part of the upkeep, and never for more than all of it. Fewer workers want to come if they have to pay. With scholarships, those from poor homes ({} of all) come for free.</p><label class="field-row"><span>Fee</span><select data-testid="tuition-fee">{}</select></label><label class="field-row"><span>Poor homes</span><select data-testid="scholarships">{}{}</select></label><button type="button" class="plate-btn" data-testid="tuition-set" aria-describedby="tuition-detail">Set fee</button></section>"#,
        percent(city.poor_students()),
        fees.concat(),
        option("no", "Pay the fee, too", !college.scholarships),
        option("yes", "Get a scholarship", college.scholarships)
    )
}

/// What the player reads after a choice about scholarships.
pub fn helped(are_offered: bool) -> String {
    if are_offered {
        "Students from poor homes come for free now.".to_owned()
    } else {
        "Students from poor homes pay the fee now.".to_owned()
    }
}

/// What the player reads after changing the fee.
pub fn asked(fee: u32, result: Result<(), NoSuchFee>) -> Result<String, String> {
    match result {
        Ok(()) if fee == 0 => Ok("The college is free for students.".to_owned()),
        Ok(()) => Ok(format!("Students pay ${fee} a month.")),
        Err(NoSuchFee) => Err("That fee is not possible.".to_owned()),
    }
}

fn name(effort: Effort) -> &'static str {
    match effort {
        Effort::None => "None",
        Effort::Small => "Small",
        Effort::Large => "Large",
        Effort::Leading => "Leading",
    }
}

/// How much more factories make with so much knowledge.
fn gain(knowledge: f64) -> String {
    format!("{}%", fixed((boost(knowledge) - 1.0) * 100.0, 1))
}

/// The form for what the college finds out. Empty for other cells.
pub fn research(city: &City, cell: usize) -> String {
    let college = city.training().college();
    if college.is_none_or(|it| it.cell != cell) {
        return String::new();
    }
    let research = city.research();
    let efforts = EFFORTS.map(|effort| {
        let label = match effort {
            Effort::None => "None".to_owned(),
            _ => format!(
                "{}: {} each month, {} in the end",
                name(effort),
                short_dollars(price(effort)),
                gain(in_the_end(effort))
            ),
        };
        option(name(effort), &label, effort == research.effort())
    });
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="research" aria-labelledby="research-heading"><h4 id="research-heading" tabindex="-1">Research</h4><p id="research-detail">Factories make {} more now, thanks to research. It takes years until all of an effort shows, and years until it is forgotten.</p><label class="field-row"><span>Effort</span><select data-testid="research-effort">{}</select></label><button type="button" class="plate-btn" data-testid="research-fund" aria-describedby="research-detail">Set research</button></section>"#,
        gain(research.knowledge()),
        efforts.concat()
    )
}

/// The historical record is also available from Economy after a college closes.
pub fn patent_register(city: &City) -> String {
    let research = city.research();
    let mut records = String::new();
    for (stage, filed_at) in research.patents() {
        let terms = stage.terms();
        let remaining = patent_remaining(filed_at, city.tick);
        let status = if remaining == 0 {
            "Expired patent; public disclosure retained".to_owned()
        } else {
            format!("Active patent: {remaining} ticks remaining")
        };
        records.push_str(&format!(
            r#"<p data-testid="research-patent-record"><strong>{}</strong>: filed at tick {}; fee {}. {}.</p>"#,
            terms.label, filed_at, short_dollars(terms.fee), status,
        ));
    }
    if records.is_empty() {
        return records;
    }
    format!(
        r#"<div data-testid="research-patent-register"><p><strong>{}% retained</strong> knowledge from public disclosures. It remains even after patent expiry or college closure.</p>{records}</div>"#,
        whole(research.published_floor() * 100.0)
    )
}

fn patent_refusal(refusal: PatentRefusal) -> &'static str {
    match refusal {
        PatentRefusal::NoCollege => "A college is required to file.",
        PatentRefusal::AlreadyFiled => "This milestone was already filed.",
        PatentRefusal::OutOfOrder => "File the prior milestone first.",
        PatentRefusal::Knowledge => "More research must be earned before filing.",
        PatentRefusal::SameTick => "Advance time before the next filing.",
        PatentRefusal::InsufficientFunds => "The city cannot pay the filing fee.",
    }
}

/// One next milestone; quotes and reasons come from the city owner.
pub fn research_patents(city: &City, cell: usize) -> String {
    if city
        .training()
        .college()
        .is_none_or(|college| college.cell != cell)
    {
        return String::new();
    }
    let catalog = patent_register(city);
    let current = city.research().knowledge();
    let next = city.research().next_patent().map_or_else(
        || "<p>All three public disclosures have been filed.</p>".to_owned(),
        |stage| {
            let terms = stage.terms();
            let action = match city.patent_quote(stage) {
                Ok(_) => format!(
                    r#"<button class="plate-btn" type="button" data-testid="research-file-patent" data-patent="{}" aria-describedby="research-patent-quote">File research patent</button>"#,
                    terms.label,
                ),
                Err(refusal) => format!("<p>{}</p>", patent_refusal(refusal)),
            };
            format!(
                r#"<p id="research-patent-quote">Next: {}. Requires {}% knowledge; currently {}%. One-time fee {}. Keeps at least {}% knowledge after filing.</p>{action}"#,
                terms.label, whole(terms.threshold * 100.0), fixed(current * 100.0, 1),
                short_dollars(terms.fee), whole(terms.floor * 100.0)
            )
        },
    );
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="research-patents" aria-labelledby="research-patents-heading"><h4 id="research-patents-heading" tabindex="-1">Research patents</h4><p>File earned research to publish it. The patent term is 20 simulated years; documentation remains public afterwards. Filing does not grant knowledge or royalties.</p>{catalog}{next}</section>"#
    )
}

pub fn patent_stage(label: &str) -> Option<PatentStage> {
    PATENT_STAGES
        .into_iter()
        .find(|stage| stage.terms().label == label)
}

pub fn patent_filed(
    stage: PatentStage,
    result: Result<f64, PatentRefusal>,
) -> Result<String, String> {
    result
        .map(|fee| format!("{} filed for {}.", stage.terms().label, short_dollars(fee)))
        .map_err(|refusal| patent_refusal(refusal).to_owned())
}

/// The effort with this name.
pub fn effort(label: &str) -> Option<Effort> {
    EFFORTS.into_iter().find(|it| name(*it) == label)
}

/// What the player reads after changing the research.
pub fn funded(effort: Effort, result: Result<(), NoCollege>) -> Result<String, String> {
    match result {
        Ok(()) if effort == Effort::None => Ok(
            "The city no longer pays for research. Unpublished knowledge fades slowly.".to_owned(),
        ),
        Ok(()) => Ok(format!(
            "The city pays {} each month for research.",
            short_dollars(price(effort))
        )),
        Err(NoCollege) => Err("There is no college for research.".to_owned()),
    }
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
        "College: ${:.2} upkeep each month, part of the operating bill.{} {}.",
        upkeep(college.places),
        if college.tuition > 0 {
            format!(" Students pay {} of it.", short_dollars(college.fees()))
        } else {
            String::new()
        },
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
        super::super::cell(city, cell).lines.join("\n")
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
    fn players_see_what_research_costs_and_brings() {
        let (mut city, cell) = city();
        let form = research(&city, cell);
        for part in [
            "Factories make 0.0% more now",
            r#"<option value="None" selected="">None</option>"#,
            r#"<option value="Small">Small: $1,500 each month, 2.4% in the end</option>"#,
        ] {
            assert!(form.contains(part), "{part} is not in {form}");
        }
        assert_eq!(research(&city, 0), "", "elsewhere");
        let leading = effort("Leading").unwrap();
        assert_eq!(effort("Magic"), None);
        let result = funded(leading, city.fund_research(leading));
        let paid = "The city pays $9,000 each month for research.";
        assert_eq!(result, Ok(paid.to_owned()));
        run_to(&mut city, 1050);
        let form = research(&city, cell);
        assert!(form.contains(r#"<option value="Leading" selected="""#));
        assert!(!form.contains("Factories make 0.0%"), "{form}");
    }

    #[test]
    fn players_see_what_a_fee_brings_before_they_ask_for_it() {
        let (mut city, cell) = city();
        let form = tuition(&city, cell);
        assert!(form.contains(r#"<option value="0" selected="">Free: about "#));
        assert!(form.contains("$20 a month: about "), "{form}");
        assert_eq!(tuition(&city, 0), "", "elsewhere");
        let result = asked(20, city.set_tuition(20));
        assert_eq!(result, Ok("Students pay $20 a month.".to_owned()));
        assert!(asked(21, city.set_tuition(21)).is_err());
        run_to(&mut city, 200);
        let lines = college(&city, city.training().college().unwrap()).lines;
        let fees = "Fees: $20 a month for each student, $";
        assert!(lines.iter().any(|it| it.starts_with(fees)), "{lines:?}");
        assert!(accounts(&city).unwrap().contains(" Students pay $"));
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
