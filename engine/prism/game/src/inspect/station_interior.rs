//! Inspector controls for the platform access owned by Transit.
use prism_city::city::City;
use prism_city::city::transit::{StationInteriorEdit, StationInteriorRefusal, station_lift_price};
use prism_city::economy::names::StopNumber;
use prism_city::transit::Stop;
use prism_domain::transit::{InteriorAccess, StopKind};

use super::controls::short_dollars;

pub(super) fn has_assessed_interiors(city: &City) -> bool {
    city.transit()
        .stops()
        .values()
        .any(|stop| stop.interior_access.is_some())
}

pub fn at(city: &City, cell: usize) -> Option<(StopNumber, &Stop)> {
    city.transit()
        .stops()
        .iter()
        .find(|(_, stop)| stop.cell == cell && stop.kind == StopKind::MetroStation)
        .map(|(&number, stop)| (number, stop))
}

pub fn controls(city: &City, cell: usize) -> String {
    let Some((_, stop)) = at(city, cell) else {
        return String::new();
    };
    let (state, action, label) = match stop.interior_access {
        None => (
            "Unassessed. The route planner still uses the legacy assumption for this station.",
            "mark-stairs",
            "Record stairs-only access".to_owned(),
        ),
        Some(InteriorAccess::StairsOnly) => (
            "Stairs only. New step-free trips cannot enter or leave this platform.",
            "install-lift",
            format!("Install lift for {}", short_dollars(station_lift_price())),
        ),
        Some(InteriorAccess::LiftOperating) => (
            "Lift operating. Street approach grades still apply.",
            "interrupt-lift",
            "Report lift out of service".to_owned(),
        ),
        Some(InteriorAccess::LiftOffline) => (
            "Lift out of service. New step-free trips cannot enter or leave this platform.",
            "restore-lift",
            "Return lift to service".to_owned(),
        ),
    };
    format!(
        r#"<section aria-labelledby="station-interior-heading" data-testid="station-interior"><h4 id="station-interior-heading">Station interior</h4><p>{state}</p><p class="legend">These changes affect new trip plans. Riders already waiting or on trains keep their trips.</p><button type="button" class="action-btn" data-action="{action}" data-testid="station-interior-action">{label}</button></section>"#
    )
}

pub fn action(name: &str) -> Option<StationInteriorEdit> {
    Some(match name {
        "mark-stairs" => StationInteriorEdit::MarkStairs,
        "install-lift" => StationInteriorEdit::InstallLift,
        "interrupt-lift" => StationInteriorEdit::InterruptLift,
        "restore-lift" => StationInteriorEdit::RestoreLift,
        _ => return None,
    })
}

pub fn feedback(
    edit: StationInteriorEdit,
    result: Result<f64, StationInteriorRefusal>,
) -> Result<String, String> {
    match result {
        Ok(cost) => Ok(match edit {
            StationInteriorEdit::MarkStairs => "Stairs-only access recorded.".to_owned(),
            StationInteriorEdit::InstallLift => {
                format!("Lift installed for {}.", short_dollars(cost))
            }
            StationInteriorEdit::InterruptLift => "Lift recorded out of service.".to_owned(),
            StationInteriorEdit::RestoreLift => "Lift returned to service.".to_owned(),
        }),
        Err(StationInteriorRefusal::NoStation) => {
            Err("The metro station no longer exists.".to_owned())
        }
        Err(StationInteriorRefusal::WrongCondition) => {
            Err("The station's access changed. Check its current condition.".to_owned())
        }
        Err(StationInteriorRefusal::InsufficientFunds { cost }) => Err(format!(
            "Installing a lift costs {}. The treasury cannot pay that now.",
            short_dollars(cost)
        )),
    }
}
