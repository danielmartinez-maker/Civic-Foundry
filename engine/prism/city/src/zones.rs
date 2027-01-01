//! What each cell of land is zoned for.

use prism_domain::cadastre::generation::ZonedCell;
use prism_domain::compat::city_save::{ByZone, SavedZoneKind, SavedZonedCell};
use prism_world::world::World;

use crate::roads::Roads;

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum ZoneKind {
    Residential = 1,
    Commercial = 2,
    Industrial = 3,
}

impl ZoneKind {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Residential),
            2 => Some(Self::Commercial),
            3 => Some(Self::Industrial),
            _ => None,
        }
    }

    /// The value for buildings of this zone.
    pub fn pick(self, values: &ByZone) -> f64 {
        match self {
            Self::Residential => values.residential,
            Self::Commercial => values.commercial,
            Self::Industrial => values.industrial,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Residential => "residential",
            Self::Commercial => "commercial",
            Self::Industrial => "industrial",
        }
    }
}

impl From<SavedZoneKind> for ZoneKind {
    fn from(saved: SavedZoneKind) -> Self {
        match saved {
            SavedZoneKind::Residential => Self::Residential,
            SavedZoneKind::Commercial => Self::Commercial,
            SavedZoneKind::Industrial => Self::Industrial,
        }
    }
}

impl From<ZoneKind> for SavedZoneKind {
    fn from(kind: ZoneKind) -> Self {
        match kind {
            ZoneKind::Residential => Self::Residential,
            ZoneKind::Commercial => Self::Commercial,
            ZoneKind::Industrial => Self::Industrial,
        }
    }
}

/// What the city lets people build on a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Zoning {
    /// Homes of up to two stories.
    Residential,
    /// Homes of up to eight.
    Apartments,
    Commercial,
    /// Homes above shops and offices.
    Mixed,
    Industrial,
}

impl Zoning {
    const ALL: [Self; 5] = [
        Self::Residential,
        Self::Apartments,
        Self::Commercial,
        Self::Mixed,
        Self::Industrial,
    ];

    /// Who can use it.
    pub fn kind(self) -> ZoneKind {
        match self {
            Self::Residential | Self::Apartments => ZoneKind::Residential,
            Self::Commercial | Self::Mixed => ZoneKind::Commercial,
            Self::Industrial => ZoneKind::Industrial,
        }
    }

    /// Whether the city wants more homes there than usual: apartments, or homes above shops.
    pub fn is_dense(self) -> bool {
        matches!(self, Self::Apartments | Self::Mixed)
    }

    /// The zoning district of parcels made from such cells.
    pub fn name(self) -> &'static str {
        match self {
            Self::Apartments => "R5",
            Self::Mixed => "MU4",
            Self::Residential | Self::Commercial | Self::Industrial => self.kind().name(),
        }
    }

    /// The one with this name.
    pub fn of_parcels(district: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|it| it.name() == district)
    }
}

impl From<ZoneKind> for Zoning {
    fn from(kind: ZoneKind) -> Self {
        match kind {
            ZoneKind::Residential => Self::Residential,
            ZoneKind::Commercial => Self::Commercial,
            ZoneKind::Industrial => Self::Industrial,
        }
    }
}

/// A saved zone on a road, where nothing can be built, or that cannot be dense.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MisplacedZone;

#[derive(Clone, Debug, PartialEq)]
pub struct Zones {
    /// One per map cell.
    cells: Vec<Option<Zoning>>,
}

impl Zones {
    /// If the save lists a cell twice, the later one counts.
    pub fn load(
        saved: &[SavedZonedCell],
        world: &World,
        roads: &Roads,
    ) -> Result<Self, MisplacedZone> {
        let mut zones = Self {
            cells: vec![None; world.terrain().grid.len()],
        };
        for zone in saved {
            let cell = world
                .buildable_cell(zone.x, zone.y)
                .filter(|&cell| roads.cells()[cell].is_none())
                .ok_or(MisplacedZone)?;
            zones.cells[cell] = Some(match (zone.zone, zone.is_dense) {
                (SavedZoneKind::Residential, true) => Zoning::Apartments,
                (SavedZoneKind::Commercial, true) => Zoning::Mixed,
                (kind, false) => ZoneKind::from(kind).into(),
                (SavedZoneKind::Industrial, true) => return Err(MisplacedZone),
            });
        }
        Ok(zones)
    }

    /// Whether the cell can be zoned is for the caller to check.
    pub fn paint(&mut self, cell: usize, zoning: Zoning) {
        self.cells[cell] = Some(zoning);
    }

    /// Takes away the zone at a cell of the map, and says what it was.
    pub fn clear(&mut self, cell: usize) -> Option<Zoning> {
        self.cells[cell].take()
    }

    /// The zone at each map cell, row by row.
    pub fn cells(&self) -> &[Option<Zoning>] {
        &self.cells
    }

    /// The zoned cells, as parcels are made from them.
    pub fn list(&self, map_width: usize) -> Vec<ZonedCell> {
        let zoned = self.cells.iter().enumerate();
        zoned
            .filter_map(|(cell, zone)| {
                Some(ZonedCell {
                    x: (cell % map_width) as i32,
                    y: (cell / map_width) as i32,
                    zone: (*zone)?.name().into(),
                })
            })
            .collect()
    }
}
