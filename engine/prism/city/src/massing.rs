//! The buildings that would fit on a parcel.

use std::collections::{HashMap, HashSet};

use prism_domain::buildings::{Floor, FloorUse, Use};
use prism_domain::cadastre::geometry::{normalize_point, polygon_area, polygon_centroid};
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::id_order::id_key;
use prism_domain::cadastre::types::{Parcel, PolygonRing, WorldPoint};
use prism_domain::error::P2AError;
use prism_domain::js_math::round;
use serde::Serialize;

use crate::building_types::Typology;
use crate::uses::ByUse;
use crate::zones::ZoneKind;
use crate::zoning_rules::{District, Envelope, Plan, provided_parking};

const EPSILON: f64 = 1e-9;
/// Shares of the allowed floor area to try.
const UTILIZATION: [f64; 4] = [0.55, 0.75, 0.9, 1.0];

/// A building that would keep to the zoning rules.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub parcel_ids: Vec<String>,
    pub typology_id: &'static str,
    pub target_utilization: f64,
    pub footprint: PolygonRing,
    pub gross_floor_area_m2: f64,
    pub usable_floor_area_m2: f64,
    pub height_meters: f64,
    pub stories: u32,
    #[serde(rename = "realizedFAR")]
    pub far: f64,
    pub coverage_ratio: f64,
    pub floors: Vec<Floor>,
    pub uses: Vec<Use>,
    #[serde(rename = "grossFloorAreaByUseM2")]
    pub gross_area_by_use: ByUse,
    pub required_parking_spaces: f64,
    pub parking_spaces: f64,
}

/// The buildings that would fit on the parcels that were asked about. They only change with
/// the land and the kinds that are allowed, and take long to find.
#[derive(Clone, Debug, Default)]
pub(crate) struct Drafts(HashMap<usize, Draft>);

#[derive(Clone, Debug)]
struct Draft {
    typologies: Vec<&'static str>,
    candidates: Vec<Candidate>,
}

impl Drafts {
    /// See `candidates`. `position` is that of the parcel in the list.
    pub fn of(
        &mut self,
        position: usize,
        parcels: &CadastralGraph,
        zone: ZoneKind,
        typologies: &[&'static Typology],
    ) -> Result<&[Candidate], P2AError> {
        let ids = || typologies.iter().map(|typology| typology.id);
        let known = self.0.get(&position);
        if !known.is_some_and(|it| it.typologies.iter().copied().eq(ids())) {
            let parcel = &parcels.list_parcels()[position];
            let envelope = Envelope::of(parcel, parcels, District::of(zone))?;
            let draft = Draft {
                typologies: ids().collect(),
                candidates: candidates(parcel, &envelope, typologies)?,
            };
            self.0.insert(position, draft);
        }
        Ok(&self.0[&position].candidates)
    }
}

/// Up to four sizes of each kind of building, smallest first. Kinds are in
/// order of their identifiers.
pub fn candidates(
    parcel: &Parcel,
    envelope: &Envelope,
    typologies: &[&'static Typology],
) -> Result<Vec<Candidate>, P2AError> {
    let mut candidates = Vec::new();
    if envelope.max_gross_floor_area_m2 <= 0.0
        || envelope.max_footprint_area_m2 <= 0.0
        || envelope.buildable_footprint.len() < 3
    {
        return Ok(candidates);
    }
    let mut typologies = typologies.to_vec();
    typologies.sort_by_cached_key(|typology| id_key(typology.id));
    for typology in typologies {
        let Some(use_mix) = legal_use_mix(typology, envelope.permitted_uses) else {
            continue;
        };
        let by_height = (envelope.max_height_meters / typology.floor_height_meters).floor() as u32;
        let max_stories = envelope
            .max_stories
            .min(typology.max_stories)
            .min(by_height);
        if max_stories < typology.min_stories {
            continue;
        }
        let mut seen = HashSet::new();
        for utilization in UTILIZATION {
            let Some(candidate) = candidate(
                parcel,
                envelope,
                typology,
                &use_mix,
                max_stories,
                utilization,
            )?
            else {
                continue;
            };
            if seen.insert(size_key(&candidate)?) {
                candidates.push(candidate);
            }
        }
    }
    Ok(candidates)
}

fn candidate(
    parcel: &Parcel,
    envelope: &Envelope,
    typology: &'static Typology,
    use_mix: &ByUse,
    max_stories: u32,
    utilization: f64,
) -> Result<Option<Candidate>, P2AError> {
    let target_area = envelope.max_gross_floor_area_m2 * utilization;
    let preferred = typology
        .preferred_stories
        .clamp(typology.min_stories, max_stories);
    let footprint_area = envelope
        .max_footprint_area_m2
        .min(target_area / f64::from(preferred));
    if footprint_area <= EPSILON {
        return Ok(None);
    }
    let stories = (target_area / footprint_area)
        .ceil()
        .clamp(f64::from(typology.min_stories), f64::from(max_stories));
    let gross_area = target_area
        .min(footprint_area * stories)
        .min(envelope.max_gross_floor_area_m2);
    let footprint = shrink(
        &envelope.buildable_footprint,
        footprint_area.min(gross_area / stories),
    )?;
    let footprint_area = polygon_area(&footprint)?;
    let usable_area = gross_area * typology.efficiency_ratio;
    let stories = stories as u32;
    let floors = equal_floors(
        stories,
        gross_area,
        usable_area,
        typology.floor_height_meters,
        use_mix,
    );
    let gross_area_by_use = gross_area_by_use(&floors, gross_area, usable_area);
    let plan = Plan {
        footprint: &footprint,
        far: gross_area / parcel.area_m2,
        coverage_ratio: footprint_area / parcel.area_m2,
        height_meters: f64::from(stories) * typology.floor_height_meters,
        stories,
        area_by_use: gross_area_by_use,
        parking_spaces: provided_parking(parcel.area_m2, footprint_area, envelope.frontage_meters),
    };
    if !envelope.allows(&plan)? {
        return Ok(None);
    }
    Ok(Some(Candidate {
        id: format!(
            "candidate:{}:{}:{}",
            parcel.id,
            typology.id,
            round(utilization * 100.0)
        ),
        parcel_ids: vec![parcel.id.clone()],
        typology_id: typology.id,
        target_utilization: utilization,
        gross_floor_area_m2: gross_area,
        usable_floor_area_m2: usable_area,
        height_meters: plan.height_meters,
        stories,
        far: plan.far,
        coverage_ratio: plan.coverage_ratio,
        uses: use_mix.positive().map(|(each, _)| each).collect(),
        gross_area_by_use,
        required_parking_spaces: envelope.required_parking(&plan),
        parking_spaces: plan.parking_spaces,
        floors,
        footprint,
    }))
}

/// Shares of the uses that are both usual for a kind of building and permitted.
/// `None` if none is.
pub(crate) fn legal_use_mix(typology: &Typology, permitted: &[Use]) -> Option<ByUse> {
    let legal: Vec<Use> = typology
        .allowed_uses
        .iter()
        .copied()
        .filter(|each| permitted.contains(each))
        .collect();
    let first = *legal.first()?;
    let share = |each: Use| typology.default_use_mix.get(each);
    let total = legal.iter().fold(0.0, |total, &each| total + share(each));
    if total <= EPSILON {
        let only = if legal.contains(&typology.primary_use) {
            typology.primary_use
        } else {
            first
        };
        return Some(ByUse::new(&[(only, 1.0)]));
    }
    let mut mix = ByUse::default();
    for each in legal {
        mix.set(each, share(each) / total);
    }
    Some(mix)
}

/// Scales a ring around its middle down to an area. It never grows.
pub(crate) fn shrink(ring: &[WorldPoint], area: f64) -> Result<PolygonRing, P2AError> {
    let scale = (area / polygon_area(ring)?).sqrt().min(1.0);
    let center = polygon_centroid(ring)?;
    ring.iter()
        .map(|point| {
            normalize_point(WorldPoint {
                x: center.x + (point.x - center.x) * scale,
                y: center.y + (point.y - center.y) * scale,
            })
        })
        .collect()
}

/// The top floor takes what rounding leaves over.
fn equal_floors(
    stories: u32,
    gross_area: f64,
    usable_area: f64,
    floor_height: f64,
    use_mix: &ByUse,
) -> Vec<Floor> {
    let (mut gross_left, mut usable_left) = (gross_area, usable_area);
    (1..=stories)
        .map(|level| {
            let (gross, usable) = if level == stories {
                (gross_left, usable_left)
            } else {
                let share = f64::from(stories);
                (gross_area / share, usable_area / share)
            };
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

/// The last use takes what rounding leaves over.
pub(crate) fn split_by_use(area: f64, use_mix: &ByUse) -> Vec<FloorUse> {
    let mut left = area;
    let shares: Vec<_> = use_mix.positive().collect();
    let last = shares.len().saturating_sub(1);
    shares
        .into_iter()
        .enumerate()
        .map(|(index, (kind, share))| {
            let floor_area_m2 = if index == last { left } else { area * share };
            left -= floor_area_m2;
            FloorUse {
                kind,
                floor_area_m2,
                residential_units: None,
                jobs: None,
                hotel_rooms: None,
                storage_capacity: None,
            }
        })
        .collect()
}

pub(crate) fn gross_area_by_use(floors: &[Floor], gross_area: f64, usable_area: f64) -> ByUse {
    let scale = if usable_area > EPSILON {
        gross_area / usable_area
    } else {
        0.0
    };
    let mut result = ByUse::default();
    for part in floors.iter().flat_map(|floor| &floor.uses) {
        let area = result.get(part.kind) + part.floor_area_m2 * scale;
        result.set(part.kind, area);
    }
    result
}

/// The same for candidates of a kind that only differ by less than rounding.
fn size_key(candidate: &Candidate) -> Result<Vec<u64>, P2AError> {
    let mut area_by_use = ByUse::default();
    for part in candidate.floors.iter().flat_map(|floor| &floor.uses) {
        let area = area_by_use.get(part.kind) + part.floor_area_m2;
        area_by_use.set(part.kind, area);
    }
    let hundredths = |area: f64| round(area * 100.0).to_bits();
    let mut key = vec![
        u64::from(candidate.stories),
        hundredths(polygon_area(&candidate.footprint)?),
    ];
    key.extend(area_by_use.positive().map(|(_, area)| hundredths(area)));
    Ok(key)
}
