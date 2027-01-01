//! Everything that players can read about a city or see on its map.

use std::fmt::Write;

use prism_city::city::City;
use prism_city::city::sights::StormTest;
use prism_domain::compat::city_save::ByZone;
use prism_game::alerts;
use prism_game::inspect::{self, controls, editors, property};
use prism_game::overlays::{Overlay, View};
use prism_game::panels::housing::Sample;
use prism_game::panels::hud::Hud;
use prism_game::panels::{
    advertising, air, appeals, apprentice_wages, apprentices, attendance, banks, bonds,
    brain_drain, budget, car_tax, carbon, chronicle, city_radio, climate, clusters, community,
    counselors, credit_history, crowds, culture, deadlines, debt_advice, debt_rule, drought,
    earthquakes, economy, electric_cars, emission_tax, evictions, family_allowance, family_doctors,
    fields, finance, fire_aid, flood_insurance, floods, flu, goals, grants, ground_cleaning,
    groundwater, hearings, housing, image_campaign, inspections, internet, justice, lines,
    loan_guarantees, long_illness, medicines, minimum_wage, mobility, mods, neighbors, nightlife,
    opinion, oversight, park_lights, park_programs, pensions, people, policy, press, profit_tax,
    protests, recruiting, renewal_budget, rent_assistance, rent_limit, reputation, rescue,
    research_licences, reserve_fund, reversals, room_tax, seasons, sectors, service_tunnels,
    sewage, specialties, step_free, storms, street_trees, stress, subsidies, tariffs, taxis,
    transit, unmatched, utility_board, wage_tax, warnings, water, wealth, weather, woods,
};
use prism_game::scene;
use prism_game::scene::art::Sheet;
use prism_game::scene::camera::Point;
use prism_game::scene::palette::Colors;
use prism_game::scene::show::{Show, Wish};
use prism_world::climate::Scenario;
use prism_world::random::SeededRandom;

pub fn save(city: &City) -> String {
    serde_json::to_string(&city.saved()).expect("JSON")
}

/// All panels. `start` is what homes were like when the city was opened.
pub fn panels(city: &mut City, start: &Sample) -> String {
    let mut parts = vec![
        economy::html(city),
        policy::html(city.policy()),
        transit::operations_html(city.transit()),
        transit::fare_settlement(city),
        housing::html(city),
        people::html(city),
        wealth::html(city),
        mobility::html(city),
        stress::html(city),
        opinion::html(city),
        weather::html(city),
        weather::centers(city),
        drought::html(city),
        drought::saving(city).to_owned(),
        storms::html(city),
        storms::crews(city),
        earthquakes::html(city),
        earthquakes::preparation(city),
        earthquakes::code(city),
        inspections::status(city),
        oversight::status(city),
        minimum_wage::status(city),
        minimum_wage::html(city),
        family_allowance::status(city),
        family_allowance::html(city),
        oversight::scandal(city),
        oversight::trial(city),
        floods::html(city),
        floods::barriers(city),
        flood_insurance::status(city),
        flu::html(city),
        goals::html(city),
        mods::html(city),
        flu::vaccinations(city),
        flu::laboratory(city),
        flu::agreement(city),
        flu::distance(city),
        banks::html(city),
        clusters::html(city),
        sectors::html(city),
        specialties::html(city),
        unmatched::html(city),
        specialties::status(city),
        appeals::status(city),
        appeals::trust(city),
        reputation::html(city),
        reversals::status(city),
        attendance::html(city),
        attendance::meals(city),
        attendance::buses(city),
        justice::html(city),
        justice::status(city),
        long_illness::html(city),
        long_illness::checkups(city),
        counselors::status(city),
        nightlife::status(city),
        medicines::status(city),
        renewal_budget::status(city),
        reserve_fund::status(city),
        utility_board::status(city),
        neighbors::status(city),
        street_trees::status(city),
        family_doctors::status(city),
        internet::status(city),
        taxis::status(city),
        ground_cleaning::status(city),
        research_licences::status(city),
        service_tunnels::status(city),
        woods::status(city),
        fields::status(city),
        debt_advice::status(city),
        debt_rule::status(city),
        image_campaign::status(city),
        apprentice_wages::status(city),
        wage_tax::status(city),
        loan_guarantees::status(city),
        fire_aid::status(city),
        car_tax::status(city),
        city_radio::status(city),
        park_programs::status(city),
        warnings::status(city),
        electric_cars::status(city),
        community::status(city),
        step_free::status(city),
        groundwater::status(city),
        brain_drain::status(city),
        recruiting::status(city),
        apprentices::status(city),
        deadlines::status(city),
        park_lights::status(city),
        crowds::status(city),
        grants::status(city),
        grants::bargain(city),
        advertising::status(city),
        credit_history::status(city),
        culture::status(city),
        culture::html(city),
        seasons::html(city),
        seasons::market(city),
        hearings::status(city),
        chronicle::html(city),
        finance::html(city),
        Hud::of(city).lines(),
        budget::depot_reserve(city),
        budget::cash_audit(city),
        budget::cash_statement(city),
        water::status(city),
        tariffs::of_water(city),
        sewage::status(city),
        tariffs::of_sewage(city),
        tariffs::of_low_incomes(city),
        profit_tax::status(city),
        room_tax::status(city),
        pensions::status(city),
        subsidies::status(city),
        rent_assistance::status(city),
        rent_limit::status(city),
        evictions::status(city),
        air::html(city),
        air::filters(city),
        emission_tax::status(city),
        carbon::footprint(city),
        carbon::batteries(city),
        protests::status(city),
        protests::votes(city),
        carbon::clean_power(city),
        carbon::agreement(city),
        bonds::status(city),
        bonds::list(city),
        rescue::html(city),
        press::html(city),
        press::effects(city),
        press::books(city),
        format!("{:?}", bonds::offer(city, 25_000.0, 60)),
        budget::road_access(city),
        budget::taxes(city, None).unwrap_or_default(),
        start.changes_html(&Sample::of(city)),
        lines::choices(city),
        lines::vehicles(city),
        lines::status(city, None),
        alerts::traffic(city),
        alerts::tolls(city),
        // What could be done with each building. No panel has it yet.
        format!("{:?}", city.renewal()),
    ];
    let draft = ByZone {
        residential: 0.05,
        commercial: 0.11,
        industrial: 0.0,
    };
    parts.push(budget::taxes(city, Some(draft)).unwrap_or_default());
    let reports = city.district_reports();
    parts.extend(reports.iter().flat_map(inspect::district::lines));
    let numbers: Vec<_> = city.transit().lines().keys().copied().collect();
    for number in numbers {
        parts.push(lines::Form::of(city, Some(number)).lines());
        parts.push(lines::status(city, Some(number)));
        parts.extend(inspect::transit::line(city, number).map(|it| it.text()));
    }
    let numbers: Vec<_> = city.transit().stops().keys().copied().collect();
    for number in numbers {
        parts.extend(transit::transfers(city, number));
    }
    parts.extend(alerts::alerts(city).iter().map(|it| it.text.clone()));
    parts.join("\n")
}

/// What the Inspector says about some cells, with all its forms.
pub fn cells(city: &mut City, random: &mut SeededRandom) -> String {
    let grid = &city.world.terrain().grid;
    let (width, count) = (grid.width, grid.len() as u32);
    let mut text = String::new();
    let mut last = 0;
    for turn in 0..12 {
        // Bare ground has little to tell.
        let mut cell = random.next_below(count);
        for _ in 0..turn {
            if city.standing_at(cell).is_some() || city.services().at(cell).is_some() {
                break;
            }
            cell = random.next_below(count);
        }
        let mut add = |part: String| writeln!(text, "{part}").expect("room");
        add(inspect::cell(city, cell).text());
        let city = &*city;
        add(inspect::parcel::html(city, cell).unwrap_or_default());
        for control in [
            inspect::household::html,
            inspect::land::html,
            controls::renewals,
            controls::landfill,
            controls::resurfacing,
            controls::road_works,
            controls::left_turns,
            controls::utility_care,
            controls::feeder,
            controls::stop_journey,
            controls::parcel_journey,
            editors::signals,
            editors::curb,
        ] {
            add(control(city, cell));
        }
        let draft = editors::EarthworksDraft::read("raise\n0.5\n1");
        add(editors::earthworks(city, cell, draft));
        let parcel = city.parcel_at(cell).map(|it| it.id.as_str());
        add(property::auction(city, cell, parcel));
        add(property::loans(city, cell, 0));
        add(controls::districts(city, cell, None, turn % 2 == 0));
        add(controls::closure(city, [cell, cell + 1]));
        let before = city.parcel_at(last).map(|it| it.id.as_str());
        if let (Some(from), Some(to)) = (before, parcel) {
            add(inspect::journey::between_parcels(city, [from, to]).join("\n"));
        }
        let stops: Vec<_> = city.transit().stops().keys().copied().collect();
        if stops.len() > 1 {
            let mut stop = || stops[random.next_below(stops.len() as u32)];
            let stops = [stop(), stop()];
            add(inspect::journey::between_stops(city, stops, turn % 2 == 0).join("\n"));
        }
        let (x, y) = ((cell % width) as f64, (cell / width) as f64);
        let scenario = Scenario::from_code(turn % 3);
        let warming = scenario.and_then(|it| climate::warming(city, x, y, 30.0, it));
        add(warming.unwrap_or_default().join("\n"));
        let test = StormTest {
            rainfall_mm: 70.0,
            hours: 2.0,
            sealed_percent: 60.0,
        };
        add(climate::storm(city, x, y, test).join("\n"));
        last = cell;
    }
    let numbers: Vec<_> = city.transit().vehicles().keys().copied().collect();
    for number in numbers {
        let vehicle = inspect::transit::vehicle(city, number);
        text += &vehicle.map(|it| it.text()).unwrap_or_default();
    }
    text
}

/// All map views.
pub fn overlays(city: &City) -> String {
    let width = city.world.terrain().grid.width;
    let views = (0..).map_while(View::from_code);
    let texts = views.map(|view| Overlay::of(city, view).text(width));
    texts.collect::<Vec<_>>().join("\n")
}

/// Has the pictures of every sheet, as the game has soon after it starts.
pub fn show() -> Show {
    let mut show = Show::rich();
    for sheet in Sheet::ALL {
        show.add_sheet(sheet);
    }
    show
}

/// Shows the city on a map that is moved and turned, and describes all that is drawn.
pub fn picture(city: &City, show: &mut Show, random: &mut SeededRandom, edits: u64) -> String {
    let screen = Point::new(1280.0, 800.0);
    let grid = &city.world.terrain().grid;
    let (width, count) = (grid.width, grid.len() as u32);
    let mut some_cell = || {
        let cell = random.next_below(count);
        (cell % width, cell / width)
    };
    let (selected, path) = (some_cell(), [some_cell(), some_cell()]);
    let parcels = city.parcels().list_parcels();
    let parcel = parcels.get(edits as usize % parcels.len().max(1));
    let view = View::from_code(random.next_below(60) as u32);
    let middle = Point::new(640.0, 400.0);
    match random.next_below(4) {
        0 => show.camera.zoom_by(1.3, middle),
        1 => show.camera.zoom_by(0.8, middle),
        2 => show.rotate(edits.is_multiple_of(2), middle),
        _ => show.camera.move_by(Point::new(40.0, -25.0)),
    }
    let wish = Wish {
        overlay: view,
        colors: Colors::Usual,
        parcel: parcel.map(|it| (it.id.as_str(), prism_game::scene::charts::Fabric::Cadastre)),
        selected: Some(selected),
        path: &path,
        speed: 1.0,
        tick_share: 0.4,
        now_ms: city.tick as f64 * 617.0,
        is_still: random.next_below(8) == 0,
        screen,
        edits,
    };
    let is_new = show.update(city, &wish);
    scene::frame_text(show, is_new)
}
