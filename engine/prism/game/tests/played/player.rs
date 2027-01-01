//! Plays a city at random, but always in the same way for the same seed.

use prism_city::advertising::{Audience, REACHES};
use prism_city::areas::{AreaRules, FUNDING_STEPS, Limit, TAX_STEPS};
use prism_city::bonds::TERMS;
use prism_city::city::City;
use prism_city::college::{COURSES, PLACES, TUITIONS};
use prism_city::culture::{CultureMonth, FUNDINGS, Funding};
use prism_city::definitions::{EXAMPLE, read};
use prism_city::economy::names::LineNumber;
use prism_city::evictions::Rule;
use prism_city::family_allowance::{ALLOWANCES, Families};
use prism_city::festivals::{PRICES, days};
use prism_city::goals::Reward;
use prism_city::grants::Ask;
use prism_city::homes::MinimumWage;
use prism_city::hotels::HOTELS;
use prism_city::hotels::LIMITS;
use prism_city::inspections::{Strictness, Visits};
use prism_city::justice::Sentence;
use prism_city::libraries::HOURS;
use prism_city::parks::PARKS;
use prism_city::pensions::SetAside;
use prism_city::public_homes::PUBLIC_RENTS;
use prism_city::reconstruction::First;
use prism_city::referendums::{POINTS, Question};
use prism_city::renewables::SOURCES;
use prism_city::rent_limit::Rise;
use prism_city::rescue::Condition;
use prism_city::research::EFFORTS;
use prism_city::services::DEPARTMENTS;
use prism_city::shelters::BEDS;
use prism_city::stadium;
use prism_city::tariffs::SocialTariff;
use prism_city::taxis::Licenses;
use prism_city::utilities::UtilityKind;
use prism_city::zones::Zoning;
use prism_domain::car_tax::CarRate;
use prism_domain::compat::city_save::{ByZone, SavedPolicy};
use prism_domain::emission_tax::EmissionRate;
use prism_domain::fields::Crops;
use prism_domain::flu::Distance;
use prism_domain::parking::CurbRule;
use prism_domain::subsidies::{MovingHelp, Trade};
use prism_domain::transit::{StopKind, TransitMode};
use prism_domain::wage_tax::WageRate;
use prism_domain::woods::Cutting;
use prism_game::inspect::editors::{self, EarthworksDraft};
use prism_game::panels::lines::{self, Settings};
use prism_game::preview;
use prism_game::tools::{self, TOOLS};
use prism_world::random::SeededRandom;

type Outcome = Result<(), String>;

/// One thing that a player does, on or near a cell.
type Edit = fn(&mut City, &mut SeededRandom, usize) -> Outcome;

const EDITS: [(&str, Edit); 106] = [
    ("tool", use_tool),
    ("tool", use_tool),
    ("tool", use_tool),
    ("park", build_park),
    ("hotel", build_hotel),
    ("line", add_line),
    ("line stop", change_line),
    ("line service", serve_line),
    ("tunnels", dig_tunnels),
    ("line that ends", delete_line),
    ("taxes", set_taxes),
    ("grant", accept_grant),
    ("petition", answer_petition),
    ("protest", answer_protest),
    ("festival", plan_festival),
    ("stadium", run_stadium),
    ("college", run_college),
    ("library", run_library),
    ("shelter", run_shelter),
    ("cemetery", build_cemetery),
    ("fleet", choose_fleet),
    ("city homes", build_public_homes),
    ("rebuilding", plan_reconstruction),
    ("safer buildings", prepare_buildings),
    ("building code", require_strong_buildings),
    ("filters", require_filters),
    ("inspections", plan_inspections),
    ("city hall", watch_city_hall),
    ("minimum wage", set_minimum_wage),
    ("family allowance", support_families),
    ("checkups", offer_checkups),
    ("counselors", pay_counselors),
    ("family doctors", pay_family_doctors),
    ("groups", support_groups),
    ("hearings", hold_hearings),
    ("research", fund_research),
    ("winter market", hold_winter_market),
    ("culture", fund_culture),
    ("recruiting", recruit),
    ("stay grants", pay_to_stay),
    ("tuition", set_tuition),
    ("deadlines", set_deadlines),
    ("park lights", light_parks),
    ("refinancing", refinance),
    ("apprentices", pay_for_apprentices),
    ("wells", drill_wells),
    ("opening hours", set_opening_hours),
    ("utility board", use_utility_board),
    ("medicines", pay_medicines),
    ("renewal budget", set_renewal_budget),
    ("park renewal", renew_park),
    ("reserve fund", set_reserve_fund),
    ("street trees", plant_street_trees),
    ("rules of areas", set_area_rules),
    // Goals are seldom reached.
    ("reward", choose_reward),
    ("reward", choose_reward),
    ("tools step by step", grow_step_by_step),
    ("mod", add_mod),
    ("room limit", limit_rooms),
    ("bargain", bargain),
    ("advertising", advertise),
    ("laboratory", run_laboratory),
    ("sentence", choose_sentence),
    ("meals", offer_meals),
    ("school buses", run_school_buses),
    ("subsidies", support_firms),
    ("emission-tax", tax_emissions),
    ("distance", keep_distance),
    ("pensions", promise_pensions),
    ("promote", promote_trade),
    ("room-tax", set_room_tax),
    ("step free", build_step_free),
    // Firms seldom ask for something, and do not wait long.
    ("appeal", answer_firms),
    ("appeal", answer_firms),
    ("evictions", rule_evictions),
    ("rent limit", limit_rents),
    ("heritage", protect),
    ("policy", set_policy),
    ("funding", set_funding),
    ("meters", set_meters),
    ("curb", set_curb),
    ("signals", time_signals),
    ("roundabout", use_roundabout),
    ("turn ban", ban_turn),
    ("road works", work_on_road),
    ("resurfacing", resurface),
    ("renewal", renew),
    ("closing", close_landfill),
    ("feeder", isolate),
    ("utility care", care_for_utility),
    ("energy source", change_source),
    ("battery", add_battery),
    ("loan", replace_loan),
    ("bond", use_bonds),
    ("rescue", use_rescue),
    ("books", publish_books),
    ("water price", set_water_price),
    ("sewage price", set_sewage_price),
    ("note", write_note),
    ("water fee", set_water_fee),
    ("firm share", set_firm_share),
    ("social tariff", set_social_tariff),
    ("busy tolls", charge_busy_streets),
    ("referendum", ask_voters),
    ("clean power", buy_clean_power),
    ("climate agreement", change_agreement),
];
const EARTHWORKS: (&str, Edit) = ("earthworks", sculpt);

fn pick<T: Copy>(random: &mut SeededRandom, items: &[T]) -> Option<T> {
    let at = random.next_below(items.len().max(1) as u32);
    items.get(at).copied()
}

fn refusal(why: impl std::fmt::Debug) -> String {
    format!("{why:?}")
}

/// Does something. Returns what it was and whether it worked.
pub fn play(city: &mut City, random: &mut SeededRandom) -> (&'static str, Outcome) {
    let (name, edit) = if random.next_below(20) == 0 {
        EARTHWORKS
    } else {
        EDITS[random.next_below(EDITS.len() as u32)]
    };
    let cell = some_cell(city, random);
    (name, edit(city, random, cell))
}

/// Tries everything once.
pub fn play_all(city: &mut City, random: &mut SeededRandom) -> Vec<(&'static str, Outcome)> {
    let mut outcomes = Vec::new();
    for (name, edit) in EDITS.into_iter().chain([EARTHWORKS]) {
        let cell = some_cell(city, random);
        outcomes.push((name, edit(city, random, cell)));
    }
    outcomes
}

/// Most often on or beside a road, where most things can be.
fn some_cell(city: &City, random: &mut SeededRandom) -> usize {
    let count = city.world.terrain().grid.len();
    let width = city.world.terrain().grid.width;
    let anywhere = random.next_below(count as u32);
    let roads = city.roads().cells();
    let is_road = |cell: &usize| roads[*cell].is_some();
    let nearest = (anywhere..count).chain(0..anywhere).find(is_road);
    let Some(road) = nearest.filter(|_| random.next_below(6) > 0) else {
        return anywhere;
    };
    let near = match random.next_below(5) {
        0 => road + 1,
        1 => road + width,
        2 => road.wrapping_sub(1),
        3 => road.wrapping_sub(width),
        _ => road,
    };
    if near < count { near } else { road }
}

fn use_tool(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let spec = &TOOLS[random.next_below(TOOLS.len() as u32)];
    let grid = &city.world.terrain().grid;
    let (width, count) = (grid.width, grid.len());
    let across = random.next_below(5);
    let down = random.next_below(4) * width;
    let to = Some(cell + across + down).filter(|&to| to < count);
    let cells = [cell, to.unwrap_or(cell)];
    let preview = preview::of(city, spec, cells);
    let funds = city.treasury.balance();
    let result = tools::drag(city, spec, cells);
    if let Some(preview) = preview {
        assert_eq!(
            preview.is_possible,
            result.is_ok(),
            "{preview:?} {result:?}"
        );
        if result.is_ok() {
            assert_eq!(preview.cost, funds - city.treasury.balance(), "{preview:?}");
        }
    }
    result?;
    Ok(())
}

/// Where there is room, or none for the wrong places that players try.
/// A cell beside a road where something can stand, or now and then any cell.
fn site(city: &City, random: &mut SeededRandom, cell: usize) -> Result<(f64, f64), String> {
    let is_free = |it: usize| {
        let mut sides = city.world.terrain().grid.sides(it);
        let is_road = |it: usize| city.roads().cells()[it].is_some();
        city.can_be_zoned(it, Zoning::Residential)
            && city.zones().cells()[it].is_none()
            && sides.any(is_road)
    };
    let at = if random.next_below(4) == 0 {
        cell
    } else {
        next(city, cell, is_free)?
    };
    let width = city.world.terrain().grid.width;
    Ok(((at % width) as f64, (at / width) as f64))
}

fn accept_grant(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.accept_grant().map(|_| ()).map_err(refusal)
}

fn answer_petition(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let result = if random.next_below(2) == 0 {
        city.promise_petition()
    } else {
        city.decline_petition()
    };
    result.map(|_| ()).map_err(refusal)
}

fn answer_protest(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let result = if random.next_below(2) == 0 {
        city.talk_with_protesters()
    } else {
        city.clear_protest()
    };
    result.map(|_| ()).map_err(refusal)
}

fn build_park(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let kind = pick(random, &PARKS).ok_or("no kind")?;
    let (x, y) = site(city, random, cell)?;
    city.place_park(kind, x, y).map_err(refusal)
}

fn plan_festival(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let parks: Vec<_> = city.parks().list().map(|it| it.0).collect();
    let park = pick(random, &parks).ok_or("no park")?;
    let date = pick(random, &days(city.tick)).ok_or("no date")?;
    let price = pick(random, &PRICES).ok_or("no price")?;
    if city.festivals().planned().is_some() && price == 20 {
        return city.call_off_festival().map(|_| ()).map_err(refusal);
    }
    let done = city.plan_festival(park, date, price);
    if done.is_ok() {
        city.repeat_festival(price == 5).map_err(refusal)?;
    }
    done.map(|_| ()).map_err(refusal)
}

/// Builds it, or changes what a ticket costs.
fn run_stadium(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    if city.stadium().is_none() {
        let (x, y) = site(city, random, cell)?;
        return city.place_stadium(x, y).map_err(refusal);
    }
    let price = pick(random, &stadium::PRICES).ok_or("no price")?;
    city.set_match_price(price).map_err(refusal)
}

/// Builds it, or changes what it teaches.
fn run_college(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    if city.training().college().is_none() {
        let (x, y) = site(city, random, cell)?;
        return city.place_college(x, y).map_err(refusal);
    }
    let course = pick(random, &COURSES).ok_or("no course")?;
    let places = pick(random, &PLACES).ok_or("no places")?;
    city.plan_courses(course, places).map_err(refusal)
}

/// Builds one, or changes how long one is open.
fn run_library(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let libraries: Vec<_> = city.libraries().list().map(|it| it.0).collect();
    if libraries.len() < 2 {
        let (x, y) = site(city, random, cell)?;
        return city.place_library(x, y).map_err(refusal);
    }
    let library = pick(random, &libraries).ok_or("no library")?;
    let hours = pick(random, &HOURS).ok_or("no hours")?;
    city.set_library_hours(library, hours).map_err(refusal)
}

/// Buys or gives away vehicles of a service building.
fn choose_fleet(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let facilities: Vec<_> = (0..city.services().list().len()).collect();
    let at = pick(random, &facilities).ok_or("no services")?;
    let service = &city.services().list()[at];
    let sizes: Vec<_> = service.fleet_sizes().collect();
    let vehicles = pick(random, &sizes).ok_or("no vehicles")?;
    city.set_fleet(service.cell, vehicles).map_err(refusal)
}

/// Builds a cemetery or a crematorium.
fn build_cemetery(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let kind = pick(random, &prism_city::funerals::KINDS).ok_or("no kind")?;
    let (x, y) = site(city, random, cell)?;
    city.place_cemetery(kind, x, y).map_err(refusal)
}

/// Builds one, or changes how many beds one has.
fn run_shelter(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let shelters: Vec<_> = city.shelters().list().map(|it| it.0).collect();
    if shelters.len() < 2 {
        let (x, y) = site(city, random, cell)?;
        return city.place_shelter(x, y).map_err(refusal);
    }
    let shelter = pick(random, &shelters).ok_or("no shelter")?;
    let beds = pick(random, &BEDS).ok_or("no beds")?;
    city.set_shelter_beds(shelter, beds).map_err(refusal)
}

/// Builds homes for the city on a free lot, if there is one.
fn protect(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let buildings: Vec<_> = city.buildings().on_lots().keys().copied().collect();
    let cell = pick(random, &buildings).ok_or("no building")?;
    if city.heritage().at(cell).is_some_and(|it| it.ends.is_none()) {
        return city.end_protection(cell).map(|_| ()).map_err(refusal);
    }
    city.protect(cell).map_err(refusal)
}

/// Rebuilds a power station for gas, wind or sun.
fn change_source(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let stations = city.utilities().of_kind(UtilityKind::Power).into_iter();
    let stations: Vec<_> = stations.map(|it| it.cell).collect();
    let cell = pick(random, &stations).ok_or("no station")?;
    let source = pick(random, &SOURCES).ok_or("no source")?;
    city.change_source(cell, source).map_err(refusal)
}

fn add_battery(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let stations = city.utilities().of_kind(UtilityKind::Power).into_iter();
    let parks: Vec<_> = stations.filter(|it| it.source.is_clean()).collect();
    let cell = pick(random, &parks).ok_or("no park")?.cell;
    city.add_battery(cell).map_err(refusal)
}

fn limit_rents(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let rises = [
        None,
        Some(Rise::None),
        Some(Rise::TwoPercent),
        Some(Rise::FivePercent),
    ];
    city.limit_rents(pick(random, &rises).ok_or("no limit")?);
    Ok(())
}

fn rule_evictions(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let rules = [None, Some(Rule::SixMonths), Some(Rule::ThreeMonths)];
    city.rule_evictions(pick(random, &rules).ok_or("no rule")?);
    Ok(())
}

fn plan_reconstruction(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let plans = [None, Some(First::Homes), Some(First::Firms)];
    let first = pick(random, &plans).ok_or("no plan")?;
    city.plan_reconstruction(first, random.next_below(2) == 0);
    Ok(())
}

fn require_filters(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.require_factory_filters(random.next_below(2) == 0);
    Ok(())
}

fn require_strong_buildings(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.require_strong_buildings(city.reconstruction().strict_since().is_none());
    Ok(())
}

fn prepare_buildings(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.prepare_buildings(random.next_below(2) == 0);
    Ok(())
}

fn answer_firms(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let result = if random.next_below(2) == 0 {
        city.promise_appeal()
    } else {
        city.decline_appeal()
    };
    result.map(|_| ()).map_err(refusal)
}

fn set_room_tax(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let taxes = prism_city::hotels::TAXES;
    let tax = taxes[random.next_below(6)];
    city.set_room_tax(tax).expect("a tax to choose");
    Ok(())
}

fn promote_trade(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let trades = prism_city::specialties::TRADES;
    let at = random.next_below(trades.len() as u32 + 1);
    city.promote_trade(trades.get(at).copied());
    Ok(())
}

fn promise_pensions(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let set_aside = [SetAside::Nothing, SetAside::Half, SetAside::All][random.next_below(3)];
    city.promise_pensions(random.next_below(3) > 0);
    city.save_for_pensions(set_aside);
    Ok(())
}

fn keep_distance(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let choice = random.next_below(6);
    city.keep_distance([Distance::None, Distance::Schools, Distance::SchoolsAndWork][choice % 3]);
    city.limit_guests(choice >= 3);
    Ok(())
}

fn tax_emissions(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let rates = [
        EmissionRate::None,
        EmissionRate::Low,
        EmissionRate::Medium,
        EmissionRate::High,
    ];
    let chosen = random.next_below(4);
    city.tax_emissions(rates[chosen]);
    city.tax_cars([CarRate::None, CarRate::Low, CarRate::High][chosen % 3]);
    Ok(())
}

fn support_firms(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let share = random.next_below(4) as f64 / 10.0;
    let trades = [
        Trade::All,
        Trade::Shops,
        Trade::Warehouses,
        Trade::Factories,
    ];
    let trade = trades[random.next_below(4)];
    let support = prism_city::subsidies::Support::new(share, trade);
    support.map_or(Err("no such share".to_owned()), |support| {
        city.support_firms(support);
        let helps = [MovingHelp::None, MovingHelp::Half, MovingHelp::All];
        city.help_to_move(helps[trade as usize % helps.len()]);
        Ok(())
    })
}

fn run_school_buses(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.run_school_buses(random.next_below(2) == 0);
    Ok(())
}

fn offer_meals(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.offer_meals(random.next_below(2) == 0);
    Ok(())
}

fn choose_sentence(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let sentences = [Sentence::Warning, Sentence::Prison, Sentence::Training];
    city.choose_sentence(sentences[random.next_below(3)]);
    Ok(())
}

fn support_groups(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let supports = prism_city::community::SUPPORTS;
    city.support_groups(supports[random.next_below(3)]);
    Ok(())
}

fn pay_family_doctors(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let are_paid = random.next_below(2) == 0;
    city.pay_family_doctors(are_paid);
    city.build_internet(are_paid);
    city.license_taxis(match (are_paid, city.tick % 2) {
        (false, _) => Licenses::None,
        (true, 0) => Licenses::Few,
        (true, _) => Licenses::Many,
    });
    Ok(())
}

fn pay_counselors(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.pay_counselors(random.next_below(2) == 0);
    Ok(())
}

fn hold_hearings(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.hold_hearings(random.next_below(2) == 0);
    Ok(())
}

fn fund_research(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let effort = pick(random, &EFFORTS).ok_or("no effort")?;
    city.fund_research(effort).map_err(refusal)
}

fn hold_winter_market(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.hold_winter_market(random.next_below(2) == 0);
    Ok(())
}

fn fund_culture(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let funding = pick(random, &FUNDINGS).ok_or("no funding")?;
    city.fund_culture(funding);
    let month = match funding {
        Funding::None => CultureMonth::Spring,
        Funding::Some => CultureMonth::Summer,
        Funding::Generous => CultureMonth::Autumn,
    };
    // This year's may have begun, which is no reason to stop.
    let _ = city.plan_culture_month(Some(month));
    Ok(())
}

fn run_laboratory(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.run_laboratory(!city.flu().has_laboratory());
    Ok(())
}

fn advertise(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let reach = pick(random, &REACHES).ok_or("no reach")?;
    city.advertise(reach);
    if random.next_below(3) == 0 {
        let audience = pick(random, &[Audience::Visitors, Audience::Residents]);
        city.address_advertising(audience.unwrap_or_default());
    }
    Ok(())
}

fn bargain(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let ask = pick(random, &[Ask::Money, Ask::Time]).ok_or("no ask")?;
    city.bargain(ask).map(|_| ()).map_err(refusal)
}

fn limit_rooms(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let limit = pick(random, &LIMITS).ok_or("no limit")?;
    city.limit_rooms(limit).map_err(refusal)
}

fn set_deadlines(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.set_deadlines(!city.deadlines().are_set());
    Ok(())
}

fn pay_to_stay(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.pay_to_stay(!city.pays_to_stay());
    Ok(())
}

fn recruit(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.recruit(!city.is_recruiting());
    Ok(())
}

fn set_tuition(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let fee = pick(random, &TUITIONS).ok_or("no fee")?;
    city.offer_scholarships(fee > TUITIONS[1])
        .map_err(refusal)?;
    city.set_tuition(fee).map_err(refusal)
}

fn support_families(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let allowance = pick(random, &ALLOWANCES).ok_or("no allowance")?;
    city.support_families(allowance);
    if random.next_below(3) == 0 {
        let families = pick(random, &[Families::All, Families::Poor]);
        city.support_only(families.unwrap_or_default());
    }
    Ok(())
}

fn light_parks(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.light_parks(!city.has_park_lights());
    city.pay_charging_points(city.has_park_lights());
    city.pay_warnings(!city.has_park_lights());
    Ok(())
}

/// Asks for a lower rate for one of the bonds, or for more time.
fn refinance(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let numbers: Vec<_> = city.bonds().list().iter().map(|it| it.number).collect();
    let number = pick(random, &numbers).ok_or("no bond")?;
    if random.next_below(3) == 0 {
        return city.extend_bond(number).map(|_| ()).map_err(refusal);
    }
    city.refinance(number).map(|_| ()).map_err(refusal)
}

fn pay_for_apprentices(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.pay_for_apprentices(!city.has_apprentices());
    Ok(())
}

fn drill_wells(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.drill_wells(!city.groundwater().has_wells());
    Ok(())
}

fn build_step_free(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    city.build_step_free(!city.step_free().is_built());
    Ok(())
}

fn choose_reward(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let reward = [Reward::Money, Reward::Tools][random.next_below(2)];
    city.choose_reward(reward).map(drop).map_err(refusal)
}

fn grow_step_by_step(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.grow_step_by_step(random.next_below(4) == 0);
    Ok(())
}

fn add_mod(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    let file = read(EXAMPLE.as_bytes()).map_err(refusal)?;
    city.add_mod(&file).map_err(refusal)
}

fn set_area_rules(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let numbers: Vec<_> = city.areas().list().keys().copied().collect();
    if numbers.is_empty() {
        return Err("no areas".to_owned());
    }
    let number = numbers[random.next_below(numbers.len() as u32)];
    if random.next_below(6) == 0 {
        return city.remove_area(number).map_err(refusal);
    }
    let mut rules = AreaRules {
        taxes: TAX_STEPS[random.next_below(5)],
        funding: FUNDING_STEPS[random.next_below(5)],
        limit: [None, Some(Limit::Small), Some(Limit::Medium)][random.next_below(3)],
        is_calm: false,
        is_watched: false,
        local_schools: false,
        strong_buildings: false,
    };
    rules.strong_buildings = rules.taxes > 0;
    // One number for both, so that players go on as they did before areas could be watched.
    let traffic = random.next_below(4);
    (rules.is_calm, rules.is_watched) = (traffic < 2, traffic % 2 == 1);
    city.set_area_rules(number, rules).map_err(refusal)
}

fn plant_street_trees(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let are_planted = random.next_below(3) != 0;
    city.plant_street_trees(are_planted);
    city.offer_park_programs(are_planted);
    city.clean_ground(are_planted);
    city.sell_licences(are_planted);
    city.warn_each_other(are_planted);
    city.keep_service_tunnels(are_planted);
    city.lease_fields(if are_planted {
        Crops::Grain
    } else {
        Crops::Rotation
    });
    city.water_fields(are_planted);
    city.cut_woods(if are_planted {
        Cutting::Careful
    } else {
        Cutting::None
    });
    city.offer_debt_advice(are_planted);
    // Refused if it owes too much.
    let _ = city.keep_debt_rule(are_planted);
    city.run_image_campaign(are_planted);
    city.raise_apprentice_wages(are_planted);
    city.tax_wages(if are_planted {
        WageRate::High
    } else {
        WageRate::None
    });
    city.agree_on_fire_aid(are_planted);
    city.vouch_for_loans(are_planted);
    city.run_city_radio(!are_planted);
    Ok(())
}

/// Renews the most worn park.
fn renew_park(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    let worn = city.worn_parks();
    let worn = worn.first().ok_or("no worn park")?;
    let done = city.renew_park(worn.cell, worn.cost);
    done.map(|_| ()).map_err(refusal)
}

fn set_renewal_budget(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let monthly = [0, 2_000, 5_000, 10_000, 20_000, 50_000][random.next_below(6)];
    city.set_renewal_budget(monthly).map_err(refusal)
}

fn set_reserve_fund(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let months = [0, 1, 3, 6][random.next_below(4)];
    city.set_reserve_fund(months).map(drop).map_err(refusal)
}

fn pay_medicines(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.pay_medicines(random.next_below(3) != 0);
    Ok(())
}

fn set_opening_hours(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.set_opening_hours(prism_city::nightlife::HOURS[random.next_below(3)]);
    Ok(())
}

fn offer_checkups(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.offer_checkups(random.next_below(2) == 0);
    Ok(())
}

fn set_minimum_wage(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let wages = [
        None,
        Some(MinimumWage::TenPercent),
        Some(MinimumWage::ThirtyPercent),
    ];
    city.set_minimum_wage(pick(random, &wages).flatten());
    Ok(())
}

/// Answers a scandal, or decides about auditors.
fn watch_city_hall(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let is_yes = random.next_below(2) == 0;
    if city.oversight().scandal().is_none() {
        city.pay_auditors(is_yes);
        // Not each time: most often, there is nobody to take to court.
        if is_yes && city.trial_offer().is_ok() {
            return city.sue_for_fraud().map_err(refusal);
        }
        Ok(())
    } else if is_yes {
        city.admit_fraud().map(|_| ()).map_err(refusal)
    } else {
        city.deny_fraud().map_err(refusal)
    }
}

fn plan_inspections(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let visits = [Visits::None, Visits::Few, Visits::Many];
    let rules = [Strictness::Lenient, Strictness::Usual, Strictness::Strict];
    let plan = pick(random, &visits).zip(pick(random, &rules));
    let (visits, strictness) = plan.ok_or("no plan")?;
    city.plan_inspections(visits, strictness);
    if random.next_below(3) == 0 {
        city.help_with_repairs(!city.inspections().helps());
    }
    Ok(())
}

fn build_public_homes(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    if random.next_below(3) == 0 {
        let rent = pick(random, &PUBLIC_RENTS).ok_or("no rent")?;
        city.set_public_rent(rent);
    }
    let lots = city.lots().iter().map(|it| it.cell);
    let lots: Vec<_> = lots
        .filter(|&lot| city.public_home_plans(lot).is_ok_and(|it| !it.is_empty()))
        .collect();
    let lot = pick(random, &lots).ok_or("no free lot")?;
    let plans = city.public_home_plans(lot).map_err(refusal)?;
    let plan = pick(random, &plans).ok_or("no plan")?;
    let built = city.build_public_homes(lot, plan.definition.id);
    built.map(|_| ()).map_err(refusal)
}

fn build_hotel(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let kind = pick(random, &HOTELS).ok_or("no kind")?;
    let (x, y) = site(city, random, cell)?;
    city.place_hotel(kind, x, y).map_err(refusal)
}

fn sculpt(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let width = city.world.terrain().grid.width;
    let operation = pick(random, &["raise", "lower", "level"]).unwrap_or_default();
    let meters = pick(random, &["0.05", "0.25", "1"]).unwrap_or_default();
    let radius = random.next_below(3);
    let text = format!("{operation}\n{meters}\n{radius}");
    let work = EarthworksDraft::read(&text).at(cell % width, cell / width);
    let work = work.ok_or("no such work")?;
    let done = city.sculpt(work);
    done.map(|_| ())
        .map_err(|it| editors::earthworks_refusal(it).to_owned())
}

fn add_line(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    if city.transit().lines().len() > 5 {
        return Err("enough lines".to_owned());
    }
    let modes = [
        TransitMode::Bus,
        TransitMode::Brt,
        TransitMode::Tram,
        TransitMode::Metro,
    ];
    let mode = pick(random, &modes).ok_or("no mode")?;
    let line = city.create_line(mode, "Line & <more>");
    let line = line.ok_or("no number left")?;
    let stops: Vec<_> = city.transit().stops().keys().copied().collect();
    for _ in 0..3 {
        // Stops of another kind are refused.
        let _ = pick(random, &stops).map(|stop| lines::append(city, line, stop));
    }
    Ok(())
}

fn some_line(city: &City, random: &mut SeededRandom) -> Result<LineNumber, String> {
    let lines: Vec<_> = city.transit().lines().keys().copied().collect();
    pick(random, &lines).ok_or_else(|| "no line".to_owned())
}

fn change_line(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let line = some_line(city, random)?;
    let stops: Vec<_> = city.transit().stops().keys().copied().collect();
    let stop = pick(random, &stops).ok_or("no stop")?;
    if random.next_below(3) == 0 {
        lines::remove(city, line, stop)
    } else {
        lines::append(city, line, stop)
    }
}

/// Builds stations until there are two, then a metro line between them.
fn dig_tunnels(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let stops = city.transit().stops().iter();
    let stations = stops.filter(|(_, it)| it.kind == StopKind::MetroStation);
    let stations: Vec<_> = stations.map(|(&it, _)| it).take(2).collect();
    if stations.len() < 2 {
        let (x, y) = site(city, random, cell)?;
        let built = city.place_stop(StopKind::MetroStation, x, y);
        return built.map_err(refusal);
    }
    let lines = city.transit().lines().iter();
    let metros = lines.filter(|(_, it)| it.mode == TransitMode::Metro);
    let metros: Vec<_> = metros.map(|(&it, _)| it).collect();
    let line = match pick(random, &metros) {
        Some(line) => line,
        None => city
            .create_line(TransitMode::Metro, "")
            .ok_or("no number")?,
    };
    if city.transit().lines()[&line].stops.is_empty() {
        lines::set_stops(city, line, &stations)?;
    }
    lines::dig_tunnels(city, line).map(|_| ())
}

fn delete_line(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let line = some_line(city, random)?;
    lines::delete(city, line).map(|_| ())
}

fn serve_line(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let line = some_line(city, random)?;
    let settings = Settings {
        headway: 1.0 + random.next_below(70) as f64,
        fare: random.next_below(40) as f64 / 4.0,
        fleet: random.next_below(9) as f64,
        is_enabled: random.next_below(5) > 0,
    };
    lines::apply(city, line, settings)
}

fn set_taxes(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let mut rate = || random.next_below(26) as f64 / 100.0;
    let rates = ByZone {
        residential: rate(),
        commercial: rate(),
        industrial: rate(),
    };
    city.set_taxes(rates).map_err(refusal)
}

fn set_policy(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let policy = SavedPolicy {
        density_bonus: random.next_below(2) as f64,
        affordable_housing_share: random.next_f64() * 0.3,
        development_fee_rate: random.next_f64() * 0.2,
        permitting_cost_reduction: random.next_f64() * 0.5,
        redevelopment_affordable_floor: 0.75 + random.next_f64() * 0.25,
        lower_income_relocation_protection: 0.5 + random.next_f64() * 0.5,
    };
    city.change_policy(policy).map_err(refusal)
}

fn set_funding(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let department = pick(random, &DEPARTMENTS).ok_or("no department")?;
    let percent = pick(random, &[50.0, 80.0, 100.0, 150.0, 999.0]).unwrap_or_default();
    city.set_funding(department, percent);
    Ok(())
}

fn set_meters(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let rate = pick(random, &[0.0, 0.5, 1.0, 2.5]).unwrap_or_default();
    city.set_meter_rate(rate).map_err(refusal)
}

fn set_curb(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let rules = [
        None,
        Some(CurbRule::Loading),
        Some(CurbRule::Metered),
        Some(CurbRule::NoParking),
        Some(CurbRule::Permit),
        Some(CurbRule::TimeLimited),
    ];
    let rule = pick(random, &rules).flatten();
    city.set_curb_rule(cell, rule).map_err(refusal)
}

/// The nearest cell from here on where something is.
fn next(city: &City, cell: usize, is_wanted: impl Fn(usize) -> bool) -> Result<usize, String> {
    let count = city.world.terrain().grid.len();
    let mut cells = (cell..count).chain(0..cell);
    let found = cells.find(|&it| is_wanted(it));
    found.ok_or_else(|| "there is none".to_owned())
}

fn time_signals(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let at = next(city, cell, |it| city.junction(it).is_some())?;
    let greens = [0; 4].map(|_| 1 + random.next_below(6));
    let cycle: usize = greens.iter().sum();
    let offset = random.next_below(cycle as u32);
    let [ahead, left, across, across_left] = greens;
    let fields = [cycle, ahead, left, across, across_left, offset];
    let timing = editors::signal_timing(&fields.map(|it| it.to_string()))?;
    let timing = (random.next_below(4) > 0).then_some(timing);
    city.set_signal_timing(at, timing).map_err(refusal)
}

fn use_roundabout(city: &mut City, _: &mut SeededRandom, cell: usize) -> Outcome {
    let at = next(city, cell, |it| city.junction(it).is_some())?;
    city.toggle_roundabout(at).map(|_| ()).map_err(refusal)
}

fn ban_turn(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let at = next(city, cell, |it| !city.left_turns(it).is_empty())?;
    let turns = city.left_turns(at);
    let turn = &turns[random.next_below(turns.len() as u32)];
    let (turn, is_banned) = (turn.turn, turn.is_banned);
    let is_done = city.set_turn_ban(turn, !is_banned);
    is_done
        .then_some(())
        .ok_or_else(|| "no such turn".to_owned())
}

fn work_on_road(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let at = next(city, cell, |it| !city.work_sites(it).is_empty())?;
    let width = city.world.terrain().grid.width;
    let beside = [at + 1, at + width];
    let to = pick(random, &beside).ok_or("nowhere")?;
    let ticks = Some(10.0 + random.next_below(110) as f64);
    let ticks = ticks.filter(|_| random.next_below(4) > 0);
    city.set_road_works([at, to], ticks).map_err(refusal)
}

fn resurface(city: &mut City, _: &mut SeededRandom, cell: usize) -> Outcome {
    let at = next(city, cell, |it| {
        let known = city.resurfacing(it);
        known.is_some_and(|it| it.cost > 0)
    })?;
    city.resurface(at).map(|_| ()).map_err(refusal)
}

fn renew(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let mut items = city.renewals(None).items;
    items.retain(|it| it.quote.eligible);
    if items.is_empty() {
        return Err("nothing to renew".to_owned());
    }
    let quote = items
        .swap_remove(random.next_below(items.len() as u32))
        .quote;
    city.renew_service(&quote).map(|_| ()).map_err(refusal)
}

fn close_landfill(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let sites = city.landfill_readiness();
    let mut outcome = Err("no landfill".to_owned());
    let first = random.next_below(sites.len().max(1) as u32);
    for site in sites.iter().cycle().skip(first).take(sites.len()) {
        let at = city.services().at(site.cell).ok_or("nothing there")?;
        let name = city.services().list()[at].id.clone();
        outcome = city.close_landfill(&name).map_err(refusal);
        if outcome.is_ok() {
            break;
        }
    }
    outcome
}

fn isolate(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let is_power = |it: usize| city.feeder(it).is_some();
    let at = next(city, cell, is_power)?;
    city.isolate_station(at, random.next_below(2) == 0)
        .map_err(refusal)
}

fn replace_loan(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    let at = next(city, cell, |it| city.loan_offers_at(it, 0).count > 0)?;
    let offers = city.loan_offers_at(at, 0).offers;
    let offers: Vec<_> = offers.iter().filter(|it| it.terms.is_ok()).collect();
    let offer = pick(random, &offers).ok_or("no offer")?;
    city.accept_loan(at, offer).map_err(refusal)
}

/// Asks for new bonds or higher taxes, which only works after a lost election.
fn ask_voters(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let question = if random.next_below(2) == 0 {
        Question::Bonds
    } else {
        let points = pick(random, &POINTS).ok_or("no points")?;
        Question::Taxes { points }
    };
    city.call_referendum(question).map_err(refusal)?;
    city.speak_for_a_yes().map(|_| ()).map_err(refusal)
}

/// What only a city without money can do, or one that the region helped.
fn use_rescue(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let result = match random.next_below(4) {
        0 => city.accept_rescue(Condition::Taxes),
        3 => city.accept_rescue(Condition::Services),
        1 => city.repay_rescue(),
        _ => city.default_on_bonds(),
    };
    result.map(|_| ()).map_err(refusal)
}

fn publish_books(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    city.publish_books(random.next_below(2) == 0);
    Ok(())
}

/// Borrows for the city, or pays a bond back.
fn use_bonds(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let numbers: Vec<_> = city.bonds().list().iter().map(|it| it.number).collect();
    if random.next_below(3) == 0 {
        let number = pick(random, &numbers).ok_or("no bond")?;
        return city.repay_bond(number).map(|_| ()).map_err(refusal);
    }
    let amount = 5_000.0 * (1 + random.next_below(10)) as f64;
    let months = pick(random, &TERMS).ok_or("no term")?;
    city.issue_bond(amount, months).map(|_| ()).map_err(refusal)
}

fn use_utility_board(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let is_wanted = random.next_below(3) == 0;
    city.use_utility_board(is_wanted).map_err(refusal)
}

fn set_water_price(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let price = pick(random, &[0.0, 0.1, 0.25, 0.5, 1.0, 1.5]).unwrap_or_default();
    city.set_water_price(price).map_err(refusal)
}

fn write_note(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    if random.next_below(3) == 0 {
        city.remove_note(0).map(drop).map_err(refusal)
    } else {
        city.write_note("A note").map_err(refusal)
    }
}

fn set_water_fee(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let fee = pick(random, &[0.0, 2.0, 5.0, 10.0, 20.0]).unwrap_or_default();
    city.set_water_fee(fee).map_err(refusal)
}

fn set_firm_share(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let share = pick(random, &[0.5, 1.0, 2.0, 3.0]).unwrap_or_default();
    let result = if random.next_below(2) == 0 {
        city.set_water_share(share)
    } else {
        city.set_sewage_share(share)
    };
    result.map_err(refusal)
}

/// Also sets up a point, as few are there otherwise.
fn charge_busy_streets(city: &mut City, random: &mut SeededRandom, cell: usize) -> Outcome {
    city.let_tolls_follow_traffic(random.next_below(3) > 0);
    let roads = city.roads().cells();
    let road = (cell..roads.len()).find(|&it| roads[it].is_some());
    let road = road.ok_or("no road")?;
    city.toggle_toll_point(road).map(drop).map_err(refusal)
}

fn set_social_tariff(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let tariffs = [SocialTariff::Full, SocialTariff::Half, SocialTariff::Free];
    city.set_social_tariff(tariffs[random.next_below(3)]);
    Ok(())
}

fn set_sewage_price(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let price = pick(random, &[0.0, 0.1, 0.25, 0.5, 1.0, 1.5]).unwrap_or_default();
    city.set_sewage_price(price).map_err(refusal)
}

fn buy_clean_power(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let share = pick(random, &[0.0, 0.25, 0.5, 0.75, 1.0, 1.25]).unwrap_or_default();
    city.sell_power(share < 0.5);
    city.set_clean_power(share).map_err(refusal)
}

fn change_agreement(city: &mut City, _: &mut SeededRandom, _: usize) -> Outcome {
    if city.carbon().is_in_agreement() {
        city.leave_climate_agreement().map_err(refusal)
    } else {
        city.join_climate_agreement().map_err(refusal)
    }
}

/// Hires a crew for a power station or water plant, or overhauls it.
fn care_for_utility(city: &mut City, random: &mut SeededRandom, _: usize) -> Outcome {
    let all = city.utilities().list().iter();
    let cells: Vec<_> = all.map(|it| it.cell).collect();
    let cell = pick(random, &cells).ok_or("no utility")?;
    let care = city.utility_care(cell);
    let done = match care.and_then(|it| it.overhaul) {
        Some(price) => city.overhaul_utility(cell, price),
        None => city.rush_repair(cell),
    };
    done.map(|_| ()).map_err(refusal)
}

/// Starts utilities where they reach people, so that a city can grow.
pub fn found_utilities(city: &mut City, random: &mut SeededRandom) {
    let width = city.world.terrain().grid.width;
    for kind in [
        UtilityKind::Power,
        UtilityKind::Water,
        UtilityKind::Landfill,
    ] {
        for _ in 0..20 {
            let cell = some_cell(city, random);
            let (x, y) = ((cell % width) as f64, (cell / width) as f64);
            if city.place_utility(kind, x, y).is_ok() {
                break;
            }
        }
    }
}

pub fn names() -> impl Iterator<Item = &'static str> {
    EDITS.iter().chain([&EARTHWORKS]).map(|it| it.0)
}
