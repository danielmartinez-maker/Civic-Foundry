//! The college, where workers learn what better jobs need.

use crate::Invalid;
use prism_domain::training::{SavedCollege, SavedCourse, SavedTraining};
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::research::NoCollege;
use crate::roads::Roads;
use crate::zones::Zones;

pub const LABEL: &str = "College";
pub const CONSTRUCTION_COST: f64 = 90_000.0;
/// Each month, without any places.
const BUILDING_COST: f64 = 300.0;
/// Each month, for each place.
const COST_PER_PLACE: f64 = 10.0;
/// For how many it can be.
pub const PLACES: [u32; 3] = [20, 40, 80];
/// What the city can ask each student for in a month, in dollars.
pub const TUITIONS: [u32; 4] = [0, 5, 10, 20];
/// Nobody comes for so much.
const TOO_MUCH: f64 = 40.0;
/// The share of the workers who could take a course and like to.
const WILLING: f64 = 0.2;
/// How many times students come until they are done.
const ROUNDS_PER_COURSE: f64 = 3.0;
/// The share of the graduates who stop working between two rounds.
const RETIRING: f64 = 0.02;
/// More cannot be in any city.
const MOST_GRADUATES: f64 = 1e9;
/// How much more a graduate gets done than others.
const KNOW_HOW: f64 = 0.5;

pub const COURSES: [Course; 2] = [Course::Trades, Course::Degrees];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Course {
    /// From low to middle skills.
    Trades = 0,
    /// From middle to high skills.
    Degrees = 1,
}

impl Course {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trades => "Trades",
            Self::Degrees => "Degrees",
        }
    }
}

impl From<SavedCourse> for Course {
    fn from(saved: SavedCourse) -> Self {
        match saved {
            SavedCourse::Trades => Self::Trades,
            SavedCourse::Degrees => Self::Degrees,
        }
    }
}

impl From<Course> for SavedCourse {
    fn from(course: Course) -> Self {
        match course {
            Course::Trades => Self::Trades,
            Course::Degrees => Self::Degrees,
        }
    }
}

/// Not one of the numbers of places, or there is no college.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSuchPlaces;

/// Not one of the fees, or there is no college.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSuchFee;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct College {
    pub cell: usize,
    pub course: Course,
    pub places: u32,
    /// How many came the last time.
    pub students: f64,
    /// What each of them pays in a month, in dollars.
    pub tuition: u32,
    /// Whether those from poor homes come for free.
    pub scholarships: bool,
    /// How many of those who came the last time did not have to pay.
    pub helped: f64,
}

impl College {
    /// What fees pay of the upkeep each month. They never bring more than that.
    pub fn fees(&self) -> f64 {
        paid(self.tuition, self.students - self.helped, self.places)
    }

    /// What is left for the city to pay each month.
    pub fn cost(&self) -> f64 {
        upkeep(self.places) - self.fees()
    }
}

/// The share of the workers who are ready to come for a fee, of those who would for free, and
/// the share of these who do not have to pay it. `poor` is the share who get a scholarship.
fn ready(tuition: u32, poor: f64) -> (f64, f64) {
    let others = clamp01(1.0 - f64::from(tuition) / TOO_MUCH);
    if tuition == 0 || poor <= 0.0 {
        return (others, 0.0);
    }
    let all = poor + (1.0 - poor) * others;
    (all, poor / all)
}

/// The share of the students who do not have to pay a fee.
pub(crate) fn share_helped(tuition: u32, poor: f64) -> f64 {
    ready(tuition, poor).1
}

/// What so many students pay of the upkeep of so many places.
pub(crate) fn paid(tuition: u32, students: f64, places: u32) -> f64 {
    (f64::from(tuition) * students).min(upkeep(places))
}

/// What a college with so many places costs each month.
pub fn upkeep(places: u32) -> f64 {
    BUILDING_COST + COST_PER_PLACE * f64::from(places)
}

/// How much more a workforce gets done if this share of it are graduates, from 1.
pub(crate) fn know_how(share: f64) -> f64 {
    1.0 + KNOW_HOW * clamp01(share)
}

/// The college, if there is one, and all who learned there or in firms, or came with
/// skills, and still work.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Training {
    college: Option<College>,
    /// By course.
    graduates: [f64; 2],
    /// Whether the city helps people with skills to move here.
    recruits: bool,
    /// Whether the city pays firms that take apprentices.
    apprentices: bool,
    /// Whether the city pays graduates without a fitting job to stay.
    stay_grants: bool,
}

impl Training {
    /// `is_taken` tells where something else stands.
    pub(crate) fn load(
        saved: Option<SavedTraining>,
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
    ) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let college = saved.college.map(|it| {
            let cell = world
                .buildable_cell(it.x, it.y)
                .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
                .filter(|&cell| !is_taken(cell))
                .ok_or(Invalid("training"))?;
            let has_room = (0.0..=f64::from(it.places)).contains(&it.students);
            let is_fee = TUITIONS.contains(&it.tuition);
            let is_help = (0.0..=it.students).contains(&it.helped);
            if !PLACES.contains(&it.places) || !has_room || !is_fee || !is_help {
                return Err(Invalid("training"));
            }
            Ok(College {
                cell,
                course: it.course.into(),
                places: it.places,
                students: it.students,
                tuition: it.tuition,
                scholarships: it.scholarships,
                helped: it.helped,
            })
        });
        let is_count = |count: &f64| (0.0..=MOST_GRADUATES).contains(count);
        if !saved.graduates.iter().all(is_count) {
            return Err(Invalid("training"));
        }
        Ok(Self {
            college: college.transpose()?,
            graduates: saved.graduates,
            recruits: saved.recruits,
            apprentices: saved.apprentices,
            stay_grants: saved.stay_grants,
        })
    }

    /// `None` if there never was a college and nobody has more skills in another way.
    pub(crate) fn saved(&self, width: usize) -> Option<SavedTraining> {
        let college = self.college.map(|it| SavedCollege {
            x: (it.cell % width) as f64,
            y: (it.cell / width) as f64,
            course: it.course.into(),
            places: it.places,
            students: it.students,
            tuition: it.tuition,
            scholarships: it.scholarships,
            helped: it.helped,
        });
        (*self != Self::default()).then_some(SavedTraining {
            college,
            graduates: self.graduates,
            recruits: self.recruits,
            apprentices: self.apprentices,
            stay_grants: self.stay_grants,
        })
    }

    pub fn college(&self) -> Option<&College> {
        self.college.as_ref()
    }

    pub(crate) fn is_recruiting(&self) -> bool {
        self.recruits
    }

    pub(crate) fn recruit(&mut self, recruits: bool) {
        self.recruits = recruits;
    }

    pub(crate) fn has_apprentices(&self) -> bool {
        self.apprentices
    }

    pub(crate) fn pay_for_apprentices(&mut self, are_paid: bool) {
        self.apprentices = are_paid;
    }

    pub(crate) fn pays_to_stay(&self) -> bool {
        self.stay_grants
    }

    pub(crate) fn pay_to_stay(&mut self, are_paid: bool) {
        self.stay_grants = are_paid;
    }

    /// So many graduates of each course move to other cities.
    pub(crate) fn say_goodbye(&mut self, gone: [f64; 2]) {
        for (count, gone) in self.graduates.iter_mut().zip(gone) {
            *count = f64::max(0.0, *count - gone);
        }
    }

    /// So many more people know now what each course teaches.
    pub(crate) fn welcome(&mut self, came: [f64; 2]) {
        for (count, came) in self.graduates.iter_mut().zip(came) {
            *count += came;
        }
    }

    /// By course.
    pub fn graduates(&self) -> [f64; 2] {
        self.graduates
    }

    pub(crate) fn open(&mut self, cell: usize) {
        self.college = Some(College {
            cell,
            course: Course::Trades,
            places: PLACES[0],
            students: 0.0,
            tuition: 0,
            scholarships: false,
            helped: 0.0,
        });
    }

    /// What people learned stays with them.
    pub(crate) fn close(&mut self) {
        self.college = None;
    }

    pub(crate) fn plan(&mut self, course: Course, places: u32) -> Result<(), NoSuchPlaces> {
        let college = self.college.as_mut().ok_or(NoSuchPlaces)?;
        if !PLACES.contains(&places) {
            return Err(NoSuchPlaces);
        }
        college.course = course;
        college.places = places;
        college.students = college.students.min(f64::from(places));
        college.helped = college.helped.min(college.students);
        Ok(())
    }

    pub(crate) fn set_tuition(&mut self, dollars: u32) -> Result<(), NoSuchFee> {
        let college = self.college.as_mut().ok_or(NoSuchFee)?;
        if !TUITIONS.contains(&dollars) {
            return Err(NoSuchFee);
        }
        college.tuition = dollars;
        Ok(())
    }

    pub(crate) fn offer_scholarships(&mut self, are_offered: bool) -> Result<(), NoCollege> {
        let college = self.college.as_mut().ok_or(NoCollege)?;
        college.scholarships = are_offered;
        Ok(())
    }

    /// How large the share of the workers with the skill that a course needs is who like to
    /// take it for this fee, which the share of the `poor` does not have to pay. `workers` is
    /// how many have that skill. Those who learned do not come again.
    pub(crate) fn willing(&self, course: Course, workers: f64, tuition: u32, poor: f64) -> f64 {
        if workers <= 0.0 {
            return 0.0;
        }
        WILLING * ready(tuition, poor).0 * clamp01(1.0 - self.graduates[course as usize] / workers)
    }

    /// A round passes, in which so many students came. `workers` is how many have the skill
    /// that each course needs: there cannot be more graduates. The share of the `poor` does
    /// not have to pay.
    pub(crate) fn teach(&mut self, students: f64, workers: [f64; 2], poor: f64) {
        for count in &mut self.graduates {
            *count *= 1.0 - RETIRING;
        }
        if let Some(college) = &mut self.college {
            college.students = students.min(f64::from(college.places));
            college.helped = college.students * share_helped(college.tuition, poor);
            self.graduates[college.course as usize] += college.students / ROUNDS_PER_COURSE;
        }
        for (count, workers) in self.graduates.iter_mut().zip(workers) {
            *count = count.min(workers);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError, Cleared, PlaceRefusal};
    use crate::economy::labor::BySkill;

    fn json(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn position(city: &City, cell: usize) -> (f64, f64) {
        let width = city.world.terrain().grid.width;
        ((cell % width) as f64, (cell / width) as f64)
    }

    /// A living city with a college near its middle.
    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let cell = cells.into_iter().find(|&cell| {
            let (x, y) = position(&city, cell);
            city.place_college(x, y).is_ok()
        });
        (city, cell.unwrap())
    }

    fn run_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn those_who_come_three_times_are_done_and_some_retire() {
        let mut training = Training::default();
        training.open(0);
        training.teach(12.0, [100.0, 50.0], 0.0);
        assert_eq!(training.graduates(), [4.0, 0.0]);
        training.plan(Course::Degrees, 40).unwrap();
        training.teach(9.0, [100.0, 50.0], 0.0);
        let [trades, degrees] = training.graduates();
        assert!(close(trades, 3.92) && close(degrees, 3.0));
        training.close();
        training.teach(0.0, [100.0, 50.0], 0.0);
        assert!(close(training.graduates()[1], 2.94), "they stay");
        training.teach(0.0, [1.0, 0.0], 0.0);
        assert_eq!(training.graduates(), [1.0, 0.0], "others left the city");
    }

    #[test]
    fn fewer_want_to_learn_what_most_have_learned() {
        let mut training = Training::default();
        training.open(0);
        assert_eq!(training.willing(Course::Trades, 30.0, 0, 0.0), 0.2);
        training.teach(20.0, [30.0; 2], 0.0);
        training.teach(20.0, [30.0; 2], 0.0);
        training.teach(7.0, [15.0; 2], 0.0);
        assert_eq!(training.willing(Course::Trades, 30.0, 0, 0.0), 0.1);
        assert_eq!(training.willing(Course::Trades, 15.0, 0, 0.0), 0.0);
        assert_eq!(training.willing(Course::Degrees, 0.0, 0, 0.0), 0.0);
    }

    #[test]
    fn graduates_get_more_done() {
        assert_eq!(know_how(0.0), 1.0);
        assert_eq!(know_how(0.5), 1.25);
        assert_eq!(know_how(2.0), 1.5);
    }

    #[test]
    fn workers_travel_to_the_college_and_learn() {
        let (mut city, cell) = city();
        let mut other = city.clone();
        assert!(other.tear_down(cell).is_ok());
        let expected = city.student_forecast(Course::Trades, 20).unwrap();
        assert!((3.0..=20.0).contains(&expected), "{expected}");
        run_to(&mut city, 200);
        run_to(&mut other, 200);
        let students = city.training().college().unwrap().students;
        assert!(
            students > 0.0 && students <= expected + 2.0,
            "{students} of {expected}"
        );
        // The first firms only open now, so some of the first graduates left for other cities.
        let learned = city.training().graduates()[0] / (students / 3.0);
        assert!((0.9..=1.0).contains(&learned), "{learned}");
        // They may fill buses, but reports about residents do not count them.
        let ways = |city: &City| city.travel_report().of_residents();
        assert_eq!(ways(&city), ways(&other));
        assert!(
            city.street_journeys()
                .iter()
                .any(|it| it.destination == cell)
        );
        run_to(&mut city, 1000);
        let [trades, degrees] = city.training().graduates();
        assert!(trades > 2.0 * students && degrees == 0.0, "{trades}");
    }

    #[test]
    fn graduates_count_as_more_skilled_workers() {
        let (mut city, cell) = city();
        run_to(&mut city, 1000);
        let mut other = city.clone();
        other.tear_down(cell).unwrap();
        other.training = Training::default();
        run_to(&mut city, 1050);
        run_to(&mut other, 1050);
        let supply = |city: &City| city.economy().labor_report().unwrap().supply;
        let (BySkill { low, mid, high }, before) = (supply(&city), supply(&other));
        assert!(mid > before.mid, "{mid} and {}", before.mid);
        assert_eq!(low + mid, before.low + before.mid);
        assert_eq!(high, before.high);
    }

    #[test]
    fn firms_get_more_done_with_graduates() {
        // It takes a while until there are many of them.
        let (mut city, cell) = city();
        run_to(&mut city, 2000);
        let mut other = city.clone();
        other.tear_down(cell).unwrap();
        other.training = Training::default();
        // Later, other firms are open in one city than in the other.
        let made = |city: &mut City| {
            let before = city.economy().report(city.tick).industrial_output;
            run_to(city, 2250);
            city.economy().report(city.tick).industrial_output - before
        };
        let (with, without) = (made(&mut city), made(&mut other));
        assert!(with > without, "{with} and {without}");
    }

    #[test]
    fn a_college_costs_money_and_a_city_has_only_one() {
        let mut city = City::living().ok().unwrap();
        let bill = |city: &City| {
            let mut city = city.clone();
            run_to(&mut city, 150);
            city.last_settlement().service_operating_cost
        };
        let before = bill(&city);
        let cash = city.treasury.balance();
        let grid = city.world.terrain().grid;
        let mut built = (0..grid.len()).filter(|&cell| {
            let (x, y) = position(&city, cell);
            city.place_college(x, y).is_ok()
        });
        let cell = built.next().unwrap();
        assert_eq!(built.next(), None);
        assert_eq!(city.treasury.balance(), cash - CONSTRUCTION_COST);
        assert_eq!(bill(&city), before + 500.0);
        city.plan_courses(Course::Degrees, 80).unwrap();
        assert_eq!(bill(&city), before + 1100.0);

        let (x, y) = position(&city, cell);
        let hotel = city.place_hotel(crate::hotels::HotelKind::Hotel, x, y);
        assert_eq!(hotel, Err(PlaceRefusal::Occupied));
        assert_eq!(city.place_stadium(x, y), Err(PlaceRefusal::Occupied));
        assert_eq!(city.tear_down(cell), Ok(Cleared::College));
        assert_eq!(city.training().college(), None);
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".to_owned()).unwrap();
        let poor = json(&city);
        let refused = city.place_college(x, y);
        assert_eq!(refused, Err(PlaceRefusal::InsufficientFunds));
        assert_eq!(json(&city), poor);
    }

    #[test]
    fn a_fee_keeps_some_away_and_pays_for_a_part_of_the_college() {
        let (mut city, cell) = city();
        assert_eq!(city.set_tuition(7), Err(NoSuchFee));
        let free = city.tuition_forecast(0).unwrap();
        assert_eq!(free.saved, 0.0);
        let dear = city.tuition_forecast(20).unwrap();
        assert!(dear.students <= free.students && dear.saved > 0.0);
        let willing = |city: &City| city.student_forecast(Course::Trades, u32::MAX).unwrap();
        let before = willing(&city);
        assert_eq!(city.set_tuition(20), Ok(()));
        assert!(close(willing(&city), before / 2.0));
        run_to(&mut city, 250);
        let college = *city.training().college().unwrap();
        assert!(college.students > 0.0);
        let cost = upkeep(20) - 20.0 * college.students;
        assert!(close(college.cost(), cost));
        let loaded = City::load(&json(&city)).ok().unwrap();
        assert_eq!(loaded.training(), city.training());
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["training"]["college"]["tuition"] = 7.into();
        let refused = City::load(&serde_json::to_vec(&save).unwrap());
        assert_eq!(refused.err(), Some(CityError::Damaged("training")));
        city.tear_down(cell).unwrap();
        assert_eq!(city.set_tuition(0), Err(NoSuchFee));
        assert_eq!(city.tuition_forecast(0), None);
    }

    #[test]
    fn fees_never_bring_more_than_the_college_costs() {
        let college = College {
            cell: 0,
            course: Course::Trades,
            places: 80,
            students: 80.0,
            tuition: 20,
            scholarships: false,
            helped: 0.0,
        };
        assert_eq!(college.cost(), 0.0);
    }

    #[test]
    fn only_some_plans_are_possible() {
        let (mut city, cell) = city();
        assert_eq!(city.plan_courses(Course::Degrees, 40), Ok(()));
        assert_eq!(city.plan_courses(Course::Trades, 30), Err(NoSuchPlaces));
        let college = *city.training().college().unwrap();
        assert_eq!((college.course, college.places), (Course::Degrees, 40));
        let few = city.student_forecast(Course::Trades, 2).unwrap();
        assert!(close(few, 2.0), "no more than there are places: {few}");
        city.tear_down(cell).unwrap();
        assert_eq!(city.plan_courses(Course::Trades, 20), Err(NoSuchPlaces));
        assert_eq!(city.student_forecast(Course::Trades, 20), None);
    }

    #[test]
    fn a_loaded_city_with_a_college_goes_on_in_the_same_way() {
        let (mut city, cell) = city();
        run_to(&mut city, 450);
        let mut loaded = City::load(&json(&city)).ok().unwrap();
        assert_eq!(loaded.training(), city.training());
        assert!(loaded.training().graduates()[0] > 0.0);
        run_to(&mut city, 610);
        run_to(&mut loaded, 610);
        assert!(json(&city) == json(&loaded));
        city.tear_down(cell).unwrap();
        let loaded = City::load(&json(&city)).ok().unwrap();
        assert_eq!(loaded.training(), city.training(), "without the college");
    }

    #[test]
    fn cities_with_impossible_colleges_are_refused() {
        let (city, cell) = city();
        let save = serde_json::to_value(city.saved()).unwrap();
        let (x, y) = position(&city, cell);
        let load = |x: f64, course: &str, places: u32, students: f64, graduates: [f64; 2]| {
            let mut save = save.clone();
            save["training"] = serde_json::json!({
                "college": {
                    "x": x, "y": y, "course": course, "places": places, "students": students,
                },
                "graduates": graduates,
            });
            City::load(save.to_string().as_bytes()).map(|_| ())
        };
        let refused = Err(CityError::Damaged("training"));
        assert_eq!(load(x, "trades", 20, 20.0, [5.0, 0.5]), Ok(()));
        assert_eq!(load(-1.0, "trades", 20, 0.0, [0.0; 2]), refused);
        assert_eq!(load(x, "trades", 30, 0.0, [0.0; 2]), refused);
        assert_eq!(load(x, "degrees", 20, 20.5, [0.0; 2]), refused);
        assert_eq!(load(x, "degrees", 20, -1.0, [0.0; 2]), refused);
        assert_eq!(load(x, "degrees", 20, 0.0, [-1.0, 0.0]), refused);
        assert_eq!(load(x, "degrees", 20, 0.0, [0.0, 1e300]), refused);
        assert!(load(x, "magic", 20, 0.0, [0.0; 2]).is_err());
        let mut both = save.clone();
        both["stadium"] = serde_json::json!({ "x": x, "y": y, "price": 20 });
        assert!(City::load(both.to_string().as_bytes()).is_err());
    }

    #[test]
    fn with_a_scholarship_the_poor_come_as_if_it_were_free() {
        assert_eq!(ready(0, 0.5), (1.0, 0.0));
        assert_eq!(ready(20, 0.0), (0.5, 0.0));
        let (all, helped) = ready(20, 0.2);
        assert!((all - 0.6).abs() < 1e-12 && (helped - 0.2 / 0.6).abs() < 1e-12);
        let mut training = Training::default();
        assert_eq!(training.offer_scholarships(true), Err(NoCollege));
        training.open(7);
        training.set_tuition(20).unwrap();
        training.teach(12.0, [100.0; 2], 0.2);
        let college = training.college().unwrap();
        assert!((college.helped - 4.0).abs() < 1e-9);
        assert!((college.fees() - 160.0).abs() < 1e-9);
    }

    #[test]
    fn scholarships_bring_workers_from_poor_homes() {
        let mut city = city().0;
        run_to(&mut city, 200);
        city.set_tuition(20).unwrap();
        let without = city.tuition_forecast(20).unwrap();
        city.offer_scholarships(true).unwrap();
        let with = city.tuition_forecast(20).unwrap();
        assert!(city.poor_students() > 0.0);
        assert!(with.students > without.students && with.saved <= without.saved + 1e-9);
        run_to(&mut city, 450);
        let college = *city.training().college().unwrap();
        assert!(college.helped > 0.0 && college.helped < college.students);
        let mut loaded = City::load(&json(&city)).unwrap();
        assert_eq!(loaded.training(), city.training());
        run_to(&mut loaded, 600);
        run_to(&mut city, 600);
        assert_eq!(json(&loaded), json(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["training"]["college"]["helped"] = serde_json::json!(1000);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("training")));
    }
}
