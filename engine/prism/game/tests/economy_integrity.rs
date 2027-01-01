#![allow(
    clippy::unwrap_used,
    reason = "a test stops where something is missing"
)]

use prism_city::{city::City, renewables::Source, utilities::UtilityKind};
use prism_game::panels::budget::cash_statement;

fn construction_outflow(statement: &str) -> f64 {
    statement
        .split("<dt>Capital construction</dt><dd>")
        .nth(1)
        .unwrap()
        .split(" · Out $")
        .nth(1)
        .unwrap()
        .split(" · ")
        .next()
        .unwrap()
        .replace(',', "")
        .parse()
        .unwrap()
}

#[test]
fn capital_renewal_is_not_unclassified() {
    let mut city = City::living().ok().unwrap();
    let before = construction_outflow(&cash_statement(&city));
    let plant = city.utilities().of_kind(UtilityKind::Power)[0].cell;
    city.change_source(plant, Source::Wind).unwrap();
    let road = city
        .network()
        .junctions()
        .iter()
        .map(|j| j.cell)
        .find(|&cell| prism_city::junctions::controllable(city.network(), cell).is_ok())
        .unwrap();
    city.toggle_roundabout(road).unwrap();
    let statement = cash_statement(&city);
    assert!(statement.contains("<dt>Maintenance and renewals</dt><dd>In $0.00 · Out $14,000.00"));
    assert!(statement.contains("<dt>Unclassified postings</dt><dd>In $0.00 · Out $0.00"));
    assert_eq!(construction_outflow(&statement), before + 2_500.0);
}

#[test]
fn freight_refuses_inconsistent_imports_and_preserves_normal_continuation() {
    let mut city = City::living().ok().unwrap();
    for _ in 0..1_000 {
        if city.economy().trucks().count() >= 2 {
            break;
        }
        city.step().unwrap();
    }
    let save = city.saved();
    let bytes = serde_json::to_vec(&save).unwrap();
    let mut loaded = City::load(&bytes).unwrap();
    assert!(
        bytes == serde_json::to_vec(&loaded.saved()).unwrap(),
        "untouched freight save does not round-trip"
    );
    let freight = &save.city.economy_domain;
    assert!(freight.inventories.cargo.len() >= 2);
    for _ in 0..100 {
        city.step().unwrap();
        loaded.step().unwrap();
    }
    assert!(
        serde_json::to_vec(&city.saved()).unwrap() == serde_json::to_vec(&loaded.saved()).unwrap(),
        "freight continuation diverged"
    );

    let mut duplicate = City::load(&bytes).unwrap().saved();
    let cargo = &mut duplicate.city.economy_domain.inventories.cargo;
    cargo[1] = cargo[0].clone();
    assert!(City::load(&serde_json::to_vec(&duplicate).unwrap()).is_err());

    let mut orphan = City::load(&bytes).unwrap().saved();
    let economy = &mut orphan.city.economy_domain;
    let vehicle = economy.freight_vehicles.vehicles.pop().unwrap();
    economy
        .inventories
        .cargo
        .retain(|it| it.token.shipment_id != vehicle.shipment.id);
    assert!(City::load(&serde_json::to_vec(&orphan).unwrap()).is_err());

    let mut mismatch = save;
    let economy = &mut mismatch.city.economy_domain;
    let vehicle = &economy.freight_vehicles.vehicles[0];
    let order = economy
        .orders
        .orders
        .iter_mut()
        .find(|order| order.id == vehicle.shipment.order_id)
        .unwrap();
    order.assigned_shipment_id = None;
    assert!(City::load(&serde_json::to_vec(&mismatch).unwrap()).is_err());
}
