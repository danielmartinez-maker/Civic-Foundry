//! A read-only, on-demand survey of two possible straight cuts, in cadastral meters.
//! This checks the two district dimensions only. It does not issue a permit.
use prism_domain::cadastre::geometry::normalize_point;
use prism_domain::cadastre::types::{Parcel, WorldPoint};

use super::{City, insight::Frontage};
use crate::lots::CELL_METERS;

pub struct Survey {
    pub cut: [WorldPoint; 2],
    pub areas: [f64; 2],
    pub frontages: [f64; 2],
    pub min_area: f64,
    pub min_frontage: f64,
    pub district: &'static str,
    pub tick: u64,
}

impl Survey {
    pub fn meets_minimums(&self) -> bool {
        self.areas.iter().all(|&it| it >= self.min_area)
            && self.frontages.iter().all(|&it| it >= self.min_frontage)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsurveyed {
    NoParcel,
    Built,
    Occupied,
    Title,
    Rules,
    Easement,
    Shape,
    Extent,
    District,
    NoStreet,
}

#[derive(Clone, Copy)]
struct Rectangle {
    low: WorldPoint,
    high: WorldPoint,
}

impl Rectangle {
    fn from_ring(ring: &[WorldPoint]) -> Option<Self> {
        let &first = ring.first()?;
        let (mut low, mut high) = (first, first);
        for p in ring {
            low.x = low.x.min(p.x);
            low.y = low.y.min(p.y);
            high.x = high.x.max(p.x);
            high.y = high.y.max(p.y);
        }
        if low.x >= high.x || low.y >= high.y {
            return None;
        }
        // A validated simple ring is the box only if every entire segment is on its rim.
        for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            if !(a.x == b.x && (a.x == low.x || a.x == high.x)
                || a.y == b.y && (a.y == low.y || a.y == high.y))
            {
                return None;
            }
        }
        Some(Self { low, high })
    }

    fn cut(self, vertical: bool) -> Option<[WorldPoint; 2]> {
        let middle = normalize_point(WorldPoint {
            x: self.low.x.midpoint(self.high.x),
            y: self.low.y.midpoint(self.high.y),
        })
        .ok()?;
        if vertical {
            (middle.x > self.low.x && middle.x < self.high.x).then_some([
                WorldPoint {
                    x: middle.x,
                    y: self.low.y,
                },
                WorldPoint {
                    x: middle.x,
                    y: self.high.y,
                },
            ])
        } else {
            (middle.y > self.low.y && middle.y < self.high.y).then_some([
                WorldPoint {
                    x: self.low.x,
                    y: middle.y,
                },
                WorldPoint {
                    x: self.high.x,
                    y: middle.y,
                },
            ])
        }
    }
}

impl City {
    /// Only called when someone opens the disclosure. No graph cloning or simulated tick.
    pub fn subdivision_at(&self, cell: usize) -> Result<Survey, Unsurveyed> {
        let parcel = self.parcel_at(cell).ok_or(Unsurveyed::NoParcel)?;
        if !self.standing_on(&parcel.id).is_empty() {
            return Err(Unsurveyed::Built);
        }
        if parcel.owner_id.is_some() || self.land().owner_of(&parcel.id).is_some() {
            return Err(Unsurveyed::Title);
        }
        if self.parcel_rules.contains_key(&parcel.id) {
            return Err(Unsurveyed::Rules);
        }
        if self
            .parcels
            .list_easements()
            .iter()
            .any(|e| e.parcel_ids.contains(&parcel.id))
        {
            return Err(Unsurveyed::Easement);
        }
        let ring = self
            .parcels
            .parcel_polygon(&parcel.id)
            .map_err(|_| Unsurveyed::Shape)?;
        let rect = Rectangle::from_ring(&ring).ok_or(Unsurveyed::Shape)?;
        let grid = &self.world.terrain().grid;
        if rect.low.x < 0.0
            || rect.low.y < 0.0
            || rect.high.x > grid.width as f64 * CELL_METERS
            || rect.high.y > grid.height as f64 * CELL_METERS
        {
            return Err(Unsurveyed::Extent);
        }
        // The footprint of a municipal use occupies a map cell even without a market building.
        let span =
            |a: f64, b: f64| (a / CELL_METERS).floor() as usize..(b / CELL_METERS).ceil() as usize;
        let xs = span(rect.low.x, rect.high.x);
        let ys = span(rect.low.y, rect.high.y);
        if xs.len().saturating_mul(ys.len()) > 1024 {
            return Err(Unsurveyed::Extent);
        }
        if ys
            .into_iter()
            .any(|y| xs.clone().any(|x| self.is_occupied(y * grid.width + x)))
        {
            return Err(Unsurveyed::Occupied);
        }
        let district = self.district_of(parcel).ok_or(Unsurveyed::District)?;
        let fronts = self.current_frontage_segments(parcel);
        if fronts.is_empty() {
            return Err(Unsurveyed::NoStreet);
        }
        let mut best: Option<Survey> = None;
        for vertical in [true, false] {
            let Some(cut) = rect.cut(vertical) else {
                continue;
            };
            let along = |p: WorldPoint| if vertical { p.x } else { p.y };
            let middle = along(cut[0]);
            let depth = if vertical {
                rect.high.y - rect.low.y
            } else {
                rect.high.x - rect.low.x
            };
            let areas = [
                (middle - along(rect.low)) * depth,
                (along(rect.high) - middle) * depth,
            ];
            let mut frontages = [0.0, 0.0];
            for &(a, b) in &fronts {
                let (u, v) = (along(a), along(b));
                if u == v {
                    frontages[usize::from(u > middle)] += (a.x - b.x).abs() + (a.y - b.y).abs();
                } else {
                    let (lo, hi) = (u.min(v), u.max(v));
                    frontages[0] += (hi.min(middle) - lo).max(0.0);
                    frontages[1] += (hi - lo.max(middle)).max(0.0);
                }
            }
            let candidate = Survey {
                cut,
                areas,
                frontages,
                min_area: district.min_parcel_area_m2,
                min_frontage: district.min_frontage_meters,
                district: district.id,
                tick: self.tick,
            };
            // Prefer a passing cut, then the one facing more street on its weaker lot.
            // Equal candidates leave the north–south cut first.
            let min_front = |it: &Survey| it.frontages[0].min(it.frontages[1]);
            if best.as_ref().is_none_or(|old| {
                candidate
                    .meets_minimums()
                    .cmp(&old.meets_minimums())
                    .then_with(|| min_front(&candidate).total_cmp(&min_front(old)))
                    .is_gt()
            }) {
                best = Some(candidate);
            }
        }
        best.ok_or(Unsurveyed::Shape)
    }

    fn current_frontage_segments(&self, parcel: &Parcel) -> Vec<(WorldPoint, WorldPoint)> {
        parcel
            .frontage_edge_ids
            .iter()
            .zip(self.frontages(parcel))
            .filter_map(|(id, status)| {
                if status != Frontage::Street {
                    return None;
                }
                let edge = self.parcels.get_edge(id)?;
                Some((
                    self.parcels.get_node(&edge.from_node_id)?.point,
                    self.parcels.get_node(&edge.to_node_id)?.point,
                ))
            })
            .collect()
    }
}
