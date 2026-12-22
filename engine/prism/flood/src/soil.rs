//! Engineering soil classes, from `src/world/terrain/SoilModel.ts`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}
