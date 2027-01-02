//! The buildings of a city.
//!
//! The market puts buildings on lots. Each also stands on a parcel, with a footprint,
//! floors, wear and permits of its own.

use crate::Invalid;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::mem;
use std::sync::{Arc, OnceLock};

use prism_domain::buildings::{
    Building, BuildingStatus, Entitlement, Floor, Lifecycle, LotBuildingStatus, ProjectTerms,
    SavedBuildingIdentity, SavedLotBuilding,
};
use prism_domain::cadastre::geometry::{
    PolygonOperation, combine_polygons, polygon_area, polygon_intersection,
};
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::id_order::id_key;
use prism_domain::cadastre::types::{Parcel, WorldPoint};
use prism_domain::error::P2AError;
use prism_world::drainage::Grid;

use crate::building_types::Definition;
use crate::definitions::Definitions;
use crate::ecs::Column;
use crate::kernel::id::Building as BuildingKind;
use crate::kernel::{BuildingId, Store};
use crate::lots::{CELL_METERS, Plots, lot_id};
use crate::massing::{gross_area_by_use, legal_use_mix, shrink, split_by_use};
use crate::uses::ByUse;
use crate::zones::Zoning;
use crate::zoning_rules::{District, Envelope, Plan, provided_parking};

/// Buildings that share less are only neighbors, in square meters.
const OVERLAP_TOLERANCE_M2: f64 = 1e-6;
/// Footprints that differ by less are the same, in square meters.
const FOOTPRINT_TOLERANCE_M2: f64 = 0.01;

/// Its lot is `lot:x,y` and its own name `building:lot:x,y`.
#[derive(Clone, Debug, PartialEq)]
pub struct LotBuilding {
    pub definition: &'static Definition,
    pub status: LotBuildingStatus,
    pub construction_started_tick: u64,
    pub completion_tick: u64,
    pub commissioning_required: bool,
    pub terms: ProjectTerms,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buildings {
    /// By map cell.
    on_lots: Arc<BTreeMap<usize, LotBuilding>>,
    /// Only approved, uncollected assessment corrections, keyed by the same lot.
    /// Removed with the building so a replacement cannot inherit the decision.
    assessments: BTreeMap<usize, Assessment>,
    /// The one identity authority (KRN-05): slot -> map cell. A demolished
    /// building's ID is freed here and never resolves again; rebuilding on
    /// the same lot mints a new generation. The cell map below is an index.
    identity: Arc<Store<BuildingKind, usize>>,
    /// Index from map cell to identity, kept in step with `identity`.
    id_at_cell: Arc<BTreeMap<usize, BuildingId>>,
    /// In order of their identifiers.
    standing: Column<Building>,
    /// Which building each of `standing` is. `None` until a city that was opened has
    /// found out.
    standing_ids: Arc<Vec<Option<BuildingId>>>,
    /// Names of what stood before and is gone.
    gone: Vec<String>,
    /// Whether a building on a lot changed since `settle`.
    is_unsettled: bool,
    /// Where to find what stands. Made when somebody asks.
    positions: Positions,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Assessment {
    percent: u8,
    remaining: u8,
}

/// Which building stands where. This follows from the buildings, so two cities with the same
/// buildings are the same whether somebody asked or not.
#[derive(Clone, Debug, Default)]
struct Positions {
    /// By the cells of lots.
    of_cells: OnceLock<Arc<BTreeMap<usize, usize>>>,
    /// Those that could touch each cell.
    near_cells: OnceLock<Arc<HashMap<usize, Vec<usize>>>>,
    /// When the next building on a lot is finished, if none is removed before.
    next_opening: OnceLock<Option<u64>>,
}

impl PartialEq for Positions {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Buildings {
    pub fn load(
        on_lots: Vec<SavedLotBuilding>,
        mut standing: Vec<Building>,
        identity: Option<SavedBuildingIdentity>,
        definitions: &Definitions,
        grid: &Grid,
        parcels: &CadastralGraph,
    ) -> Result<Self, Invalid> {
        let ids: Option<Vec<_>> = on_lots.iter().map(|it| it.kernel_id).collect();
        let mut assessments = BTreeMap::new();
        for lot in &on_lots {
            let Some(percent) = lot.assessment_discount else {
                if lot.assessment_bills_remaining.is_some() {
                    return Err(Invalid("buildings"));
                }
                continue;
            };
            let cell = grid.cell_at(lot.x, lot.y).ok_or(Invalid("buildings"))?;
            let remaining = match lot.assessment_bills_remaining {
                None => 1,
                Some(remaining @ (2 | 3)) if percent >= 25 => remaining,
                Some(_) => return Err(Invalid("buildings")),
            };
            if !(10..=50).contains(&percent) || lot.status != LotBuildingStatus::Occupied {
                return Err(Invalid("buildings"));
            }
            if assessments
                .insert(cell, Assessment { percent, remaining })
                .is_some()
            {
                return Err(Invalid("buildings"));
            }
        }
        let on_lots = on_lots
            .into_iter()
            .map(|saved| load_lot_building(saved, definitions, grid))
            .collect::<Option<Vec<_>>>()
            .ok_or(Invalid("buildings"))?;
        let cells = || on_lots.iter().map(|&(cell, _)| cell);
        let identity = match (identity, ids) {
            (Some(saved), Some(ids)) => {
                let ids = ids.into_iter().map(BuildingId::from_packed);
                let ids = ids
                    .collect::<Option<Vec<_>>>()
                    .ok_or(Invalid("buildings"))?;
                let named = ids.into_iter().zip(cells());
                Store::restore(saved.generations, saved.free, named).ok_or(Invalid("buildings"))?
            }
            // From before buildings had identities.
            (None, ids) if ids.as_ref().is_none_or(Vec::is_empty) => {
                let mut identity = Store::default();
                for cell in cells() {
                    identity.insert(cell);
                }
                identity
            }
            _ => return Err(Invalid("buildings")),
        };
        let id_at_cell: BTreeMap<_, _> = identity.iter().map(|(id, &cell)| (cell, id)).collect();
        if id_at_cell.len() != on_lots.len() {
            return Err(Invalid("buildings"));
        }
        let on_lots = on_lots.into_iter().collect();
        let mut ids = HashSet::new();
        for building in &standing {
            let mut own_parcels = HashSet::new();
            let is_valid = ids.insert(building.id.as_str())
                && !building.parcel_ids.is_empty()
                && building
                    .parcel_ids
                    .iter()
                    .all(|id| own_parcels.insert(id) && parcels.get_parcel(id).is_some());
            if !is_valid {
                return Err(Invalid("buildings"));
            }
        }
        standing.sort_by_cached_key(|building| id_key(&building.id));
        Ok(Self {
            on_lots: Arc::new(on_lots),
            assessments,
            identity: identity.into(),
            id_at_cell: id_at_cell.into(),
            standing_ids: vec![None; standing.len()].into(),
            standing: standing.into_iter().collect(),
            gone: Vec::new(),
            is_unsettled: true,
            positions: Positions::default(),
        })
    }

    /// The buildings on lots, by map cell.
    pub fn on_lots(&self) -> &BTreeMap<usize, LotBuilding> {
        &self.on_lots
    }

    pub(crate) fn in_use(&self, cell: usize) -> bool {
        self.on_lots
            .get(&cell)
            .is_some_and(|it| it.status == LotBuildingStatus::Occupied)
    }

    /// The same buildings as they stand on parcels, in order of their identifiers.
    pub fn standing(&self) -> &Column<Building> {
        &self.standing
    }

    /// Its name, parcels, footprint and place in the order must not change, and no construction
    /// can begin.
    ///
    /// # Panics
    ///
    /// If there is no such building.
    pub fn edit(&mut self, position: usize) -> &mut Building {
        self.standing.edit(position)
    }

    /// The same for most of them.
    pub fn edit_all(&mut self) -> impl Iterator<Item = &mut Building> {
        self.standing.edit_all()
    }

    /// Positions in `standing` of the buildings that could touch each map cell, in order.
    pub fn near_cells(&self, map_width: usize) -> &HashMap<usize, Vec<usize>> {
        self.positions.near_cells.get_or_init(|| {
            let mut near: HashMap<_, Vec<_>> = HashMap::new();
            for (position, building) in self.standing.iter().enumerate() {
                for cell in cells_near(&building.footprint, map_width) {
                    near.entry(cell).or_default().push(position);
                }
            }
            Arc::new(near)
        })
    }

    /// The first building that stands in a cell.
    pub fn standing_at(&self, cell: usize, map_width: usize) -> Option<&Building> {
        self.standing.get(self.standing_index_at(cell, map_width)?)
    }

    /// The standing building under inspection and its unambiguous, live kernel identity.
    pub(crate) fn identified_at(
        &self,
        cell: usize,
        map_width: usize,
    ) -> Option<(&Building, BuildingId)> {
        let pos = self.standing_index_at(cell, map_width)?;
        let id = (*self.standing_ids.get(pos)?)?;
        self.cell_of(id)?;
        Some((&self.standing[pos], id))
    }

    fn standing_index_at(&self, cell: usize, map_width: usize) -> Option<usize> {
        let ground = ground(cell, map_width);
        let near = self.near_cells(map_width).get(&cell)?;
        let mut near = near.iter().copied();
        near.find(|&at| is_on(&self.standing[at].footprint, &ground))
    }

    /// Positions in `standing` of the buildings on lots, by map cell.
    pub fn by_cell(&self) -> &BTreeMap<usize, usize> {
        self.positions.of_cells.get_or_init(|| {
            let ids = self.standing_ids.iter().enumerate();
            let cells = ids.filter_map(|(position, &id)| Some((self.cell_of(id?)?, position)));
            Arc::new(cells.collect())
        })
    }

    /// Whether buildings are found where a new search finds them.
    pub(crate) fn are_found(&self, map_width: usize) -> bool {
        let new = Self {
            positions: Positions::default(),
            ..self.clone()
        };
        self.by_cell() == new.by_cell() && self.near_cells(map_width) == new.near_cells(map_width)
    }

    /// Finds out which building on a lot each standing one is, after a city was opened.
    pub(crate) fn identify(
        &mut self,
        parcels: &CadastralGraph,
        plots: &Plots,
        map_width: usize,
    ) -> Result<(), P2AError> {
        let mut settled = self.clone();
        settled.settle(parcels, plots, map_width)?;
        let named = settled.standing.iter();
        let named = named.map(|it| (it.id.as_str(), it.year_built));
        let ids: HashMap<_, _> = named.zip(settled.standing_ids.iter().copied()).collect();
        let standing = self.standing.iter();
        self.standing_ids = standing
            .map(|it| {
                let id = ids.get(&(it.id.as_str(), it.year_built));
                id.copied().flatten()
            })
            .collect::<Vec<_>>()
            .into();
        self.positions = Positions::default();
        Ok(())
    }

    /// The names of buildings that are gone since the last time. A new building can have
    /// the same name.
    pub(crate) fn take_gone(&mut self) -> Vec<String> {
        mem::take(&mut self.gone)
    }

    pub fn saved_on_lots(&self, map_width: usize) -> Vec<SavedLotBuilding> {
        self.on_lots
            .iter()
            .map(|(&cell, building)| {
                let lot_id = lot_id(cell, map_width);
                SavedLotBuilding {
                    id: format!("building:{lot_id}"),
                    kernel_id: self.id_at_cell.get(&cell).map(|id| id.packed()),
                    assessment_discount: self.assessment_discount(cell),
                    assessment_bills_remaining: self.assessment_bills(cell).filter(|&it| it > 1),
                    lot_id,
                    x: (cell % map_width) as f64,
                    y: (cell / map_width) as f64,
                    zone: building.definition.zone.into(),
                    definition_id: building.definition.id.into(),
                    status: building.status,
                    construction_started_tick: building.construction_started_tick,
                    completion_tick: building.completion_tick,
                    commissioning_required: building.commissioning_required,
                    terms: building.terms.clone(),
                }
            })
            .collect()
    }

    pub(crate) fn assessment_discount(&self, cell: usize) -> Option<u8> {
        self.assessments.get(&cell).map(|it| it.percent)
    }

    pub(crate) fn assessment_bills(&self, cell: usize) -> Option<u8> {
        self.assessments.get(&cell).map(|it| it.remaining)
    }

    pub(crate) fn assessments(&self) -> impl Iterator<Item = usize> + '_ {
        self.assessments.keys().copied()
    }

    pub(crate) fn grant_assessment(&mut self, cell: usize, percent: u8, remaining: u8) {
        self.assessments
            .insert(cell, Assessment { percent, remaining });
    }

    /// The actual monthly property tax collection consumed exactly one bill.
    pub(crate) fn close_assessments(&mut self) {
        self.assessments.retain(|_, terms| {
            terms.remaining = terms.remaining.saturating_sub(1);
            terms.remaining != 0
        });
    }

    /// Match the surveyed structure to its actual identity, not an overlapping footprint.
    pub(crate) fn surveyed(&self, cell: usize) -> Option<&Building> {
        self.standing.get(*self.by_cell().get(&cell)?)
    }

    /// Removes the building on a lot. It still stands until `settle`.
    pub fn remove(&mut self, cell: usize) -> Option<LotBuilding> {
        self.assessments.remove(&cell);
        self.is_unsettled = true;
        // What stands stays where it is until `settle`.
        self.positions.of_cells = OnceLock::new();
        if let Some(id) = Arc::make_mut(&mut self.id_at_cell).remove(&cell) {
            Arc::make_mut(&mut self.identity).remove(id);
        }
        Arc::make_mut(&mut self.on_lots).remove(&cell)
    }

    /// The kernel identity of the building on a lot, if any.
    pub fn id_at(&self, cell: usize) -> Option<BuildingId> {
        self.id_at_cell.get(&cell).copied()
    }

    /// Resolves an identity to its map cell. A demolished building's ID
    /// resolves to `None`, never to whatever was rebuilt on its lot.
    pub fn cell_of(&self, id: BuildingId) -> Option<usize> {
        self.identity.get(id).copied()
    }

    /// The building an identity names, if it still stands.
    pub fn by_id(&self, id: BuildingId) -> Option<&LotBuilding> {
        self.on_lots.get(&self.cell_of(id)?)
    }

    /// Which identities were given out. `None` if none ever was.
    pub fn saved_identity(&self) -> Option<SavedBuildingIdentity> {
        let (generations, free) = self.identity.identity_state();
        (!generations.is_empty()).then(|| SavedBuildingIdentity {
            generations: generations.to_vec(),
            free: free.to_vec(),
        })
    }

    /// Puts a building on a lot, and returns what was there. What stands changes with
    /// `settle`.
    pub fn put(&mut self, cell: usize, building: LotBuilding) -> Option<LotBuilding> {
        self.assessments.remove(&cell);
        self.is_unsettled = true;
        self.positions.of_cells = OnceLock::new();
        self.positions.next_opening = OnceLock::new();
        // Replacing a building demolishes the old identity first, so the
        // new building can never inherit a stale reference.
        let (ids, identity) = (&mut self.id_at_cell, &mut self.identity);
        let (ids, identity) = (Arc::make_mut(ids), Arc::make_mut(identity));
        if let Some(old) = ids.remove(&cell) {
            identity.remove(old);
        }
        ids.insert(cell, identity.insert(cell));
        Arc::make_mut(&mut self.on_lots).insert(cell, building)
    }

    /// Changes a commissioning hold on the exact construction site. An inspection
    /// cannot clear a site before its original physical completion date.
    pub fn set_commissioning_required(
        &mut self,
        cell: usize,
        expected: BuildingId,
        tick: u64,
        required: bool,
    ) -> Result<(), &'static str> {
        if self.id_at(cell) != Some(expected) {
            return Err("The selected construction site has changed.");
        }
        let Some(building) = self.on_lots.get(&cell) else {
            return Err("The selected construction site has changed.");
        };
        if building.status != LotBuildingStatus::Construction {
            return Err("This building is no longer under construction.");
        }
        if building.commissioning_required == required {
            return Err("That commissioning setting is already in force.");
        }
        if !required && tick < building.completion_tick {
            return Err("Clearance is only available when physical construction is due.");
        }
        if let Some(building) = Arc::make_mut(&mut self.on_lots).get_mut(&cell) {
            building.commissioning_required = required;
        }
        self.positions.next_opening = OnceLock::new();
        Ok(())
    }

    /// Opens buildings that are finished and do not require commissioning clearance.
    pub fn open(&mut self, tick: u64) {
        let next = *self.positions.next_opening.get_or_init(|| {
            let sites = self.on_lots.values();
            let sites = sites.filter(|it| {
                it.status == LotBuildingStatus::Construction && !it.commissioning_required
            });
            sites.map(|it| it.completion_tick).min()
        });
        if next.is_none_or(|next| tick < next) {
            return;
        }
        self.positions.next_opening = OnceLock::new();
        let is_built = |it: &LotBuilding| {
            it.status == LotBuildingStatus::Construction
                && !it.commissioning_required
                && tick >= it.completion_tick
        };
        if !self.on_lots.values().any(is_built) {
            return;
        }
        self.is_unsettled = true;
        let on_lots = Arc::make_mut(&mut self.on_lots).values_mut();
        for building in on_lots.filter(|it| is_built(it)) {
            building.status = LotBuildingStatus::Occupied;
        }
    }

    /// Whether `settle` has something to do while the parcels stay the same.
    pub fn is_unsettled(&self) -> bool {
        self.is_unsettled
    }

    /// Makes what stands on parcels match the buildings on lots. Buildings that
    /// were there keep what they are.
    pub(crate) fn settle(
        &mut self,
        parcels: &CadastralGraph,
        plots: &Plots,
        map_width: usize,
    ) -> Result<(), P2AError> {
        // The first lot of each parcel has the building that carries the parcel's name.
        // Without lots, the first building does.
        let mut main_lots: HashMap<usize, MainLot> = HashMap::new();

        let mut on_lots: Vec<_> = self
            .on_lots
            .iter()
            .map(|(&cell, building)| (cell, lot_id(cell, map_width), building))
            .collect();
        on_lots.sort_by_cached_key(|(_, lot_id, _)| id_key(lot_id));
        // Another building that took the place of one never gets what belonged to that.
        let known = |id: &Option<BuildingId>| id.filter(|&id| self.cell_of(id).is_some());
        let mut before: Vec<_> = self.standing.iter().map(Some).collect();
        let mut by_id = HashMap::new();
        let mut names = HashSet::new();
        // Those of a city that was just opened.
        let mut unknown = HashMap::new();
        for (position, (building, id)) in self.standing.iter().zip(&*self.standing_ids).enumerate()
        {
            if let Some(id) = known(id) {
                by_id.insert(id, position);
                names.insert(building.id.as_str());
            } else if id.is_none() {
                unknown.insert(building.id.as_str(), position);
            }
        }

        let mut standing = Vec::with_capacity(on_lots.len());
        for (cell, lot_id, building) in on_lots {
            let Some(&position) = plots.at(cell).first() else {
                continue;
            };
            let parcel = &parcels.list_parcels()[position];
            let Some(zoning) = Zoning::of_parcels(&parcel.zoning_district_id) else {
                continue;
            };
            let main = main_lots.entry(position).or_insert_with(|| {
                let first = plots.lots_of(position).first();
                first.map_or(MainLot::Free, |lot| MainLot::At(lot.cell))
            });
            let is_main = *main == MainLot::Free || *main == MainLot::At(cell);
            if is_main {
                *main = MainLot::Taken;
            }
            let identity = self.id_at_cell[&cell];
            let mut known = by_id.get(&identity).copied();
            let mut name = format!("building:{}", parcel.id);
            if !is_main || (known.is_none() && names.contains(name.as_str())) {
                name = format!("{name}:legacy:{lot_id}");
            }
            if known.is_none() && !unknown.is_empty() {
                // In older versions, a building could keep the floors and the age of the one
                // that it replaced. It began later than that.
                let started = building.construction_started_tick;
                let same = |it: &&Building| it.year_built == started;
                let named = unknown.get(name.as_str()).copied();
                known = match named.filter(|&at| before[at].is_some_and(|it| same(&it))) {
                    Some(position) => Some(position),
                    None => {
                        let free = before.iter().zip(&*self.standing_ids);
                        let free = free.map(|(it, id)| it.filter(|it| id.is_none() && same(it)));
                        let free: Vec<_> = free.collect();
                        find_alike(&free, parcel, building.definition, cell, map_width)?
                    }
                };
            }
            let building = match known.and_then(|position| before[position].take()) {
                Some(known) => still_standing(known, building.status),
                None => {
                    let district = District::of(zoning);
                    let envelope = Envelope::of(parcel, parcels, district)?;
                    newly_standing(name, building, (cell, map_width), parcel, &envelope)?
                }
            };
            standing.push((building, Some(identity)));
        }

        standing.sort_by_cached_key(|(building, _): &(Building, _)| id_key(&building.id));
        let (standing, ids): (Vec<_>, Vec<_>) = standing.into_iter().unzip();
        if let Some(pair) = standing.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(P2AError::CadastreValidation {
                code: "duplicate-building",
                entity_id: Some(pair[0].id.clone()),
            });
        }
        let gone = before.into_iter().flatten().map(|it| it.id.clone());
        let gone: Vec<_> = gone.collect();
        self.gone.extend(gone);
        self.standing = standing.into_iter().collect();
        self.standing_ids = ids.into();
        self.positions = Positions::default();
        self.is_unsettled = false;
        Ok(())
    }
}

fn load_lot_building(
    saved: SavedLotBuilding,
    definitions: &Definitions,
    grid: &Grid,
) -> Option<(usize, LotBuilding)> {
    let cell = grid.cell_at(saved.x, saved.y)?;
    let definition = definitions.building(&saved.definition_id)?;
    let lot_id = lot_id(cell, grid.width);
    let is_valid = definition.zone == saved.zone.into()
        && saved.id.strip_prefix("building:") == Some(&lot_id)
        && saved.lot_id == lot_id
        && (!saved.commissioning_required || saved.status == LotBuildingStatus::Construction);
    is_valid.then_some((
        cell,
        LotBuilding {
            definition,
            status: saved.status,
            construction_started_tick: saved.construction_started_tick,
            completion_tick: saved.completion_tick,
            commissioning_required: saved.commissioning_required,
            terms: saved.terms,
        },
    ))
}

/// The lot whose building carries a parcel's name.
#[derive(Clone, Copy, PartialEq)]
enum MainLot {
    At(usize),
    /// Whichever building comes first.
    Free,
    Taken,
}

/// A building of this kind and shape on the parcel, under another name.
fn find_alike(
    before: &[Option<&Building>],
    parcel: &Parcel,
    definition: &'static Definition,
    cell: usize,
    map_width: usize,
) -> Result<Option<usize>, P2AError> {
    let typology = definition.typology;
    let mut footprint = None;
    for (position, building) in before.iter().enumerate() {
        let Some(building) = building else { continue };
        if building.typology_id != typology.id || !building.parcel_ids.contains(&parcel.id) {
            continue;
        }
        let footprint = match &mut footprint {
            Some(footprint) => footprint,
            empty => empty.insert(Shape::of(definition, cell, map_width)?.footprint),
        };
        if same_footprint(&building.footprint, footprint)? {
            return Ok(Some(position));
        }
    }
    Ok(None)
}

fn same_footprint(left: &[WorldPoint], right: &[WorldPoint]) -> Result<bool, P2AError> {
    let mut shared = 0.0;
    for ring in combine_polygons(PolygonOperation::Intersection, &[left], &[right])? {
        shared += polygon_area(&ring)?;
    }
    let apart = polygon_area(left)? + polygon_area(right)? - 2.0 * shared;
    Ok(apart.abs() <= FOOTPRINT_TOLERANCE_M2)
}

fn still_standing(known: &Building, status: LotBuildingStatus) -> Building {
    let mut building = known.clone();
    if building.status == BuildingStatus::Construction && status == LotBuildingStatus::Occupied {
        building.status = BuildingStatus::Occupied;
    }
    building
}

/// The corners of a map cell.
pub(crate) fn ground(cell: usize, map_width: usize) -> [WorldPoint; 4] {
    let west = (cell % map_width) as f64 * CELL_METERS;
    let north = (cell / map_width) as f64 * CELL_METERS;
    let (east, south) = (west + CELL_METERS, north + CELL_METERS);
    let corners = [(west, north), (east, north), (east, south), (west, south)];
    corners.map(|(x, y)| WorldPoint { x, y })
}

/// The map cells that a footprint could touch.
fn cells_near(footprint: &[WorldPoint], map_width: usize) -> impl Iterator<Item = usize> {
    let range = |side: fn(&WorldPoint) -> f64| {
        let sides = footprint.iter().map(|point| side(point) / CELL_METERS);
        let (low, high) = sides.fold((f64::INFINITY, 0.0_f64), |(low, high), at| {
            (low.min(at), high.max(at))
        });
        low as usize..=high as usize
    };
    let columns = range(|point| point.x);
    let rows = range(|point| point.y);
    rows.flat_map(move |y| {
        let columns = columns.clone().take_while(move |&x| x < map_width);
        columns.map(move |x| x + y * map_width)
    })
}

pub(crate) fn is_on(footprint: &[WorldPoint], ground: &[WorldPoint; 4]) -> bool {
    let [low, _, high, _] = ground;
    let extent = |side: fn(&WorldPoint) -> f64| {
        let sides = footprint.iter().map(side);
        sides.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
            (low.min(at), high.max(at))
        })
    };
    let (west, east) = extent(|point| point.x);
    let (north, south) = extent(|point| point.y);
    // Nearly all buildings stand in one cell, and that is quick to see.
    if east <= low.x || west >= high.x || south <= low.y || north >= high.y {
        return false;
    }
    if west >= low.x && east <= high.x && north >= low.y && south <= high.y {
        return polygon_area(footprint).is_ok_and(|area| area > OVERLAP_TOLERANCE_M2);
    }
    let shared = polygon_intersection(footprint, ground).expect("footprints were measured before");
    let mut areas = shared.iter().map(|ring| polygon_area(ring));
    areas.any(|area| area.is_ok_and(|area| area > OVERLAP_TOLERANCE_M2))
}

/// How a building of the market stands in its cell.
struct Shape {
    footprint: Vec<WorldPoint>,
    stories: u32,
    gross_area: f64,
}

impl Shape {
    fn of(definition: &Definition, cell: usize, map_width: usize) -> Result<Self, P2AError> {
        let ground = ground(cell, map_width);
        let ground_area = CELL_METERS * CELL_METERS;

        let gross_area = definition.reference_area();
        let needed = (gross_area / ground_area).ceil() as u32;
        let stories = definition.typology.preferred_stories.max(needed);
        let footprint_area = ground_area.min(gross_area / f64::from(stories));
        Ok(Self {
            footprint: shrink(&ground, footprint_area)?,
            stories,
            gross_area,
        })
    }
}

fn newly_standing(
    id: String,
    building: &LotBuilding,
    (cell, map_width): (usize, usize),
    parcel: &Parcel,
    envelope: &Envelope,
) -> Result<Building, P2AError> {
    let typology = building.definition.typology;
    let Shape {
        footprint,
        stories,
        gross_area,
    } = Shape::of(building.definition, cell, map_width)?;
    let footprint_area = polygon_area(&footprint)?;
    let usable_area = gross_area * typology.efficiency_ratio;
    let floor_height = typology.floor_height_meters;
    let use_mix = legal_use_mix(typology, typology.allowed_uses).unwrap_or_default();
    let floors = floors(stories, gross_area, usable_area, floor_height, &use_mix);
    let plan = Plan {
        footprint: &footprint,
        far: gross_area / parcel.area_m2,
        coverage_ratio: footprint_area / parcel.area_m2,
        height_meters: f64::from(stories) * floor_height,
        stories,
        area_by_use: gross_area_by_use(&floors, gross_area, usable_area),
        parking_spaces: provided_parking(parcel.area_m2, footprint_area, envelope.frontage_meters),
    };
    let is_legal = envelope.allows(&plan)?;
    let started = building.construction_started_tick;
    let entitlement = Entitlement {
        approval_tick: started,
        zoning_district_id: envelope.district_id.into(),
        approved_far: if is_legal {
            envelope.effective_far
        } else {
            plan.far
        },
        approved_height_meters: if is_legal {
            envelope.max_height_meters
        } else {
            plan.height_meters
        },
        approved_uses: if is_legal {
            envelope.permitted_uses.to_vec()
        } else {
            use_mix.positive().map(|(each, _)| each).collect()
        },
        legal_nonconforming: (!is_legal).then_some(true),
    };
    Ok(Building {
        id,
        parcel_ids: vec![parcel.id.clone()],
        typology_id: typology.id.into(),
        gross_floor_area_m2: gross_area,
        usable_floor_area_m2: usable_area,
        height_meters: plan.height_meters,
        stories,
        far: plan.far,
        coverage_ratio: plan.coverage_ratio,
        floors,
        status: match building.status {
            LotBuildingStatus::Occupied => BuildingStatus::Occupied,
            LotBuildingStatus::Construction => BuildingStatus::Construction,
        },
        year_built: started,
        // The game treats an empty name as none.
        developer_id: building
            .terms
            .developer_id
            .clone()
            .filter(|id| !id.is_empty()),
        owner_id: None,
        project_cost: building.terms.project_cost.unwrap_or(0.0),
        entitlement,
        lifecycle: Lifecycle::NEW,
        project: None,
        footprint,
    })
}

/// Floors that each take an equal part of what is left. New development divides
/// the whole instead, which rounds differently.
fn floors(
    stories: u32,
    gross_area: f64,
    usable_area: f64,
    floor_height: f64,
    use_mix: &ByUse,
) -> Vec<Floor> {
    let (mut gross_left, mut usable_left) = (gross_area, usable_area);
    (1..=stories)
        .map(|level| {
            let floors_left = f64::from(stories - level + 1);
            let (gross, usable) = (gross_left / floors_left, usable_left / floors_left);
            gross_left -= gross;
            usable_left -= usable;
            Floor {
                level,
                elevation_meters: f64::from(level - 1) * floor_height,
                gross_area_m2: gross,
                usable_area_m2: Some(usable),
                uses: split_by_use(usable, use_mix),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use prism_domain::cadastre::types::CadastralSnapshot;

    use super::*;

    fn home() -> LotBuilding {
        LotBuilding {
            definition: crate::definitions::Definitions::stock()
                .building("residential_cottage")
                .unwrap(),
            status: LotBuildingStatus::Occupied,
            construction_started_tick: 0,
            completion_tick: 0,
            commissioning_required: false,
            terms: ProjectTerms::default(),
        }
    }

    #[test]
    fn demolished_and_rebuilt_building_gets_a_new_identity() {
        let mut buildings = Buildings::default();
        buildings.put(7, home());
        let first = buildings.id_at(7).unwrap();
        buildings.remove(7);
        assert_eq!(buildings.by_id(first), None);
        buildings.put(7, home());
        let second = buildings.id_at(7).unwrap();
        assert_ne!(first, second);
        assert_eq!(
            buildings.by_id(first),
            None,
            "stale reference must not bind"
        );
        assert!(buildings.by_id(second).is_some());
    }

    #[test]
    fn commissioning_hold_blocks_only_the_exact_site_until_due_clearance() {
        let site = |completion_tick| LotBuilding {
            status: LotBuildingStatus::Construction,
            completion_tick,
            ..home()
        };
        let mut buildings = Buildings::default();
        buildings.put(1, site(5));
        buildings.put(2, site(6));
        let held = buildings.id_at(1).unwrap();
        buildings
            .set_commissioning_required(1, held, 0, true)
            .unwrap();
        assert!(
            buildings
                .set_commissioning_required(1, held, 4, false)
                .is_err()
        );
        buildings.open(5);
        assert!(!buildings.in_use(1));
        buildings.open(6);
        assert!(!buildings.in_use(1));
        assert!(buildings.in_use(2));
        buildings
            .set_commissioning_required(1, held, 6, false)
            .unwrap();
        buildings.open(6);
        assert!(buildings.in_use(1));
        buildings.remove(1);
        buildings.put(1, site(12));
        assert!(
            buildings
                .set_commissioning_required(1, held, 7, true)
                .is_err()
        );
        buildings.open(12);
        assert!(buildings.in_use(1));
    }

    #[test]
    fn each_building_opens_when_it_is_finished() {
        let site = |completion_tick| LotBuilding {
            status: LotBuildingStatus::Construction,
            completion_tick,
            ..home()
        };
        let mut buildings = Buildings::default();
        buildings.put(1, site(5));
        buildings.put(2, site(9));
        let mut opened = Vec::new();
        for tick in 0..20 {
            match tick {
                // The next one to open goes away, and two others begin.
                7 => drop(buildings.remove(2)),
                8 => drop(buildings.put(3, site(12))),
                10 => drop(buildings.put(4, site(11))),
                _ => {}
            }
            let in_use = |it: &Buildings| (1..5).filter(|&cell| it.in_use(cell)).count();
            let before = in_use(&buildings);
            buildings.open(tick);
            if in_use(&buildings) > before {
                opened.push(tick);
            }
        }
        assert_eq!(opened, [5, 11, 12]);
    }

    #[test]
    fn commissioning_round_trip_and_corrupt_occupied_hold() {
        let mut buildings = Buildings::default();
        buildings.put(
            1,
            LotBuilding {
                status: LotBuildingStatus::Construction,
                completion_tick: 5,
                ..home()
            },
        );
        let id = buildings.id_at(1).unwrap();
        buildings
            .set_commissioning_required(1, id, 0, true)
            .unwrap();
        let saved = buildings.saved_on_lots(20);
        let mut loaded = open(saved.clone(), buildings.saved_identity()).unwrap();
        loaded.open(10);
        assert!(!loaded.in_use(1));
        assert_eq!(loaded.saved_on_lots(20), saved);
        loaded.set_commissioning_required(1, id, 10, false).unwrap();
        loaded.open(10);
        assert!(loaded.in_use(1));
        assert!(!loaded.saved_on_lots(20)[0].commissioning_required);
        let mut invalid = saved;
        invalid[0].status = LotBuildingStatus::Occupied;
        assert!(open(invalid, buildings.saved_identity()).is_err());
    }

    fn open(
        lots: Vec<SavedLotBuilding>,
        identity: Option<SavedBuildingIdentity>,
    ) -> Result<Buildings, Invalid> {
        let grid = Grid {
            width: 20,
            height: 20,
        };
        let parcels = CadastralGraph::try_from_snapshot(CadastralSnapshot {
            nodes: Vec::new(),
            edges: Vec::new(),
            blocks: Vec::new(),
            parcels: Vec::new(),
            easements: Vec::new(),
            lineage: Vec::new(),
        })
        .unwrap();
        Buildings::load(
            lots,
            Vec::new(),
            identity,
            Definitions::stock(),
            &grid,
            &parcels,
        )
    }

    /// Homes on the lots 9 and 11, after one on lot 7 was demolished and its slot was
    /// given to the one on lot 9, and one on lot 12 was demolished.
    fn used() -> (Buildings, BuildingId) {
        let mut buildings = Buildings::default();
        buildings.put(7, home());
        let demolished = buildings.id_at(7).unwrap();
        buildings.remove(7);
        for cell in [9, 11, 12] {
            buildings.put(cell, home());
        }
        buildings.remove(12);
        (buildings, demolished)
    }

    #[test]
    fn save_round_trip_preserves_ids_and_generations() {
        let (buildings, demolished) = used();
        let mut opened = open(buildings.saved_on_lots(20), buildings.saved_identity()).unwrap();
        for cell in [9, 11] {
            assert_eq!(opened.id_at(cell), buildings.id_at(cell));
        }
        assert_eq!(opened.by_id(demolished), None, "it stays demolished");
        assert_eq!(opened.saved_identity(), buildings.saved_identity());
        assert_eq!(opened.saved_on_lots(20), buildings.saved_on_lots(20));

        // What is built next gets the same identity as if the city was never opened again.
        let mut went_on = buildings;
        for cell in [7, 13] {
            went_on.put(cell, home());
            opened.put(cell, home());
            assert_eq!(opened.id_at(cell), went_on.id_at(cell));
        }
        assert_eq!(opened.by_id(demolished), None);
    }

    #[test]
    fn a_save_without_identities_gets_them_in_its_order() {
        let (buildings, _) = used();
        let mut lots = buildings.saved_on_lots(20);
        for lot in &mut lots {
            lot.kernel_id = None;
        }
        let opened = open(lots, None).unwrap();
        let slots = [9, 11].map(|cell| opened.id_at(cell).unwrap().index());
        assert_eq!(slots, [0, 1]);
    }

    #[test]
    fn identities_that_contradict_each_other_are_refused() {
        type Damage = fn(&mut Vec<SavedLotBuilding>, &mut Option<SavedBuildingIdentity>);
        let damages: [(&str, Damage); 9] = [
            (
                "an identity of a slot that was never given out",
                |lots, _| {
                    lots[0].kernel_id = Some(1 << 32 | 1_000);
                },
            ),
            ("a building without an identity", |lots, _| {
                lots[0].kernel_id = None;
            }),
            ("an identity of a demolished building", |lots, _| {
                lots[0].kernel_id = lots[0].kernel_id.map(|id| id - (1 << 32));
            }),
            ("two buildings with one identity", |lots, _| {
                lots[0].kernel_id = lots[1].kernel_id;
            }),
            ("identities, but not which were given out", |_, identity| {
                *identity = None;
            }),
            ("a slot that is free and in use", |_, identity| {
                identity.as_mut().unwrap().free.push(0);
            }),
            ("a slot that is neither", |_, identity| {
                identity.as_mut().unwrap().free.clear();
            }),
            ("a slot that is free twice", |_, identity| {
                let free = &mut identity.as_mut().unwrap().free;
                free.push(free[0]);
            }),
            ("a free slot that does not exist", |_, identity| {
                identity.as_mut().unwrap().free.push(1_000);
            }),
        ];
        let accepted: Vec<_> = damages
            .into_iter()
            .filter(|(_, damage)| {
                let (buildings, _) = used();
                let mut lots = buildings.saved_on_lots(20);
                let mut identity = buildings.saved_identity();
                damage(&mut lots, &mut identity);
                open(lots, identity).is_ok()
            })
            .map(|(name, _)| name)
            .collect();
        assert_eq!(accepted, [""; 0]);
    }
}
