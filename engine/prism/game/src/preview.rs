//! What a tool would do and cost, before players use it.
//!
//! The tool is tried on a copy of the city, so the answer is what then happens, and no rule is
//! written twice. The city itself stays as it is.

use prism_city::city::City;
use prism_city::signals::Control;
use prism_city::zones::{ZoneKind, Zoning};

use crate::inspect::firm_moves;
use crate::numbers::whole;
use crate::panels::rows::money;
use crate::tools::{self, Tool, ToolSpec};

/// More than any edit costs, and little enough that prices stay exact.
const PLENTY: f64 = 1e9;

/// What would come of using a tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    /// For players.
    pub text: String,
    pub is_possible: bool,
    /// What the city would pay, or what it lacks the money for. Zero if something else is in
    /// the way.
    pub cost: f64,
}

/// Tries a tool like [`tools::drag`]. `None` if it only looks.
pub fn of(city: &City, spec: &ToolSpec, cells: [usize; 2]) -> Option<Preview> {
    if matches!(spec.tool, Tool::Inspect) {
        return None;
    }
    let refusal = match attempt(city.clone(), spec, cells) {
        Ok((after, cost)) => {
            let price = if cost > 0.0 {
                money(cost)
            } else {
                "free".to_owned()
            };
            return Some(Preview {
                text: format!("{}: {price}", what(city, &after, spec, cells)),
                is_possible: true,
                cost,
            });
        }
        Err(refusal) => sentence(refusal),
    };
    // Perhaps only the money is missing.
    let mut rich = city.clone();
    rich.treasury.credit(PLENTY, "Preview".to_owned());
    let (text, cost) = match attempt(rich, spec, cells) {
        Ok((_, cost)) => {
            let [costs, funds] = [cost, city.treasury.balance()].map(money);
            let text = format!("{refusal}: it costs {costs}, and the city has {funds}");
            (text, cost)
        }
        Err(_) => (refusal, 0.0),
    };
    Some(Preview {
        text,
        is_possible: false,
        cost,
    })
}

/// The copy after the edit, and what it paid.
fn attempt(
    mut copy: City,
    spec: &ToolSpec,
    cells: [usize; 2],
) -> Result<(City, f64), &'static str> {
    let funds = copy.treasury.balance();
    tools::drag(&mut copy, spec, cells)?;
    let cost = funds - copy.treasury.balance();
    Ok((copy, cost))
}

/// Names what is there after the edit and was not before, or the other way round.
fn what(before: &City, after: &City, spec: &ToolSpec, cells: [usize; 2]) -> String {
    let [cells_start, at] = cells;
    let label = spec.label;
    let control = |city: &City| city.junction(at).map(|it| it.control);
    match spec.tool {
        Tool::Road(_) => {
            let width = before.world.terrain().grid.width;
            let path = tools::path(width, cells[0], at);
            let bridges = path.iter().filter(|&&it| after.is_bridge(it)).count();
            match bridges {
                0 => format!("{label}, {}", counted(path.len())),
                _ => format!("{label}, {}, {bridges} on a bridge", counted(path.len())),
            }
        }
        Tool::Zone(kind) => {
            let (new, skipped) = tools::zone_area(before, kind, cells);
            match skipped {
                0 => format!("{label}, {}", counted(new.len())),
                _ => format!("{label}, {}, {skipped} skipped", counted(new.len())),
            }
        }
        Tool::Area => {
            let cells = tools::dragged(before, spec.tool, cells).map_or(0, |it| it.0.len());
            match before.areas().at(cells_start) {
                Some(number) => format!("{} more for policy area {number}", counted(cells)),
                None => format!("New policy area, {}", counted(cells)),
            }
        }
        Tool::Toll if !after.tolls().is_at(at) => "Remove toll point".to_owned(),
        Tool::Roundabout if control(after) != Some(Control::Roundabout) => {
            "Remove roundabout".to_owned()
        }
        Tool::Signal if control(after) != Some(Control::Signal) => {
            "Stop signs instead of traffic signal".to_owned()
        }
        Tool::StadiumCommissioned(duration) => {
            format!("Stadium, opens after {duration} ticks of commissioning")
        }
        Tool::Stadium => {
            let price = after.stadium().map_or(0, |it| it.price());
            let people = after.match_forecast(price).unwrap_or(0.0);
            format!("{label}, about {} people would come now", whole(people))
        }
        Tool::College => {
            let college = after.training().college();
            let people = college.and_then(|it| after.student_forecast(it.course, it.places));
            let people = whole(people.unwrap_or(0.0));
            format!("{label}, about {people} workers would come now")
        }
        Tool::Library => {
            let people = whole(after.library_demand(at).unwrap_or(0.0));
            format!("{label}, about {people} people would come now")
        }
        Tool::Shelter => {
            let beds = after.shelters().at(at).unwrap_or(0);
            format!("{label}, {beds} beds")
        }
        Tool::Cemetery(kind) => match kind.definition().graves {
            Some(graves) => format!("{label}, {graves} graves"),
            None => label.to_owned(),
        },
        Tool::HeatPlant => {
            let heat = whole(prism_city::heating::CAPACITY);
            format!("{label}, up to {heat} units of heat")
        }
        Tool::Bulldoze => {
            let price = before.compensation(at).unwrap_or_default();
            let parts = [(price.worth, "the owner"), (price.moving, "moving")];
            let parts = parts.into_iter().filter(|it| it.0 > 0.0);
            let parts = parts.map(|(amount, what)| format!(", {} for {what}", money(amount)));
            let parts: String = parts.collect();
            let firm = firm_moves::in_short(before, at)
                .filter(|_| !after.buildings().on_lots().contains_key(&at));
            let firm = firm.map_or_else(String::new, |it| format!(", {it}"));
            format!("Remove {}{firm}{parts}", removed(before, after, at))
        }
        _ => label.to_owned(),
    }
}

fn counted(cells: usize) -> String {
    match cells {
        1 => "1 cell".to_owned(),
        _ => format!("{cells} cells"),
    }
}

/// What a cell had before and has no more.
fn removed(before: &City, after: &City, cell: usize) -> String {
    let use_of = |kind: ZoneKind| match kind {
        ZoneKind::Residential => "residential",
        ZoneKind::Commercial => "commercial",
        ZoneKind::Industrial => "industrial",
    };
    let building = |city: &City| {
        let building = city.buildings().on_lots().get(&cell);
        building.map(|it| it.definition)
    };
    let [road, still_road] = [before, after].map(|it| it.roads().cells()[cell].is_some());
    if road && !still_road {
        return "road".to_owned();
    }
    if let (Some(kind), None) = (building(before), building(after)) {
        return match kind.is_mixed() {
            true => "building with homes and shops".to_owned(),
            false => format!("{} building", use_of(kind.zone)),
        };
    }
    if before.transit().stop_at(cell) != after.transit().stop_at(cell) {
        return "transit stop".to_owned();
    }
    if let (Some(kind), None) = (before.parks().at(cell), after.parks().at(cell)) {
        return kind.definition().label.to_lowercase();
    }
    if let (Some(hotel), None) = (before.hotels().at(cell), after.hotels().at(cell)) {
        return hotel.kind.definition().label.to_lowercase();
    }
    if after.stadium() != before.stadium() {
        return "stadium".to_owned();
    }
    if after.training().college() != before.training().college() {
        return "college".to_owned();
    }
    if after.libraries().at(cell).is_none() && before.libraries().at(cell).is_some() {
        return "library".to_owned();
    }
    if after.shelters().at(cell).is_none() && before.shelters().at(cell).is_some() {
        return "shelter".to_owned();
    }
    if let (Some(it), None) = (before.funerals().at(cell), after.funerals().at(cell)) {
        return it.kind.definition().label.to_lowercase();
    }
    if before.heating().is_at(cell) && !after.heating().is_at(cell) {
        return "heating plant".to_owned();
    }
    match before.zones().cells()[cell] {
        Some(Zoning::Apartments) => "apartment zone".to_owned(),
        Some(Zoning::Mixed) => "mixed-use zone".to_owned(),
        Some(zoning) => format!("{} zone", use_of(zoning.kind())),
        None => "what is here".to_owned(),
    }
}

/// With a capital letter.
fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|it| it.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{self, TOOLS};

    fn spec(id: &str) -> &'static ToolSpec {
        TOOLS.iter().find(|it| it.id == id).unwrap()
    }

    fn save(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    /// What players read for one cell.
    fn text(city: &City, id: &str, cell: usize) -> String {
        of(city, spec(id), [cell, cell]).unwrap().text
    }

    /// The first cell where a tool works.
    fn place(city: &City, id: &str) -> usize {
        let mut cells = 0..city.roads().cells().len();
        let works = |cell: &usize| of(city, spec(id), [*cell; 2]).is_some_and(|it| it.is_possible);
        cells.find(works).unwrap()
    }

    #[test]
    fn every_tool_does_what_the_preview_said() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..30 {
            city.step().unwrap();
        }
        let width = city.world.terrain().grid.width;
        let cells = city.roads().cells().len();
        let mut done = 0;
        for (at, spec) in (0..cells - width - 1).step_by(61).zip(TOOLS.iter().cycle()) {
            let area = [at, at + width + 1];
            let before = save(&city);
            let Some(preview) = of(&city, spec, area) else {
                assert_eq!(spec.id, "inspect");
                continue;
            };
            assert_eq!(save(&city), before, "{} changed the city", spec.id);
            let funds = city.treasury.balance();
            let result = tools::drag(&mut city, spec, area);
            assert_eq!(
                result.is_ok(),
                preview.is_possible,
                "{result:?} {preview:?}"
            );
            if result.is_ok() {
                assert_eq!(funds - city.treasury.balance(), preview.cost, "{preview:?}");
                done += 1;
            }
        }
        assert!(done > 10, "only {done}");
    }

    #[test]
    fn players_read_the_price_or_what_is_in_the_way() {
        let city = City::living().ok().unwrap();
        let park = place(&city, "park-pocket");
        let price = prism_city::parks::ParkKind::PocketPark.definition();
        let price = money(price.construction_cost);
        assert_eq!(
            text(&city, "park-pocket", park),
            format!("Pocket park: {price}")
        );
        let road = (0..)
            .find(|&it| city.roads().cells()[it].is_some())
            .unwrap();
        assert_eq!(text(&city, "park-pocket", road), "Road occupies cell");
        assert_eq!(of(&city, spec("inspect"), [road, road]), None);
    }

    #[test]
    fn a_road_across_the_river_says_that_it_has_a_bridge() {
        let mut city = City::mountain_valley().ok().unwrap();
        let width = city.world.terrain().grid.width;
        let column = 60;
        let wet: Vec<_> = (0..city.world.terrain().grid.height)
            .map(|y| y * width + column)
            .filter(|&it| city.world.is_water(it))
            .collect();
        let ends = [wet[0] - width, wet[wet.len() - 1] + width];
        let cells = tools::path(width, ends[0], ends[1]).len();
        let preview = of(&city, spec("road-local"), ends).unwrap();
        assert!(preview.is_possible);
        assert!(preview.cost >= 400.0 * wet.len() as f64);
        let start = format!("Local road, {cells} cells, {} on a bridge: $", wet.len());
        assert!(preview.text.starts_with(&start), "{}", preview.text);
        tools::drag(&mut city, spec("road-local"), ends).unwrap();
        let lines = crate::inspect::cell(&city, wet[0]).lines;
        assert!(lines.contains(&"Bridge over water".to_owned()));
        // Nothing else can stand on water.
        let mut others = 0..city.world.terrain().grid.len();
        let other = others.find(|&it| city.world.is_water(it) && !city.is_bridge(it));
        let other = other.unwrap();
        assert_eq!(text(&city, "power", other), "Unbuildable terrain");
        let (cells, _) = tools::zone_area(&city, Zoning::Residential, [other, other]);
        assert!(cells.is_empty());
    }

    #[test]
    fn a_price_beyond_the_means_is_told_too() {
        let mut city = City::living().ok().unwrap();
        let at = place(&city, "service-hospital");
        let price = of(&city, spec("service-hospital"), [at, at]).unwrap().cost;
        assert!(price > 0.0);
        let funds = city.treasury.balance();
        city.treasury.try_debit(funds - 7.0, "Test".into()).unwrap();
        let preview = of(&city, spec("service-hospital"), [at, at]).unwrap();
        let costs = money(price);
        assert!(!preview.is_possible);
        assert_eq!(preview.cost, price);
        assert_eq!(
            preview.text,
            format!("Insufficient funds: it costs {costs}, and the city has $7")
        );
        assert_eq!(city.treasury.balance(), 7.0);
    }

    #[test]
    fn areas_and_what_would_go_are_named() {
        let mut city = City::living().ok().unwrap();
        let width = city.world.terrain().grid.width;
        let zone = place(&city, "zone-residential");
        let area = [zone, zone + width];
        let (cells, skipped) = tools::zone_area(&city, Zoning::Residential, area);
        let rest = match skipped {
            0 => String::new(),
            _ => format!(", {skipped} skipped"),
        };
        assert_eq!(
            of(&city, spec("zone-residential"), area).unwrap().text,
            format!("Residential zone, {}{rest}: free", counted(cells.len()))
        );
        let toll = place(&city, "toll-point");
        assert!(text(&city, "toll-point", toll).starts_with("Toll point: $"));
        tools::drag(&mut city, spec("toll-point"), [toll, toll]).unwrap();
        assert_eq!(text(&city, "toll-point", toll), "Remove toll point: free");
        let park = place(&city, "park-pocket");
        tools::drag(&mut city, spec("park-pocket"), [park, park]).unwrap();
        assert_eq!(text(&city, "bulldoze", park), "Remove pocket park: free");
        let home = *city.buildings().on_lots().keys().next().unwrap();
        let price = city.compensation(home).unwrap();
        let shown = format!(
            " building, {} for the owner, {} for moving: {}",
            money(price.worth),
            money(price.moving),
            money(price.total())
        );
        let told = text(&city, "bulldoze", home);
        assert!(told.ends_with(&shown), "{told}");
    }
}
