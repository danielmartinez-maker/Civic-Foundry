#![allow(
    clippy::unwrap_used,
    reason = "a test stops where something is missing"
)]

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
    let change = cash - account.cash;
    accounts.balances.region -= change;
    account.cash = cash;
    // The synthetic funding transfer also has to balance the canonical
    // sector books. No clearing or weakening of their saved state.
    let sectors = save.city.economy_domain.sectors.as_mut().unwrap();
    let book = sectors.open.get_mut(&account.sector).unwrap();
    if change >= 0 {
        book.flows.earned += change;
    } else {
        book.flows.spent -= change;
    }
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
    let sector_before = city.economy().open_books()[&before_account.sector].clone();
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
    assert_eq!(account.equipment, before_account.equipment);
    let sector_after = &city.economy().open_books()[&account.sector];
    let mut expected = sector_before;
    expected.flows.spent += quote.price_cents;
    expected.after.cash -= quote.price_cents;
    assert_eq!(sector_after, &expected);
    assert!(prism_city::economy::sector_books::adds_up(sector_after));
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
    let mut save = City::load(&cash).unwrap().saved();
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

#[test]
fn equipment_refuses_sector_spend_overflow_without_charging_a_firm() {
    let (city, cell, quote) = fixture();
    let cash = funded(&city, &quote, quote.price_cents + quote.reserve_cents);
    let funded_city = City::load(&cash).unwrap();
    let sector = funded_city
        .economy()
        .firm_at(cell)
        .unwrap()
        .account
        .unwrap()
        .sector;
    let mut save = funded_city.saved();
    let book = save
        .city
        .economy_domain
        .sectors
        .as_mut()
        .unwrap()
        .open
        .get_mut(&sector)
        .unwrap();
    // An accounting period may validly have spent the maximum exact cents
    // while cash remains positive. Preserve its exact conservation equation.
    let limit = prism_domain::js_math::MAX_SAFE_INTEGER as i64;
    let increase = limit - book.flows.spent;
    let earned = increase.min(limit - book.flows.earned);
    book.flows.earned += earned;
    book.before.cash += increase - earned;
    book.flows.spent = limit;
    let mut city = City::load(&serde_json::to_vec(&save).unwrap()).unwrap();
    let before = serde_json::to_vec(&city.saved()).unwrap();
    assert_eq!(
        city.buy_firm_equipment(cell, &quote.firm_id, quote.price_cents, quote.reserve_cents),
        Err(EquipmentRefusal::AccountingLimit)
    );
    assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), before);
    assert!(city.journal().entries().is_empty());
}

#[test]
fn equipment_purchase_preserves_sector_cash_with_warehouse_admission_enabled() {
    use prism_domain::economy::WarehouseAdmission;

    let (city, cell, quote) = fixture();
    let funded_save = funded(&city, &quote, quote.price_cents + quote.reserve_cents);
    let mut city = City::load(&funded_save).unwrap();
    city.set_warehouse_admission(WarehouseAdmission::ShelfSpace);
    assert!(
        city.economy()
            .warehouse_shelves(city.economy().firm_at(cell).unwrap())
            .is_none()
    );
    let account = city.economy().firm_at(cell).unwrap().account.unwrap();
    let before = city.saved();
    let mut expected = city.economy().open_books()[&account.sector].clone();

    city.buy_firm_equipment(cell, &quote.firm_id, quote.price_cents, quote.reserve_cents)
        .unwrap();
    let after = city.saved();
    expected.flows.spent += quote.price_cents;
    expected.after.cash -= quote.price_cents;
    assert_eq!(city.economy().open_books()[&account.sector], expected);
    assert_eq!(
        city.economy()
            .firm_at(cell)
            .unwrap()
            .account
            .unwrap()
            .equipment,
        account.equipment
    );
    let before_ledger = before.city.firm_accounts.as_ref().unwrap();
    let after_ledger = after.city.firm_accounts.as_ref().unwrap();
    assert_eq!(
        after_ledger.flows.capex - before_ledger.flows.capex,
        quote.price_cents
    );
    assert_eq!(
        after_ledger.balances.region - before_ledger.balances.region,
        quote.price_cents
    );
    assert_eq!(
        city.economy().warehouse_admission(),
        WarehouseAdmission::ShelfSpace
    );
    assert!(
        city.economy()
            .open_books()
            .values()
            .all(prism_city::economy::sector_books::adds_up)
    );

    let mut restored = City::load(&serde_json::to_vec(&after).unwrap()).unwrap();
    for _ in 0..50 {
        city.step().unwrap();
        restored.step().unwrap();
    }
    assert!(
        city.economy()
            .open_books()
            .values()
            .all(prism_city::economy::sector_books::adds_up)
    );
    assert!(
        serde_json::to_vec(&city.saved()).unwrap()
            == serde_json::to_vec(&restored.saved()).unwrap()
    );
}
