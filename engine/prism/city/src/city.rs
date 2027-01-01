//! A saved city, loaded ready to calculate with.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use prism_domain::buildings::LotBuildingStatus;
use prism_domain::cadastre::generation::generate_parcels;
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::resurvey::{SurveyRefusal, resurvey};
use prism_domain::compat::city_save::{
    ByZone, Quality, SavedDuty, SavedEarthworks, SavedFieldServices, SavedParcelRules, SavedPeople,
    SavedPolicy, SavedRevenue, SavedServiceQuality, Schooling, Settlement, Supplied, SupplyTotals,
    WasteBalance, import_city_save_json,
};
use prism_domain::error::P2AError;
use prism_domain::js_math::{round, total};
use prism_domain::world::types::{
    HydrologySnapshot, TerrainFieldSnapshot, WorldFormPreset, WorldFoundationMode,
    WorldFoundationSnapshot,
};
use prism_world::climate::Climate;
use prism_world::drainage::{Grid, NO_RECEIVER, downstream_order};
use prism_world::hydrology::{Hydrology, NO_CHANNEL, Watersheds};
use prism_world::terrain::{SurfaceWater, Terrain};
use prism_world::terrain_generator::Preset;
use prism_world::world::{GroundHistory, Origin, World, WorldError};
use serde::{Deserialize, Serialize};

use crate::advertising::{Advertising, InvalidAdvertising};
use crate::air::{Air, InvalidAir};
use crate::appeals::{Appeals, InvalidAppeals};
use crate::areas::{Areas, InvalidAreas};
use crate::attendance::{Attendance, InvalidAttendance};
use crate::best_use::Rooms;
use crate::bonds::{
    BOND_ISSUE, BondRefusal, Bonds, EARLY_REPAYMENT, InvalidBonds, Offer, RepayRefusal,
};
use crate::budget::{Appeal, Bill, interest_rate, paid_share, settle};
use crate::building_types::Definition;
use crate::buildings::{Buildings, InvalidBuilding, LotBuilding};
use crate::carbon::{Carbon, InvalidCarbon};
use crate::casualties::{Casualties, InvalidCasualties};
use crate::chronicle::{Chronicle, InvalidChronicle};
use crate::college::{InvalidTraining, Training};
use crate::congestion::TrafficReport;
use crate::cooling_centers::{CoolingCenters, InvalidCoolingCenters};
use crate::coverage::{
    Access, Classes, Enrollment, Reach, SchoolAccess, Served, Streets, Unserved, Work, access,
    schooling,
};
use crate::credit_history::{CreditHistory, InvalidCreditHistory};
use crate::culture::{Culture, InvalidCulture};
use crate::definitions::{Definitions, ModError};
use crate::demand::{DemandInput, demand};
use crate::developers::{Developers, InvalidDevelopers};
use crate::difficulty::Difficulty;
use crate::dispatch::send_waiting;
use crate::droughts::{comfort, thrifty};
use crate::economy::names::Place;
use crate::economy::{self, Economy, EconomyInput, InvalidEconomy};
use crate::ecs::{Shared, Workers};
use crate::elections::{Elections, InvalidElections, is_within};
use crate::emergencies::EmergencyKind;
use crate::emission_tax::{EmissionTax, InvalidEmissionTax};
use crate::evictions::{Evictions, InvalidEvictions};
use crate::family_allowance::{FamilyAllowance, InvalidFamilyAllowance};
use crate::festivals::{Festivals, InvalidFestivals};
use crate::field_services::{FieldServices, InvalidFieldServices, Places};
use crate::flood_insurance::{FloodInsurance, InvalidFloodInsurance};
use crate::floods::{FloodBarriers, InvalidFloodBarriers};
use crate::flu::{Flu, InvalidFlu};
use crate::funerals::{Funerals, InvalidFunerals};
use crate::goals::{Goals, InvalidGoals};
use crate::grants::{Grants, InvalidGrants};
use crate::heating::{HeatPass, Heating, InvalidHeating};
use crate::heritage::{Heritage, HeritageAccess, InvalidHeritage};
use crate::homes::{Address, Band, InvalidMarket, LivingQuality, Market, MinimumWage, Quote, Room};
use crate::hotels::{HotelKind, Hotels, InvalidHotels, spending};
use crate::households::{HouseholdMonth, Households, InvalidHouseholds};
use crate::inspections::{Inspections, InvalidInspections};
use crate::journal::Journal;
use crate::junctions::{
    ControlRefusal, InvalidJunctions, Junctions, ROUNDABOUT_COST, controllable,
};
use crate::justice::{InvalidJustice, Justice};
use crate::land_prices::{Influence, LandPrices, LotConditions, MarketInput};
use crate::leaving::{InvalidLeaving, Leaving};
use crate::libraries::{InvalidLibraries, Libraries, LibraryAccess};
use crate::life;
use crate::lines::LastFlow;
use crate::long_illness::{InvalidLongIllness, LongIllness};
use crate::lots::{Lot, Plots, lot_cell};
use crate::massing::Drafts;
use crate::mobility::{InvalidMobility, Mobility};
use crate::nearness::{InvalidNearness, Nearness};
use crate::neighborhoods::{CallOutcomes, neighborhoods};
use crate::network::{InvalidTurnBan, Network};
use crate::nightlife::OpeningHours;
use crate::obstructions::{InvalidObstructions, Obstructions};
use crate::old_people;
use crate::old_waste::{self, InvalidWaste, OldWaste};
use crate::oversight::{InvalidOversight, Oversight};
use crate::parking::{InvalidParking, Parking};
use crate::parks::{MisplacedPark, ParkAccess, ParkKind, Parks};
use crate::pavement::{InvalidPavement, Pavement};
use crate::pensions::{InvalidPensions, Pensions};
use crate::people::{Event, MOST_MEMBERS, luck};
use crate::petitions::{InvalidPetitions, Petitions};
use crate::policy::{InvalidPolicy, Policy};
use crate::power::{BuildingRating, rate};
use crate::press::{InvalidPress, Press};
use crate::profit_tax::{InvalidProfitTax, ProfitTax};
use crate::promises::{InvalidPromise, Promise};
use crate::property::units::Units;
use crate::property::{InvalidProperty, Property};
use crate::protests::{InvalidProtests, Protests};
use crate::public_homes::{InvalidPublicHomes, PublicHomes};
use crate::reached::{InvalidReached, Reached};
use crate::reconstruction::{InvalidReconstruction, Reconstruction};
use crate::rent_assistance::{InvalidRentAssistance, RentAssistance};
use crate::rent_limit::{InvalidRentLimit, RentLimit};
use crate::reputation::{InvalidReputations, Reputations};
use crate::rescue::{InvalidRescue, Rescue};
use crate::research::{Effort, InvalidResearch, Research, boost};
use crate::reserve_fund::{InvalidReserveFund, ReserveFund};
use crate::residents::{Moves, Residents};
use crate::reversals::{InvalidReversals, Reversals};
use crate::road_groups::RoadGroups;
use crate::roads::{MisplacedRoad, RoadKind, RoadRefusal, Roads};
use crate::routing::Routing;
use crate::school_runs::{InvalidSchoolRuns, SchoolRun};
use crate::service_demand::{FireRisk, Needs, People, Site, Situation, fire_risks, homes, needs};
use crate::service_reports::{
    ClosingRefusal, DistrictReport, Measured, Renewals, closable_landfill, district_reports,
    renewals,
};
use crate::services::{Department, FleetRefusal, InvalidServices, Service, ServiceKind, Services};
use crate::sewage::{self, SewagePass};
use crate::sewage_charges::{InvalidSewageCharges, SewageCharges};
use crate::shelters::{InvalidShelters, Shelters};
use crate::signals::{Control, SignalTiming};
use crate::soil::{InvalidSoil, Soil};
use crate::specialties::{InvalidSpecialties, Specialties};
use crate::stadium::{InvalidStadium, Stadium};
use crate::storms::{InvalidStormCrews, StormCrews};
use crate::stress::Stress;
use crate::subsidies::{InvalidSubsidies, Subsidies};
use crate::taxes::{Comparison, InvalidRate, TaxRefusal, Taxes};
use crate::tolls::{InvalidTollRate, InvalidTolls, TOLL_POINT_COST, TollRefusal, Tolls};
use crate::traffic::{InvalidTraffic, Surroundings, Traffic};
use crate::transit::saves::{Land, lines_with_ledgers};
use crate::transit::{InvalidTransit, Transit};
use crate::travel::{InvalidTravel, Travel, TravelReport};
use crate::treasury::Treasury;
use crate::upkeep::{Asset, RenewalQuote};
use crate::utilities::{Consumer, InvalidUtilities, User, Utilities, UtilityKind};
use crate::utility_board::{InvalidUtilityBoard, UtilityBoard};
use crate::water::{self, WaterPass};
use crate::water_charges::{InvalidWaterCharges, WaterCharges};
use crate::wealth::{InvalidWealth, WealthYears};
use crate::zones::{MisplacedZone, ZoneKind, Zones};
pub use casualties::Help;
use libraries::Leisure;
use passes::Passes;
pub use passes::{PlantView, SourceShare, Waterworks};
pub use saving::watershed_name;
use saving::{MapOrigin, Papers};

pub mod abandonment;
mod advertising;
pub mod air;
mod appeals;
pub mod apprentices;
mod areas;
pub mod assessment;
mod attendance;
mod batteries;
mod breakdowns;
pub mod building;
mod building_code;
mod carbon;
mod casualties;
mod chronicle;
mod college;
mod community;
mod compensation;
mod counselors;
#[cfg(test)]
mod coverage;
mod credit_history;
mod crowds;
mod culture;
mod deadlines;
mod difficulty;
pub mod droughts;
pub mod earthquakes;
pub mod earthworks;
pub mod edits;
mod elections;
mod emission_tax;
mod evictions;
mod family_allowance;
pub mod family_doctors;
mod features;
mod festivals;
mod flood_insurance;
mod floods;
mod flu;
pub mod founding;
mod funerals;
mod goals;
mod grants;
mod groundwater;
pub mod hearings;
mod heat_waves;
mod heating;
mod heritage;
#[cfg(test)]
mod household_money;
pub mod insight;
mod inspections;
mod justice;
mod leaving;
mod levels;
mod libraries;
mod local;
mod long_illness;
pub mod minimum_wage;
mod mobility;
mod mods;
mod nearness;
mod neighbors;
mod nightlife;
pub mod on_street;
mod opinion;
mod outlook;
mod oversight;
pub mod park_lights;
mod parking;
mod passes;
mod pensions;
pub mod persons;
mod petitions;
mod press;
mod profit_tax;
mod promises;
mod property;
mod protests;
mod public_homes;
mod reconstruction;
pub mod recruiting;
pub mod refinancing;
mod renewables;
pub mod renewal;
mod rent_assistance;
pub mod rent_limit;
mod reputation;
mod rescue;
mod research;
mod reserve_fund;
mod reversals;
mod saving;
mod seasons;
mod sewage_charges;
mod shelters;
mod shortages;
pub mod sights;
mod slumps;
mod specialties;
mod stadium;
mod step_free;
mod storms;
mod street_trees;
pub mod streets;
mod stress;
pub mod subdivision;
mod subsidies;
mod surroundings;
mod tariffs;
mod tick;
pub(crate) use tick::AFTER_MONTH as RENT_REPRICE_TICK;
#[cfg(test)]
mod water_reuse_tests;
pub(crate) use tick::TICKS_PER_MONTH;
pub mod transit;
mod travel;
mod utility_board;
mod visitors;
mod water_charges;
pub mod wealth;
mod zoning;

pub use renewal::RenewalReport;
pub use transit::PlaceDepotRefusal;

pub use building::{Auction, Decision};
pub use outlook::HousingOutlook;

#[derive(Clone, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum CityError {
    /// Not a save this version reads, or its land or parcels are invalid.
    Save = 1,
    Terrain = 2,
    /// The saved drainage loops or does not fit the map.
    Drainage = 3,
    /// A saved road is off the map or on ground where nothing can be built.
    Roads = 4,
    /// A turn that is saved as banned is not a left turn, or is there twice.
    TurnBans = 5,
    /// A saved zone is on a road or on ground where nothing can be built.
    Zones = 6,
    /// Zoning rules for a missing parcel.
    ZoningRules = 7,
    /// A saved building is of an unknown kind, misplaced or misnamed.
    Buildings = 8,
    /// Utilities off the map, or with names, levels or conditions that do not fit together.
    Utilities = 9,
    /// Service facilities off the map, or whose names, staff, patients or waste do
    /// not fit together.
    Services = 10,
    /// Signals, vehicles or anything else at a junction or turn that is not there,
    /// or that does not fit together.
    Junctions = 11,
    /// Cars that are not on a street, or share a name.
    Traffic = 12,
    /// Calls, service vehicles, emergencies or waste that refer to something which
    /// is not there, or share a name.
    FieldServices = 13,
    /// Residents or households in homes that are not there, or who do not add up to
    /// the population.
    People = 14,
    /// Businesses, orders, trucks or accounts that refer to something which is not
    /// there, or do not fit together.
    Economy = 15,
    /// Taxes or rules for builders out of their range, or waste where no building can be.
    Finances = 16,
    /// Developers with impossible numbers, or money in buildings that are not there.
    Developers = 17,
    /// Owners, homes for sale, loans or permits with impossible numbers, or that do not
    /// fit together.
    Property = 18,
    /// Stops, lines, passengers, vehicles or depots that refer to something which is
    /// not there, or do not fit together.
    Transit = 19,
    /// Places to park that share a name, are not at a building, or do not fit the
    /// vehicles or streets.
    Parking = 20,
    /// Impossible numbers about trips, or people who cross where no streets meet.
    Travel = 21,
    /// Crashes, road works or worn streets with impossible numbers or the same name, or
    /// calls for crashes that did not happen.
    Obstructions = 22,
    /// From a later version of the game.
    Newer = 23,
    /// Toll points without a road, or impossible amounts.
    Tolls = 24,
    /// Parks where none can be.
    Parks = 25,
    /// Debts that no city can have.
    Bonds = 26,
    /// A price of water or money from it that cannot be.
    WaterCharges = 27,
    /// Debts for cooling centers that cannot be.
    CoolingCenters = 28,
    /// More sick people than there are, or where nobody can live.
    Flu = 29,
    /// Goals that are reached twice, too early or in the future.
    Goals = 30,
    /// Debts for storm crews that cannot be.
    StormCrews = 31,
    /// Hotels where none can be, or with impossible guests or amounts.
    Hotels = 32,
    /// Grants with impossible amounts, targets or dates, or more than one at once.
    Grants = 33,
    /// Festivals without a park, on impossible days or with impossible tickets or people.
    Festivals = 34,
    /// A stadium where none can be, or matches that cannot have been.
    Stadium = 35,
    /// A college where none can be, or impossible students or graduates.
    Training = 36,
    /// Petitions about impossible things, from nowhere or at impossible times.
    Petitions = 37,
    /// A library where none can be, or visitors that cannot have been.
    Libraries = 38,
    /// Emissions or policies about them that cannot be.
    Carbon = 39,
    /// Debts for barriers against floods that cannot be.
    FloodBarriers = 40,
    /// A tax on profits that cannot be.
    ProfitTax = 41,
    /// Insurance against floods that cannot be.
    FloodInsurance = 42,
    /// Debts for help with the rent that cannot be.
    RentAssistance = 43,
    /// A shelter where none can be, or beds that cannot be.
    Shelters = 44,
    /// Homes of the city that cannot be, or people who may not live there.
    PublicHomes = 45,
    /// A price of sewage or money from it that cannot be.
    SewageCharges = 46,
    /// Damage that cannot be, or of buildings that are not there.
    Reconstruction = 47,
    /// A rule for evictions that begins too late, or impossible numbers.
    Evictions = 48,
    /// Years that cannot be, or impossible numbers of who was poor.
    Wealth = 49,
    /// Rents under a limit that cannot be, or of buildings that cannot be.
    RentLimit = 50,
    /// Protection of something that is no finished building, or at a time that cannot be.
    Heritage = 51,
    /// Months without money, a debt to the region or a default that cannot be.
    Rescue = 52,
    /// Newspapers that cannot be.
    Press = 53,
    /// Impossible numbers of households that moved to another income group.
    Mobility = 54,
    /// Marches that cannot be.
    Protests = 55,
    /// People hurt by a disaster, or fires after it, that are no emergencies.
    Casualties = 56,
    /// Inspectors, orders or fines that cannot be.
    Inspections = 57,
    /// Fraud, a scandal or distrust that cannot be.
    Oversight = 58,
    /// Ill people where nobody can live, more than there are, or an impossible bill.
    LongIllness = 59,
    /// Fewer than no people in prison or in training, or an impossible bill for them.
    Justice = 60,
    /// More pupils at school than there are, or an impossible bill for their meals.
    Attendance = 61,
    /// Too large a share of the wages of firms, or an impossible bill for it.
    Subsidies = 62,
    /// An impossible sum of tax on dirty air.
    EmissionTax = 63,
    /// Rules that the mayor changed in the future, or in no order.
    Reversals = 64,
    /// Pensions of staff that cannot be.
    Pensions = 65,
    /// Names of districts that there are not, or that cannot be.
    Reputations = 66,
    /// Trades that a city cannot be known for.
    Specialties = 67,
    /// Impossible petitions of firms.
    Appeals = 68,
    /// Impossible numbers of people who leave.
    Leaving = 69,
    /// Impossible bills of counselors.
    Counselors = 70,
    /// A chronicle of what cannot have happened.
    Chronicle = 71,
    /// Hearings since later than now, or impossible bills of them.
    Hearings = 72,
    /// Research without a college, or more knowledge than there can be.
    Research = 73,
    /// Traditions in no district, or stronger than they can be.
    Culture = 74,
    /// More or less trust of lenders than there can be.
    CreditHistory = 75,
    /// Advertising that nobody or more than everybody has heard of.
    Advertising = 76,
    /// Impossible bills of deadlines for permits, or a field that says nothing.
    Deadlines = 77,
    /// Impossible bills for families, or a field that says nothing.
    FamilyAllowance = 78,
    /// More or less ground water than there can be, or a field that says nothing.
    Groundwater = 79,
    /// More ramps and lifts than there can be, or a field that says nothing.
    StepFree = 80,
    /// More members of groups than there can be, or a field that says nothing.
    Community = 81,
    /// More residents with a family doctor than there can be, or a field that says nothing.
    FamilyDoctors = 82,
    /// A promise that the mayor cannot have given.
    Promise = 83,
    /// More trees along streets than there can be, or a field that says nothing.
    StreetTrees = 84,
    /// A reserve fund of a size that none has, or with an amount that cannot be.
    ReserveFund = 85,
    /// A board for water and sewage that was founded after now.
    UtilityBoard = 86,
    /// Shares of jobs or people near a place that cannot be, or for another map.
    Nearness = 87,
    /// Dirty ground off the map, or that cannot be.
    Soil = 88,
    /// A heating plant where none can be, or a building that cannot be so cold.
    Heating = 89,
    /// Journeys from or to a place that cannot be, or for another map.
    Reached = 90,
    /// A cemetery where none can be, or funerals that cannot have been.
    Funerals = 91,
    /// Areas with rules of their own that cannot be.
    Areas = 92,
    /// A mod that cannot be.
    Mods(ModError) = 93,
    /// A building of a kind that neither the game nor a mod of the city has.
    UnknownBuilding(String) = 94,
    /// Pupils from where nobody lives, or to where no school is.
    SchoolRuns = 95,
    /// Prices of homes that are not there, or that are no prices.
    HomePrices = 96,
    /// Dirt in the air off the map, or that cannot be.
    Air = 97,
}

impl From<P2AError> for CityError {
    fn from(error: P2AError) -> Self {
        match error {
            P2AError::UnsupportedSaveFormat { .. } => Self::Newer,
            _ => Self::Save,
        }
    }
}

impl From<InvalidObstructions> for CityError {
    fn from(_: InvalidObstructions) -> Self {
        Self::Obstructions
    }
}

impl From<InvalidHotels> for CityError {
    fn from(_: InvalidHotels) -> Self {
        Self::Hotels
    }
}

impl From<MisplacedPark> for CityError {
    fn from(_: MisplacedPark) -> Self {
        Self::Parks
    }
}

impl From<InvalidPavement> for CityError {
    fn from(_: InvalidPavement) -> Self {
        Self::Obstructions
    }
}

impl From<WorldError> for CityError {
    fn from(error: WorldError) -> Self {
        match error {
            WorldError::Drainage => Self::Drainage,
            WorldError::Terrain | WorldError::Preset | WorldError::Geography => Self::Terrain,
        }
    }
}

impl From<MisplacedRoad> for CityError {
    fn from(_: MisplacedRoad) -> Self {
        Self::Roads
    }
}

impl From<InvalidTurnBan> for CityError {
    fn from(_: InvalidTurnBan) -> Self {
        Self::TurnBans
    }
}

impl From<MisplacedZone> for CityError {
    fn from(_: MisplacedZone) -> Self {
        Self::Zones
    }
}

impl From<InvalidBuilding> for CityError {
    fn from(_: InvalidBuilding) -> Self {
        Self::Buildings
    }
}

impl From<InvalidUtilities> for CityError {
    fn from(_: InvalidUtilities) -> Self {
        Self::Utilities
    }
}

impl From<InvalidServices> for CityError {
    fn from(_: InvalidServices) -> Self {
        Self::Services
    }
}

impl From<InvalidJunctions> for CityError {
    fn from(_: InvalidJunctions) -> Self {
        Self::Junctions
    }
}

impl From<InvalidTraffic> for CityError {
    fn from(_: InvalidTraffic) -> Self {
        Self::Traffic
    }
}

impl From<InvalidFieldServices> for CityError {
    fn from(_: InvalidFieldServices) -> Self {
        Self::FieldServices
    }
}

impl From<old_people::InvalidPeople> for CityError {
    fn from(_: old_people::InvalidPeople) -> Self {
        Self::People
    }
}

impl From<InvalidHouseholds> for CityError {
    fn from(_: InvalidHouseholds) -> Self {
        Self::People
    }
}

impl From<InvalidEconomy> for CityError {
    fn from(_: InvalidEconomy) -> Self {
        Self::Economy
    }
}

impl From<InvalidProperty> for CityError {
    fn from(_: InvalidProperty) -> Self {
        Self::Property
    }
}

impl From<InvalidDevelopers> for CityError {
    fn from(_: InvalidDevelopers) -> Self {
        Self::Developers
    }
}

impl From<InvalidRate> for CityError {
    fn from(_: InvalidRate) -> Self {
        Self::Finances
    }
}

impl From<InvalidPolicy> for CityError {
    fn from(_: InvalidPolicy) -> Self {
        Self::Finances
    }
}

impl From<InvalidWaste> for CityError {
    fn from(_: InvalidWaste) -> Self {
        Self::Finances
    }
}

impl From<InvalidElections> for CityError {
    fn from(_: InvalidElections) -> Self {
        Self::Finances
    }
}

impl From<InvalidBonds> for CityError {
    fn from(_: InvalidBonds) -> Self {
        Self::Bonds
    }
}

impl From<InvalidCoolingCenters> for CityError {
    fn from(_: InvalidCoolingCenters) -> Self {
        Self::CoolingCenters
    }
}

impl From<InvalidProfitTax> for CityError {
    fn from(_: InvalidProfitTax) -> Self {
        Self::ProfitTax
    }
}

impl From<InvalidRentLimit> for CityError {
    fn from(_: InvalidRentLimit) -> Self {
        Self::RentLimit
    }
}

impl From<InvalidPress> for CityError {
    fn from(_: InvalidPress) -> Self {
        Self::Press
    }
}

impl From<InvalidRescue> for CityError {
    fn from(_: InvalidRescue) -> Self {
        Self::Rescue
    }
}

impl From<InvalidHeritage> for CityError {
    fn from(_: InvalidHeritage) -> Self {
        Self::Heritage
    }
}

impl From<InvalidWealth> for CityError {
    fn from(_: InvalidWealth) -> Self {
        Self::Wealth
    }
}

impl From<InvalidMobility> for CityError {
    fn from(_: InvalidMobility) -> Self {
        Self::Mobility
    }
}

impl From<InvalidEvictions> for CityError {
    fn from(_: InvalidEvictions) -> Self {
        Self::Evictions
    }
}

impl From<InvalidReconstruction> for CityError {
    fn from(_: InvalidReconstruction) -> Self {
        Self::Reconstruction
    }
}

impl From<InvalidPublicHomes> for CityError {
    fn from(_: InvalidPublicHomes) -> Self {
        Self::PublicHomes
    }
}

impl From<InvalidRentAssistance> for CityError {
    fn from(_: InvalidRentAssistance) -> Self {
        Self::RentAssistance
    }
}

impl From<InvalidFloodInsurance> for CityError {
    fn from(_: InvalidFloodInsurance) -> Self {
        Self::FloodInsurance
    }
}

impl From<InvalidFloodBarriers> for CityError {
    fn from(_: InvalidFloodBarriers) -> Self {
        Self::FloodBarriers
    }
}

impl From<InvalidStormCrews> for CityError {
    fn from(_: InvalidStormCrews) -> Self {
        Self::StormCrews
    }
}

impl From<InvalidGoals> for CityError {
    fn from(_: InvalidGoals) -> Self {
        Self::Goals
    }
}

impl From<InvalidFestivals> for CityError {
    fn from(_: InvalidFestivals) -> Self {
        Self::Festivals
    }
}

impl From<InvalidStadium> for CityError {
    fn from(_: InvalidStadium) -> Self {
        Self::Stadium
    }
}

impl From<InvalidCarbon> for CityError {
    fn from(_: InvalidCarbon) -> Self {
        Self::Carbon
    }
}

impl From<InvalidHeating> for CityError {
    fn from(_: InvalidHeating) -> Self {
        Self::Heating
    }
}

impl From<InvalidMarket> for CityError {
    fn from(_: InvalidMarket) -> Self {
        Self::HomePrices
    }
}

impl From<InvalidSchoolRuns> for CityError {
    fn from(_: InvalidSchoolRuns) -> Self {
        Self::SchoolRuns
    }
}

impl From<InvalidFunerals> for CityError {
    fn from(_: InvalidFunerals) -> Self {
        Self::Funerals
    }
}

impl From<InvalidShelters> for CityError {
    fn from(_: InvalidShelters) -> Self {
        Self::Shelters
    }
}

impl From<InvalidLibraries> for CityError {
    fn from(_: InvalidLibraries) -> Self {
        Self::Libraries
    }
}

impl From<InvalidTraining> for CityError {
    fn from(_: InvalidTraining) -> Self {
        Self::Training
    }
}

impl From<InvalidPetitions> for CityError {
    fn from(_: InvalidPetitions) -> Self {
        Self::Petitions
    }
}

impl From<InvalidCasualties> for CityError {
    fn from(_: InvalidCasualties) -> Self {
        Self::Casualties
    }
}

impl From<InvalidOversight> for CityError {
    fn from(_: InvalidOversight) -> Self {
        Self::Oversight
    }
}

impl From<InvalidInspections> for CityError {
    fn from(_: InvalidInspections) -> Self {
        Self::Inspections
    }
}

impl From<InvalidProtests> for CityError {
    fn from(_: InvalidProtests) -> Self {
        Self::Protests
    }
}

impl From<InvalidGrants> for CityError {
    fn from(_: InvalidGrants) -> Self {
        Self::Grants
    }
}

impl From<InvalidPensions> for CityError {
    fn from(_: InvalidPensions) -> Self {
        Self::Pensions
    }
}

impl From<InvalidReputations> for CityError {
    fn from(_: InvalidReputations) -> Self {
        Self::Reputations
    }
}

impl From<InvalidSpecialties> for CityError {
    fn from(_: InvalidSpecialties) -> Self {
        Self::Specialties
    }
}

impl From<InvalidAppeals> for CityError {
    fn from(_: InvalidAppeals) -> Self {
        Self::Appeals
    }
}

impl From<InvalidLeaving> for CityError {
    fn from(_: InvalidLeaving) -> Self {
        Self::Leaving
    }
}

impl From<InvalidChronicle> for CityError {
    fn from(_: InvalidChronicle) -> Self {
        Self::Chronicle
    }
}

impl From<InvalidResearch> for CityError {
    fn from(_: InvalidResearch) -> Self {
        Self::Research
    }
}

impl From<InvalidCulture> for CityError {
    fn from(_: InvalidCulture) -> Self {
        Self::Culture
    }
}

impl From<InvalidCreditHistory> for CityError {
    fn from(_: InvalidCreditHistory) -> Self {
        Self::CreditHistory
    }
}

impl From<InvalidReached> for CityError {
    fn from(_: InvalidReached) -> Self {
        Self::Reached
    }
}

impl From<InvalidNearness> for CityError {
    fn from(_: InvalidNearness) -> Self {
        Self::Nearness
    }
}

impl From<InvalidAdvertising> for CityError {
    fn from(_: InvalidAdvertising) -> Self {
        Self::Advertising
    }
}

impl From<InvalidFamilyAllowance> for CityError {
    fn from(_: InvalidFamilyAllowance) -> Self {
        Self::FamilyAllowance
    }
}

impl From<InvalidPromise> for CityError {
    fn from(_: InvalidPromise) -> Self {
        Self::Promise
    }
}

impl From<InvalidAir> for CityError {
    fn from(_: InvalidAir) -> Self {
        Self::Air
    }
}

impl From<InvalidSoil> for CityError {
    fn from(_: InvalidSoil) -> Self {
        Self::Soil
    }
}

impl From<InvalidAreas> for CityError {
    fn from(_: InvalidAreas) -> Self {
        Self::Areas
    }
}

impl From<InvalidReserveFund> for CityError {
    fn from(_: InvalidReserveFund) -> Self {
        Self::ReserveFund
    }
}

impl From<InvalidUtilityBoard> for CityError {
    fn from(_: InvalidUtilityBoard) -> Self {
        Self::UtilityBoard
    }
}

impl From<InvalidReversals> for CityError {
    fn from(_: InvalidReversals) -> Self {
        Self::Reversals
    }
}

impl From<InvalidEmissionTax> for CityError {
    fn from(_: InvalidEmissionTax) -> Self {
        Self::EmissionTax
    }
}

impl From<InvalidSubsidies> for CityError {
    fn from(_: InvalidSubsidies) -> Self {
        Self::Subsidies
    }
}

impl From<InvalidAttendance> for CityError {
    fn from(_: InvalidAttendance) -> Self {
        Self::Attendance
    }
}

impl From<InvalidJustice> for CityError {
    fn from(_: InvalidJustice) -> Self {
        Self::Justice
    }
}

impl From<InvalidLongIllness> for CityError {
    fn from(_: InvalidLongIllness) -> Self {
        Self::LongIllness
    }
}

impl From<InvalidFlu> for CityError {
    fn from(_: InvalidFlu) -> Self {
        Self::Flu
    }
}

impl From<InvalidWaterCharges> for CityError {
    fn from(_: InvalidWaterCharges) -> Self {
        Self::WaterCharges
    }
}

impl From<InvalidSewageCharges> for CityError {
    fn from(_: InvalidSewageCharges) -> Self {
        Self::SewageCharges
    }
}

impl From<InvalidTolls> for CityError {
    fn from(_: InvalidTolls) -> Self {
        Self::Tolls
    }
}

impl From<InvalidParking> for CityError {
    fn from(_: InvalidParking) -> Self {
        Self::Parking
    }
}

impl From<InvalidTravel> for CityError {
    fn from(_: InvalidTravel) -> Self {
        Self::Travel
    }
}

impl From<InvalidTransit> for CityError {
    fn from(_: InvalidTransit) -> Self {
        Self::Transit
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BuildRoadRefusal {
    /// A building, facility, stop or depot is in the way.
    Occupied,
    Road(RoadRefusal),
    Survey(SurveyRefusal),
}

impl From<SurveyRefusal> for BuildRoadRefusal {
    fn from(refusal: SurveyRefusal) -> Self {
        Self::Survey(refusal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceUtilityRefusal {
    Zoned,
    /// By something other than a road or utility.
    Occupied,
    NoNamesLeft,
    Unbuildable,
    OnRoad,
    /// By another utility.
    Taken,
    NoRoadBeside,
    InsufficientFunds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsolationRefusal {
    NoStation,
    /// It is not beside a second group of roads.
    NothingToIsolate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceRefusal {
    NoNamesLeft,
    Unbuildable,
    OnRoad,
    /// By anything else, also a zone.
    Occupied,
    NoRoadBeside,
    InsufficientFunds,
    /// The city has one already.
    OnlyOne,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenewalRefusal {
    /// No such facility, or it has no vehicles.
    Unavailable,
    NotNeeded,
    /// The facility has changed since the quote.
    QuoteChanged,
    InsufficientFunds,
}

/// What services have to know of the rest of the city.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundInput {
    pub people: People,
    /// By cell, as are the others. Zero if not named.
    pub elementary_pupils: HashMap<usize, f64>,
    /// Share of the water a building needs that arrives.
    pub water: HashMap<usize, f64>,
}

/// People leave a city that is less attractive than this.
const UNATTRACTIVE: f64 = 0.3;
/// Share of the people who leave the worst city in a month.
const FLEEING_SHARE: f64 = 0.01;
/// Waste piles up this often.
const TICKS_PER_WASTE: u64 = 50;
/// How much older children learn without a seat at a high school of the city, of what they
/// would with one next door.
const ELSEWHERE: f64 = 0.7;
const TICKS_PER_EMERGENCIES: u64 = 100;
/// Not in the round that ends a month, as much happens then.
const EMERGENCIES_AT: u64 = 30;

/// What `City::run_city_round` cannot know.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CityInput {
    /// How well people reach where they want to go, from 0 to 1.
    pub person_accessibility: f64,
    /// Of trips by bus since the last round.
    pub transit_cost: f64,
    pub transit_fares: f64,
}

impl CityInput {
    pub fn is_valid(&self) -> bool {
        let is_amount = |value: f64| value.is_finite() && value >= 0.0;
        self.person_accessibility.is_finite()
            && is_amount(self.transit_cost)
            && is_amount(self.transit_fares)
    }
}

/// What the last rounds found out about the city.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conditions {
    pub waste: WasteBalance,
    /// Only counts if there are any services.
    pub service_quality: SavedServiceQuality,
    pub demand: ByZone,
    pub revenue: SavedRevenue,
    pub settlement: Settlement,
}

/// The power and water that buildings got when that was last measured.
#[derive(Clone, Debug)]
pub struct Supply {
    pub power: SupplyTotals,
    pub water: SupplyTotals,
    /// By cell.
    buildings: HashMap<usize, Supplied>,
}

/// A plan of the water, with everything that it depends on.
#[derive(Clone, Debug)]
struct WaterPlan {
    basis: WaterBasis,
    pass: WaterPass,
}

/// The ground and the map do not change within a tick.
#[derive(Clone, Debug, PartialEq)]
struct WaterBasis {
    tick: u64,
    roads: u64,
    consumers: Vec<Consumer>,
    utilities: Shared<Utilities>,
    soil: Soil,
    dryness: f64,
    groundwater: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cleared {
    Road(RoadKind),
    /// What it was used for.
    Building(ZoneKind),
    Zone(ZoneKind),
    Park(ParkKind),
    Hotel(HotelKind),
    Stadium,
    College,
    Library,
    Shelter,
    Cemetery,
    Crematorium,
    HeatPlant,
    Stop,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClearRefusal {
    Nothing,
    /// Something beside the road would have none left.
    RequiredFrontage,
    /// It is a protected building.
    Protected,
    /// A line would have only one stop left.
    NeededByLine,
    /// Owners get money for their building.
    InsufficientFunds,
    Survey(SurveyRefusal),
}

impl From<SurveyRefusal> for ClearRefusal {
    fn from(refusal: SurveyRefusal) -> Self {
        Self::Survey(refusal)
    }
}

#[derive(Clone, Debug)]
pub struct City {
    pub tick: u64,
    /// Not saved.
    journal: Journal,
    /// Who does the work of a tick. Not saved, as it is the same work for any number.
    cores: Workers,
    pub world: World,
    pub treasury: Treasury,
    renewal: RenewalReport,
    papers: Shared<Papers>,
    // A background tick can share the survey with the displayed city. A new
    // survey replaces both parts together, leaving any previous copy intact.
    parcels: Arc<CadastralGraph>,
    plots: Arc<Plots>,
    /// Not saved.
    rooms: Arc<Rooms>,
    drafts: Drafts,
    roads: Shared<Roads>,
    zones: Shared<Zones>,
    buildings: Buildings,
    utilities: Shared<Utilities>,
    services: Shared<Services>,
    parks: Parks,
    hotels: Hotels,
    transit: Transit,
    parking: Parking,
    tolls: Tolls,
    bonds: Bonds,
    elections: Elections,
    water_charges: WaterCharges,
    sewage_charges: SewageCharges,
    carbon: Carbon,
    cooling_centers: CoolingCenters,
    difficulty: Difficulty,
    is_saving_water: bool,
    water_reuse: bool,
    /// Whether factories have to filter what they emit.
    has_factory_filters: bool,
    minimum_wage: Option<MinimumWage>,
    storm_crews: StormCrews,
    flood_barriers: FloodBarriers,
    flood_insurance: FloodInsurance,
    reconstruction: Reconstruction,
    evictions: Evictions,
    wealth_years: WealthYears,
    mobility: Mobility,
    profit_tax: ProfitTax,
    rent_assistance: RentAssistance,
    rent_limit: RentLimit,
    heritage: Heritage,
    rescue: Rescue,
    press: Press,
    public_homes: PublicHomes,
    flu: Shared<Flu>,
    justice: Justice,
    school_attendance: Attendance,
    subsidies: Subsidies,
    emission_tax: EmissionTax,
    reversals: Reversals,
    appeals: Appeals,
    leaving: Shared<Leaving>,
    /// Small systems that are all of one shape.
    features: features::Features,
    chronicle: Chronicle,
    research: Research,
    culture: Culture,
    credit_history: CreditHistory,
    advertising: Advertising,
    nearness: Nearness,
    utility_board: UtilityBoard,
    opening_hours: OpeningHours,
    reserve_fund: ReserveFund,
    air: Air,
    soil: Soil,
    areas: Areas,
    /// What can be in the city.
    definitions: &'static Definitions,
    promise: Option<Promise>,
    family_allowance: FamilyAllowance,
    /// Whether the city holds a market each winter.
    winter_market: bool,
    /// Whether parks have light at night.
    park_lights: bool,
    specialties: Specialties,
    pensions: Pensions,
    reputations: Reputations,
    long_illness: Shared<LongIllness>,
    goals: Goals,
    grants: Grants,
    petitions: Petitions,
    protests: Protests,
    casualties: Option<Casualties>,
    inspections: Inspections,
    oversight: Oversight,
    festivals: Festivals,
    stadium: Option<Stadium>,
    pub(crate) training: Training,
    libraries: Libraries,
    shelters: Shelters,
    funerals: Shared<Funerals>,
    heating: Heating,
    heat_pass: HeatPass,
    /// What everyone thinks, while a month ends and many ask.
    poll: Option<opinion::Poll>,
    /// What was planned when utilities were rated, until water flows.
    water_plan: Option<WaterPlan>,
    /// So that the way of water and sewage is only looked for when something changed.
    last_water: LastFlow,
    last_sewage: LastFlow,
    /// Zoning rules that parcels have of their own, by parcel.
    parcel_rules: BTreeMap<String, SavedParcelRules>,
    /// Always built from `roads`, as are the groups.
    network: Arc<Network>,
    road_groups: Shared<RoadGroups>,
    junctions: Junctions,
    traffic: Traffic,
    field_services: FieldServices,
    obstructions: Obstructions,
    pavement: Shared<Pavement>,
    /// How long each carriageway takes with its traffic, in ticks.
    street_ticks: Shared<Vec<f64>>,
    /// The same with obstructions. Infinite if it is closed.
    street_costs: Shared<Vec<f64>>,
    routing: Shared<Routing>,
    /// From the last tick, so its carriageways may be gone.
    traffic_report: TrafficReport,
    travel: Travel,
    /// From the last tick.
    travel_report: TravelReport,
    /// What buildings needed from services when that was last measured, by cell.
    needs: Shared<HashMap<usize, Needs>>,
    /// How well services reached them then.
    access: Shared<HashMap<usize, Access>>,
    /// What that made of their neighborhoods.
    quality: Shared<HashMap<usize, Quality>>,
    schooling: Schooling,
    /// `None` until services are measured for the first time after a load.
    classes: Option<Classes>,
    /// Who went to which school when that was last measured. Some of the buildings may be gone.
    school_runs: Option<Vec<SchoolRun>>,
    /// The same for older children. Unknown until it is measured.
    high_schooling: Option<Schooling>,
    /// What facilities do for how much need, by cell. Unknown until it is measured.
    work: HashMap<usize, Work>,
    /// What each department but schools did not get done, as last measured.
    unserved: Vec<(Department, Unserved)>,
    /// How much waste there was in the last service round.
    generated_waste: f64,
    supply: Shared<Supply>,
    /// Not saved.
    passes: Shared<Passes>,
    residents: Shared<Residents>,
    households: Households,
    economy: Economy,
    /// Empty until someone quotes prices.
    /// Shared by copies, as it is made anew when prices change.
    market: Shared<Market>,
    outlook: Shared<HousingOutlook>,
    taxes: Taxes,
    policy: Policy,
    old_waste: Shared<OldWaste>,
    conditions: Conditions,
    developers: Developers,
    /// Not saved.
    auction: Auction,
    property: Shared<Property>,
    /// The homes in all buildings, and the tick when they were counted.
    units: Option<(u64, Vec<Units>)>,
    /// Not saved.
    calm: Option<travel::CalmGroups>,
}

impl City {
    /// Reads a save file. Its drainage is kept as saved, not worked out again.
    pub fn load(save: &[u8]) -> Result<Self, CityError> {
        let mut saved = import_city_save_json(save)?;
        let mods = std::mem::take(&mut saved.mods);
        let definitions = Definitions::load(mods).map_err(CityError::Mods)?;
        let now = saved.land.tick;
        let features = features::Features::load(&mut saved, now)?;
        let world = load_world(saved.land.mirror.world.snapshot(), saved.land.earthworks)?;
        let roads = Roads::load(&saved.roads, &world)?;
        let mut network = Network::build(&roads, world.terrain().grid.width);
        network.restore_bans(&saved.private_car_left_turn_bans)?;
        let mut junctions = Junctions::load(saved.junctions, &network)?;
        junctions.restore_old_queues(&saved.old_queues, &network, |name| {
            let cars = &saved.traffic.vehicles;
            if let Some(car) = cars.iter().find(|it| it.id == name) {
                return Some(
                    car.edge_ids
                        .get(car.current_edge_index + 1)
                        .map(String::as_str),
                );
            }
            let vehicles = &saved.field_services.vehicles;
            let vehicle = vehicles.iter().find(|it| it.id == name)?;
            let route = match vehicle.state {
                SavedDuty::Returning => &vehicle.return_edge_ids,
                _ => &vehicle.edge_ids,
            };
            Some(
                route
                    .get(vehicle.current_edge_index + 1)
                    .map(String::as_str),
            )
        })?;
        let traffic = Traffic::load(saved.traffic, &network)?;
        let zones = Zones::load(&saved.zones, &world, &roads)?;
        let parcels = saved.land.mirror.cadastre;
        let grid = &world.terrain().grid;
        let nearness = Nearness::load(*grid, saved.nearness)?;
        let plots = Plots::new(&parcels, grid)?;
        let unknown = |id: &str| definitions.building(id).is_none();
        let mut kinds = saved.lot_buildings.iter().map(|it| &it.definition_id);
        if let Some(id) = kinds.find(|it| unknown(it)) {
            return Err(CityError::UnknownBuilding(id.clone()));
        }
        let mut buildings = Buildings::load(
            saved.lot_buildings,
            saved.buildings,
            saved.building_identity,
            definitions,
            grid,
            &parcels,
        )?;
        buildings.identify(&parcels, &plots, grid.width)?;
        let utilities = Utilities::load(saved.utilities, grid, saved.land.tick)?;
        let services = Services::load(saved.services, grid)?;
        let areas = Areas::load(saved.areas, grid.len())?;
        let check_school_boundary = areas.has_school_districts();
        let is_known = |home: usize, school: usize| {
            let permitted = !check_school_boundary
                || areas.school_district(home) == areas.school_district(school);
            let school = services.at(school).map(|at| &services.list()[at]);
            permitted
                && buildings.on_lots().contains_key(&home)
                && school.is_some_and(|it| it.definition.department == Department::Education)
        };
        let school_runs = saved.school_runs.as_deref();
        let school_runs = school_runs
            .map(|it| crate::school_runs::load(it, *grid, is_known))
            .transpose()?;
        let mut parcel_rules = BTreeMap::new();
        for mut rules in saved.parcel_rules {
            rules.overlay_ids.sort();
            rules.overlay_ids.dedup();
            let id = rules.parcel_id.clone();
            let is_known = parcels.get_parcel(&id).is_some();
            if !is_known || parcel_rules.insert(id, rules).is_some() {
                return Err(CityError::ZoningRules);
            }
        }
        let with_ledgers = lines_with_ledgers(&saved.transit.operations);
        let position = |cell: usize| [cell % grid.width, cell / grid.width].map(|at| at as f64);
        let transit = Transit::load(
            saved.transit,
            &Land {
                grid,
                network: &network,
                is_buildable: &|cell| {
                    let [x, y] = position(cell);
                    world.buildable_cell(x, y).is_some()
                },
                is_taken: &|cell| {
                    zones.cells()[cell].is_some()
                        || buildings.on_lots().contains_key(&cell)
                        || services.at(cell).is_some()
                        || utilities.is_at(cell)
                },
            },
        )?;
        let parks = Parks::load(&saved.parks, &world, &roads, &zones, |cell| {
            buildings.on_lots().contains_key(&cell)
                || services.at(cell).is_some()
                || utilities.is_at(cell)
                || transit.is_at(cell)
        })?;
        let hotels = Hotels::load(saved.hotels, &world, &roads, &zones, |cell| {
            buildings.on_lots().contains_key(&cell)
                || services.at(cell).is_some()
                || utilities.is_at(cell)
                || transit.is_at(cell)
                || parks.at(cell).is_some()
        })?;
        let is_taken = |cell| {
            buildings.on_lots().contains_key(&cell)
                || services.at(cell).is_some()
                || utilities.is_at(cell)
                || transit.is_at(cell)
                || parks.at(cell).is_some()
                || hotels.at(cell).is_some()
        };
        let tick = saved.land.tick;
        let stadium = Stadium::load(saved.stadium, &world, &roads, &zones, is_taken, tick)?;
        let is_taken =
            |cell| is_taken(cell) || stadium.as_ref().is_some_and(|it| it.cell() == cell);
        let training = Training::load(saved.training, &world, &roads, &zones, is_taken)?;
        let is_taken =
            |cell| is_taken(cell) || training.college().is_some_and(|it| it.cell == cell);
        let libraries = Libraries::load(&saved.libraries, &world, &roads, &zones, is_taken)?;
        let research = Research::load(saved.research, training.college().is_some())?;
        let is_taken = |cell| is_taken(cell) || libraries.at(cell).is_some();
        let shelters = Shelters::load(&saved.shelters, &world, &roads, &zones, is_taken)?;
        let is_taken = |cell| is_taken(cell) || shelters.at(cell).is_some();
        let funerals = Funerals::load(saved.funerals, &world, &roads, &zones, is_taken, tick)?;
        let is_taken = |cell| is_taken(cell) || funerals.at(cell).is_some();
        let heating = Heating::load(saved.heating, &world, &roads, &zones, is_taken)?;
        let reached = Reached::load(*grid, saved.reached)?;
        let travel = Travel::load(saved.travel, reached, &network, saved.land.tick)?;
        let travel_report = travel.report(&transit, |line| with_ledgers.contains(&line));
        let parking = Parking::load(saved.parking, grid, roads.cells())?;
        let bonds = Bonds::load(&saved.bonds)?;
        let water_charges = WaterCharges::load(saved.water_charges)?;
        let sewage_charges = SewageCharges::load(saved.sewage_charges)?;
        let carbon = Carbon::load(saved.carbon, saved.land.tick)?;
        let cooling_centers = CoolingCenters::load(saved.cooling_centers)?;
        let storm_crews = StormCrews::load(saved.storm_crews)?;
        let flood_barriers = FloodBarriers::load(saved.flood_barriers)?;
        let (flood_insurance, reconstruction, inspections) = {
            let standing = buildings.standing().iter();
            let names: HashSet<_> = standing.map(|it| it.id.as_str()).collect();
            let is_building = |id: &str| names.contains(id);
            (
                FloodInsurance::load(saved.flood_insurance, saved.land.tick, is_building)?,
                Reconstruction::load(saved.reconstruction, saved.land.tick, is_building)?,
                Inspections::load(saved.inspections, saved.land.tick, is_building)?,
            )
        };
        let oversight = Oversight::load(saved.oversight, saved.land.tick)?;
        let profit_tax = ProfitTax::load(saved.profit_tax)?;
        let rent_assistance = RentAssistance::load(saved.rent_assistance)?;
        let press = Press::load(saved.press, saved.land.tick)?;
        let rescue = Rescue::load(saved.rescue, saved.land.tick)?;
        let mut rent_limit = RentLimit::load(saved.rent_limit, grid, saved.land.tick)?;
        let flu = Flu::load(saved.flu, &world)?;
        let justice = Justice::load(saved.justice)?;
        let school_attendance = Attendance::load(saved.attendance)?;
        let subsidies = Subsidies::load(saved.subsidies)?;
        let appeals = Appeals::load(saved.appeals, saved.land.tick)?;
        let chronicle = Chronicle::load(saved.chronicle, saved.land.tick)?;
        let cells = roads.cells().len();
        let leaving = Leaving::load(saved.leaving, saved.land.tick, cells)?;
        let specialties = Specialties::load(saved.specialties)?;
        let pensions = Pensions::load(saved.pensions)?;
        let emission_tax = EmissionTax::load(saved.emission_tax)?;
        let long_illness = LongIllness::load(saved.long_illness, &world)?;
        let goals = Goals::load(saved.goals, saved.land.tick)?;
        if goals.market_street_won_at.is_some()
            && saved.land.mirror.world.snapshot().scenario_id.as_deref()
                != Some(crate::goals::MARKET_STREET_ID)
        {
            return Err(CityError::Goals);
        }
        let grants = Grants::load(saved.grants, saved.land.tick)?;
        let festivals = Festivals::load(saved.festivals, &parks, &world, saved.land.tick)?;
        let tolls = Tolls::load(saved.tolls, grid, roads.cells())?;
        let places = Places {
            grid,
            network: &network,
            services: &services,
        };
        let mirror = &saved.land.mirror.world;
        let field_services =
            FieldServices::load(saved.field_services, &places, &buildings, mirror)?;
        let districts = field_services.districts.names.len();
        let petitions = Petitions::load(saved.petitions, saved.land.tick, districts)?;
        let culture = Culture::load(saved.culture, districts)?;
        let protests = Protests::load(saved.protests, saved.land.tick, districts)?;
        let casualties = saved.casualties.map(|it| {
            let is_a = |kind| {
                let known = field_services.emergencies();
                move |name: &str| known.get(name).is_some_and(|it| it.kind == kind)
            };
            let [hurt, fires] = [EmergencyKind::Medical, EmergencyKind::Fire];
            Casualties::load(it, saved.land.tick, is_a(hurt), is_a(fires))
        });
        let casualties = casualties.transpose()?;
        let obstructions = Obstructions::load(saved.obstructions, &network)?;
        let pavement = Pavement::load(&saved.wear.unwrap_or_default(), &network)?;
        if !field_services.fits(&obstructions, &network) {
            return Err(CityError::Obstructions);
        }
        let economy = Economy::load(
            saved.businesses,
            *grid,
            &network,
            &buildings,
            &sites(&buildings, grid.width),
            services.resident_staff() + libraries.staff() + shelters.staff() + funerals.staff(),
            definitions,
        )?;
        let mut traffic = traffic;
        let mut loads = field_services.responders().loads(&network);
        add_loads(&mut loads, &transit.loads(&network));
        add_loads(&mut loads, &economy.loads(&network));
        traffic.refresh(&network, &loads);
        let access = by_cell(saved.access, grid);
        let needs = by_cell(saved.needs, grid);
        let public_homes = PublicHomes::load(saved.public_homes, &world, |cell| {
            let building = buildings.on_lots().get(&cell);
            building.is_some_and(|it| it.definition.zone == ZoneKind::Residential)
        })?;
        rent_limit.load_covenants(saved.rent_covenants, saved.land.tick, |id| {
            buildings.cell_of(id).is_some_and(|cell| {
                !public_homes.is_at(cell)
                    && buildings
                        .by_id(id)
                        .is_some_and(|it| it.definition.has_homes())
            })
        })?;
        if buildings.assessments().any(|cell| public_homes.is_at(cell)) {
            return Err(InvalidBuilding.into());
        }
        let heritage = Heritage::load(saved.heritage, &world, saved.land.tick, |cell| {
            let building = buildings.on_lots().get(&cell);
            building.is_some_and(|it| it.status == LotBuildingStatus::Occupied)
        })?;
        let room = |cell| room_at(&buildings, &public_homes, cell);
        let last_tick = saved.land.tick;
        // Names and faces follow from the seed.
        let seed = saved.seed as u32;
        let (residents, households) = match saved.people {
            SavedPeople::Persons(people) => {
                let is_firm = |number| economy.knows_firm(number);
                let residents = Residents::load(people.relocations).ok_or(CityError::People)?;
                let mut households =
                    Households::load(&people, seed, grid, last_tick, room, is_firm)?;
                // Older versions of the game let people work in buildings that were gone.
                households.dismiss(last_tick, |firm| !economy.is_open(firm));
                (residents, households)
            }
            SavedPeople::Counts(counts) => {
                let totals = counts.housing.as_ref().map(|it| it.totals);
                let residents = Residents::load(totals.unwrap_or_default());
                let residents = residents.ok_or(CityError::People)?;
                let mut households = old_people::settle(&counts, seed, grid, last_tick, room)?;
                let jobs = {
                    let workers = households.workers(place_in(grid.width), &Workers::default());
                    economy.staff(workers, place_in(grid.width))
                };
                households.hire(&jobs, last_tick);
                if let Some(saved) = &counts.unemployment {
                    old_people::remember_unemployment(&mut households, saved, last_tick)?;
                }
                (residents, households)
            }
        };
        let mut housed = households.housed().keys();
        if housed.any(|it| it.band != Band::Lower && public_homes.is_at(it.address.cell)) {
            return Err(CityError::PublicHomes);
        }
        let finances = saved.finances;
        let policy = finances.policy.map_or(Ok(Policy::default()), Policy::new);
        let developers = match saved.developers {
            Some(market) => Developers::load(market, grid, &buildings)?,
            None => Developers::default(),
        };
        let quality = saved.quality.into_iter();
        let quality = quality.map(|(name, saved)| (name, saved.quality));
        let tick = saved.land.tick;
        let has_ledger = saved.property.ledger.is_some();
        let property = Property::load(saved.property, &developers, grid, &parcels, tick as i64)?;
        let traffic_report = traffic.report(&network);
        let conditions = Conditions {
            waste: finances.waste,
            service_quality: finances.service_quality,
            demand: finances.demand,
            revenue: finances.revenue,
            settlement: finances.settlement,
        };
        let taxes = Taxes::new(finances.tax_rates)?;
        let elections = Elections::load(
            &saved.elections,
            saved.referendums,
            saved.council_leader,
            tick,
            &taxes,
        )?;
        let elections = elections.with_charter(saved.charter_adopted, tick)?;
        let elections = elections.with_council_bond_vote(saved.council_bond_vote, tick)?;
        if elections.open_seat_due()
            && saved.promise.is_some_and(|p| {
                elections
                    .results()
                    .last()
                    .is_some_and(|last| p.tick >= last.tick)
            })
        {
            return Err(InvalidPromise.into());
        }
        let elections = elections.with_campaign(saved.campaign, saved.opponent, tick)?;
        let names = &field_services.districts.names;
        let reputations = Reputations::load(saved.reputations, names)?;
        let mut city = Self {
            renewal: RenewalReport::default(),
            papers: Shared::from(Papers {
                seed: saved.seed,
                rng_state: saved.rng_state,
                speed: saved.speed,
                last_settlement: finances.last_settlement,
                map: MapOrigin::of(mirror.snapshot()),
            }),
            property: property.into(),
            units: None,
            calm: None,
            needs: needs.into(),
            access: access.into(),
            quality: by_cell(quality.collect(), grid).into(),
            schooling: saved.schooling,
            classes: None,
            school_runs,
            high_schooling: None,
            work: HashMap::new(),
            unserved: Vec::new(),
            generated_waste: saved.generated_waste,
            passes: Passes::default().into(),
            supply: Shared::from(Supply {
                power: saved.supply.power,
                water: saved.supply.water,
                buildings: by_cell(saved.supply.per_building, grid),
            }),
            residents: residents.into(),
            households,
            economy,
            market: Shared::default(),
            outlook: HousingOutlook::default().into(),
            taxes,
            policy: policy?,
            old_waste: OldWaste::load(&finances.waiting_waste, grid)?.into(),
            conditions,
            developers,
            auction: Auction::default(),
            tick: saved.land.tick,
            journal: Journal::default(),
            cores: Workers::default(),
            road_groups: RoadGroups::build(&roads, *grid).into(),
            roads: roads.into(),
            zones: zones.into(),
            buildings,
            utilities: utilities.into(),
            services: services.into(),
            parks,
            hotels,
            transit,
            parking,
            tolls,
            bonds,
            elections,
            water_charges,
            sewage_charges,
            carbon,
            cooling_centers,
            difficulty: saved.difficulty,
            is_saving_water: saved.is_saving_water,
            water_reuse: saved.water_reuse,
            has_factory_filters: saved.has_factory_filters,
            minimum_wage: saved.minimum_wage,
            storm_crews,
            flood_barriers,
            flood_insurance,
            reconstruction,
            evictions: Evictions::load(saved.evictions, saved.land.tick)?,
            wealth_years: WealthYears::load(saved.wealth, saved.land.tick)?,
            mobility: Mobility::load(saved.mobility)?,
            profit_tax,
            rent_assistance,
            rent_limit,
            heritage,
            rescue,
            press,
            public_homes,
            flu: flu.into(),
            justice,
            school_attendance,
            subsidies,
            emission_tax,
            reversals: Reversals::default(),
            appeals,
            leaving: leaving.into(),
            features,
            chronicle,
            research,
            culture,
            credit_history: CreditHistory::load(saved.credit_history)?,
            advertising: Advertising::load(saved.advertising)?,
            nearness,
            utility_board: UtilityBoard::load(saved.utility_board, tick)?,
            opening_hours: saved.opening_hours,
            reserve_fund: ReserveFund::load(saved.reserve_fund)?,
            air: Air::load(saved.air, *grid)?,
            soil: Soil::load(saved.soil, *grid)?,
            areas,
            definitions,
            promise: crate::promises::load(saved.promise, tick)?,
            family_allowance: FamilyAllowance::load(saved.family_allowance)?,
            winter_market: saved.winter_market,
            park_lights: saved.park_lights,
            specialties,
            pensions,
            reputations,
            long_illness: long_illness.into(),
            goals,
            grants,
            petitions,
            protests,
            casualties,
            inspections,
            oversight,
            festivals,
            stadium,
            training,
            libraries,
            shelters,
            funerals: funerals.into(),
            heating,
            heat_pass: HeatPass::default(),
            poll: None,
            water_plan: None,
            last_water: LastFlow::default(),
            last_sewage: LastFlow::default(),
            parcel_rules,
            junctions,
            traffic,
            field_services,
            street_ticks: Shared::default(),
            street_costs: Shared::default(),
            routing: Routing::load(saved.routing).into(),
            obstructions,
            pavement: pavement.into(),
            traffic_report,
            travel_report,
            travel,
            network: Arc::new(network),
            world,
            parcels: Arc::new(parcels),
            plots: Arc::new(plots),
            rooms: Arc::default(),
            drafts: Drafts::default(),
            treasury: saved.treasury.into(),
        };
        city.tell_services_their_power();
        city.reversals = Reversals::load(saved.reversals, tick, &city.rules_of_now())?;
        city.services.set_local_funding(city.areas.funding());
        city.measure_streets(&city.obstructions.effects(&city.network, tick));
        if !city.has_known_owners() {
            return Err(CityError::Property);
        }
        let prices = saved.home_prices.as_ref();
        let market = prices.map(|it| {
            let home_at = |cell| {
                let building = city.buildings.on_lots().get(&cell);
                let definition = building.map(|it| it.definition);
                definition.filter(|it| it.has_homes())
            };
            Market::load(it, city.world.terrain().grid, home_at, |cell| {
                city.public_homes.is_at(cell)
            })
        });
        match market.transpose()? {
            Some(market) => city.recall_prices(market),
            None => city.look_around(),
        }
        if !has_ledger {
            // Everyone gets an account.
            city.run_property_month(tick);
        }
        Ok(city)
    }

    /// Actual spending authority for new roads and bridges in the current accounting month.
    pub fn road_appropriation(&self) -> Option<crate::treasury::RoadAppropriation> {
        self.treasury.road_appropriation(self.tick)
    }

    /// Adopts or removes the optional monthly construction limit before spending begins.
    fn do_set_road_appropriation(
        &mut self,
        limit_cents: Option<u64>,
    ) -> Result<(), crate::treasury::AppropriationRefusal> {
        self.treasury.set_road_appropriation(self.tick, limit_cents)
    }

    /// Builds a road along a path and returns its cost. Zones under it go, and
    /// the parcels are surveyed again.
    fn do_build_road(
        &mut self,
        path: &[(f64, f64)],
        kind: RoadKind,
    ) -> Result<f64, BuildRoadRefusal> {
        let grid = &self.world.terrain().grid;
        let cells: Vec<_> = path
            .iter()
            .filter_map(|&(x, y)| grid.cell_at(x, y))
            .collect();
        if cells.iter().any(|&cell| self.is_occupied(cell)) {
            return Err(BuildRoadRefusal::Occupied);
        }
        self.edit_land(|city| {
            let cost = city
                .roads
                .place(path, kind, &city.world, &mut city.treasury, city.tick)
                .map_err(BuildRoadRefusal::Road)?;
            for cell in cells {
                city.zones.clear(cell);
            }
            Ok(cost)
        })
    }

    /// Whether the road there crosses water.
    pub fn is_bridge(&self, cell: usize) -> bool {
        self.roads.cells()[cell].is_some() && self.world.is_water(cell)
    }

    /// Bulldozes the road, building, transit stop, park, hotel, stadium, college, library,
    /// shelter, heating plant or zone at a cell of the map, whichever it has first.
    pub fn clear(&mut self, cell: usize) -> Result<Cleared, ClearRefusal> {
        if self.roads.cells()[cell].is_some() && self.is_required_frontage(cell) {
            return Err(ClearRefusal::RequiredFrontage);
        }
        if self.roads.cells()[cell].is_none() && self.buildings.on_lots().contains_key(&cell) {
            return self.clear_building(cell);
        }
        if let Some(stop) = self.transit.stop_at(cell) {
            let is_gone = self.transit.remove_stop(stop, self.tick);
            return is_gone
                .then_some(Cleared::Stop)
                .ok_or(ClearRefusal::NeededByLine);
        }
        if let Some(kind) = self.parks.remove(cell) {
            self.festivals.cancel_at(cell);
            return Ok(Cleared::Park(kind));
        }
        if let Some(kind) = self.hotels.remove(cell) {
            return Ok(Cleared::Hotel(kind));
        }
        if self.has_stadium_at(cell) {
            self.stadium = None;
            return Ok(Cleared::Stadium);
        }
        if self.has_college_at(cell) {
            self.training.close();
            self.research.fund(Effort::None);
            return Ok(Cleared::College);
        }
        if self.libraries.close(cell).is_some() {
            return Ok(Cleared::Library);
        }
        if self.shelters.close(cell).is_some() {
            return Ok(Cleared::Shelter);
        }
        if let Some(kind) = self.funerals.close(cell) {
            return Ok(match kind {
                crate::funerals::Kind::Cemetery => Cleared::Cemetery,
                crate::funerals::Kind::Crematorium => Cleared::Crematorium,
            });
        }
        if self.heating.remove(cell) {
            return Ok(Cleared::HeatPlant);
        }
        self.edit_land(|city| {
            if let Some(kind) = city.roads.remove(cell) {
                Ok(Cleared::Road(kind))
            } else if let Some(kind) = city.zones.clear(cell) {
                Ok(Cleared::Zone(kind.kind()))
            } else {
                Err(ClearRefusal::Nothing)
            }
        })
    }

    /// Closes the firm of a building that is gone. Its workers look for other work.
    fn close_firm(&mut self, cell: usize) {
        self.economy.forget_building(cell, self.tick);
        let economy = &self.economy;
        self.households
            .dismiss(self.tick, |firm| !economy.is_open(firm));
    }

    /// The parcels stay as they are.
    fn clear_building(&mut self, cell: usize) -> Result<Cleared, ClearRefusal> {
        if self.heritage.at(cell).is_some() {
            return Err(ClearRefusal::Protected);
        }
        let mut buildings = self.buildings.clone();
        let removed = buildings.remove(cell).ok_or(ClearRefusal::Nothing)?;
        let map_width = self.world.terrain().grid.width;
        buildings
            .settle(&self.parcels, &self.plots, map_width)
            .map_err(SurveyRefusal::Invalid)?;
        self.compensate(cell)?;
        self.buildings = buildings;
        // Bulldozing can change homes while the city stays on the same tick.
        self.units = None;
        self.public_homes.remove(cell);
        self.release_land();
        self.field_services
            .forget_building(cell, &mut self.junctions);
        self.residents.displace(&mut self.households, cell);
        self.close_firm(cell);
        let ended = self.developers.abandon(cell);
        let was_unfinished = removed.status == LotBuildingStatus::Construction;
        self.property.end_projects(
            ended.as_slice(),
            was_unfinished,
            &self.developers,
            self.tick as i64,
        );
        Ok(Cleared::Building(removed.definition.zone))
    }

    /// Builds a utility at these coordinates and pays for it.
    fn do_place_utility(
        &mut self,
        kind: UtilityKind,
        x: f64,
        y: f64,
    ) -> Result<(), PlaceUtilityRefusal> {
        let cell = self.world.terrain().grid.cell_at(x, y);
        if cell.is_some_and(|cell| self.zones.cells()[cell].is_some()) {
            return Err(PlaceUtilityRefusal::Zoned);
        }
        if cell.is_some_and(|cell| {
            self.transit.is_at(cell)
                || self.services.at(cell).is_some()
                || self.parks.at(cell).is_some()
                || self.hotels.at(cell).is_some()
                || self.has_stadium_at(cell)
                || self.has_college_at(cell)
                || self.libraries.at(cell).is_some()
                || self.shelters.at(cell).is_some()
                || self.funerals.at(cell).is_some()
                || self.heating.is_at(cell)
                || self.buildings.on_lots().contains_key(&cell)
        }) {
            return Err(PlaceUtilityRefusal::Occupied);
        }
        if !self.utilities.has_names_left() {
            return Err(PlaceUtilityRefusal::NoNamesLeft);
        }
        let cell = self
            .world
            .buildable_cell(x, y)
            .ok_or(PlaceUtilityRefusal::Unbuildable)?;
        if self.roads.cells()[cell].is_some() {
            return Err(PlaceUtilityRefusal::OnRoad);
        }
        if self.utilities.is_at(cell) {
            return Err(PlaceUtilityRefusal::Taken);
        }
        if self.road_groups.beside(cell).is_empty() {
            return Err(PlaceUtilityRefusal::NoRoadBeside);
        }
        self.treasury
            .try_debit(kind.construction_cost(), format!("Build {}", kind.name()))
            .map_err(|_| PlaceUtilityRefusal::InsufficientFunds)?;
        self.utilities.add(kind, cell);
        Ok(())
    }

    /// Decides whether the power station at a cell keeps its spare power from
    /// the other groups of roads beside it.
    fn do_isolate_station(&mut self, cell: usize, isolated: bool) -> Result<(), IsolationRefusal> {
        let has_others = self.road_groups.beside(cell).len() > 1;
        let station = self
            .utilities
            .power_station_at(cell)
            .ok_or(IsolationRefusal::NoStation)?;
        if isolated && !station.is_isolated && !has_others {
            return Err(IsolationRefusal::NothingToIsolate);
        }
        if station.is_isolated != isolated {
            station.is_isolated = isolated;
            self.forget_stations();
        }
        Ok(())
    }

    /// The plan of this tick, if there was one and everything that it depends on is as it was.
    fn known_water_plan(&mut self, consumers: &[Consumer]) -> Option<WaterPass> {
        let known = self.water_plan.take()?;
        let is_same = known.basis == self.water_basis(consumers);
        is_same.then_some(known.pass)
    }

    fn water_basis(&self, consumers: &[Consumer]) -> WaterBasis {
        WaterBasis {
            tick: self.tick,
            roads: self.roads.revision(),
            consumers: consumers.to_vec(),
            utilities: self.utilities.clone(),
            soil: self.soil.clone(),
            dryness: self.dryness(),
            groundwater: self.groundwater().units(),
        }
    }

    /// How much water plants would send to the buildings in use.
    fn plan_water(&mut self, consumers: &[Consumer]) -> WaterPass {
        let mut last = std::mem::take(&mut self.last_water);
        let pass = self.water_after(&mut last, consumers);
        self.last_water = last;
        pass
    }

    fn water_after(&self, last: &mut LastFlow, consumers: &[Consumer]) -> WaterPass {
        water::plan(
            &self.utilities,
            (&self.roads, &self.road_groups),
            &self.sources(self.dryness()),
            consumers,
            last,
        )
    }

    /// Whether plants return advanced-treated effluent to their own tanks.
    pub fn reuses_water(&self) -> bool {
        self.water_reuse
    }

    fn do_set_water_reuse(&mut self, reuse: bool) {
        self.water_reuse = reuse;
    }

    /// Lets water flow, and what comes back.
    fn pump(&mut self, consumers: &[Consumer]) -> (WaterPass, SewagePass) {
        let known = self.known_water_plan(consumers);
        let mut water = known.unwrap_or_else(|| self.plan_water(consumers));
        let mut sewage = sewage::plan(
            &self.utilities,
            (&self.roads, &self.road_groups),
            consumers,
            &water,
            self.world.terrain().grid.width,
            &mut self.last_sewage,
        );
        let plants = self.utilities.of_kind_mut(UtilityKind::Water);
        for ((plant, water), sewage) in plants
            .into_iter()
            .zip(&mut water.facilities)
            .zip(&mut sewage.facilities)
        {
            if self.water_reuse {
                // Only treated effluent can enter the tank, after this pass supplied customers.
                sewage.reclaimed_units = sewage::reclaim(sewage.treated_units, water.storage_units);
                water.storage_units += sewage.reclaimed_units;
            }
            plant.stored_water = water.storage_units;
            plant.queued_sewage = sewage.pending_units;
        }
        let flooded = self.flooded();
        for building in &sewage.buildings {
            let spilled = building.inflow_units - building.collected_units;
            // Floods push up what is in the sewers.
            let pushed = if floods::is_deep(&flooded, building.cell) {
                building.collected_units * FLOODED_SEWERS
            } else {
                0
            };
            self.soil.soak(building.cell, spilled + pushed);
        }
        (water, sewage)
    }

    /// Lets water flow. What arrived counts until the utilities are rated again.
    fn supply_water(&mut self) {
        let consumers = self.consumers();
        let (water, sewage) = self.pump(&consumers);
        self.apply_water_rating(&water);
        self.remember_water(water, sewage);
    }

    /// Records the water delivered by an authoritative plan or committed pass.
    fn apply_water_rating(&mut self, water: &WaterPass) {
        let demand = total(water.buildings.iter().map(|it| it.demand_units as f64));
        let served = water.delivered_units as f64;
        self.supply.water = SupplyTotals {
            production: water.production_units as f64,
            demand,
            served,
            unserved: f64::max(0.0, demand - served),
            service_ratio: if demand == 0.0 { 1.0 } else { served / demand },
        };
        let before = &self.supply.buildings;
        let buildings = water.buildings.iter().map(|building| {
            let power = before.get(&building.cell).map_or(0.0, |it| it.power);
            let water = building.ratio;
            (building.cell, Supplied { power, water })
        });
        self.supply.buildings = buildings.collect();
    }

    /// Rates power and previews the same water allocator used by the next pumping pass.
    /// Planning changes no tanks, wastewater queues or bills.
    fn rate_utilities(&mut self, consumers: &[Consumer]) -> WaterPass {
        let heated = self.send_heat(consumers);
        let mut last = std::mem::take(&mut self.last_water);
        // Waterworks do not need the power, so nobody waits for the other.
        let (rating, water) = self.cores.both(
            || {
                rate(
                    &self.utilities,
                    (&self.roads, &self.road_groups),
                    &heated,
                    self.tick,
                    self.skies(),
                )
            },
            || self.water_after(&mut last, consumers),
        );
        self.last_water = last;
        let buildings = rating.buildings.iter().map(|building| {
            let &BuildingRating { cell, power, water } = building;
            (cell, Supplied { power, water })
        });
        self.supply = Shared::from(Supply {
            power: rating.power,
            water: rating.water,
            buildings: buildings.collect(),
        });
        self.feel_cold(consumers);
        self.tell_services_their_power();
        self.remember_stations(rating.stations, rating.lines);
        self.apply_water_rating(&water);
        self.water_plan = Some(WaterPlan {
            basis: self.water_basis(consumers),
            pass: water.clone(),
        });
        water
    }

    /// How dirty cells are where sewage soaked into the ground.
    pub fn soil(&self) -> &Soil {
        &self.soil
    }

    /// How much bad air, dirty ground and cold harm those who live in a cell, from 0 to 1.
    pub(super) fn harm_at(&self, cell: usize) -> f64 {
        harm(&self.soil, &self.heating, &self.air, cell)
    }

    /// The end of a month for dirty ground.
    fn wash_soil(&mut self) {
        if self.soil == Soil::default() {
            return;
        }
        let water = &self.world.terrain().surface_water;
        let receiver = &self.world.hydrology().receiver;
        self.soil.pass_month(
            |cell| water[cell] != 0,
            |cell| usize::try_from(receiver[cell]).ok(),
        );
    }

    fn tell_services_their_power(&mut self) {
        let supplied = &self.supply.buildings;
        let share = |cell| supplied.get(&cell).map(|it: &Supplied| it.power);
        self.services.power(share);
    }

    /// The cell at these coordinates, if it is empty and beside a road.
    fn free_cell(&self, x: f64, y: f64) -> Result<usize, PlaceRefusal> {
        let cell = self.world.buildable_cell(x, y);
        let cell = cell.ok_or(PlaceRefusal::Unbuildable)?;
        if self.roads.cells()[cell].is_some() {
            return Err(PlaceRefusal::OnRoad);
        }
        if self.zones.cells()[cell].is_some() || self.is_occupied(cell) {
            return Err(PlaceRefusal::Occupied);
        }
        if self.road_groups.beside(cell).is_empty() {
            return Err(PlaceRefusal::NoRoadBeside);
        }
        Ok(cell)
    }

    /// Opens a service facility at these coordinates and pays for it.
    fn do_place_service(&mut self, kind: ServiceKind, x: f64, y: f64) -> Result<(), PlaceRefusal> {
        if !self.services.has_names_left() {
            return Err(PlaceRefusal::NoNamesLeft);
        }
        let cell = self.free_cell(x, y)?;
        let definition = kind.definition();
        self.treasury
            .try_debit(
                definition.construction_cost,
                format!("Build {}", definition.label),
            )
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.services.add(definition, cell);
        self.field_services.responders.sync(&self.services);
        Ok(())
    }

    /// Builds a park at these coordinates and pays for it.
    fn do_place_park(&mut self, kind: ParkKind, x: f64, y: f64) -> Result<(), PlaceRefusal> {
        let cell = self.free_cell(x, y)?;
        let definition = kind.definition();
        self.treasury
            .try_debit(
                definition.construction_cost,
                format!("Build {}", definition.label),
            )
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.parks.add(kind, cell);
        Ok(())
    }

    /// Pays for a renewal as quoted, if nothing about it has changed. Returns the
    /// cost.
    fn do_renew_service(&mut self, expected: &RenewalQuote) -> Result<f64, RenewalRefusal> {
        let at = self
            .services
            .find(&expected.facility_id)
            .ok_or(RenewalRefusal::Unavailable)?;
        let service = &self.services.list()[at];
        let quote = service
            .renewal(expected.asset)
            .ok_or(RenewalRefusal::Unavailable)?;
        if !quote.eligible {
            return Err(RenewalRefusal::NotNeeded);
        }
        if quote != *expected {
            return Err(RenewalRefusal::QuoteChanged);
        }
        let label = service.definition.label;
        let reason = match quote.asset {
            Asset::Building => format!("Overhaul {label} building"),
            Asset::Fleet => format!("Replace {label} fleet"),
        };
        self.treasury
            .try_debit(quote.cost, reason)
            .map_err(|_| RenewalRefusal::InsufficientFunds)?;
        self.services.renew(at, quote.asset);
        if quote.asset == Asset::Fleet {
            let responders = &mut self.field_services.responders;
            responders.sync_facility(&self.services, at);
        }
        Ok(quote.cost)
    }

    /// The buildings and fleets that need renewal most, in the whole city or in one
    /// district.
    pub fn renewals(&self, district: Option<&str>) -> Renewals {
        let districts = &self.field_services.districts;
        let is_in = |cell: usize, name| {
            districts.by_cell[cell].is_some_and(|district| districts.names[district] == name)
        };
        renewals(&self.services, |cell| {
            district.is_none_or(|name| is_in(cell, name))
        })
    }

    /// Closes an empty landfill if others can take over.
    fn do_close_landfill(&mut self, name: &str) -> Result<(), ClosingRefusal> {
        let at = closable_landfill(name, &self.services, &self.field_services, self.streets())?;
        self.services.remove(at);
        self.field_services.forget_facility(at);
        Ok(())
    }

    /// How each district is served, in the order of their names.
    pub fn district_reports(&self) -> Vec<DistrictReport> {
        let measured = Measured {
            sites: &self.sites(),
            needs: &self.needs,
            access: &self.access,
        };
        district_reports(&measured, &self.services, &self.field_services)
    }

    /// Moves the clock to a tick, then runs a shift at all services if one is due,
    /// and moves patients on. Returns whether there was a shift.
    pub fn run_services(&mut self, tick: u64, unemployed: u64, residents: u64) -> bool {
        self.tick = tick;
        let is_shift = self.services.advance_shift(tick, unemployed, residents);
        if Services::brings_walk_ins(tick) {
            let patients = self.future_patients();
            let specialist_fraction = self.family_doctors().referral_fraction();
            self.services
                .receive_walk_ins(tick, patients, specialist_fraction);
        }
        self.services.advance_patients(tick);
        is_shift
    }

    fn find_needs(
        &self,
        sites: &[Site],
        people: &People,
        at: impl Fn(usize) -> Situation + Sync,
    ) -> Vec<Needs> {
        let mut needs = needs(&self.cores, sites, people, at, |cell| {
            self.access.get(&cell)
        });
        let crime = self.crime();
        for needs in &mut needs {
            needs.police *= crime;
        }
        if let Some(light) = self.light_at_night() {
            for (needs, site) in needs.iter_mut().zip(sites) {
                if site.definition.zone == ZoneKind::Residential {
                    needs.police *= light(site.cell);
                }
            }
        }
        needs
    }

    fn measure(
        &mut self,
        sites: &[Site],
        needs: Vec<Needs>,
        waste: impl Fn(usize) -> f64,
        open_calls: &[f64],
        outcomes: &CallOutcomes,
    ) {
        let streets = self.streets();
        let to_school = self.school_attendance.way_to_school();
        let pupils: Vec<_> = needs.iter().map(|it| it.pupils).collect();
        let places = Served::of(&self.cores, &streets, sites);
        let kind = ServiceKind::ElementarySchool;
        let enrollment = schooling(
            &self.cores,
            streets,
            &self.services,
            kind,
            &places,
            &pupils,
            SchoolAccess::new(to_school, &self.areas),
        );
        let high_schools = self.high_schools(&places);
        let schooling = enrollment.report;
        let Reach {
            access,
            mut work,
            unserved,
        } = access(
            &self.cores,
            streets,
            &self.services,
            &places,
            &needs,
            open_calls,
            &enrollment.access,
        );
        self.schooling = schooling;
        let mut runs = enrollment.runs;
        runs.extend(high_schools.runs);
        self.school_runs = Some(runs);
        let mut classes = enrollment.classes;
        classes.extend(high_schools.classes);
        self.classes = Some(classes);
        work.extend(enrollment.work);
        work.extend(high_schools.work);
        self.work = work;
        self.unserved = unserved;
        self.high_schooling = Some(high_schools.report);
        let neighborhoods = neighborhoods(sites, &access, outcomes, waste);
        self.conditions.service_quality = SavedServiceQuality {
            homes: neighborhoods.homes,
            shops: neighborhoods.shops,
        };
        let cells = sites.iter().map(|site| site.cell);
        self.needs = cells.clone().zip(needs.iter().copied()).collect();
        self.access = cells.clone().zip(access.iter().copied()).collect();
        let quality = neighborhoods.buildings.iter().copied();
        self.quality = cells.zip(quality).collect();
    }

    fn needs_of_now(&self, sites: &[Site], input: &RoundInput) -> Vec<Needs> {
        let unresolved = self.field_services.emergencies.unresolved();
        let unresolved = |cell: usize| unresolved.get(&cell).copied().unwrap_or_default();
        let share = |of: &HashMap<_, f64>, cell: usize| of.get(&cell).copied().unwrap_or(0.0);
        let collection = &self.field_services.collection;
        let heat = self.heat_wave().map(|_| self.heat_risks());
        let heat = heat.unwrap_or_default();
        let residents = self.households.needy();
        let living = |cell: usize| residents.get(&cell).copied().unwrap_or_default();
        self.find_needs(sites, &input.people, |cell| Situation {
            residents: living(cell),
            elementary_pupils: share(&input.elementary_pupils, cell),
            water: share(&input.water, cell),
            waste: collection.at(cell),
            unresolved: unresolved(cell),
            heat: heat.get(&cell).map_or(0.0, |it| it.score),
            sick: self.flu.at(cell).sick,
            bad_air: self.harm_at(cell),
        })
    }

    /// What services do every ten ticks: waste piles up, emergencies happen and vehicles
    /// are sent.
    pub fn run_service_round(&mut self, tick: u64, input: &RoundInput) {
        self.tick = tick;
        let sites = self.sites();
        let field = &mut self.field_services;
        field.collection.sync(&sites, tick);
        let generated = if tick.is_multiple_of(TICKS_PER_WASTE) {
            field.collection.generate(&sites, tick)
        } else {
            0.0
        };
        self.generated_waste = generated;

        self.run_cooling_centers();
        self.pay_storm_crews();
        self.pay_flood_barriers();
        self.spread_flu(tick);
        if tick % TICKS_PER_EMERGENCIES == EMERGENCIES_AT {
            let unresolved = self.field_services.emergencies.unresolved();
            let unresolved = |cell: usize| unresolved.get(&cell).copied().unwrap_or_default();
            let needs = self.needs_of_now(&sites, input);
            let residents = self.households.needy();
            let living = |cell: usize| residents.get(&cell).copied().unwrap_or_default();
            let access = |cell| self.access.get(&cell);
            let risks = fire_risks(
                &sites,
                |cell| living(cell).count,
                tick,
                |cell| unresolved(cell).fire,
                access,
            );
            let field = &mut self.field_services;
            let calls = &mut field.calls;
            field
                .emergencies
                .break_out(&sites, &needs, &risks, calls, tick);
        }

        let field = &mut self.field_services;
        field.collection.call_trucks(&sites, &mut field.calls, tick);
        send_waiting(
            &self.cores,
            &mut field.calls,
            &mut field.responders,
            &self.services,
            Streets {
                network: &self.network,
                grid: self.world.terrain().grid,
                costs: &self.street_costs,
            },
            |cell| self.buildings.in_use(cell),
            &field.districts.by_cell,
            tick,
        );

        if !self.services.of(Department::Garbage).is_empty() {
            let collection = &self.field_services.collection;
            let backlog = collection.backlog(&self.services);
            self.conditions.waste = old_waste::balance(generated, collection.processed(), backlog);
        }
    }

    /// Finds out how well services reach everyone. It takes long, so it has a tick of its own.
    pub fn measure_services(&mut self, tick: u64, input: &RoundInput) {
        self.tick = tick;
        let sites = self.sites();
        let field = &self.field_services;
        let waste = sites.iter().map(|site| field.collection.at(site.cell));
        let waste: HashMap<_, _> = used_cells(&sites).zip(waste).collect();
        let busy = field.calls.busy(self.services.list().len());
        let outcome = |kind| field.emergencies.outcome(kind);
        let outcomes = CallOutcomes {
            fire: outcome(EmergencyKind::Fire),
            police: outcome(EmergencyKind::Police),
            healthcare: outcome(EmergencyKind::Medical) * self.services.outcome_factor(),
        };
        let needs = self.needs_of_now(&sites, input);
        self.measure(&sites, needs, |cell| waste[&cell], &busy, &outcomes);
    }

    /// Moves the clock to a tick, then service vehicles on, with everything that
    /// follows from it.
    pub fn step_field_services(&mut self, tick: u64) {
        self.tick = tick;
        self.field_services.step(
            (
                &self.cores,
                Streets {
                    network: &self.network,
                    grid: self.world.terrain().grid,
                    costs: &self.street_costs,
                },
            ),
            &mut self.junctions,
            &mut self.services,
            |cell| self.buildings.in_use(cell),
            &mut self.obstructions,
            tick,
        );
        let solved = self.field_services.emergencies.take_solved();
        self.justice.judge(solved);
    }

    /// How likely each building in use is to burn at a tick, by cell.
    /// `unresolved` has the severity of open fires.
    pub fn fire_risks(
        &self,
        tick: u64,
        unresolved: impl Fn(usize) -> f64,
    ) -> Vec<(usize, FireRisk)> {
        let sites = self.sites();
        let access = |cell| self.access.get(&cell);
        let people = self.households.people_by_cell();
        let residents = |cell: usize| people.get(&cell).copied().unwrap_or(0.0);
        let risks = fire_risks(&sites, residents, tick, unresolved, access);
        sites.iter().map(|site| site.cell).zip(risks).collect()
    }

    pub fn population(&self) -> f64 {
        self.households.people()
    }

    pub fn residents(&self) -> &Residents {
        &self.residents
    }

    #[cfg(test)]
    pub(crate) fn economy_mut(&mut self) -> &mut Economy {
        &mut self.economy
    }

    #[cfg(test)]
    pub(crate) fn households_mut(&mut self) -> &mut Households {
        &mut self.households
    }

    pub fn households(&self) -> &Households {
        &self.households
    }

    /// Buys equipment only on the terms last shown for this firm.
    pub(super) fn do_buy_firm_equipment(
        &mut self,
        cell: usize,
        firm_id: &str,
        price_cents: i64,
        reserve_cents: i64,
    ) -> Result<(), economy::equipment::EquipmentRefusal> {
        self.economy
            .buy_firm_equipment(cell, firm_id, price_cents, reserve_cents)
    }

    pub(super) fn do_set_receiving_window(
        &mut self,
        window: prism_domain::economy::ReceivingWindow,
    ) {
        self.economy.set_receiving_window(window);
    }

    pub(super) fn do_set_warehouse_admission(
        &mut self,
        admission: prism_domain::economy::WarehouseAdmission,
    ) {
        self.economy.set_warehouse_admission(admission);
    }

    pub fn economy(&self) -> &Economy {
        &self.economy
    }

    /// Moves the clock to a tick, then runs businesses, jobs and freight.
    pub fn run_economy(&mut self, tick: u64, input: &EconomyInput) {
        self.tick = tick;
        let grid = &self.world.terrain().grid;
        let width = grid.width;
        let obstructions = &self.obstructions;
        let network = &self.network;
        let localities = if self.economy.asks_about_places(tick, &self.buildings) {
            self.localities(input.person_accessibility)
        } else {
            HashMap::new()
        };
        let population = self.population();
        let households = &self.households;
        let (areas, bounds) = (&self.areas, self.tax_bounds());
        let cores = &self.cores;
        let around = economy::Surroundings {
            localities: &localities,
            tax_factor: &|cell| areas.tax_factor(cell, bounds),
            network: &self.network,
            groups: &self.road_groups,
            road_revision: self.roads.revision(),
            costs: &self.street_costs,
            sites: &|| sites_by_cell(&self.buildings).collect(),
            buildings: &self.buildings,
            population,
            visitor_spending: spending(f64::from(self.hotels.guests()), population)
                * (1.0 + self.nights().sales),
            sales: self.sales(),
            surcharges: self.surcharges(),
            neighbors: self.neighbors(),
            workers: &|| households.workers(place_in(width), cores),
            workforce: households.workforce(),
            civic_staff: self.services.resident_staff()
                + self.libraries.staff()
                + self.shelters.staff()
                + self.funerals.staff(),
            care_staff: self.services.care_staff(),
            graduates: self.training.graduates(),
            profit_rate: self.profit_tax.rate(),
            support: self.subsidies.support(),
            specialties: &self.specialties,
            research: boost(self.research.knowledge()),
            trust: self.appeals.trust(tick),
            cores,
            import_limits: &|cell, capacity| {
                obstructions.import_limit(network, grid, cell, capacity, tick)
            },
        };
        let before = self.economy.ledger().flows;
        let junctions = &mut self.junctions;
        let paid = (self.economy).run(tick, input, &around, junctions, |firm, truck| {
            self.parking.unload(firm, width, truck, tick)
        });
        if let Some(jobs) = self.economy.take_hired() {
            self.households.hire(&jobs, tick);
        }
        self.profit_tax.collect(paid as f64 / 100.0);
        let after = self.economy.ledger().flows;
        let given = after.subsidy - before.subsidy;
        self.subsidies.owe(given as f64 / 100.0);
        let taxed = after.emission_tax - before.emission_tax;
        self.emission_tax.collect(taxed as f64 / 100.0);
    }

    pub fn market(&self) -> &Market {
        &self.market
    }

    /// Decides how many people come to the city or leave it, by how attractive it is, from 0
    /// to 1, how many homes are free and how many jobs are open. `settle_residents` then lets
    /// them.
    pub fn grow(&mut self, attractiveness: f64) {
        // Nobody comes to the city for a home that it only gives to those who need one.
        let room = self.homes_room() - self.empty_public_room();
        // Nobody comes to live in a shelter, but those who lost their home can stay.
        let too_many = self.population() - (room + self.open_beds());
        let flow = self.households.flow;
        self.households.flow = if too_many > 0.0 {
            flow.min(0).min(-too_many.ceil() as i64)
        } else if attractiveness < UNATTRACTIVE {
            -self.leaving_people(attractiveness)
        } else {
            let coming = self.coming_people(attractiveness, -too_many);
            // Large households wait until there are enough of them, but not more and more.
            let most = coming + MOST_MEMBERS as i64 - 1;
            (flow.max(0) + coming).min(most)
        };
    }

    /// How many people want to leave in a month.
    fn leaving_people(&self, attractiveness: f64) -> i64 {
        let how_bad = 1.0 - attractiveness.max(0.0) / UNATTRACTIVE;
        f64::max(2.0, self.population() * FLEEING_SHARE * how_bad).round() as i64
    }

    /// How many people want to come in a month, if there are homes for `free` more.
    fn coming_people(&self, attractiveness: f64, free: f64) -> i64 {
        let jobs = self.economy.employment();
        let open_jobs = jobs.total_jobs.saturating_sub(jobs.employed) as f64;
        let luck = luck(self.households.seed, 0, self.tick, Event::Arrival);
        life::newcomers(attractiveness, free, open_jobs, luck)
    }

    pub fn schooling(&self) -> &Schooling {
        &self.schooling
    }

    /// How many pupils a school had when services were last measured.
    pub fn pupils_at(&self, school: &Service) -> Option<f64> {
        let classes = self.classes.as_ref()?;
        Some(classes.get(&school.cell).copied().unwrap_or(0.0))
    }

    pub fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    pub fn taxes(&self) -> &Taxes {
        &self.taxes
    }

    fn do_set_taxes(&mut self, rates: ByZone) -> Result<(), TaxRefusal> {
        let taxes = Taxes::new(rates)?;
        let limit = self.elections.tax_limit(self.tick);
        if limit.is_some_and(|limit| !is_within(&rates, &limit)) {
            return Err(TaxRefusal::Council);
        }
        let floor = self.region_tax_floor();
        if floor.is_some_and(|floor| !is_within(&floor, &rates)) {
            return Err(TaxRefusal::Region);
        }
        self.taxes = taxes;
        Ok(())
    }

    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: SavedPolicy) -> Result<(), InvalidPolicy> {
        self.policy = Policy::new(policy)?;
        Ok(())
    }

    pub fn supply(&self) -> &Supply {
        &self.supply
    }

    pub fn old_waste(&self) -> &OldWaste {
        &self.old_waste
    }

    /// How good services are for the buildings of a zone. Nobody misses what a new city
    /// cannot have yet.
    fn service_quality(&self, zone: ZoneKind) -> f64 {
        const WITHOUT_SERVICES: f64 = 0.7;
        if self.services.list().is_empty() {
            WITHOUT_SERVICES
        } else if zone == ZoneKind::Commercial {
            self.conditions.service_quality.shops
        } else {
            self.conditions.service_quality.homes
        }
    }

    pub fn land_prices(&self, person_accessibility: f64) -> LandPrices {
        let jobs = self.economy.employment();
        LandPrices::of(&MarketInput {
            demand: self.conditions.demand,
            population: self.population(),
            room: self.homes_room(),
            filled_jobs: if jobs.total_jobs == 0 {
                0.0
            } else {
                jobs.employed as f64 / jobs.total_jobs as f64
            },
            person_accessibility,
            freight_accessibility: self.usual_way_for_goods(),
            service_quality: self.service_quality(ZoneKind::Residential),
        })
    }

    /// Residents for whom there are homes.
    fn homes_room(&self) -> f64 {
        let used = used_lots(&self.buildings).map(|(_, building)| building.definition);
        let homes = used.filter(|definition| definition.has_homes());
        let rooms = homes.map(|definition| definition.resident_capacity);
        f64::from(rooms.sum::<u32>())
    }

    /// Who can walk to which parks now.
    pub fn park_access(&self) -> ParkAccess {
        let residents = self.residents_by_cell();
        let upkeep = self.services.payment_ratio();
        ParkAccess::of(&self.parks, self.streets(), &residents, upkeep)
    }

    /// How many live in each cell, in the order of the cells.
    fn residents_by_cell(&self) -> Vec<(usize, f64)> {
        let people = self.households.people_by_cell().iter();
        people.map(|(&cell, &count)| (cell, count)).collect()
    }

    /// What parks nearby are worth to people who live in a cell, from 0 to 1.
    fn park_worth(&self, lot: &Lot, parks: &ParkAccess) -> f64 {
        if lot.has_homes() {
            parks.worth_at(self.streets(), lot.cell)
        } else {
            0.0
        }
    }

    /// What the library that they use is worth to people who live in a cell, from 0 to 1.
    fn library_worth(&self, lot: &Lot, libraries: &LibraryAccess) -> f64 {
        if lot.has_homes() {
            libraries.worth_at(self.streets(), lot.cell)
        } else {
            0.0
        }
    }

    /// What protected buildings are worth to people who live near them, from 0 to 1.
    fn heritage_worth(&self, lot: &Lot, heritage: &HeritageAccess) -> f64 {
        if lot.has_homes() {
            heritage.worth_at(self.streets(), lot.cell)
        } else {
            0.0
        }
    }

    /// What is around a lot, and how much of it.
    pub(crate) fn influences(&self, lot: &Lot, leisure: &Leisure) -> [(Influence, f64); 7] {
        let around = &leisure.surroundings;
        // It disturbs people at home.
        let noise = if lot.has_homes() {
            around.noise(lot.cell)
        } else {
            0.0
        };
        [
            (Influence::Parks, self.park_worth(lot, &leisure.parks)),
            (
                Influence::Library,
                self.library_worth(lot, &leisure.libraries),
            ),
            (
                Influence::Heritage,
                self.heritage_worth(lot, &leisure.heritage),
            ),
            (Influence::Air, self.harm_at(lot.cell)),
            (Influence::Name, self.reputation_at(lot.cell)),
            (Influence::Noise, noise),
            (Influence::Blight, around.blight(lot.cell)),
        ]
    }

    pub fn lot_conditions(
        &self,
        lot: &Lot,
        person_accessibility: f64,
        leisure: &Leisure,
    ) -> LotConditions {
        let conditions = LotConditions::of(
            lot,
            self.roads.cells()[lot.road],
            self.way_there(lot, person_accessibility, &leisure.nearness),
            self.way_for_goods(lot.cell),
            self.services_at(lot.cell, lot.zone, &leisure.around),
            self.supplies_at(lot.cell, &leisure.around),
            &self.policy,
        )
        .within(self.areas.largest_at(lot.cell))
        .with_code(self.code_cost());
        let influences = self.influences(lot, leisure).into_iter();
        let conditions = influences.fold(conditions, |lot, (influence, amount)| {
            lot.with_influence(influence.change(amount))
        });
        // Homes are all that was sold.
        if lot.has_homes() {
            conditions.with_sales(leisure.surroundings.sales(lot.cell))
        } else {
            conditions
        }
    }

    /// Works out what land and homes cost now.
    /// Returns what it found near the places of the city.
    pub fn price_homes(&mut self, person_accessibility: f64) -> Leisure {
        self.outlook.prices = self.land_prices(person_accessibility);
        let leisure = self.leisure();
        self.appraise_homes(person_accessibility, &leisure);
        self.follow_rents();
        leisure
    }

    /// Works out what homes cost at the last prices for land. Landlords ask for the
    /// premiums that they found.
    fn appraise_homes(&mut self, person_accessibility: f64, leisure: &Leisure) {
        let prices = self.outlook.prices;
        let rent_factor = self.policy.rent_factor();
        let width = self.world.terrain().grid.width;
        let sites = self.sites();
        let sites: Vec<_> = homes(&sites).collect();
        let quotes = self.cores.each(&sites, |site| {
            let lot =
                self.lot_conditions(self.plots.lot_at(site.cell)?, person_accessibility, leisure);
            let rent = prices
                .at(ZoneKind::Residential, &lot)
                .market_rent_multiplier;
            let address = Address::new(site.cell, width);
            let premium = self.property.home_market.rent_premium(address);
            let quote = Quote {
                cell: site.cell,
                asking_rent: site.definition.base_rent * rent * rent_factor * premium,
                most_rent: self.rent_limit.effective_ceiling(
                    address,
                    || self.buildings.id_at(site.cell),
                    self.tick,
                ),
                quality: LivingQuality {
                    person_accessibility: lot.person_accessibility,
                    service_quality: lot.service_quality,
                    neighborhood_quality: lot.neighborhood_quality,
                    utility_ratio: lot.utility_ratio,
                },
            };
            Some((address, site.definition, quote))
        });
        let rate = interest_rate(&self.conditions.settlement);
        let help = self.rent_help();
        let quotes = quotes.into_iter().flatten().collect();
        let is_public = |cell| self.public_homes.is_at(cell);
        let market = Market::with_aid(&self.cores, rate, quotes, help, self.incomes(), is_public)
            .expect("all prices are numbers");
        self.market = market.into();
    }

    /// What the city does every fifty ticks: collects taxes, pays its bills, finds out
    /// what is missing, and how many people want to come or leave. Homes cost what they did
    /// when they were priced last.
    /// Who has power and water was found out before, for the services of the same tick.
    pub fn run_city_round(&mut self, tick: u64, input: &CityInput) {
        self.tick = tick;
        let consumers = self.consumers();
        let sites = self.sites();
        if self.services.of(Department::Garbage).is_empty() {
            let landfills = self.utilities.of_kind(UtilityKind::Landfill);
            let landfills = landfills.into_iter().map(|landfill| landfill.cell);
            self.conditions.waste = self.old_waste.run(&sites, landfills, &self.road_groups);
        }
        // The city does not tax itself.
        let taxed = consumers.iter();
        let taxed = taxed.filter(|consumer| !self.public_homes.is_at(consumer.cell));
        let buildings = taxed.filter_map(|consumer| match consumer.user {
            User::Building(definition) => Some((
                definition.zone,
                self.assessed_base(consumer.cell, definition),
                self.tax_factor(consumer.cell),
            )),
            User::Service(_) => None,
        });
        self.conditions.revenue = self.taxes.assessed_revenue(buildings);
        self.buildings.close_assessments();

        let affordability =
            self.residents
                .affordability(&self.cores, &self.households, &self.market);
        let employment = *self.economy.employment();
        self.conditions.demand = demand(&DemandInput {
            population: self.population(),
            affordable_room: affordability.effective_affordable_capacity,
            employment: &employment,
            gaps: self.economy.job_gaps(self.population()),
            supplies: self.supplies_by_zone(),
            tax_rates: &self.neighbors().felt(self.taxes.rates()),
            person_accessibility: input.person_accessibility,
            homes_quality: self.service_quality(ZoneKind::Residential),
            shops_quality: self.service_quality(ZoneKind::Commercial),
        });

        let climate = self.settle_carbon();
        let pensions = self.pensions.month(self.staff_cost(input.transit_cost));
        let bill = Bill {
            taxes: self.conditions.revenue.total,
            fares: input.transit_fares,
            tolls: self.tolls.settle(),
            water: self.water_charges.settle(),
            sewage: self.sewage_charges.settle(),
            rooms: self.hotels.settle(),
            profits: self.profit_tax.settle(),
            rents: self.public_homes.settle(),
            climate: climate.revenue,
            fines: self.inspections.hand_over(),
            emissions: self.emission_tax.settle(),
            utilities: self.utilities.operating_cost() + climate.clean_power,
            services: {
                let bill = self.services.total_operating_cost()
                    + self.cooling_centers.settle()
                    + self.storm_crews.settle()
                    + self.flood_barriers.settle()
                    + self.flood_premium(self.flood_insurance.in_force())
                    + self.flu.settle()
                    + self.flu.laboratory_cost()
                    + self.long_illness.settle();
                self.settle_features(bill)
                    + self.justice.settle()
                    + self.school_attendance.settle()
                    + self.subsidies.settle()
                    + self.settle_specialties()
                    + self.research.pass_month()
                    + self.market_cost()
                    + self.settle_culture()
                    + self.settle_recruiting()
                    + self.settle_apprentices()
                    + self.settle_advertising()
                    + self.reconstruction.settle()
                    + self.rent_assistance.settle()
                    + self.family_allowance.settle()
                    + self.stadium_upkeep()
                    + self.college_upkeep()
                    + self.libraries.operating_cost()
                    + self.shelters.operating_cost()
                    + self.funerals.operating_cost()
                    + self.heating_cost()
                    + self.public_homes_upkeep()
                    + self.heritage.settle()
                    + self.inspections.settle()
                    + self.auditors_cost()
                    + self.books_cost()
            },
            transit: input.transit_cost,
            parks: self.parks.operating_cost() + self.lights_cost(),
            climate_charge: climate.charge,
            pensions: pensions.cost(),
            saved_wages: pensions.saved,
            unexplained: self.unexplained_cost(),
        };
        self.repay_region();
        self.use_reserve_fund(&bill);
        let settlement = settle(&mut self.treasury, &bill, &mut self.bonds);
        self.rescue.note(&settlement);
        self.credit_history.note(&settlement);
        self.conditions.settlement = settlement;
        self.papers.last_settlement = settlement;
        self.fill_reserve_fund();
        self.set_fair_prices();
        self.check_flood_insurance(&settlement);
        let paid_share = paid_share(&settlement);
        self.set_payment_ratio(paid_share);
        self.pensions.pass(&pensions, paid_share);

        let at_home = self.supplied_to(Definition::has_homes);
        let appeal = Appeal {
            power: at_home.power,
            water: at_home.water * comfort(self.is_saving_water),
            employment: if employment.workforce == 0 {
                1.0
            } else {
                employment.employed as f64 / employment.workforce as f64
            },
            paid_share,
            service_quality: self.service_quality(ZoneKind::Residential),
            affordability: affordability.affordability_index,
            parks: self.park_access().share(),
            water_price: self.price_appeal(),
        };
        self.grow(appeal.attractiveness());
    }

    /// Works out what homes cost, and lets people come and move who want to.
    fn run_moves(&mut self, tick: u64, person_accessibility: f64) {
        self.tick = tick;
        self.hear_of_districts();
        let leisure = self.price_homes(person_accessibility);
        self.settle_residents(Moves::Free);
        let leisure = self.leisure_after_moves(leisure);
        self.review_homes_near(person_accessibility, &leisure);
    }

    /// Lets people come, go and move, as many as `grow` and `moves` say.
    pub fn settle_residents(&mut self, moves: Moves) {
        self.residents
            .settle(&mut self.households, &self.market, moves, self.tick);
    }

    /// What a household gets and pays in a month as things are now. The next month brings just
    /// that if nothing changes. `None` without a home.
    pub fn household_month(&self, number: u32) -> Option<HouseholdMonth> {
        let household = self.households.find(number)?;
        let cost = |home| self.market.cost_of(home);
        self.households.month_of(household, self.incomes(), cost)
    }

    /// Income, the costs of living and those of homes, for the month up to a tick.
    /// A home without a price costs nothing.
    pub fn settle_households(&mut self, tick: u64) {
        self.tick = tick;
        let aided = self.rent_aid(self.rent_help());
        self.rent_assistance.owe(aided.cost());
        self.public_homes.collect(self.public_rents(None));
        let families = self.allowance_cost(self.paid_allowance());
        self.family_allowance.owe(families);
        let incomes = self.incomes();
        let (market, public_homes) = (&self.market, &self.public_homes);
        let cost = |home| market.cost_of(home);
        let are_public = |home: crate::homes::Home| public_homes.is_at(home.address.cell);
        self.households
            .settle_month(&self.cores, tick, incomes, cost, are_public);
        let aid = self.households.rents(|home| market.aid_of(home));
        let private = aid.iter().filter(|it| !public_homes.is_at(it.0.cell));
        let aid: i64 = private.map(|(_, cents)| cents).sum();
        let by_city = round(aid as f64 * crate::rent_assistance::CITY_SHARE) as i64;
        self.households.books.pay_aid(aid, by_city);
        let bankrupt = self.households.fail_owners();
        if !bankrupt.is_empty() {
            self.residents.note_evicted(&bankrupt);
        }
        if self.hold_court() || !bankrupt.is_empty() {
            self.residents.recount(&self.households, &self.market);
        }
        if WealthYears::ends_at(tick) {
            self.note_wealth();
        }
    }

    /// Which older children go to which high school.
    fn high_schools(&self, places: &Served) -> Enrollment {
        let teenagers = self.households.teenagers();
        let at = |site: &Site| teenagers.get(&site.cell).copied().unwrap_or(0.0);
        let wants: Vec<_> = places.sites().iter().map(at).collect();
        let (kind, to_school) = (
            ServiceKind::HighSchool,
            self.school_attendance.way_to_school(),
        );
        let streets = self.streets();
        schooling(
            &self.cores,
            streets,
            &self.services,
            kind,
            places,
            &wants,
            SchoolAccess::new(to_school, &self.areas),
        )
    }

    /// What high schools did when that was last measured.
    pub fn high_schooling(&self) -> Option<&Schooling> {
        self.high_schooling.as_ref()
    }

    /// A month of births, deaths and other events. `schooling` is how much pupils learn at
    /// elementary schools and from teachers at home, from 0 to 1.
    pub fn run_life_cycle(&mut self, tick: u64, schooling: f64) {
        self.tick = tick;
        let stress = self.stress_at_home();
        let mut free: BTreeMap<_, _> = (self.market.offers().iter())
            .map(|offer| ((offer.address, offer.tenure), offer.capacity))
            .collect();
        for (home, residents) in self.households.housed() {
            if let Some(free) = free.get_mut(&(home.address, home.tenure)) {
                *free -= residents;
            }
        }
        let room = |address: Address, tenure| free.get(&(address, tenure)).copied().unwrap_or(0.0);
        let access = &self.access;
        let (soil, heating, air) = (&self.soil, &self.heating, &self.air);
        let waiting = self.funerals.waiting_by_cell();
        let around = |home: crate::homes::Home| life::Surroundings {
            births: stress.get(&home).map_or(1.0, Stress::births),
            care: access
                .get(&home.address.cell)
                .map_or(0.0, |it| it.healthcare),
            bad_air: harm(soil, heating, air, home.address.cell),
            unburied: crate::funerals::harm(waiting.get(&home.address.cell).copied().unwrap_or(0)),
        };
        let sites = self.sites();
        let places = Served::of(&self.cores, &self.streets(), &sites);
        let seats = self.high_schools(&places).access;
        let cells = sites.iter().map(|site| site.cell);
        let seats: HashMap<_, _> = cells.zip(seats).collect();
        // Nobody is taught much without a seat, but there are schools in other towns.
        let learned = |home: Option<crate::homes::Home>| {
            let seat = home.and_then(|home| seats.get(&home.address.cell));
            let seat = seat.copied().unwrap_or(0.0);
            schooling * (ELSEWHERE + (1.0 - ELSEWHERE) * seat)
        };
        let died = self.households.live_month(tick, room, learned, around);
        self.hold_funerals(&died);
    }

    /// The buildings in use, in the order of their names.
    pub fn sites(&self) -> Vec<Site> {
        sites(&self.buildings, self.world.terrain().grid.width)
    }

    /// The buildings in use, row by row, and then the services in the order in which they
    /// were built. Hot weather adds to the power that buildings need.
    fn consumers(&self) -> Vec<Consumer> {
        let on_lots = self.buildings.on_lots();
        // Each is asked for by all of its neighbors.
        let mut are_used = vec![false; self.world.terrain().grid.len()];
        for &cell in on_lots.keys() {
            are_used[cell] = self.buildings.in_use(cell);
        }
        let is_used = |cell: usize| are_used[cell];
        let (weather, _) = self.weather();
        // Those that are new have no age yet.
        let standing = self.buildings.by_cell();
        let age = |cell| {
            let position = standing.get(&cell).copied();
            position.map_or(0.0, |at| {
                self.buildings.standing()[at].lifecycle.effective_age
            })
        };
        on_lots
            .iter()
            .filter(|&(&cell, _)| is_used(cell))
            .map(|(&cell, building)| {
                let heat = self
                    .world
                    .heat_at(cell, weather.reference_temperature, |near| {
                        is_used(near) || self.roads.cells()[near].is_some()
                    });
                let celsius = heat.air_temperature - self.shade_of_now(cell);
                let definition = building.definition;
                Consumer {
                    cell,
                    user: User::Building(definition),
                    power_demand: definition.power_demand + cooling_demand(definition, celsius),
                    heat_demand: heat_demand(definition, celsius, age(cell)),
                    water_demand: if self.is_saving_water {
                        thrifty(definition.water_demand as u64)
                    } else {
                        definition.water_demand as u64
                    },
                }
            })
            .chain(self.services.list().iter().map(|service| Consumer {
                cell: service.cell,
                user: User::Service(service.definition),
                power_demand: service.definition.power_demand,
                heat_demand: crate::heating::demand(
                    service.definition.power_demand,
                    weather.reference_temperature,
                    0.0,
                ),
                water_demand: 0,
            }))
            .collect()
    }

    fn is_occupied(&self, cell: usize) -> bool {
        self.transit.is_at(cell)
            || self.services.at(cell).is_some()
            || self.buildings.on_lots().contains_key(&cell)
            || self.utilities.is_at(cell)
            || self.parks.at(cell).is_some()
            || self.hotels.at(cell).is_some()
            || self.has_stadium_at(cell)
            || self.has_college_at(cell)
            || self.libraries.at(cell).is_some()
            || self.shelters.at(cell).is_some()
            || self.funerals.at(cell).is_some()
            || self.heating.is_at(cell)
    }

    /// Whether something next to a road has no other road beside it.
    fn is_required_frontage(&self, road: usize) -> bool {
        let grid = &self.world.terrain().grid;
        grid.sides(road)
            .filter(|&cell| self.is_occupied(cell))
            .any(|cell| {
                !grid
                    .sides(cell)
                    .any(|other| other != road && self.roads.cells()[other].is_some())
            })
    }

    /// Makes a change to roads or zones, then the parcels and streets that
    /// follow from it. If any of it is refused, nothing has changed.
    fn edit_land<T, E: From<SurveyRefusal>>(
        &mut self,
        edit: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let before = (
            self.roads.clone(),
            self.zones.clone(),
            self.treasury.clone(),
        );
        let result = edit(self).and_then(|done| {
            self.survey_parcels()?;
            Ok(done)
        });
        if result.is_err() {
            (self.roads, self.zones, self.treasury) = before;
        } else if self.roads.revision() != before.0.revision() {
            self.rebuild_network();
            self.junctions.keep_existing(&self.network);
            self.field_services.follow_roads(
                &self.obstructions,
                Streets {
                    network: &self.network,
                    grid: self.world.terrain().grid,
                    costs: &self.street_costs,
                },
                &mut self.junctions,
                self.tick,
            );
            // It counts as part of the next tick.
            let others = self.other_loads();
            let effects = self.obstructions.effects(&self.network, self.tick);
            let tolls = self.car_deterrents();
            let levels = self.levels();
            self.traffic.repair(
                &self.network,
                &mut self.junctions,
                (&effects, &tolls),
                others,
                (self.tick + 1, &levels),
            );
            self.transit.follow_roads(&self.network, self.tick + 1);
            self.travel.follow_roads(&self.network);
            let width = self.world.terrain().grid.width;
            self.parking.follow_roads(self.roads.cells(), width);
            self.tolls.follow_roads(self.roads.cells());
            self.road_groups = RoadGroups::build(&self.roads, self.world.terrain().grid).into();
            self.economy
                .follow_roads(&self.network, self.roads.revision());
            let now = self.roads.cells();
            let was_removed =
                |(before, now): (&Option<_>, &Option<_>)| before.is_some() && now.is_none();
            // The game waits for the next tick if there are only new streets.
            if before.0.cells().iter().zip(now).any(was_removed) {
                self.look_at_streets(&self.obstructions.effects(&self.network, self.tick));
            }
        }
        result
    }

    pub fn streets(&self) -> Streets<'_> {
        Streets {
            network: &self.network,
            grid: self.world.terrain().grid,
            costs: &self.street_costs,
        }
    }

    /// Buys vehicles for the facility at a cell, or gives some away.
    fn do_set_fleet(&mut self, cell: usize, vehicles: u32) -> Result<(), FleetRefusal> {
        let at = self.services.at(cell).ok_or(FleetRefusal::NoFacility)?;
        let service = &self.services.list()[at];
        let fleet = service.definition.fleet.ok_or(FleetRefusal::NoVehicles)?;
        if !service.fleet_sizes().contains(&vehicles) {
            return Err(FleetRefusal::NoSuchSize);
        }
        let responders = &mut self.field_services.responders;
        if !responders.are_home_after(at, vehicles) {
            return Err(FleetRefusal::OnTheRoad);
        }
        let bought = vehicles.saturating_sub(service.vehicles);
        if bought > 0 {
            let price = f64::from(bought) * fleet.cost_per_vehicle;
            let reason = format!("More vehicles for {}", service.definition.label);
            self.treasury
                .try_debit(price, reason)
                .map_err(|_| FleetRefusal::InsufficientFunds)?;
        }
        self.services.list[at].vehicles = vehicles;
        self.field_services.follow_fleet(&self.services, at);
        Ok(())
    }

    /// How much need the facility at a cell takes care of, and how much it could, as last
    /// measured.
    pub fn work_at(&self, cell: usize) -> Option<Work> {
        self.work.get(&cell).copied()
    }

    /// What each department but schools did not get done and why, as last measured. Empty in a
    /// city that was just loaded.
    pub fn unserved(&self) -> &[(Department, Unserved)] {
        &self.unserved
    }

    fn do_set_funding(&mut self, department: Department, percent: f64) -> f64 {
        let set = self.services.set_funding(department, percent);
        self.field_services.responders.sync(&self.services);
        set
    }

    pub fn set_payment_ratio(&mut self, ratio: f64) {
        self.services.set_payment_ratio(ratio);
        self.field_services.responders.sync(&self.services);
    }

    pub fn field_services(&self) -> &FieldServices {
        &self.field_services
    }

    /// As a save has them.
    pub fn saved_field_services(&self) -> SavedFieldServices {
        self.field_services.saved(&Places {
            grid: &self.world.terrain().grid,
            network: &self.network,
            services: &self.services,
        })
    }

    fn survey_parcels(&mut self) -> Result<(), SurveyRefusal> {
        let terrain = self.world.terrain();
        let width = terrain.grid.width;
        let roads: HashSet<_> = (0..terrain.grid.len())
            .filter(|&cell| self.roads.cells()[cell].is_some())
            .map(|cell| ((cell % width) as i32, (cell / width) as i32))
            .collect();
        // Reshaping the ground can leave a zone where nothing can be built.
        let made = generate_parcels(&self.zones.list(width), &roads, |(x, y)| {
            self.world
                .buildable_cell(f64::from(x), f64::from(y))
                .is_some()
        })?;
        // Parcels with a building, an owner or rules must keep their outlines.
        let built_on = self.buildings.standing().iter();
        let protected = built_on
            .flat_map(|building| &building.parcel_ids)
            .chain(self.parcel_rules.keys())
            .chain(self.property.land.parcels())
            .cloned()
            .collect();
        let changed = resurvey(&self.parcels, made, &protected, self.tick)?;
        if let Some(parcels) = changed {
            let plots = Plots::new(&parcels, &self.world.terrain().grid)?;
            self.buildings.settle(&parcels, &plots, width)?;
            (self.parcels, self.plots) = (Arc::new(parcels), Arc::new(plots));
            self.drafts = Drafts::default();
        } else if self.buildings.is_unsettled() {
            self.buildings.settle(&self.parcels, &self.plots, width)?;
        }
        Ok(())
    }

    /// See `Network::set_ban`.
    fn do_set_turn_ban(&mut self, turn: usize, banned: bool) -> bool {
        Arc::make_mut(&mut self.network).set_ban(turn, banned)
    }

    pub fn roads(&self) -> &Roads {
        &self.roads
    }

    pub fn zones(&self) -> &Zones {
        &self.zones
    }

    /// The last bill, also if the city was loaded since.
    pub fn last_settlement(&self) -> &Settlement {
        &self.papers.last_settlement
    }

    /// What buildings would pay with other tax rates. `None` if a rate is invalid.
    pub fn compare_taxes(&self, draft: ByZone) -> Option<Comparison> {
        let used = used_lots(&self.buildings);
        let taxed = used.filter(|(cell, _)| !self.public_homes.is_at(*cell));
        self.taxes.compare_assessed(
            taxed.map(|(cell, it)| {
                (
                    it.definition.zone,
                    self.assessed_base(cell, it.definition),
                    self.tax_factor(cell),
                )
            }),
            draft,
        )
    }

    /// Where the market can build, by map cell.
    pub fn lots(&self) -> &[Lot] {
        self.plots.lots()
    }

    pub fn buildings(&self) -> &Buildings {
        &self.buildings
    }

    pub fn utilities(&self) -> &Utilities {
        &self.utilities
    }

    pub fn services(&self) -> &Services {
        &self.services
    }

    pub fn parks(&self) -> &Parks {
        &self.parks
    }

    pub fn parcels(&self) -> &CadastralGraph {
        &self.parcels
    }

    pub fn network(&self) -> &Network {
        &self.network
    }

    pub fn junctions(&self) -> &Junctions {
        &self.junctions
    }

    pub fn traffic(&self) -> &Traffic {
        &self.traffic
    }

    /// How traffic was in the last tick.
    pub fn traffic_report(&self) -> &TrafficReport {
        &self.traffic_report
    }

    /// Moves the clock to a tick, then moves cars on. `loads` has travelers in vehicles
    /// that the city does not know of, by carriageway, and `crossings` more junctions
    /// where pedestrians cross.
    pub fn step_traffic(&mut self, tick: u64, loads: &[f64], crossings: &HashSet<usize>) {
        self.tick = tick;
        let outside = loads;
        // The order matters for the sums.
        let mut loads = self.field_services.responders.loads(&self.network);
        add_loads(&mut loads, outside);
        add_loads(&mut loads, &self.transit.loads(&self.network));
        add_loads(&mut loads, &self.economy.loads(&self.network));
        let network = &self.network;
        let on_foot = self.travel.crossings(tick);
        let on_foot = on_foot.filter_map(|cell| network.junction_at(cell));
        let around = Surroundings {
            loads: &loads,
            effects: &self.obstructions.effects(&self.network, tick),
            crossings: &on_foot.chain(crossings.iter().copied()).collect(),
            tolls: &self.tolls.prices(network),
        };
        let tolls =
            self.traffic
                .step_with(&self.cores, network, &mut self.junctions, tick, &around);
        self.tolls.collect(tolls);
        let report = self.traffic.report(network);
        self.traffic_report = report;
        self.measure_streets(around.effects);
        self.count_traffic();
    }

    pub fn bonds(&self) -> &Bonds {
        &self.bonds
    }

    /// What lenders ask for a new bond now.
    pub fn bond_offer(&self, amount: f64, months: u32) -> Result<Offer, BondRefusal> {
        if !self.elections.allow_bonds(self.tick) {
            return Err(BondRefusal::Council);
        }
        let settlement = &self.conditions.settlement;
        if let Some(refusal) = self.no_lenders() {
            return Err(refusal);
        }
        self.bonds
            .offer(amount, months, settlement, self.lending_terms())
    }

    /// Borrows money, or changes nothing.
    fn do_issue_bond(&mut self, amount: f64, months: u32) -> Result<Offer, BondRefusal> {
        let offer = self.bond_offer(amount, months)?;
        self.bonds.add(&offer);
        self.treasury.credit(amount, BOND_ISSUE.into());
        Ok(offer)
    }

    /// Pays all that the city owes on a bond, or changes nothing. Returns how much that was.
    fn do_repay_bond(&mut self, number: u32) -> Result<f64, RepayRefusal> {
        let bond = self.bonds.list().iter().find(|it| it.number == number);
        let owed = bond.ok_or(RepayRefusal::NoBond)?.balance;
        let paid = self.treasury.try_debit(owed, EARLY_REPAYMENT.into());
        paid.map_err(|_| RepayRefusal::InsufficientFunds)?;
        self.bonds.remove(number);
        Ok(owed)
    }

    pub fn tolls(&self) -> &Tolls {
        &self.tolls
    }

    /// Sets what each traveler in a car pays at a toll point.
    fn do_set_toll_rate(&mut self, rate: f64) -> Result<(), InvalidTollRate> {
        self.tolls.set_rate(rate)
    }

    /// Builds a toll point on a road, or removes the one that is there. Returns whether
    /// there is one now.
    fn do_toggle_toll_point(&mut self, cell: usize) -> Result<bool, TollRefusal> {
        if self.roads.cells().get(cell).copied().flatten().is_none() {
            return Err(TollRefusal::NoRoad);
        }
        if !self.tolls.is_at(cell) {
            let reason = "Build toll point".to_owned();
            let paid = self.treasury.try_debit(TOLL_POINT_COST, reason);
            paid.map_err(|_| TollRefusal::InsufficientFunds)?;
        }
        Ok(self.tolls.toggle(cell))
    }

    /// See `Junctions::set_control`. A new roundabout costs money.
    fn do_set_junction_control(
        &mut self,
        cell: usize,
        control: Control,
    ) -> Result<(), ControlRefusal> {
        if control == Control::Roundabout {
            controllable(&self.network, cell)?;
            if !self.has_roundabout(cell) {
                let reason = "Build roundabout".to_owned();
                let paid = self.treasury.try_debit(ROUNDABOUT_COST, reason);
                paid.map_err(|_| ControlRefusal::InsufficientFunds)?;
            }
        }
        self.junctions.set_control(&self.network, cell, control)
    }

    fn has_roundabout(&self, cell: usize) -> bool {
        let junction = self.junction(cell);
        junction.is_some_and(|it| it.control == Control::Roundabout)
    }

    /// Builds a roundabout, or removes the one that is there. Returns whether there is one
    /// now.
    fn do_toggle_roundabout(&mut self, cell: usize) -> Result<bool, ControlRefusal> {
        if self.has_roundabout(cell) {
            self.junctions.reset_control(cell);
            return Ok(false);
        }
        self.do_set_junction_control(cell, Control::Roundabout)?;
        Ok(true)
    }

    /// See `Junctions::set_timing`.
    fn do_set_signal_timing(
        &mut self,
        cell: usize,
        timing: Option<SignalTiming>,
    ) -> Result<(), ControlRefusal> {
        self.junctions.set_timing(&self.network, cell, timing)
    }
}

/// The buildings in use, in the order of their names.
/// The buildings in use, by cell.
fn used_lots(buildings: &Buildings) -> impl Iterator<Item = (usize, &LotBuilding)> + Clone {
    let on_lots = buildings.on_lots().iter();
    on_lots
        .filter(|(_, building)| building.status == LotBuildingStatus::Occupied)
        .map(|(&cell, building)| (cell, building))
}

fn sites_by_cell(buildings: &Buildings) -> impl Iterator<Item = Site> {
    used_lots(buildings).map(|(cell, building)| Site {
        cell,
        definition: building.definition,
        completion_tick: building.completion_tick,
    })
}

fn sites(buildings: &Buildings, width: usize) -> Vec<Site> {
    let mut sites: Vec<_> = sites_by_cell(buildings).collect();
    sites.sort_unstable_by_key(|site| Place::of(site.cell, width).rank());
    sites
}

/// The column and row of a cell.
fn place_in(width: usize) -> impl Fn(usize) -> (usize, usize) {
    move |cell| (cell % width, cell / width)
}

fn add_loads(loads: &mut [f64], others: &[f64]) {
    for (load, other) in loads.iter_mut().zip(others) {
        *load += other;
    }
}

fn used_cells(sites: &[Site]) -> impl Iterator<Item = usize> {
    sites.iter().map(|site| site.cell)
}

/// Power for cooling, by the temperature outside.
fn cooling_demand(definition: &Definition, celsius: f64) -> f64 {
    const BALANCE_POINT_C: f64 = 24.0;
    const SHARE_PER_DEGREE: f64 = 0.02;
    const LARGEST_SHARE: f64 = 0.25;
    if definition.zone == ZoneKind::Industrial {
        return 0.0;
    }
    let share = f64::max(0.0, celsius - BALANCE_POINT_C) * SHARE_PER_DEGREE;
    round(definition.power_demand * share.min(LARGEST_SHARE) * 100.0) / 100.0
}

/// Heat that a building needs, by the temperature outside and how old its walls are.
/// Machines keep factories warm.
fn heat_demand(definition: &Definition, celsius: f64, age: f64) -> f64 {
    if definition.zone == ZoneKind::Industrial {
        return 0.0;
    }
    crate::heating::demand(definition.power_demand, celsius, age)
}

fn load_world(
    saved: &WorldFoundationSnapshot,
    earthworks: Option<SavedEarthworks>,
) -> Result<World, CityError> {
    let terrain = load_terrain(&saved.terrain)?;
    let hydrology = load_hydrology(&saved.hydrology)?;
    let world = World::from_parts(terrain, hydrology)?.with_origin(Origin {
        climate: Climate {
            // As JavaScript's `seed >>> 0`.
            seed: saved.seed as u32,
            preset: load_preset(saved.config.preset),
        },
        is_generated: saved.mode == WorldFoundationMode::Generated1r,
    });
    Ok(match earthworks {
        None => world,
        Some(SavedEarthworks {
            revision,
            buildable_permissions,
        }) => world.with_history(GroundHistory {
            permissions: buildable_permissions.into_iter().map(u8::from).collect(),
            revision,
        }),
    })
}

fn load_preset(saved: WorldFormPreset) -> Preset {
    match saved {
        WorldFormPreset::Plain => Preset::Plain,
        WorldFormPreset::RiverValley => Preset::RiverValley,
        WorldFormPreset::Basin => Preset::Basin,
        WorldFormPreset::RollingUplands => Preset::RollingUplands,
        WorldFormPreset::RidgeEdge => Preset::RidgeEdge,
        WorldFormPreset::CoastalLowland => Preset::CoastalLowland,
    }
}

fn load_terrain(saved: &TerrainFieldSnapshot) -> Result<Terrain, CityError> {
    let (width, height) = (saved.width as usize, saved.height as usize);
    let mut terrain =
        Terrain::blank(width, height, saved.meters_per_cell).map_err(|_| CityError::Terrain)?;
    if saved.samples.len() != terrain.grid.len() {
        return Err(CityError::Terrain);
    }
    for (index, sample) in saved.samples.iter().enumerate() {
        terrain.elevation[index] = sample.elevation_meters;
        terrain.slope[index] = sample.slope;
        terrain.aspect[index] = sample.aspect_radians;
        // Both crates declare soils and plants in the same order.
        terrain.soil[index] = sample.soil_class as u8;
        terrain.soil_depth[index] = sample.soil_depth_meters;
        terrain.bearing_capacity[index] = sample.bearing_capacity_kpa;
        terrain.bedrock_depth[index] = sample.bedrock_depth_meters;
        terrain.groundwater_depth[index] = sample.groundwater_depth_meters;
        terrain.vegetation[index] = sample.vegetation_class as u8;
        terrain.contamination[index] = sample.contamination_index;
        terrain.preparation[index] = sample.land_preparation_multiplier;
        terrain.surface_water[index] = SurfaceWater::from(sample.surface_water) as u8;
        terrain.buildable[index] = u8::from(sample.buildable);
    }
    Ok(terrain)
}

fn load_hydrology(saved: &HydrologySnapshot) -> Result<Hydrology, CityError> {
    let receiver = saved
        .receiver
        .iter()
        .map(|target| target.map_or(Ok(NO_RECEIVER), i32::try_from))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| CityError::Drainage)?;
    let order = downstream_order(&receiver).map_err(|_| CityError::Drainage)?;

    let mut channel_capacity = vec![f64::NAN; receiver.len()];
    let mut channel_starts = HashMap::new();
    for channel in &saved.channels {
        *channel_capacity
            .get_mut(channel.from_index as usize)
            .ok_or(CityError::Drainage)? = channel.capacity_volume_m3;
        let receiver = receiver.get(channel.from_index as usize).copied();
        if receiver.and_then(|cell| u32::try_from(cell).ok()) != Some(channel.to_index) {
            return Err(CityError::Drainage);
        }
        channel_starts.insert(channel.id.as_str(), channel.from_index as i32);
    }

    let positions: HashMap<_, _> = saved
        .watersheds
        .iter()
        .zip(0_u32..)
        .map(|(watershed, position)| (watershed.id.as_str(), position))
        .collect();
    let watershed = saved
        .watershed_ids
        .iter()
        .map(|id| positions.get(id.as_str()).copied())
        .collect::<Option<Vec<_>>>()
        .ok_or(CityError::Drainage)?;
    let primary_channel = saved
        .watersheds
        .iter()
        .map(|watershed| match &watershed.primary_channel_id {
            None => Some(NO_CHANNEL),
            Some(id) => channel_starts.get(id.as_str()).copied(),
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(CityError::Drainage)?;

    Ok(Hydrology {
        conditioned_elevation: saved.conditioned_elevation_meters.clone(),
        receiver,
        order,
        accumulation: saved.flow_accumulation.clone(),
        watershed,
        susceptibility: saved.flood_susceptibility.clone(),
        channel_capacity,
        watersheds: Watersheds {
            outlet: saved.watersheds.iter().map(|w| w.outlet_index).collect(),
            members: saved.watersheds.iter().map(|w| w.member_count).collect(),
            primary_channel,
        },
    })
}

/// Reads what is saved for each building. Nothing depends on buildings that are gone.
/// How many times what a building sends in one pass comes up from the sewers in each pass of
/// a flood.
const FLOODED_SEWERS: u64 = 3;

fn harm(soil: &Soil, heating: &Heating, air: &Air, cell: usize) -> f64 {
    f64::min(1.0, air.harm(cell) + soil.harm(cell) + heating.harm(cell))
}

fn by_cell<S, T: From<S>>(saved: BTreeMap<String, S>, grid: &Grid) -> HashMap<usize, T> {
    let known = saved.into_iter().filter_map(|(building, value)| {
        let lot = building.strip_prefix("building:")?;
        Some((lot_cell(lot, grid)?, value.into()))
    });
    known.collect()
}

fn is_home(building: &LotBuilding) -> bool {
    building.status == LotBuildingStatus::Occupied && building.definition.has_homes()
}

/// How many residents a building in use has room for, if it is residential.
fn room_at(buildings: &Buildings, public_homes: &PublicHomes, cell: usize) -> Option<Room> {
    let building = buildings.on_lots().get(&cell);
    let building = building.filter(|building| is_home(building))?;
    Some(if public_homes.is_at(cell) {
        Room::of_public(building.definition)
    } else {
        Room::of(building.definition)
    })
}
