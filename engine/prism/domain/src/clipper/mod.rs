//! Union, intersection and difference of polygons.
//!
//! Ported from clipper2-ts 2.0.1-18, the version the game uses, so that both
//! round crossings to the same centimeter. Clipper2 is copyright Angus Johnson
//! 2010-2025; the TypeScript port is by Jeremy Tribby. See `LICENSE` here.
//!
//! Only what the game needs is here: closed paths and the non-zero fill rule.
//! Open paths, nested results, offsetting and the other fill rules are left out.
//! Names follow the original, so the two can be read side by side.

use serde::Deserialize;

mod math;
mod output;
mod sweep;

pub use math::{Point, round_half_up};

/// Largest coordinate, either way, that cannot overflow. In centimeters it is
/// over 5,000 km.
pub const MAX_COORDINATE: u64 = 1 << 29;

pub type Path = Vec<Point>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    Intersection,
    Union,
    Difference,
}

/// Combines closed paths. Coordinates must be within `MAX_COORDINATE`.
///
/// Where the original loses a link and gives an empty result, so does this.
/// Where it never finishes, this gives `Endless`. Only tangled input that
/// crosses itself is known to cause that.
pub fn combine(
    operation: Operation,
    subject: &[Path],
    clip: &[Path],
) -> Result<Vec<Path>, Endless> {
    let mut sweep = sweep::Sweep::new(operation);
    sweep.add_paths(subject, false);
    sweep.add_paths(clip, true);
    match sweep.run() {
        Ok(()) => Ok(sweep.output.into_paths()),
        Err(Failure::MissingLink) => Ok(Vec::new()),
        Err(Failure::Endless) => Err(Endless),
    }
}

/// The input is too tangled to combine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endless;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    /// A link that must exist does not. The original throws and catches this.
    MissingLink,
    Endless,
}

fn linked<T>(link: Option<T>) -> Result<T, Failure> {
    link.ok_or(Failure::MissingLink)
}
