//! The college of a city, and the workers who learn there.

use super::{City, PlaceRefusal, pools};
use crate::college::{CONSTRUCTION_COST, COURSES, Course, LABEL, NoSuchPlaces, Training, upkeep};
use crate::economy::labor::WORKING;
use crate::festivals::{Draw, audience};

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
    pub fn place_college(&mut self, x: f64, y: f64) -> Result<(), PlaceRefusal> {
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
    pub fn plan_courses(&mut self, course: Course, places: u32) -> Result<(), NoSuchPlaces> {
        self.training.plan(course, places)
    }

    /// How many people would come today, if all of them find a way. `None` without a
    /// college.
    pub fn student_forecast(&self, course: Course, places: u32) -> Option<f64> {
        self.training.college()?;
        Some(self.students(course, places).iter().map(|it| it.1).sum())
    }

    /// What the city pays for it each month.
    pub(super) fn college_upkeep(&self) -> f64 {
        self.training.college().map_or(0.0, |it| upkeep(it.places))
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
    pub(super) fn students(&self, course: Course, places: u32) -> Vec<(usize, f64)> {
        let Some(college) = self.training.college() else {
            return Vec::new();
        };
        let workers = self.workers_for(course);
        let count = workers.iter().map(|it| it.1).sum();
        let draw = Draw {
            shares: [1.0, 0.0],
            ready: self.training.willing(course, count),
        };
        let is_joined = self.joined_to(college.cell);
        let workers = workers.into_iter().filter(|it| is_joined(it.0));
        audience(workers, std::iter::empty(), draw, places.into())
    }

    /// Those who came learn. Some who learned before stop working.
    pub(super) fn hold_classes(&mut self, students: f64) {
        let workers = COURSES.map(|it| self.workers_for(it).iter().map(|it| it.1).sum());
        self.training.teach(students, workers);
    }
}
