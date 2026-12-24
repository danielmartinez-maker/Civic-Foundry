//! Overlays as they are drawn on the map.

use prism_city::city::City;
use prism_city::transit::Line;
use prism_domain::cadastre::types::Parcel;
use prism_domain::js_math::round;
use prism_domain::math::hypot;
use prism_domain::transit::{StopKind, TransitMode};
use prism_world::js_math::max;

use super::camera::{Camera, Lay, Point};
use super::drawing::{Drawing, Outline, Paint, hue, see_through, solid, stroke};
use crate::overlays::{
    EconomyView, HousingView, Mark, Overlay, Place, TrafficView, TransitView, View,
};

/// How long the side of a cell is in a [`Plan`], as long as on the flat map.
pub const PLAN_CELL: f64 = 36.0;

/// An overlay as seen from straight above, for the ground in 3D.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// The colors of whole cells.
    pub cells: Vec<(usize, Paint)>,
    /// The middle of the first cell is at 0, and cells are [`PLAN_CELL`] long.
    pub shapes: Drawing,
}

/// Where things are on the map.
#[derive(Clone, Copy)]
struct Map<'a> {
    city: &'a City,
    /// None for a plan.
    lay: Option<Lay>,
    width: usize,
}

impl Map<'_> {
    fn logical(&self, cell: usize) -> Point {
        let (x, y) = (cell % self.width, cell / self.width);
        let at = Point::new(x as f64, y as f64);
        self.lay.map_or(at * PLAN_CELL, |lay| lay.logical(at))
    }
}

/// What an overlay shows on the map. Those about homes have a layer of their own.
pub fn chart(city: &City, lay: Lay, view: View) -> Drawing {
    let map = Map {
        city,
        lay: Some(lay),
        width: lay.width,
    };
    let mut drawing = Drawing::default();
    if matches!(view, View::Housing(_)) {
        return drawing;
    }
    let marks = Overlay::of(city, view).marks;
    for (cell, paint) in tints(view, &marks) {
        let (x, y) = (cell % lay.width, cell / lay.width);
        drawing.polygon(&lay.diamond(Point::new(x as f64, y as f64)), paint);
    }
    draw(map, view, &marks, &mut drawing);
    drawing
}

/// The same from straight above, with homes, too, and with the edge of a parcel.
pub fn plan(city: &City, view: Option<View>, parcel: Option<&Parcel>) -> Plan {
    let map = Map {
        city,
        lay: None,
        width: city.world.terrain().grid.width,
    };
    let mut plan = Plan::default();
    if let Some(view) = view {
        let marks = Overlay::of(city, view).marks;
        plan.cells = tints(view, &marks);
        draw(map, view, &marks, &mut plan.shapes);
    }
    if let Some(parcel) = parcel {
        // Wide enough to be seen from far away.
        trace_parcel(city, parcel, |at| at * PLAN_CELL, 6.0, &mut plan.shapes);
    }
    plan
}

/// The colors of whole cells.
fn tints(view: View, marks: &[Mark]) -> Vec<(usize, Paint)> {
    let paint = |value| match view {
        View::Service(_) => Some(see_through(hue(round(120.0 * value), 82.0, 52.0), 0.62)),
        View::Economy(EconomyView::Gateways | EconomyView::TradeFlow) => None,
        View::Economy(_) => Some(see_through(0xee_b149, 0.18 + part(value, 1.0) * 0.5)),
        View::Housing(view) => {
            let (degrees, opacity) = home_look(view, value);
            Some(see_through(hue(degrees, 82.0, 52.0), opacity))
        }
        View::Traffic(_) | View::Transit(_) => None,
    };
    let cells = cells(marks);
    cells
        .filter_map(|(cell, value)| Some((cell, paint(value)?)))
        .collect()
}

/// The hue of a value about homes, in degrees, and how much it covers.
pub fn home_look(view: HousingView, value: f64) -> (f64, f64) {
    let value = value.clamp(0.0, 1.0);
    let hue = match view {
        HousingView::Affordability | HousingView::Approval => value * 120.0,
        HousingView::Occupancy => 210.0 - value * 170.0,
        HousingView::Tenure => 215.0 + value * 65.0,
        HousingView::Relocation | HousingView::Redevelopment => 45.0 - value * 45.0,
    };
    (hue.round(), 0.2 + value * 0.42)
}

/// All but the colors of whole cells.
fn draw(map: Map, view: View, marks: &[Mark], drawing: &mut Drawing) {
    match view {
        View::Traffic(view) => traffic(map, view, marks, drawing),
        View::Service(_)
        | View::Transit(TransitView::Plain | TransitView::ModeShare | TransitView::Accessibility)
        | View::Housing(_) => {}
        View::Transit(TransitView::Access) => access(map, marks, drawing),
        View::Transit(view) => transit(map, view, marks, drawing),
        View::Economy(view) => economy(map, view, marks, drawing),
    }
}

fn cells(marks: &[Mark]) -> impl Iterator<Item = (usize, f64)> {
    marks.iter().filter_map(|mark| match mark.place {
        Place::Cell(cell) => Some((cell, mark.value)),
        _ => None,
    })
}

/// The part of the highest value, from 0 to 1.
fn part(value: f64, highest: f64) -> f64 {
    if value.is_finite() {
        (value / highest).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// At least 1.
fn highest(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(1.0, max)
}

/// From green for 0 to red for 1.
fn alarm(share: f64) -> u32 {
    hue(round(120.0 * (1.0 - share)), 85.0, 57.0)
}

/// The dash and the gap of a broken line.
type Dash = Option<(f64, f64)>;

/// `aside` moves the line to its right.
fn line(from: Point, to: Point, aside: f64, dash: Dash) -> Option<Outline> {
    let way = to - from;
    let length = hypot(way.x, way.y);
    if length == 0.0 {
        return None;
    }
    let from = Point::new(
        from.x - way.y / length * aside,
        from.y + way.x / length * aside,
    );
    let to = from + way;
    Some(match dash {
        Some((dash, gap)) => Outline::dashes(from, to, dash, gap),
        None => Outline::line(from, to),
    })
}

fn traffic(map: Map, view: TrafficView, marks: &[Mark], drawing: &mut Drawing) {
    let network = map.city.network();
    let ways = network.ways_by_ends().iter();
    let fastest = highest(ways.map(|&way| network.road_kind(way).cells_per_second()));
    let busiest = highest(marks.iter().map(|it| it.value));
    for mark in marks {
        let Place::Street([from, to]) = mark.place else {
            continue;
        };
        let share = |highest| part(mark.value, highest);
        let (degrees, width) = match view {
            TrafficView::Bottlenecks if mark.value <= 0.0 => continue,
            TrafficView::Bottlenecks => (None, 4.0),
            TrafficView::Speed => (Some(28.0 + 170.0 * share(fastest)), 2.7),
            TrafficView::Volume => (Some(36.0 + 250.0 * share(busiest)), 2.7),
            TrafficView::Congestion => (Some(120.0 - 120.0 * share(1.0)), 2.7),
        };
        let color = degrees.map_or(0xff_5b5b, |it| hue(round(it), 85.0, 57.0));
        // Both directions of a street are next to each other.
        let line = line(map.logical(from), map.logical(to), 2.4, None);
        if let Some(line) = line {
            drawing.trace(line, stroke(see_through(color, 0.9), width));
        }
    }
}

fn line_color(mode: TransitMode) -> u32 {
    match mode {
        TransitMode::Bus => 0x68_a8ff,
        TransitMode::Brt => 0x59_d8c4,
        TransitMode::Tram => 0xff_b65f,
        TransitMode::Metro => 0xbb_8cff,
    }
}

fn line_dash(mode: TransitMode) -> Dash {
    match mode {
        TransitMode::Bus => None,
        TransitMode::Brt => Some((9.0, 4.0)),
        TransitMode::Tram => Some((3.0, 4.0)),
        TransitMode::Metro => Some((12.0, 4.0)),
    }
}

fn transit(map: Map, view: TransitView, marks: &[Mark], drawing: &mut Drawing) {
    let transit = map.city.transit();
    let is_wait = view == TransitView::Wait;
    let lines = marks.iter().filter_map(|mark| match mark.place {
        Place::Line(number) => Some((&transit.lines()[&number], mark.value)),
        _ => None,
    });
    let lines: Vec<(&Line, f64)> = lines.filter(|_| !is_wait).collect();
    let most = highest(lines.iter().map(|&(_, value)| value));
    for (it, value) in lines {
        let share = |highest| part(value, highest);
        let color = match view {
            TransitView::Crowding => alarm(share(1.0)),
            TransitView::Reliability => hue(round(120.0 * share(1.0)), 85.0, 57.0),
            _ => line_color(it.mode),
        };
        let width = match view {
            TransitView::Routes if it.is_enabled => 5.0,
            TransitView::Routes => 2.0,
            TransitView::Ridership => 2.0 + 5.0 * share(most),
            _ => 4.0,
        };
        let opacity = if it.is_enabled { 0.95 } else { 0.4 };
        // From stop to stop, however vehicles get there.
        for ends in it.stops.windows(2) {
            let end = |at: usize| transit.stops().get(&ends[at]);
            let (Some(from), Some(to)) = (end(0), end(1)) else {
                continue;
            };
            let (from, to) = (map.logical(from.cell), map.logical(to.cell));
            if let Some(line) = line(from, to, 0.0, line_dash(it.mode)) {
                drawing.trace(line, stroke(see_through(color, opacity), width));
            }
        }
    }
    let values: Vec<_> = cells(marks).collect();
    let most = highest(values.iter().map(|&(_, value)| value));
    // Stops come in the order of the marks.
    for ((_, value), stop) in values.into_iter().zip(transit.stops().values()) {
        let at = map.logical(stop.cell);
        let share = part(value, most);
        let radius = if is_wait { 3.5 + 6.0 * share } else { 4.0 };
        let is_metro = stop.kind == StopKind::MetroStation;
        let outline = if is_metro {
            let corner = at - Point::new(radius, radius);
            Outline::Rectangle(corner, radius * 2.0, radius * 2.0)
        } else {
            Outline::circle(at, radius)
        };
        let color = if is_wait {
            hue(round(120.0 * (1.0 - share)), 85.0, 58.0)
        } else if is_metro {
            0xc8_a6ff
        } else {
            0xdc_ebf2
        };
        let edge = stroke(solid(0x12_191d), 1.5);
        drawing.fill_and_trace(outline, solid(color), edge);
    }
}

/// Which streets people can get to stops from.
fn access(map: Map, marks: &[Mark], drawing: &mut Drawing) {
    for mark in marks {
        let Place::Stop(stop, roads) = &mark.place else {
            continue;
        };
        let at = map.logical(*stop);
        let color = match roads.len() {
            0 => 0xff_7979,
            1 => 0xf1_c36e,
            _ => 0x59_d8c4,
        };
        let stroke = stroke(solid(color), 3.0);
        for &road in roads {
            if let Some(line) = line(at, map.logical(road), 0.0, Some((5.0, 3.0))) {
                drawing.trace(line, stroke);
            }
        }
        const RADIUS: f64 = 5.0;
        let outline = if roads.is_empty() {
            let corner = |x, y| at + Point::new(x, y) * RADIUS;
            Outline::Lines(vec![
                vec![corner(-1.0, -1.0), corner(1.0, 1.0)],
                vec![corner(-1.0, 1.0), corner(1.0, -1.0)],
            ])
        } else {
            Outline::circle(at, RADIUS)
        };
        drawing.trace(outline, stroke);
    }
}

fn economy(map: Map, view: EconomyView, marks: &[Mark], drawing: &mut Drawing) {
    if matches!(view, EconomyView::Gateways | EconomyView::TradeFlow) {
        let most = highest(marks.iter().map(|it| it.value));
        for (cell, value) in cells(marks) {
            let at = map.logical(cell);
            let radius = match view {
                EconomyView::TradeFlow => 4.0 + part(value, most) * 8.0,
                _ => 7.0,
            };
            let corners = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
            let corners = corners.map(|(x, y)| at + Point::new(x, y) * radius);
            let edge = stroke(see_through(0x15_1b1f, 0.85), 1.5);
            let outline = Outline::Polygon(corners.to_vec());
            drawing.fill_and_trace(outline, see_through(0xf1_c36e, 0.96), edge);
        }
        return;
    }
    let most = highest(marks.iter().map(|it| it.value));
    for mark in marks {
        let Place::Route(route) = &mark.place else {
            continue;
        };
        let share = part(mark.value, most);
        let (color, width, dash) = match view {
            EconomyView::LogisticsDelay => (alarm(share), 3.0, None),
            EconomyView::FreightVolume => (0xd9_a64a, 2.0 + share * 5.0, None),
            _ => (0xd9_a64a, 3.0, Some((7.0, 4.0))),
        };
        for ends in route.windows(2) {
            let line = line(map.logical(ends[0]), map.logical(ends[1]), 0.0, dash);
            if let Some(line) = line {
                drawing.trace(line, stroke(see_through(color, 0.86), width));
            }
        }
    }
}

/// The edge of a parcel, on the screen.
pub fn parcel(city: &City, parcel: &Parcel, camera: &Camera, lay: Lay) -> Drawing {
    let mut drawing = Drawing::default();
    let on_screen = |at| camera.on_screen(at, lay);
    trace_parcel(city, parcel, on_screen, 3.0, &mut drawing);
    drawing
}

/// `place` takes columns and rows.
fn trace_parcel(
    city: &City,
    parcel: &Parcel,
    place: impl Fn(Point) -> Point,
    width: f64,
    drawing: &mut Drawing,
) {
    if let Ok(corners) = city.parcels().parcel_polygon(&parcel.id) {
        let cells = |meters: f64| meters / prism_city::lots::CELL_METERS - 0.5;
        let corners = corners.iter();
        let corners = corners.map(|it| place(Point::new(cells(it.x), cells(it.y))));
        let outline = Outline::Polygon(corners.collect());
        drawing.trace(outline, stroke(see_through(0xff_e7f7, 0.95), width));
    }
}

/// The cells that a tool goes over and the one that is selected, on the screen.
pub fn selection(
    path: &[(usize, usize)],
    selected: Option<(usize, usize)>,
    camera: &Camera,
    lay: Lay,
) -> Drawing {
    let mut drawing = Drawing::default();
    let zoom = camera.zoom();
    let diamond = |(x, y)| Outline::Polygon(camera.cell_corners(x, y, lay).to_vec());
    for &cell in path {
        let edge = stroke(see_through(0xff_e29a, 0.7), f64::max(1.0, 1.5 * zoom));
        drawing.fill_and_trace(diamond(cell), see_through(0xf5_c45f, 0.3), edge);
    }
    if let Some(cell) = selected {
        let edge = stroke(see_through(0xff_ffff, 0.95), f64::max(1.5, 2.0 * zoom));
        drawing.fill_and_trace(diamond(cell), see_through(0xff_ffff, 0.08), edge);
    }
    drawing
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every view in every city: the same colors, widths and places.
    #[test]
    fn a_plan_shows_the_same_as_the_flat_map() {
        let mut drawn = 0;
        for line in include_str!("../../tests/saves/towns.jsonl").lines() {
            let town: serde_json::Value = serde_json::from_str(line).expect("JSON");
            let save = town["save"].to_string();
            let mut city = City::load(save.as_bytes()).expect("a good save");
            for _ in 0..60 {
                city.step().expect("a good tick");
            }
            let grid = &city.world.terrain().grid;
            let lay = Lay {
                width: grid.width,
                height: grid.height,
                turn: 0,
            };
            for view in (0..).map_while(View::from_code) {
                let flat = chart(&city, lay, view).0;
                let plan = plan(&city, Some(view), None);
                if matches!(view, View::Housing(_)) {
                    let marks = Overlay::of(&city, view).marks;
                    let places = marks.iter().map(|it| it.place.clone());
                    assert!(places.eq(plan.cells.iter().map(|it| Place::Cell(it.0))));
                    continue;
                }
                let (cells, shapes) = flat.split_at(plan.cells.len());
                let paints = cells.iter().map(|it| it.fill);
                assert!(
                    paints.eq(plan.cells.iter().map(|it| Some(it.1))),
                    "{view:?}"
                );
                let looks = |it: &super::super::drawing::Shape| (it.fill, it.stroke);
                let same = shapes.iter().map(looks);
                assert!(same.eq(plan.shapes.0.iter().map(looks)), "{view:?}");
                for (it, &(cell, _)) in cells.iter().zip(&plan.cells) {
                    let at = Point::new((cell % lay.width) as f64, (cell / lay.width) as f64);
                    assert_eq!(it.outline, Outline::Polygon(lay.diamond(at).to_vec()));
                }
                for (a, b) in shapes.iter().zip(&plan.shapes.0) {
                    if let (Outline::Lines(a), Outline::Lines(b)) = (&a.outline, &b.outline) {
                        // Lines beside the middle of a street are not quite at the same place.
                        let away = a[0][0] - lay.logical(b[0][0] * (1.0 / PLAN_CELL));
                        assert!(hypot(away.x, away.y) < 6.0, "{view:?}: {away:?}");
                    }
                }
                drawn += flat.len();
            }
        }
        assert!(drawn > 1_000, "{drawn}");
    }

    #[test]
    fn streets_in_a_plan_keep_to_the_same_side() {
        let from = Point::new(0.0, 0.0);
        let to = Point::new(PLAN_CELL, 0.0);
        let Some(Outline::Lines(lines)) = line(from, to, 2.0, None) else {
            panic!("no line");
        };
        // South of a street to the east, as people drive on the right.
        assert_eq!(lines[0][0], Point::new(0.0, 2.0));
    }
}
