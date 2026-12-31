//! Rents and land values.

use prism_domain::compat::city_save::ByZone;
use prism_world::js_math::{clamp, clamp01};
use serde::Serialize;

use crate::air::LOSS;
use crate::building_types::Intensity;
use crate::lots::Lot;
use crate::policy::Policy;
use crate::roads::RoadKind;
use crate::zones::ZoneKind;

/// What the whole city is like. Power and water count where each lot is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarketInput {
    pub demand: ByZone,
    pub population: f64,
    /// Residents for whom there are homes.
    pub room: f64,
    /// Share of the jobs that are taken.
    pub filled_jobs: f64,
    pub person_accessibility: f64,
    pub freight_accessibility: f64,
    pub service_quality: f64,
}

/// Averages for the buildings of a zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZonePrices {
    pub market_pressure: f64,
    pub rent_index: f64,
    pub vacancy_rate: f64,
    pub land_value_index: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct LandPrices {
    pub residential: ZonePrices,
    pub commercial: ZonePrices,
    pub industrial: ZonePrices,
}

/// How much the best parks add to the quality of a neighborhood.
const PARKS_GAIN: f64 = 0.25;
/// What a library with room for everyone adds to the quality of a neighborhood.
const LIBRARY_GAIN: f64 = 0.12;
/// The same for protected buildings.
const HERITAGE_GAIN: f64 = 0.1;
/// What the best name of a district is worth. The worst takes as much away.
const NAME_GAIN: f64 = 0.3;
/// What the loudest streets take from the quality of a neighborhood with homes.
const NOISE_LOSS: f64 = 0.2;
/// What abandoned buildings all around take from it.
const BLIGHT_LOSS: f64 = 0.4;

/// What a lot is like. Accessibilities, qualities and the ratio go from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LotConditions {
    #[serde(rename = "roadAccessBonus")]
    pub road_bonus: f64,
    pub person_accessibility: f64,
    pub freight_accessibility: f64,
    pub service_quality: f64,
    pub neighborhood_quality: f64,
    pub utility_ratio: f64,
    pub construction_cost_index: f64,
    #[serde(rename = "zoningMaxIntensity")]
    pub max_intensity: Intensity,
    /// How many times as much as usual people paid for homes nearby.
    pub paid_nearby: f64,
}

impl LotConditions {
    /// `road` is what the lot faces. `utility_ratio` is zero without a power station
    /// or a water plant.
    pub fn of(
        lot: &Lot,
        road: Option<RoadKind>,
        person_accessibility: f64,
        freight_accessibility: f64,
        service_quality: f64,
        utility_ratio: f64,
        policy: &Policy,
    ) -> Self {
        let road_bonus = match road {
            Some(RoadKind::Arterial) => 0.12,
            Some(RoadKind::Collector) => 0.07,
            Some(RoadKind::Local) | None => 0.02,
        };
        let person_accessibility = clamp01(person_accessibility + road_bonus);
        let base = if person_accessibility >= 0.78 && utility_ratio >= 0.85 {
            Intensity::High
        } else if person_accessibility >= 0.55 {
            Intensity::Medium
        } else {
            Intensity::Low
        };
        // Only zones and policies let homes be larger than a row of houses.
        let base = match (lot.zone, lot.is_dense) {
            (ZoneKind::Commercial, true) => base.max(Intensity::Medium),
            (_, true) => Intensity::High,
            (ZoneKind::Residential, false) => base.min(Intensity::Medium),
            _ => base,
        };
        let cost_index = 1.0 + (1.0 - utility_ratio) * 0.2 + (1.0 - service_quality) * 0.1;
        Self {
            road_bonus,
            person_accessibility,
            freight_accessibility: clamp01(freight_accessibility + road_bonus),
            service_quality,
            neighborhood_quality: clamp01(service_quality * 0.7 + person_accessibility * 0.3),
            utility_ratio,
            construction_cost_index: clamp(cost_index, 0.85, 1.5),
            max_intensity: policy.max_intensity(lot.zone, base),
            paid_nearby: 1.0,
        }
    }

    /// The same lot with something around it that people like or do not. See `Influence`.
    pub fn with_influence(mut self, change: f64) -> Self {
        self.neighborhood_quality = clamp01(self.neighborhood_quality + change);
        self
    }

    /// The same lot where people paid so many times as much as usual for homes.
    pub fn with_sales(mut self, paid: f64) -> Self {
        self.paid_nearby = paid;
        self
    }

    /// The same lot where buildings can be no larger than this.
    pub fn within(mut self, largest: Intensity) -> Self {
        self.max_intensity = self.max_intensity.min(largest);
        self
    }

    /// The same lot under a building code that makes it so many times as dear to build.
    pub fn with_code(mut self, factor: f64) -> Self {
        self.construction_cost_index *= factor;
        self
    }
}

/// Something around a lot that people like or do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Influence {
    Parks,
    Library,
    Heritage,
    /// Harmful air.
    Air,
    /// What people say about the district.
    Name,
    Noise,
    Blight,
}

impl Influence {
    /// What it changes about the quality of the neighborhood. `amount` is how much of it there
    /// is, from 0 to 1, and for names from -1.
    pub fn change(self, amount: f64) -> f64 {
        match self {
            Self::Parks => amount * PARKS_GAIN,
            Self::Library => amount * LIBRARY_GAIN,
            Self::Heritage => amount * HERITAGE_GAIN,
            Self::Air => -(amount * LOSS),
            Self::Name => amount * NAME_GAIN,
            Self::Noise => -(amount * NOISE_LOSS),
            Self::Blight => -(amount * BLIGHT_LOSS),
        }
    }
}

/// What makes the land of one lot worth more or less than usual.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LandPart {
    /// How easily people and goods come there.
    Access,
    Services,
    Neighborhood,
    /// Power and water.
    Utilities,
    /// How large the street is.
    Street,
}

/// What the quality of the neighborhood is worth in a zone.
fn neighborhood_weight(zone: ZoneKind) -> f64 {
    if zone == ZoneKind::Industrial {
        0.05
    } else {
        0.16
    }
}

impl LotConditions {
    /// What each part adds to the value of the land, as a share of the usual value.
    pub fn parts_of_land_value(&self, zone: ZoneKind) -> [(LandPart, f64); 5] {
        let persons = clamp01(self.person_accessibility);
        let freight = clamp01(self.freight_accessibility);
        let access = if zone == ZoneKind::Industrial {
            0.75 * freight + 0.25 * persons
        } else {
            0.8 * persons + 0.2 * freight
        };
        let services = clamp01(self.service_quality);
        let neighborhood = clamp01(self.neighborhood_quality);
        let utilities = clamp01(self.utility_ratio);
        [
            (LandPart::Access, (access - 0.5) * 0.38),
            (LandPart::Services, (services - 0.5) * 0.14),
            (
                LandPart::Neighborhood,
                (neighborhood - 0.5) * neighborhood_weight(zone),
            ),
            (LandPart::Utilities, (utilities - 0.5) * 0.12),
            (LandPart::Street, clamp(self.road_bonus, -0.15, 0.15) * 1.15),
        ]
    }
}

/// What the market says about a lot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LotPrices {
    pub market_pressure: f64,
    pub market_rent_multiplier: f64,
    pub market_vacancy_rate: f64,
    pub land_value_multiplier: f64,
}

impl ZonePrices {
    fn new(usual_vacancy: f64, pressure: f64, access: f64, services: f64) -> Self {
        let pressure = clamp(pressure, 0.0, 1.25);
        let rent = 0.72 + pressure * 0.55 + (access - 0.5) * 0.12;
        let land = 0.65 + pressure * 0.7 + (access - 0.5) * 0.18 + (services - 0.5) * 0.1;
        Self {
            market_pressure: pressure,
            rent_index: clamp(rent, 0.65, 1.6),
            vacancy_rate: clamp(usual_vacancy + (0.7 - pressure) * 0.18, 0.03, 0.35),
            land_value_index: clamp(land, 0.55, 1.75),
        }
    }
}

impl LandPrices {
    pub fn of(input: &MarketInput) -> Self {
        let person_access = clamp01(input.person_accessibility);
        let freight_access = clamp01(input.freight_accessibility);
        let services = clamp01(input.service_quality);
        let filled_jobs = clamp01(input.filled_jobs);
        let wanted = |demand: f64| clamp01((clamp(demand, -1.0, 1.0) + 1.0) / 2.0);
        let filled_homes = if input.room > 0.0 {
            clamp(input.population / input.room, 0.0, 1.25)
        } else if input.population > 0.0 {
            1.25
        } else {
            0.0
        };

        let homes = 0.55 * filled_homes
            + 0.3 * wanted(input.demand.residential)
            + 0.1 * person_access
            + 0.05 * services;
        let shops = 0.55 * wanted(input.demand.commercial)
            + 0.2 * person_access
            + 0.15 * filled_jobs
            + 0.1 * services;
        let industry =
            0.55 * wanted(input.demand.industrial) + 0.3 * freight_access + 0.15 * filled_jobs;
        Self {
            residential: ZonePrices::new(0.12, homes, person_access, services),
            commercial: ZonePrices::new(0.14, shops, person_access, services),
            industrial: ZonePrices::new(0.13, industry, freight_access, services),
        }
    }

    pub fn in_zone(&self, zone: ZoneKind) -> &ZonePrices {
        match zone {
            ZoneKind::Residential => &self.residential,
            ZoneKind::Commercial => &self.commercial,
            ZoneKind::Industrial => &self.industrial,
        }
    }

    pub fn at(&self, zone: ZoneKind, lot: &LotConditions) -> LotPrices {
        let market = self.in_zone(zone);
        let is_industrial = zone == ZoneKind::Industrial;
        let by_zone = |industrial, other| if is_industrial { industrial } else { other };
        let persons = clamp01(lot.person_accessibility);
        let freight = clamp01(lot.freight_accessibility);
        let services = clamp01(lot.service_quality);
        let neighborhood = clamp01(lot.neighborhood_quality);
        let utilities = clamp01(lot.utility_ratio);
        let road = clamp(lot.road_bonus, -0.15, 0.15);
        let access = if is_industrial {
            0.75 * freight + 0.25 * persons
        } else {
            0.8 * persons + 0.2 * freight
        };

        let rent = 1.0
            + (access - 0.5) * 0.3
            + (services - 0.5) * 0.12
            + (neighborhood - 0.5) * by_zone(0.04, 0.12)
            + (utilities - 0.5) * 0.14
            + road;
        let parts = lot.parts_of_land_value(zone);
        let land = parts.iter().fold(1.0, |sum, (_, part)| sum + part);
        let above_zero = |value| f64::max(0.0, value);
        let drawbacks = above_zero(0.65 - access) * 0.1
            + above_zero(0.65 - services) * 0.08
            + above_zero(0.7 - utilities) * 0.1
            + above_zero(0.6 - neighborhood) * by_zone(0.02, 0.05);
        let strengths = above_zero(access - 0.8) * 0.03
            + above_zero(services - 0.8) * 0.02
            + above_zero(utilities - 0.85) * 0.02
            + above_zero(road) * 0.04;
        LotPrices {
            market_pressure: market.market_pressure,
            market_rent_multiplier: clamp(market.rent_index * clamp(rent, 0.65, 1.35), 0.5, 2.0),
            market_vacancy_rate: clamp(market.vacancy_rate + drawbacks - strengths, 0.03, 0.35),
            land_value_multiplier: clamp(
                market.land_value_index * clamp(land, 0.6, 1.45) * lot.paid_nearby,
                0.4,
                2.0,
            ),
        }
    }
}
