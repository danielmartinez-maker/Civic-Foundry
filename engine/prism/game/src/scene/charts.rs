//! Overlays as they are drawn on the map.

use prism_city::city::City;
use prism_city::floods::waters;
use prism_city::transit::Line;
use prism_city::zoning_rules::Envelope;
use prism_domain::cadastre::types::{Parcel, WorldPoint};
use prism_domain::js_math::round;
use prism_domain::math::hypot;
use prism_domain::transit::{StopKind, TransitMode};
use prism_world::js_math::max;

use super::camera::{Camera, Lay, Point};
use super::daylight::Daylight;
use super::drawing::{Drawing, Outline, Paint, hue, see_through, solid, stroke};
use super::palette::{COVER, Colors, FRAME, STRIPES, stripe};
use crate::overlays::{
    EconomyView, HousingView, Mark, Overlay, Place, TrafficView, TransitView, View,
};

/// Which view of the selected parcel is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fabric {
    Cadastre,
    Envelope,
    Redevelopment,
}

impl Fabric {
    /// The legend describes only the authoritative facts that can actually be drawn.
    pub fn legend(self, city: &City, parcel: Option<&Parcel>) -> String {
        let Some(parcel) = parcel else {
            return match self {
                Self::Cadastre => "Cadastre: select a parcel to see its boundary.",
                Self::Envelope => {
                    "Zoning envelope: select a parcel to see its permitted footprint."
                }
                Self::Redevelopment => {
                    "Redevelopment: select a parcel to see evaluated lot pressure."
                }
            }
            .to_owned();
        };
        match self {
            Self::Cadastre => "Cadastre: white line = selected parcel boundary. Frontage and access details are in the Inspector.".to_owned(),
            Self::Envelope => match envelope(city, parcel) {
                Some(it) if !it.buildable_footprint.is_empty() => format!(
                    "Zoning envelope: white = parcel boundary; cyan = setback envelope. Legal footprint cap {} m²; maximum height {} m; {} limiting rules (see Inspector).",
                    crate::numbers::fixed(it.max_footprint_area_m2, 1), crate::numbers::fixed(it.max_height_meters, 1), it.limiting_rules.len()
                ),
                Some(_) => "Zoning envelope: amber boundary = no buildable footprint under the current rules. See Inspector for constraints.".to_owned(),
                None => "Zoning envelope: gray boundary = zoning envelope unavailable for this parcel.".to_owned(),
            },
            Self::Redevelopment => match pressure(city, parcel) {
                Some(value) => format!(
                    "Redevelopment: highest evaluated lot pressure in this parcel is {} (0.00 none → 1.25 maximum). Blue = lower, orange = higher. This is a lot measure, not a separate parcel-level evaluation. See Inspector for constraints.",
                    crate::numbers::fixed(value, 2)
                ),
                None => "Redevelopment: gray boundary = no evaluated lot pressure in this parcel. This is unknown, not zero; see Inspector for constraints.".to_owned(),
            },
        }
    }
}

fn envelope(city: &City, parcel: &Parcel) -> Option<Envelope> {
    Envelope::of(parcel, city.parcels(), city.district_of(parcel)?).ok()
}

/// The model evaluates lots, not cadastral polygons. Use the city’s own parcel-at-cell
/// lookup, and disclose that the displayed number is the highest evaluated lot pressure.
fn pressure(city: &City, parcel: &Parcel) -> Option<f64> {
    city.pressures()
        .into_iter()
        .filter(|(cell, _)| city.parcel_at(*cell).is_some_and(|it| it.id == parcel.id))
        .map(|(_, it)| it.pressure)
        .max_by(f64::total_cmp)
}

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
    colors: Colors,
}

impl Map<'_> {
    fn logical(&self, cell: usize) -> Point {
        let (x, y) = (cell % self.width, cell / self.width);
        self.at(Point::new(x as f64, y as f64))
    }

    /// The same for columns and rows, also between cells.
    fn at(&self, at: Point) -> Point {
        self.lay.map_or(at * PLAN_CELL, |lay| lay.logical(at))
    }
}

/// The water of a flood and of the rivers and lakes that it comes from, by cell. One still
/// sees what is below.
fn flood(city: &City) -> Vec<(usize, Paint)> {
    let flooded = city.flooded();
    if flooded.is_empty() {
        return Vec::new();
    }
    let paint = |depth: f64| see_through(0x3f_7fa8, 0.6 + 0.25 * depth.clamp(0.0, 1.0));
    let rivers = waters(city.world.terrain()).map(|it| (it, paint(1.0)));
    let land = flooded
        .into_iter()
        .map(|(cell, depth)| (cell, paint(depth)));
    rivers.chain(land).collect()
}

/// The same on the flat map.
pub fn water(city: &City, lay: Lay) -> Drawing {
    let mut drawing = Drawing::default();
    for (cell, paint) in flood(city) {
        let (x, y) = (cell % lay.width, cell / lay.width);
        drawing.polygon(&lay.diamond(Point::new(x as f64, y as f64)), paint);
    }
    drawing
}

/// What an overlay shows on the map. Those about homes have a layer of their own.
pub fn chart(city: &City, lay: Lay, view: View, colors: Colors) -> Drawing {
    let map = Map {
        city,
        lay: Some(lay),
        width: lay.width,
        colors,
    };
    let mut drawing = Drawing::default();
    if matches!(view, View::Housing(_)) {
        return drawing;
    }
    let marks = Overlay::of(city, view).marks;
    for (cell, paint) in tints(view, &marks, colors) {
        let (x, y) = (cell % lay.width, cell / lay.width);
        drawing.polygon(&lay.diamond(Point::new(x as f64, y as f64)), paint);
    }
    draw(map, view, &marks, &mut drawing);
    drawing
}

/// The same from straight above, with homes, too, and with the edge of a parcel. Colors of
/// an overlay hide the water of a flood, which is as bright as the daylight.
pub fn plan(
    city: &City,
    view: Option<View>,
    parcel: Option<(&Parcel, Fabric)>,
    colors: Colors,
    light: Daylight,
) -> Plan {
    let map = Map {
        city,
        lay: None,
        width: city.world.terrain().grid.width,
        colors,
    };
    let mut plan = Plan::default();
    let flood = flood(city).into_iter();
    plan.cells = flood.map(|(cell, it)| (cell, light.on(it))).collect();
    if let Some(view) = view {
        let marks = Overlay::of(city, view).marks;
        plan.cells.extend(tints(view, &marks, colors));
        draw(map, view, &marks, &mut plan.shapes);
    }
    if let Some((parcel, fabric)) = parcel {
        // Wide enough to be seen from far away.
        trace_parcel(
            city,
            parcel,
            fabric,
            |at| at * PLAN_CELL,
            6.0,
            &mut plan.shapes,
        );
    }
    plan
}

/// The colors of whole cells.
fn tints(view: View, marks: &[Mark], colors: Colors) -> Vec<(usize, Paint)> {
    let paint = |value| match view {
        View::Service(_) => {
            let usual = hue(round(120.0 * value), 82.0, 52.0);
            let cover = match colors {
                Colors::Usual => 0.62,
                Colors::Clear => COVER,
            };
            Some(see_through(colors.pick(value, usual), cover))
        }
        View::Economy(EconomyView::Gateways | EconomyView::TradeFlow) => None,
        View::Economy(_) => {
            let cover = match badness(view, value) {
                Some(_) if colors == Colors::Clear => COVER,
                _ => 0.18 + part(value, 1.0) * 0.5,
            };
            let good = 1.0 - badness(view, value).unwrap_or(0.0);
            Some(see_through(colors.pick(good, 0xee_b149), cover))
        }
        View::Housing(view) => Some(home_look(view, value, colors)),
        View::Traffic(_) | View::Transit(_) => None,
    };
    let cells = cells(marks);
    cells
        .filter_map(|(cell, value)| Some((cell, paint(value)?)))
        .collect()
}

/// The color of a value about homes.
pub fn home_look(view: HousingView, value: f64, colors: Colors) -> Paint {
    let value = value.clamp(0.0, 1.0);
    let (degrees, good) = match view {
        HousingView::Affordability
        | HousingView::Approval
        | HousingView::Names
        | HousingView::JobsNearby => (value * 120.0, value),
        HousingView::Occupancy => (210.0 - value * 170.0, 1.0 - value),
        HousingView::Tenure => (215.0 + value * 65.0, 1.0 - value),
        HousingView::Relocation
        | HousingView::Redevelopment
        | HousingView::Poverty
        | HousingView::Stress => (45.0 - value * 45.0, 1.0 - value),
    };
    let opacity = match colors {
        Colors::Usual => 0.2 + value * 0.42,
        Colors::Clear => COVER,
    };
    let usual = hue(round(degrees), 82.0, 52.0);
    see_through(colors.pick(good, usual), opacity)
}

/// How bad the value of a whole cell is, up to 1, if it is about something bad.
pub fn badness(view: View, value: f64) -> Option<f64> {
    match view {
        View::Service(_)
        | View::Housing(
            HousingView::Affordability
            | HousingView::Approval
            | HousingView::Names
            | HousingView::JobsNearby,
        )
        | View::Economy(
            EconomyView::Health
            | EconomyView::Jobs
            | EconomyView::Production
            | EconomyView::Clusters
            | EconomyView::PeopleNearby,
        ) => Some(1.0 - value),
        View::Economy(EconomyView::Shortages)
        | View::Housing(
            HousingView::Relocation
            | HousingView::Redevelopment
            | HousingView::Poverty
            | HousingView::Stress,
        ) => Some(value),
        _ => None,
    }
}

/// All but the colors of whole cells.
fn draw(map: Map, view: View, marks: &[Mark], drawing: &mut Drawing) {
    let mut stripes = Vec::new();
    for (cell, value) in cells(marks) {
        if badness(view, value).is_some_and(|it| map.colors.is_striped(it)) {
            let (x, y) = ((cell % map.width) as f64, (cell / map.width) as f64);
            let place = |(right, down)| map.at(Point::new(x + right, y + down));
            stripes.extend(STRIPES.map(|ends| ends.map(place).to_vec()));
            if map.lay.is_none() {
                // Buildings in 3D hide the stripes, but not the edge.
                stripes.push(FRAME.map(place).to_vec());
            }
        }
    }
    match view {
        View::Traffic(view) => traffic(map, view, marks, drawing, &mut stripes),
        View::Service(_)
        | View::Transit(TransitView::Plain | TransitView::ModeShare | TransitView::Accessibility)
        | View::Housing(_) => {}
        View::Transit(TransitView::Access) => access(map, marks, drawing),
        View::Transit(view) => transit(map, view, marks, drawing, &mut stripes),
        View::Economy(view) => economy(map, view, marks, drawing, &mut stripes),
    }
    // Over all colors, and at once, as they rarely change.
    if !stripes.is_empty() {
        // Wide enough to be seen from far away in 3D.
        let width = if map.lay.is_some() { 1.5 } else { 4.0 };
        drawing.trace(Outline::Lines(stripes), stripe(width));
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

/// Lines from their first point to their last one.
type Stripes = Vec<Vec<Point>>;

/// Marks a line that is among the worst.
fn cross(from: Point, to: Point, aside: f64, stripes: &mut Stripes) {
    if let Some(Outline::Lines(dashes)) = line(from, to, aside, Some((3.0, 5.0))) {
        stripes.extend(dashes);
    }
}

/// At least 1.
fn highest(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(1.0, max)
}

/// From green for 0 to red for 1, or from blue to orange.
fn alarm(share: f64, colors: Colors) -> u32 {
    colors.pick(1.0 - share, hue(round(120.0 * (1.0 - share)), 85.0, 57.0))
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

fn traffic(
    map: Map,
    view: TrafficView,
    marks: &[Mark],
    drawing: &mut Drawing,
    stripes: &mut Stripes,
) {
    let network = map.city.network();
    let ways = network.ways_by_ends().iter();
    let fastest = highest(ways.map(|&way| network.road_kind(way).cells_per_second()));
    let busiest = highest(marks.iter().map(|it| it.value));
    for mark in marks {
        let Place::Street([from, to]) = mark.place else {
            continue;
        };
        let share = |highest| part(mark.value, highest);
        let (degrees, width, good) = match view {
            TrafficView::Bottlenecks if mark.value <= 0.0 => continue,
            TrafficView::Bottlenecks => (None, 4.0, 0.0),
            // Neither is better.
            TrafficView::Detail if mark.value > 0.0 => (Some(200.0), 4.0, 1.0),
            TrafficView::Detail => (Some(265.0), 2.0, 1.0),
            TrafficView::Speed => {
                let share = share(fastest);
                (Some(28.0 + 170.0 * share), 2.7, share)
            }
            TrafficView::Volume => {
                let share = share(busiest);
                (Some(36.0 + 250.0 * share), 2.7, 1.0 - share)
            }
            TrafficView::Congestion => {
                let share = share(1.0);
                (Some(120.0 - 120.0 * share), 2.7, 1.0 - share)
            }
        };
        let usual = degrees.map_or(0xff_5b5b, |it| hue(round(it), 85.0, 57.0));
        let color = map.colors.pick(good, usual);
        let (from, to) = (map.logical(from), map.logical(to));
        if view != TrafficView::Volume && map.colors.is_striped(1.0 - good) {
            cross(from, to, 2.4, stripes);
        }
        // Both directions of a street are next to each other.
        let line = line(from, to, 2.4, None);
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

fn transit(
    map: Map,
    view: TransitView,
    marks: &[Mark],
    drawing: &mut Drawing,
    stripes: &mut Stripes,
) {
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
        let bad = match view {
            TransitView::Crowding => Some(share(1.0)),
            TransitView::Reliability => Some(1.0 - share(1.0)),
            _ => None,
        };
        let color = bad.map_or(line_color(it.mode), |it| alarm(it, map.colors));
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
            if bad.is_some_and(|it| map.colors.is_striped(it)) {
                cross(from, to, 0.0, stripes);
            }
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
            let usual = hue(round(120.0 * (1.0 - share)), 85.0, 58.0);
            map.colors.pick(1.0 - share, usual)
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
            0 => map.colors.pick(0.0, 0xff_7979),
            1 => map.colors.pick(0.5, 0xf1_c36e),
            _ => map.colors.pick(1.0, 0x59_d8c4),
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

fn economy(
    map: Map,
    view: EconomyView,
    marks: &[Mark],
    drawing: &mut Drawing,
    stripes: &mut Stripes,
) {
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
            EconomyView::LogisticsDelay => (alarm(share, map.colors), 3.0, None),
            EconomyView::FreightVolume => (0xd9_a64a, 2.0 + share * 5.0, None),
            _ => (0xd9_a64a, 3.0, Some((7.0, 4.0))),
        };
        for ends in route.windows(2) {
            let (from, to) = (map.logical(ends[0]), map.logical(ends[1]));
            if view == EconomyView::LogisticsDelay && map.colors.is_striped(share) {
                cross(from, to, 0.0, stripes);
            }
            let line = line(from, to, 0.0, dash);
            if let Some(line) = line {
                drawing.trace(line, stroke(see_through(color, 0.86), width));
            }
        }
    }
}

/// The edge of a parcel, on the screen.
pub fn parcel(city: &City, parcel: &Parcel, fabric: Fabric, camera: &Camera, lay: Lay) -> Drawing {
    let mut drawing = Drawing::default();
    let on_screen = |at| camera.on_screen(at, lay);
    trace_parcel(city, parcel, fabric, on_screen, 3.0, &mut drawing);
    drawing
}

/// `place` takes columns and rows.
fn trace_parcel(
    city: &City,
    parcel: &Parcel,
    fabric: Fabric,
    place: impl Fn(Point) -> Point,
    width: f64,
    drawing: &mut Drawing,
) {
    let Ok(corners) = city.parcels().parcel_polygon(&parcel.id) else {
        return;
    };
    let project = |ring: &[WorldPoint]| {
        let cells = |meters: f64| meters / prism_city::lots::CELL_METERS - 0.5;
        Outline::Polygon(
            ring.iter()
                .map(|it| place(Point::new(cells(it.x), cells(it.y))))
                .collect(),
        )
    };
    let outer = project(&corners);
    let neutral = 0xb0_b8c4;
    match fabric {
        Fabric::Cadastre => drawing.trace(outer, stroke(see_through(0xff_e7f7, 0.95), width)),
        Fabric::Envelope => match envelope(city, parcel) {
            Some(it) if !it.buildable_footprint.is_empty() => {
                // Draw actual rings, not a filled fan: cadastral/envelope polygons can be concave.
                drawing.trace(outer, stroke(see_through(0xff_e7f7, 0.95), width * 0.5));
                drawing.trace(
                    project(&it.buildable_footprint),
                    stroke(solid(0x50_e6e6), width * 0.5),
                );
            }
            Some(_) => drawing.trace(outer, stroke(solid(0xff_c15a), width)),
            None => drawing.trace(outer, stroke(solid(neutral), width)),
        },
        Fabric::Redevelopment => {
            let color = pressure(city, parcel).map_or(neutral, |value| {
                Colors::Clear.pick(1.0 - (value / 1.25).clamp(0.0, 1.0), 0)
            });
            drawing.trace(outer, stroke(solid(color), width));
        }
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

    #[test]
    fn selected_fabric_views_have_distinct_authoritative_geometry() {
        use prism_city::zoning_rules::Envelope;
        let town = include_str!("../../tests/saves/towns.jsonl")
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("JSON"))
            .find(|town| town["name"] == "builders 1")
            .expect("builders fixture");
        let city = City::load(town["save"].to_string().as_bytes()).expect("city");
        let grid = city.world.terrain().grid;
        let parcel = city.parcel_at(2 * grid.width).expect("parcel at (0,2)");
        let envelope = Envelope::of(
            parcel,
            city.parcels(),
            city.district_of(parcel).expect("district"),
        )
        .expect("envelope");
        let footprint =
            prism_domain::cadastre::geometry::polygon_area(&envelope.buildable_footprint)
                .expect("area");
        assert_eq!(parcel.area_m2, 400.0);
        assert!((footprint - 340.0).abs() < 1e-6);
        let lay = Lay {
            width: grid.width,
            height: grid.height,
            turn: 0,
        };
        let camera = Camera::default();
        let shape = |kind| {
            plan(
                &city,
                None,
                Some((parcel, kind)),
                Colors::Usual,
                Daylight::NOON,
            )
            .shapes
        };
        let cadastre = shape(Fabric::Cadastre);
        let zoned = shape(Fabric::Envelope);
        let redevelopment = shape(Fabric::Redevelopment);
        assert_ne!(cadastre, zoned, "setbacks must change the drawn geometry");
        assert_ne!(
            cadastre, redevelopment,
            "redevelopment must have its own information"
        );
        assert_ne!(zoned, redevelopment);
        let coordinates = envelope
            .buildable_footprint
            .iter()
            .map(|p| {
                Point::new(
                    p.x / prism_city::lots::CELL_METERS - 0.5,
                    p.y / prism_city::lots::CELL_METERS - 0.5,
                )
            })
            .collect::<Vec<_>>();
        assert!(zoned.0.iter().any(|shape| shape.outline
            == Outline::Polygon(coordinates.iter().map(|p| *p * PLAN_CELL).collect())));
        let flat = super::parcel(&city, parcel, Fabric::Envelope, &camera, lay);
        assert!(flat.0.iter().any(|shape| {
            shape.outline
                == Outline::Polygon(
                    coordinates
                        .iter()
                        .map(|p| camera.on_screen(*p, lay))
                        .collect(),
                )
        }));
        assert!(
            plan(&city, None, None, Colors::Usual, Daylight::NOON)
                .shapes
                .0
                .is_empty()
        );
    }

    #[test]
    fn a_flood_covers_the_river_and_the_land_on_both_maps() {
        let mut city = City::mountain_valley().ok().unwrap();
        let grid = city.world.terrain().grid;
        let lay = Lay {
            width: grid.width,
            height: grid.height,
            turn: 0,
        };
        let see = |city: &City, light| plan(city, None, None, Colors::Usual, light).cells;
        assert!(water(&city, lay).0.is_empty() && see(&city, Daylight::NOON).is_empty());
        while city.flooded().is_empty() {
            city.tick += 10;
        }
        let rivers = waters(city.world.terrain()).count();
        let day = see(&city, Daylight::NOON);
        assert_eq!(day.len(), rivers + city.flooded().len());
        assert_eq!(water(&city, lay).0.len(), day.len());
        // At night, it is as dark as the land.
        let night = see(&city, Daylight::at_hour(0.0));
        let blue = |it: &(usize, Paint)| it.1.color & 0xff;
        assert!(day.iter().zip(&night).all(|(a, b)| blue(b) < blue(a)));
    }

    /// Every view in every city: the same colors, widths and places.
    #[test]
    fn a_plan_shows_the_same_as_the_flat_map() {
        let (mut drawn, mut striped) = (0, 0);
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
            let views = (0..).map_while(View::from_code);
            let looks = [Colors::Usual, Colors::Clear];
            for (view, colors) in views.flat_map(|it| looks.map(|colors| (it, colors))) {
                let flat = chart(&city, lay, view, colors).0;
                let plan = plan(&city, Some(view), None, colors, Daylight::NOON);
                let plain = super::plan(&city, Some(view), None, Colors::Usual, Daylight::NOON);
                let more = plan.shapes.0.len() - plain.shapes.0.len();
                assert!(more <= 1 && (more == 0 || colors == Colors::Clear));
                striped += more;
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
                // Stripes come last, and are wider in 3D.
                let own = shapes.len() - more;
                let same = shapes[..own].iter().map(looks);
                assert!(same.eq(plan.shapes.0[..own].iter().map(looks)), "{view:?}");
                assert_eq!(shapes.len(), plan.shapes.0.len());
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
        assert!(striped > 10, "{striped}");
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
