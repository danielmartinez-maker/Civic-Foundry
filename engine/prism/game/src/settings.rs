//! What players set for the whole city, each from a short list: one line here is all that the
//! page needs to show it, to change it and to undo that.

use prism_city::city::City;
use prism_city::difficulty::Difficulty;
use prism_city::evictions::Rule;
use prism_city::flood_insurance::Cover;
use prism_city::inspections::{Strictness, Visits};
use prism_city::pensions::SetAside;
use prism_city::profit_tax::ProfitRate;
use prism_city::public_homes::{self, PublicRent};
use prism_city::reconstruction::First;
use prism_city::rent_assistance::Help;
use prism_city::rent_limit::Rise;
use prism_city::subsidies::{MovingHelp, Support as Subsidy};
use prism_city::taxis::Licenses;
use prism_domain::advertising::{Audience, Reach};
use prism_domain::car_tax::CarRate;
use prism_domain::community::Support;
use prism_domain::culture::{CultureMonth, Funding};
use prism_domain::economy::{
    DispatchOrdering, LoadingOverflow, ReceivingWindow, Sector, WarehouseAdmission,
};
use prism_domain::emission_tax::EmissionRate;
use prism_domain::family_allowance::{Allowance, Families};
use prism_domain::fields::Crops;
use prism_domain::flu::Distance;
use prism_domain::justice::{Bench, Sentence};
use prism_domain::minimum_wage::MinimumWage;
use prism_domain::nightlife::OpeningHours;
use prism_domain::social_tariff::SocialTariff;
use prism_domain::subsidies::Trade;
use prism_domain::wage_tax::WageRate;
use prism_domain::woods::Cutting;

use crate::panels::{
    counselors, crowds, culture, debt_rule, difficulty, family_allowance, flood_insurance, justice,
    minimum_wage, reconstruction, rent_limit, reserve_fund, rows::percent, specialties, subsidies,
    tariffs, utility_board,
};

/// What players read after a change, or why there was none.
pub type Answer = Result<String, String>;

pub struct Setting {
    /// The field of the page has the attribute `data-` and this.
    pub field: &'static str,
    /// What undoing it is called.
    pub label: &'static str,
    /// What the field can be.
    pub options: &'static [&'static str],
    /// The option that the city has now.
    pub now: fn(&City) -> &'static str,
    set: fn(&mut City, &str) -> Option<Answer>,
}

impl Setting {
    /// The name of the attribute that the field has.
    pub fn attribute(&self) -> String {
        format!("data-{}", self.field)
    }

    /// Does nothing for what is not an option.
    pub fn set(&self, city: &mut City, option: &str) -> Option<Answer> {
        (self.set)(city, option)
    }
}

/// What came of a change that the city may refuse.
trait Outcome {
    fn result(self) -> Result<(), String>;
}

impl Outcome for () {
    fn result(self) -> Result<(), String> {
        Ok(())
    }
}

impl Outcome for Result<(), String> {
    fn result(self) -> Result<(), String> {
        self
    }
}

/// A setting from what the city has now, what changes it, and the options with their values.
/// Each option says what it does, or `says` does it for all.
macro_rules! setting {
    ($field:literal, $label:literal, $now:expr, $change:expr,
     $($option:literal = $value:expr, $text:literal;)+) => {
        setting!($field, $label, $now, $change,
            $($option = $value;)+
            says |city| {
                let now = ($now as fn(&City) -> _)(city);
                $(if now == $value { return $text.to_owned(); })+
                String::new()
            })
    };
    ($field:literal, $label:literal, $now:expr, $change:expr,
     $($option:literal = $value:expr;)+ says $says:expr) => {
        Setting {
            field: $field,
            label: $label,
            options: &[$($option),+],
            now: |city| {
                let now = ($now as fn(&City) -> _)(city);
                $(if now == $value { return $option; })+
                ""
            },
            set: |city, option| {
                let value = match option {
                    $($option => $value,)+
                    _ => return None,
                };
                let outcome = ($change as fn(&mut City, _) -> _)(city, value);
                let answer = Outcome::result(outcome);
                Some(answer.map(|()| ($says as fn(&City) -> String)(city)))
            },
        }
    };
}

fn or<T, E>(result: Result<T, E>, refusal: &str) -> Result<(), String> {
    result.map(drop).map_err(|_| refusal.to_owned())
}

fn keep_debt_rule(city: &mut City, is_kept: bool) -> Result<(), String> {
    let result = city.keep_debt_rule(is_kept);
    result.map_err(|it| debt_rule::refusal(city, it))
}

fn support_firms(city: &mut City, share: f64, trade: Trade) -> Result<(), String> {
    let support = Subsidy::new(share, trade).map_err(|_| "Subsidies rejected")?;
    city.support_firms(support);
    Ok(())
}

fn tax_profits(city: &mut City, share: f64, spares_new: bool) -> Result<(), String> {
    let rate = ProfitRate::new(share, spares_new).map_err(|_| "Profit tax rejected")?;
    let offsets_losses = city.profit_tax().rate().offsets_losses();
    city.set_profit_tax(rate.with_losses(offsets_losses));
    Ok(())
}

fn plan_rebuilding(city: &mut City, first: Option<First>, stronger: bool) {
    city.plan_reconstruction(first, stronger);
}

/// Who pays what for one of the two things that flow through pipes.
fn price(price: f64, what: &str) -> String {
    if price == 0.0 {
        format!("{what} is now free.")
    } else {
        let what = what.to_lowercase();
        format!("Homes now pay ${price:.2} for each unit of {what}.")
    }
}

#[rustfmt::skip]
pub const SETTINGS: &[Setting] = &[
    setting!("parking-rate", "Parking price", City::meter_rate,
        |city, rate| or(city.set_meter_rate(rate), "Parking rate rejected"),
        "0" = 0.0; "0.5" = 0.5; "1" = 1.0; "2" = 2.0; "3" = 3.0;
        says |city| match city.meter_rate() {
            0.0 => "Parking is now free citywide.".to_owned(),
            rate => format!("Parking meters set to {rate}× the standard rate."),
        }),
    setting!("toll-rate", "Toll", |city| city.tolls().rate(),
        |city, rate| or(city.set_toll_rate(rate), "Toll rejected"),
        "1" = 1.0; "2" = 2.0; "3" = 3.0; "5" = 5.0; "10" = 10.0;
        says |city| format!("Travelers in cars now pay ${} at each toll point.", city.tolls().rate())),
    setting!("toll-mode", "Tolls with traffic", |city| city.tolls().follows_traffic(), City::let_tolls_follow_traffic,
        "fixed" = false, "Toll points always ask the same.";
        "traffic" = true, "Toll points now ask half on quiet streets and twice as much on busy ones.";),
    setting!("receiving-window", "When firms accept deliveries",
        |city| city.economy().receiving_window(), City::set_receiving_window,
        "anytime" = ReceivingWindow::Anytime; "early" = ReceivingWindow::Early; "late" = ReceivingWindow::Late;
        says |_| "Freight receiving hours updated.".to_owned()),
    setting!("freight-dispatch-order", "Freight dispatch priority",
        |city| city.economy().dispatch_ordering(), City::set_dispatch_ordering,
        "supplyFirst" = DispatchOrdering::SupplyFirst; "oldestFirst" = DispatchOrdering::OldestFirst; "largestFirst" = DispatchOrdering::LargestFirst;
        says |_| "Freight dispatch priority updated.".to_owned()),
    setting!("loading-overflow", "Full loading bays",
        |city| city.economy().loading_overflow(), City::set_loading_overflow,
        "streetFallback" = LoadingOverflow::StreetFallback, "Trucks may unload on the street after the loading bay wait.";
        "returnAndRetry" = LoadingOverflow::ReturnAndRetry, "Trucks now return the cargo and retry the same order if loading bays remain full.";),
    setting!("warehouse-admission", "Warehouse receiving capacity",
        |city| city.economy().warehouse_admission(), City::set_warehouse_admission,
        "unrestricted" = WarehouseAdmission::Unrestricted; "shelfSpace" = WarehouseAdmission::ShelfSpace;
        says |_| "Warehouse receiving capacity updated.".to_owned()),
    setting!("room-tax", "The room tax", |city| city.hotels().room_tax(),
        |city, dollars| or(city.set_room_tax(dollars), "Room tax rejected"),
        "0" = 0; "1" = 1; "2" = 2; "4" = 4; "6" = 6; "8" = 8;
        says |city| match city.hotels().room_tax() {
            0 => "Guests of hotels pay no tax now.".to_owned(),
            tax => format!("Guests of hotels now pay ${tax} each week."),
        }),
    setting!("utility-board", "Who sets water prices", |city| city.utility_board().is_there(),
        |city, is_wanted| city.use_utility_board(is_wanted).map_err(utility_board::why_not),
        "mayor" = false; "board" = true;
        says |city| utility_board::chosen(city.utility_board().is_there()).to_owned()),
    setting!("water-price", "Water price", |city| city.water_charges().price(),
        |city, price| or(city.set_water_price(price), "Water price rejected"),
        "0" = 0.0; "0.05" = 0.05; "0.1" = 0.1; "0.25" = 0.25; "0.5" = 0.5; "1" = 1.0;
        says |city| price(city.water_charges().price(), "Water")),
    setting!("water-fee", "Base fee for water", |city| city.water_charges().base_fee(),
        |city, fee| or(city.set_water_fee(fee), "Base fee rejected"),
        "0" = 0.0; "2" = 2.0; "5" = 5.0; "10" = 10.0;
        says |city| match city.water_charges().base_fee() {
            0.0 => "Nobody pays a base fee for water now.".to_owned(),
            fee => format!("Each home with running water now pays ${fee} a month."),
        }),
    setting!("sewage-price", "Sewage price", |city| city.sewage_charges().price(),
        |city, price| or(city.set_sewage_price(price), "Sewage price rejected"),
        "0" = 0.0; "0.05" = 0.05; "0.1" = 0.1; "0.25" = 0.25; "0.5" = 0.5; "1" = 1.0;
        says |city| price(city.sewage_charges().price(), "Sewage")),
    setting!("water-share", "Water price for firms", |city| city.water_charges().firm_share().value(),
        |city, share| or(city.set_water_share(share), "Price for firms rejected"),
        "0.5" = 0.5; "1" = 1.0; "2" = 2.0;
        says |city| tariffs::chosen(city.water_charges().firm_share().value(), "water")),
    setting!("sewage-share", "Sewage price for firms", |city| city.sewage_charges().firm_share().value(),
        |city, share| or(city.set_sewage_share(share), "Price for firms rejected"),
        "0.5" = 0.5; "1" = 1.0; "2" = 2.0;
        says |city| tariffs::chosen(city.sewage_charges().firm_share().value(), "sewage")),
    setting!("social-tariff", "Water price for low incomes", City::social_tariff, City::set_social_tariff,
        "full" = SocialTariff::Full, "Households with low incomes pay the same for water and sewage as others.";
        "half" = SocialTariff::Half, "Households with low incomes now pay half for water and sewage.";
        "free" = SocialTariff::Free, "Households with low incomes now pay nothing for water and sewage.";),
    setting!("water-reuse", "Treated wastewater", City::reuses_water, City::set_water_reuse,
        "discharge" = false, "Plants will discharge treated wastewater from the next pass.";
        "reclaim" = true, "Plants will reclaim treated wastewater from the next pass.";),
    setting!("apprentices", "Apprentices", City::has_apprentices, City::pay_for_apprentices,
        "none" = false, "The city no longer pays for apprentices.";
        "paid" = true, "The city pays firms that take apprentices.";),
    setting!("recruiting", "Help for skilled newcomers", City::is_recruiting, City::recruit,
        "none" = false, "The city no longer helps people with skills to move here.";
        "help" = true, "The city helps people with skills to move here.";),
    setting!("stay-grants", "Help for graduates", City::pays_to_stay, City::pay_to_stay,
        "none" = false, "The city no longer pays graduates to stay.";
        "paid" = true, "The city pays graduates without a fitting job to stay.";),
    setting!("promoted", "The trade to promote", |city| city.specialties().promoted(), City::promote_trade,
        "none" = None::<Sector>;
        "0" = Some(specialties::TRADES[0]); "1" = Some(specialties::TRADES[1]);
        "2" = Some(specialties::TRADES[2]); "3" = Some(specialties::TRADES[3]);
        "4" = Some(specialties::TRADES[4]); "5" = Some(specialties::TRADES[5]);
        "6" = Some(specialties::TRADES[6]);
        says specialties::status),
    setting!("pensions", "Pensions of city staff", |city| city.pensions().is_promised(), City::promise_pensions,
        "none" = false, "City staff earn no more pensions. What they earned stays theirs.";
        "promised" = true, "City staff earn pensions from now on.";),
    setting!("pension-fund", "The pension fund", |city| city.pensions().set_aside(), City::save_for_pensions,
        "nothing" = SetAside::Nothing; "half" = SetAside::Half; "all" = SetAside::All;
        says |_| "The pension fund changes with the next bill.".to_owned()),
    setting!("subsidy-share", "Subsidies for firms", |city| city.subsidies().support().share(),
        |city, share| support_firms(city, share, city.subsidies().support().trade()),
        "0" = 0.0; "0.1" = 0.1; "0.2" = 0.2; "0.3" = 0.3;
        says subsidies::chosen),
    setting!("subsidy-trade", "Firms with subsidies", |city| city.subsidies().support().trade(),
        |city, trade| support_firms(city, city.subsidies().support().share(), trade),
        "all" = Trade::All; "shops" = Trade::Shops; "warehouses" = Trade::Warehouses; "factories" = Trade::Factories;
        says subsidies::chosen),
    setting!("moving-help", "Help to move for firms", |city| city.subsidies().moving(), City::help_to_move,
        "none" = MovingHelp::None, "Firms pay for their moves.";
        "half" = MovingHelp::Half, "The city pays half of a move if a firm loses its building.";
        "all" = MovingHelp::All, "The city pays for the move if a firm loses its building.";),
    setting!("profit-tax", "Tax on profits", |city| city.profit_tax().rate().share(),
        |city, share| tax_profits(city, share, city.profit_tax().rate().spares_new()),
        "0" = 0.0; "0.05" = 0.05; "0.1" = 0.1; "0.15" = 0.15; "0.2" = 0.2; "0.25" = 0.25; "0.3" = 0.3;
        says |city| match city.profit_tax().rate().share() {
            0.0 => "Firms pay no tax on profits.".to_owned(),
            share => format!("Firms pay {} of their profits.", percent(share)),
        }),
    setting!("profit-relief", "Relief for new firms", |city| city.profit_tax().rate().spares_new(),
        |city, spares_new| tax_profits(city, city.profit_tax().rate().share(), spares_new),
        "none" = false; "spared" = true;
        says |city| match city.profit_tax().rate().spares_new() {
            true => "New firms pay no profit tax at first.",
            false => "New firms pay profit tax like all others.",
        }.to_owned()),
    setting!("profit-losses", "Losses and profit tax", |city| city.profit_tax().rate().offsets_losses(),
        |city, offsets| city.set_profit_tax(city.profit_tax().rate().with_losses(offsets)),
        "ignored" = false, "Losses do not change what firms pay later.";
        "count" = true, "Firms pay for profits only once their losses are made up for.";),
    setting!("cooling-centers", "Cooling centers", |city| city.cooling_centers().is_open(), City::open_cooling_centers,
        "closed" = false, "Cooling centers stay closed.";
        "open" = true, "Public buildings open as cooling centers in heat waves.";),
    setting!("clean-power", "Share of clean power", |city| city.carbon().clean_share(),
        |city, share| or(city.set_clean_power(share), "Share of clean power rejected"),
        "0" = 0.0; "0.25" = 0.25; "0.5" = 0.5; "0.75" = 0.75; "1" = 1.0;
        says |city| match city.carbon().clean_share() {
            0.0 => "The city buys no clean power.".to_owned(),
            share => format!("{} of the power is clean now.", percent(share)),
        }),
    setting!("power-sales", "Power for the region", |city| city.carbon().sells_power(), City::sell_power,
        "none" = false, "The city keeps power that nobody needs.";
        "sell" = true, "The region buys power from wind and sun that nobody needs here.";),
    setting!("water-saving", "Rules for saving water", City::is_saving_water, City::save_water,
        "none" = false, "Nobody has to save water.";
        "saving" = true, "Everyone has to save water now.";),
    setting!("storm-crews", "Storm crews", |city| city.storm_crews().is_on_call(), City::put_crews_on_call,
        "none" = false, "No crews stand by in storms.";
        "on-call" = true, "Crews stand by in storms from now on.";),
    setting!("flood-barriers", "Flood barriers", |city| city.flood_barriers().is_on_call(), City::put_up_flood_barriers,
        "none" = false, "No barriers are put up in floods.";
        "on-call" = true, "Barriers are put up in floods from now on.";),
    setting!("flood-insurance", "Flood insurance", |city| city.flood_insurance().chosen(), City::insure_against_floods,
        "none" = Cover::None; "half" = Cover::Half; "full" = Cover::Full;
        says flood_insurance::chosen),
    setting!("rebuilding", "Plan for rebuilding", |city| city.reconstruction().first(),
        |city: &mut City, first| plan_rebuilding(city, first, city.reconstruction().is_stronger()),
        "none" = None; "homes" = Some(First::Homes); "firms" = Some(First::Firms);
        says reconstruction::chosen),
    setting!("rebuilt", "Plan for rebuilding", |city| city.reconstruction().is_stronger(),
        |city: &mut City, stronger| plan_rebuilding(city, city.reconstruction().first(), stronger),
        "same" = false; "stronger" = true;
        says reconstruction::chosen),
    setting!("emission-tax", "Tax on emissions", |city| city.emission_tax().rate(), City::tax_emissions,
        "none" = EmissionRate::None, "Factories pay nothing for dirty air.";
        "low" = EmissionRate::Low, "Factories pay a low tax for dirty air.";
        "medium" = EmissionRate::Medium, "Factories pay a medium tax for dirty air.";
        "high" = EmissionRate::High, "Factories pay a high tax for dirty air.";),
    setting!("factory-filters", "Rule for factory filters", City::has_factory_filters, City::require_factory_filters,
        "none" = false, "Factories do not need filters.";
        "filters" = true, "Factories have to filter what they emit.";),
    setting!("building-code", "Building code", |city| city.reconstruction().strict_since().is_some(), City::require_strong_buildings,
        "none" = false, "New buildings are built as before.";
        "strict" = true, "New buildings have to be stronger.";),
    setting!("safer-buildings", "Safer buildings", |city| city.reconstruction().prepares(), City::prepare_buildings,
        "none" = false, "Crews leave old buildings as they are.";
        "safer" = true, "Crews make old buildings safer.";),
    setting!("inspections", "Inspections", |city| city.inspections().visits(),
        |city: &mut City, visits| city.plan_inspections(visits, city.inspections().strictness()),
        "none" = Visits::None, "Nobody inspects buildings.";
        "few" = Visits::Few, "Inspectors check buildings from the next month on.";
        "many" = Visits::Many, "Inspectors check buildings from the next month on.";),
    setting!("strictness", "Inspections", |city| city.inspections().strictness(),
        |city: &mut City, strictness| city.plan_inspections(city.inspections().visits(), strictness),
        "lenient" = Strictness::Lenient; "normal" = Strictness::Usual; "strict" = Strictness::Strict;
        says |city| match city.inspections().visits() {
            Visits::None => "Nobody inspects buildings.",
            Visits::Few | Visits::Many => "Inspectors check buildings from the next month on.",
        }.to_owned()),
    setting!("level", "Difficulty", |city| city.next_level().unwrap_or(city.difficulty()),
        |city: &mut City, level| city.change_level(level)
            .map_err(|_| "A city cannot get into the sandbox or out of it.".to_owned()),
        "easy" = Difficulty::Easy; "normal" = Difficulty::Usual; "hard" = Difficulty::Hard;
        says |city| difficulty::change(city)
            .unwrap_or_else(|| "The city stays at its level.".to_owned())),
    setting!("repair-help", "Help with repairs", |city| city.inspections().helps(), City::help_with_repairs,
        "none" = false, "Owners who cannot pay for repairs pay fines.";
        "city" = true, "The city pays for repairs that owners cannot pay.";),
    setting!("rent-assistance", "Help with rents", |city| city.rent_assistance().help(), City::assist_renters,
        "none" = Help::None, "Renters get no help with the rent.";
        "half" = Help::Half, "Renters with low incomes get half of what their rent is too high.";
        "full" = Help::Full, "Renters with low incomes get all that their rent is too high, up to $400.";),
    setting!("public-rent", "Rent of city homes", |city| city.public_homes().rent(), City::set_public_rent,
        "half" = PublicRent::Half; "reduced" = PublicRent::Reduced; "full" = PublicRent::Usual;
        says |city| format!("Households in city homes pay ${} a month at most, from the next month on.",
            public_homes::most(city.public_homes().rent()))),
    setting!("rent-limit", "Limit on rents", |city| city.rent_limit().rise(), City::limit_rents,
        "none" = None; "five" = Some(Rise::FivePercent); "two" = Some(Rise::TwoPercent); "frozen" = Some(Rise::None);
        says |city| match city.rent_limit().rise() {
            None => "Owners can ask for any rent.".to_owned(),
            Some(rise) => format!("Rents {}.", rent_limit::rule(rise)),
        }),
    setting!("families", "Family allowance", |city| city.family_allowance().allowance(), City::support_families,
        "none" = Allowance::None; "small" = Allowance::Small; "large" = Allowance::Large;
        says family_allowance::status),
    setting!("supported-families", "Who gets it", |city| city.family_allowance().families(), City::support_only,
        "all" = Families::All, "All families can get money for their children.";
        "poor" = Families::Poor, "Only families with low incomes can get money for their children.";),
    setting!("minimum-wage", "Minimum wage", City::minimum_wage, City::set_minimum_wage,
        "none" = None; "ten" = Some(MinimumWage::TenPercent);
        "twenty" = Some(MinimumWage::TwentyPercent); "thirty" = Some(MinimumWage::ThirtyPercent);
        says minimum_wage::status),
    setting!("evictions", "Rule for evictions", |city| city.evictions().rule(), City::rule_evictions,
        "none" = None, "Owners cannot evict anyone.";
        "six" = Some(Rule::SixMonths), "Owners can evict those who owe 6 months of rent.";
        "three" = Some(Rule::ThreeMonths), "Owners can evict those who owe 3 months of rent.";),
    setting!("flu-distance", "Rules during the flu", |city| city.flu().distance(), City::keep_distance,
        "none" = Distance::None, "Nothing closes because of the flu.";
        "schools" = Distance::Schools, "Schools close while many have the flu.";
        "work" = Distance::SchoolsAndWork, "Schools close and people work at home while many have the flu.";),
    setting!("flu-guests", "Shops and parks during the flu", |city| city.flu().allows_fewer_guests(), City::limit_guests,
        "open" = false, "Shops and parks stay open to all during the flu.";
        "few" = true, "Few people may be in shops, and playgrounds and courts close, while many have the flu.";),
    setting!("flu-agreement", "Warnings between cities", |city| city.flu().has_agreement(), City::warn_each_other,
        "none" = false, "The cities of the region do not warn each other any more.";
        "agreed" = true, "The cities of the region now warn each other of the flu.";),
    setting!("laboratory", "Laboratory against the flu", |city| city.flu().has_laboratory(), City::run_laboratory,
        "none" = false, "Nobody looks for the flu any more.";
        "run" = true, "A laboratory now looks for the flu, for a price each month.";),
    setting!("vaccinations", "Vaccinations", |city| city.flu().is_vaccinating(), City::offer_vaccinations,
        "none" = false, "The city no longer pays for vaccinations.";
        "offered" = true, "Clinics and hospitals vaccinate people each autumn and winter.";),
    setting!("catch-up", "Catch-up lessons", |city| city.school_attendance().has_catch_up(), City::offer_catch_up,
        "none" = false, "Schools will stop offering catch-up lessons.";
        "offered" = true, "Schools will offer catch-up lessons.";),
    setting!("school-buses", "School buses", |city| city.school_attendance().has_buses(), City::run_school_buses,
        "none" = false, "The city no longer runs school buses.";
        "offered" = true, "Buses bring all pupils to school.";),
    setting!("meals", "Free school meals", |city| city.school_attendance().has_meals(), City::offer_meals,
        "none" = false, "The city no longer pays for meals at schools.";
        "offered" = true, "All pupils get a free meal at school.";),
    setting!("court-bench", "Criminal court staffing", |city| city.justice().bench(), City::staff_court,
        "direct" = Bench::Direct; "one" = Bench::One; "two" = Bench::Two;
        says justice::court_status),
    setting!("sentence", "Sentence", |city| city.justice().sentence(), City::choose_sentence,
        "warning" = Sentence::Warning; "prison" = Sentence::Prison; "training" = Sentence::Training;
        says |city| justice::rule(city.justice().sentence())),
    setting!("checkups", "Check-ups", |city| city.long_illness().has_checkups(), City::offer_checkups,
        "none" = false, "The city no longer pays for check-ups.";
        "offered" = true, "Clinics and hospitals check all residents near them.";),
    setting!("park-lights", "Lights in parks", City::has_park_lights, City::light_parks,
        "none" = false, "Parks are dark at night.";
        "lit" = true, "Parks have light at night.";),
    setting!("deadlines", "Deadlines for permits", |city| city.deadlines().are_set(), City::set_deadlines,
        "none" = false, "The city takes its time for permits again.";
        "half" = true, "The city now decides about permits in half of the time.";),
    setting!("wells", "Deep wells", |city| city.groundwater().has_wells(), City::drill_wells,
        "none" = false, "Water plants leave the ground water alone.";
        "deep" = true, "Water plants pump ground water.";),
    setting!("step-free", "Ramps and lifts", |city| city.step_free().is_built(), City::build_step_free,
        "none" = false, "The city no longer builds or repairs ramps and lifts.";
        "built" = true, "The city builds ramps and lifts.";),
    setting!("street-trees", "Trees along streets", |city| city.street_trees().are_planted(), City::plant_street_trees,
        "none" = false, "The city no longer cares for trees along streets.";
        "planted" = true, "The city plants trees along all streets.";),
    setting!("renewal-budget", "Budget for renewals", |city| city.renewal_budget().monthly(), |city, dollars| city.set_renewal_budget(dollars).map_err(|_| "The city cannot spend that.".to_owned()),
        "0" = 0_u32, "The city renews nothing by itself any more.";
        "2000" = 2_000, "The city renews worn buildings and vehicles for up to $2,000 a month.";
        "5000" = 5_000, "The city renews worn buildings and vehicles for up to $5,000 a month.";
        "10000" = 10_000, "The city renews worn buildings and vehicles for up to $10,000 a month.";
        "20000" = 20_000, "The city renews worn buildings and vehicles for up to $20,000 a month.";
        "50000" = 50_000, "The city renews worn buildings and vehicles for up to $50,000 a month.";),
    // It also says how much came back, which nobody knows afterwards.
    Setting {
        field: "reserve-fund",
        label: "Reserve fund",
        options: &["0", "1", "3", "6"],
        now: |city| match city.reserve_fund().months() { 1 => "1", 3 => "3", 6 => "6", _ => "0" },
        set: |city, months| {
            let freed = city.set_reserve_fund(months.parse().ok()?).ok()?;
            Some(Ok(reserve_fund::chosen(city, freed)))
        },
    },
    setting!("medicines", "Medicines", |city| city.long_illness().has_medicines(), City::pay_medicines,
        "none" = false, "The ill pay for their medicines themselves again.";
        "paid" = true, "The city pays for medicines from now on.";),
    setting!("opening-hours", "Opening hours", City::opening_hours, City::set_opening_hours,
        "usual-hours" = OpeningHours::Usual, "Shops and bars close in the evening again.";
        "late" = OpeningHours::Late, "Shops and bars may stay open until midnight.";
        "all-night" = OpeningHours::AllNight, "Shops and bars may stay open all night.";),
    setting!("hearings", "Public hearings", |city| city.hearings().are_held(), City::hold_hearings,
        "none" = false, "The city no longer asks the neighbors.";
        "held" = true, "The city asks the neighbors before anyone builds.";),
    setting!("hotel-pricing", "Hotel room prices", |city| city.hotels().seasonal_pricing(), City::set_seasonal_pricing,
        "fixed" = false, "Hotels now charge the same room price year-round.";
        "seasonal" = true, "Hotels now offer lower winter rates and higher summer rates.";),
    setting!("winter-market", "Winter market", City::has_winter_market, City::hold_winter_market,
        "none" = false, "The city no longer holds a winter market.";
        "held" = true, "The city holds a market each winter.";),
    setting!("advertising", "Advertising", |city| city.advertising().reach(), City::advertise,
        "none" = Reach::None, "The city no longer advertises.";
        "region" = Reach::Region, "The city advertises in the region.";
        "country" = Reach::Country, "The city advertises in the whole country.";),
    setting!("advertising-audience", "Whom to advertise to", |city| city.advertising().audience(), City::address_advertising,
        "visitors" = Audience::Visitors, "The city advertises to visitors. They have heard nothing of it yet.";
        "residents" = Audience::Residents, "The city advertises to people who look for a home. They have heard nothing of it yet.";),
    setting!("room-limit", "Rooms of hotels", |city| city.hotels().room_limit(),
        |city, limit| or(city.limit_rooms(limit), "Limit on rooms rejected"),
        "100" = 100; "75" = 75; "50" = 50;
        says |city| crowds::chosen(city.hotels().room_limit())),
    setting!("culture", "Money for culture", |city| city.culture().funding(), City::fund_culture,
        "none" = Funding::None, "The city no longer pays for culture. Traditions fade slowly.";
        "some" = Funding::Some, "Clubs and choirs get some money from the city.";
        "generous" = Funding::Generous, "Clubs, choirs and theater groups get a lot of money from the city.";),
    setting!("culture-month", "Month of culture", |city| city.culture().month(),
        |city, month| or(city.plan_culture_month(month), "The month of culture has begun. Choose again when it is over."),
        "none" = None; "spring" = Some(CultureMonth::Spring);
        "summer" = Some(CultureMonth::Summer); "autumn" = Some(CultureMonth::Autumn);
        says culture::month),
    setting!("community", "Groups of neighbors", |city| city.community().support(), City::support_groups,
        "none" = Support::None, "The city no longer helps groups of neighbors.";
        "rooms" = Support::Rooms, "Groups of neighbors can use rooms of the city for free.";
        "staff" = Support::Staff, "The city pays for rooms and staff for groups of neighbors.";),
    setting!("electric-cars", "Charging points", |city| city.electric_cars().has_points(), City::pay_charging_points,
        "none" = false, "The city pays for no charging points.";
        "paid" = true, "The city pays for charging points, so people buy electric cars.";),
    setting!("warnings", "Warnings of disasters", |city| city.warnings().are_paid(), City::pay_warnings,
        "none" = false, "The city pays for no sirens and drills.";
        "paid" = true, "The city pays for sirens and drills.";),
    setting!("park-programs", "Programs in parks", |city| city.park_programs().are_offered(), City::offer_park_programs,
        "none" = false, "The city offers nothing in its parks.";
        "offered" = true, "The city offers sports and classes in its parks.";),
    setting!("city-radio", "City radio", |city| city.city_radio().is_on_air(), City::run_city_radio,
        "none" = false, "The city has no radio station.";
        "on" = true, "The radio station of the city is on air.";),
    setting!("car-tax", "Tax on cars", |city| city.car_tax().rate(), City::tax_cars,
        "none" = CarRate::None, "People pay no tax on cars.";
        "low" = CarRate::Low, "People pay $10 a month for each car.";
        "high" = CarRate::High, "People pay $25 a month for each car.";),
    setting!("fire-aid", "Fire crews from other towns", |city| city.fire_aid().is_agreed(), City::agree_on_fire_aid,
        "none" = false, "Fire crews of other towns no longer come.";
        "agreed" = true, "Fire crews of other towns come if the city has nobody to send.";),
    setting!("loan-guarantees", "Loans of new firms", |city| city.loan_guarantees().is_offered(), City::vouch_for_loans,
        "no" = false, "The city vouches for no new loans.";
        "yes" = true, "The city vouches for the debts of new firms.";),
    setting!("wage-tax", "Tax on wages", |city| city.wage_tax().rate(), City::tax_wages,
        "none" = WageRate::None, "People pay no tax on their wages.";
        "low" = WageRate::Low, "People pay 1% of their wages.";
        "high" = WageRate::High, "People pay 3% of their wages.";),
    setting!("apprentice-wages", "Wages for apprentices", |city| city.apprentice_wages().are_raised(), City::raise_apprentice_wages,
        "firms" = false, "Apprentices earn what firms pay them.";
        "raised" = true, "The city adds $80 a month to what apprentices earn.";),
    setting!("image-campaign", "Campaign for districts", |city| city.image_campaign().is_run(), City::run_image_campaign,
        "none" = false, "The city runs no campaign for its districts.";
        "runs" = true, "The city tells people what is good about districts with a bad name.";),
    setting!("debt-rule", "Rule on debt", |city| city.debt_rule().is_kept(), keep_debt_rule,
        "none" = false, "The city can owe as much as lenders allow.";
        "half" = true, "The city promises to owe half of what lenders allow at most.";),
    setting!("debt-advice", "Plans for debts", |city| city.debt_advice().is_offered(), City::offer_debt_advice,
        "none" = false, "Households pay their debts back alone.";
        "plans" = true, "The city adds to what households pay back of their debts.";),
    setting!("fields", "Leased fields", |city| city.fields().crops(), City::lease_fields,
        "none" = Crops::None, "Farmers lease no land of the city.";
        "grain" = Crops::Grain, "Farmers grow grain on the empty land of the city.";
        "rotation" = Crops::Rotation, "Farmers grow something else every year on the empty land of the city.";),
    setting!("field-water", "Water for fields", |city| city.fields().are_watered(), City::water_fields,
        "none" = false, "Fields get no water in droughts.";
        "spare" = true, "Fields get water in droughts if people do not need it.";),
    setting!("woods", "Timber", |city| city.woods().cutting(), City::cut_woods,
        "none" = Cutting::None, "Nobody cuts wood in the forests of the city.";
        "careful" = Cutting::Careful, "The city has some trees cut, so that as many grow back.";
        "heavy" = Cutting::Heavy, "The city has many trees cut.";),
    setting!("service-tunnels", "Service tunnels", |city| city.service_tunnels().are_kept(), City::keep_service_tunnels,
        "none" = false, "The city looks after no tunnels for crews.";
        "dug" = true, "The city digs tunnels, so that crews reach pipes and cables sooner.";),
    setting!("research-licences", "Research licences", |city| city.research_licences().are_sold(), City::sell_licences,
        "none" = false, "What the college finds out is only for the city.";
        "sold" = true, "Firms in other cities can buy what the college finds out.";),
    setting!("ground-cleaning", "Cleaning dirty ground", |city| city.ground_cleaning().are_paid(), City::clean_ground,
        "none" = false, "Only rain and time clean the ground.";
        "crews" = true, "Crews now take the dirt of sewage out of the ground.";),
    setting!("taxis", "Taxis", |city| city.taxis().licenses(), City::license_taxis,
        "none" = Licenses::None, "The city licenses no taxis.";
        "few" = Licenses::Few, "A few taxis drive in the city.";
        "many" = Licenses::Many, "Many taxis drive in the city.";),
    setting!("internet", "Fast internet", |city| city.internet().is_growing(), City::build_internet,
        "none" = false, "The city connects nobody else to fast internet.";
        "growing" = true, "The city connects more residents to fast internet each month.";),
    setting!("family-doctors", "Family doctors", |city| city.family_doctors().are_paid(), City::pay_family_doctors,
        "none" = false, "The city no longer pays family doctors.";
        "paid" = true, "The city pays family doctors.";),
    setting!("specialist-referrals", "Specialist referrals",
        |city| city.family_doctors().specialist_referrals(), City::choose_specialist_referrals,
        "none" = false, "Family doctors no longer refer patients to hospital specialists.";
        "offered" = true, "Family doctors can now refer patients to hospital specialists.";),
    setting!("stress-relocation", "Voluntary stress relocation", |city| city.departures().stress_relocation(), City::choose_stress_relocation,
        "none" = false, "Ordinary voluntary move priority restored.";
        "priority" = true, "Chronically stressed homes receive priority in voluntary moves.";),
    setting!("counselors", "Counselors", |city| city.counselors().is_paid(), City::pay_counselors,
        "none" = false; "offered" = true;
        says |city| counselors::chosen(city.counselors().is_paid())),
    setting!("auditors", "Auditors", |city| city.oversight().has_auditors(), City::pay_auditors,
        "none" = false, "Nobody but newspapers looks for fraud.";
        "paid" = true, "Auditors look at the books of the city each month.";),
    setting!("books", "Open books", |city| city.press().is_public(), City::publish_books,
        "kept" = false, "The city no longer publishes its books.";
        "public" = true, "Everyone can read the books of the city now.";),
];

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_city_becomes_what_players_choose() {
        let start = City::living().ok().unwrap();
        for it in SETTINGS {
            let mut city = start.clone();
            let field = it.field;
            assert!(it.options.contains(&(it.now)(&city)), "{field}");
            let mut texts = Vec::new();
            // The first once more, to also leave the last one.
            for option in it.options.iter().chain(&it.options[..1]) {
                let answer = it.set(&mut city, option);
                // The board keeps its seat for a while.
                if let Some(Err(why)) = &answer {
                    assert!(field == "utility-board" && why.contains("stays"), "{field}");
                    continue;
                }
                texts.push(answer.unwrap());
                assert_eq!((it.now)(&city), *option, "{field}");
            }
            assert!(!texts.contains(&Ok(String::new())), "{field}");
            let before = city.journal().entries().len();
            assert!(it.set(&mut city, "something else").is_none(), "{field}");
            assert_eq!(city.journal().entries().len(), before, "{field}");
        }
    }

    #[test]
    fn no_field_is_there_twice() {
        let mut seen = HashSet::new();
        assert!(SETTINGS.iter().all(|it| seen.insert(it.field)));
    }
}
