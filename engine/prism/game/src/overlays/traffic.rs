//! How streets do, from `TrafficOverlayLayer.ts`.

use prism_city::city::City;

use super::{Mark, Overlay, Place, percent};
use crate::numbers::fixed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrafficView {
    Congestion,
    Speed,
    Volume,
    Bottlenecks,
}

pub fn overlay(city: &City, view: TrafficView) -> Overlay {
    let network = city.network();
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
    };
    Overlay {
        legend: legend.to_owned(),
        marks: network.ways_by_ends().iter().map(mark).collect(),
    }
}
