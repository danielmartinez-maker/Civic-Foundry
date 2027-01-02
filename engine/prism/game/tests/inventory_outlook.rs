use prism_city::city::City;
use prism_city::economy::names::Partner;
use prism_domain::economy::{OrderStatus, PartnerKind, SavedOrder};
use prism_game::inspect;

#[test]
fn firm_inspector_separates_target_dispatched_and_unassigned_cargo() {
    let mut city = City::living().ok().unwrap();
    let (cell, id, commodity) = (0..1000)
        .find_map(|_| {
            city.step().unwrap();
            city.economy().trucks().find_map(|truck| {
                let Partner::Firm(id) = truck.shipment.to else {
                    return None;
                };
                let firm = city
                    .economy()
                    .firms()
                    .find(|f| f.number == id && f.is_open())?;
                let commodity = firm.trade().consumes.commodity;
                (truck.shipment.commodity == commodity).then_some((
                    firm.cell,
                    id.to_string(),
                    commodity,
                ))
            })
        })
        .expect("Living City ships inputs to a firm");
    let mut save = city.saved();
    let economy = &mut save.city.economy_domain;
    // The books of sectors know nothing of the goods that are put here by hand.
    economy.sectors = None;
    let live: f64 = economy
        .freight_vehicles
        .vehicles
        .iter()
        .map(|v| &v.shipment)
        .filter(|s| {
            s.destination_kind == PartnerKind::Firm
                && s.destination_id == id
                && s.commodity == commodity
        })
        .map(|s| s.quantity)
        .sum();
    assert!(live > 0.0);
    let stock = economy
        .inventories
        .records
        .iter_mut()
        .find(|s| s.firm_id == id && s.commodity == commodity)
        .unwrap();
    stock.record.on_hand = 2.0;
    stock.record.target_stock = 2.0 + live + 4.0;
    let target = stock.record.target_stock;
    for order in &mut economy.orders.orders {
        if order.destination_id == id
            && order.commodity == commodity
            && order.status == OrderStatus::Waiting
        {
            order.status = OrderStatus::Cancelled;
        }
    }
    for (quantity, status) in [
        (9.0, OrderStatus::Waiting),
        (73.0, OrderStatus::Cancelled),
        (61.0, OrderStatus::Delivered),
    ] {
        let number = economy.orders.next_order_id;
        economy.orders.next_order_id += 1;
        economy.orders.orders.push(SavedOrder {
            id: format!("order:{number}"),
            commodity,
            quantity,
            destination_kind: PartnerKind::Firm,
            destination_id: id.clone(),
            created_tick: city.tick,
            priority: 1.0,
            status,
            assigned_shipment_id: None,
            origin_firm_id: None,
        });
    }
    let mut boundary = City::load(&serde_json::to_vec(&save).unwrap())
        .unwrap()
        .saved();
    let record = &mut boundary
        .city
        .economy_domain
        .inventories
        .records
        .iter_mut()
        .find(|s| s.firm_id == id && s.commodity == commodity)
        .unwrap()
        .record;
    record.target_stock = record.on_hand + live;
    let at_target = City::load(&serde_json::to_vec(&boundary).unwrap()).unwrap();
    let covered = inspect::cell(&at_target, cell).text();
    assert!(
        covered.contains("Dispatched cargo would cover the target"),
        "{covered}"
    );
    assert!(!covered.contains("units short of target"), "{covered}");
    let record = &mut boundary
        .city
        .economy_domain
        .inventories
        .records
        .iter_mut()
        .find(|s| s.firm_id == id && s.commodity == commodity)
        .unwrap()
        .record;
    record.on_hand = record.target_stock + 10.0;
    boundary.city.economy_domain.sectors = None;
    let over_target = City::load(&serde_json::to_vec(&boundary).unwrap()).unwrap();
    let surplus = inspect::cell(&over_target, cell).text();
    assert!(
        surplus.contains("Stock on hand already covers the target"),
        "{surplus}"
    );

    let mut observed = City::load(&serde_json::to_vec(&save).unwrap()).unwrap();
    let bytes = serde_json::to_vec(&observed.saved()).unwrap();
    let mut control = City::load(&bytes).unwrap();
    let text = inspect::cell(&observed, cell).text();
    assert!(text.contains("Stock outlook"), "{text}");
    assert!(
        text.contains(&format!("2.0 on hand / {target:.1} target")),
        "{text}"
    );
    assert!(
        text.contains(&format!("{live:.1} in transit / 9.0 awaiting dispatch")),
        "{text}"
    );
    assert!(text.contains("4.0 units short of target"), "{text}");
    assert_eq!(text, inspect::cell(&control, cell).text());
    let firm = observed.economy().firm_at(cell).unwrap();
    let effects = observed
        .obstructions()
        .effects(observed.network(), observed.tick);
    let arrivals = observed.economy().input_arrival_bounds(
        firm,
        observed.network(),
        observed.junctions(),
        &effects,
        observed.tick,
    );
    // Historical and waiting orders are not arrivals; one cargo has one order.
    assert_eq!(arrivals.iter().map(|item| item.quantity).sum::<f64>(), live);
    assert!(arrivals.iter().all(|item| item.road_ticks != Some(0)));
    assert_eq!(
        inspect::input_arrival_html(&observed, cell),
        inspect::input_arrival_html(&control, cell)
    );
    assert!(inspect::input_arrival_html(&observed, cell).contains("not a delivery promise"));
    assert!(bytes == serde_json::to_vec(&observed.saved()).unwrap());
    for _ in 0..50 {
        observed.step().unwrap();
        control.step().unwrap();
    }
    assert!(
        serde_json::to_vec(&observed.saved()).unwrap()
            == serde_json::to_vec(&control.saved()).unwrap()
    );
}
