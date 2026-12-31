//! What the player asks about services.

use std::collections::{HashMap, HashSet};

use prism_domain::cadastre::id_order::compare_ids;
use prism_domain::compat::city_save::{SavedCallStatus, SavedDuty};
use prism_world::js_math::clamp01;
use serde::Serialize;

use crate::calls::Call;
use crate::coverage::{Access, Streets};
use crate::field_services::FieldServices;
use crate::service_demand::{Needs, Site};
use crate::services::{DEPARTMENTS, Department, ServiceKind, Services};
use crate::upkeep::{Asset, RenewalQuote};
use crate::waste_sites::LANDFILL_VOLUME;

const TOLERANCE: f64 = 1e-9;
/// The player sees this many renewals at most.
const LISTED_RENEWALS: usize = 12;

/// One department in one district.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictService {
    pub facilities: u32,
    pub staff: u64,
    pub effective_capacity: f64,
    pub measured_demand: f64,
    pub waiting_calls: u32,
    /// Answered from the district itself.
    pub local_calls: u32,
    pub serving_other_districts: u32,
    pub served_from_other_districts: u32,
    /// Share of the demand that is reached. None without demand.
    pub coverage: Option<f64>,
    #[serde(skip)]
    reached: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictReport {
    pub district_id: String,
    pub occupied_buildings: u32,
    /// Buildings that are too new to have been measured.
    pub unassessed_buildings: u32,
    /// In the order of `DEPARTMENTS`.
    pub departments: [DistrictService; 5],
}

/// What is known about the city's buildings, by cell.
pub(crate) struct Measured<'a> {
    pub sites: &'a [Site],
    pub needs: &'a HashMap<usize, Needs>,
    pub access: &'a HashMap<usize, Access>,
}

pub(crate) fn district_reports(
    measured: &Measured,
    services: &Services,
    field_services: &FieldServices,
) -> Vec<DistrictReport> {
    let districts = &field_services.districts;
    let district_at = |cell: usize| districts.by_cell[cell];
    let new_report = |name: &String| DistrictReport {
        district_id: name.clone(),
        occupied_buildings: 0,
        unassessed_buildings: 0,
        departments: Default::default(),
    };
    let mut reports: Vec<_> = districts.names.iter().map(new_report).collect();

    for site in measured.sites {
        let Some(district) = district_at(site.cell) else {
            continue;
        };
        let report = &mut reports[district];
        report.occupied_buildings += 1;
        let known = measured
            .needs
            .get(&site.cell)
            .zip(measured.access.get(&site.cell));
        let Some((needs, access)) = known else {
            report.unassessed_buildings += 1;
            continue;
        };
        for (row, department) in report.departments.iter_mut().zip(DEPARTMENTS) {
            let need = needs.of(department);
            if need > 0.0 {
                row.measured_demand += need;
                row.reached += need * clamp01(access.of(department));
            }
        }
    }

    // In the order of characters, which can change the last digit of the sum.
    let mut facilities: Vec<_> = services.list().iter().collect();
    facilities.sort_by_key(|service| &service.id);
    for service in facilities {
        if let Some(district) = district_at(service.cell) {
            let row = &mut reports[district].departments[row_of(service.definition.department)];
            row.facilities += 1;
            row.staff += service.upkeep.staff;
            row.effective_capacity += service.operation().effective_capacity;
        }
    }

    let used: HashSet<_> = measured.sites.iter().map(|site| site.cell).collect();
    for call in field_services.calls.open() {
        let district = district_at(call.building);
        if let Some(district) = district.filter(|_| used.contains(&call.building)) {
            let from = call.response.facility;
            let from = from.map(|at| district_at(services.list()[at].cell));
            count_call(&mut reports, call, district, from.flatten());
        }
    }

    for row in reports
        .iter_mut()
        .flat_map(|report| &mut report.departments)
    {
        if row.measured_demand > 0.0 {
            row.coverage = Some(clamp01(row.reached / row.measured_demand));
        }
    }
    reports
}

fn row_of(department: Department) -> usize {
    department as usize - 1
}

fn count_call(reports: &mut [DistrictReport], call: &Call, district: usize, from: Option<usize>) {
    let row = row_of(call.kind.department());
    if call.status == SavedCallStatus::Waiting {
        reports[district].departments[row].waiting_calls += 1;
    } else if let Some(from) = from {
        if from == district {
            reports[district].departments[row].local_calls += 1;
        } else {
            reports[district].departments[row].served_from_other_districts += 1;
            reports[from].departments[row].serving_other_districts += 1;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Renewal {
    pub quote: RenewalQuote,
    /// Whether the facility works better at once, and does not only last longer.
    pub operational_benefit: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Renewals {
    pub total: usize,
    /// The most worn ones.
    pub items: Vec<Renewal>,
}

/// Buildings and fleets that can be renewed, at facilities in these cells.
pub(crate) fn renewals(services: &Services, is_shown: impl Fn(usize) -> bool) -> Renewals {
    let mut items = Vec::with_capacity(LISTED_RENEWALS);
    let mut total = 0;
    let shown = services.list().iter();
    for service in shown.filter(|service| is_shown(service.cell)) {
        for asset in [Asset::Building, Asset::Fleet] {
            let quote = service.renewal(asset);
            let Some(quote) = quote.filter(|quote| quote.eligible) else {
                continue;
            };
            let (before, after) = (&quote.before, &quote.after);
            let operational_benefit = after.effective_capacity > before.effective_capacity
                || after.vehicles_in_service > before.vehicles_in_service
                || after.vehicles_in_service > 0 && after.recovery_ticks < before.recovery_ticks;
            total += 1;
            retain_renewal(
                &mut items,
                Renewal {
                    quote,
                    operational_benefit,
                },
            );
        }
    }
    Renewals { total, items }
}

/// Keep just the first twelve of the stable condition/identifier ranking.
/// Insert after equal keys: facility traversal order and building-before-fleet
/// are the tie breaks in the original two stable sorts.
fn retain_renewal(items: &mut Vec<Renewal>, item: Renewal) {
    let at = items.partition_point(|present| {
        let order = present
            .quote
            .condition
            .total_cmp(&item.quote.condition)
            .then_with(|| compare_ids(&present.quote.facility_id, &item.quote.facility_id));
        !order.is_gt()
    });
    if at < LISTED_RENEWALS {
        if items.len() == LISTED_RENEWALS {
            items.pop();
        }
        items.insert(at, item);
    }
}

/// What keeps a landfill from closing, as far as storage goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LandfillReadiness {
    pub cell: usize,
    /// Waste that is not buried yet.
    pub queued: f64,
    pub buried: f64,
    /// For more waste, at all other landfills.
    pub room_elsewhere: f64,
}

impl LandfillReadiness {
    /// Whether the others could not take what is queued and more.
    pub fn lacks_replacement(&self) -> bool {
        self.room_elsewhere <= self.queued
    }
}

/// In the order of the game's names.
pub(crate) fn landfill_readiness(services: &Services) -> Vec<LandfillReadiness> {
    let list = services.by_name().into_iter();
    let list = list.map(|at| (at, &services.list()[at]));
    let landfills = list.filter(|(_, it)| it.definition == ServiceKind::Landfill.definition());
    let sites = landfills.map(|(at, service)| {
        let waste = services.waste().site(at).copied().unwrap_or_default();
        let queued = waste.intake + waste.residue;
        let room = f64::max(0.0, LANDFILL_VOLUME - waste.buried - queued);
        (service.cell, queued, waste.buried, room)
    });
    let sites: Vec<_> = sites.collect();
    let total = sites.iter().fold(0.0, |sum, (.., room)| sum + room);
    let readiness = sites
        .iter()
        .map(|&(cell, queued, buried, room)| LandfillReadiness {
            cell,
            queued,
            buried,
            room_elsewhere: total - room,
        });
    readiness.collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosingRefusal {
    /// There is no such landfill.
    Unavailable,
    HoldsWaste,
    TruckIsOut,
    /// A call, also one that is over, names the landfill or its trucks.
    NamedByCall,
    /// The landfills that trucks can reach from here cannot take over.
    NoReplacement,
}

/// Finds a landfill that can close, by its name.
pub(crate) fn closable_landfill(
    name: &str,
    services: &Services,
    field_services: &FieldServices,
    streets: Streets,
) -> Result<usize, ClosingRefusal> {
    let (at, replacement) = assess_landfill(name, services, field_services, streets)?;
    replacement.check()?;
    Ok(at)
}

/// Effective capacity elsewhere and the first obstacle at each excluded landfill.
#[derive(Default, Debug)]
pub struct ReplacementCapacity {
    pub needed: f64,
    pub available: f64,
    pub full: usize,
    pub inactive: usize,
    pub disconnected: usize,
}

impl ReplacementCapacity {
    pub fn check(&self) -> Result<(), ClosingRefusal> {
        if self.available <= 0.0 || self.available + TOLERANCE < self.needed {
            return Err(ClosingRefusal::NoReplacement);
        }
        Ok(())
    }
}

/// Only empty sites without outstanding duties reach the capacity check.
pub(crate) fn assess_landfill(
    name: &str,
    services: &Services,
    field_services: &FieldServices,
    streets: Streets,
) -> Result<(usize, ReplacementCapacity), ClosingRefusal> {
    let landfill = ServiceKind::Landfill.definition();
    let at = services
        .find(name)
        .filter(|&at| services.list()[at].definition == landfill)
        .ok_or(ClosingRefusal::Unavailable)?;
    let waste = services.waste().site(at).copied().unwrap_or_default();
    if waste.intake > 0.0 || waste.residue > 0.0 || waste.buried > 0.0 {
        return Err(ClosingRefusal::HoldsWaste);
    }
    let trucks = field_services.responders.list().iter();
    let trucks: Vec<_> = trucks.filter(|truck| truck.facility == at).collect();
    let is_home = |duty| matches!(duty, SavedDuty::Idle | SavedDuty::Unavailable);
    if trucks
        .iter()
        .any(|truck| truck.call.is_some() || !is_home(truck.duty))
    {
        return Err(ClosingRefusal::TruckIsOut);
    }
    let names_it = |call: &Call| {
        let vehicle = call.response.vehicle.as_ref();
        call.response.facility == Some(at)
            || vehicle.is_some_and(|name| trucks.iter().any(|truck| truck.name == *name))
    };
    if field_services.calls.any(names_it) {
        return Err(ClosingRefusal::NamedByCall);
    }

    let doors = streets.doors(services.list()[at].cell);
    let leads = |from, to| streets.network.quickest_route(from, to).is_some();
    let is_reached = |cell| {
        let others = streets.doors(cell);
        doors.iter().any(|&from| {
            let mut others = others.iter();
            others.any(|&to| leads(from, to) && leads(to, from))
        })
    };
    let mut replacement = ReplacementCapacity {
        needed: services.list()[at].operation().effective_capacity,
        ..Default::default()
    };
    for other in services.of(Department::Garbage) {
        let service = &services.list()[other];
        if other == at || service.definition != landfill {
            continue;
        }
        let operation = service.operation();
        let waste = services.waste().site(other).copied().unwrap_or_default();
        let room = LANDFILL_VOLUME - waste.buried - waste.intake - waste.residue;
        if room <= 0.0 {
            replacement.full += 1;
        } else if operation.effective_capacity <= 0.0 || operation.vehicles_in_service == 0 {
            replacement.inactive += 1;
        } else if !is_reached(service.cell) {
            replacement.disconnected += 1;
        } else {
            replacement.available += operation.effective_capacity;
        }
    }
    Ok((at, replacement))
}

#[cfg(test)]
mod renewal_ranking_tests {
    use super::*;
    use crate::services::{Service, Upkeep};
    use prism_domain::cadastre::id_order::id_key;

    fn candidates(count: usize) -> Vec<Renewal> {
        let definition = ServiceKind::FireStation.definition();
        let mut items = Vec::new();
        for at in (0..count).rev() {
            let mut upkeep = Upkeep::when_opened(definition);
            upkeep.condition = (at % 17 + 35) as f64;
            upkeep.fleet_condition = upkeep.condition;
            let facility = Service {
                id: format!("service:{}", at + 1),
                definition,
                cell: at,
                upkeep,
                power: 1.0,
                vehicles: 2,
            };
            for asset in [Asset::Building, Asset::Fleet] {
                items.push(Renewal {
                    quote: facility.renewal(asset).expect("eligible fixture"),
                    operational_benefit: at % 2 == 0,
                });
            }
        }
        items
    }

    fn full_sort(mut items: Vec<Renewal>) -> Vec<Renewal> {
        items.sort_by_cached_key(|item| id_key(&item.quote.facility_id));
        items.sort_by(|a, b| a.quote.condition.total_cmp(&b.quote.condition));
        items.truncate(LISTED_RENEWALS);
        items
    }

    #[test]
    #[ignore = "manual same-process procurement ranking benchmark"]
    fn ranking_benchmark() {
        use std::hint::black_box;
        use std::time::Instant;
        let fixture = candidates(10_000);
        let mut full = Vec::new();
        let mut bounded = Vec::new();
        for round in 0..12 {
            for is_full in [round % 2 == 0, round % 2 != 0] {
                let items = fixture.clone();
                let start = Instant::now();
                let result = if is_full {
                    full_sort(items)
                } else {
                    let mut kept = Vec::new();
                    for item in items {
                        retain_renewal(&mut kept, item);
                    }
                    kept
                };
                let elapsed = start.elapsed().as_secs_f64() * 1000.0;
                black_box(result);
                if is_full {
                    full.push(elapsed);
                } else {
                    bounded.push(elapsed);
                }
            }
        }
        full.sort_by(f64::total_cmp);
        bounded.sort_by(f64::total_cmp);
        println!(
            "CIV-02 20000 candidates: full median {:.3}ms bounded median {:.3}ms",
            full[full.len() / 2],
            bounded[bounded.len() / 2]
        );
    }

    #[test]
    fn bounded_ranking_matches_stable_full_sort() {
        for count in [0, 1, 5, 6, 7, 49, 1024] {
            let mut items = candidates(count);
            // Legacy collation can give distinct IDs equal keys. Preserve source order.
            if count >= 7 {
                items[0].quote.facility_id = "service:1".to_owned();
                items[1].quote.facility_id = "service:\u{0001}1".to_owned();
                items[0].quote.condition = -0.0;
                items[1].quote.condition = 0.0;
                items[2].quote.condition = f64::NAN;
                items[3].quote.condition = -0.0;
                items[3].quote.facility_id = "service:\u{0001}1".to_owned();
            }
            let expected = full_sort(items.clone());
            let mut kept = Vec::new();
            for item in items {
                retain_renewal(&mut kept, item);
                assert!(kept.len() <= LISTED_RENEWALS);
            }
            assert_eq!(kept, expected);
        }
    }
}
