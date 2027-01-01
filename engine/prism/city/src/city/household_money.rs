//! Tests of the money of households in a whole city.

use super::City;
use crate::homes::Tenure;
use crate::household_books::Party;
use crate::people::Place;

fn pass(city: &mut City, ticks: u64) {
    for _ in 0..ticks {
        city.step().unwrap();
    }
}

#[test]
fn rent_paid_equals_rent_received() {
    let mut city = City::living().ok().unwrap();
    city.assist_renters(crate::rent_assistance::Help::Full);
    let mut seen = 0;
    for _ in 0..20 {
        let before = city.property().home_market.rent_collected();
        pass(&mut city, 50);
        let month = city.households().books().month;
        let received = city.property().home_market.rent_collected() - before;
        assert_eq!(received, month.rent + month.rent_aid);
        seen += u32::from(month.rent > 0 && month.rent_aid > 0);
    }
    assert!(seen > 5, "{seen}");
}

#[test]
fn all_ledgers_sum_to_zero_at_month_end() {
    let mut city = City::living().ok().unwrap();
    for _ in 0..40 {
        pass(&mut city, 50);
        let households = city.households();
        assert_eq!(households.books().sum(), 0);
        // People came, had children, parted, died and left, and no cent is missing.
        let wealth = households.wealth();
        assert_eq!(households.books().balance(Party::Households), wealth);
    }
    let events = city.households().summary().life_cycle;
    assert!(events.deaths > 0.0 && events.left_home > 0.0);
    let saved = serde_json::to_vec(&city.saved()).unwrap();
    let loaded = City::load(&saved).ok().unwrap();
    assert_eq!(loaded.households().books(), city.households().books());
}

#[test]
fn household_bankruptcy_has_consequences_without_money_creation() {
    let mut city = City::living().ok().unwrap();
    pass(&mut city, 100);
    let owns = |it: &&mut crate::people::Household| {
        it.tenure == Tenure::Owner && matches!(it.place, Place::Home(_))
    };
    let household = city.households.change_all().find(owns);
    let household = household.expect("someone owns a home");
    let (number, had) = (household.number, household.savings - household.debt);
    (household.savings, household.debt) = (0, 100_000_000);
    let spent = had + 100_000_000;
    (city.households.books).post(Party::Households, Party::Shops, spent);
    let banks = city.households().books().balance(Party::Banks);
    let tick = city.tick;
    city.settle_households(tick);
    let books = *city.households().books();
    assert_eq!(books.month.bankruptcies, 1);
    assert!(books.month.written_off >= 90_000_000);
    // Banks pay savers in the same month.
    let lost = books.month.homes - books.month.written_off - books.month.interest;
    assert_eq!(books.balance(Party::Banks), banks + lost);
    assert_eq!(books.sum(), 0);
    let wealth = city.households().wealth();
    assert_eq!(books.balance(Party::Households), wealth);
    let household = city.households().find(number).unwrap();
    assert!(matches!(
        household.place,
        Place::Searching { lost: Some(_) }
    ));
    assert_eq!((household.tenure, household.debt), (Tenure::Renter, 0));
}
