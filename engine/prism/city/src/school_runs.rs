//! Who goes to which school. Schools take in pupils when services are measured, and until the
//! next time everyone goes to the same one.

use std::collections::HashSet;

use prism_domain::school_runs::SavedSchoolRun;
use prism_world::drainage::Grid;

/// How many pupils of a home go to a school. The cells of both come first.
pub(crate) type SchoolRun = (usize, usize, f64);

/// Pupils from where nobody lives, to where no school is, or fewer than none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSchoolRuns;

/// `is_known` tells whether a home and a school are at two cells.
pub(crate) fn load(
    saved: &[SavedSchoolRun],
    grid: Grid,
    is_known: impl Fn(usize, usize) -> bool,
) -> Result<Vec<SchoolRun>, InvalidSchoolRuns> {
    let mut seen = HashSet::new();
    let runs = saved.iter().map(|it| {
        let home = grid.cell_at(it.x, it.y).ok_or(InvalidSchoolRuns)?;
        let school = grid
            .cell_at(it.school_x, it.school_y)
            .ok_or(InvalidSchoolRuns)?;
        let is_new = seen.insert((home, school));
        if !is_new || !is_known(home, school) || !it.pupils.is_finite() || it.pupils <= 0.0 {
            return Err(InvalidSchoolRuns);
        }
        Ok((home, school, it.pupils))
    });
    runs.collect()
}

pub(crate) fn saved(runs: &[SchoolRun], width: usize) -> Vec<SavedSchoolRun> {
    let at = |cell: usize| ((cell % width) as f64, (cell / width) as f64);
    let runs = runs.iter().map(|&(home, school, pupils)| {
        let ((x, y), (school_x, school_y)) = (at(home), at(school));
        SavedSchoolRun {
            x,
            y,
            school_x,
            school_y,
            pupils,
        }
    });
    runs.collect()
}
