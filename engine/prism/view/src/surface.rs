//! The ground and the water as triangles.

use glam::{Vec2, Vec3};
use prism_models::LEVELS;

use crate::land::{FINE, Land};
use crate::lists::{Plot, SKIRT, SQUARE};

/// How many steps of the ground a plot is wide.
pub const SIDE: usize = SQUARE * FINE;
/// Corners of a plot along one side.
pub const EDGE: usize = SIDE + 1;
/// Corners of a plot, with a second row along each side that reaches down.
pub const CORNERS: usize = EDGE * EDGE + 4 * EDGE;
/// Bytes of a corner: its place, which way it faces, and beyond the map what is there.
pub const CORNER_SIZE: usize = 16;

/// Of all plots, one after the other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub ground: Vec<u8>,
    pub water: Vec<u8>,
}

/// Which corners make up triangles. All plots share them.
#[derive(Clone, Debug, PartialEq)]
pub struct Triangles {
    pub corners: Vec<u16>,
    /// Where those of each version are, coarser and coarser.
    pub levels: [(u32, u32); LEVELS],
    /// Where those without the sides are, for water.
    pub flat: (u32, u32),
}

type Heights<'a> = &'a dyn Fn(usize, usize) -> Vec3;

fn corner(at: Heights, column: usize, row: usize, down: f32, out: &mut Vec<u8>) {
    let middle = at(column, row);
    let (west, east) = (at(column.saturating_sub(1), row), at(column + 1, row));
    let (north, south) = (at(column, row.saturating_sub(1)), at(column, row + 1));
    let rise = |a: Vec3, b: Vec3| {
        let away = Vec2::distance(a.truncate(), b.truncate());
        (b.z - a.z) / away.max(1e-6)
    };
    let normal = Vec3::new(-rise(west, east), -rise(south, north), 1.0).normalize();
    write_corner(middle - Vec3::Z * down, normal, 0.0, out);
}

/// `kind` is between -1 and 1.
pub fn write_corner(at: Vec3, normal: Vec3, kind: f32, out: &mut Vec<u8>) {
    for value in at.to_array() {
        out.extend(value.to_le_bytes());
    }
    let looks = (normal.extend(kind) * 127.0).to_array();
    out.extend(looks.map(|it| (it.round() as i8).to_le_bytes()[0]));
}

/// Goes through the corners of a plot, by column and row. Those that reach down come last.
pub fn write_plot(mut write: impl FnMut(usize, usize, bool)) {
    for row in 0..EDGE {
        for column in 0..EDGE {
            write(column, row, false);
        }
    }
    for side in 0..4 {
        for step in 0..EDGE {
            let (column, row) = match side {
                0 => (step, 0),
                1 => (step, SIDE),
                2 => (0, step),
                _ => (SIDE, step),
            };
            write(column, row, true);
        }
    }
}

impl Surface {
    pub fn of(land: &Land, plots: &[Plot]) -> Self {
        let mut surface = Self::default();
        let ground = |column: usize, row: usize| land.point(column, row);
        let water = |column: usize, row: usize| land.water(column, row);
        for plot in plots {
            let first = (plot.at.0 * SIDE, plot.at.1 * SIDE);
            write_plot(|column, row, is_skirt| {
                let down = if is_skirt { SKIRT } else { 0.0 };
                let (column, row) = (first.0 + column, first.1 + row);
                corner(&ground, column, row, down, &mut surface.ground);
                // Only as many corners as the ground has, so that both count alike.
                corner(&water, column, row, 0.0, &mut surface.water);
            });
        }
        surface
    }
}

impl Triangles {
    pub fn new() -> Self {
        let mut all = Self {
            corners: Vec::new(),
            levels: [(0, 0); LEVELS],
            flat: (0, 0),
        };
        for level in 0..LEVELS {
            let step = 1 << level;
            let first = all.corners.len() as u32;
            for row in (0..SIDE).step_by(step) {
                for column in (0..SIDE).step_by(step) {
                    let at = |right, down| ((row + down) * EDGE + column + right) as u16;
                    let [a, b, c, d] = [at(0, 0), at(step, 0), at(0, step), at(step, step)];
                    all.corners.extend([a, c, b, b, c, d]);
                }
            }
            if level == 0 {
                all.flat = (first, all.corners.len() as u32);
            }
            for side in 0..4 {
                for from in (0..SIDE).step_by(step) {
                    let to = from + step;
                    let top = |step: usize| match side {
                        0 => step,
                        1 => SIDE * EDGE + step,
                        2 => step * EDGE,
                        _ => step * EDGE + SIDE,
                    } as u16;
                    let foot = |step: usize| (EDGE * EDGE + side * EDGE + step) as u16;
                    let [a, b, c, d] = [top(from), top(to), foot(from), foot(to)];
                    // All face outward: north, south, west and east.
                    if matches!(side, 0 | 3) {
                        all.corners.extend([a, b, c, b, d, c]);
                    } else {
                        all.corners.extend([a, c, b, b, c, d]);
                    }
                }
            }
            all.levels[level] = (first, all.corners.len() as u32);
        }
        all
    }
}

impl Default for Triangles {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::tests_land;
    use crate::lists::plots;

    fn place(bytes: &[u8], at: usize) -> Vec3 {
        let value = |axis: usize| {
            let from = at * CORNER_SIZE + axis * 4;
            f32::from_le_bytes(bytes[from..from + 4].try_into().expect("four bytes"))
        };
        Vec3::new(value(0), value(1), value(2))
    }

    #[test]
    fn plots_meet_without_gaps_and_face_up() {
        let land = tests_land(20, 11);
        let plots = plots(&land);
        let surface = Surface::of(&land, &plots);
        let triangles = Triangles::new();
        assert_eq!(surface.ground.len(), plots.len() * CORNERS * CORNER_SIZE);
        assert_eq!(surface.water.len(), surface.ground.len());
        let mut area = 0.0;
        for plot in 0..plots.len() {
            let (from, to) = triangles.flat;
            for corners in triangles.corners[from as usize..to as usize].chunks(3) {
                let corners = [0, 1, 2].map(|at| {
                    let corner = plot * CORNERS + usize::from(corners[at]);
                    place(&surface.ground, corner)
                });
                let up = (corners[1] - corners[0]).cross(corners[2] - corners[0]).z;
                assert!(up >= 0.0);
                area += up / 2.0;
                for corner in corners {
                    let height = land.height(corner.truncate());
                    assert!((corner.z - height).abs() < 1e-4);
                }
            }
        }
        // Each place of the map is covered once.
        assert!((area - 20.0 * 11.0).abs() < 0.01, "{area}");
    }

    #[test]
    fn sides_face_outward() {
        let land = tests_land(8, 8);
        let surface = Surface::of(&land, &plots(&land));
        let triangles = Triangles::new();
        let middle = Vec3::new(3.5, -3.5, 0.0);
        let (from, to) = (triangles.flat.1, triangles.levels[0].1);
        for corners in triangles.corners[from as usize..to as usize].chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|at| place(&surface.ground, corners[at].into()));
            let out = (b - a).cross(c - a);
            assert!(out.dot((a - middle).with_z(0.0)) > 0.0);
        }
    }
}
