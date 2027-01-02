//! What players can find out about a building. Nothing here changes the city.

use std::collections::BTreeSet;
use std::ops::Range;

use prism_domain::buildings::{Building, BuildingStatus, LotBuildingStatus};
use prism_domain::cadastre::geometry::point_in_ring;
use prism_domain::cadastre::id_order::{compare_ids, id_key};
use prism_domain::cadastre::types::{Parcel, WorldPoint};
use prism_domain::compat::city_save::{Quality, SavedCallStatus};
use prism_domain::property::{SavedApproval, SavedDisplacement, SavedOwner};
use prism_world::js_math::clamp;
use prism_world::terrain::Vegetation;

use super::building::Decision;
use super::{City, cooling_demand};
use crate::building_types::Definition;
use crate::calls::CallKind;
use crate::coverage::Access;
use crate::developers::{Award, Bid};
use crate::economy::names::StopNumber;
use crate::homes::Address;
use crate::lots::{CELL_METERS, lot_cell, lot_id, parse_cell};
use crate::network::{BICYCLE, TurnKind};
use crate::noise::{Cover, Field, HEARD, loudness};
use crate::property::construction::{FinancedProject, crew_demand};
use crate::property::home_market::Asking;
use crate::property::land::LandMarket;
use crate::property::mortgages::{HomeLoans, LoanOffer, LoanOffers, LoanRefusal};
use crate::redevelopment::{Pressure, Verdict};
use crate::roads::RoadKind;
use crate::routes::{Board, Route};
use crate::service_demand::FireRisk;
use crate::service_reports::{
    ClosingRefusal, LandfillReadiness, ReplacementCapacity, assess_landfill, closable_landfill,
    landfill_readiness,
};
use crate::travel::TransitMap;
use crate::travel::journeys::{Journey, Transfer, is_gentle};
use crate::utilities::{Utility, UtilityKind};
use crate::zones::Zoning;
use crate::zoning_rules::District;

/// Streets whose middle is at most this far away can be the loudest around, in cells.
const NEARBY: f64 = 3.0;

/// Streets have half the length of the land beside them.
const CYCLING_METERS: f64 = 10.0;
/// How many ticks a meter takes at 1 km/h.
const TICKS_PER_KPH_METER: f64 = 36.0;

/// How loud the streets around a cell are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// From 0 to 100.
    pub index: f64,
    /// The same if no walls and trees took any of it.
    pub in_the_open: f64,
    /// The cells of the loudest street. `None` if nobody drives.
    pub loudest: Option<[usize; 2]>,
}

/// What is known about a new building and those who had to leave for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Works<'a> {
    pub approval: Option<&'a SavedApproval>,
    pub displacement: Option<&'a SavedDisplacement>,
    pub project: Option<FinancedProject<'a>>,
}

impl City {
    pub fn address(&self, cell: usize) -> Address {
        Address::new(cell, self.world.terrain().grid.width)
    }

    /// The building in a cell as it stands on its parcels.
    pub fn standing_at(&self, cell: usize) -> Option<&Building> {
        self.buildings
            .standing_at(cell, self.world.terrain().grid.width)
    }

    /// The shares of the power and water it needs that a building gets.
    pub fn supplied(&self, cell: usize) -> (f64, f64) {
        let supplied = self.supply.buildings.get(&cell);
        supplied.map_or((0.0, 0.0), |it| (it.power, it.water))
    }

    /// The power that a building needs to stay cool right now.
    pub fn cooling_at(&self, cell: usize) -> f64 {
        let building = self.buildings.on_lots().get(&cell);
        building.map_or(0.0, |it| {
            cooling_demand(it.definition, self.heat(cell).local.air_temperature)
        })
    }

    pub fn access_at(&self, cell: usize) -> Option<&Access> {
        self.access.get(&cell)
    }

    pub fn quality_at(&self, cell: usize) -> Option<&Quality> {
        self.quality.get(&cell)
    }

    /// `None` for buildings that are not in use.
    pub fn fire_risk_at(&self, cell: usize) -> Option<FireRisk> {
        let unresolved = self.field_services.emergencies.unresolved();
        let fire = |cell: usize| unresolved.get(&cell).map_or(0.0, |it| it.fire);
        let risks = self.fire_risks(self.tick, fire);
        let risk = risks.into_iter().find(|(at, _)| *at == cell);
        risk.map(|(_, risk)| risk)
    }

    /// Whether firefighters from another district are on their way to a building or there.
    pub fn has_fire_help(&self, cell: usize) -> bool {
        let district_at = |cell: usize| self.field_services.districts.by_cell[cell];
        let Some(district) = district_at(cell) else {
            return false;
        };
        let services = self.services.list();
        self.field_services.calls.open().iter().any(|call| {
            let from = call.response.facility.map(|at| services[at].cell);
            call.kind == CallKind::Fire
                && call.building == cell
                && call.status != SavedCallStatus::Returning
                && from
                    .and_then(district_at)
                    .is_some_and(|from| from != district)
        })
    }

    /// `None` if there are no streets around.
    pub fn noise_at(&self, cell: usize) -> Option<Noise> {
        let width = self.world.terrain().grid.width;
        let place = (cell % width, cell / width);
        let streets = 0..self.traffic.streets().len();
        let near =
            streets.filter_map(|way| Some((self.network.ends_of(way), self.heard(way, place)?)));
        let mut near: Vec<_> = near.collect();
        if near.is_empty() {
            return None;
        }
        // The order matters for which of equally loud ones counts.
        near.sort_by_cached_key(|&(ends, _)| id_key(&self.network.edge_name(ends)));
        let mut highest = 0.0;
        let mut loudest = None;
        for ([from, to], loudness) in near {
            if loudness > highest {
                highest = loudness;
                loudest = Some([from.min(to), from.max(to)]);
            }
        }
        Some(Noise {
            index: self.noise_around(place, |cell| self.cover(cell)),
            in_the_open: self.noise_around(place, |_| Cover::Open),
            loudest,
        })
    }

    /// How loud a street alone would be in a cell without walls, with its column and row. `None`
    /// if it is too far away.
    fn heard(&self, way: usize, (x, y): (usize, usize)) -> Option<f64> {
        let (middle_x, middle_y) = self.middle_of(way);
        let (across, down) = (middle_x - x as f64, middle_y - y as f64);
        let distance = across * across + down * down;
        (distance <= NEARBY * NEARBY).then(|| self.loudness(way) / (1.0 + distance))
    }

    fn loudness(&self, way: usize) -> f64 {
        let traffic = &self.traffic.streets()[way];
        loudness(traffic.weighted_vehicles, traffic.cells_per_second)
    }

    fn middle_of(&self, way: usize) -> (f64, f64) {
        let width = self.world.terrain().grid.width;
        let place = |cell: usize| ((cell % width) as f64, (cell / width) as f64);
        let [(west, north), (east, south)] = self.network.ends_of(way).map(place);
        ((west + east) / 2.0, (north + south) / 2.0)
    }

    fn cover(&self, cell: usize) -> Cover {
        if self.is_built_on(cell) {
            Cover::Walls
        } else if self.parks.at(cell).is_some()
            || self.world.terrain().vegetation[cell] == Vegetation::Forest as u8
                && self.roads.cells()[cell].is_none()
        {
            Cover::Trees
        } else {
            Cover::Open
        }
    }

    /// The noise in some columns and rows, row by row. It is only right in those that are at least
    /// `HEARD` away from others that are left out.
    fn noise_in(
        &self,
        columns: Range<usize>,
        rows: Range<usize>,
        cover: impl Fn(usize) -> Cover,
    ) -> Vec<f64> {
        let width = self.world.terrain().grid.width;
        let cells = rows
            .clone()
            .flat_map(|y| columns.clone().map(move |x| y * width + x));
        let mut field = Field::new(columns.len(), cells.map(cover));
        for way in 0..self.traffic.streets().len() {
            let loudness = self.loudness(way);
            if loudness <= 0.0 {
                continue;
            }
            // Each end has half of it.
            for end in self.network.ends_of(way) {
                let (x, y) = (end % width, end / width);
                if columns.contains(&x) && rows.contains(&y) {
                    let cell = (y - rows.start) * columns.len() + x - columns.start;
                    field.add(cell, loudness / 2.0);
                }
            }
        }
        field.spread()
    }

    /// The noise in one cell, with its column and row.
    fn noise_around(&self, (x, y): (usize, usize), cover: impl Fn(usize) -> Cover) -> f64 {
        let grid = &self.world.terrain().grid;
        let around = |at: usize, end: usize| at.saturating_sub(HEARD)..end.min(at + HEARD + 1);
        let (columns, rows) = (around(x, grid.width), around(y, grid.height));
        let cell = (y - rows.start) * columns.len() + x - columns.start;
        self.noise_in(columns, rows, cover)[cell]
    }

    /// The index of `noise_at` for each cell, from 0 to 100.
    pub fn noise_everywhere(&self) -> Vec<f64> {
        let grid = &self.world.terrain().grid;
        self.noise_in(0..grid.width, 0..grid.height, |cell| self.cover(cell))
    }

    pub fn works_at(&self, cell: usize) -> Works<'_> {
        let Some(award) = self.developers.award_at(cell) else {
            return Works::default();
        };
        let cases = &self.property.displacements.saved().cases;
        Works {
            approval: self.property.permits.approval(award),
            displacement: cases.iter().find(|case| case.award_id == award),
            project: self.property.construction.project(award),
        }
    }

    /// The account of who owns the ground under a building.
    pub fn owner_at(&self, cell: usize) -> Option<SavedOwner> {
        let parcel = self.standing_at(cell)?.parcel_ids.first()?;
        let id = self.property.land.owner_of(parcel)?;
        self.property.ledger.account_of(id)
    }

    /// What sellers ask for a home that should cost `worth`, and how homes there did.
    pub fn asking_at(&self, cell: usize, worth: f64) -> Option<Asking> {
        self.property.home_market.asking(self.address(cell), worth)
    }

    /// The homes in a building whose owners can change their loan, and what one is worth.
    fn owned_homes_at(&self, cell: usize) -> Option<(Address, f64)> {
        let residents = &self.residents.report().by_building;
        let residents = residents.iter().find(|it| it.cell == cell)?;
        let is_open = self.standing_at(cell).is_none_or(|it| {
            matches!(it.status, BuildingStatus::Occupied | BuildingStatus::Vacant)
        });
        let building = self.buildings.on_lots().get(&cell)?;
        let is_used = building.status == LotBuildingStatus::Occupied;
        let address = self.address(cell);
        let (_, worth) = self.market.prices_at(address)?;
        (residents.owner_residents > 0.0 && is_open && is_used).then_some((address, worth))
    }

    /// One page of the loans in a building, with what a new one would be like.
    pub fn loan_offers_at(&self, cell: usize, page: usize) -> LoanOffers {
        self.owned_homes_at(cell)
            .map(|(address, worth)| {
                let rate = self.market.interest_rate;
                self.property.mortgages.offers(address, worth, rate, page)
            })
            .unwrap_or_default()
    }

    /// Replaces a loan with a cheaper one, if this still is the offer for it.
    pub(super) fn do_accept_loan(
        &mut self,
        cell: usize,
        offer: &LoanOffer,
    ) -> Result<(), LoanRefusal> {
        let (address, worth) = self.owned_homes_at(cell).ok_or(LoanRefusal::Property)?;
        let rate = self.market.interest_rate;
        let tick = self.tick as i64;
        let mortgages = &mut self.property.mortgages;
        mortgages.accept(address, offer, worth, rate, tick)
    }

    pub fn home_loans_at(&self, cell: usize) -> HomeLoans {
        self.property.mortgages.at(self.address(cell))
    }

    /// The pressure on a building to make way, and whether it will.
    pub fn prospects(&self, cell: usize) -> (Option<&Pressure>, Option<Verdict>) {
        let lot = lot_id(cell, self.world.terrain().grid.width);
        let plan = &self.outlook.redevelopment;
        let decision = plan.decisions.iter().find(|(id, _)| *id == lot);
        (
            plan.parcels.iter().find(|it| it.lot_id == lot),
            decision.map(|&(_, verdict)| verdict),
        )
    }
}

impl City {
    /// The pressure on each building to make way, by cell in the order of their names.
    pub fn pressures(&self) -> Vec<(usize, &Pressure)> {
        let grid = &self.world.terrain().grid;
        let parcels = self.outlook.redevelopment.parcels.iter();
        let pressures = parcels.filter_map(|it| Some((lot_cell(&it.lot_id, grid)?, it)));
        let mut pressures: Vec<_> = pressures.collect();
        pressures.sort_by_cached_key(|(_, it)| id_key(&it.lot_id));
        pressures
    }

    /// How far each landfill is from closing.
    pub fn landfill_readiness(&self) -> Vec<LandfillReadiness> {
        landfill_readiness(&self.services)
    }
}

/// Whether the street that a side of a parcel faces is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frontage {
    Street,
    Gone,
    Unknown,
}

impl City {
    /// The parcel in the middle of a cell. At a border, the one whose name comes first.
    pub fn parcel_at(&self, cell: usize) -> Option<&Parcel> {
        let width = self.world.terrain().grid.width;
        let middle = |at: usize| (at as f64 + 0.5) * CELL_METERS;
        let point = WorldPoint {
            x: middle(cell % width),
            y: middle(cell / width),
        };
        let near = self
            .parcels
            .parcel_ids_in_aabb(point.x, point.y, point.x, point.y);
        let is_here = |id: &String| {
            let ring = self.parcels.parcel_polygon(id);
            ring.is_ok_and(|ring| point_in_ring(point, &ring).unwrap_or(false))
        };
        let here = near.ok()?.into_iter().filter(is_here);
        let first = here.min_by(|a, b| compare_ids(a, b))?;
        self.parcels.get_parcel(&first)
    }

    /// The rules for a parcel. `None` if it has none that are known.
    pub fn district_of(&self, parcel: &Parcel) -> Option<&'static District> {
        if let Some(rules) = self.parcel_rules.get(&parcel.id) {
            return District::by_id(&rules.district_id);
        }
        let zoning = Zoning::of_parcels(&parcel.zoning_district_id);
        let known = zoning.map(District::of);
        known.or_else(|| District::by_id(&parcel.zoning_district_id))
    }

    /// The buildings on a parcel by name.
    pub fn standing_on(&self, parcel: &str) -> Vec<&Building> {
        let standing = self.buildings.standing().iter();
        let here = standing.filter(|it| it.parcel_ids.iter().any(|id| id == parcel));
        let mut here: Vec<_> = here.collect();
        here.sort_by_cached_key(|it| id_key(&it.id));
        here
    }

    /// Who owns land and what it was sold for.
    pub fn land(&self) -> &LandMarket {
        &self.property.land
    }

    /// The streets that a parcel is known to face.
    pub fn frontages(&self, parcel: &Parcel) -> Vec<Frontage> {
        let sides = parcel.frontage_edge_ids.iter();
        let frontage = |id: &String| match self.road_beside(id) {
            Some(Some(_)) => Frontage::Street,
            Some(None) => Frontage::Gone,
            None => Frontage::Unknown,
        };
        sides.map(frontage).collect()
    }
}

/// How the ground under the buildings in use is connected to other cities.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoadAccess {
    /// Roads that lead out of the region.
    pub ways_out: usize,
    pub connected: usize,
    /// How many are on roads that lead nowhere.
    pub cut_off: usize,
    /// How many have no road.
    pub without_road: usize,
    /// How many have a road, while no road leads out.
    pub unknown: usize,
    /// Parcels that buildings mention but that do not exist.
    pub missing_parcels: usize,
    /// The first of those that are cut off or without a road: their name, the cell in the
    /// middle, and whether there is a road.
    pub alerts: Vec<(String, usize, bool)>,
    /// Capacity, turn and route constraints among the connected parcels.
    pub constraints: AccessConstraints,
    /// The first connected parcels with a constraint: their name, the cell in
    /// the middle, and which constraints hold.
    pub constrained_alerts: Vec<ConstrainedParcel>,
}

/// How the access of connected occupied parcels is constrained. Every count
/// is of connected parcels only, and a parcel can count more than once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessConstraints {
    /// One live frontage road: closing it cuts the parcel off.
    pub single_frontage: usize,
    /// Every live frontage road is a local street, with no collector or
    /// arterial frontage to carry more traffic.
    pub local_only: usize,
    /// Every junction in front of the parcel bans a left turn for private
    /// cars.
    pub turn_limited: usize,
    /// At least one of the constraints above.
    pub constrained: usize,
}

/// A connected occupied parcel whose access is constrained.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstrainedParcel {
    pub id: String,
    /// The cell in the middle of the parcel.
    pub cell: usize,
    pub constraints: ParcelConstraints,
}

/// Which constraints hold for one connected parcel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParcelConstraints {
    pub single_frontage: bool,
    pub local_only: bool,
    pub turn_limited: bool,
}

impl ParcelConstraints {
    pub fn is_constrained(&self) -> bool {
        self.single_frontage || self.local_only || self.turn_limited
    }
}

/// The constraints of a connected parcel from the kinds of its live frontage
/// roads and, for each junction in front of it, whether that junction bans a
/// left turn for private cars.
fn constraints_of(frontage: &[RoadKind], doorstep_bans: &[bool]) -> ParcelConstraints {
    ParcelConstraints {
        single_frontage: frontage.len() == 1,
        local_only: !frontage.is_empty() && frontage.iter().all(|kind| *kind == RoadKind::Local),
        turn_limited: !doorstep_bans.is_empty() && doorstep_bans.iter().all(|ban| *ban),
    }
}

/// How many parcels `RoadAccess` lists.
const ALERTS: usize = 12;

impl City {
    pub fn road_access(&self) -> RoadAccess {
        let grid = &self.world.terrain().grid;
        let ways_out: Vec<_> = self
            .economy
            .gateways()
            .filter_map(|(place, _)| self.road_groups.at(place.cell(grid.width)))
            .collect();
        let mut report = RoadAccess {
            ways_out: ways_out.len(),
            ..RoadAccess::default()
        };
        let buildings = self.buildings.standing().iter();
        let used: BTreeSet<_> = buildings
            .filter(|it| it.status == BuildingStatus::Occupied)
            .flat_map(|it| &it.parcel_ids)
            .collect();
        for id in used {
            let Some(parcel) = self.parcels.get_parcel(id) else {
                report.missing_parcels += 1;
                continue;
            };
            let sides = parcel.frontage_edge_ids.iter();
            let mut roads: Vec<_> = sides.filter_map(|side| self.road_beside(side)?).collect();
            roads.sort_unstable();
            roads.dedup();
            let groups: Vec<_> = roads
                .iter()
                .filter_map(|road| self.road_groups.at(*road))
                .collect();
            let has_road = !groups.is_empty();
            if has_road && ways_out.is_empty() {
                report.unknown += 1;
                continue;
            }
            if groups.iter().any(|group| ways_out.contains(group)) {
                report.connected += 1;
                let kinds: Vec<_> = roads
                    .iter()
                    .filter_map(|road| self.roads.cells()[*road])
                    .collect();
                let bans: Vec<_> = self
                    .doorsteps(parcel)
                    .iter()
                    .map(|junction| self.bans_left_turn(*junction))
                    .collect();
                let constraints = constraints_of(&kinds, &bans);
                if constraints.is_constrained() {
                    report.constraints.single_frontage += constraints.single_frontage as usize;
                    report.constraints.local_only += constraints.local_only as usize;
                    report.constraints.turn_limited += constraints.turn_limited as usize;
                    report.constraints.constrained += 1;
                    if report.constrained_alerts.len() < ALERTS {
                        report.constrained_alerts.push(ConstrainedParcel {
                            id: id.clone(),
                            cell: parcel_cell(parcel, grid),
                            constraints,
                        });
                    }
                }
                continue;
            }
            if has_road {
                report.cut_off += 1;
            } else {
                report.without_road += 1;
            }
            if report.alerts.len() < ALERTS {
                report
                    .alerts
                    .push((id.clone(), parcel_cell(parcel, grid), has_road));
            }
        }
        report
    }
}

/// The cell in the middle of a parcel.
fn parcel_cell(parcel: &Parcel, grid: &prism_world::drainage::Grid) -> usize {
    let at = |meters: f64, cells: usize| {
        clamp((meters / CELL_METERS).floor(), 0.0, cells as f64 - 1.0) as usize
    };
    let WorldPoint { x, y } = parcel.centroid;
    at(y, grid.height) * grid.width + at(x, grid.width)
}

/// A left turn that private cars can be banned from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftTurn {
    /// The one that saves use.
    pub name: String,
    /// Its position in `Network::turns`.
    pub turn: usize,
    /// Where it comes from and leads to, in columns and rows from the junction.
    pub from: (i64, i64),
    pub to: (i64, i64),
    pub is_banned: bool,
}

impl City {
    /// Whether private cars are banned from any left turn at a junction.
    fn bans_left_turn(&self, junction: usize) -> bool {
        let network = &self.network;
        network.turns().iter().any(|turn| {
            turn.kind == TurnKind::Left
                && turn.closed_to_private_cars
                && network.carriageways()[turn.from].to == junction
        })
    }

    /// The left turns at a cell in the order of their names.
    pub fn left_turns(&self, cell: usize) -> Vec<LeftTurn> {
        self.turns_of_kind(cell, TurnKind::Left)
    }

    pub fn through_turns(&self, cell: usize) -> Vec<LeftTurn> {
        self.turns_of_kind(cell, TurnKind::Through)
    }

    fn turns_of_kind(&self, cell: usize, kind: TurnKind) -> Vec<LeftTurn> {
        let network = &self.network;
        let Some(junction) = network.junction_at(cell) else {
            return Vec::new();
        };
        let turns = network.turns().iter().enumerate();
        let here = turns.filter(|(_, turn)| {
            turn.kind == kind && network.carriageways()[turn.from].to == junction
        });
        let turns = here.map(|(at, turn)| {
            let (x, y) = network.heading(turn.from);
            LeftTurn {
                name: network.turn_name(turn),
                turn: at,
                from: (-x, -y),
                to: network.heading(turn.to),
                is_banned: turn.closed_to_private_cars,
            }
        });
        let mut turns: Vec<_> = turns.collect();
        turns.sort_by_cached_key(|turn| id_key(&turn.name));
        turns
    }

    /// Whether the power station at a cell keeps its spare power, and how many other groups
    /// of roads could get it.
    pub fn feeder(&self, cell: usize) -> Option<(bool, usize)> {
        let mut stations = self.utilities.list().iter();
        let is_it = |it: &&Utility| it.kind == UtilityKind::Power && it.cell == cell;
        let station = stations.find(is_it)?;
        let groups = self.road_groups.beside(cell).len();
        Some((station.is_isolated, groups.saturating_sub(1)))
    }

    /// Whether the physical first power feeder is isolated, and the number of actual frontages.
    pub fn primary_feeder(&self, cell: usize) -> Option<(bool, usize)> {
        let station = self
            .utilities
            .list()
            .iter()
            .find(|it| it.kind == UtilityKind::Power && it.cell == cell)?;
        Some((
            station.is_primary_isolated,
            self.road_groups.beside(cell).len(),
        ))
    }

    /// The same assessment as closure, including the capacity behind a refusal.
    pub fn landfill_replacement(&self, name: &str) -> Result<ReplacementCapacity, ClosingRefusal> {
        assess_landfill(name, &self.services, &self.field_services, self.streets())
            .map(|(_, replacement)| replacement)
    }

    /// Why a landfill cannot close.
    pub fn closing_refusal(&self, name: &str) -> Option<ClosingRefusal> {
        closable_landfill(name, &self.services, &self.field_services, self.streets()).err()
    }
}

/// What developers offered for a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Contest<'a> {
    /// Who has money in it, and for which building.
    pub stake: Option<(&'a str, &'static Definition)>,
    /// The best first.
    pub bids: Vec<&'a Bid>,
    pub award: Option<(&'a Award, &'a Decision)>,
}

impl City {
    /// The last auction of the place in a cell. `parcel` is one that the player looks at.
    pub fn contest_at(&self, cell: usize, parcel: Option<&str>) -> Option<Contest<'_>> {
        let standing = self.standing_at(cell);
        let is_lot =
            self.buildings.on_lots().contains_key(&cell) || self.plots.lot_at(cell).is_some();
        let lot = is_lot.then(|| lot_id(cell, self.world.terrain().grid.width));
        let parcels = standing.into_iter().flat_map(|it| &it.parcel_ids);
        let places = parcels.map(String::as_str).chain(parcel);
        let mut contests = places.chain(lot.as_deref()).map(|it| self.contest(it));
        let first = contests.next()?;
        let has_news =
            |it: &Contest| it.stake.is_some() || it.award.is_some() || !it.bids.is_empty();
        if has_news(&first) {
            return Some(first);
        }
        Some(contests.find(has_news).unwrap_or(first))
    }

    fn contest(&self, place: &str) -> Contest<'_> {
        let auction = &self.auction;
        let is_here = |bid: &&Bid| auction.opportunities[bid.opportunity].place == place;
        let mut awards = auction.awards.iter().zip(&auction.decisions);
        Contest {
            stake: self.developers.stake_in(place),
            bids: auction.bids.iter().filter(is_here).collect(),
            award: awards.find(|(award, _)| award.place == place),
        }
    }

    /// The building that a bid is for.
    pub fn bid_for(&self, bid: &Bid) -> &'static Definition {
        self.auction.opportunities[bid.opportunity]
            .project
            .definition
    }

    /// Crew count finance would assess for this bid's actual opportunity.
    pub fn bid_crew_demand(&self, bid: &Bid) -> Option<i64> {
        let project = &self.auction.opportunities.get(bid.opportunity)?.project;
        Some(crew_demand(project))
    }
}

/// A way by bicycle that keeps off arterials.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cycling {
    pub meters: f64,
    pub ticks: f64,
}

impl City {
    /// The road cell that a side of a parcel follows, if there still is a road. `None` if
    /// nothing is known about it.
    fn road_beside(&self, side: &str) -> Option<Option<usize>> {
        let grid = &self.world.terrain().grid;
        let road = self.parcels.get_edge(side)?.road_ref.as_deref()?;
        let (x, y) = parse_cell(road)?;
        let is_inside = x >= 0.0 && y >= 0.0 && x < grid.width as f64 && y < grid.height as f64;
        let cell = is_inside.then(|| y as usize * grid.width + x as usize);
        Some(cell.filter(|&cell| self.roads.cells()[cell].is_some()))
    }

    /// The junctions in front of a parcel in the order of the network.
    pub fn doorsteps(&self, parcel: &Parcel) -> Vec<usize> {
        let sides = parcel.frontage_edge_ids.iter();
        let roads = sides.filter_map(|side| self.road_beside(side)?);
        let doors = roads.filter_map(|road| self.network.junction_at(road));
        let mut doors: Vec<_> = doors.collect();
        doors.sort_unstable();
        doors.dedup();
        doors
    }

    /// Whether everyone can get to a stop from at least one road beside it.
    pub fn has_gentle_way(&self, stop: usize) -> bool {
        let terrain = self.world.terrain();
        let roads = self.network.junctions();
        let mut doors = self.streets().doors(stop).into_iter();
        doors.any(|door| is_gentle(terrain, stop, roads[door].cell))
    }

    /// The best journey between two stops that exist.
    pub fn journey_between_stops(
        &self,
        stops: [StopNumber; 2],
        avoids_slopes: bool,
    ) -> Option<Journey> {
        let map = TransitMap::of(
            &self.cores,
            &self.transit,
            &self.streets(),
            self.world.terrain(),
        );
        map.plan_between_stops(&self.transit, stops, avoids_slopes)
    }

    /// See `TransitMap::transfers_at`. The stop must exist.
    pub fn transfers_at(&self, stop: StopNumber) -> Vec<Transfer> {
        let map = TransitMap::of(
            &self.cores,
            &self.transit,
            &self.streets(),
            self.world.terrain(),
        );
        map.transfers_at(&self.transit, stop)
    }

    /// The best journey on foot and by transit from any of these junctions to any of those.
    pub fn journey_between(&self, starts: &[usize], ends: &[usize]) -> Option<Journey> {
        let streets = self.streets();
        let map = TransitMap::of(&self.cores, &self.transit, &streets, self.world.terrain());
        let map = map.with_strolls(&streets);
        map.search(&mut Board::default(), &self.transit, (starts, ends), false)
    }

    /// The quickest way by bicycle from any of these junctions to any of those.
    pub fn cycling_between(&self, starts: &[usize], ends: &[usize]) -> Option<Cycling> {
        let network = &self.network;
        let kind = |junction: usize| network.junctions()[junction].kind;
        let is_calm = |&junction: &usize| kind(junction) != RoadKind::Arterial;
        let effects = self.obstructions.effects(network, self.tick);
        let cost = |way: usize| {
            let (ends, effect) = (network.carriageways()[way], &effects[way]);
            let is_open = !effect.is_closed() && !effect.has_no_lanes;
            if !is_open || !is_calm(&ends.from) || !is_calm(&ends.to) {
                return f64::INFINITY;
            }
            let kph = if network.road_kind(way) == RoadKind::Collector {
                12.0
            } else {
                15.0
            };
            CYCLING_METERS * TICKS_PER_KPH_METER / kph + effect.delay
        };
        let mut best: Option<Route> = None;
        for &start in starts.iter().filter(|it| is_calm(it)) {
            for &end in ends.iter().filter(|it| is_calm(it)) {
                let route = network.cheapest_route_with_turns(start, end, BICYCLE, cost);
                let is_better = |it: &Route| best.as_ref().is_none_or(|best| it.cost < best.cost);
                if let Some(route) = route.filter(is_better) {
                    best = Some(route);
                }
            }
        }
        best.map(|route| Cycling {
            meters: route.carriageways.len() as f64 * CYCLING_METERS,
            ticks: route.cost,
        })
    }
}

/// Mutually reachable local residents and open job capacity, not actual
/// commuting trips. Four disjoint bands include all local assets exactly once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShedBand {
    pub residents: f64,
    pub job_capacity: f64,
}

/// One gateway's prospective road catchment, with no saved state.
#[derive(Clone, Debug, PartialEq)]
pub struct CommutingShed {
    pub gateway: usize,
    pub bands: [ShedBand; 4],
}

const SHED_MINUTES: [f64; 3] = [5.0, 15.0, 30.0];

impl City {
    /// Only actual gateway road cells, in a stable order.
    pub fn commuting_gateways(&self) -> Vec<usize> {
        let grid = self.world.terrain().grid;
        let mut gates: Vec<_> = self
            .economy
            .gateways()
            .map(|(place, _)| place.cell(grid.width))
            .filter(|&cell| self.network.junction_at(cell).is_some())
            .collect();
        gates.sort_unstable();
        gates.dedup();
        gates
    }

    /// Finite, mutually legal private-car travel to and from this gateway.
    /// Costs are a static snapshot of current carriageway costs and legal turns.
    pub fn commuting_shed(&self, gateway: usize) -> Option<CommutingShed> {
        if !self.commuting_gateways().contains(&gateway) {
            return None;
        }
        let gate = self.network.junction_at(gateway)?;
        let costs = self.car_costs();
        let thresholds = SHED_MINUTES.map(|minutes| minutes * crate::junctions::TICKS_PER_MINUTE);
        let outbound = self
            .network
            .gateway_reach(gate, &costs, thresholds[2], false);
        let inbound = self
            .network
            .gateway_reach(gate, &costs, thresholds[2], true);
        let streets = self.streets();
        let band = |cell| {
            let cost = streets
                .doors(cell)
                .into_iter()
                .map(|door| outbound[door].max(inbound[door]))
                .fold(f64::INFINITY, f64::min);
            thresholds
                .iter()
                .position(|&threshold| cost <= threshold)
                .unwrap_or(3)
        };
        let mut result = CommutingShed {
            gateway,
            bands: [ShedBand::default(); 4],
        };
        for (cell, count) in self.residents_by_cell() {
            result.bands[band(cell)].residents += count;
        }
        for firm in self.economy.firms().filter(|firm| firm.is_open()) {
            result.bands[band(firm.cell)].job_capacity += f64::from(firm.job_capacity);
        }
        Some(result)
    }
}

#[cfg(test)]
mod regional_shed_tests {
    use super::*;

    #[test]
    fn regional_shed_is_gateway_specific_and_read_only() {
        let city = City::starter().ok().expect("starter city");
        let width = city.world.terrain().grid.width;
        let gate = city
            .economy
            .gateways()
            .next()
            .expect("starter gateway")
            .0
            .cell(width);
        let before = serde_json::to_vec(&city.saved()).expect("valid save");
        let report = city.commuting_shed(gate).expect("live gateway");
        assert_eq!(report.gateway, gate);
        assert_eq!(
            report.bands.iter().map(|band| band.residents).sum::<f64>(),
            city.residents_by_cell()
                .iter()
                .map(|(_, count)| count)
                .sum::<f64>(),
        );
        assert_eq!(
            report
                .bands
                .iter()
                .map(|band| band.job_capacity)
                .sum::<f64>(),
            city.economy
                .firms()
                .filter(|firm| firm.is_open())
                .map(|firm| f64::from(firm.job_capacity))
                .sum::<f64>(),
        );
        assert!(city.commuting_shed(usize::MAX).is_none());
        assert_eq!(report, city.commuting_shed(gate).expect("repeat sample"));
        assert_eq!(
            before,
            serde_json::to_vec(&city.saved()).expect("same save")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ANA-05: capacity, turn and route constraints of a connected parcel.
    #[test]
    fn ana05_fragile_access_counts_capacity_turn_and_route_constraints() {
        // One local frontage road, and its only doorstep bans a left turn:
        // constrained on all three counts.
        let fragile = constraints_of(&[RoadKind::Local], &[true]);
        assert!(fragile.single_frontage);
        assert!(fragile.local_only);
        assert!(fragile.turn_limited);
        assert!(fragile.is_constrained());

        // Two frontage roads, one of them a collector, and a doorstep
        // without a ban: no constraint.
        let sound = constraints_of(&[RoadKind::Local, RoadKind::Collector], &[true, false]);
        assert!(!sound.single_frontage);
        assert!(!sound.local_only);
        assert!(!sound.turn_limited);
        assert!(!sound.is_constrained());

        // An arterial frontage is not local-only, however few roads there are.
        let arterial = constraints_of(&[RoadKind::Arterial], &[]);
        assert!(arterial.single_frontage);
        assert!(!arterial.local_only);
        // No doorstep junction is not evidence of a turn ban.
        assert!(!arterial.turn_limited);

        // Every doorstep bans a left turn, even with several frontages.
        let banned = constraints_of(
            &[RoadKind::Collector, RoadKind::Collector],
            &[true, true, true],
        );
        assert!(!banned.single_frontage);
        assert!(!banned.local_only);
        assert!(banned.turn_limited);
    }

    #[test]
    fn ana05_road_access_constraints_stay_within_connected_parcels() {
        let city = City::living().ok().unwrap();
        let access = city.road_access();
        let again = city.road_access();
        assert_eq!(access, again, "the report is deterministic");
        let constraints = access.constraints;
        assert!(constraints.single_frontage <= access.connected);
        assert!(constraints.local_only <= access.connected);
        assert!(constraints.turn_limited <= access.connected);
        assert!(constraints.constrained <= access.connected);
        assert!(access.constrained_alerts.len() <= ALERTS);
        assert!(access.constrained_alerts.len() <= constraints.constrained);
        for alert in &access.constrained_alerts {
            assert!(alert.constraints.is_constrained());
        }
    }
}
