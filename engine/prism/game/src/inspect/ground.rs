//! Roads and open land.

use prism_city::city::sights::Heat;
use prism_city::city::{City, watershed_name};
use prism_city::levels::Reason;
use prism_city::lines::line_capacity;
use prism_city::obstructions::Severity;
use prism_city::roads::RoadKind;
use prism_city::signals::Control;
use prism_domain::compat::city_save::SavedSignalTiming;
use prism_domain::parking::CurbRule;
use prism_domain::world::types::Biome;
use prism_world::climate::Season;
use prism_world::green::Barrier;
use prism_world::soil::SoilClass;
use prism_world::survey::{DigLimit, OutletKind};

use super::Inspection;
use crate::alerts::toll as toll_text;
use crate::numbers::{fixed, plain, whole};
use crate::panels::rows::{capitalized, percent};

/// Links between green patches that show by name.
const MOST_LINKS: usize = 3;

pub fn position(city: &City, cell: usize) -> String {
    let width = city.world.terrain().grid.width;
    format!("({}, {})", cell % width, cell / width)
}

/// How dirty the ground is, if it is.
pub fn dirt(city: &City, cell: usize) -> Option<String> {
    let dirt = city.soil().at(cell);
    (dirt > 0.0).then(|| {
        format!(
            "Dirty ground: {} of the worst. Sewage soaked into it. It harms health, and water from here is hard to clean.",
            percent(dirt)
        )
    })
}

/// What the power line along a street carries.
fn power_line(city: &City, cell: usize, road: RoadKind) -> String {
    let used = &city.power_lines().used;
    let used = used.binary_search_by_key(&cell, |it| it.0);
    let used = used.map_or(0.0, |at| city.power_lines().used[at].1);
    format!(
        "Power line: {} full, room for {} power units",
        percent(used),
        plain(line_capacity(road))
    )
}

pub fn road(city: &City, cell: usize, road: RoadKind) -> Inspection {
    let mut lines = Vec::new();
    if city.is_bridge(cell) {
        lines.push("Bridge over water".to_owned());
    }
    if let Some(capacity) = city.economy().gateway_capacity(cell) {
        let capacity = plain(capacity);
        lines.push(format!(
            "Outside road connection: regional freight gateway · Import capacity {capacity} · Export capacity {capacity}"
        ));
    }
    let flow = city.flow(cell);
    lines.extend([
        format!("Capacity: {} weighted vehicles/min", plain(road.capacity())),
        format!(
            "Free-flow speed: {} cells/s",
            fixed(road.cells_per_second(), 1)
        ),
        format!("Traffic volume: {}", fixed(flow.weighted_vehicles, 1)),
        format!("Congestion: {}%", whole(flow.congestion * 100.0)),
        format!("Average speed: {} cells/s", fixed(flow.cells_per_second, 2)),
    ]);
    lines.extend(known_traffic(city, cell));
    lines.push(power_line(city, cell, road));
    match city.resurfacing(cell) {
        Some(pavement) => lines.extend([
            format!(
                "Pavement condition: {}% on the weakest linked segment",
                fixed(pavement.condition * 100.0, 1)
            ),
            format!(
                "Road maintenance: {} of {} connected links worn",
                pavement.worn_segments, pavement.linked_segments
            ),
        ]),
        None => lines.push("Road maintenance: no connected links".to_owned()),
    }
    lines.extend(junction(city, cell));
    Inspection {
        kind: "road",
        title: format!("{} road", capitalized(road.name())),
        lines,
    }
}

/// What drivers know of each other here, and why.
fn known_traffic(city: &City, cell: usize) -> Option<String> {
    let junction = city.network().junction_at(cell)?;
    let known = match city.levels().reason(junction, city.areas().at(cell)) {
        Reason::SmallCity => "where each car will be, because the city is small",
        Reason::Watched => "where each car will be, because the area is watched closely",
        Reason::LargeCity => "how full streets are now, because the city is large",
        Reason::TooMuch => {
            "how full streets are now, because all watched areas together have too many junctions"
        }
    };
    Some(format!("Drivers know {known}"))
}

/// Lights, kerbs and crashes.
fn junction(city: &City, cell: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let junction = city.junction(cell);
    let is_signal = junction.is_some_and(|it| it.control == Control::Signal);
    if let Some(junction) = junction {
        let control = match junction.control {
            Control::Signal => "traffic signals (Traffic signal tool toggles)",
            Control::Stop => "all-way stop (Traffic signal tool toggles)",
            Control::Roundabout => "roundabout (Roundabout tool removes it)",
        };
        lines.push(format!("Intersection: {control}"));
        if junction.is_crossed {
            lines.push("Crossing priority active. Private cars yield.".to_owned());
        }
    }
    lines.extend(toll_here(city, cell));
    if let Some(rule) = city.curb_rule(cell) {
        let rule = match rule {
            CurbRule::None => "free",
            CurbRule::Metered => "metered",
            CurbRule::Loading => "freight loading only",
            CurbRule::Permit => "permit",
            CurbRule::NoParking => "no parking",
            CurbRule::TimeLimited => "time-limited",
        };
        lines.push(format!("Curb parking: {rule} on this segment"));
    }
    if is_signal {
        let timing: SavedSignalTiming = city.junctions().timing(cell).into();
        lines.push(format!(
            "Signal cycle: {} ticks (H through {} · H left {} · V through {} · V left {} · offset {})",
            timing.cycle_ticks,
            timing.horizontal_through_ticks,
            timing.horizontal_left_ticks,
            timing.vertical_through_ticks,
            timing.vertical_left_ticks,
            timing.phase_offset_ticks
        ));
    }
    let width = city.world.terrain().grid.width;
    let mut crashes = city.crash_markers().into_iter();
    if let Some(crash) = crashes.find(|it| it.y * width + it.x == cell) {
        let effect = if crash.severity == Severity::Severe {
            "road closed"
        } else {
            "lanes blocked"
        };
        lines.push(format!("Crash scene: {}, {effect}", crash.severity.name()));
    }
    let mut trees = city.fallen_trees().into_iter();
    if let Some(tree) = trees.find(|it| it.cell == cell) {
        lines.push(format!(
            "Road closed by a fallen tree until tick {}",
            tree.end_tick
        ));
    }
    if city.rubble().contains(&cell) {
        lines.push("Road closed by rubble until crews clear it".to_owned());
    }
    let march = city.march_street().filter(|it| it.contains(&cell));
    if let Some(march) = march.and_then(|_| city.protests().march()) {
        lines.push(format!(
            "Road closed by people who march until tick {}",
            march.until
        ));
    }
    lines
}

pub fn land(city: &City, cell: usize) -> Inspection {
    let terrain = city.world.terrain();
    let is_buildable = terrain.buildable[cell] == 1;
    let mut lines = vec![
        format!("Elevation: {} m", fixed(terrain.elevation[cell], 3)),
        format!("Slope: {}%", fixed(terrain.slope[cell] * 100.0, 1)),
        format!("Buildable: {}", if is_buildable { "yes" } else { "no" }),
    ];
    lines.extend(geology(city, cell));
    lines.extend(watershed(city, cell));
    lines.extend(heat(&city.heat(cell)));
    lines.extend(green_cover(city, cell));
    lines.extend(dirt(city, cell));
    let title = match city.biome(cell) {
        Biome::Grass => "Grass",
        Biome::Forest => "Forest",
        Biome::Rock => "Rock",
        Biome::Water => "Water",
    };
    Inspection {
        kind: "terrain",
        title: title.to_owned(),
        lines,
    }
}

fn geology(city: &City, cell: usize) -> Vec<String> {
    let terrain = city.world.terrain();
    let Some(survey) = city.world.ground_survey(cell) else {
        return vec!["Geological survey unavailable.".to_owned()];
    };
    let soil = SoilClass::from_code(terrain.soil[cell]).map_or("", SoilClass::name);
    let mut lines = vec![
        format!("Ground material: {soil}"),
        format!("In-place upper stratum: {} m³", fixed(survey.volume_m3, 1)),
        format!(
            "Dry excavation envelope: {} m³ to {} m",
            fixed(survey.dry_cut_volume_m3, 1),
            fixed(survey.dry_cut_depth, 3)
        ),
        format!(
            "Groundwater: {} m · Bedrock: {} m below surface",
            fixed(terrain.groundwater_depth[cell], 3),
            fixed(terrain.bedrock_depth[cell], 3)
        ),
    ];
    lines.extend(survey.limits.iter().map(|limit| {
        match limit {
            DigLimit::Water => "permanent water prevents a dry cut",
            DigLimit::Groundwater => "groundwater limits dry excavation",
            DigLimit::Bedrock => "bedrock limits the upper material stratum",
            DigLimit::Contamination => "contamination requires separate material handling",
        }
        .to_owned()
    }));
    lines.push(
        "Survey quantities are in place, not proven reserves or extraction permission.".to_owned(),
    );
    lines
}

fn watershed(city: &City, cell: usize) -> Vec<String> {
    let Some(survey) = city.world.watershed_survey(cell) else {
        return vec!["Watershed survey unavailable: drainage topology is inconsistent.".to_owned()];
    };
    let outlet = match survey.outlet_kind {
        OutletKind::MapEdge => "map edge",
        OutletKind::Internal => "internal",
        OutletKind::Lake => "lake",
        OutletKind::River => "river",
        OutletKind::Coast => "coast",
    };
    let next = survey.next.map_or_else(
        || "At outlet".to_owned(),
        |next| format!("Next cell: {}", position(city, next)),
    );
    vec![
        format!("Watershed: {}", watershed_name(survey.watershed)),
        format!(
            "Upstream contribution: {} m² · Basin: {} m²",
            fixed(survey.contributing_area_m2, 0),
            fixed(survey.basin_area_m2, 0)
        ),
        format!(
            "Drainage outlet: {} · {outlet}",
            position(city, survey.outlet)
        ),
        format!(
            "Downstream route: {} m · {next}",
            fixed(survey.downstream_meters, 1)
        ),
        format!(
            "Basin channels: {} reaches · {} m",
            survey.channels,
            fixed(survey.channel_meters, 1)
        ),
    ]
}

pub fn season_name(season: Season) -> &'static str {
    match season {
        Season::Winter => "winter",
        Season::Spring => "spring",
        Season::Summer => "summer",
        Season::Autumn => "autumn",
    }
}

pub fn heat(heat: &Heat) -> [String; 2] {
    let season = season_name(heat.weather.season);
    let local = heat.local;
    let sign = if local.cover_offset >= 0.0 { "+" } else { "" };
    [
        format!(
            "Season: {season} · Regional air: {} °C · Surface wetness: {}%",
            fixed(heat.weather.reference_temperature, 1),
            whole(heat.wetness * 100.0)
        ),
        format!(
            "Local air: {} °C · Land cover: {sign}{} °C · Developed: {}%",
            fixed(local.air_temperature, 1),
            fixed(local.cover_offset, 1),
            whole(local.developed_fraction * 100.0)
        ),
    ]
}

fn green_cover(city: &City, cell: usize) -> [String; 3] {
    let green = city.green_corridor(cell);
    let links = &green.reconnections;
    let shown = links.iter().take(MOST_LINKS);
    let shown: Vec<_> = shown.map(|link| position(city, link.cell)).collect();
    let roads = links.iter().filter(|it| it.barrier == Barrier::Road);
    let roads = roads.count();
    let patches = if green.patches == 1 {
        "patch"
    } else {
        "patches"
    };
    [
        format!(
            "Green cover: {} of {} local tiles · {} {patches} · largest: {} tiles",
            green.green_cells, green.sampled_cells, green.patches, green.largest_patch
        ),
        if green.selected_patch > 0 {
            format!(
                "Selected green patch: {} connected tiles in this neighborhood",
                green.selected_patch
            )
        } else {
            "Selected tile is outside green cover".to_owned()
        },
        if links.is_empty() {
            "No single-tile road or building link within this neighborhood".to_owned()
        } else {
            format!(
                "Possible single-tile links: {} ({roads} road, {} building) · {}{}",
                links.len(),
                links.len() - roads,
                shown.join(", "),
                if links.len() > MOST_LINKS {
                    ", …"
                } else {
                    ""
                }
            )
        },
    ]
}

/// What cars pay here now. Directions can differ.
fn toll_here(city: &City, cell: usize) -> Option<String> {
    let [least, most] = city.toll_at(cell)?;
    let price = if least == most {
        toll_text(least)
    } else {
        format!(
            "{} to {}, depending on the direction,",
            toll_text(least),
            toll_text(most)
        )
    };
    let now = if city.tolls().follows_traffic() {
        " with the traffic of now"
    } else {
        ""
    };
    Some(format!(
        "Toll point: each traveler in a car pays {price}{now} (Toll point tool removes it)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_an_intersection_works() {
        let mut city = City::living().ok().unwrap();
        let at = (0..).find(|&it| city.junction(it).is_some()).unwrap();
        for (control, text) in [
            (Control::Stop, "all-way stop (Traffic signal tool toggles)"),
            (
                Control::Signal,
                "traffic signals (Traffic signal tool toggles)",
            ),
            (
                Control::Roundabout,
                "roundabout (Roundabout tool removes it)",
            ),
        ] {
            city.set_junction_control(at, control).unwrap();
            assert_eq!(junction(&city, at)[0], format!("Intersection: {text}"));
        }
    }
}
