//! Read-only measurements of the world grid for the Inspector planning ruler.

use prism_domain::math;
use prism_world::drainage::Grid;
use prism_world::terrain::Terrain;

pub type Cell = (usize, usize);

#[derive(Debug, PartialEq)]
pub struct Measurement {
    pub column_meters: f64,
    pub row_meters: f64,
    pub distance_meters: f64,
    pub columns: usize,
    pub rows: usize,
    pub area_m2: f64,
}

/// Centre-to-centre horizontal distance and the inclusive rectangle of grid cells.
/// This is neither a traversable path nor a legal parcel boundary.
pub fn measure(grid: Grid, meters_per_cell: f64, start: Cell, target: Cell) -> Option<Measurement> {
    let on_map = |(x, y): Cell| x < grid.width && y < grid.height;
    if !on_map(start) || !on_map(target) || !meters_per_cell.is_finite() || meters_per_cell <= 0.0 {
        return None;
    }
    let across = start.0.abs_diff(target.0);
    let down = start.1.abs_diff(target.1);
    let columns = across.checked_add(1)?;
    let rows = down.checked_add(1)?;
    let cells = columns.checked_mul(rows)?;
    let column_meters = across as f64 * meters_per_cell;
    let row_meters = down as f64 * meters_per_cell;
    let distance_meters = math::hypot(column_meters, row_meters);
    let area_m2 = cells as f64 * meters_per_cell * meters_per_cell;
    (area_m2 > 0.0
        && [column_meters, row_meters, distance_meters, area_m2]
            .into_iter()
            .all(f64::is_finite))
    .then_some(Measurement {
        column_meters,
        row_meters,
        distance_meters,
        columns,
        rows,
        area_m2,
    })
}

pub fn ruler(terrain: &Terrain, start: Option<Cell>, target: Cell) -> String {
    const SET: &str = r#"<button type="button" class="action-btn" data-ruler-action="start" aria-label="Set ruler start at selected cell">Set start here</button>"#;
    const CLEAR: &str = r#"<button type="button" class="action-btn" data-ruler-action="clear">Clear ruler</button>"#;
    let (open, details) = match start {
        Some(start) => {
            let details = measure(terrain.grid, terrain.meters_per_cell, start, target)
                .map_or_else(
                    || "<p>Measurements unavailable at this map scale. Set a new start cell.</p>".to_owned(),
                    |m| format!(
                        "<div role=\"status\"><p>Start cell ({}, {}) · Target cell ({}, {})</p><p>Straight-line distance: {:.1} m</p><p>Column span: {:.1} m · Row span: {:.1} m</p><p>Footprint: {} × {} cells</p><p>Footprint area: {:.1} m²</p></div>",
                        start.0, start.1, target.0, target.1,
                        m.distance_meters, m.column_meters, m.row_meters,
                        m.columns, m.rows, m.area_m2,
                    ),
                );
            (" open", format!("{details}{SET}{CLEAR}"))
        }
        None => (
            "",
            format!("<p>Set a start cell, then inspect another cell to measure from it.</p>{SET}"),
        ),
    };
    format!(
        "<details data-testid=\"planning-ruler\"{open}><summary>Planning ruler</summary>{details}<p>Horizontal centre-to-centre measurements and inclusive grid-cell footprint. Not a travel route or parcel area.</p></details>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid {
        width: 20,
        height: 16,
    };

    #[test]
    fn measures_world_spacing_and_an_inclusive_rectangle() {
        let expected = Measurement {
            column_meters: 90.0,
            row_meters: 120.0,
            distance_meters: 150.0,
            columns: 4,
            rows: 5,
            area_m2: 18000.0,
        };
        assert_eq!(measure(GRID, 30.0, (2, 3), (5, 7)), Some(expected));
        let other = measure(GRID, 12.5, (5, 7), (2, 3)).expect("valid cells");
        assert_eq!(other.column_meters, 37.5);
        assert_eq!(other.row_meters, 50.0);
        assert_eq!(other.distance_meters, 62.5);
        assert_eq!(other.area_m2, 3125.0);
    }

    #[test]
    fn same_cell_and_map_edges_are_well_defined() {
        let same = measure(GRID, 30.0, (19, 15), (19, 15)).expect("valid edge cell");
        assert_eq!((same.columns, same.rows, same.area_m2), (1, 1, 900.0));
        assert_eq!(same.distance_meters, 0.0);
        let all = measure(GRID, 30.0, (0, 0), (19, 15)).expect("valid map corners");
        assert_eq!((all.columns, all.rows, all.area_m2), (20, 16, 288000.0));
    }

    #[test]
    fn refuses_invalid_coordinates_and_unrepresentable_measurements() {
        assert!(measure(GRID, 30.0, (20, 0), (1, 1)).is_none());
        assert!(measure(GRID, 30.0, (0, 0), (1, 16)).is_none());
        for invalid in [
            0.0,
            -1.0,
            f64::NAN,
            f64::INFINITY,
            f64::MAX,
            f64::MIN_POSITIVE,
        ] {
            assert!(measure(GRID, invalid, (2, 3), (5, 7)).is_none());
        }
    }
}
