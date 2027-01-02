//! Everything that players can change in a city.
//!
//! Each edit here has a public method of [`City`], which does what the method that starts with
//! `do_` says, and notes it in the [`Journal`] if it was not refused. So a session can be
//! played again from where its journal starts. Whatever changes a city between two ticks must
//! be one of them.

use crate::Invalid;
use crate::culture::MonthHasBegun;
use crate::difficulty::SandboxStays;
use prism_domain::advertising::{Audience, Reach};
use prism_domain::appeals::SavedAppeal as Appeal;
use prism_domain::cadastre::resurvey::SurveyRefusal;
use prism_domain::community::Support;
use prism_domain::compat::city_save::{ByZone, SavedPolicy};
use prism_domain::culture::{CultureMonth, Funding};
use prism_domain::difficulty::Difficulty;
use prism_domain::economy::Sector;
use prism_domain::economy::{
    DispatchOrdering, LoadingOverflow, ReceivingWindow, WarehouseAdmission,
};
use prism_domain::elections::Concern;
use prism_domain::emission_tax::EmissionRate;
use prism_domain::evictions::Rule;
use prism_domain::family_allowance::{Allowance, Families};
use prism_domain::flood_insurance::Cover;
use prism_domain::flu::Distance;
use prism_domain::grants::Ask;
use prism_domain::inspections::{Strictness, Visits};
use prism_domain::justice::{Bench, Sentence};
use prism_domain::minimum_wage::MinimumWage;
use prism_domain::mods::ModFile;
use prism_domain::nightlife::OpeningHours;
use prism_domain::parking::CurbRule;
use prism_domain::pensions::SetAside;
use prism_domain::reconstruction::First;
use prism_domain::referendums::Question;
use prism_domain::rent_assistance::Help;
use prism_domain::rent_limit::Rise;
use prism_domain::research::Effort;
use prism_domain::transit::{DepotKind, StopKind, TransitMode};
use prism_world::earthworks::{Earthworks, Operation, Quote};
use serde::{Deserialize, Serialize};

use super::earthworks::EarthworksRefusal;
use super::streets::ResurfaceRefusal;
use super::transit::{
    LineService, PlaceDepotRefusal, StationInteriorEdit, StationInteriorRefusal, TunnelRefusal,
};
use super::{
    BuildRoadRefusal, City, ClearRefusal, Cleared, IsolationRefusal, PlaceRefusal,
    PlaceUtilityRefusal, RenewalRefusal,
};
use crate::areas::{AreaRefusal, AreaRules};
use crate::batteries::BatteryRefusal;
use crate::bonds::{
    BondRefusal, Extension, ExtensionRefusal, Offer, Refinancing, RefinancingRefusal, RepayRefusal,
};
use crate::breakdowns::CareRefusal;
use crate::definitions::ModError;
use crate::goals::{Goal, Reward, RewardRefusal};

use crate::carbon::{AgreementRefusal, InvalidShare};
use crate::chronicle::{Note, NoteRefusal};
use crate::college::{Course, NoSuchFee, NoSuchPlaces};
use crate::economy::names::{LineNumber, StopNumber};
use crate::elections::CampaignRefusal;
use crate::festivals::FestivalRefusal;
use crate::funerals::Kind as PlaceOfRest;
use crate::grants::NoOffer as NothingOffered;
use crate::grants::{ApplicationRefusal, BargainRefusal, Grant, Project as GrantProject};
use crate::heritage::HeritageRefusal;
use crate::hotels::{HotelKind, NoSuchLimit, NoSuchTax};
use crate::journal::Journal;
use crate::junctions::ControlRefusal;
use crate::libraries::{Hours, NoLibrary};
use crate::obstructions::WorksRefusal;
use crate::oversight::NothingToSay;
use crate::parking::{CurbRefusal, InvalidMeterRate};
use crate::parks::ParkKind;
use crate::petitions::{NothingToAnswer, Petition};
use crate::profit_tax::ProfitRate;
use crate::promises::{Promise, PromiseRefusal};
use crate::property::mortgages::{LoanOffer, LoanRefusal};
use crate::protests::{March, ProtestRefusal};
use crate::public_homes::{HomesRefusal, Plan, PublicRent};
use crate::referendums::ReferendumRefusal;
use crate::renewables::{Source, SourceRefusal};
use crate::rescue::RescueRefusal;
use crate::research::{
    ClinicalQuote, ClinicalRefusal, NoCollege, PatentRefusal, PatentStage, PrivateResearchQuote,
    PrivateResearchRefusal,
};
use crate::roads::RoadKind;
use crate::service_reports::ClosingRefusal;
use crate::services::{Department, FleetRefusal, ServiceKind};
use crate::shelters::BedsRefusal;
use crate::signals::{Control, SignalTiming};
use crate::stadium::NoSuchPrice;
use crate::subsidies::{MovingHelp, Support as Subsidy};
use crate::tariffs::{NoSuchShare, SocialTariff};
use crate::taxes::TaxRefusal;
use crate::tolls::{InvalidTollRate, TollCapRefusal, TollRefusal};
use crate::transit::StopsRefusal;
use crate::upkeep::RenewalQuote;
use crate::utilities::UtilityKind;
use crate::utility_board::{PriceRefusal, TooEarly};
use crate::water_charges::FeeRefusal;
use crate::zones::Zoning;

/// Whether an edit did anything that has to be noted.
trait Outcome {
    fn is_refusal(&self) -> bool {
        false
    }
}

impl Outcome for () {}
impl Outcome for bool {}
impl Outcome for f64 {}
impl<T> Outcome for Option<T> {
    fn is_refusal(&self) -> bool {
        self.is_none()
    }
}
impl<T, E> Outcome for Result<T, E> {
    fn is_refusal(&self) -> bool {
        self.is_err()
    }
}

/// How an argument is kept.
macro_rules! kept {
    ($given:ty) => {
        $given
    };
    ($given:ty, $kept:ty) => {
        $kept
    };
}

/// An argument from one that was kept.
macro_rules! given {
    ($name:ident) => {
        *$name
    };
    ($name:ident, $kept:ty) => {
        $name
    };
}

/// Lists edits: the name of the [`Edit`], of the public method and of the one that does it.
/// `=>` says how an argument is kept that is only borrowed.
macro_rules! edits {
    ($($edit:ident $method:ident $does:ident(
        $($(#[$meta:meta])? $name:ident: $given:ty $(=> $kept:ty)?),*
    ) -> $outcome:ty;)*) => {
        /// An edit, with all that is needed to make it again.
        #[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
        #[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
        pub enum Edit {
            $($edit { $($(#[$meta])? $name: kept!($given $(, $kept)?)),* },)*
        }

        impl Edit {
            /// The names of the methods of [`City`] that are edits.
            pub const METHODS: &[&str] = &[$(stringify!($method)),*];
        }

        impl City {
            $(
                #[doc = concat!("See `", stringify!($does), "`.")]
                pub fn $method(&mut self, $($name: $given),*) -> $outcome {
                    let edit = Edit::$edit { $($name: $name.to_owned()),* };
                    self.start_journal();
                    let outcome = self.$does($($name),*);
                    if !Outcome::is_refusal(&outcome) {
                        self.journal.note(self.tick, edit);
                    }
                    outcome
                }
            )*

            /// Makes an edit again. Returns whether it was possible.
            pub fn redo(&mut self, edit: &Edit) -> bool {
                match edit {
                    $(Edit::$edit { $($name),* } => {
                        let outcome = self.$method($(given!($name $(, $kept)?)),*);
                        !Outcome::is_refusal(&outcome)
                    })*
                }
            }
        }
    };
}

/// What [`Earthworks`] are, for a journal.
#[derive(Deserialize, Serialize)]
#[serde(remote = "Earthworks", rename_all = "camelCase")]
struct WorkOnGround {
    x: f64,
    y: f64,
    radius: f64,
    #[serde(with = "Change")]
    operation: Operation,
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Operation", rename_all = "camelCase")]
enum Change {
    Raise(f64),
    Lower(f64),
    Level,
}

edits! {
    WriteNote write_note do_write_note(text: &str => String) -> Result<(), NoteRefusal>;
    RemoveNote remove_note do_remove_note(number: usize) -> Result<Note, NoteRefusal>;
    AddMod add_mod do_add_mod(file: &ModFile => ModFile) -> Result<(), ModError>;
    ApplyForGrant apply_for_grant do_apply_for_grant(project: GrantProject) -> Result<Grant, ApplicationRefusal>;
    AcceptGrant accept_grant do_accept_grant() -> Result<Grant, NothingOffered>;
    AcceptLoan accept_loan do_accept_loan(cell: usize, offer: &LoanOffer => LoanOffer) -> Result<(), LoanRefusal>;
    AcceptRescue accept_rescue do_accept_rescue() -> Result<f64, RescueRefusal>;
    AddBattery add_battery do_add_battery(cell: usize) -> Result<(), BatteryRefusal>;
    AdmitFraud admit_fraud do_admit_fraud() -> Result<f64, NothingToSay>;
    AddressAdvertising address_advertising do_address_advertising(audience: Audience) -> ();
    Advertise advertise do_advertise(reach: Reach) -> ();
    ApplyRentCovenant apply_rent_covenant do_apply_rent_covenant(cell: usize, identity: u64, gross_cents: i64, first_bill: u64, months: u8) -> Result<(), crate::rent_limit::CovenantRefusal>;
    AssistRenters assist_renters do_assist_renters(help: Help) -> ();
    Bargain bargain do_bargain(ask: Ask) -> Result<Grant, BargainRefusal>;
    Begin begin do_begin(difficulty: Difficulty) -> ();
    ChangeLevel change_level do_change_level(level: Difficulty) -> Result<(), SandboxStays>;
    SetPublicRent set_public_rent do_set_public_rent(rent: PublicRent) -> ();
    BuildPublicHomes build_public_homes do_build_public_homes(cell: usize, kind: &str => String) -> Result<Plan, HomesRefusal>;
    BuildRoad build_road do_build_road(path: &[(f64, f64)] => Vec<(f64, f64)>, kind: RoadKind) -> Result<f64, BuildRoadRefusal>;
    BuildStepFree build_step_free do_build_step_free(is_built: bool) -> ();
    CallReferendum call_referendum do_call_referendum(question: Question) -> Result<f64, ReferendumRefusal>;
    VoteOnBonds vote_on_bonds do_vote_on_bonds() -> Result<crate::elections::CouncilTally, crate::elections::CouncilRefusal>;
    ChangePolicy change_policy do_change_policy(policy: SavedPolicy) -> Result<(), Invalid>;
    ChangeSource change_source do_change_source(cell: usize, source: Source) -> Result<(), SourceRefusal>;
    ChooseReward choose_reward do_choose_reward(reward: Reward) -> Result<Goal, RewardRefusal>;
    ChooseSpecialistReferrals choose_specialist_referrals do_choose_specialist_referrals(offered: bool) -> ();
    StaffCourt staff_court do_staff_court(bench: Bench) -> ();
    ChooseSentence choose_sentence do_choose_sentence(sentence: Sentence) -> ();
    ClearProtest clear_protest do_clear_protest() -> Result<March, ProtestRefusal>;
    CloseLandfill close_landfill do_close_landfill(name: &str => String) -> Result<(), ClosingRefusal>;
    CreateLine create_line do_create_line(mode: TransitMode, name: &str => String) -> Option<LineNumber>;
    DeclineAppeal decline_appeal do_decline_appeal() -> Result<Appeal, NothingToAnswer>;
    ContinueAppeal continue_appeal do_continue_appeal() -> Result<Appeal, crate::appeals::ContinuanceRefusal>;
    DeclinePetition decline_petition do_decline_petition() -> Result<Petition, NothingToAnswer>;
    DefaultOnBonds default_on_bonds do_default_on_bonds() -> Result<f64, RescueRefusal>;
    DeleteLine delete_line do_delete_line(line: LineNumber) -> Option<f64>;
    DenyFraud deny_fraud do_deny_fraud() -> Result<(), NothingToSay>;
    DigTunnels dig_tunnels do_dig_tunnels(line: LineNumber) -> Result<f64, TunnelRefusal>;
    DrawArea draw_area do_draw_area(area: Option<u32>, cells: &[usize] => Vec<usize>) -> Result<u32, AreaRefusal>;
    DrillWells drill_wells do_drill_wells(has_wells: bool) -> ();
    EndProtection end_protection do_end_protection(cell: usize) -> Result<u64, HeritageRefusal>;
    FundCulture fund_culture do_fund_culture(funding: Funding) -> ();
    FundResearch fund_research do_fund_research(effort: Effort) -> Result<(), NoCollege>;
    FileResearchPatent file_research_patent do_file_research_patent(stage: PatentStage) -> Result<f64, PatentRefusal>;
    CommissionClinicalStudy commission_clinical_study do_commission_clinical_study(cell: usize, cases: u64) -> Result<ClinicalQuote, ClinicalRefusal>;
    CommissionPrivateResearch commission_private_research do_commission_private_research(cell: usize, firm_id: &str => String, staff: u32, fee_cents: i64) -> Result<PrivateResearchQuote, PrivateResearchRefusal>;
    GivePromise give_promise do_give_promise(topic: Concern) -> Result<Promise, PromiseRefusal>;
    GrowStepByStep grow_step_by_step do_grow_step_by_step(is_wanted: bool) -> ();
    HoldHearings hold_hearings do_hold_hearings(are_held: bool) -> ();
    HoldSiteHearing hold_site_hearing do_hold_site_hearing(key: &str => String, filed: i64) -> Result<i64, crate::property::permits::SiteHearingRefusal>;
    SetSeasonalPricing set_seasonal_pricing do_set_seasonal_pricing(enabled: bool) -> ();
    HoldWinterMarket hold_winter_market do_hold_winter_market(is_held: bool) -> ();
    InsureAgainstFloods insure_against_floods do_insure_against_floods(cover: Cover) -> ();
    IsolateStation isolate_station do_isolate_station(cell: usize, isolated: bool) -> Result<(), IsolationRefusal>;
    IsolatePrimaryStation isolate_primary_station do_isolate_primary_station(cell: usize, isolated: bool) -> Result<(), IsolationRefusal>;
    IssueBond issue_bond do_issue_bond(amount: f64, months: u32) -> Result<Offer, BondRefusal>;
    JoinClimateAgreement join_climate_agreement do_join_climate_agreement() -> Result<(), AgreementRefusal>;
    KeepDistance keep_distance do_keep_distance(distance: Distance) -> ();
    LeaveClimateAgreement leave_climate_agreement do_leave_climate_agreement() -> Result<(), AgreementRefusal>;
    LightParks light_parks do_light_parks(are_lit: bool) -> ();
    LimitGuests limit_guests do_limit_guests(limited: bool) -> ();
    LimitRents limit_rents do_limit_rents(rise: Option<Rise>) -> ();
    LimitRooms limit_rooms do_limit_rooms(percent: u32) -> Result<(), NoSuchLimit>;
    OfferCheckups offer_checkups do_offer_checkups(offered: bool) -> ();
    OfferMeals offer_meals do_offer_meals(offered: bool) -> ();
    OfferVaccinations offer_vaccinations do_offer_vaccinations(offered: bool) -> ();
    OpenCoolingCenters open_cooling_centers do_open_cooling_centers(open: bool) -> ();
    OverhaulUtility overhaul_utility do_overhaul_utility(cell: usize, agreed: f64) -> Result<f64, CareRefusal>;
    ExpandFreightSlots expand_freight_slots do_expand_freight_slots(expected: u64) -> Result<super::freight_expansion::Quote, super::freight_expansion::Refusal>;
    TreatSoil treat_soil do_treat_soil(cell: usize, expected: f64) -> Result<super::soil_treatment::Quote, super::soil_treatment::Refusal>;
    ReserveUtilityCorridor reserve_utility_corridor do_reserve_utility_corridor(cell: usize, parcel: &str => String) -> Result<(), super::utility_corridors::Refusal>;
    ReleaseUtilityCorridor release_utility_corridor do_release_utility_corridor(cell: usize, parcel: &str => String) -> Result<(), super::utility_corridors::Refusal>;
    RelocateUtilityCorridor relocate_utility_corridor do_relocate_utility_corridor(source_cell: usize, source_parcel: &str => String, target_cell: usize, target_parcel: &str => String) -> Result<(), super::utility_corridors::Refusal>;
    PaintZone paint_zone do_paint_zone(cells: &[(f64, f64)] => Vec<(f64, f64)>, kind: Zoning) -> Result<usize, SurveyRefusal>;
    PayAuditors pay_auditors do_pay_auditors(is_paid: bool) -> ();
    PayCounselors pay_counselors do_pay_counselors(is_paid: bool) -> ();
    SetCounselingDesk set_counseling_desk do_set_counseling_desk(site: Option<u64>) -> Result<(), String>;
    ChooseStressRelocation choose_stress_relocation do_choose_stress_relocation(enabled: bool) -> ();
    PayFamilyDoctors pay_family_doctors do_pay_family_doctors(are_paid: bool) -> ();
    PayForApprentices pay_for_apprentices do_pay_for_apprentices(are_paid: bool) -> ();
    PayMedicines pay_medicines do_pay_medicines(are_paid: bool) -> ();
    PlaceCemetery place_cemetery do_place_cemetery(kind: PlaceOfRest, x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceCollege place_college do_place_college(x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceDepot place_depot do_place_depot(kind: DepotKind, x: f64, y: f64) -> Result<(), PlaceDepotRefusal>;
    PlaceHotel place_hotel do_place_hotel(kind: HotelKind, x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceLibrary place_library do_place_library(x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlacePark place_park do_place_park(kind: ParkKind, x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceService place_service do_place_service(kind: ServiceKind, x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceHeatPlant place_heat_plant do_place_heat_plant(x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceShelter place_shelter do_place_shelter(x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceStadium place_stadium do_place_stadium(x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceStop place_stop do_place_stop(kind: StopKind, x: f64, y: f64) -> Result<(), PlaceRefusal>;
    PlaceUtility place_utility do_place_utility(kind: UtilityKind, x: f64, y: f64) -> Result<(), PlaceUtilityRefusal>;
    PlanCourses plan_courses do_plan_courses(course: Course, places: u32) -> Result<(), NoSuchPlaces>;
    PlanFestival plan_festival do_plan_festival(park: usize, tick: u64, price: u32) -> Result<f64, FestivalRefusal>;
    HelpToMove help_to_move do_help_to_move(help: MovingHelp) -> ();
    HelpWithRepairs help_with_repairs do_help_with_repairs(helps: bool) -> ();
    PlanCultureMonth plan_culture_month do_plan_culture_month(month: Option<CultureMonth>) -> Result<(), MonthHasBegun>;
    PlanInspections plan_inspections do_plan_inspections(visits: Visits, strictness: Strictness) -> ();
    SetSiteCommissioning set_site_commissioning do_set_site_commissioning(cell: usize, identity: u64, required: bool) -> Result<(), String>;
    SetSiteOrder set_site_order do_set_site_order(cell: usize, identity: u64, price: f64, add: bool) -> Option<()>;
    PlanReconstruction plan_reconstruction do_plan_reconstruction(first: Option<First>, stronger: bool) -> ();
    PlantStreetTrees plant_street_trees do_plant_street_trees(are_planted: bool) -> ();
    PrepareBuildings prepare_buildings do_prepare_buildings(prepares: bool) -> ();
    PromiseAppeal promise_appeal do_promise_appeal() -> Result<Appeal, NothingToAnswer>;
    PromisePensions promise_pensions do_promise_pensions(is_promised: bool) -> ();
    PromisePetition promise_petition do_promise_petition() -> Result<Petition, NothingToAnswer>;
    PromoteTrade promote_trade do_promote_trade(sector: Option<Sector>) -> ();
    Protect protect do_protect(cell: usize) -> Result<(), HeritageRefusal>;
    PublishBooks publish_books do_publish_books(is_public: bool) -> ();
    PutCrewsOnCall put_crews_on_call do_put_crews_on_call(on_call: bool) -> ();
    PutUpFloodBarriers put_up_flood_barriers do_put_up_flood_barriers(on_call: bool) -> ();
    Recruit recruit do_recruit(recruits: bool) -> ();
    PayToStay pay_to_stay do_pay_to_stay(are_paid: bool) -> ();
    ExtendBond extend_bond do_extend_bond(number: u32) -> Result<Extension, ExtensionRefusal>;
    Refinance refinance do_refinance(number: u32) -> Result<Refinancing, RefinancingRefusal>;
    RenewPark renew_park do_renew_park(cell: usize, agreed: f64) -> Result<f64, CareRefusal>;
    RenewService renew_service do_renew_service(expected: &RenewalQuote => RenewalQuote) -> Result<f64, RenewalRefusal>;
    RepayBond repay_bond do_repay_bond(number: u32) -> Result<f64, RepayRefusal>;
    RepayRescue repay_rescue do_repay_rescue() -> Result<f64, RescueRefusal>;
    RequireFactoryFilters require_factory_filters do_require_factory_filters(required: bool) -> ();
    RequireStrongBuildings require_strong_buildings do_require_strong_buildings(is_strict: bool) -> ();
    Resurface resurface do_resurface(cell: usize) -> Result<u32, ResurfaceRefusal>;
    ResurfaceBridge resurface_bridge do_resurface_bridge(cell: usize, fingerprint: &str => String) -> Result<u32, crate::pavement::BridgeUpkeepRefusal>;
    RuleEvictions rule_evictions do_rule_evictions(rule: Option<Rule>) -> ();
    RemoveArea remove_area do_remove_area(area: u32) -> Result<(), AreaRefusal>;
    RunLaboratory run_laboratory do_run_laboratory(runs: bool) -> ();
    OfferCatchUp offer_catch_up do_offer_catch_up(offered: bool) -> ();
    OfferSchoolPreparation offer_school_preparation do_offer_school_preparation(offered: bool) -> ();
    RunSchoolBuses run_school_buses do_run_school_buses(has_buses: bool) -> ();
    RushRepair rush_repair do_rush_repair(cell: usize) -> Result<f64, CareRefusal>;
    SaveForPensions save_for_pensions do_save_for_pensions(set_aside: SetAside) -> ();
    SetWaterReuse set_water_reuse do_set_water_reuse(reuse: bool) -> ();
    SaveWater save_water do_save_water(saves: bool) -> ();
    ReserveDroughtSources reserve_drought_sources do_reserve_drought_sources(reserve: bool) -> ();
    Sculpt sculpt do_sculpt(#[serde(with = "WorkOnGround")] work: Earthworks) -> Result<Quote, EarthworksRefusal>;
    SetCleanPower set_clean_power do_set_clean_power(share: f64) -> Result<(), InvalidShare>;
    SellPower sell_power do_sell_power(sells: bool) -> ();
    SetAreaRules set_area_rules do_set_area_rules(area: u32, rules: AreaRules) -> Result<(), AreaRefusal>;
    SetCurbRule set_curb_rule do_set_curb_rule(cell: usize, rule: Option<CurbRule>) -> Result<(), CurbRefusal>;
    SetDeadlines set_deadlines do_set_deadlines(are_set: bool) -> ();
    SetFleet set_fleet do_set_fleet(cell: usize, vehicles: u32) -> Result<(), FleetRefusal>;
    SetFunding set_funding do_set_funding(department: Department, percent: f64) -> f64;
    SetJunctionControl set_junction_control do_set_junction_control(cell: usize, control: Control) -> Result<(), ControlRefusal>;
    SetLibraryHours set_library_hours do_set_library_hours(cell: usize, hours: Hours) -> Result<(), NoLibrary>;
    SetIntegratedFares set_integrated_fares do_set_integrated_fares(enabled: bool) -> ();
    SetConnectionHold set_connection_hold do_set_connection_hold(line: LineNumber, ticks: u64) -> Result<(), crate::transit::ConnectionHoldRefusal>;
    SetLineService set_line_service do_set_line_service(line: LineNumber, service: LineService) -> ();
    SetStationInterior set_station_interior do_set_station_interior(stop: StopNumber, action: StationInteriorEdit) -> Result<f64, StationInteriorRefusal>;
    SetLineStops set_line_stops do_set_line_stops(line: LineNumber, stops: &[StopNumber] => Vec<StopNumber>) -> Result<(), StopsRefusal>;
    SetMatchPrice set_match_price do_set_match_price(price: u32) -> Result<(), NoSuchPrice>;
    SetMeterRate set_meter_rate do_set_meter_rate(rate: f64) -> Result<(), InvalidMeterRate>;
    SetMinimumWage set_minimum_wage do_set_minimum_wage(wage: Option<MinimumWage>) -> ();
    SetSocialTariff set_social_tariff do_set_social_tariff(tariff: SocialTariff) -> ();
    SetOpeningHours set_opening_hours do_set_opening_hours(hours: OpeningHours) -> ();
    ReviewAssessment review_assessment do_review_assessment(cell: usize) -> Result<super::assessment::Correction, super::assessment::Refusal>;
    ReviewAssessmentMultiple review_assessment_multiple do_review_assessment_multiple(cell: usize, identity: u64, discount_percent: u8, bill_tick: u64, bills: u8) -> Result<super::assessment::Correction, super::assessment::Refusal>;
    SetProfitTax set_profit_tax do_set_profit_tax(rate: ProfitRate) -> ();
    SetRenewalBudget set_renewal_budget do_set_renewal_budget(monthly: u32) -> Result<(), Invalid>;
    SetReserveFund set_reserve_fund do_set_reserve_fund(months: u32) -> Result<f64, Invalid>;
    SetRoadAppropriation set_road_appropriation do_set_road_appropriation(limit_cents: Option<u64>) -> Result<(), crate::treasury::AppropriationRefusal>;
    SetRoadWorks set_road_works do_set_road_works(cells: [usize; 2], duration: Option<f64>) -> Result<(), WorksRefusal>;
    StartConstructionClosure start_construction_closure do_start_construction_closure(cells: [usize; 2], duration: f64) -> Result<(), WorksRefusal>;
    BuyFirmEquipment buy_firm_equipment do_buy_firm_equipment(cell: usize, firm_id: &str => String, price_cents: i64, reserve_cents: i64) -> Result<(), crate::economy::equipment::EquipmentRefusal>;
    SetHouseholdKindHistory set_household_kind_history do_set_household_kind_history(enabled: bool) -> ();
    SetDomesticPriceLock set_domestic_price_lock do_set_domestic_price_lock(enabled: bool) -> ();
    SetReceivingWindow set_receiving_window do_set_receiving_window(window: ReceivingWindow) -> ();
    SetWarehouseAdmission set_warehouse_admission do_set_warehouse_admission(admission: WarehouseAdmission) -> ();
    SetDispatchOrdering set_dispatch_ordering do_set_dispatch_ordering(ordering: DispatchOrdering) -> ();
    SetLoadingOverflow set_loading_overflow do_set_loading_overflow(overflow: LoadingOverflow) -> ();
    SetGatewayImportQuota set_gateway_import_quota do_set_gateway_import_quota(cell: usize, units: Option<u32>) -> Result<(), crate::economy::GatewayQuotaRefusal>;
    SetRoomTax set_room_tax do_set_room_tax(dollars: u32) -> Result<(), NoSuchTax>;
    SetSewagePrice set_sewage_price do_set_sewage_price(price: f64) -> Result<(), PriceRefusal>;
    SetSewageShare set_sewage_share do_set_sewage_share(share: f64) -> Result<(), NoSuchShare>;
    SetShelterBeds set_shelter_beds do_set_shelter_beds(cell: usize, beds: u32) -> Result<(), BedsRefusal>;
    SetSignalTiming set_signal_timing do_set_signal_timing(cell: usize, timing: Option<SignalTiming>) -> Result<(), ControlRefusal>;
    SetTaxes set_taxes do_set_taxes(rates: ByZone) -> Result<(), TaxRefusal>;
    LetTollsFollowTraffic let_tolls_follow_traffic do_let_tolls_follow_traffic(follows: bool) -> ();
    SetTollRate set_toll_rate do_set_toll_rate(rate: f64) -> Result<(), InvalidTollRate>;
    SetTollPointCap set_toll_point_cap do_set_toll_point_cap(cell: usize, max_cents: Option<u32>) -> Result<(), TollCapRefusal>;
    SetTuition set_tuition do_set_tuition(dollars: u32) -> Result<(), NoSuchFee>;
    SetTurnBan set_turn_ban do_set_turn_ban(turn: usize, banned: bool) -> bool;
    SetThroughTurnBan set_through_turn_ban do_set_through_turn_ban(turn: usize, banned: bool) -> Option<()>;
    SetWaterPrice set_water_price do_set_water_price(price: f64) -> Result<(), PriceRefusal>;
    SetWaterFee set_water_fee do_set_water_fee(fee: f64) -> Result<(), FeeRefusal>;
    SetWaterShare set_water_share do_set_water_share(share: f64) -> Result<(), NoSuchShare>;
    AdoptTermLimits adopt_term_limits do_adopt_term_limits() -> Result<(), crate::elections::CharterAlreadyAdopted>;
    StartCampaign start_campaign do_start_campaign(topic: Concern) -> Result<f64, CampaignRefusal>;
    SupportFamilies support_families do_support_families(allowance: Allowance) -> ();
    SupportOnly support_only do_support_only(families: Families) -> ();
    SupportFirms support_firms do_support_firms(support: Subsidy) -> ();
    SupportGroups support_groups do_support_groups(support: Support) -> ();
    ChooseCommunityArea choose_community_area do_choose_community_area(area: Option<u32>) -> Result<(), String>;
    TalkWithProtesters talk_with_protesters do_talk_with_protesters() -> Result<March, ProtestRefusal>;
    TaxEmissions tax_emissions do_tax_emissions(rate: EmissionRate) -> ();
    TearDown tear_down do_tear_down(cell: usize) -> Result<Cleared, ClearRefusal>;
    ToggleRoundabout toggle_roundabout do_toggle_roundabout(cell: usize) -> Result<bool, ControlRefusal>;
    ToggleTollPoint toggle_toll_point do_toggle_toll_point(cell: usize) -> Result<bool, TollRefusal>;
    UseUtilityBoard use_utility_board do_use_utility_board(is_wanted: bool) -> Result<(), TooEarly>;
}

impl City {
    /// What players did since the journal starts.
    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    /// Goes on with the journal of the city from which this one was saved.
    pub fn go_on_with(&mut self, journal: Journal) {
        self.journal = journal;
    }

    /// The journal starts with the city from before the first edit.
    fn start_journal(&mut self) {
        if self.journal.is_full() {
            self.journal = Journal::default();
        }
        if !self.journal.has_start() {
            // Without one, there is nothing to play again.
            if let Some(start) = self.save_file() {
                self.journal.start(start);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// What changes a city, but only as a part of a tick, or on its own page.
    const NO_EDITS: [&str; 37] = [
        "advance_parking",
        "advance_projects",
        "advance_renovations",
        "age_buildings",
        "build",
        "clear",
        "go_on_with",
        "grow",
        "prepare_streets",
        "price_homes",
        "redo",
        "rehome",
        "run_city_round",
        "run_economy",
        "appraise_land",
        "run_land_market",
        "run_life_cycle",
        "run_property_month",
        "measure_services",
        "run_service_round",
        "run_services",
        "set_payment_ratio",
        "set_workers",
        "set_policy",
        // The city never reads it.
        "set_speed",
        "settle",
        "settle_buildings",
        "settle_households",
        "settle_residents",
        "settle_transit",
        "step",
        "step_field_services",
        "step_traffic",
        "step_transit",
        "step_travel",
        "step_watched",
        "transit_mut",
    ];

    /// The names of all public methods with `&mut self` in the files of [`City`].
    fn changing_methods() -> BTreeSet<String> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![folder.join("city.rs")];
        let inner = std::fs::read_dir(folder.join("city")).unwrap();
        files.extend(inner.map(|it| it.unwrap().path()));
        let mut names = BTreeSet::new();
        for file in files.iter().filter(|it| !it.ends_with("edits.rs")) {
            let text = std::fs::read_to_string(file).unwrap();
            for method in text.split("\n    pub fn ").skip(1) {
                let (name, rest) = method.split_once('(').unwrap();
                if rest.trim_start().starts_with("&mut self") {
                    names.insert(name.split('<').next().unwrap().to_owned());
                }
            }
        }
        names
    }

    #[test]
    fn whatever_players_can_change_is_an_edit() {
        let known: BTreeSet<_> = NO_EDITS.iter().map(|it| (*it).to_owned()).collect();
        let others: Vec<_> = changing_methods()
            .into_iter()
            .filter(|it| !known.contains(it) && it != "units")
            .collect();
        assert_eq!(
            others,
            Vec::<String>::new(),
            "add them to `edits!`, or to `NO_EDITS` if players cannot reach them"
        );
        assert!(Edit::METHODS.iter().all(|it| !known.contains(*it)));
    }

    #[test]
    fn a_journal_has_what_was_not_refused() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(city.journal().first_save(), None);
        let before = city.save_file().unwrap();
        city.set_water_price(1.0).unwrap();
        assert!(city.set_water_price(-1.0).is_err());
        city.step().unwrap();
        city.light_parks(true);

        let journal = city.journal();
        assert_eq!(journal.first_save(), Some(before.as_slice()));
        let edits: Vec<_> = journal.entries().iter().map(|it| &it.edit).collect();
        assert_eq!(
            edits,
            [
                &Edit::SetWaterPrice { price: 1.0 },
                &Edit::LightParks { are_lit: true }
            ]
        );
        let ticks: Vec<_> = journal.entries().iter().map(|it| it.tick).collect();
        assert_eq!(ticks, [city.tick - 1, city.tick]);
    }

    #[test]
    fn edits_can_be_written_down() {
        let work = Earthworks {
            x: 1.5,
            y: 2.0,
            radius: 3.0,
            operation: Operation::Raise(0.1),
        };
        let edits = [
            Edit::Sculpt { work },
            Edit::BuildRoad {
                path: vec![(1.0, 2.0), (1.5, 2.0)],
                kind: RoadKind::Local,
            },
            Edit::AcceptGrant {},
            Edit::SetSignalTiming {
                cell: 7,
                timing: None,
            },
        ];
        let text = serde_json::to_string(&edits).unwrap();
        assert!(text.contains(r#""do":"buildRoad""#), "{text}");
        assert_eq!(serde_json::from_str::<Vec<Edit>>(&text).unwrap(), edits);
    }
}
