//! What the Inspector says about something the player clicked.

pub mod area;
mod building;
mod business;
pub mod cemetery;
pub mod college;
pub mod controls;
pub mod district;
pub mod editors;
pub mod equipment;
pub mod festival;
pub(crate) mod firm_moves;
pub mod fleet;
pub(crate) mod ground;
pub mod heating;
pub mod heritage;
mod homes;
mod hotel;
pub mod household;
pub mod journey;
pub mod land;
pub mod library;
pub mod parcel;
pub mod park;
mod project;
pub mod station_interior;
pub(crate) use project::company_name;
pub mod property;
pub mod public_homes;
pub mod rental_covenant;
mod service;
pub mod shelter;
pub mod soil_treatment;
pub mod source;
pub mod stadium;
pub mod transit;
mod utility;

use crate::panels::{air, earthquakes, flood_insurance, floods, inspections, reconstruction};
use prism_city::city::City;

pub use business::{has_input_arrivals, input_arrival_html, warehouse_expansion_html};
pub use ground::season_name;
pub use service::{
    clinical_study, clinical_study_completed, clinical_study_history, hospital_board,
};

/// A title, and plain text by line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inspection {
    pub kind: &'static str,
    pub title: String,
    pub lines: Vec<String>,
}

impl Inspection {
    /// The kind, the title and the lines.
    pub fn text(&self) -> String {
        format!("{}\n{}\n{}", self.kind, self.title, self.lines.join("\n"))
    }
}

/// What is in a cell of the map.
pub fn cell(city: &City, cell: usize) -> Inspection {
    let mut inspection = describe(city, cell);
    if let Some(address) =
        crate::street_directory::at(city.roads().cells(), city.world.terrain().grid.width, cell)
    {
        inspection
            .lines
            .push(format!("Street directory: {}", address.caption()));
    }
    inspection.lines.extend(floods::at(city, cell));
    inspection.lines.extend(flood_insurance::at(city, cell));
    inspection.lines.extend(reconstruction::at(city, cell));
    inspection.lines.extend(inspections::at(city, cell));
    inspection.lines.extend(earthquakes::at(city, cell));
    inspection.lines.push(air::at(city.air(), cell));
    inspection
}

fn describe(city: &City, cell: usize) -> Inspection {
    let transit = city.transit();
    let mut depots = transit.fleet().depots().iter();
    if let Some((&number, depot)) = depots.find(|(_, it)| it.cell == cell) {
        return transit::depot(city, number, depot);
    }
    let mut stops = transit.stops().iter();
    if let Some((&number, &stop)) = stops.find(|(_, it)| it.cell == cell) {
        return transit::stop(city, number, stop);
    }
    if city.buildings().on_lots().contains_key(&cell) {
        return building::building(city, cell);
    }
    if let Some(at) = city.services().at(cell) {
        return service::facility(city, at);
    }
    let mut utilities = city.utilities().list().iter();
    if let Some(found) = utilities.find(|it| it.cell == cell) {
        return utility::facility(city, found);
    }
    if city.parks().at(cell).is_some() {
        return park::park(city, cell);
    }
    if city.hotels().at(cell).is_some() {
        return hotel::hotel(city, cell);
    }
    if let Some(it) = city.stadium().filter(|it| it.cell() == cell) {
        return stadium::stadium(city, it);
    }
    if let Some(it) = city.training().college().filter(|it| it.cell == cell) {
        return college::college(city, it);
    }
    if city.heating().is_at(cell) {
        return heating::plant(city, cell);
    }
    if let Some(it) = city.funerals().at(cell) {
        return cemetery::cemetery(city, cell, it);
    }
    if let Some(beds) = city.shelters().at(cell) {
        return shelter::shelter(city, cell, beds);
    }
    if let Some(it) = city.libraries().at(cell).copied() {
        return library::library(city, cell, &it);
    }
    match city.roads().cells()[cell] {
        Some(road) => ground::road(city, cell, road),
        None => ground::land(city, cell),
    }
}
