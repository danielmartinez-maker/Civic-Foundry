//! How a district is served, from `describeServiceDistrict`.

use prism_city::service_reports::{DistrictReport, DistrictService};

use crate::numbers::{fixed, whole};

/// In the order of `DEPARTMENTS`.
const NAMES: [&str; 5] = ["Fire", "Police", "Healthcare", "Education", "Waste"];

pub fn lines(report: &DistrictReport) -> Vec<String> {
    let summary = format!(
        "{} occupied buildings · {} awaiting assessment",
        report.occupied_buildings, report.unassessed_buildings
    );
    let departments = NAMES.into_iter().zip(&report.departments);
    let departments = departments.map(|(name, service)| department(name, service));
    std::iter::once(summary).chain(departments).collect()
}

fn department(name: &str, service: &DistrictService) -> String {
    let coverage = match service.coverage {
        None => "no measured load".to_owned(),
        Some(share) => format!("{}% measured access", whole(share * 100.0)),
    };
    let facilities = match service.facilities {
        1 => "1 facility".to_owned(),
        count => format!("{count} facilities"),
    };
    format!(
        "{name}: {coverage}. {facilities}, {} staff, {} effective capacity. Calls: {} waiting, {} local, {} from other districts, {} sent out.",
        service.staff,
        fixed(service.effective_capacity, 1),
        service.waiting_calls,
        service.local_calls,
        service.served_from_other_districts,
        service.serving_other_districts,
    )
}
