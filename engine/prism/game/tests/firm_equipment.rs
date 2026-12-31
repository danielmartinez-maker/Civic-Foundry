use prism_city::city::City;
use prism_city::economy::equipment::{EquipmentRefusal, EquipmentReview, PurchaseQuote};
use prism_city::economy::firms::is_manufacturer;
use prism_domain::economy::FirmStatus;
use prism_game::inspect::equipment;

fn fixture() -> (City, usize, PurchaseQuote) {
    let mut city = City::living().ok().unwrap();
    let cell = (0..1500)
        .find_map(|_| {
            city.step().unwrap();
            city.economy().firms().find_map(|firm| {
                (firm.is_open()
                    && is_manufacturer(firm.kind)
                    && firm.trade().produces.is_some()
                    && firm.account.is_some())
                .then_some(firm.cell)
            })
        })
        .expect("Living City has an open manufacturer");
    let Some(EquipmentReview::Purchase(quote)) = city.economy().firm_equipment_at(cell) else {
        panic!("manufacturer must show equipment terms");
    };
    (city, cell, quote)
}

fn funded(city: &City, quote: &PurchaseQuote, cash: i64) -> Vec<u8> {
    let mut save = city.saved();
    let accounts = save.city.firm_accounts.as_mut().unwrap();
    let account = accounts
        .accounts
        .iter_mut()
        .find(|it| it.firm_id == quote.firm_id)
        .unwrap();
    accounts.balances.region -= cash - account.cash;
    account.cash = cash;
    serde_json::to_vec(&save).unwrap()
}

#[test]
fn settled_purchase_preserves_cash_and_replays_without_touching_city_money() {
    let (city, cell, quote) = fixture();
    let minimum = quote.price_cents + quote.reserve_cents;
    let mut poor = City::load(&funded(&city, &quote, minimum - 1)).unwrap();
    let poor_bytes = serde_json::to_vec(&poor.saved()).unwrap();
    assert_eq!(
        poor.buy_firm_equipment(cell, &quote.firm_id, quote.price_cents, quote.reserve_cents),
        Err(EquipmentRefusal::CashReserve)
    );
    assert_eq!(serde_json::to_vec(&poor.saved()).unwrap(), poor_bytes);

    let funded_save = funded(&city, &quote, minimum);
    let mut city = City::load(&funded_save).unwrap();
    let before = city.saved();
    let before_firm = city.economy().firm_at(cell).unwrap();
    let before_account = before_firm.account.unwrap();
    let rated = before_firm.rated_units();
    assert_eq!(
        city.buy_firm_equipment(cell, "firm:999999", quote.price_cents, quote.reserve_cents),
        Err(EquipmentRefusal::NotAvailable)
    );
    assert_eq!(
        city.buy_firm_equipment(
            cell,
            &quote.firm_id,
            quote.price_cents + 1,
            quote.reserve_cents
        ),
        Err(EquipmentRefusal::TermsChanged)
    );
    assert_eq!(
        serde_json::to_vec(&city.saved()).unwrap(),
        serde_json::to_vec(&before).unwrap()
    );
    let review = city.economy().firm_equipment_at(cell).unwrap();
    assert!(equipment::html(&review).contains("Buy equipment with firm cash"));
    city.buy_firm_equipment(cell, &quote.firm_id, quote.price_cents, quote.reserve_cents)
        .unwrap();
    let saved = city.saved();
    let ledger_before = before.city.firm_accounts.as_ref().unwrap();
    let ledger = saved.city.firm_accounts.as_ref().unwrap();
    let account = city.economy().firm_at(cell).unwrap().account.unwrap();
    assert_eq!(account.cash, quote.reserve_cents);
    assert_eq!(account.debt, before_account.debt);
    assert_eq!(account.last, before_account.last);
    assert_eq!(account.profit, before_account.profit);
    assert_eq!(
        ledger.balances.region,
        ledger_before.balances.region + quote.price_cents
    );
    assert_eq!(
        ledger.flows.capex,
        ledger_before.flows.capex + quote.price_cents
    );
    assert_eq!(ledger.balances.municipal, ledger_before.balances.municipal);
    assert_eq!(
        serde_json::to_value(&saved.city.treasury).unwrap(),
        serde_json::to_value(&before.city.treasury).unwrap()
    );
    assert_eq!(
        city.economy().firm_at(cell).unwrap().rated_units(),
        rated * 1.25
    );
    assert_eq!(city.journal().entries().len(), 1);
    assert!(
        serde_json::to_string(city.journal().entries())
            .unwrap()
            .contains("buyFirmEquipment")
    );

    let bytes = serde_json::to_vec(&saved).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("\"equipmentShifts\":20"));
    assert_eq!(
        city.buy_firm_equipment(cell, &quote.firm_id, quote.price_cents, quote.reserve_cents),
        Err(EquipmentRefusal::AlreadyInstalled)
    );
    assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), bytes);
    let mut loaded = City::load(&bytes).unwrap();
    let installed = loaded.economy().firm_equipment_at(cell).unwrap();
    assert_eq!(installed, EquipmentReview::Installed { shifts: 20 });
    assert!(equipment::html(&installed).contains("Productive shifts remaining: 20 of 20"));
    let journal = city.journal();
    let mut replayed = City::load(journal.first_save().unwrap()).unwrap();
    let entry = &journal.entries()[0];
    assert_eq!(entry.tick, replayed.tick);
    assert!(replayed.redo(&entry.edit));
    assert_eq!(serde_json::to_vec(&replayed.saved()).unwrap(), bytes);
    for _ in 0..150 {
        city.step().unwrap();
        loaded.step().unwrap();
    }
    assert_eq!(
        serde_json::to_vec(&city.saved()).unwrap(),
        serde_json::to_vec(&loaded.saved()).unwrap()
    );
}

#[test]
fn old_saves_stay_default_and_contradictory_equipment_is_refused() {
    let (city, _, quote) = fixture();
    let save = city.saved();
    let default = serde_json::to_vec(&save).unwrap();
    assert!(!String::from_utf8_lossy(&default).contains("equipmentShifts"));
    assert!(City::load(&default).is_ok());
    for bad in [0, 21] {
        let mut save = city.saved();
        let firm = save
            .city
            .economy_domain
            .firms
            .firms
            .iter_mut()
            .find(|firm| firm.id == quote.firm_id)
            .unwrap();
        firm.equipment_shifts = Some(bad);
        assert!(City::load(&serde_json::to_vec(&save).unwrap()).is_err());
    }
    let mut invalid_owner = city.saved();
    let other = invalid_owner
        .city
        .economy_domain
        .firms
        .firms
        .iter_mut()
        .find(|firm| !is_manufacturer(firm.archetype) && firm.status == FirmStatus::Operating)
        .expect("Living City has an open non-manufacturer");
    other.equipment_shifts = Some(10);
    assert!(City::load(&serde_json::to_vec(&invalid_owner).unwrap()).is_err());
    let mut save = city.saved();
    let firm = save
        .city
        .economy_domain
        .firms
        .firms
        .iter_mut()
        .find(|firm| firm.id == quote.firm_id)
        .unwrap();
    firm.equipment_shifts = Some(10);
    firm.status = FirmStatus::Forming;
    assert!(City::load(&serde_json::to_vec(&save).unwrap()).is_err());
}

#[test]
fn equipment_refuses_capex_overflow_without_charging_a_firm() {
    let (city, cell, quote) = fixture();
    let cash = funded(&city, &quote, quote.price_cents + quote.reserve_cents);
    let mut save: prism_domain::compat::city_save::SaveFile =
        serde_json::from_slice(&cash).unwrap();
    save.city.firm_accounts.as_mut().unwrap().flows.capex =
        prism_domain::js_math::MAX_SAFE_INTEGER as i64;
    let mut city = City::load(&serde_json::to_vec(&save).unwrap()).unwrap();
    let before = serde_json::to_vec(&city.saved()).unwrap();
    assert_eq!(
        city.buy_firm_equipment(cell, &quote.firm_id, quote.price_cents, quote.reserve_cents),
        Err(EquipmentRefusal::AccountingLimit)
    );
    assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), before);
    assert!(city.journal().entries().is_empty());
}
