//! Verify the report against the actual freight owner and exact city save.

use crate::city::City;

#[test]
fn business_network_accounts_for_real_cargo_and_waiting_orders_without_mutation() {
    let mut city = City::living().ok().unwrap();
    for _ in 0..2_000 {
        if city.economy().trucks().next().is_some() {
            break;
        }
        city.step().unwrap();
    }
    let economy = city.economy();
    let before = serde_json::to_vec(&city.saved()).unwrap();
    let report = economy.business_network();
    assert!(
        economy.trucks().next().is_some(),
        "fixture must have real cargo"
    );
    for row in &report.goods {
        let cargo = economy
            .trucks()
            .filter(|t| t.shipment.commodity == row.commodity);
        let count = economy
            .trucks()
            .filter(|t| t.shipment.commodity == row.commodity)
            .count();
        let units: f64 = cargo.map(|t| t.shipment.quantity).sum();
        assert_eq!(
            count,
            row.local.trucks + row.imports.trucks + row.exports.trucks + row.unresolved.trucks
        );
        assert!(
            (units
                - row.local.units
                - row.imports.units
                - row.exports.units
                - row.unresolved.units)
                .abs()
                < 1e-7
        );
        let waiting: Vec<_> = economy
            .orders
            .waiting()
            .filter(|o| o.commodity == row.commodity)
            .collect();
        assert_eq!(
            waiting.len(),
            row.waiting_supply.orders + row.waiting_export.orders
        );
        assert!(
            (waiting.iter().map(|o| o.quantity).sum::<f64>()
                - row.waiting_supply.units
                - row.waiting_export.units)
                .abs()
                < 1e-7
        );
    }
    assert_eq!(before, serde_json::to_vec(&city.saved()).unwrap());
    let loaded = City::load(&before).unwrap();
    assert_eq!(report, loaded.economy().business_network());
}

#[test]
fn business_network_empty_city_has_no_phantom_connections() {
    let city = City::starter().ok().unwrap();
    let report = city.economy().business_network();
    assert!(report.goods.is_empty());
    assert!(report.links.is_empty());
    assert_eq!(report.local_connections, 0);
}
