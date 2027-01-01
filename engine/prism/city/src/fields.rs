//! What grows on empty land that the city leases to farmers, and what that wears out.

use prism_domain::fields::{Crops, SavedFields};
use prism_world::climate::Season;
use prism_world::js_math::clamp;
use prism_world::soil::SoilClass;

use crate::features::Feature;

/// The reason for payments of farmers.
pub const LEASES: &str = "Leased fields";
/// What farmers pay in a month for a cell of the best soil, on average over a year.
pub const LEASE: f64 = 0.2;
/// What water for such a cell costs in a month with a drought.
pub const WATER: f64 = 0.05;
/// How much more grain is worth than what a rotation brings.
const GRAIN: f64 = 1.3;
/// What grain takes from the soil in a month, and what other land gets back.
const WORN: f64 = 0.015;
const RECOVERED: f64 = 0.01;
/// Soil never gets worse than this.
pub const POOREST: f64 = 0.4;
/// What the worst drought takes from fields without and with water.
const DRY: f64 = 0.6;
const WATERED: f64 = 0.1;

/// How much grows on a soil, compared with the best.
pub fn worth(soil: SoilClass) -> f64 {
    match soil {
        SoilClass::Loam | SoilClass::Alluvium => 1.0,
        SoilClass::Clay => 0.7,
        SoilClass::Peat => 0.6,
        SoilClass::Sand => 0.3,
        SoilClass::Rock | SoilClass::Gravel | SoilClass::FillDisturbed => 0.0,
    }
}

/// Farmers pay when they sell, by how much of a year's crop a month brings.
fn harvest(season: Season) -> f64 {
    match season {
        Season::Spring => 0.5,
        Season::Summer => 1.5,
        Season::Autumn => 2.0,
        Season::Winter => 0.0,
    }
}

/// How a month was for the fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldMonth {
    /// In cells of the best soil.
    pub area: f64,
    pub season: Season,
    /// From 0 to 1 for the worst drought.
    pub dryness: f64,
    /// Whether the plants make more water than people need.
    pub has_spare_water: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fields {
    crops: Crops,
    fertility: f64,
    are_watered: bool,
    earned: f64,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            crops: Crops::None,
            fertility: 1.0,
            are_watered: false,
            earned: 0.0,
        }
    }
}

impl Feature for Fields {
    type Saved = SavedFields;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedFields {
            crops,
            fertility,
            are_watered,
            earned,
        } = saved;
        Self {
            crops,
            fertility,
            are_watered,
            earned,
        }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedFields {
            crops: self.crops,
            fertility: self.fertility,
            are_watered: self.are_watered,
            earned: self.earned,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (POOREST..=1.0).contains(&self.fertility) && self.earned.is_finite() && self.earned >= 0.0
    }

    /// Farmers pay at once, see `harvest`.
    fn pass_month(&mut self, (): ()) -> f64 {
        0.0
    }
}

impl Fields {
    pub fn crops(&self) -> Crops {
        self.crops
    }

    pub fn fertility(&self) -> f64 {
        self.fertility
    }

    pub fn are_watered(&self) -> bool {
        self.are_watered
    }

    /// What the city got for the last month.
    pub fn earned(&self) -> f64 {
        self.earned
    }

    pub(crate) fn plant(&mut self, crops: Crops) {
        self.crops = crops;
    }

    pub(crate) fn water(&mut self, are_watered: bool) {
        self.are_watered = are_watered;
    }

    /// What farmers would pay for a month, less what water costs.
    pub fn lease(&self, month: FieldMonth) -> f64 {
        let price = match self.crops {
            Crops::None => return 0.0,
            Crops::Grain => LEASE * GRAIN,
            Crops::Rotation => LEASE,
        };
        let gets_water = self.are_watered && month.dryness > 0.0 && month.has_spare_water;
        let loss = if gets_water { WATERED } else { DRY };
        let crop = self.fertility * harvest(month.season) * (1.0 - loss * month.dryness);
        // Nothing grows in winter, so nobody waters it.
        let water = if gets_water && crop > 0.0 { WATER } else { 0.0 };
        month.area * f64::max(0.0, price * crop - water)
    }

    /// The end of a month. Returns what the city gets.
    pub(crate) fn pass(&mut self, month: FieldMonth) -> f64 {
        self.earned = self.lease(month);
        let change = match self.crops {
            Crops::Grain => -WORN,
            Crops::None | Crops::Rotation => RECOVERED,
        };
        self.fertility = clamp(self.fertility + change, POOREST, 1.0);
        self.earned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seasons::SEASONS;

    fn month(season: Season, dryness: f64) -> FieldMonth {
        FieldMonth {
            area: 1_000.0,
            season,
            dryness,
            has_spare_water: true,
        }
    }

    fn fields(crops: Crops) -> Fields {
        Fields {
            crops,
            ..Fields::default()
        }
    }

    fn years(fields: &mut Fields, years: usize) -> f64 {
        let mut sum = 0.0;
        for _ in 0..years {
            for season in SEASONS {
                for _ in 0..3 {
                    sum += fields.pass(month(season, 0.0));
                }
            }
        }
        sum
    }

    #[test]
    fn a_year_brings_twelve_usual_months() {
        let sum = years(&mut fields(Crops::Rotation), 1);
        assert!((sum - 12.0 * 1_000.0 * LEASE).abs() < 1e-9);
        assert_eq!(years(&mut fields(Crops::None), 1), 0.0);
    }

    #[test]
    fn grain_wears_out_the_soil_and_a_rotation_heals_it() {
        let (mut grain, mut rotation) = (fields(Crops::Grain), fields(Crops::Rotation));
        assert!(years(&mut grain, 1) > years(&mut rotation, 1));
        years(&mut grain, 4);
        assert_eq!(grain.fertility(), POOREST);
        assert_eq!(rotation.fertility(), 1.0);
        assert!(years(&mut grain, 1) < years(&mut rotation, 1));
        grain.plant(Crops::Rotation);
        years(&mut grain, 5);
        assert!((grain.fertility() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn water_saves_a_crop_in_a_drought_if_there_is_enough() {
        let mut fields = fields(Crops::Rotation);
        let usual = fields.lease(month(Season::Summer, 0.0));
        let dry = fields.lease(month(Season::Summer, 1.0));
        assert!((dry - 0.4 * usual).abs() < 1e-9);
        fields.water(true);
        let watered = fields.lease(month(Season::Summer, 1.0));
        assert!((watered - (0.9 * usual - 1_000.0 * WATER)).abs() < 1e-9);
        assert!(watered > dry);
        // People come first.
        let lacking = FieldMonth {
            has_spare_water: false,
            ..month(Season::Summer, 1.0)
        };
        assert_eq!(fields.lease(lacking), dry);
        // It costs nothing when it rains, and in winter.
        assert_eq!(fields.lease(month(Season::Summer, 0.0)), usual);
        assert_eq!(fields.lease(month(Season::Winter, 1.0)), 0.0);
    }
}
