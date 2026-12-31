//! How streets do.

use prism_city::city::City;
use prism_city::levels::{Level, Levels, MOST_WATCHED};

use super::{Mark, Overlay, Place, percent};
use crate::numbers::fixed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrafficView {
    Congestion,
    Speed,
    Volume,
    Bottlenecks,
    /// What drivers know of each other.
    Detail,
}

pub fn overlay(city: &City, view: TrafficView) -> Overlay {
    let network = city.network();
    let levels = city.levels();
    let worst = &city.traffic_report().worst_bottlenecks;
    let mark = |&way: &usize| {
        let traffic = &city.traffic().streets()[way];
        let ends = network.ends_of(way);
        let (value, label) = match view {
            TrafficView::Congestion => {
                let share = traffic.congestion;
                (share, percent(share) + " congestion")
            }
            TrafficView::Speed => {
                let speed = traffic.cells_per_second;
                (speed, fixed(speed, 2) + " cells/s")
            }
            TrafficView::Volume => {
                let vehicles = traffic.weighted_vehicles;
                (vehicles, fixed(vehicles, 1) + " weighted vehicles")
            }
            TrafficView::Bottlenecks if worst.contains(&ends) => (1.0, "Bottleneck".to_owned()),
            TrafficView::Bottlenecks => (0.0, "Normal".to_owned()),
            TrafficView::Detail => {
                let way = network.carriageways()[way];
                match levels.along([way.from, way.to]) {
                    Level::Cars => (1.0, "Each car is foreseen".to_owned()),
                    Level::Flows => (0.0, "Traffic as it is now".to_owned()),
                }
            }
        };
        Mark {
            place: Place::Street(ends),
            value,
            label,
        }
    };
    let legend = match view {
        TrafficView::Congestion => "Congestion: 0% free-flow → 100% severe",
        TrafficView::Speed => "Speed: lower values indicate slower traffic",
        TrafficView::Volume => "Volume: weighted vehicles currently using each directed road edge",
        TrafficView::Bottlenecks => "Bottlenecks: highest congestion × volume edges",
        TrafficView::Detail => &detail(&levels),
    };
    Overlay {
        legend: legend.to_owned(),
        marks: network.ways_by_ends().iter().map(mark).collect(),
    }
}

/// What drivers know, and how much more of the city can be watched closely.
fn detail(levels: &Levels) -> String {
    match levels.usual() {
        Level::Cars => {
            "What drivers know: where each car will be, on all streets, because the city is small"
                .to_owned()
        }
        Level::Flows => format!(
            "What drivers know: how full streets are now. On wide lines, which you watch closely, also where each car will be: {} of at most {MOST_WATCHED} junctions",
            levels.count()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_says_what_drivers_know() {
        let city = City::living().ok().unwrap();
        let known = overlay(&city, TrafficView::Detail);
        assert!(
            known.legend.contains("the city is small"),
            "{}",
            known.legend
        );
        assert_eq!(known.marks.len(), city.network().carriageways().len());
        assert!(known.marks.iter().all(|it| it.value == 1.0));
        let large = Levels::all(Level::Flows);
        assert!(detail(&large).contains("0 of at most 4000 junctions"));
    }
}
