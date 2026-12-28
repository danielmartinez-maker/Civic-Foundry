//! The college of a city, and the workers who learn there.

use super::{City, PlaceRefusal, pools};
use crate::college::{
    CONSTRUCTION_COST, COURSES, Course, LABEL, NoSuchFee, NoSuchPlaces, Training, paid,
    share_helped,
};
use crate::economy::labor::WORKING;
use crate::festivals::{Draw, audience};
use crate::research::NoCollege;

/// What a fee would do today.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TuitionForecast {
    pub students: f64,
    /// What they would pay of the upkeep each month.
    pub saved: f64,
}

impl City {
    /// The college, and what workers learned.
    pub fn training(&self) -> &Training {
        &self.training
    }

    /// Whether the college is in this cell.
    pub(super) fn has_college_at(&self, cell: usize) -> bool {
        self.training.college().is_some_and(|it| it.cell == cell)
    }

    /// Builds it at these coordinates and pays for it.
    pub(super) fn do_place_college(&mut self, x: f64, y: f64) -> Result<(), PlaceRefusal> {
        if self.training.college().is_some() {
            return Err(PlaceRefusal::OnlyOne);
        }
        let cell = self.free_cell(x, y)?;
        self.treasury
            .try_debit(CONSTRUCTION_COST, format!("Build {LABEL}"))
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.training.open(cell);
        Ok(())
    }

    /// Changes what it teaches, and for how many.
    pub(super) fn do_plan_courses(
        &mut self,
        course: Course,
        places: u32,
    ) -> Result<(), NoSuchPlaces> {
        self.training.plan(course, places)
    }

    /// How many people would come today, if all of them find a way. `None` without a
    /// college.
    pub fn student_forecast(&self, course: Course, places: u32) -> Option<f64> {
        let tuition = self.training.college()?.tuition;
        Some(
            self.students(course, places, tuition)
                .iter()
                .map(|it| it.1)
                .sum(),
        )
    }

    /// Asks each student for so much from now on.
    pub(super) fn do_set_tuition(&mut self, dollars: u32) -> Result<(), NoSuchFee> {
        self.training.set_tuition(dollars)
    }

    /// How many would come to the course of now for this fee, and what they would pay.
    /// `None` without a college.
    pub fn tuition_forecast(&self, dollars: u32) -> Option<TuitionForecast> {
        let college = self.training.college()?;
        let students = self.students(college.course, college.places, dollars);
        let students = students.iter().fold(0.0, |sum, it| sum + it.1);
        Some(TuitionForecast {
            students,
            saved: paid(
                dollars,
                students * (1.0 - share_helped(dollars, self.on_scholarship())),
                college.places,
            ),
        })
    }

    /// Lets those from poor homes come for free from now on, or no longer.
    pub(super) fn do_offer_scholarships(&mut self, are_offered: bool) -> Result<(), NoCollege> {
        self.training.offer_scholarships(are_offered)
    }

    /// The share of the workers whom a scholarship would help.
    pub fn poor_students(&self) -> f64 {
        self.wealth().all.share()
    }

    /// The share of the workers who get a scholarship.
    fn on_scholarship(&self) -> f64 {
        let is_offered = self.training.college().is_some_and(|it| it.scholarships);
        if is_offered {
            self.poor_students()
        } else {
            0.0
        }
    }

    /// What the city pays for it each month.
    pub(super) fn college_upkeep(&self) -> f64 {
        self.training.college().map_or(0.0, |it| it.cost())
    }

    /// Workers with the skill that a course needs, by where they live.
    pub(super) fn workers_for(&self, course: Course) -> Vec<(usize, f64)> {
        let width = self.world.terrain().grid.width;
        let pools = pools(&self.residents, &self.buildings, width).into_iter();
        let workers = pools.filter_map(|pool| {
            let (x, y) = pool.at?;
            Some((y * width + x, pool.residents[course as usize] * WORKING))
        });
        workers.collect()
    }

    /// Who would come to a course, by where they set off, as far as streets lead there.
    pub(super) fn students(&self, course: Course, places: u32, tuition: u32) -> Vec<(usize, f64)> {
        let Some(college) = self.training.college() else {
            return Vec::new();
        };
        let workers = self.workers_for(course);
        let count = workers.iter().map(|it| it.1).sum();
        let draw = Draw {
            shares: [1.0, 0.0],
            ready: self
                .training
                .willing(course, count, tuition, self.on_scholarship()),
        };
        let is_joined = self.joined_to(college.cell);
        let workers = workers.into_iter().filter(|it| is_joined(it.0));
        audience(workers, std::iter::empty(), draw, places.into())
    }

    /// Those who came learn. Some who learned before stop working.
    pub(super) fn hold_classes(&mut self, students: f64) {
        let workers = COURSES.map(|it| self.workers_for(it).iter().map(|it| it.1).sum());
        let poor = self.on_scholarship();
        self.training.teach(students, workers, poor);
    }
}
