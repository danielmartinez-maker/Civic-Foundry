//! Imports the land and geography projection of Civic Foundry saves.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::advertising::SavedAdvertising;
use crate::air::SavedAir;
use crate::appeals::SavedAppeals;
use crate::apprentice_wages::SavedApprenticeWages;
use crate::areas::SavedArea;
use crate::attendance::SavedAttendance;
use crate::buildings::{Building, SavedBuildingIdentity, SavedLotBuilding};
use crate::cadastre::types::CadastralSnapshot;
use crate::car_tax::SavedCarTax;
use crate::carbon::SavedCarbon;
use crate::casualties::SavedCasualties;
use crate::chronicle::SavedChronicle;
use crate::city_radio::SavedCityRadio;
use crate::community::SavedCommunity;
use crate::compat::envelope::{P2AMirror, decode_error};
use crate::cooling_centers::SavedCoolingCenters;
use crate::counselors::SavedCounselors;
use crate::credit_history::SavedCreditHistory;
use crate::culture::SavedCulture;
use crate::deadlines::SavedDeadlines;
use crate::debt_advice::SavedDebtAdvice;
use crate::debt_rule::SavedDebtRule;
use crate::difficulty::Difficulty;
use crate::economy::{Employment, LoadingOverflow, SavedAccounts, SavedEconomy, SavedUnemployment};
use crate::elections::{SavedCampaign, SavedCouncilBondVote, SavedElection, SavedOpponent};
use crate::electric_cars::SavedElectricCars;
use crate::emission_tax::SavedEmissionTax;
use crate::error::P2AError;
use crate::evictions::SavedEvictions;
use crate::family_allowance::SavedFamilyAllowance;
use crate::family_doctors::SavedFamilyDoctors;
use crate::festivals::SavedFestivals;
use crate::fields::SavedFields;
use crate::fire_aid::SavedFireAid;
use crate::flood_barriers::SavedFloodBarriers;
use crate::flood_insurance::SavedFloodInsurance;
use crate::flu::SavedFlu;
use crate::funerals::SavedFunerals;
use crate::goals::SavedGoals;
use crate::grants::SavedGrants;
use crate::ground_cleaning::SavedGroundCleaning;
use crate::groundwater::SavedGroundwater;
use crate::hearings::SavedHearings;
use crate::heating::SavedHeating;
use crate::heritage::SavedHeritage;
use crate::home_prices::SavedHomePrices;
use crate::hotels::SavedHotels;
use crate::households::{SavedHouseholds, SavedHousing, SavedLifeCycle};
use crate::image_campaign::SavedImageCampaign;
use crate::inspections::SavedInspections;
use crate::internet::SavedInternet;
use crate::js_math::JS_MAX_SAFE_INTEGER_U64;
use crate::js_math::MAX_SAFE_INTEGER;
use crate::justice::SavedJustice;
use crate::leaving::SavedLeaving;
use crate::libraries::SavedLibrary;
use crate::loan_guarantees::SavedLoanGuarantees;
use crate::long_illness::SavedLongIllness;
use crate::minimum_wage::MinimumWage;
use crate::mobility::SavedMobility;
use crate::mods::ModFile;
use crate::nearness::SavedNearness;
use crate::nightlife::OpeningHours;
use crate::obstructions::{SavedObstructions, SavedWear};
use crate::oversight::SavedOversight;
use crate::park_programs::SavedParkPrograms;
use crate::parking::SavedParking;
use crate::pensions::SavedPensions;
use crate::people::SavedResidents;
use crate::petitions::SavedPetitions;
use crate::press::SavedPress;
use crate::profit_tax::SavedProfitTax;
use crate::promises::SavedPromise;
use crate::property::{
    SavedConstructionFinance, SavedDisplacements, SavedHomeMarket, SavedLandMarket, SavedMortgages,
    SavedPlanning, SavedProperty, SavedPropertyLedger,
};
use crate::protests::SavedProtests;
use crate::public_homes::SavedPublicHomes;
use crate::reached::SavedReached;
use crate::reconstruction::SavedReconstruction;
use crate::referendums::SavedReferendum;
use crate::renewal_budget::SavedRenewalBudget;
use crate::rent_assistance::SavedRentAssistance;
use crate::rent_limit::{SavedRentCovenant, SavedRentLimit};
use crate::reputation::SavedReputations;
use crate::rescue::SavedRescue;
use crate::research::SavedResearch;
use crate::research_licences::SavedResearchLicences;
use crate::reserve_fund::SavedReserveFund;
use crate::reversals::SavedReversals;
use crate::school_runs::SavedSchoolRun;
use crate::service_tunnels::SavedServiceTunnels;
use crate::sewage_charges::SavedSewageCharges;
use crate::shelters::SavedShelter;
use crate::social_tariff::SocialTariff;
use crate::soil::SavedSoil;
use crate::specialties::SavedSpecialties;
use crate::stadium::SavedStadium;
use crate::step_free::SavedStepFree;
use crate::storm_crews::SavedStormCrews;
use crate::street_trees::SavedStreetTrees;
use crate::subsidies::SavedSubsidies;
use crate::taxis::SavedTaxis;
use crate::tolls::SavedTolls;
use crate::training::SavedTraining;
use crate::transit::{
    SavedFleet, SavedLedgers, SavedLines, SavedPassengers, SavedTransit, SavedTransitVehicles,
};
use crate::travel::{SavedChoices, SavedCrossing, SavedTravel, SavedTripGeneration};
use crate::utility_condition::SavedUtilityCondition;
use crate::wage_tax::SavedWageTax;
use crate::warnings::SavedWarnings;
use crate::water_charges::SavedWaterCharges;
use crate::wealth::SavedWealthYear;
use crate::woods::SavedWoods;
use crate::world::types::{LegacyTerrainSnapshot, WorldFoundationSnapshot};

/// Game version that each numbered save must carry, starting at V9.
const NUMBERED_GAME_VERSIONS: [&str; 26] = [
    "0.9.0-urban-fabric",
    "0.10.0-transportation-3r",
    "0.11.0-civic-institutions",
    "0.12.0-mobility-transit",
    "0.13.0-economy",
    "0.14.0-real-estate",
    "0.15.0-property-markets",
    "0.16.0-mortgages",
    "0.17.0-development-finance",
    "0.18.0-planning",
    "0.19.0-redevelopment",
    "0.20.0-households",
    "0.21.0-life-cycle",
    "0.22.0-construction-ledger",
    "0.23.0-crash-responders",
    "0.24.0-signal-timing",
    "0.25.0-curb-regulation",
    "0.26.0-water-supply",
    "0.27.0-wastewater",
    "0.28.0-pavement-maintenance",
    "0.29.0-civic-employment",
    "0.30.0-crossing-priority",
    "0.31.0-terrain-sculpting",
    "0.32.0-turn-restrictions",
    "0.33.0-unemployment-duration",
    "0.34.0-alternate-feeder-isolation",
];
const OLDEST_NUMBERED_VERSION: usize = 9;
/// The game that writes `SAVE_FORMAT`.
pub const GAME_VERSION: &str = "0.35.0";
/// The format of saves. `docs/SAVE_FORMAT.md` says when it may go up.
pub const SAVE_FORMAT: u32 = 2;
/// The first format that saves `residents` as persons, and not how many there are.
const FIRST_WITH_PERSONS: u32 = 2;
const FIRST_WITH_ROAD_APPROPRIATION: u32 = 2;
/// First numbered version that saves `transportation3R`.
const FIRST_WITH_JUNCTIONS: u32 = 10;
/// First numbered version that saves `curbRegulationOverrides`.
const FIRST_WITH_CURB_RULES: u32 = 25;
/// First numbered version where calls for crashes say where they are.
const FIRST_WITH_CRASH_SITES: u32 = 23;
/// First numbered version that saves `pavementWear`.
const FIRST_WITH_WEAR: u32 = 28;
/// First numbered version that saves `civicInstitutions`.
const FIRST_WITH_UPKEEP: u32 = 11;
/// First numbered version that saves `transitFleet`.
const FIRST_WITH_FLEET: u32 = 12;
/// First numbered version that saves `firmAccounts`.
const FIRST_WITH_ACCOUNTS: u32 = 13;
/// First numbered version that saves `households`.
const FIRST_WITH_HOUSEHOLDS: u32 = 20;
/// The first save with accounts of owners.
const FIRST_WITH_LEDGER: u32 = 14;
const FIRST_WITH_HOME_MARKET: u32 = 15;
const FIRST_WITH_MORTGAGES: u32 = 16;
const FIRST_WITH_CONSTRUCTION_LOANS: u32 = 17;
const FIRST_WITH_PERMITS: u32 = 18;
const FIRST_WITH_DISPLACEMENTS: u32 = 19;
/// The first save where the ledger has loans for construction.
const FIRST_WITH_CONSTRUCTION_DEBTS: u32 = 22;
/// First numbered version that saves `householdLifeCycle`.
const FIRST_WITH_LIFE_CYCLE: u32 = 21;
/// First numbered version that saves `signalTimings`.
const FIRST_WITH_SIGNAL_TIMINGS: u32 = 24;
/// First numbered version that saves `waterSupply`.
const FIRST_WITH_STORED_WATER: u32 = 26;
/// First numbered version that saves `wastewater`.
const FIRST_WITH_SEWAGE: u32 = 27;
/// First numbered version that saves `civicResidentStaff`.
const FIRST_WITH_RESIDENT_STAFF: u32 = 29;
/// First numbered version that saves `crossings`.
const FIRST_WITH_CROSSINGS: u32 = 30;
/// First numbered version that saves `terrainSculpting`.
const FIRST_WITH_EARTHWORKS: u32 = 31;
/// First numbered version that saves `privateCarLeftTurnBans`.
const FIRST_WITH_TURN_BANS: u32 = 32;
/// First numbered version that saves `unemploymentDuration`.
const FIRST_WITH_UNEMPLOYMENT: u32 = 33;
/// First numbered version that saves `isolatedAlternatePowerPlantIds`.
const FIRST_WITH_ISOLATION: u32 = 34;

/// How a save says which format it uses. Cities saved before format 1 carry a
/// V number instead.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SaveMarker {
    SaveVersion(u32),
    SaveFormat(u32),
}

impl SaveMarker {
    /// Whether this is a numbered save older than a version.
    fn is_before(self, version: u32) -> bool {
        matches!(self, Self::SaveVersion(own) if own < version)
    }

    /// Whether everyone has a name. Before, saves only counted people.
    fn has_persons(self) -> bool {
        matches!(self, Self::SaveFormat(own) if own >= FIRST_WITH_PERSONS)
    }
}

/// Keeps "absent" apart from `null`, which is an invalid marker.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveHeader {
    #[serde(default, deserialize_with = "present")]
    save_format: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    save_version: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    game_version: Option<Value>,
}

fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// A save in the newest format.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFile {
    pub save_format: u32,
    pub saved_with: &'static str,
    #[serde(flatten)]
    pub city: SavedCity,
}

/// Everything a save has after its header. Older saves lack what is optional here.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCity {
    pub seed: i64,
    pub rng_state: u32,
    /// The ground in the shape of the first saves. Never read.
    #[serde(skip_deserializing)]
    pub terrain: Option<LegacyTerrainSnapshot>,
    pub economy: SavedBudget,
    pub clock: SaveClock,
    pub taxes: TaxProjection,
    pub garbage: GarbageProjection,
    pub cached: CachedProjection,
    #[serde(default)]
    pub development_policy: Option<SavedPolicy>,
    #[serde(default)]
    pub development_market: Option<SavedDevelopmentMarket>,
    /// Everyone who lives in the city, since format 2. Before, there were only the four
    /// fields that follow, and `unemployment_duration`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residents: Option<SavedResidents>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub population: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub housing_state: Option<SavedHousing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub households: Option<SavedHouseholds>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub household_life_cycle: Option<SavedLifeCycle>,
    pub world: WorldFoundationSnapshot,
    pub urban_fabric: CadastralSnapshot,
    #[serde(default)]
    pub terrain_sculpting: Option<SavedEarthworks>,
    pub treasury: SavedTreasury,
    pub roads: SavedRoads,
    #[serde(default)]
    pub private_car_left_turn_bans: Option<Vec<String>>,
    pub traffic: SavedTraffic,
    /// Since V10, `transportation3R` has all this and more.
    #[serde(default)]
    pub intersections: Option<BTreeMap<String, Vec<OldApproach>>>,
    #[serde(default)]
    pub pavement_wear: Option<Vec<SavedWear>>,
    #[serde(default, rename = "transportation3R")]
    pub transportation_3r: Option<Transportation>,
    pub zoning: Cells<SavedZonedCell>,
    pub buildings: Items<SavedLotBuilding>,
    /// Absent in saves from before buildings had identities, and if there never was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub building_identity: Option<SavedBuildingIdentity>,
    pub utilities: SavedFacilities,
    /// Absent if there are no parks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parks: Option<Vec<SavedPark>>,
    /// Absent if there are none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotels: Option<SavedHotels>,
    /// Absent if the city owes nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonds: Option<Vec<SavedBond>>,
    /// Absent if water always was free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_charges: Option<SavedWaterCharges>,
    /// Absent if sewage always was free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sewage_charges: Option<SavedSewageCharges>,
    /// Absent if public buildings never opened to people in the heat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooling_centers: Option<SavedCoolingCenters>,
    /// Absent at the usual level.
    #[serde(default, skip_serializing_if = "Difficulty::is_usual")]
    pub difficulty: Difficulty,
    /// The level that begins once nothing goes wrong, absent if none does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_difficulty: Option<Difficulty>,
    /// Advanced treatment is opt-in; false or absent means all effluent is discharged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub water_reuse: bool,
    /// Whether everyone has to save water. Absent if not.
    #[serde(
        default,
        rename = "waterSaving",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub is_saving_water: bool,
    /// Whether factories have to filter what they emit. Absent if not.
    #[serde(
        default,
        rename = "factoryFilters",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub has_factory_filters: bool,
    /// Absent if firms can pay what they want.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_wage: Option<MinimumWage>,
    /// Absent if crews never stood by in storms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storm_crews: Option<SavedStormCrews>,
    /// Absent as long as nobody says anything about any district.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reputations: Option<SavedReputations>,
    /// Absent if the city never promised pensions to its staff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pensions: Option<SavedPensions>,
    /// Absent if the city is known for no trade and promotes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specialties: Option<SavedSpecialties>,
    /// Absent if firms ask for nothing and remember no answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appeals: Option<SavedAppeals>,
    /// Absent if nobody left because of stress in the last year, and nobody is about to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaving: Option<SavedLeaving>,
    /// Absent if the city pays no counselors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counselors: Option<SavedCounselors>,
    /// Absent if nothing worth telling has happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chronicle: Option<SavedChronicle>,
    /// Absent if the city holds no hearings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hearings: Option<SavedHearings>,
    /// Absent if the college never did any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub research: Option<SavedResearch>,
    /// Whether the city holds a market each winter. Absent if not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub winter_market: bool,
    /// Whether parks have light at night. Absent if not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub park_lights: bool,
    /// Absent if the city pays for none and has no traditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub culture: Option<SavedCulture>,
    /// Absent as long as the city had no bills.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_history: Option<SavedCreditHistory>,
    /// Absent if nobody has heard of the city through advertising, and there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advertising: Option<SavedAdvertising>,
    /// Absent if nobody measured yet how near everything is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearness: Option<SavedNearness>,
    /// Absent if nobody has traveled since this is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reached: Option<SavedReached>,
    /// Absent if the city has no deadlines for permits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadlines: Option<SavedDeadlines>,
    /// Absent if families get nothing for their children.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family_allowance: Option<SavedFamilyAllowance>,
    /// Absent if the ground water is full and nobody pumps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groundwater: Option<SavedGroundwater>,
    /// Absent if the city has no ramps and lifts and builds none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_free: Option<SavedStepFree>,
    /// Absent if there are no groups of neighbors and the city helps none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community: Option<SavedCommunity>,
    /// Absent if nobody has a family doctor and the city pays none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family_doctors: Option<SavedFamilyDoctors>,
    /// Absent if the city has no network for fast internet and builds none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internet: Option<SavedInternet>,
    /// Absent if the city licenses no taxis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taxis: Option<SavedTaxis>,
    /// Absent if nobody was ever paid to clean the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground_cleaning: Option<SavedGroundCleaning>,
    /// Absent if the city never sold what its college found out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub research_licences: Option<SavedResearchLicences>,
    /// Absent if there never were any tunnels for crews.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tunnels: Option<SavedServiceTunnels>,
    /// Absent if nobody cuts wood and all has grown back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub woods: Option<SavedWoods>,
    /// Absent if farmers lease no land and the soil is as good as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<SavedFields>,
    /// Absent if the city does not help with debts and owes nothing for that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_advice: Option<SavedDebtAdvice>,
    /// Absent if the city has no rule on debt and never gave one up, or lenders forgot that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_rule: Option<SavedDebtRule>,
    /// Absent if the city runs no campaign for districts with a bad name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_campaign: Option<SavedImageCampaign>,
    /// Absent if the city adds nothing to the wages of apprentices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apprentice_wages: Option<SavedApprenticeWages>,
    /// Absent if nobody pays a tax on wages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wage_tax: Option<SavedWageTax>,
    /// Absent if the city vouches for no loans and never paid for any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loan_guarantees: Option<SavedLoanGuarantees>,
    /// Absent if there is no agreement with other towns and none of their crews is here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_aid: Option<SavedFireAid>,
    /// Absent if there is no tax on cars and all is handed over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub car_tax: Option<SavedCarTax>,
    /// Absent if the city has no radio station.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city_radio: Option<SavedCityRadio>,
    /// Absent if the city offers none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub park_programs: Option<SavedParkPrograms>,
    /// Absent if the city warns nobody and nobody remembers a drill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warnings: Option<SavedWarnings>,
    /// Absent if all cars burn fuel and the city pays for no charging points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electric_cars: Option<SavedElectricCars>,
    /// Absent if voters wait for nothing that the mayor promised.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promise: Option<SavedPromise>,
    /// What is in the air. Absent if all of it is clean.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<SavedAir>,
    /// Where sewage made the ground dirty. Absent if all of it is clean.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soil: Option<SavedSoil>,
    /// Absent if there are no trees along streets and the city plants none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street_trees: Option<SavedStreetTrees>,
    /// Absent if the city renews nothing by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renewal_budget: Option<SavedRenewalBudget>,
    /// Absent if the city sets no money aside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reserve_fund: Option<SavedReserveFund>,
    /// Until when shops and bars may be open. Absent if it is as usual.
    #[serde(default, skip_serializing_if = "OpeningHours::is_usual")]
    pub opening_hours: OpeningHours,
    /// The tick in which the mayor let a board set the prices of water and sewage. Absent
    /// if the mayor sets them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utility_board: Option<u64>,
    /// What households with low incomes pay for water and sewage. Absent if it is as much as
    /// others pay.
    #[serde(default, skip_serializing_if = "SocialTariff::is_full")]
    pub social_tariff: SocialTariff,
    /// Absent as long as all rules are as in a new city.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reversals: Option<SavedReversals>,
    /// Absent as long as factories pay nothing for dirty air.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emission_tax: Option<SavedEmissionTax>,
    /// Absent as long as the city pays nothing to firms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subsidies: Option<SavedSubsidies>,
    /// Absent before the first month with pupils ends, and without free meals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attendance: Option<SavedAttendance>,
    /// Absent as long as everyone who is caught gets away with a warning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justice: Option<SavedJustice>,
    /// Absent before the first month ends, and without check-ups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long_illness: Option<SavedLongIllness>,
    /// Absent if nobody is ill or immune, and nobody is vaccinated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flu: Option<SavedFlu>,
    /// Absent if no goal is reached or under way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goals: Option<SavedGoals>,
    /// Absent without an offer, a grant, a debt for one or a past one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grants: Option<SavedGrants>,
    /// Absent if nobody asks for anything or remembers a petition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub petitions: Option<SavedPetitions>,
    /// Absent if nobody is angry, marches or remembers a march.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protests: Option<SavedProtests>,
    /// Absent if no disaster hurt anybody or started a fire yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casualties: Option<SavedCasualties>,
    /// Absent if there never was fraud or anybody who looked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oversight: Option<SavedOversight>,
    /// Absent if there never were inspectors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspections: Option<SavedInspections>,
    /// Absent if there never was one and none is planned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub festivals: Option<SavedFestivals>,
    /// Absent if there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stadium: Option<SavedStadium>,
    /// Absent if there never was a college.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub training: Option<SavedTraining>,
    /// Absent if nobody drove yet and there is no policy about emissions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carbon: Option<SavedCarbon>,
    /// Absent if there never were any barriers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flood_barriers: Option<SavedFloodBarriers>,
    /// Absent if there never was any insurance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flood_insurance: Option<SavedFloodInsurance>,
    /// Absent if no flood left anything and the city plans nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconstruction: Option<SavedReconstruction>,
    /// Absent if owners cannot evict anyone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evictions: Option<SavedEvictions>,
    /// The last years, the oldest first. Absent before the first ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wealth: Vec<SavedWealthYear>,
    /// Absent before the first household moved to another income group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobility: Option<SavedMobility>,
    /// Absent if firms pay no tax on profits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profit_tax: Option<SavedProfitTax>,
    /// Absent if the city does not help with rents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rent_assistance: Option<SavedRentAssistance>,
    /// Absent if owners can ask for what the market pays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rent_limit: Option<SavedRentLimit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rent_covenants: Vec<SavedRentCovenant>,
    /// Absent if no building is protected and the city owes nothing for that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heritage: Option<SavedHeritage>,
    /// Absent if the city paid all of its last bills, owes the region nothing and always paid
    /// its bonds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rescue: Option<SavedRescue>,
    /// Absent if there was no newspaper yet and the city does not publish its books.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<SavedPress>,
    /// Absent if the city has no homes and no rent is on its way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_homes: Option<SavedPublicHomes>,
    /// Absent if there are no libraries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub libraries: Option<Vec<SavedLibrary>>,
    /// Absent if there are no heating plants and no cold buildings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heating: Option<SavedHeating>,
    /// Absent if there are no shelters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelters: Option<Vec<SavedShelter>>,
    /// Absent if players drew no areas with rules of their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<SavedArea>,
    /// Absent if the city has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<ModFile>,
    /// Absent if there are no cemeteries and nobody died in the last month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funerals: Option<SavedFunerals>,
    /// Absent until schools are measured for the first time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub school_runs: Option<Vec<SavedSchoolRun>>,
    /// Absent in saves from before homes kept their prices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_prices: Option<SavedHomePrices>,
    /// Absent if all power stations and water plants are as good as new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utility_condition: Option<Vec<SavedUtilityCondition>>,
    /// Absent if there never was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elections: Option<Vec<SavedElection>>,
    /// Adoption tick of the prospective two-term charter. Absent under the original rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charter_adopted: Option<u64>,
    /// Absent unless the mayor campaigns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<SavedCampaign>,
    /// Absent unless somebody stands against the mayor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent: Option<SavedOpponent>,
    /// Absent unless an opponent won the last election.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub council_leader: Option<SavedOpponent>,
    /// Absent when the council has not held a bond motion in this term.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub council_bond_vote: Option<SavedCouncilBondVote>,
    /// Absent unless the mayor asked voters since the last election.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referendums: Option<Vec<SavedReferendum>>,
    #[serde(default)]
    pub water_supply: Option<Levels<StoredWater>>,
    #[serde(default)]
    pub wastewater: Option<Levels<QueuedSewage>>,
    #[serde(default)]
    pub isolated_alternate_power_plant_ids: Option<Vec<String>>,
    pub services: ServicesProjection,
    pub service_cached: ServiceCache,
    #[serde(default)]
    pub civic_institutions: Option<SavedUpkeep>,
    #[serde(default)]
    pub civic_resident_staff: Option<Vec<SavedResidentStaff>>,
    pub economy_domain: SavedEconomy,
    #[serde(default)]
    pub firm_accounts: Option<SavedAccounts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unemployment_duration: Option<SavedUnemployment>,
    pub trip_generation: SavedTripGeneration,
    #[serde(default)]
    pub crossings: Option<Vec<SavedCrossing>>,
    pub transit: TransitProjection,
    #[serde(default)]
    pub transit_fleet: Option<SavedFleet>,
    #[serde(rename = "zoningV2")]
    pub zoning_v2: ParcelZoning,
    #[serde(rename = "buildingsV2")]
    pub buildings_v2: Vec<Building>,
    pub property_market: SavedLandMarket,
    #[serde(default)]
    pub real_estate: Option<SavedPropertyLedger>,
    #[serde(default)]
    pub property_markets: Option<SavedHomeMarket>,
    #[serde(default)]
    pub mortgages: Option<SavedMortgages>,
    #[serde(default)]
    pub development_finance: Option<SavedConstructionFinance>,
    #[serde(default)]
    pub planning: Option<SavedPlanning>,
    #[serde(default)]
    pub redevelopment_safeguards: Option<SavedDisplacements>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Cells<T> {
    pub cells: Vec<T>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Items<T> {
    pub items: Vec<T>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServicesProjection {
    pub facilities: Vec<SavedService>,
    pub funding: ByDepartment,
    #[serde(default)]
    pub fiscal_payment_ratio: Option<f64>,
    pub next_facility_id: u64,
    pub jobs: Vec<SavedCall>,
    pub next_job_id: u64,
    pub vehicles: Vec<SavedResponder>,
    pub incidents: Vec<SavedEmergency>,
    pub incident_outcomes: Vec<SavedEnding>,
    pub incident_rng_state: u32,
    pub next_incident_id: u64,
    pub waste: SavedCollection,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFacilities {
    pub facilities: Vec<SavedUtility>,
    pub next_id: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Levels<T> {
    pub facilities: Vec<T>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredWater {
    pub facility_id: String,
    pub storage_units: u64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedSewage {
    pub facility_id: String,
    pub pending_units: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct TransitProjection {
    pub network: SavedLines,
    pub mobility: MobilityProjection,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct MobilityProjection {
    pub passengers: SavedPassengers,
    pub vehicles: SavedTransitVehicles,
    pub operations: SavedLedgers,
    #[serde(flatten)]
    pub choices: SavedChoices,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParcelZoning {
    pub parcel_assignments: Vec<SavedParcelRules>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transportation {
    pub intersections: SavedJunctions,
    pub dynamic_routing: SavedRouting,
    pub incidents: SavedObstructions,
    pub parking: SavedParking,
    /// Absent if there never were any.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub tolls: Option<SavedTolls>,
}

/// How long streets took when the game last looked.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRouting {
    /// Rises whenever something here changes.
    pub cost_epoch: u64,
    pub state: SavedStreetTimes,
}

/// Each by carriageway, in ticks. The names are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStreetTimes {
    /// Without traffic.
    pub travel_time_ticks_by_carriageway: BTreeMap<String, f64>,
    pub congestion_penalty_ticks_by_carriageway: BTreeMap<String, f64>,
    pub incident_penalty_ticks_by_carriageway: BTreeMap<String, f64>,
    pub blocked_carriageway_ids: Vec<String>,
    pub blocked_movement_ids: Vec<String>,
}

/// Those who wait at a junction and come from one street.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OldApproach {
    pub incoming_edge_id: String,
    pub entries: Vec<OldQueued>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OldQueued {
    pub vehicle_id: String,
    pub traveler_weight: f64,
    pub queued_tick: u64,
    #[serde(default)]
    pub priority: SavedPriority,
    /// Whether it may go on now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub released: bool,
}

/// Zoning rules of a parcel's own.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedParcelRules {
    pub parcel_id: String,
    pub district_id: String,
    pub overlay_ids: Vec<String>,
}

/// What the city earned and paid in the last round.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedBudget {
    pub last_settlement: Settlement,
}

/// Coordinates are not checked against the map here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedZonedCell {
    pub x: f64,
    pub y: f64,
    pub zone: SavedZoneKind,
    /// Whether apartments can be built in a zone for homes, or homes above shops in a zone
    /// for those. Never for factories.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_dense: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedZoneKind {
    Residential,
    Commercial,
    Industrial,
}

/// Coordinates are not checked against the map here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedUtility {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: SavedUtilityKind,
    pub x: f64,
    pub y: f64,
    /// Absent for gas, and for what is no power station.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SavedSource>,
    /// How much power a battery at a wind park or solar park has stored. Absent without
    /// one. The number is not checked here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery: Option<f64>,
}

/// What a power station runs on.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedSource {
    Gas,
    Wind,
    Sun,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedUtilityKind {
    Power,
    Water,
    Landfill,
}

/// What a water plant has stored or waiting.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLevel {
    pub facility_id: String,
    pub units: u64,
}

/// The names, isolation and levels are not checked here.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedUtilities {
    pub facilities: Vec<SavedUtility>,
    pub next_id: u64,
    /// Power stations that keep their spare power.
    pub isolated_plants: Vec<String>,
    /// Absent from saves older than V26, where plants start full.
    pub stored_water: Option<Vec<SavedLevel>>,
    /// Absent from saves older than V27, where nothing is waiting.
    pub queued_sewage: Option<Vec<SavedLevel>>,
    /// Those that are missing are as good as new.
    pub condition: Vec<SavedUtilityCondition>,
}

/// Coordinates are not checked against the map here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedService {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: SavedServiceKind,
    pub department: SavedDepartment,
    pub x: f64,
    pub y: f64,
    /// How many vehicles it has, if that is not the usual number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vehicles: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedServiceKind {
    FireStation,
    PoliceStation,
    Clinic,
    Hospital,
    ElementarySchool,
    HighSchool,
    Landfill,
    RecyclingCenter,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedDepartment {
    Fire,
    Police,
    Healthcare,
    Education,
    Garbage,
}

/// A number for each department. The game has a default for missing ones.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ByDepartment {
    pub fire: Option<f64>,
    pub police: Option<f64>,
    pub healthcare: Option<f64>,
    pub education: Option<f64>,
    pub garbage: Option<f64>,
}

/// The names, and what refers to them, are not checked here.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedServices {
    pub facilities: Vec<SavedService>,
    /// In percent of the normal budget.
    pub funding: ByDepartment,
    pub fiscal_payment_ratio: Option<f64>,
    pub next_id: u64,
    /// Absent from saves older than V11, where everything is new and fully
    /// staffed.
    pub upkeep: Option<SavedUpkeep>,
    /// Absent from saves older than V29, where all staff commutes.
    pub resident_staff: Option<Vec<SavedResidentStaff>>,
}

/// A save's `civicInstitutions`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedUpkeep {
    /// -1 before the first shift.
    pub last_shift_tick: i64,
    /// A facility without an entry has just opened.
    pub facilities: Vec<SavedStaffing>,
    /// Absent from the first V11 saves, as is `waste`.
    #[serde(default)]
    pub healthcare: Option<SavedPatients>,
    #[serde(default)]
    pub waste: Option<SavedWaste>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStaffing {
    pub facility_id: String,
    pub staff: u64,
    pub condition: f64,
    pub fleet_condition: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedResidentStaff {
    pub facility_id: String,
    pub residents: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPatients {
    pub stays: Vec<SavedStay>,
    pub waiting: Vec<SavedWaiting>,
    pub admitted: u64,
    pub turned_away: u64,
    pub recent_wait_ticks: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStay {
    pub facility_id: String,
    pub patients: u64,
    pub release_tick: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWaiting {
    pub facility_id: String,
    pub patients: u64,
    pub arrived_tick: u64,
    pub stay_ticks: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedWaste {
    pub facilities: Vec<SavedWasteSite>,
    pub recycled: f64,
    pub landfilled: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWasteSite {
    pub facility_id: String,
    pub intake: f64,
    pub residue: f64,
    pub landfill_used: f64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCache {
    pub demand: ServiceDemand,
    pub access_by_building: BTreeMap<String, SavedAccess>,
    pub neighborhood: Neighborhoods,
    pub education: Schooling,
    /// In the last ten ticks.
    pub last_generated_waste: f64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct TaxProjection {
    pub rates: ByZone,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct GarbageProjection {
    pub backlog: Vec<(String, f64)>,
}

/// Results that the game goes on to use after it loads a save.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedProjection {
    pub employment: Employment,
    pub utilities: CachedUtilities,
    pub garbage: WasteBalance,
    pub demand: ByZone,
    pub tax_revenue: SavedRevenue,
    pub economy: Settlement,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedUtilities {
    pub power: SupplyTotals,
    pub water: SupplyTotals,
    /// By name.
    pub per_building: BTreeMap<String, Supplied>,
}

/// Power or water in the whole city.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplyTotals {
    pub production: f64,
    pub demand: f64,
    pub served: f64,
    pub unserved: f64,
    /// The share of the demand that is served.
    pub service_ratio: f64,
}

/// Which parts of its demand a building gets.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Supplied {
    pub power: f64,
    pub water: f64,
}

impl Supplied {
    /// The share of what it lacks more.
    pub fn least(&self) -> f64 {
        f64::min(self.power, self.water)
    }
}

/// One value for the buildings of each zone.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ByZone {
    pub residential: f64,
    pub commercial: f64,
    pub industrial: f64,
}

/// Taxes from the buildings of each zone.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedRevenue {
    pub residential: f64,
    pub commercial: f64,
    pub industrial: f64,
    pub total: f64,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedBond {
    pub number: u32,
    pub principal: f64,
    pub balance: f64,
    pub rate: f64,
    pub months: u32,
    pub months_left: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedPark {
    pub x: f64,
    pub y: f64,
    pub kind: SavedParkKind,
    /// From 0 to 1. Absent if it is like new.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub wear: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SavedParkKind {
    PocketPark,
    Playground,
    SportsCourt,
}

/// What the city earned and paid in a round.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settlement {
    pub tax_revenue: f64,
    /// Of utilities, services, transit, parks and the climate charge together.
    pub facility_operating_cost: f64,
    pub utility_operating_cost: f64,
    pub service_operating_cost: f64,
    pub transit_operating_cost: f64,
    /// Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub park_operating_cost: f64,
    pub transit_fare_revenue: f64,
    /// Absent if there was none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub toll_revenue: f64,
    /// Absent if there was none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub water_revenue: f64,
    /// Absent if there was none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub sewage_revenue: f64,
    /// Absent if there was none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub room_tax_revenue: f64,
    /// Absent if there was none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub profit_tax_revenue: f64,
    /// Rents of homes that the city owns. Absent if there were none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub public_rent_revenue: f64,
    /// What the region paid for low emissions. Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub climate_revenue: f64,
    /// Fines of owners who did not repair their buildings. Absent if there were none.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub fine_revenue: f64,
    /// What factories paid for dirty air. Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub emission_revenue: f64,
    /// What the region paid for power. Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub power_revenue: f64,
    /// What people paid for cars. Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub car_tax_revenue: f64,
    /// What people paid from their wages. Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub wage_tax_revenue: f64,
    /// Pensions that the budget paid and what it set aside for them, a part of the
    /// operating cost. Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub pension_cost: f64,
    /// By how much a promise of pensions made the operating cost lower. Absent if it was
    /// nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub saved_wages: f64,
    /// What an official took, a part of the operating cost. Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub unexplained_cost: f64,
    /// What the city paid the region for high emissions, a part of the operating cost.
    /// Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub climate_charge: f64,
    pub paid_operating_cost: f64,
    pub unpaid_operating_cost: f64,
    /// What was due on bonds. Absent if it was nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub debt_service_cost: f64,
    /// Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub unpaid_debt_service: f64,
    pub net_recurring_balance: f64,
    pub cash_balance: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasteBalance {
    pub generated: f64,
    pub processed: f64,
    pub backlog: f64,
    pub service_ratio: f64,
}

/// What the city asks of builders. The ranges are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPolicy {
    /// 0 or 1.
    pub density_bonus: f64,
    pub affordable_housing_share: f64,
    pub development_fee_rate: f64,
    pub permitting_cost_reduction: f64,
    pub redevelopment_affordable_floor: f64,
    pub lower_income_relocation_protection: f64,
}

/// Someone who builds, and what they put up with.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDeveloper {
    pub id: String,
    pub available_capital: f64,
    /// In buildings that are not finished and full yet.
    pub committed_capital: f64,
    /// The least return on the costs of a project.
    pub hurdle_rate: f64,
    /// The largest share of the costs to borrow.
    pub max_leverage: f64,
    /// Interest on top of the usual rate.
    pub financing_spread: f64,
    pub risk_tolerance: f64,
    pub max_concurrent_projects: f64,
    pub minimum_project_cost: f64,
    /// Added to the score of a bid.
    pub preferences: ByZone,
}

/// What a developer has put into a building.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCommitment {
    pub award_id: String,
    pub building_id: String,
    pub lot_id: String,
    pub definition_id: String,
    pub developer_id: String,
    pub equity: f64,
    pub award_tick: u64,
    pub completion_tick: u64,
    /// When the developer gets the money back.
    pub release_tick: u64,
    pub expected_return: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedDevelopmentMarket {
    pub developers: Vec<SavedDeveloper>,
    pub commitments: Vec<SavedCommitment>,
}

/// How good services are for homes and for shops, from 0 to 1.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedServiceQuality {
    #[serde(rename = "citywideServiceQuality")]
    pub homes: f64,
    #[serde(rename = "commercialServiceQuality")]
    pub shops: f64,
}

/// The city's budget, and what the last round found.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedFinances {
    pub tax_rates: ByZone,
    pub policy: Option<SavedPolicy>,
    pub revenue: SavedRevenue,
    pub settlement: Settlement,
    pub demand: ByZone,
    pub waste: WasteBalance,
    /// Waste at buildings that no service collects, by name.
    pub waiting_waste: Vec<(String, f64)>,
    pub service_quality: SavedServiceQuality,
    /// Differs from `settlement` before the first round.
    pub last_settlement: Settlement,
}

/// What schools did in the last round.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schooling {
    #[serde(rename = "eligibleStudents")]
    pub pupils: f64,
    #[serde(rename = "reachableStudents")]
    pub reachable: f64,
    #[serde(rename = "enrolledStudents")]
    pub enrolled: f64,
    pub effective_seats: f64,
    #[serde(rename = "overcrowdedStudents")]
    pub without_seat: f64,
    #[serde(rename = "averageSchoolAccessTicks")]
    pub average_ticks: f64,
    /// From 0 to 1.
    #[serde(rename = "educationServiceRatio")]
    pub quality: f64,
}

/// How good services make each building's neighborhood, by its name.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Neighborhoods {
    pub per_building: BTreeMap<String, SavedQuality>,
    #[serde(flatten)]
    pub average: SavedServiceQuality,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedQuality {
    /// The same name again.
    pub building_id: String,
    #[serde(flatten)]
    pub quality: Quality,
}

/// How good services make a neighborhood. All values go from 0 to 1.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub fire_safety: f64,
    pub police_safety: f64,
    pub healthcare_access: f64,
    pub education_access: f64,
    pub garbage_cleanliness: f64,
    #[serde(rename = "combinedServiceQuality")]
    pub combined: f64,
    pub primary_issue: Issue,
}

/// The department that a neighborhood misses most.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Issue {
    None,
    Fire,
    Police,
    Healthcare,
    Education,
    Garbage,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceDemand {
    pub eligible_students: f64,
    pub per_building: BTreeMap<String, SavedNeeds>,
}

/// What a building needs from each department.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedNeeds {
    pub fire: f64,
    pub police: f64,
    pub healthcare: f64,
    pub education_students: f64,
    pub garbage: f64,
}

/// How well each department serves a building. Older saves can lack some.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct SavedAccess {
    pub fire: Option<f64>,
    pub police: Option<f64>,
    pub healthcare: Option<f64>,
    pub education: Option<f64>,
    pub garbage: Option<f64>,
}

/// Calls, the vehicles that answer them, and waste at buildings. The names are not
/// checked here.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFieldServices {
    pub jobs: Vec<SavedCall>,
    pub next_job_id: u64,
    pub vehicles: Vec<SavedResponder>,
    pub incidents: Vec<SavedEmergency>,
    pub incident_outcomes: Vec<SavedEnding>,
    pub incident_rng_state: u32,
    pub next_incident_id: u64,
    pub waste: SavedCollection,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCall {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: SavedCallKind,
    pub department: SavedDepartment,
    pub target_building_id: String,
    pub created_tick: u64,
    pub severity: f64,
    pub status: SavedCallStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_facility_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_vehicle_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_start_tick: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrival_tick: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_tick: Option<u64>,
    pub accumulated_delay_ticks: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roadway_target: Option<SavedCrashSite>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedCallKind {
    FireResponse,
    PoliceResponse,
    MedicalResponse,
    GarbageCollection,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedCallStatus {
    Waiting,
    Assigned,
    Responding,
    Servicing,
    Returning,
    Completed,
    Failed,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCrashSite {
    pub crash_id: String,
    pub segment_id: String,
    pub anchor_node_id: String,
    pub lane_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedResponder {
    pub id: String,
    pub facility_id: String,
    pub department: SavedDepartment,
    pub vehicle_type: SavedResponderKind,
    pub current_job_id: Option<String>,
    pub edge_ids: Vec<String>,
    pub return_edge_ids: Vec<String>,
    pub current_edge_index: usize,
    pub edge_progress_ticks: f64,
    pub current_speed: f64,
    pub state: SavedDuty,
    pub accumulated_delay_ticks: u64,
    pub current_node_id: Option<String>,
    pub destination_node_id: Option<String>,
    pub home_node_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued_node_id: Option<String>,
    pub service_remaining_ticks: i64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedResponderKind {
    FireEngine,
    PatrolCar,
    Ambulance,
    GarbageTruck,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedDuty {
    Idle,
    Outbound,
    Servicing,
    Returning,
    Recovering,
    Unavailable,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedEmergency {
    pub id: String,
    pub kind: SavedEmergencyKind,
    pub target_building_id: String,
    pub created_tick: u64,
    pub severity: f64,
    pub intensity: f64,
    pub damage: f64,
    pub status: SavedEmergencyStatus,
    pub service_job_id: String,
    pub spread_triggered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roadway_target: Option<SavedCrashSite>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum SavedEmergencyKind {
    Fire,
    Police,
    Medical,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedEmergencyStatus {
    Active,
    Resolved,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedEnding {
    pub kind: SavedEmergencyKind,
    pub success: bool,
    pub response_ticks: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCollection {
    pub buildings: Vec<SavedBuildingWaste>,
    pub processing_queue: f64,
    pub processed_total: f64,
    /// Calls and what their trucks carry.
    pub job_cargo: Vec<(String, f64)>,
    /// Buildings and the calls for them.
    #[serde(default)]
    pub job_assignments: Vec<(String, String)>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedBuildingWaste {
    pub building_id: String,
    pub current_collectible_waste: f64,
    pub waste_generation_rate: f64,
    pub last_collection_tick: u64,
    pub missed_collection_count: u64,
}

/// A save's `traffic`: cars and how the last trips ended.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTraffic {
    pub vehicles: Vec<SavedVehicle>,
    pub outcomes: Vec<SavedOutcome>,
    pub next_vehicle_id: u64,
    /// The game rounds these down and does not go below zero.
    pub completed_trips: f64,
    pub failed_trips: f64,
    pub congestion_epoch: f64,
}

/// The names of streets are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedVehicle {
    pub id: String,
    pub trip_id: String,
    pub purpose: SavedPurpose,
    pub traveler_weight: f64,
    pub origin_building_id: String,
    pub destination_building_id: String,
    pub edge_ids: Vec<String>,
    pub current_edge_index: usize,
    pub edge_progress_ticks: f64,
    pub departure_tick: u64,
    pub accumulated_delay_ticks: u64,
    pub free_flow_ticks: f64,
    pub status: SavedVehicleStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued_node_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedVehicleStatus {
    Moving,
    Queued,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedPurpose {
    Commute,
    Shopping,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedOutcome {
    pub trip_id: String,
    pub purpose: SavedPurpose,
    pub traveler_weight: f64,
    pub success: bool,
    pub free_flow_ticks: f64,
    pub actual_travel_ticks: f64,
}

/// A save's `transportation3R.intersections`. The names are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedJunctions {
    /// Without roundabouts.
    pub controls: Vec<SavedJunctionControl>,
    /// The names of the junctions with a roundabout. Absent if there are none.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub roundabouts: Option<Vec<String>>,
    /// Absent if all are as usual.
    #[serde(
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub signal_timings: Option<Vec<SavedJunctionTiming>>,
    pub queues: Vec<SavedQueue>,
    pub pending_released: Vec<SavedReleases>,
    pub service_credits: Vec<SavedCredit>,
    pub last_stepped_ticks: Vec<SavedStep>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedJunctionControl {
    pub junction_id: String,
    pub control_type: SavedControl,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedControl {
    Stop,
    Signal,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedJunctionTiming {
    pub junction_id: String,
    pub timing: SavedSignalTiming,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSignalTiming {
    pub cycle_ticks: u64,
    pub horizontal_through_ticks: u64,
    pub horizontal_left_ticks: u64,
    pub vertical_through_ticks: u64,
    pub vertical_left_ticks: u64,
    pub phase_offset_ticks: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedQueue {
    pub movement_id: String,
    pub entries: Vec<SavedQueued>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedQueued {
    pub vehicle_id: String,
    pub traveler_weight: f64,
    pub queued_tick: u64,
    #[serde(default)]
    pub priority: SavedPriority,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedPriority {
    #[default]
    Normal,
    Emergency,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReleases {
    pub junction_id: String,
    pub releases: Vec<SavedRelease>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRelease {
    pub vehicle_id: String,
    pub movement_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCredit {
    pub movement_id: String,
    pub credit: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStep {
    pub junction_id: String,
    pub tick: u64,
}

/// For a field that may be absent, but not null.
pub(crate) fn not_null<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

/// Loading checks that the balance is not negative.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedTreasury {
    pub balance: f64,
    /// Oldest first.
    pub transactions: Vec<SavedPosting>,
    #[serde(
        rename = "roadAppropriation",
        default,
        deserialize_with = "not_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub road_appropriation: Option<SavedRoadAppropriation>,
}

/// The city's accounting calendar, in simulation ticks.
pub const MUNICIPAL_MONTH_TICKS: u64 = 50;
/// Largest monthly construction appropriation, in whole cents.
pub const MAX_ROAD_APPROPRIATION_CENTS: u64 = 10_000_000_000;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedRoadAppropriation {
    pub limit_cents: u64,
    pub spent_cents: u64,
    /// The zero-based accounting month in which this much was spent.
    pub period: u64,
}

impl SavedRoadAppropriation {
    pub fn is_valid_at(self, tick: u64) -> bool {
        self.limit_cents <= MAX_ROAD_APPROPRIATION_CENTS
            && self.spent_cents <= self.limit_cents
            && self.period <= tick / MUNICIPAL_MONTH_TICKS
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPosting {
    pub amount: f64,
    pub reason: String,
    pub balance_after: f64,
}

/// Coordinates are not checked against the map here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedRoads {
    #[serde(deserialize_with = "road_revision")]
    pub revision: u64,
    pub cells: Vec<SavedRoad>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedRoad {
    pub x: f64,
    pub y: f64,
    #[serde(rename = "type")]
    pub kind: SavedRoadKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedRoadKind {
    Local,
    Collector,
    Arterial,
}

/// The game rounds down and does not go below zero.
fn road_revision<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    let revision = f64::deserialize(deserializer)?.floor().max(0.0);
    if revision > MAX_SAFE_INTEGER {
        return Err(serde::de::Error::custom("roads.revision is too large"));
    }
    Ok(revision as u64)
}

/// What reshaping the ground needs beyond the ground itself.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedEarthworks {
    /// Number of edits so far.
    pub revision: u64,
    /// Where building is allowed once the ground is dry and level enough.
    pub buildable_permissions: Vec<bool>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SaveClock {
    pub tick: u64,
    /// How fast the game runs. Zero if it is paused.
    pub speed: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedCity {
    pub land: ImportedLand,
    pub treasury: SavedTreasury,
    pub roads: SavedRoads,
    /// Names of turns, not checked against the roads here.
    pub private_car_left_turn_bans: Vec<String>,
    pub zones: Vec<SavedZonedCell>,
    pub lot_buildings: Vec<SavedLotBuilding>,
    pub building_identity: Option<SavedBuildingIdentity>,
    pub buildings: Vec<Building>,
    pub utilities: SavedUtilities,
    pub parks: Vec<SavedPark>,
    pub hotels: Option<SavedHotels>,
    pub bonds: Vec<SavedBond>,
    pub elections: Vec<SavedElection>,
    pub charter_adopted: Option<u64>,
    pub campaign: Option<SavedCampaign>,
    pub opponent: Option<SavedOpponent>,
    pub council_leader: Option<SavedOpponent>,
    pub council_bond_vote: Option<SavedCouncilBondVote>,
    pub referendums: Vec<SavedReferendum>,
    pub water_charges: Option<SavedWaterCharges>,
    pub sewage_charges: Option<SavedSewageCharges>,
    pub cooling_centers: Option<SavedCoolingCenters>,
    pub difficulty: Difficulty,
    pub next_difficulty: Option<Difficulty>,
    pub water_reuse: bool,
    pub is_saving_water: bool,
    pub has_factory_filters: bool,
    pub minimum_wage: Option<MinimumWage>,
    pub storm_crews: Option<SavedStormCrews>,
    pub flu: Option<SavedFlu>,
    pub reputations: Option<SavedReputations>,
    pub pensions: Option<SavedPensions>,
    pub specialties: Option<SavedSpecialties>,
    pub appeals: Option<SavedAppeals>,
    pub leaving: Option<SavedLeaving>,
    pub counselors: Option<SavedCounselors>,
    pub chronicle: Option<SavedChronicle>,
    pub hearings: Option<SavedHearings>,
    pub research: Option<SavedResearch>,
    pub winter_market: bool,
    pub park_lights: bool,
    pub culture: Option<SavedCulture>,
    pub credit_history: Option<SavedCreditHistory>,
    pub advertising: Option<SavedAdvertising>,
    pub nearness: Option<SavedNearness>,
    pub reached: Option<SavedReached>,
    pub deadlines: Option<SavedDeadlines>,
    pub family_allowance: Option<SavedFamilyAllowance>,
    pub groundwater: Option<SavedGroundwater>,
    pub step_free: Option<SavedStepFree>,
    pub community: Option<SavedCommunity>,
    pub family_doctors: Option<SavedFamilyDoctors>,
    pub internet: Option<SavedInternet>,
    pub taxis: Option<SavedTaxis>,
    pub ground_cleaning: Option<SavedGroundCleaning>,
    pub research_licences: Option<SavedResearchLicences>,
    pub service_tunnels: Option<SavedServiceTunnels>,
    pub woods: Option<SavedWoods>,
    pub fields: Option<SavedFields>,
    pub debt_advice: Option<SavedDebtAdvice>,
    pub debt_rule: Option<SavedDebtRule>,
    pub image_campaign: Option<SavedImageCampaign>,
    pub apprentice_wages: Option<SavedApprenticeWages>,
    pub wage_tax: Option<SavedWageTax>,
    pub loan_guarantees: Option<SavedLoanGuarantees>,
    pub fire_aid: Option<SavedFireAid>,
    pub car_tax: Option<SavedCarTax>,
    pub city_radio: Option<SavedCityRadio>,
    pub park_programs: Option<SavedParkPrograms>,
    pub warnings: Option<SavedWarnings>,
    pub electric_cars: Option<SavedElectricCars>,
    pub promise: Option<SavedPromise>,
    pub air: Option<SavedAir>,
    pub soil: Option<SavedSoil>,
    pub street_trees: Option<SavedStreetTrees>,
    pub renewal_budget: Option<SavedRenewalBudget>,
    pub reserve_fund: Option<SavedReserveFund>,
    pub opening_hours: OpeningHours,
    pub utility_board: Option<u64>,
    pub social_tariff: SocialTariff,
    pub reversals: Option<SavedReversals>,
    pub emission_tax: Option<SavedEmissionTax>,
    pub subsidies: Option<SavedSubsidies>,
    pub attendance: Option<SavedAttendance>,
    pub justice: Option<SavedJustice>,
    pub long_illness: Option<SavedLongIllness>,
    pub goals: Option<SavedGoals>,
    pub grants: Option<SavedGrants>,
    pub petitions: Option<SavedPetitions>,
    pub protests: Option<SavedProtests>,
    pub casualties: Option<SavedCasualties>,
    pub inspections: Option<SavedInspections>,
    pub oversight: Option<SavedOversight>,
    pub festivals: Option<SavedFestivals>,
    pub stadium: Option<SavedStadium>,
    pub training: Option<SavedTraining>,
    pub carbon: Option<SavedCarbon>,
    pub flood_barriers: Option<SavedFloodBarriers>,
    pub flood_insurance: Option<SavedFloodInsurance>,
    pub reconstruction: Option<SavedReconstruction>,
    pub evictions: Option<SavedEvictions>,
    pub wealth: Vec<SavedWealthYear>,
    pub mobility: Option<SavedMobility>,
    pub profit_tax: Option<SavedProfitTax>,
    pub rent_assistance: Option<SavedRentAssistance>,
    pub rent_limit: Option<SavedRentLimit>,
    pub rent_covenants: Vec<SavedRentCovenant>,
    pub heritage: Option<SavedHeritage>,
    pub rescue: Option<SavedRescue>,
    pub press: Option<SavedPress>,
    pub public_homes: Option<SavedPublicHomes>,
    pub libraries: Vec<SavedLibrary>,
    pub heating: Option<SavedHeating>,
    pub shelters: Vec<SavedShelter>,
    pub areas: Vec<SavedArea>,
    pub mods: Vec<ModFile>,
    pub funerals: Option<SavedFunerals>,
    pub school_runs: Option<Vec<SavedSchoolRun>>,
    pub home_prices: Option<SavedHomePrices>,
    pub services: SavedServices,
    /// How well services reached buildings, by name, when that was last measured.
    /// Both by building, from when they were last measured.
    pub needs: BTreeMap<String, SavedNeeds>,
    pub access: BTreeMap<String, SavedAccess>,
    pub field_services: SavedFieldServices,
    pub junctions: SavedJunctions,
    /// Who waits at junctions in a save from before V10, by the name of the junction. Which
    /// way they go is only in their trips.
    pub old_queues: BTreeMap<String, Vec<OldApproach>>,
    pub obstructions: SavedObstructions,
    /// Saves before V28 have none.
    pub wear: Option<Vec<SavedWear>>,
    pub parking: SavedParking,
    /// Absent if there never were any.
    pub tolls: Option<SavedTolls>,
    pub traffic: SavedTraffic,
    pub transit: SavedTransit,
    pub travel: SavedTravel,
    /// Parcels with zoning rules of their own.
    pub parcel_rules: Vec<SavedParcelRules>,
    pub people: SavedPeople,
    pub businesses: SavedBusinesses,
    pub finances: SavedFinances,
    /// Saves before V7 have none.
    pub developers: Option<SavedDevelopmentMarket>,
    pub property: SavedProperty,
    /// How it was in the last round.
    pub schooling: Schooling,
    /// How good services made neighborhoods then, by building.
    pub quality: BTreeMap<String, SavedQuality>,
    /// How much waste there was then.
    pub generated_waste: f64,
    pub supply: CachedUtilities,
    pub routing: SavedRouting,
    /// What the game itself draws chances from. No system uses it yet.
    pub rng_state: u32,
    pub seed: i64,
    pub speed: f64,
}

/// Firms and those who work for them. Older saves lack some of it.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedBusinesses {
    pub economy: SavedEconomy,
    pub accounts: Option<SavedAccounts>,
}

/// Residents, and where and how they live.
#[derive(Clone, Debug, PartialEq)]
pub enum SavedPeople {
    Persons(SavedResidents),
    /// Saves from before format 2 only know how many there are.
    Counts(SavedCounts),
}

/// How many residents there are, and where and how they live. Older saves lack some of it.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedCounts {
    pub population: f64,
    pub housing: Option<SavedHousing>,
    pub households: Option<SavedHouseholds>,
    pub life_cycle: Option<SavedLifeCycle>,
    pub unemployment: Option<SavedUnemployment>,
}

/// The ground and who owns it.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedLand {
    pub marker: SaveMarker,
    pub tick: u64,
    pub mirror: P2AMirror,
    /// Absent from saves older than V31, which were never reshaped.
    pub earthworks: Option<SavedEarthworks>,
}

/// Read world, cadastre, money and roads directly from the supported city-save formats.
/// The remaining domains continue to hydrate through the game's save reader.
pub fn import_city_save_json(bytes: &[u8]) -> Result<ImportedCity, P2AError> {
    let header: SaveHeader = serde_json::from_slice(bytes).map_err(decode_error)?;
    let marker = read_marker(header)?;

    let save: SavedCity = serde_json::from_slice(bytes).map_err(decode_error)?;
    if save.economy_domain.freight_vehicles.loading_overflow != LoadingOverflow::StreetFallback
        && !matches!(marker, SaveMarker::SaveFormat(version) if version >= 2)
    {
        return Err(P2AError::Decode {
            message: "economyDomain.freightVehicles.loadingOverflow requires save format 2".into(),
        });
    }
    if save
        .appeals
        .as_ref()
        .and_then(|appeals| appeals.open)
        .is_some_and(|appeal| appeal.continued)
        && !matches!(marker, SaveMarker::SaveFormat(version) if version >= 2)
    {
        return Err(P2AError::Decode {
            message: "appeals.open.continued requires save format 2".into(),
        });
    }
    if save.council_bond_vote.is_some()
        && !matches!(marker, SaveMarker::SaveFormat(version) if version >= 2)
    {
        return Err(P2AError::Decode {
            message: "councilBondVote requires save format 2".into(),
        });
    }
    if save
        .council_bond_vote
        .is_some_and(|vote| vote.eligible > JS_MAX_SAFE_INTEGER_U64)
    {
        return Err(P2AError::Decode {
            message: "invalid councilBondVote electorate".into(),
        });
    }
    if save.clock.tick > JS_MAX_SAFE_INTEGER_U64 {
        return Err(P2AError::Decode {
            message: "clock.tick must be a safe integer".into(),
        });
    }
    if save.treasury.balance < 0.0 {
        return Err(P2AError::Decode {
            message: "treasury.balance must not be negative".into(),
        });
    }
    if let Some(cap) = save.treasury.road_appropriation
        && (!matches!(marker, SaveMarker::SaveFormat(version) if version >= FIRST_WITH_ROAD_APPROPRIATION)
            || !cap.is_valid_at(save.clock.tick))
    {
        return Err(P2AError::Decode {
            message: "invalid treasury.roadAppropriation".into(),
        });
    }
    let mirror = P2AMirror::new(save.world, save.urban_fabric)?;
    let earthworks = read_earthworks(marker, save.terrain_sculpting, &mirror)?;
    let private_car_left_turn_bans = since(
        marker,
        FIRST_WITH_TURN_BANS,
        "privateCarLeftTurnBans",
        save.private_car_left_turn_bans,
    )?
    .unwrap_or_default();
    let travel = SavedTravel {
        trip_generation: save.trip_generation,
        choices: save.transit.mobility.choices,
        crossings: since(marker, FIRST_WITH_CROSSINGS, "crossings", save.crossings)?,
    };
    let transit = SavedTransit {
        network: save.transit.network,
        passengers: save.transit.mobility.passengers,
        vehicles: save.transit.mobility.vehicles,
        operations: save.transit.mobility.operations,
        fleet: since(marker, FIRST_WITH_FLEET, "transitFleet", save.transit_fleet)?,
    };
    let stored_water = since(
        marker,
        FIRST_WITH_STORED_WATER,
        "waterSupply",
        save.water_supply,
    )?;
    let queued_sewage = since(marker, FIRST_WITH_SEWAGE, "wastewater", save.wastewater)?;
    let isolated_plants = since(
        marker,
        FIRST_WITH_ISOLATION,
        "isolatedAlternatePowerPlantIds",
        save.isolated_alternate_power_plant_ids,
    )?;
    let utilities = SavedUtilities {
        facilities: save.utilities.facilities,
        next_id: save.utilities.next_id,
        isolated_plants: isolated_plants.unwrap_or_default(),
        stored_water: stored_water.map(|levels| {
            let level = |StoredWater {
                             facility_id,
                             storage_units,
                         }| SavedLevel {
                facility_id,
                units: storage_units,
            };
            levels.facilities.into_iter().map(level).collect()
        }),
        queued_sewage: queued_sewage.map(|levels| {
            let level = |QueuedSewage {
                             facility_id,
                             pending_units,
                         }| SavedLevel {
                facility_id,
                units: pending_units,
            };
            levels.facilities.into_iter().map(level).collect()
        }),
        condition: save.utility_condition.unwrap_or_default(),
    };
    let services = SavedServices {
        facilities: save.services.facilities,
        funding: save.services.funding,
        fiscal_payment_ratio: save.services.fiscal_payment_ratio,
        next_id: save.services.next_facility_id,
        upkeep: since(
            marker,
            FIRST_WITH_UPKEEP,
            "civicInstitutions",
            save.civic_institutions,
        )?,
        resident_staff: since(
            marker,
            FIRST_WITH_RESIDENT_STAFF,
            "civicResidentStaff",
            save.civic_resident_staff,
        )?,
    };
    let mut field_services = SavedFieldServices {
        jobs: save.services.jobs,
        next_job_id: save.services.next_job_id,
        vehicles: save.services.vehicles,
        incidents: save.services.incidents,
        incident_outcomes: save.services.incident_outcomes,
        incident_rng_state: save.services.incident_rng_state,
        next_incident_id: save.services.next_incident_id,
        waste: save.services.waste,
    };
    if marker.is_before(FIRST_WITH_CRASH_SITES) {
        for call in &mut field_services.jobs {
            call.roadway_target = None;
        }
        for emergency in &mut field_services.incidents {
            emergency.roadway_target = None;
        }
    }
    let Transportation {
        intersections: junctions,
        dynamic_routing: routing,
        incidents: obstructions,
        parking,
        tolls,
    } = read_transportation(marker, save.transportation_3r)?;
    let wear = since(marker, FIRST_WITH_WEAR, "pavementWear", save.pavement_wear)?;
    let property = SavedProperty {
        land: save.property_market,
        ledger: since(marker, FIRST_WITH_LEDGER, "realEstate", save.real_estate)?,
        home_market: since(
            marker,
            FIRST_WITH_HOME_MARKET,
            "propertyMarkets",
            save.property_markets,
        )?,
        mortgages: since(marker, FIRST_WITH_MORTGAGES, "mortgages", save.mortgages)?,
        construction: since(
            marker,
            FIRST_WITH_CONSTRUCTION_LOANS,
            "developmentFinance",
            save.development_finance,
        )?,
        permits: since(marker, FIRST_WITH_PERMITS, "planning", save.planning)?,
        displacements: since(
            marker,
            FIRST_WITH_DISPLACEMENTS,
            "redevelopmentSafeguards",
            save.redevelopment_safeguards,
        )?,
        has_construction_debts: !marker.is_before(FIRST_WITH_CONSTRUCTION_DEBTS),
    };
    let counts = OldCounts {
        population: save.population,
        housing: save.housing_state,
        households: save.households,
        life_cycle: save.household_life_cycle,
        unemployment: save.unemployment_duration,
    };
    let people = read_people(marker, save.residents, counts)?;
    let businesses = SavedBusinesses {
        economy: save.economy_domain,
        accounts: since(
            marker,
            FIRST_WITH_ACCOUNTS,
            "firmAccounts",
            save.firm_accounts,
        )?,
    };
    let finances = SavedFinances {
        tax_rates: save.taxes.rates,
        policy: save.development_policy,
        revenue: save.cached.tax_revenue,
        settlement: save.cached.economy,
        demand: save.cached.demand,
        waste: save.cached.garbage,
        waiting_waste: save.garbage.backlog,
        service_quality: save.service_cached.neighborhood.average,
        last_settlement: save.economy.last_settlement,
    };
    Ok(ImportedCity {
        schooling: save.service_cached.education,
        finances,
        developers: save.development_market,
        property,
        people,
        businesses,
        land: ImportedLand {
            marker,
            tick: save.clock.tick,
            mirror,
            earthworks,
        },
        treasury: save.treasury,
        roads: save.roads,
        private_car_left_turn_bans,
        zones: save.zoning.cells,
        lot_buildings: save.buildings.items,
        building_identity: save.building_identity,
        buildings: save.buildings_v2,
        utilities,
        parks: save.parks.unwrap_or_default(),
        hotels: save.hotels,
        bonds: save.bonds.unwrap_or_default(),
        elections: save.elections.unwrap_or_default(),
        charter_adopted: save.charter_adopted,
        campaign: save.campaign,
        opponent: save.opponent,
        council_leader: save.council_leader,
        council_bond_vote: save.council_bond_vote,
        referendums: save.referendums.unwrap_or_default(),
        carbon: save.carbon,
        flood_barriers: save.flood_barriers,
        flood_insurance: save.flood_insurance,
        reconstruction: save.reconstruction,
        evictions: save.evictions,
        wealth: save.wealth,
        mobility: save.mobility,
        profit_tax: save.profit_tax,
        rent_assistance: save.rent_assistance,
        rent_limit: save.rent_limit,
        rent_covenants: save.rent_covenants,
        heritage: save.heritage,
        rescue: save.rescue,
        press: save.press,
        public_homes: save.public_homes,
        water_charges: save.water_charges,
        sewage_charges: save.sewage_charges,
        cooling_centers: save.cooling_centers,
        difficulty: save.difficulty,
        next_difficulty: save.next_difficulty,
        water_reuse: save.water_reuse,
        is_saving_water: save.is_saving_water,
        has_factory_filters: save.has_factory_filters,
        minimum_wage: save.minimum_wage,
        storm_crews: save.storm_crews,
        flu: save.flu,
        reputations: save.reputations,
        pensions: save.pensions,
        specialties: save.specialties,
        appeals: save.appeals,
        leaving: save.leaving,
        counselors: save.counselors,
        chronicle: save.chronicle,
        hearings: save.hearings,
        research: save.research,
        winter_market: save.winter_market,
        park_lights: save.park_lights,
        culture: save.culture,
        credit_history: save.credit_history,
        advertising: save.advertising,
        nearness: save.nearness,
        reached: save.reached,
        deadlines: save.deadlines,
        family_allowance: save.family_allowance,
        groundwater: save.groundwater,
        step_free: save.step_free,
        community: save.community,
        family_doctors: save.family_doctors,
        internet: save.internet,
        taxis: save.taxis,
        ground_cleaning: save.ground_cleaning,
        research_licences: save.research_licences,
        service_tunnels: save.service_tunnels,
        woods: save.woods,
        fields: save.fields,
        debt_advice: save.debt_advice,
        debt_rule: save.debt_rule,
        image_campaign: save.image_campaign,
        apprentice_wages: save.apprentice_wages,
        wage_tax: save.wage_tax,
        loan_guarantees: save.loan_guarantees,
        fire_aid: save.fire_aid,
        car_tax: save.car_tax,
        city_radio: save.city_radio,
        park_programs: save.park_programs,
        warnings: save.warnings,
        electric_cars: save.electric_cars,
        promise: save.promise,
        air: save.air,
        soil: save.soil,
        street_trees: save.street_trees,
        renewal_budget: save.renewal_budget,
        reserve_fund: save.reserve_fund,
        opening_hours: save.opening_hours,
        utility_board: save.utility_board,
        social_tariff: save.social_tariff,
        reversals: save.reversals,
        emission_tax: save.emission_tax,
        subsidies: save.subsidies,
        attendance: save.attendance,
        justice: save.justice,
        long_illness: save.long_illness,
        goals: save.goals,
        grants: save.grants,
        petitions: save.petitions,
        protests: save.protests,
        casualties: save.casualties,
        inspections: save.inspections,
        oversight: save.oversight,
        festivals: save.festivals,
        stadium: save.stadium,
        training: save.training,
        libraries: save.libraries.unwrap_or_default(),
        heating: save.heating,
        shelters: save.shelters.unwrap_or_default(),
        areas: save.areas,
        mods: save.mods,
        funerals: save.funerals,
        school_runs: save.school_runs,
        home_prices: save.home_prices,
        services,
        needs: save.service_cached.demand.per_building,
        access: save.service_cached.access_by_building,
        field_services,
        junctions,
        old_queues: save
            .intersections
            .filter(|_| marker.is_before(FIRST_WITH_JUNCTIONS))
            .unwrap_or_default(),
        obstructions,
        wear,
        parking,
        tolls,
        traffic: save.traffic,
        transit,
        travel,
        parcel_rules: save.zoning_v2.parcel_assignments,
        quality: save.service_cached.neighborhood.per_building,
        generated_waste: save.service_cached.last_generated_waste,
        supply: save.cached.utilities,
        routing,
        rng_state: save.rng_state,
        seed: save.seed,
        speed: save.clock.speed,
    })
}

fn is_nothing(value: &f64) -> bool {
    *value == 0.0
}

/// A field that every save must have since a numbered version, and that older
/// ones do not.
fn since<T>(
    marker: SaveMarker,
    version: u32,
    name: &str,
    field: Option<T>,
) -> Result<Option<T>, P2AError> {
    if marker.is_before(version) {
        return Ok(None);
    }
    field.map(Some).ok_or_else(|| P2AError::Decode {
        message: format!("missing {name}"),
    })
}

/// The fields that count people, which saves have until format 1.
struct OldCounts {
    population: Option<f64>,
    housing: Option<SavedHousing>,
    households: Option<SavedHouseholds>,
    life_cycle: Option<SavedLifeCycle>,
    unemployment: Option<SavedUnemployment>,
}

/// No save says twice who lives in the city.
fn read_people(
    marker: SaveMarker,
    residents: Option<SavedResidents>,
    counts: OldCounts,
) -> Result<SavedPeople, P2AError> {
    let error = |message: &str| {
        Err(P2AError::Decode {
            message: message.into(),
        })
    };
    if marker.has_persons() {
        let has_counts = counts.population.is_some()
            || counts.housing.is_some()
            || counts.households.is_some()
            || counts.life_cycle.is_some()
            || counts.unemployment.is_some();
        return match residents {
            _ if has_counts => error("both residents and how many there are"),
            Some(residents) => Ok(SavedPeople::Persons(residents)),
            None => error("missing residents"),
        };
    }
    if residents.is_some() {
        return error("residents in a save from before format 2");
    }
    let Some(population) = counts.population else {
        return error("missing population");
    };
    Ok(SavedPeople::Counts(SavedCounts {
        population,
        housing: counts.housing,
        households: since(
            marker,
            FIRST_WITH_HOUSEHOLDS,
            "households",
            counts.households,
        )?,
        life_cycle: since(
            marker,
            FIRST_WITH_LIFE_CYCLE,
            "householdLifeCycle",
            counts.life_cycle,
        )?,
        unemployment: since(
            marker,
            FIRST_WITH_UNEMPLOYMENT,
            "unemploymentDuration",
            counts.unemployment,
        )?,
    }))
}

fn read_transportation(
    marker: SaveMarker,
    saved: Option<Transportation>,
) -> Result<Transportation, P2AError> {
    let Some(mut transportation) = since(marker, FIRST_WITH_JUNCTIONS, "transportation3R", saved)?
    else {
        return Ok(Default::default());
    };
    if marker.is_before(FIRST_WITH_SIGNAL_TIMINGS) {
        transportation.intersections.signal_timings = None;
    }
    if marker.is_before(FIRST_WITH_CURB_RULES) {
        transportation.parking.curb_regulation_overrides = None;
    }
    Ok(transportation)
}

/// Applies the same rules as `hydrateCoreV31` and `restoreTerrainSculpting`.
fn read_earthworks(
    marker: SaveMarker,
    saved: Option<SavedEarthworks>,
    mirror: &P2AMirror,
) -> Result<Option<SavedEarthworks>, P2AError> {
    if marker.is_before(FIRST_WITH_EARTHWORKS) {
        return Ok(None);
    }
    let samples = &mirror.world.snapshot().terrain.samples;
    let valid = saved.filter(|saved| {
        saved.revision <= JS_MAX_SAFE_INTEGER_U64
            && saved.buildable_permissions.len() == samples.len()
            && saved
                .buildable_permissions
                .iter()
                .zip(samples)
                .all(|(&permitted, sample)| {
                    !sample.can_be_built_on() || permitted == sample.buildable
                })
    });
    valid.map(Some).ok_or_else(|| P2AError::Decode {
        message: "missing or invalid terrainSculpting".into(),
    })
}

/// Accepts the current format and the one before, and the versions that came before formats.
fn read_marker(header: SaveHeader) -> Result<SaveMarker, P2AError> {
    let Some(format) = header.save_format else {
        return read_numbered_marker(header.save_version, header.game_version);
    };
    if header.save_version.is_some() || header.game_version.is_some() {
        return Err(P2AError::InvalidSaveMarkers {
            message: "both old and new save markers".into(),
        });
    }
    match format.as_u64() {
        Some(1) => Ok(SaveMarker::SaveFormat(1)),
        Some(found) if found == u64::from(SAVE_FORMAT) => Ok(SaveMarker::SaveFormat(SAVE_FORMAT)),
        Some(found @ 1..=JS_MAX_SAFE_INTEGER_U64) => Err(P2AError::UnsupportedSaveFormat { found }),
        _ => Err(P2AError::InvalidSaveMarkers {
            message: format!("saveFormat {format} is not a positive integer"),
        }),
    }
}

fn read_numbered_marker(
    save_version: Option<Value>,
    game_version: Option<Value>,
) -> Result<SaveMarker, P2AError> {
    let missing = |field: &str| P2AError::Decode {
        message: format!("missing or invalid {field}"),
    };
    let version = save_version
        .and_then(|value| u32::try_from(value.as_u64()?).ok())
        .ok_or_else(|| missing("saveVersion"))?;
    let game_version = match game_version {
        Some(Value::String(game_version)) => game_version,
        _ => return Err(missing("gameVersion")),
    };
    let expected = (version as usize)
        .checked_sub(OLDEST_NUMBERED_VERSION)
        .and_then(|index| NUMBERED_GAME_VERSIONS.get(index));
    if expected == Some(&game_version.as_str()) {
        Ok(SaveMarker::SaveVersion(version))
    } else {
        Err(P2AError::UnsupportedSourceVersion {
            save_version: version,
            game_version,
        })
    }
}
