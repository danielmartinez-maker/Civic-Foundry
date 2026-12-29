//! Homes and those who live in them.

use std::collections::HashMap;

use prism_city::city::City;
use prism_city::zones::ZoneKind;
use prism_world::js_math::max;

use super::{Mark, Overlay, Place, known_share, nearby};
use crate::numbers::fixed;
use crate::panels::opinion::verdict;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HousingView {
    Affordability,
    Occupancy,
    Tenure,
    Relocation,
    Redevelopment,
    /// Whether those who live there approve of the city.
    Approval,
    /// How many households are poor.
    Poverty,
    /// How many households are under stress.
    Stress,
    /// What people say about the districts.
    Names,
    /// How many of all jobs are near a lot.
    JobsNearby,
}

/// The most pressure there can be on a building to make way.
const HIGHEST_PRESSURE: f64 = 1.25;

pub fn overlay(city: &City, view: HousingView) -> Overlay {
    let legend = match view {
        HousingView::Affordability => {
            "Housing affordability: 0% economically inaccessible → 100% affordable across income bands."
        }
        HousingView::Occupancy => {
            "Residential occupancy: 0% empty → 100% of physical resident capacity assigned."
        }
        HousingView::Tenure => {
            "Housing tenure: 0% renter-only → 100% owner-occupied among assigned residents."
        }
        HousingView::Relocation => {
            "Relocation pressure: 0% stable → 100% maximum modeled movement, displacement, and cost-burden pressure."
        }
        HousingView::Approval => return approval(city),
        HousingView::Poverty => return poverty(city),
        HousingView::Stress => return stress(city),
        HousingView::Names => return names(city),
        HousingView::JobsNearby => {
            return Overlay {
                legend: "Jobs nearby: 0% no job is quick to get to → 100% all of the city's. Homes are worth more where many are.".to_owned(),
                marks: nearby(city, |it, cell| it.jobs(cell)),
            };
        }
        HousingView::Redevelopment => {
            "Redevelopment pressure: 0.00 none → 1.25 maximum modeled pressure; labels show raw pressure."
        }
    };
    Overlay {
        legend: legend.to_owned(),
        marks: if view == HousingView::Redevelopment {
            redevelopment(city)
        } else {
            homes(city, view)
        },
    }
}

fn homes(city: &City, view: HousingView) -> Vec<Mark> {
    let offers = city.outlook().affordability.by_building.iter();
    let offers: HashMap<_, _> = offers.map(|it| (it.cell, it)).collect();
    let people = city.residents().report().by_building.iter();
    let people: HashMap<_, _> = people.map(|it| (it.cell, it)).collect();
    let sites = city.sites();
    let homes = sites
        .iter()
        .filter(|site| site.definition.zone == ZoneKind::Residential);
    let marks = homes.filter_map(|site| {
        let (offer, people) = (offers.get(&site.cell)?, people.get(&site.cell)?);
        let residents = people.assigned_residents;
        let share = match view {
            HousingView::Affordability => offer.affordability_score,
            HousingView::Occupancy => offer.occupancy_rate,
            HousingView::Tenure if residents > 0.0 => people.owner_residents / residents,
            HousingView::Tenure => 0.0,
            HousingView::Relocation
            | HousingView::Redevelopment
            | HousingView::Approval
            | HousingView::Poverty
            | HousingView::Stress
            | HousingView::Names
            | HousingView::JobsNearby => {
                let left = people.moved_out_residents_this_cycle;
                let troubled =
                    left + people.displaced_residents_this_cycle + people.cost_burdened_residents;
                troubled / max(1.0, residents + left)
            }
        };
        Some(Mark::share(site.cell, share))
    });
    marks.collect()
}

fn approval(city: &City) -> Overlay {
    let opinion = city.public_opinion();
    let Some(all) = opinion.city else {
        return Overlay {
            legend: "Approval of the city: nobody lives here yet.".to_owned(),
            marks: Vec::new(),
        };
    };
    let homes = opinion.homes.iter();
    Overlay {
        legend: format!(
            "Approval of the city at home: 0% nobody → 100% everyone. All together: {}",
            verdict(&all)
        ),
        marks: homes
            .map(|(cell, it)| Mark::share(*cell, it.approval))
            .collect(),
    }
}

fn poverty(city: &City) -> Overlay {
    let homes = city.wealth().by_building.into_iter();
    Overlay {
        legend: "Poor households: 0% nobody → 100% everyone.".to_owned(),
        marks: homes
            .map(|(cell, it)| Mark::share(cell, it.share()))
            .collect(),
    }
}

fn stress(city: &City) -> Overlay {
    let homes = city.stress().1.into_iter();
    Overlay {
        legend: "Households under stress: 0% nobody → 100% everyone.".to_owned(),
        marks: homes
            .map(|(cell, it)| Mark::share(cell, it.share()))
            .collect(),
    }
}

/// Homes by the name of their district. An ordinary one is in the middle.
fn names(city: &City) -> Overlay {
    let homes = city.homes();
    Overlay {
        legend: "What people say about districts: 0% bad → 50% ordinary → 100% excellent."
            .to_owned(),
        marks: homes
            .iter()
            .map(|it| it.address.cell)
            .map(|cell| Mark::share(cell, 0.5 + city.reputation_at(cell) / 2.0))
            .collect(),
    }
}

fn redevelopment(city: &City) -> Vec<Mark> {
    let on_lots = city.buildings().on_lots();
    let is_home = |cell: &usize| {
        let building = on_lots.get(cell);
        building.is_some_and(|it| it.definition.zone == ZoneKind::Residential)
    };
    let pressures = city.pressures();
    let homes = pressures.into_iter().filter(|(cell, _)| is_home(cell));
    let marks = homes.map(|(cell, pressure)| Mark {
        place: Place::Cell(cell),
        value: known_share(pressure.pressure / HIGHEST_PRESSURE),
        label: fixed(pressure.pressure, 2),
    });
    marks.collect()
}
