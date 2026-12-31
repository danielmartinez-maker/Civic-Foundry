//! What may be built on a parcel.
//!
//! The game can also add overlay rules to a district, but nothing in it does.

use std::cmp::Ordering;
use std::collections::HashSet;

use prism_domain::buildings::Use;
use prism_domain::cadastre::geometry::{PolygonOperation, combine_polygons, polygon_area};
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::id_order::compare_ids;
use prism_domain::cadastre::types::{Parcel, PolygonRing, WorldPoint};
use prism_domain::error::P2AError;
use prism_domain::math::hypot;
use serde::Serialize;

use crate::uses::ByUse;
use crate::zones::Zoning;

const EPSILON: f64 = 1e-9;
const STORY_METERS: f64 = 3.2;
const AREA_TOLERANCE_M2: f64 = 0.01;
/// Room for one parked car and its share of the aisles.
const PARKING_SPACE_M2: f64 = 25.0;
const CURB_SPACE_METERS: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct District {
    pub id: &'static str,
    /// Sorted.
    pub permitted_uses: &'static [Use],
    pub max_far: f64,
    pub max_height_meters: f64,
    pub max_stories: u32,
    pub max_coverage_ratio: f64,
    pub front_setback_meters: f64,
    pub rear_setback_meters: f64,
    pub side_setback_meters: f64,
    pub min_parcel_area_m2: f64,
    pub min_frontage_meters: f64,
    pub parking_per_100_m2: ByUse,
}

pub static DISTRICTS: [District; 6] = [
    District {
        id: "R2",
        permitted_uses: &[Use::Residential],
        max_far: 1.5,
        max_height_meters: 12.0,
        max_stories: 2,
        max_coverage_ratio: 0.55,
        front_setback_meters: 4.0,
        rear_setback_meters: 5.0,
        side_setback_meters: 2.0,
        min_parcel_area_m2: 250.0,
        min_frontage_meters: 8.0,
        parking_per_100_m2: ByUse::new(&[(Use::Residential, 1.0), (Use::Civic, 0.5)]),
    },
    District {
        id: "R5",
        permitted_uses: &[Use::Residential],
        max_far: 4.0,
        max_height_meters: 30.0,
        max_stories: 8,
        max_coverage_ratio: 0.7,
        front_setback_meters: 2.0,
        rear_setback_meters: 4.0,
        side_setback_meters: 1.5,
        min_parcel_area_m2: 180.0,
        min_frontage_meters: 7.0,
        parking_per_100_m2: ByUse::new(&[(Use::Residential, 0.5), (Use::Civic, 0.5)]),
    },
    District {
        id: "MU4",
        permitted_uses: &[Use::Hospitality, Use::Office, Use::Residential, Use::Retail],
        max_far: 4.0,
        max_height_meters: 30.0,
        max_stories: 8,
        max_coverage_ratio: 0.75,
        front_setback_meters: 0.0,
        rear_setback_meters: 3.0,
        side_setback_meters: 0.0,
        min_parcel_area_m2: 150.0,
        min_frontage_meters: 6.0,
        parking_per_100_m2: ByUse::new(&[
            (Use::Residential, 0.25),
            (Use::Retail, 0.75),
            (Use::Office, 0.5),
            (Use::Hospitality, 0.5),
            (Use::Civic, 0.5),
        ]),
    },
    District {
        id: "MU8",
        permitted_uses: &[Use::Hospitality, Use::Office, Use::Residential, Use::Retail],
        max_far: 8.0,
        max_height_meters: 90.0,
        max_stories: 25,
        max_coverage_ratio: 0.8,
        front_setback_meters: 0.0,
        rear_setback_meters: 3.0,
        side_setback_meters: 0.0,
        min_parcel_area_m2: 250.0,
        min_frontage_meters: 10.0,
        parking_per_100_m2: ByUse::new(&[
            (Use::Residential, 0.125),
            (Use::Retail, 0.5),
            (Use::Office, 0.25),
            (Use::Hospitality, 0.25),
            (Use::Civic, 0.25),
        ]),
    },
    District {
        id: "C6",
        permitted_uses: &[Use::Hospitality, Use::Office, Use::Retail],
        max_far: 6.0,
        max_height_meters: 60.0,
        max_stories: 16,
        max_coverage_ratio: 0.8,
        front_setback_meters: 0.0,
        rear_setback_meters: 3.0,
        side_setback_meters: 0.0,
        min_parcel_area_m2: 180.0,
        min_frontage_meters: 8.0,
        parking_per_100_m2: ByUse::new(&[
            (Use::Residential, 0.25),
            (Use::Retail, 0.5),
            (Use::Office, 0.25),
            (Use::Hospitality, 0.25),
            (Use::Civic, 0.25),
        ]),
    },
    District {
        id: "IND",
        permitted_uses: &[Use::HeavyIndustrial, Use::LightIndustrial, Use::Logistics],
        max_far: 2.0,
        max_height_meters: 24.0,
        max_stories: 5,
        max_coverage_ratio: 0.8,
        front_setback_meters: 5.0,
        rear_setback_meters: 5.0,
        side_setback_meters: 3.0,
        min_parcel_area_m2: 500.0,
        min_frontage_meters: 15.0,
        parking_per_100_m2: ByUse::new(&[
            (Use::LightIndustrial, 0.5),
            (Use::HeavyIndustrial, 0.25),
            (Use::Logistics, 0.25),
            (Use::Office, 0.5),
            (Use::Civic, 0.25),
        ]),
    },
];

impl District {
    pub fn by_id(id: &str) -> Option<&'static Self> {
        DISTRICTS.iter().find(|district| district.id == id)
    }

    pub fn of(zoning: Zoning) -> &'static Self {
        let id = match zoning {
            Zoning::Residential => "R2",
            Zoning::Apartments => "R5",
            Zoning::Commercial => "C6",
            Zoning::Mixed => "MU4",
            Zoning::Industrial => "IND",
        };
        Self::by_id(id).expect("the district exists")
    }
}

/// A rule that limits what can be built on a parcel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    MinimumArea,
    MinimumFrontage,
    DisconnectedEnvelope,
    FrontSetback,
    RearSetback,
    SideSetback,
    Coverage,
    Parking,
    Far,
    Height,
}

/// The largest building that a parcel allows.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    pub parcel_id: String,
    pub district_id: &'static str,
    /// Empty if nothing can be built.
    pub buildable_footprint: PolygonRing,
    pub parcel_area_m2: f64,
    pub frontage_meters: f64,
    pub max_footprint_area_m2: f64,
    pub max_gross_floor_area_m2: f64,
    pub max_height_meters: f64,
    pub max_stories: u32,
    #[serde(rename = "allowedFAR")]
    pub allowed_far: f64,
    #[serde(rename = "effectiveFAR")]
    pub effective_far: f64,
    pub effective_coverage_ratio: f64,
    pub permitted_uses: &'static [Use],
    #[serde(rename = "parkingSpacesPer100M2ByUse")]
    pub parking_per_100_m2: ByUse,
    pub required_parking_spaces: f64,
    pub provided_parking_spaces_at_max_footprint: f64,
    #[serde(rename = "limitingConstraints")]
    pub limiting_rules: Vec<Rule>,
}

/// How long a parcel is along streets.
pub(crate) fn frontage_meters(parcel: &Parcel, parcels: &CadastralGraph) -> Result<f64, P2AError> {
    let mut meters = 0.0;
    for edge in &parcel.frontage_edge_ids {
        meters += side_length(side(parcels, edge)?);
    }
    Ok(meters)
}

impl Envelope {
    pub fn of(
        parcel: &Parcel,
        parcels: &CadastralGraph,
        district: &'static District,
    ) -> Result<Self, P2AError> {
        let ring = parcels.parcel_polygon(&parcel.id)?;
        let frontage_meters = frontage_meters(parcel, parcels)?;

        let mut limiting_rules = Vec::new();
        let mut limit = |applies: bool, rule: Rule| {
            if applies {
                limiting_rules.push(rule);
            }
        };
        let area = parcel.area_m2;
        limit(area < district.min_parcel_area_m2, Rule::MinimumArea);
        let is_too_narrow = frontage_meters + EPSILON < district.min_frontage_meters;
        limit(is_too_narrow, Rule::MinimumFrontage);

        let pieces = if area + EPSILON >= district.min_parcel_area_m2 && !is_too_narrow {
            inside_setbacks(parcel, ring, parcels, district)?
        } else {
            Vec::new()
        };
        limit(pieces.len() > 1, Rule::DisconnectedEnvelope);
        let (buildable_footprint, footprint_area) = largest(pieces)?;

        let area_by_far = area * district.max_far;
        let area_by_coverage = area * district.max_coverage_ratio;
        let max_footprint_area_m2 = area_by_coverage.min(footprint_area);
        let max_stories = ((district.max_height_meters / STORY_METERS).floor().max(1.0) as u32)
            .min(district.max_stories);
        let area_by_height = max_footprint_area_m2 * f64::from(max_stories);
        let max_gross_floor_area_m2 = area_by_far.min(area_by_height);

        limit(district.front_setback_meters > 0.0, Rule::FrontSetback);
        limit(district.rear_setback_meters > 0.0, Rule::RearSetback);
        limit(district.side_setback_meters > 0.0, Rule::SideSetback);
        let is_covered = area > 0.0 && area_by_coverage <= footprint_area + EPSILON;
        limit(is_covered, Rule::Coverage);
        let required = required_parking(
            max_gross_floor_area_m2,
            district.permitted_uses,
            &district.parking_per_100_m2,
        );
        let provided = provided_parking(area, max_footprint_area_m2, frontage_meters);
        limit(provided < required, Rule::Parking);
        let is_far_bound = area_by_far <= area_by_height + EPSILON;
        limit(
            true,
            if is_far_bound {
                Rule::Far
            } else {
                Rule::Height
            },
        );

        let per_area = |value: f64| if area > 0.0 { value / area } else { 0.0 };
        Ok(Self {
            parcel_id: parcel.id.clone(),
            district_id: district.id,
            buildable_footprint,
            parcel_area_m2: area,
            frontage_meters,
            max_footprint_area_m2,
            max_gross_floor_area_m2,
            max_height_meters: district.max_height_meters,
            max_stories,
            allowed_far: district.max_far,
            effective_far: per_area(max_gross_floor_area_m2),
            effective_coverage_ratio: per_area(max_footprint_area_m2),
            permitted_uses: district.permitted_uses,
            parking_per_100_m2: district.parking_per_100_m2,
            required_parking_spaces: required,
            provided_parking_spaces_at_max_footprint: provided,
            limiting_rules,
        })
    }

    /// Whether a building keeps to the rules. `area_by_use` holds the uses it
    /// has, each with its gross floor area.
    pub fn allows(&self, plan: &Plan) -> Result<bool, P2AError> {
        Ok(plan.far <= self.effective_far + EPSILON
            && plan.coverage_ratio <= self.effective_coverage_ratio + EPSILON
            && plan.height_meters <= self.max_height_meters + EPSILON
            && plan.stories <= self.max_stories
            && plan
                .area_by_use
                .positive()
                .all(|(each, _)| self.permitted_uses.contains(&each))
            && plan.parking_spaces >= self.required_parking(plan)
            && self.contains(plan.footprint)?)
    }

    pub fn required_parking(&self, plan: &Plan) -> f64 {
        required_parking_by_use(&plan.area_by_use, &self.parking_per_100_m2)
    }

    fn contains(&self, footprint: &[WorldPoint]) -> Result<bool, P2AError> {
        if footprint.len() < 3 || self.buildable_footprint.len() < 3 {
            return Ok(false);
        }
        let outside = combine_polygons(
            PolygonOperation::Difference,
            &[footprint],
            &[&self.buildable_footprint],
        )?;
        let mut area = 0.0;
        for ring in outside {
            area += polygon_area(&ring)?;
        }
        Ok(area <= AREA_TOLERANCE_M2)
    }
}

/// The measures of a building that zoning looks at.
#[derive(Clone, Copy, Debug)]
pub struct Plan<'a> {
    pub footprint: &'a [WorldPoint],
    pub far: f64,
    pub coverage_ratio: f64,
    pub height_meters: f64,
    pub stories: u32,
    /// Gross floor area.
    pub area_by_use: ByUse,
    pub parking_spaces: f64,
}

/// Whole parking spaces on open ground and along the street.
pub fn provided_parking(parcel_area: f64, footprint_area: f64, frontage_meters: f64) -> f64 {
    let open = (parcel_area - footprint_area.max(0.0)).max(0.0);
    (open / PARKING_SPACE_M2).floor()
        + ((frontage_meters.max(0.0) + EPSILON) / CURB_SPACE_METERS).floor()
}

/// Whole spaces for floor area whose use is not known yet. The most demanding
/// use counts.
pub fn required_parking(floor_area: f64, uses: &[Use], rates: &ByUse) -> f64 {
    if floor_area <= 0.0 {
        return 0.0;
    }
    let highest = uses
        .iter()
        .fold(0.0, |rate, &each| rates.get(each).max(rate));
    whole_spaces(floor_area * highest / 100.0)
}

pub fn required_parking_by_use(area_by_use: &ByUse, rates: &ByUse) -> f64 {
    whole_spaces(area_by_use.positive().fold(0.0, |spaces, (each, area)| {
        spaces + area * rates.get(each) / 100.0
    }))
}

fn whole_spaces(exact: f64) -> f64 {
    (exact - EPSILON).ceil().max(0.0)
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Front,
    Rear,
    Side,
}

type Side = (WorldPoint, WorldPoint);

/// The parts of a parcel that are far enough from its sides.
fn inside_setbacks(
    parcel: &Parcel,
    ring: PolygonRing,
    parcels: &CadastralGraph,
    district: &District,
) -> Result<Vec<PolygonRing>, P2AError> {
    let sides = parcel
        .boundary_edge_ids
        .iter()
        .map(|id| Ok((id.as_str(), side(parcels, id)?)))
        .collect::<Result<Vec<_>, P2AError>>()?;
    let roles = side_roles(parcel, &sides);
    let is_left_turning = signed_double_area(&ring) > 0.0;
    let reach = extent(&ring)
        + district
            .front_setback_meters
            .max(district.rear_setback_meters)
            .max(district.side_setback_meters)
        + 1.0;

    let mut land = vec![ring.clone()];
    for (index, &start) in ring.iter().enumerate() {
        let end = ring[(index + 1) % ring.len()];
        let role = sides
            .iter()
            .position(|&(_, side)| same_side(side, (start, end)))
            .map_or(Role::Side, |position| roles[position]);
        let setback = match role {
            Role::Front => district.front_setback_meters,
            Role::Rear => district.rear_setback_meters,
            Role::Side => district.side_setback_meters,
        };
        if setback <= 0.0 {
            continue;
        }
        let strip = setback_strip((start, end), setback, is_left_turning, reach)?;
        land = combine_polygons(PolygonOperation::Difference, &land, &[strip])?;
        if land.is_empty() {
            break;
        }
    }
    Ok(land)
}

/// The rear is the side farthest from the longest frontage.
fn side_roles(parcel: &Parcel, sides: &[(&str, Side)]) -> Vec<Role> {
    let frontage: HashSet<&str> = parcel
        .frontage_edge_ids
        .iter()
        .map(String::as_str)
        .collect();
    let mut roles: Vec<_> = sides
        .iter()
        .map(|(id, _)| {
            if frontage.contains(id) {
                Role::Front
            } else {
                Role::Side
            }
        })
        .collect();
    let main = sides.iter().filter(|(id, _)| frontage.contains(id)).min_by(
        |(left, left_side), (right, right_side)| {
            let longer = side_length(*right_side) - side_length(*left_side);
            if longer.abs() > EPSILON {
                longer.total_cmp(&0.0)
            } else {
                compare_ids(left, right)
            }
        },
    );
    let Some(&(_, main)) = main else {
        return roles;
    };

    let mut rear: Option<(usize, f64)> = None;
    for (index, &(id, (start, end))) in sides.iter().enumerate() {
        if roles[index] == Role::Front {
            continue;
        }
        let middle = WorldPoint {
            x: (start.x + end.x) / 2.0,
            y: (start.y + end.y) / 2.0,
        };
        let distance = distance_to_line(middle, main);
        let is_farther = rear.is_none_or(|(best, farthest)| {
            distance > farthest + EPSILON
                || ((distance - farthest).abs() <= EPSILON
                    && id.cmp(sides[best].0) == Ordering::Less)
        });
        if is_farther {
            rear = Some((index, distance));
        }
    }
    if let Some((index, _)) = rear {
        roles[index] = Role::Rear;
    }
    roles
}

fn distance_to_line(point: WorldPoint, (start, end): Side) -> f64 {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let length = hypot(dx, dy);
    if length <= EPSILON {
        return 0.0;
    }
    (dx * (point.y - start.y) - dy * (point.x - start.x)).abs() / length
}

/// The ground along a side that must stay open, extended past both ends.
fn setback_strip(
    (start, end): Side,
    setback: f64,
    is_left_turning: bool,
    reach: f64,
) -> Result<PolygonRing, P2AError> {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let length = hypot(dx, dy);
    if length <= EPSILON {
        return Err(P2AError::Geometry {
            code: "side-without-length",
            entity_id: None,
        });
    }
    let along = WorldPoint {
        x: dx / length,
        y: dy / length,
    };
    let inward = if is_left_turning {
        WorldPoint {
            x: -along.y,
            y: along.x,
        }
    } else {
        WorldPoint {
            x: along.y,
            y: -along.x,
        }
    };
    let moved = |from: WorldPoint, direction: WorldPoint, distance: f64| WorldPoint {
        x: from.x + direction.x * distance,
        y: from.y + direction.y * distance,
    };
    let outer_start = WorldPoint {
        x: start.x - along.x * reach,
        y: start.y - along.y * reach,
    };
    let outer_end = moved(end, along, reach);
    let mut strip = vec![
        outer_start,
        outer_end,
        moved(outer_end, inward, setback),
        moved(outer_start, inward, setback),
    ];
    if signed_double_area(&strip) < 0.0 {
        strip.reverse();
    }
    Ok(strip)
}

fn side(parcels: &CadastralGraph, edge: &str) -> Result<Side, P2AError> {
    let node = |id: &str| parcels.get_node(id).map(|node| node.point);
    parcels
        .get_edge(edge)
        .and_then(|edge| Some((node(&edge.from_node_id)?, node(&edge.to_node_id)?)))
        .ok_or_else(|| P2AError::CadastreValidation {
            code: "missing-edge",
            entity_id: Some(edge.to_owned()),
        })
}

/// How long the sides of a parcel along streets are together. Leaves out unknown sides.
pub fn frontage_length(parcel: &Parcel, parcels: &CadastralGraph) -> f64 {
    let sides = parcel.frontage_edge_ids.iter();
    let sides = sides.filter_map(|edge| side(parcels, edge).ok());
    sides.fold(0.0, |sum, it| sum + side_length(it))
}

fn side_length((start, end): Side) -> f64 {
    hypot(end.x - start.x, end.y - start.y)
}

fn same_side(left: Side, right: Side) -> bool {
    let same =
        |a: WorldPoint, b: WorldPoint| (a.x - b.x).abs() <= EPSILON && (a.y - b.y).abs() <= EPSILON;
    (same(left.0, right.0) && same(left.1, right.1))
        || (same(left.0, right.1) && same(left.1, right.0))
}

/// The first of the largest rings and its area.
fn largest(rings: Vec<PolygonRing>) -> Result<(PolygonRing, f64), P2AError> {
    let mut best = (PolygonRing::new(), 0.0);
    for ring in rings {
        let area = polygon_area(&ring)?;
        if best.0.is_empty() || area > best.1 {
            best = (ring, area);
        }
    }
    Ok(best)
}

fn extent(ring: &[WorldPoint]) -> f64 {
    let span = |along: fn(&WorldPoint) -> f64| {
        let values = || ring.iter().map(along);
        values().fold(f64::NEG_INFINITY, f64::max) - values().fold(f64::INFINITY, f64::min)
    };
    span(|point| point.x).max(span(|point| point.y)).max(1.0)
}

fn signed_double_area(ring: &[WorldPoint]) -> f64 {
    ring.iter().enumerate().fold(0.0, |total, (index, point)| {
        let next = ring[(index + 1) % ring.len()];
        total + (point.x * next.y - next.x * point.y)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_of_two_equally_large_pieces_can_be_built_on() {
        let square = |x: f64, size: f64| {
            let corners = [(x, 0.0), (x + size, 0.0), (x + size, size), (x, size)];
            corners.map(|(x, y)| WorldPoint { x, y }).to_vec()
        };
        let pieces = vec![square(0.0, 1.0), square(10.0, 5.0), square(20.0, 5.0)];
        let (piece, area) = largest(pieces).unwrap();
        assert_eq!(piece, square(10.0, 5.0));
        assert_eq!(area, 25.0);
    }
}
