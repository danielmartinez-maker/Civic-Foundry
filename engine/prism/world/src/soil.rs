//! Engineering soil classes, from `src/world/terrain/SoilModel.ts`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SoilClass {
    Rock,
    Gravel,
    Sand,
    Loam,
    Clay,
    Alluvium,
    Peat,
    FillDisturbed,
}

impl SoilClass {
    /// Codes follow declaration order and are shared with `scripts/prism/`.
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Rock,
            1 => Self::Gravel,
            2 => Self::Sand,
            3 => Self::Loam,
            4 => Self::Clay,
            5 => Self::Alluvium,
            6 => Self::Peat,
            7 => Self::FillDisturbed,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Rock => "rock",
            Self::Gravel => "gravel",
            Self::Sand => "sand",
            Self::Loam => "loam",
            Self::Clay => "clay",
            Self::Alluvium => "alluvium",
            Self::Peat => "peat",
            Self::FillDisturbed => "fill disturbed",
        }
    }

    pub fn infiltration_mm_per_hour(self) -> f64 {
        match self {
            Self::Rock => 4.0,
            Self::Gravel => 35.0,
            Self::Sand => 28.0,
            Self::Loam => 18.0,
            Self::Clay => 5.0,
            Self::Alluvium => 12.0,
            Self::Peat => 8.0,
            Self::FillDisturbed => 10.0,
        }
    }
    pub fn bearing_capacity_kpa(self) -> f64 {
        match self {
            Self::Rock => 600.0,
            Self::Gravel => 300.0,
            Self::Sand => 180.0,
            Self::Loam => 160.0,
            Self::Clay => 120.0,
            Self::Alluvium => 90.0,
            Self::Peat => 35.0,
            Self::FillDisturbed => 80.0,
        }
    }

    /// Relative cost of preparing this soil for building.
    pub fn preparation_base(self) -> f64 {
        match self {
            Self::Rock => 1.05,
            Self::Gravel => 0.9,
            Self::Sand | Self::Loam => 1.0,
            Self::Clay => 1.18,
            Self::Alluvium => 1.28,
            Self::Peat => 1.7,
            Self::FillDisturbed => 1.35,
        }
    }
}
