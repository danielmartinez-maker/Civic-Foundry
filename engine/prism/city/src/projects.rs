//! What it would cost and earn to build something.

use prism_domain::buildings::Use;
use prism_world::js_math::{clamp, clamp01};
use prism_world::survey::Rejection;
use serde::Serialize;

use crate::building_types::{Definition, Typology};
use crate::land_prices::{LotConditions, LotPrices};
use crate::massing::Candidate;
use crate::policy::Policy;
use crate::zones::ZoneKind;

/// The land value of a whole cell where the market is average.
pub const fn usual_land_value(zone: ZoneKind) -> f64 {
    match zone {
        ZoneKind::Residential => 12_000.0,
        ZoneKind::Commercial => 18_000.0,
        ZoneKind::Industrial => 10_000.0,
    }
}

const CELL_AREA_M2: f64 = 400.0;
/// Share of the usual rent that affordable homes ask.
const AFFORDABLE_RENT: f64 = 0.65;
/// Fees for permits and plans, as a share of what construction costs.
const SOFT_COSTS: f64 = 0.15;
/// Share of the costs that a builder usually borrows.
const USUAL_DEBT: f64 = 0.55;
const EXPECTED_PROFIT: f64 = 0.1;
pub const TICKS_PER_YEAR: f64 = 250.0;

/// Why nobody would build something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Obstacle {
    TerrainSurfaceWater,
    TerrainSteepSlope,
    TerrainUnbuildable,
    ZoningIntensity,
    ParkingShortfall,
    Access,
    Utilities,
    Services,
    /// It would earn nothing.
    NonPositiveNoi,
    /// The land costs more than a builder could pay for it.
    ResidualLandValue,
}

impl From<Rejection> for Obstacle {
    fn from(rejection: Rejection) -> Self {
        match rejection {
            Rejection::SurfaceWater => Self::TerrainSurfaceWater,
            Rejection::SteepSlope => Self::TerrainSteepSlope,
            Rejection::Unbuildable => Self::TerrainUnbuildable,
        }
    }
}

/// Where and when to build.
#[derive(Clone, Debug)]
pub struct Plot<'a> {
    pub zone: ZoneKind,
    pub conditions: LotConditions,
    pub prices: LotPrices,
    pub tax_rate: f64,
    pub interest_rate: f64,
    pub policy: &'a Policy,
    /// How much more construction costs on this ground than on good ground.
    pub ground: f64,
    /// The part of the rent of the market that homes there can bring.
    pub rent_outlook: f64,
    pub rejections: Vec<Rejection>,
}

/// What building something costs, and what it is worth after that.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(rename = "definitionId", serialize_with = "as_id")]
    pub definition: &'static Definition,
    #[serde(skip)]
    pub construction_ticks: u32,
    /// Whether the rules allow it.
    pub legal: bool,
    pub feasible: bool,
    pub land_value: f64,
    pub access_score: f64,
    pub achievable_rent: f64,
    /// Residents or workers, or floor area in square meters.
    pub rentable_capacity: f64,
    pub gross_potential_rent: f64,
    pub vacancy_rate: f64,
    pub effective_gross_income: f64,
    pub operating_expenses: f64,
    pub property_taxes: f64,
    pub net_operating_income: f64,
    pub hard_construction_cost: f64,
    pub soft_costs: f64,
    pub site_preparation_cost: f64,
    /// Without interest.
    pub pre_finance_development_cost: f64,
    pub market_financing_cost: f64,
    pub total_development_cost: f64,
    pub cap_rate: f64,
    pub stabilized_value: f64,
    pub yield_on_cost: f64,
    pub return_on_cost: f64,
    /// What a builder could pay for the land.
    pub residual_land_value: f64,
    pub risk_score: f64,
    #[serde(rename = "rejectionReasons")]
    pub obstacles: Vec<Obstacle>,
}

fn as_id<S: serde::Serializer>(kind: &&'static Definition, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_str(kind.id)
}

/// The part of a project that depends on how it is measured.
struct Outline {
    construction_ticks: u32,
    breaks_rules: Option<Obstacle>,
    land_value: f64,
    achievable_rent: f64,
    rentable_capacity: f64,
    gross_potential_rent: f64,
    taxed_value: f64,
    hard_cost: f64,
    soft_costs: f64,
    preparation_cost: f64,
}

impl Plot<'_> {
    /// Building one of the kinds of buildings on a whole lot.
    pub fn on_lot(&self, kind: &'static Definition) -> Project {
        let state = self.policy.state();
        let conditions = &self.conditions;
        let affordable_share = if kind.zone == ZoneKind::Residential {
            state.affordable_housing_share
        } else {
            0.0
        };
        let rent = kind.base_rent * self.prices.market_rent_multiplier;
        let rent = rent * (1.0 - affordable_share * (1.0 - AFFORDABLE_RENT));
        let rent = if kind.zone == ZoneKind::Residential {
            rent * self.rent_outlook
        } else {
            rent
        };
        let capacity = capacity_of(kind);
        let hard_cost = kind.base_construction_cost * self.cost_index() * kind.complexity_factor;
        let weakest = f64::min(
            f64::min(
                clamp01(conditions.utility_ratio),
                clamp01(conditions.service_quality),
            ),
            self.access_score(),
        );
        self.finish(
            kind,
            Outline {
                construction_ticks: kind.construction_ticks,
                breaks_rules: (kind.intensity > conditions.max_intensity)
                    .then_some(Obstacle::ZoningIntensity),
                land_value: usual_land_value(kind.zone) * self.prices.land_value_multiplier,
                achievable_rent: rent,
                rentable_capacity: capacity,
                gross_potential_rent: rent * capacity,
                taxed_value: kind.tax_base,
                hard_cost,
                soft_costs: hard_cost
                    * kind.soft_cost_ratio
                    * (1.0 - state.permitting_cost_reduction),
                preparation_cost: hard_cost * f64::max(0.0, 1.0 - weakest) * 0.08,
            },
        )
    }

    /// Building a candidate on a parcel of this area. `like` is the same kind of building
    /// on a whole lot.
    pub fn on_parcel(&self, candidate: &Candidate, area_m2: f64, like: &Project) -> Project {
        let kind = like.definition;
        let typology = Typology::of(kind);
        let state = self.policy.state();
        let scale = area_m2 / CELL_AREA_M2;

        let usable_area = candidate.usable_floor_area_m2;
        let rent = kind.base_rent * self.prices.market_rent_multiplier * capacity_of(kind) * scale;
        let rent_per_m2 = rent / usable_area;
        let homes_factor = 1.0 - state.affordable_housing_share * (1.0 - AFFORDABLE_RENT);
        let homes_factor = homes_factor * self.rent_outlook;
        let uses = candidate.floors.iter().flat_map(|floor| &floor.uses);
        let rent = uses.fold(0.0, |sum, part| {
            let is_home = part.kind == Use::Residential;
            let factor = if is_home { homes_factor } else { 1.0 };
            sum + part.floor_area_m2 * rent_per_m2 * factor
        });

        let usual_cost = f64::max(1.0, kind.base_construction_cost * kind.complexity_factor);
        let cost_index = like.hard_construction_cost / usual_cost;
        let gross_area = candidate.gross_floor_area_m2;
        let hard_cost = gross_area * typology.cost_per_m2 * cost_index;
        let soft_costs = hard_cost * SOFT_COSTS * (1.0 - state.permitting_cost_reduction);
        let land_value = area_m2 * (like.land_value / CELL_AREA_M2);
        let ticks = gross_area / 1_000.0 * typology.construction_ticks_per_1000_m2;
        self.finish(
            kind,
            Outline {
                construction_ticks: f64::max(1.0, ticks.ceil()) as u32,
                breaks_rules: (candidate.required_parking_spaces > candidate.parking_spaces)
                    .then_some(Obstacle::ParkingShortfall),
                land_value,
                achievable_rent: rent / usable_area,
                rentable_capacity: usable_area,
                gross_potential_rent: rent,
                taxed_value: land_value + (hard_cost + soft_costs),
                hard_cost,
                soft_costs,
                preparation_cost: like.site_preparation_cost * scale,
            },
        )
    }

    fn cost_index(&self) -> f64 {
        clamp(
            self.conditions.construction_cost_index * self.ground,
            0.85,
            1.5,
        )
    }

    fn access_score(&self) -> f64 {
        let persons = clamp01(self.conditions.person_accessibility);
        let freight = clamp01(self.conditions.freight_accessibility);
        if self.zone == ZoneKind::Industrial {
            0.75 * freight + 0.25 * persons
        } else {
            0.8 * persons + 0.2 * freight
        }
    }

    fn finish(&self, kind: &'static Definition, outline: Outline) -> Project {
        let access = self.access_score();
        let services = clamp01(self.conditions.service_quality);
        let utilities = clamp01(self.conditions.utility_ratio);
        let vacancy = self.prices.market_vacancy_rate + (kind.base_vacancy - 0.1);
        let vacancy = clamp(vacancy, 0.03, 0.35);
        let income = outline.gross_potential_rent * (1.0 - vacancy);
        let expenses = income * kind.operating_expense_ratio;
        let taxes = outline.taxed_value * self.tax_rate;
        let earnings = f64::max(0.0, income - expenses - taxes);

        let (land_value, preparation) = (outline.land_value, outline.preparation_cost);
        let (hard_cost, soft_costs) = (outline.hard_cost, outline.soft_costs);
        let fee = (hard_cost + soft_costs) * self.policy.state().development_fee_rate;
        let costs = land_value + hard_cost + soft_costs + preparation + fee;
        let years = f64::from(outline.construction_ticks) / TICKS_PER_YEAR;
        let interest = costs * USUAL_DEBT * self.interest_rate * years;
        let total = costs + interest;

        let cap_rate = kind.base_cap_rate + kind.risk_weight * 0.015 + (1.0 - access) * 0.01;
        let cap_rate = clamp(cap_rate, 0.045, 0.11);
        let value = earnings / cap_rate;
        let residual = value
            - (hard_cost + soft_costs + preparation + fee + interest)
            - costs * EXPECTED_PROFIT;

        let mut obstacles: Vec<_> = self.rejections.iter().map(|&it| it.into()).collect();
        obstacles.extend(outline.breaks_rules);
        let mut check = |is_met: bool, obstacle| {
            if !is_met {
                obstacles.push(obstacle);
            }
        };
        check(access >= kind.minimum_access, Obstacle::Access);
        check(utilities >= kind.minimum_utility_ratio, Obstacle::Utilities);
        check(services >= kind.minimum_service_quality, Obstacle::Services);
        check(earnings > 0.0, Obstacle::NonPositiveNoi);
        check(residual >= land_value, Obstacle::ResidualLandValue);

        Project {
            definition: kind,
            construction_ticks: outline.construction_ticks,
            legal: outline.breaks_rules.is_none(),
            feasible: obstacles.is_empty(),
            land_value,
            access_score: access,
            achievable_rent: outline.achievable_rent,
            rentable_capacity: outline.rentable_capacity,
            gross_potential_rent: outline.gross_potential_rent,
            vacancy_rate: vacancy,
            effective_gross_income: income,
            operating_expenses: expenses,
            property_taxes: taxes,
            net_operating_income: earnings,
            hard_construction_cost: hard_cost,
            soft_costs,
            site_preparation_cost: preparation,
            pre_finance_development_cost: costs,
            market_financing_cost: interest,
            total_development_cost: total,
            cap_rate,
            stabilized_value: value,
            yield_on_cost: earnings / total,
            return_on_cost: (value - total) / total,
            residual_land_value: residual,
            risk_score: clamp01(
                kind.risk_weight * 0.5
                    + vacancy * 0.8
                    + (1.0 - access) * 0.3
                    + (1.0 - utilities) * 0.25
                    + (1.0 - services) * 0.15,
            ),
            obstacles,
        }
    }
}

/// Residents or workers.
fn capacity_of(kind: &Definition) -> f64 {
    f64::from(kind.resident_capacity + kind.job_capacity)
}

impl Project {
    /// The same with other costs before construction, such as tearing down a building.
    pub fn after(&self, friction: f64) -> Self {
        let costs = self.pre_finance_development_cost + friction;
        let scale = costs / self.pre_finance_development_cost;
        let interest = self.market_financing_cost * scale;
        let more_interest = interest - self.market_financing_cost;
        let total = costs + interest;
        let residual = self.residual_land_value - friction * 1.1 - more_interest;
        Self {
            feasible: self.feasible && residual >= self.land_value,
            pre_finance_development_cost: costs,
            market_financing_cost: interest,
            total_development_cost: total,
            yield_on_cost: self.net_operating_income / total,
            return_on_cost: (self.stabilized_value - total) / total,
            residual_land_value: residual,
            ..self.clone()
        }
    }
}
