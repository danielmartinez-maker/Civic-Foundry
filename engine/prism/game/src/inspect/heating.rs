//! Heating plants, and how buildings keep warm.

use prism_city::city::City;
use prism_city::heating::{CAPACITY, LABEL};

use super::Inspection;
use super::controls::short_dollars;
use crate::numbers::{fixed, whole};
use crate::panels::rows::percent;

/// The heating plant in a cell that has it.
pub fn plant(city: &City, cell: usize) -> Inspection {
    let pass = city.heat_pass();
    let count = city.heating().plants().count();
    let mut lines =
        vec![
        format!("Sends up to {} units of heat through pipes along the streets", whole(CAPACITY)),
        format!(
            "All {count} plants together: {} units arrive of {} that buildings need now",
            whole(pass.served),
            whole(pass.demand)
        ),
        format!("Cost of all plants: {} each month", short_dollars(city.heating_cost())),
        "Buildings that get no heat from plants use power for heaters. That costs power stations \
         more, and people are cold when the power is out."
            .to_owned(),
    ];
    if city.services().payment_ratio() < 1.0 {
        lines.push("The city does not pay all its bills, so there is less gas.".to_owned());
    }
    if !city.can_be_reached(cell) {
        lines.push("No open street leads from here out of the city.".to_owned());
    }
    Inspection {
        kind: "heating",
        title: LABEL.to_owned(),
        lines,
    }
}

/// How a building keeps warm. Nothing if it needs no heat.
pub fn at(city: &City, cell: usize) -> Vec<String> {
    let need = city.heat_needed(cell);
    if need <= 0.0 {
        return Vec::new();
    }
    let share = city.heat_pass().shares.get(&cell).copied().unwrap_or(0.0);
    let mut lines = vec![format!(
        "Heating: {} units at the current temperature, {} from heating plants. Old walls let more heat out; renovations help.",
        fixed(need, 2),
        percent(share)
    )];
    let cold = city.heating().cold(cell);
    if cold > 0.0 {
        lines.push(format!(
            "It is cold inside: {} of the worst. There is too little power for heaters.",
            percent(cold)
        ));
    }
    lines
}
