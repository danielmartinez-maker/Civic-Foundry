//! What the map can show on top of the city, from the overlay layers in `src/rendering/`.

mod economy;
mod housing;
mod services;
mod traffic;
mod transit;

use prism_city::city::City;
use prism_city::economy::names::LineNumber;
use prism_city::nearness::Nearness;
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

/// All views and what the page calls them within their kind. The position is the code.
const VIEWS: [(&str, View); 55] = [
    ("congestion", View::Traffic(TrafficView::Congestion)),
    ("speed", View::Traffic(TrafficView::Speed)),
    ("volume", View::Traffic(TrafficView::Volume)),
    ("bottlenecks", View::Traffic(TrafficView::Bottlenecks)),
    ("quality", View::Service(ServiceView::Quality)),
    ("fire", View::Service(ServiceView::Fire)),
    ("police", View::Service(ServiceView::Police)),
    ("healthcare", View::Service(ServiceView::Healthcare)),
    ("education", View::Service(ServiceView::Education)),
    ("garbage", View::Service(ServiceView::Garbage)),
    ("landfill-readiness", View::Service(ServiceView::Landfills)),
    ("", View::Transit(TransitView::Plain)),
    ("routes", View::Transit(TransitView::Routes)),
    ("access", View::Transit(TransitView::Access)),
    ("ridership", View::Transit(TransitView::Ridership)),
    ("crowding", View::Transit(TransitView::Crowding)),
    ("wait", View::Transit(TransitView::Wait)),
    ("reliability", View::Transit(TransitView::Reliability)),
    ("mode-share", View::Transit(TransitView::ModeShare)),
    ("accessibility", View::Transit(TransitView::Accessibility)),
    ("firm-health", View::Economy(EconomyView::Health)),
    ("jobs", View::Economy(EconomyView::Jobs)),
    ("production", View::Economy(EconomyView::Production)),
    ("shortages", View::Economy(EconomyView::Shortages)),
    ("freight-volume", View::Economy(EconomyView::FreightVolume)),
    ("freight-routes", View::Economy(EconomyView::FreightRoutes)),
    (
        "logistics-delay",
        View::Economy(EconomyView::LogisticsDelay),
    ),
    ("gateways", View::Economy(EconomyView::Gateways)),
    ("trade-flow", View::Economy(EconomyView::TradeFlow)),
    ("affordability", View::Housing(HousingView::Affordability)),
    ("occupancy", View::Housing(HousingView::Occupancy)),
    ("tenure", View::Housing(HousingView::Tenure)),
    (
        "relocation-pressure",
        View::Housing(HousingView::Relocation),
    ),
    (
        "redevelopment-pressure",
        View::Housing(HousingView::Redevelopment),
    ),
    ("parks", View::Service(ServiceView::Parks)),
    ("approval", View::Housing(HousingView::Approval)),
    ("heat", View::Service(ServiceView::Heat)),
    ("flu", View::Service(ServiceView::Flu)),
    ("illness", View::Service(ServiceView::Illness)),
    ("floods", View::Service(ServiceView::Floods)),
    ("earthquakes", View::Service(ServiceView::Earthquakes)),
    ("condition", View::Service(ServiceView::Condition)),
    ("air", View::Service(ServiceView::Air)),
    ("noise", View::Service(ServiceView::Noise)),
    ("poverty", View::Housing(HousingView::Poverty)),
    ("stress", View::Housing(HousingView::Stress)),
    ("names", View::Housing(HousingView::Names)),
    ("clusters", View::Economy(EconomyView::Clusters)),
    ("jobs-nearby", View::Housing(HousingView::JobsNearby)),
    ("people-nearby", View::Economy(EconomyView::PeopleNearby)),
    ("power-lines", View::Service(ServiceView::PowerLines)),
    ("water-pipes", View::Service(ServiceView::WaterPipes)),
    ("heating", View::Service(ServiceView::Heating)),
    ("dirty-ground", View::Service(ServiceView::DirtyGround)),
    ("detail", View::Traffic(TrafficView::Detail)),
];

/// What the player chooses a view from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Traffic,
    Service,
    Transit,
    Economy,
    Housing,
}

impl View {
    /// Whether the legend contains a value which changes with the city.
    pub fn has_live_legend(self) -> bool {
        matches!(
            self,
            Self::Traffic(TrafficView::Detail)
                | Self::Service(
                    ServiceView::Landfills
                        | ServiceView::Parks
                        | ServiceView::Heat
                        | ServiceView::Flu
                        | ServiceView::PowerLines
                        | ServiceView::WaterPipes
                        | ServiceView::Heating
                )
                | Self::Housing(HousingView::Approval)
                | Self::Transit(
                    TransitView::Wait
                        | TransitView::Ridership
                        | TransitView::ModeShare
                        | TransitView::Accessibility
                )
        )
    }

    pub fn layer(self) -> Layer {
        match self {
            Self::Traffic(_) => Layer::Traffic,
            Self::Service(_) => Layer::Service,
            Self::Transit(_) => Layer::Transit,
            Self::Economy(_) => Layer::Economy,
            Self::Housing(_) => Layer::Housing,
        }
    }

    pub fn named(layer: Layer, name: &str) -> Option<Self> {
        let mut views = VIEWS.iter().filter(|it| !it.0.is_empty());
        let found = views.find(|it| it.1.layer() == layer && it.0 == name);
        found.map(|it| it.1)
    }

    pub fn from_code(code: u32) -> Option<Self> {
        VIEWS.get(code as usize).map(|it| it.1)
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
    Line(LineNumber),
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
                Place::Line(line) => line.to_string(),
                Place::Stop(stop, roads) => format!("{} / {}", at(*stop), all(roads)),
            };
            let value = plain(*value);
            text.push_str(&format!("\n{place}\t{value}\t{label}"));
        }
        text
    }
}

/// A mark for each lot of which this is known.
fn nearby(city: &City, share: fn(&Nearness, usize) -> Option<f64>) -> Vec<Mark> {
    let lots = city.lots().iter();
    let known = lots.filter_map(|lot| Some((lot.cell, share(city.nearness(), lot.cell)?)));
    known
        .map(|(cell, share)| Mark::share(cell, share))
        .collect()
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

#[cfg(test)]
mod legend_tests {
    use super::*;

    #[test]
    fn wait_legend_changes_on_ordinary_ticks_and_requests_refresh() {
        let town = include_str!("../../tests/saves/towns.jsonl")
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("JSON"))
            .find(|town| town["name"] == "transit 1")
            .expect("transit fixture");
        let mut city = City::load(town["save"].to_string().as_bytes()).expect("city");
        let wait = View::Transit(TransitView::Wait);
        let legend = Overlay::of(&city, wait).legend;
        assert!(legend.contains("188 ticks"), "{legend}");
        for _ in 0..30 {
            city.step().expect("tick");
        }
        let legend = Overlay::of(&city, wait).legend;
        assert!(legend.contains("109 ticks"), "{legend}");
        for view in [
            TransitView::Wait,
            TransitView::Ridership,
            TransitView::ModeShare,
            TransitView::Accessibility,
        ] {
            assert!(
                View::Transit(view).has_live_legend(),
                "{view:?} should refresh"
            );
        }
        for view in [
            TransitView::Plain,
            TransitView::Routes,
            TransitView::Access,
            TransitView::Crowding,
            TransitView::Reliability,
        ] {
            assert!(
                !View::Transit(view).has_live_legend(),
                "{view:?} has a static legend"
            );
        }
    }
}
