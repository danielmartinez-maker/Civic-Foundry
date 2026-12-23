//! What the map can show on top of the city, from the overlay layers in `src/rendering/`.

mod economy;
mod housing;
mod services;
mod traffic;
mod transit;

use prism_city::city::City;
use prism_city::economy::names::Number;
use prism_domain::js_math::round;
use prism_world::js_math::clamp01;

use crate::numbers::plain;

pub use economy::EconomyView;
pub use housing::HousingView;
pub use services::ServiceView;
pub use traffic::TrafficView;
pub use transit::TransitView;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Traffic(TrafficView),
    Service(ServiceView),
    Transit(TransitView),
    Economy(EconomyView),
    Housing(HousingView),
}

/// All views. The position of each is its code.
const VIEWS: [View; 34] = [
    View::Traffic(TrafficView::Congestion),
    View::Traffic(TrafficView::Speed),
    View::Traffic(TrafficView::Volume),
    View::Traffic(TrafficView::Bottlenecks),
    View::Service(ServiceView::Quality),
    View::Service(ServiceView::Fire),
    View::Service(ServiceView::Police),
    View::Service(ServiceView::Healthcare),
    View::Service(ServiceView::Education),
    View::Service(ServiceView::Garbage),
    View::Service(ServiceView::Landfills),
    View::Transit(TransitView::Plain),
    View::Transit(TransitView::Routes),
    View::Transit(TransitView::Access),
    View::Transit(TransitView::Ridership),
    View::Transit(TransitView::Crowding),
    View::Transit(TransitView::Wait),
    View::Transit(TransitView::Reliability),
    View::Transit(TransitView::ModeShare),
    View::Transit(TransitView::Accessibility),
    View::Economy(EconomyView::Health),
    View::Economy(EconomyView::Jobs),
    View::Economy(EconomyView::Production),
    View::Economy(EconomyView::Shortages),
    View::Economy(EconomyView::FreightVolume),
    View::Economy(EconomyView::FreightRoutes),
    View::Economy(EconomyView::LogisticsDelay),
    View::Economy(EconomyView::Gateways),
    View::Economy(EconomyView::TradeFlow),
    View::Housing(HousingView::Affordability),
    View::Housing(HousingView::Occupancy),
    View::Housing(HousingView::Tenure),
    View::Housing(HousingView::Relocation),
    View::Housing(HousingView::Redevelopment),
];

impl View {
    pub fn from_code(code: u32) -> Option<Self> {
        VIEWS.get(code as usize).copied()
    }
}

/// Where a mark goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Cell(usize),
    /// One direction of a street, by the cells at its ends.
    Street([usize; 2]),
    /// Along road cells. Empty for trucks that are where they are going.
    Route(Vec<usize>),
    Line(Number),
    /// A stop and the road cells beside it.
    Stop(usize, Vec<usize>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub place: Place,
    pub value: f64,
    pub label: String,
}

impl Mark {
    /// A share of 1 for a cell, labelled in percent.
    fn share(cell: usize, share: f64) -> Self {
        let value = known_share(share);
        Self {
            place: Place::Cell(cell),
            value,
            label: percent(value),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub legend: String,
    pub marks: Vec<Mark>,
}

impl Overlay {
    pub fn of(city: &City, view: View) -> Self {
        match view {
            View::Traffic(view) => traffic::overlay(city, view),
            View::Service(view) => services::overlay(city, view),
            View::Transit(view) => transit::overlay(city, view),
            View::Economy(view) => economy::overlay(city, view),
            View::Housing(view) => housing::overlay(city, view),
        }
    }

    /// The legend, and then each mark by line.
    pub fn text(&self, width: usize) -> String {
        let at = |cell: usize| format!("{},{}", cell % width, cell / width);
        let all = |cells: &[usize]| {
            let cells = cells.iter().map(|&cell| at(cell));
            cells.collect::<Vec<_>>().join(" ")
        };
        let mut text = self.legend.clone();
        for Mark {
            place,
            value,
            label,
        } in &self.marks
        {
            let place = match place {
                Place::Cell(cell) => at(*cell),
                Place::Street(ends) => all(ends),
                Place::Route(cells) => all(cells),
                Place::Line(line) => format!("transit-line:{}", line.0),
                Place::Stop(stop, roads) => format!("{} / {}", at(*stop), all(roads)),
            };
            let value = plain(*value);
            text.push_str(&format!("\n{place}\t{value}\t{label}"));
        }
        text
    }
}

/// From 0 to 1, and 0 if it is unknown.
fn known_share(share: f64) -> f64 {
    if share.is_finite() {
        clamp01(share)
    } else {
        0.0
    }
}

fn percent(share: f64) -> String {
    plain(round(share * 100.0)) + "%"
}
