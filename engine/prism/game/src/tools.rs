//! What players do with a click or a drag on the map.

use std::ops::RangeInclusive;

use prism_city::city::{
    BuildRoadRefusal, City, ClearRefusal, PlaceDepotRefusal, PlaceRefusal, PlaceUtilityRefusal,
};
use prism_city::funerals::Kind as PlaceOfRest;
use prism_city::hotels::HotelKind;
use prism_city::junctions::{ControlRefusal, controllable};
use prism_city::parks::ParkKind;
use prism_city::roads::{RoadKind, RoadRefusal};
use prism_city::services::ServiceKind;
use prism_city::signals::Control;
use prism_city::tolls::TollRefusal;
use prism_city::utilities::UtilityKind;
use prism_city::zones::Zoning;
use prism_domain::cadastre::resurvey::SurveyRefusal;
use prism_domain::transit::{DepotKind, StopKind};

use crate::inspect::area;
use crate::inspect::editors::signal_refusal;

const PROTECTED: &str = "legacy land edit would change protected canonical parcel topology";

const NOTHING_ZONED: &str =
    "No changes. Check roads, water, occupancy, existing zoning or protected parcels.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Inspect,
    Road(RoadKind),
    Signal,
    Roundabout,
    Toll,
    Zone(Zoning),
    Area,
    Utility(UtilityKind),
    Service(ServiceKind),
    Park(ParkKind),
    Hotel(HotelKind),
    Stadium,
    StadiumCommissioned(u64),
    College,
    Library,
    Shelter,
    Cemetery(PlaceOfRest),
    HeatPlant,
    Stop(StopKind),
    Depot(DepotKind),
    Bulldoze,
}

/// What a tool is and how the page shows it.
#[derive(Clone, Copy, Debug)]
pub struct ToolSpec {
    pub tool: Tool,
    pub id: &'static str,
    pub label: &'static str,
    pub key: char,
}

const fn spec(tool: Tool, id: &'static str, label: &'static str, key: char) -> ToolSpec {
    ToolSpec {
        tool,
        id,
        label,
        key,
    }
}

/// In the order of the toolbar.
pub const TOOLS: [ToolSpec; 41] = [
    spec(Tool::Inspect, "inspect", "Inspect", 'I'),
    spec(Tool::Road(RoadKind::Local), "road-local", "Local road", 'R'),
    spec(
        Tool::Road(RoadKind::Collector),
        "road-collector",
        "Collector road",
        'C',
    ),
    spec(
        Tool::Road(RoadKind::Arterial),
        "road-arterial",
        "Arterial road",
        'A',
    ),
    spec(Tool::Signal, "traffic-signal", "Traffic signal", 'S'),
    spec(Tool::Roundabout, "roundabout", "Roundabout", 'U'),
    spec(Tool::Toll, "toll-point", "Toll point", 'L'),
    spec(
        Tool::Zone(Zoning::Residential),
        "zone-residential",
        "Residential zone",
        '1',
    ),
    spec(
        Tool::Zone(Zoning::Apartments),
        "zone-apartments",
        "Apartment zone",
        ';',
    ),
    spec(
        Tool::Zone(Zoning::Commercial),
        "zone-commercial",
        "Commercial zone",
        '2',
    ),
    spec(
        Tool::Zone(Zoning::Mixed),
        "zone-mixed",
        "Mixed-use zone",
        '`',
    ),
    spec(
        Tool::Zone(Zoning::Industrial),
        "zone-industrial",
        "Industrial zone",
        '3',
    ),
    spec(Tool::Area, "policy-area", "Policy area", ':'),
    spec(
        Tool::Utility(UtilityKind::Power),
        "power",
        "Power plant",
        'P',
    ),
    spec(
        Tool::Utility(UtilityKind::Water),
        "water",
        "Water works",
        'W',
    ),
    spec(
        Tool::Utility(UtilityKind::Landfill),
        "landfill",
        "Landfill",
        'G',
    ),
    spec(Tool::HeatPlant, "heat-plant", "Heating plant", '\''),
    spec(
        Tool::Service(ServiceKind::FireStation),
        "service-fire",
        "Fire station",
        '4',
    ),
    spec(
        Tool::Service(ServiceKind::PoliceStation),
        "service-police",
        "Police station",
        '5',
    ),
    spec(
        Tool::Service(ServiceKind::Clinic),
        "service-clinic",
        "Clinic",
        '6',
    ),
    spec(
        Tool::Service(ServiceKind::Hospital),
        "service-hospital",
        "Hospital",
        '0',
    ),
    spec(
        Tool::Service(ServiceKind::ElementarySchool),
        "service-school",
        "Elementary school",
        '7',
    ),
    spec(
        Tool::Service(ServiceKind::HighSchool),
        "service-high-school",
        "High school",
        '[',
    ),
    spec(
        Tool::Service(ServiceKind::Landfill),
        "service-landfill",
        "Waste depot",
        '8',
    ),
    spec(
        Tool::Service(ServiceKind::RecyclingCenter),
        "service-recycling",
        "Recycling center",
        '9',
    ),
    spec(Tool::College, "college", "College", 'X'),
    spec(Tool::Library, "library", "Library", 'V'),
    spec(Tool::Shelter, "shelter", "Shelter", 'Z'),
    spec(
        Tool::Cemetery(PlaceOfRest::Cemetery),
        "cemetery",
        "Cemetery",
        ']',
    ),
    spec(
        Tool::Cemetery(PlaceOfRest::Crematorium),
        "crematorium",
        "Crematorium",
        '\\',
    ),
    spec(
        Tool::Park(ParkKind::PocketPark),
        "park-pocket",
        "Pocket park",
        'K',
    ),
    spec(
        Tool::Park(ParkKind::Playground),
        "park-playground",
        "Playground",
        'J',
    ),
    spec(
        Tool::Park(ParkKind::SportsCourt),
        "park-court",
        "Sports court",
        'O',
    ),
    spec(Tool::Hotel(HotelKind::Hotel), "hotel", "Hotel", 'H'),
    spec(
        Tool::Hotel(HotelKind::GrandHotel),
        "hotel-grand",
        "Grand hotel",
        'N',
    ),
    spec(Tool::Stadium, "stadium", "Stadium", 'F'),
    spec(
        Tool::Stop(StopKind::SurfaceStop),
        "transit-stop",
        "Transit stop",
        'T',
    ),
    spec(
        Tool::Stop(StopKind::MetroStation),
        "transit-metro-station",
        "Metro station",
        'M',
    ),
    spec(
        Tool::Depot(DepotKind::BusDepot),
        "transit-bus-depot",
        "Bus depot",
        'D',
    ),
    spec(
        Tool::Depot(DepotKind::RailYard),
        "transit-rail-yard",
        "Rail yard",
        'Y',
    ),
    spec(Tool::Bulldoze, "bulldoze", "Bulldoze", 'B'),
];

/// Explicit commissioning alternatives have no additional keyboard shortcut.
pub const STADIUM_COMMISSIONING_TOOLS: [ToolSpec; 3] = [
    spec(
        Tool::StadiumCommissioned(100),
        "stadium-commission-100",
        "Stadium +100 ticks commissioning",
        ' ',
    ),
    spec(
        Tool::StadiumCommissioned(200),
        "stadium-commission-200",
        "Stadium +200 ticks commissioning",
        ' ',
    ),
    spec(
        Tool::StadiumCommissioned(400),
        "stadium-commission-400",
        "Stadium +400 ticks commissioning",
        ' ',
    ),
];

pub fn by_id(id: &str) -> Option<&'static ToolSpec> {
    TOOLS
        .iter()
        .chain(STADIUM_COMMISSIONING_TOOLS.iter())
        .find(|it| it.id == id)
}

/// The step of a growing city from which on players have a tool, if they get tools step by
/// step. The sizes in [`prism_city::goals`] are the steps.
pub fn step_of(tool: Tool) -> u32 {
    match tool {
        Tool::Roundabout
        | Tool::Toll
        | Tool::Area
        | Tool::Library
        | Tool::HeatPlant
        | Tool::Stop(StopKind::SurfaceStop)
        | Tool::Depot(DepotKind::BusDepot)
        | Tool::Cemetery(PlaceOfRest::Cemetery)
        | Tool::Service(ServiceKind::RecyclingCenter) => 1,
        Tool::Zone(Zoning::Apartments | Zoning::Mixed)
        | Tool::Service(ServiceKind::Hospital | ServiceKind::HighSchool)
        | Tool::Shelter
        | Tool::Cemetery(PlaceOfRest::Crematorium)
        | Tool::Hotel(HotelKind::Hotel) => 2,
        Tool::Stadium
        | Tool::StadiumCommissioned(_)
        | Tool::College
        | Tool::Stop(StopKind::MetroStation)
        | Tool::Depot(DepotKind::RailYard)
        | Tool::Hotel(HotelKind::GrandHotel) => 3,
        _ => 0,
    }
}

/// Why the player does not have a tool yet.
pub fn lock(city: &City, tool: Tool) -> Option<&'static str> {
    if step_of(tool) <= city.goals().step() {
        return None;
    }
    Some(match step_of(tool) {
        1 => "this tool comes with 250 residents",
        2 => "this tool comes with 1,000 residents",
        _ => "this tool comes with 5,000 residents",
    })
}

/// Uses a tool on a cell. Returns why that did nothing.
pub fn apply(city: &mut City, tool: Tool, cell: usize) -> Result<(), &'static str> {
    let width = city.world.terrain().grid.width;
    let (x, y) = ((cell % width) as f64, (cell / width) as f64);
    match tool {
        Tool::Inspect => Ok(()),
        Tool::Road(_) => Err("road tools require a path"),
        Tool::Signal => switch_signal(city, cell),
        Tool::Roundabout => switch_roundabout(city, cell).map(|_| ()),
        Tool::Toll => switch_toll(city, cell).map(|_| ()),
        Tool::Zone(kind) => match city.paint_zone(&[(x, y)], kind) {
            Ok(0) | Err(SurveyRefusal::ProtectedParcel) => Err("cell cannot be zoned"),
            Ok(_) => Ok(()),
            Err(refusal) => Err(survey_refusal(&refusal)),
        },
        Tool::Area => draw_area(city, [cell, cell]).map(|_| ()),
        Tool::Utility(kind) => city.place_utility(kind, x, y).map_err(utility_refusal),
        Tool::Service(kind) => city
            .place_service(kind, x, y)
            .map_err(|refusal| place_refusal(refusal, "service facility ID space exhausted")),
        Tool::Park(kind) => city
            .place_park(kind, x, y)
            .map_err(|refusal| place_refusal(refusal, "no more parks")),
        Tool::Hotel(kind) => city
            .place_hotel(kind, x, y)
            .map_err(|refusal| place_refusal(refusal, "no more hotels")),
        Tool::Stadium => city
            .place_stadium(x, y)
            .map_err(|refusal| place_refusal(refusal, "no more stadiums")),
        Tool::StadiumCommissioned(duration) => city
            .place_stadium_with_commissioning(x, y, duration)
            .map_err(|reason| match reason {
                prism_city::stadium::CommissioningRefusal::InvalidDuration => {
                    "invalid commissioning duration"
                }
                prism_city::stadium::CommissioningRefusal::Place(refusal) => {
                    place_refusal(refusal, "no more stadiums")
                }
            }),
        Tool::College => city
            .place_college(x, y)
            .map_err(|refusal| place_refusal(refusal, "no more colleges")),
        Tool::Library => city
            .place_library(x, y)
            .map_err(|refusal| place_refusal(refusal, "no more libraries")),
        Tool::Shelter => city
            .place_shelter(x, y)
            .map_err(|refusal| place_refusal(refusal, "no more shelters")),
        Tool::Cemetery(kind) => city
            .place_cemetery(kind, x, y)
            .map_err(|refusal| place_refusal(refusal, "no more cemeteries")),
        Tool::HeatPlant => city
            .place_heat_plant(x, y)
            .map_err(|refusal| place_refusal(refusal, "no more heating plants")),
        Tool::Stop(kind) => city
            .place_stop(kind, x, y)
            .map_err(|refusal| place_refusal(refusal, "transit stop ID space exhausted")),
        Tool::Depot(kind) => city
            .place_depot(kind, x, y)
            .map_err(|refusal| match refusal {
                PlaceDepotRefusal::Zoned => "clear the zone first",
                PlaceDepotRefusal::NoReserve => "would breach operating reserve",
                PlaceDepotRefusal::Place(refusal) => {
                    place_refusal(refusal, "transit depot ID space exhausted")
                }
            }),
        Tool::Bulldoze => match city.tear_down(cell) {
            Ok(_) => Ok(()),
            Err(ClearRefusal::Nothing) => Err("nothing to bulldoze"),
            Err(ClearRefusal::Protected) => Err("the building is protected"),
            Err(ClearRefusal::NeededByLine) => {
                Err("a line needs this stop: give it others or delete it first")
            }
            Err(ClearRefusal::InsufficientFunds) => Err("insufficient funds"),
            Err(ClearRefusal::RequiredFrontage) => Err("road is required frontage"),
            Err(ClearRefusal::Survey(refusal)) => Err(survey_refusal(&refusal)),
        },
    }
}

/// From stop signs to signals and back.
fn switch_signal(city: &mut City, cell: usize) -> Result<(), &'static str> {
    let network = city.network();
    let junction = network.junction_at(cell);
    let junction = junction.filter(|_| controllable(network, cell).is_ok());
    let junction = junction.ok_or("pick an intersection of three or more roads")?;
    let next = match city.junctions().control(network, junction) {
        Control::Signal => Control::Stop,
        Control::Stop => Control::Signal,
        // It cost money, so it does not go by accident.
        Control::Roundabout => return Err("remove the roundabout first"),
    };
    city.set_junction_control(cell, next)
        .map_err(signal_refusal)
}

/// Builds a roundabout or removes it. Returns whether there is one now.
fn switch_roundabout(city: &mut City, cell: usize) -> Result<bool, &'static str> {
    city.toggle_roundabout(cell)
        .map_err(|refusal| match refusal {
            ControlRefusal::NoJunction | ControlRefusal::TooFewStreets => {
                "pick an intersection of three or more roads"
            }
            ControlRefusal::InsufficientFunds => "insufficient funds",
        })
}

/// Builds a toll point or removes it. Returns whether there is one now.
fn switch_toll(city: &mut City, cell: usize) -> Result<bool, &'static str> {
    city.toggle_toll_point(cell)
        .map_err(|refusal| match refusal {
            TollRefusal::NoRoad => "toll points go on roads",
            TollRefusal::InsufficientFunds => "insufficient funds",
        })
}

/// From one cell to another, first along the row and then along the column.
pub fn path(width: usize, from: usize, to: usize) -> Vec<usize> {
    let [from, to] = [from, to].map(|cell| (cell % width, cell / width));
    let along = |from: usize, to: usize| {
        let steps = 0..=from.abs_diff(to);
        steps.map(move |step| if from < to { from + step } else { from - step })
    };
    let row = along(from.0, to.0).map(|x| from.1 * width + x);
    let column = along(from.1, to.1).skip(1).map(|y| y * width + to.0);
    row.chain(column).collect()
}

/// Builds a road, and returns why that failed.
pub fn build_road(city: &mut City, kind: RoadKind, cells: &[usize]) -> Result<(), &'static str> {
    let width = city.world.terrain().grid.width;
    let cells = cells.iter();
    let cells: Vec<_> = cells
        .map(|cell| ((cell % width) as f64, (cell / width) as f64))
        .collect();
    match city.build_road(&cells, kind) {
        Ok(_) => Ok(()),
        Err(BuildRoadRefusal::Occupied) => Err("cell occupied"),
        Err(BuildRoadRefusal::Survey(refusal)) => Err(survey_refusal(&refusal)),
        Err(BuildRoadRefusal::Road(refusal)) => Err(match refusal {
            RoadRefusal::EmptyPath => "empty path",
            RoadRefusal::RepeatedCell => "duplicate cell in path",
            RoadRefusal::Unbuildable => "unbuildable terrain",
            RoadRefusal::AlreadyThere => "road already exists",
            RoadRefusal::InsufficientFunds { .. } => "insufficient funds",
            RoadRefusal::AppropriationExceeded { .. } => {
                "monthly road appropriation exceeded (see Budget)"
            }
        }),
    }
}

/// The cells between two corners that a tool for areas changes, and how many others there
/// are. `None` for other tools.
pub fn dragged(city: &City, tool: Tool, corners: [usize; 2]) -> Option<(Vec<usize>, usize)> {
    let is_new: Box<dyn Fn(&usize) -> bool> = match tool {
        Tool::Zone(kind) => Box::new(move |&cell| {
            city.zones().cells()[cell] != Some(kind) && city.can_be_zoned(cell, kind)
        }),
        Tool::Area => {
            let own = city.areas().at(corners[0]);
            Box::new(move |&cell| own.is_none() || city.areas().at(cell) != own)
        }
        _ => return None,
    };
    let width = city.world.terrain().grid.width;
    let [a, b] = corners.map(|cell| (cell % width, cell / width));
    let between = |a: usize, b: usize| -> RangeInclusive<usize> { a.min(b)..=a.max(b) };
    let rows = between(a.1, b.1);
    let cells = rows.flat_map(|y| between(a.0, b.0).map(move |x| y * width + x));
    let (cells, others): (Vec<_>, Vec<_>) = cells.partition(is_new);
    Some((cells, others.len()))
}

/// The cells between two corners that a zone would go on, and how many others there are.
pub fn zone_area(city: &City, kind: Zoning, corners: [usize; 2]) -> (Vec<usize>, usize) {
    dragged(city, Tool::Zone(kind), corners).unwrap_or_default()
}

/// Adds land to the area where the player starts, or makes a new one.
fn draw_area(city: &mut City, corners: [usize; 2]) -> Result<String, &'static str> {
    let own = city.areas().at(corners[0]);
    let (cells, _) = dragged(city, Tool::Area, corners).unwrap_or_default();
    let number = city.draw_area(own, &cells).map_err(area::refusal)?;
    Ok(area::drawn(city, number))
}

/// Zones what it can between two corners. Returns how many cells it did, and how many not.
pub fn paint_area(
    city: &mut City,
    kind: Zoning,
    corners: [usize; 2],
) -> Result<[usize; 2], &'static str> {
    let width = city.world.terrain().grid.width;
    let (cells, skipped) = zone_area(city, kind, corners);
    let places: Vec<_> = cells
        .iter()
        .map(|cell| ((cell % width) as f64, (cell / width) as f64))
        .collect();
    let painted = match city.paint_zone(&places, kind) {
        Ok(painted) => painted,
        Err(SurveyRefusal::ProtectedParcel) => 0,
        Err(refusal) => return Err(survey_refusal(&refusal)),
    };
    Ok([painted, skipped + cells.len() - painted])
}

/// Uses a tool from one cell to another, or on the last one if it takes only one. Returns
/// what to tell the player: that it worked, or why not. Nothing if they only look.
pub fn drag(city: &mut City, spec: &ToolSpec, cells: [usize; 2]) -> Result<String, &'static str> {
    if let Some(reason) = lock(city, spec.tool) {
        return Err(reason);
    }
    match spec.tool {
        Tool::Road(kind) => {
            let width = city.world.terrain().grid.width;
            let path = path(width, cells[0], cells[1]);
            build_road(city, kind, &path)?;
            Ok(format!("Built {} road cells.", path.len()))
        }
        Tool::Zone(kind) => {
            let [painted, skipped] = paint_area(city, kind, cells)?;
            if painted == 0 {
                return Err(NOTHING_ZONED);
            }
            Ok(format!("Zoned {painted} cells. Skipped {skipped}."))
        }
        Tool::Area => draw_area(city, cells),
        Tool::Inspect => Ok(String::new()),
        Tool::Toll => switch_toll(city, cells[1]).map(|it| switched(spec, it)),
        Tool::Roundabout => switch_roundabout(city, cells[1]).map(|it| switched(spec, it)),
        tool => {
            apply(city, tool, cells[1])?;
            Ok(format!("{} placed.", spec.label))
        }
    }
}

fn switched(spec: &ToolSpec, is_there: bool) -> String {
    let what = if is_there { "placed" } else { "removed" };
    format!("{} {what}.", spec.label)
}

fn survey_refusal(refusal: &SurveyRefusal) -> &'static str {
    match refusal {
        SurveyRefusal::ProtectedParcel => PROTECTED,
        // Where the game throws.
        SurveyRefusal::Invalid(_) => "the parcels there cannot be made",
    }
}

fn utility_refusal(refusal: PlaceUtilityRefusal) -> &'static str {
    match refusal {
        PlaceUtilityRefusal::Zoned => "clear the zone first",
        PlaceUtilityRefusal::NoNamesLeft => "utility ID space exhausted",
        PlaceUtilityRefusal::Unbuildable => "unbuildable terrain",
        PlaceUtilityRefusal::OnRoad => "road occupies cell",
        PlaceUtilityRefusal::Occupied | PlaceUtilityRefusal::Taken => "cell occupied",
        PlaceUtilityRefusal::NoRoadBeside => "road access required",
        PlaceUtilityRefusal::InsufficientFunds => "insufficient funds",
    }
}

fn place_refusal(refusal: PlaceRefusal, no_names_left: &'static str) -> &'static str {
    match refusal {
        PlaceRefusal::NoNamesLeft => no_names_left,
        PlaceRefusal::Unbuildable => "unbuildable terrain",
        PlaceRefusal::OnRoad => "road occupies cell",
        PlaceRefusal::Occupied => "cell occupied",
        PlaceRefusal::NoRoadBeside => "road access required",
        PlaceRefusal::InsufficientFunds => "insufficient funds",
        PlaceRefusal::OnlyOne => "the city has one already",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestone_unlocks_tool_without_changing_simulation_truth() {
        let mut city = City::living().ok().unwrap();
        let stadium = TOOLS.iter().find(|it| it.tool == Tool::Stadium).unwrap();
        let area = TOOLS.iter().find(|it| it.tool == Tool::Area).unwrap();
        assert_eq!(lock(&city, stadium.tool), None, "all tools by default");
        city.grow_step_by_step(true);
        let before = city.treasury.balance();
        for tool in [stadium, area] {
            assert_eq!(drag(&mut city, tool, [0, 0]).err(), lock(&city, tool.tool));
            assert!(lock(&city, tool.tool).is_some());
        }
        assert_eq!(city.treasury.balance(), before);
        assert_eq!(lock(&city, Tool::Zone(Zoning::Residential)), None);
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["goals"]["reached"] = serde_json::json!([{ "goal": "village", "tick": 1 }]);
        let mut village = City::load(save.to_string().as_bytes()).unwrap();
        assert_eq!(lock(&village, area.tool), None);
        assert!(lock(&village, stadium.tool).is_some());
        assert!(drag(&mut village, area, [0, 0]).is_ok());
    }

    #[test]
    fn each_tool_has_its_own_name_and_key() {
        let mut names = std::collections::BTreeSet::new();
        // These turn the map.
        let mut keys = std::collections::BTreeSet::from(['Q', 'E']);
        for tool in &TOOLS {
            assert!(names.insert(tool.id), "{} is there twice", tool.id);
            assert!(keys.insert(tool.key), "{} needs another key", tool.id);
        }
    }

    #[test]
    fn a_path_goes_along_the_row_first() {
        // Cells of a map that is ten wide: from (1, 2) to (3, 0) and back.
        assert_eq!(path(10, 21, 3), [21, 22, 23, 13, 3]);
        assert_eq!(path(10, 3, 21), [3, 2, 1, 11, 21]);
        assert_eq!(path(10, 5, 5), [5]);
    }

    #[test]
    fn a_roundabout_goes_on_an_intersection_and_signals_do_not_replace_it() {
        let mut city = City::living().ok().unwrap();
        let find = |id| TOOLS.iter().find(|it| it.id == id).unwrap();
        let (tool, signal) = (find("roundabout"), find("traffic-signal"));
        let has_junction = |cell: &usize| city.junction(*cell).is_some();
        let mut cells = 0..city.roads().cells().len();
        let at = cells.clone().find(has_junction).unwrap();
        let free = cells
            .find(|&it| city.roads().cells()[it].is_none())
            .unwrap();
        let mut click = |tool, cell| drag(&mut city, tool, [cell, cell]);
        let refused = Err("pick an intersection of three or more roads");
        assert_eq!(click(tool, free), refused);
        assert_eq!(click(tool, at).unwrap(), "Roundabout placed.");
        assert_eq!(click(signal, at), Err("remove the roundabout first"));
        assert_eq!(click(tool, at).unwrap(), "Roundabout removed.");
        assert!(click(signal, at).is_ok());
        assert_eq!(click(tool, at).unwrap(), "Roundabout placed.");
        let cash = city.treasury.balance();
        assert!(drag(&mut city, tool, [at, at]).is_ok());
        city.treasury.try_debit(cash - 1.0, "Test".into()).unwrap();
        assert_eq!(drag(&mut city, tool, [at, at]), Err("insufficient funds"));
    }

    #[test]
    fn a_toll_point_goes_on_a_road_and_away_again() {
        let mut city = City::living().ok().unwrap();
        let toll = TOOLS.iter().find(|it| it.id == "toll-point").unwrap();
        let has_road = |cell: &usize| city.roads().cells()[*cell].is_some();
        let cells = 0..city.roads().cells().len();
        let road = cells.clone().find(has_road).unwrap();
        let free = cells.clone().find(|it| !has_road(it)).unwrap();
        let funds = city.treasury.balance();
        let mut click = |cell| drag(&mut city, toll, [cell, cell]);
        assert_eq!(click(free), Err("toll points go on roads"));
        assert_eq!(click(road).unwrap(), "Toll point placed.");
        assert_eq!(click(road).unwrap(), "Toll point removed.");
        assert_eq!(click(road).unwrap(), "Toll point placed.");
        // Only new points cost something.
        let price = prism_city::tolls::TOLL_POINT_COST;
        assert_eq!(city.treasury.balance(), funds - 2.0 * price);
        assert!(city.tolls().is_at(road));
    }
}
