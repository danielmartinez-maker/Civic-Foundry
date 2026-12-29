//! How many vehicles a service building has.

use prism_city::city::City;
use prism_city::services::{Department, FleetRefusal};

use super::controls::{option, short_dollars};

/// What the vehicles of a department are called.
fn vehicles(department: Department, count: u32) -> String {
    let (one, many) = match department {
        Department::Fire => ("engine", "engines"),
        Department::Police => ("patrol car", "patrol cars"),
        Department::Healthcare => ("ambulance", "ambulances"),
        Department::Garbage => ("truck", "trucks"),
        Department::Education => ("vehicle", "vehicles"),
    };
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Where the player chooses how many vehicles the facility at a cell has.
pub fn size(city: &City, cell: usize) -> String {
    let services = city.services();
    let Some(service) = services.at(cell).map(|at| &services.list()[at]) else {
        return String::new();
    };
    let Some(fleet) = service.definition.fleet else {
        return String::new();
    };
    let department = service.definition.department;
    let now = service.plan().fleet.map_or(0, |fleet| fleet.size);
    let choices: String = service
        .fleet_sizes()
        .map(|count| {
            let plan = service.plan_with(count);
            let price = f64::from(count.saturating_sub(now)) * fleet.cost_per_vehicle;
            let price = if price > 0.0 {
                format!("{} now, ", short_dollars(price))
            } else {
                String::new()
            };
            let label = format!(
                "{}: {price}{} staff, {} each month",
                vehicles(department, count),
                plan.required_staff,
                short_dollars(plan.operating_cost)
            );
            option(&count.to_string(), &label, count == now)
        })
        .collect();
    let effect = match department {
        Department::Fire | Department::Police => {
            "More vehicles take care of more buildings and answer more calls at once."
        }
        Department::Healthcare => {
            "More ambulances bring in more patients at once. They do not make more beds."
        }
        _ => "More trucks collect more waste. They do not make more room for it.",
    };
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="fleet" aria-labelledby="fleet-heading"><h4 id="fleet-heading" tabindex="-1">Vehicles</h4><p id="fleet-detail">{effect} The city gets nothing back for those that it gives away.</p><label class="field-row"><span>Own</span><select data-testid="fleet-size">{choices}</select></label><button type="button" class="plate-btn" data-testid="fleet-set-size" aria-describedby="fleet-detail">Set number of vehicles</button></section>"#
    )
}

/// What the player reads after changing it.
pub fn changed(
    city: &City,
    cell: usize,
    result: Result<(), FleetRefusal>,
) -> Result<String, String> {
    let services = city.services();
    let service = services.at(cell).map(|at| &services.list()[at]);
    match (result, service) {
        (Ok(()), Some(service)) => {
            let plan = service.plan();
            let count = plan.fleet.map_or(0, |fleet| fleet.size);
            Ok(format!(
                "The {} has {} now, with room for {} staff.",
                plan.label.to_lowercase(),
                vehicles(plan.department, count),
                plan.required_staff
            ))
        }
        (Ok(()) | Err(FleetRefusal::NoFacility), _) => Err("There is no such building.".to_owned()),
        (Err(FleetRefusal::NoVehicles), _) => Err("Schools have no vehicles.".to_owned()),
        (Err(FleetRefusal::NoSuchSize), _) => Err("There is no room for so many.".to_owned()),
        (Err(FleetRefusal::OnTheRoad), _) => {
            Err("Some of them are still on a call. Try again when they are back.".to_owned())
        }
        (Err(FleetRefusal::InsufficientFunds), _) => Err("Insufficient funds.".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::services::ServiceKind;

    fn cell_of(city: &City, kind: ServiceKind) -> usize {
        let mut list = city.services().list().iter();
        list.find(|it| it.definition.kind == kind).unwrap().cell
    }

    #[test]
    fn players_see_what_each_size_costs() {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(1e6, "Test".to_owned());
        let cell = cell_of(&city, ServiceKind::FireStation);
        let html = size(&city, cell);
        assert!(
            html.contains("2 engines: 12 staff, $300 each month"),
            "{html}"
        );
        assert!(html.contains("3 engines: $5,000 now, 16 staff, $400 each month"));
        assert!(!html.contains("7 engines"));
        let result = city.set_fleet(cell, 3);
        let told = changed(&city, cell, result).unwrap();
        assert_eq!(
            told,
            "The fire station has 3 engines now, with room for 16 staff."
        );
        assert!(size(&city, cell).contains(r#"<option value="3" selected="">"#));
        let result = city.set_fleet(cell, 9);
        assert!(changed(&city, cell, result).is_err());
    }

    #[test]
    fn schools_have_no_vehicles_to_choose() {
        let city = City::living().ok().unwrap();
        assert_eq!(
            size(&city, cell_of(&city, ServiceKind::ElementarySchool)),
            ""
        );
        assert_eq!(size(&city, 0), "");
    }
}
