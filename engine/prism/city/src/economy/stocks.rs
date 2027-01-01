//! Goods that firms hold, use and make.

use prism_domain::economy::{Commodity, FirmKind, Stock};
use prism_domain::math::pow;
use prism_domain::sectors::Limit;
use prism_world::js_math::clamp01;

use crate::economy::accounts::full_equipment;
use crate::economy::firms::{Firm, Trade};

/// The goods of every city. Mods can add others.
pub const COMMODITIES: [Commodity; 3] = [
    Commodity::IndustrialInputs,
    Commodity::ManufacturedGoods,
    Commodity::ConsumerGoods,
];

/// The number of goods that a city can have.
pub const GOODS: usize = Commodity::ALL.len();
/// A number for each good.
pub type ByGood = [f64; GOODS];

/// Enough for wages, rent and taxes, also in shops that lack some workers.
const SHOP_MARKUP: f64 = 1.75;
/// How much work depends on equipment: with half of it, firms do 81% of the work.
const EQUIPMENT: f64 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Good {
    pub id: &'static str,
    pub name: &'static str,
    /// What a unit usually costs.
    pub price: f64,
}

/// What goods there are, by commodity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Goods(pub(crate) [Option<Good>; GOODS]);

impl Goods {
    pub fn get(&self, commodity: Commodity) -> Option<&Good> {
        self.0[commodity as usize].as_ref()
    }

    /// What a unit usually costs.
    pub fn price(&self, commodity: Commodity) -> f64 {
        self.get(commodity).map_or(0.0, |it| it.price)
    }

    /// What shops ask for a unit. They live from what is above the price that they pay.
    pub fn shop_price(&self, commodity: Commodity) -> f64 {
        self.price(commodity) * SHOP_MARKUP
    }

    pub fn find(&self, id: &str) -> Option<Commodity> {
        let mut all = Commodity::ALL.into_iter();
        all.find(|&it| self.get(it).is_some_and(|good| good.id == id))
    }

    /// Those that there are, in order.
    pub fn list(&self) -> impl Iterator<Item = (Commodity, &Good)> {
        let all = Commodity::ALL.into_iter();
        all.filter_map(|it| Some((it, self.get(it)?)))
    }
}

/// What a firm holds before it opens.
const BLANK: Stock = Stock {
    on_hand: 0.0,
    target_stock: 0.0,
    storage_capacity: 100.0,
    reserved_inbound: 0.0,
    reserved_outbound: 0.0,
};

/// By commodity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stocks(pub [Option<Stock>; GOODS]);

impl Stocks {
    pub fn get(&self, commodity: Commodity) -> Stock {
        self.0[commodity as usize].unwrap_or(BLANK)
    }

    /// Adds goods that have to go somewhere, even if there is no room.
    pub fn put(&mut self, commodity: Commodity, units: f64) {
        self.at(commodity).on_hand += units;
    }

    /// Takes goods that are there.
    pub fn take(&mut self, commodity: Commodity, units: f64) {
        self.at(commodity).on_hand -= units;
    }

    fn at(&mut self, commodity: Commodity) -> &mut Stock {
        self.0[commodity as usize].get_or_insert(BLANK)
    }

    /// Prepares for business. Older saves can have blank stocks of firms that opened
    /// later.
    pub fn prepare(&mut self, trade: &Trade) {
        let all = Commodity::ALL.into_iter();
        for commodity in all.filter(|&it| COMMODITIES.contains(&it) || trade.deals_in(it)) {
            let stock = self.at(commodity);
            let is_blank = stock.target_stock == BLANK.target_stock
                && stock.storage_capacity == BLANK.storage_capacity;
            if is_blank {
                stock.target_stock = trade.target_stock[commodity as usize];
                stock.storage_capacity = trade.storage;
            }
        }
    }

    /// Share of the wanted goods that is missing.
    pub fn shortage(&self) -> f64 {
        let (mut target, mut missing) = (0.0, 0.0);
        for commodity in Commodity::ALL {
            let stock = self.get(commodity);
            target += stock.target_stock;
            missing += f64::max(0.0, stock.target_stock - stock.on_hand);
        }
        if target == 0.0 { 0.0 } else { missing / target }
    }

    /// What the goods cost those who hold them. Work adds no value until they are sold.
    pub fn cost(&self, trade: &Trade) -> f64 {
        let units = Commodity::ALL.map(|commodity| f64::max(0.0, self.get(commodity).on_hand));
        units.iter().sum::<f64>() * trade.goods.price(trade.consumes.commodity)
    }

    pub fn value(&self, trade: &Trade) -> f64 {
        let values = Commodity::ALL.map(|commodity| {
            f64::max(0.0, self.get(commodity).on_hand) * trade.goods.price(commodity)
        });
        values.iter().fold(0.0, |sum, value| sum + value)
    }
}

/// What a firm did in a cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Output {
    /// Units that were made or sold.
    pub units: f64,
    /// Units that could have been, with enough goods.
    pub missed: f64,
    /// What customers pay for work, not for goods.
    pub fees: f64,
    /// Which shares of the work it could do were not done, and why.
    pub limits: [(Limit, f64); 4],
}

/// What a cycle of work depends on, besides the firm.
#[derive(Clone, Copy, Debug)]
pub struct Conditions {
    pub utility_ratio: f64,
    pub service_ratio: f64,
    /// The share of workers who are not ill.
    pub attendance: f64,
    pub local_demand: f64,
    /// How much more workers get done because of what they learned, from 1. They cannot do
    /// more than a full staff.
    pub know_how: f64,
    /// How much more the firm makes because of others of its trade nearby, of what the
    /// city is known for and of research, from 1.
    pub cluster: f64,
}

impl Firm {
    /// Consumer goods that will go bad until the next cycle.
    pub fn spoilage(&self) -> f64 {
        let share = match self.kind {
            FirmKind::RetailLocal => 0.01,
            FirmKind::WholesaleLogistics => 0.005,
            FirmKind::LightManufacturing | FirmKind::AssemblyManufacturing | FirmKind::Office => {
                return 0.0;
            }
        };
        match self.stocks.0[Commodity::ConsumerGoods as usize] {
            Some(stock) if self.is_open() => {
                let reserved = f64::max(0.0, stock.reserved_outbound);
                f64::max(0.0, stock.on_hand - reserved) * share
            }
            _ => 0.0,
        }
    }

    /// Lets goods go bad. Returns how many units.
    pub fn spoil(&mut self) -> f64 {
        let lost = self.spoilage();
        if let Some(stock) = &mut self.stocks.0[Commodity::ConsumerGoods as usize] {
            stock.on_hand -= lost;
        }
        lost
    }

    /// What it makes or sells in a cycle if nothing is missing.
    pub fn rated_units(&self) -> f64 {
        let trade = self.trade();
        let size = f64::from(self.job_capacity) / f64::from(trade.jobs);
        let original = trade.produces.unwrap_or(trade.consumes).units * (self.productivity * size);
        original * self.equipment_multiplier()
    }

    /// How much of its work a firm can do with the equipment it has, from 0 to 1. What is worn out
    /// can be made up for in part.
    pub fn equipped(&self) -> f64 {
        let Some(account) = &self.account else {
            return 1.0;
        };
        let full = full_equipment(self.job_capacity, self.profile());
        if account.equipment >= full {
            1.0
        } else {
            pow(account.equipment as f64 / full as f64, EQUIPMENT)
        }
    }

    /// Makes or sells goods for a cycle.
    pub fn work(&mut self, conditions: &Conditions) -> Output {
        self.work_with_shelf_hold(conditions, 0.0)
    }

    /// A warehouse cannot fill space that already-dispatched cargo may need.
    pub(super) fn work_with_shelf_hold(&mut self, conditions: &Conditions, held: f64) -> Output {
        let trade = self.trade();
        self.stocks.prepare(trade);
        let staffing = match self.job_capacity {
            0 => 0.0,
            jobs => clamp01(f64::from(self.filled_jobs) / f64::from(jobs) * conditions.know_how),
        };
        let equipment = self.equipped();
        let (viability, [first, second]) = viability(staffing, conditions);
        let worn = (Limit::Equipment, 1.0 - equipment);
        let limits = [first, second].map(|(limit, share)| (limit, equipment * share));
        let possible = equipment * viability;
        let size = f64::from(self.job_capacity) / f64::from(trade.jobs);
        let cycles = self.productivity * size * conditions.cluster * equipment;
        let input = trade.consumes;
        let Some(output) = trade.produces else {
            let demand = f64::max(0.0, conditions.local_demand);
            let wanted = input.units * cycles * viability * demand;
            let stock = self.stocks.at(input.commodity);
            let sold = f64::min(stock.on_hand, wanted);
            stock.on_hand -= sold;
            let missed = f64::max(0.0, wanted - sold);
            let served = f64::min(1.0, demand);
            // Nothing can be missing where nobody wants anything.
            let short = if wanted > 0.0 { missed / wanted } else { 0.0 };
            return Output {
                units: sold,
                missed,
                fees: trade.fees
                    * f64::from(self.job_capacity)
                    * viability
                    * conditions.cluster
                    * equipment,
                limits: [
                    worn,
                    limits[0],
                    limits[1],
                    if short * served > 1.0 - served {
                        (Limit::Goods, possible * (1.0 - served * (1.0 - short)))
                    } else {
                        (Limit::Buyers, possible * (1.0 - served * (1.0 - short)))
                    },
                ],
            };
        };
        if possible <= 0.0 {
            return Output {
                units: 0.0,
                missed: 0.0,
                fees: 0.0,
                limits: [worn, limits[0], limits[1], (Limit::Goods, 0.0)],
            };
        }

        let wanted = cycles * self.equipment_multiplier() * viability;
        let supplied = f64::min(
            wanted,
            self.stocks.get(input.commodity).on_hand / input.units,
        );
        let supplied = f64::max(0.0, supplied);
        let store = self.stocks.get(output.commodity);
        let room = f64::max(0.0, store.storage_capacity - store.on_hand - held) / output.units;
        let cycles = f64::min(supplied, room);
        let idle = possible * (1.0 - cycles / wanted);

        let stock = self.stocks.at(input.commodity);
        stock.on_hand -= f64::min(stock.on_hand, f64::max(0.0, cycles * input.units));
        let stock = self.stocks.at(output.commodity);
        let room = f64::max(0.0, stock.storage_capacity - stock.on_hand - held);
        let made = f64::min(cycles * output.units, room);
        stock.on_hand += made;
        if made > 0.0 && self.equipment_shifts.is_some() {
            self.wear_equipment();
        }
        Output {
            units: made,
            missed: f64::max(0.0, wanted - supplied) * output.units,
            fees: 0.0,
            limits: [
                worn,
                limits[0],
                limits[1],
                if room < supplied {
                    (Limit::Room, idle)
                } else {
                    (Limit::Goods, idle)
                },
            ],
        }
    }
}

/// How much of its work a firm with all its equipment could do, and what keeps it from the rest.
/// Only the scarcest counts.
fn viability(staffing: f64, conditions: &Conditions) -> (f64, [(Limit, f64); 2]) {
    let present = staffing * conditions.attendance;
    let utilities = clamp01(conditions.utility_ratio);
    let services = clamp01(conditions.service_ratio);
    let viability = f64::min(f64::min(present, utilities), services);
    let nothing = (Limit::Illness, 0.0);
    let limits = if present <= viability {
        [
            (Limit::Workers, 1.0 - staffing),
            (Limit::Illness, staffing - present),
        ]
    } else if utilities <= viability {
        [(Limit::Utilities, 1.0 - viability), nothing]
    } else {
        [(Limit::Services, 1.0 - viability), nothing]
    };
    (viability, limits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::names::FirmNumber;
    use prism_domain::economy::FirmStatus;

    const GOOD: Conditions = Conditions {
        cluster: 1.0,
        utility_ratio: 1.0,
        service_ratio: 1.0,
        attendance: 1.0,
        local_demand: 1.0,
        know_how: 1.0,
    };

    fn firm(kind: FirmKind) -> Firm {
        let firm = Firm::forming(FirmNumber::new(1), 0, kind, 0);
        Firm {
            status: FirmStatus::Operating,
            filled_jobs: firm.job_capacity,
            ..firm
        }
    }

    #[test]
    fn equipment_lifecycle_tracks_productive_shifts_and_preserves_stock_bounds() {
        let mut factory = firm(FirmKind::LightManufacturing);
        factory.account = Some(crate::economy::accounts::Account::open(
            factory.sector(),
            factory.job_capacity,
        ));
        let plant = factory.account.unwrap().equipment;
        let trade = factory.trade();
        let input = trade.consumes;
        let output = trade.produces.unwrap();
        let ordinary = factory.rated_units();
        factory.equipment_shifts = Some(20);
        assert_eq!(factory.rated_units(), ordinary * 1.25);
        factory.stocks.prepare(trade);
        assert_eq!(factory.work(&GOOD).units, 0.0, "no inputs");
        assert_eq!(factory.equipment_shifts, Some(20));
        factory.stocks.at(input.commodity).on_hand = f64::MAX;
        let capacity = factory.stocks.get(output.commodity).storage_capacity;
        factory.stocks.at(output.commodity).on_hand = capacity;
        assert_eq!(factory.work(&GOOD).units, 0.0, "full warehouse");
        factory.stocks.at(output.commodity).on_hand = 0.0;
        assert_eq!(
            factory
                .work(&Conditions {
                    utility_ratio: 0.0,
                    ..GOOD
                })
                .units,
            0.0
        );
        assert_eq!(factory.equipment_shifts, Some(20));
        for remaining in (0..20).rev() {
            factory.stocks.at(input.commodity).on_hand = 1000.0;
            factory.stocks.at(output.commodity).on_hand = 0.0;
            let rated = factory.rated_units();
            let made = factory.work(&GOOD).units;
            assert!((made - rated).abs() < 1e-10, "{made} vs {rated}");
            assert!(factory.stocks.get(output.commodity).on_hand <= capacity);
            assert!(
                (factory.stocks.get(input.commodity).on_hand
                    - (1000.0 - made / output.units * input.units))
                    .abs()
                    < 1e-10
            );
            assert_eq!(
                factory.equipment_shifts,
                (remaining > 0).then_some(remaining)
            );
        }
        assert_eq!(factory.rated_units(), ordinary);
        assert_eq!(
            factory.account.unwrap().equipment,
            plant,
            "using up temporary tooling cannot consume or create the separate reusable plant"
        );
    }

    #[test]
    fn tooling_throughput_cannot_consume_an_output_shelf_hold() {
        // The shared production path receives actual reservations from wholesale
        // cargo. Even a boosted production cycle must obey its held-space argument.
        let mut factory = firm(FirmKind::LightManufacturing);
        factory.account = Some(crate::economy::accounts::Account::open(
            factory.sector(),
            factory.job_capacity,
        ));
        let plant = factory.account.unwrap().equipment;
        factory.equipment_shifts = Some(20);
        let trade = factory.trade();
        let output = trade.produces.unwrap();
        let input = trade.consumes;
        factory.stocks.prepare(trade);
        factory.stocks.at(input.commodity).on_hand = 1000.0;
        let limit = factory.stocks.get(output.commodity).storage_capacity;
        factory.stocks.at(output.commodity).on_hand = 0.0;

        let blocked = factory.work_with_shelf_hold(&GOOD, limit);
        assert_eq!(blocked.units, 0.0);
        assert_eq!(factory.equipment_shifts, Some(20));
        assert_eq!(factory.stocks.get(input.commodity).on_hand, 1000.0);

        // Leave precisely half a unit free for the productive shift.
        let held = limit - 0.5;
        assert!(factory.rated_units() > 0.5 && held > 0.0);
        let made = factory.work_with_shelf_hold(&GOOD, held);
        assert_eq!(made.units, 0.5);
        assert_eq!(factory.stocks.get(output.commodity).on_hand + held, limit);
        assert_eq!(factory.equipment_shifts, Some(19));
        assert_eq!(factory.account.unwrap().equipment, plant);
        let expected = 1000.0 - made.units / output.units * input.units;
        assert!((factory.stocks.get(input.commodity).on_hand - expected).abs() < 1e-9);
    }

    #[test]
    fn those_who_learned_make_up_for_missing_colleagues() {
        let sold = |filled_jobs, know_how| {
            let mut shop = Firm {
                filled_jobs,
                ..firm(FirmKind::RetailLocal)
            };
            shop.stocks.prepare(shop.trade());
            shop.stocks.at(Commodity::ConsumerGoods).on_hand = 40.0;
            shop.work(&Conditions { know_how, ..GOOD }).units
        };
        assert_eq!(sold(4, 1.25), 1.25 * sold(4, 1.0));
        assert_eq!(sold(8, 1.25), sold(8, 1.0), "a full staff is enough");
    }

    #[test]
    fn offices_live_from_work_and_not_from_goods() {
        let mut office = firm(FirmKind::Office);
        let full = office.work(&GOOD);
        assert_eq!((full.units, full.missed), (0.0, 0.0));
        assert!(full.fees > 0.0);
        office.filled_jobs /= 2;
        assert_eq!(office.work(&GOOD).fees, full.fees / 2.0);
        assert_eq!(firm(FirmKind::RetailLocal).work(&GOOD).fees, 0.0);
    }

    #[test]
    fn a_firm_in_a_cluster_makes_more_of_more_goods() {
        let worked = |cluster| {
            let mut factory = firm(FirmKind::LightManufacturing);
            factory.stocks.put(Commodity::IndustrialInputs, 20.0);
            let made = factory.work(&Conditions { cluster, ..GOOD }).units;
            let left = factory.stocks.get(Commodity::IndustrialInputs).on_hand;
            (made, 20.0 - left)
        };
        let (made, used) = worked(1.0);
        let (more, needed) = worked(1.5);
        assert_eq!((more, needed), (1.5 * made, 1.5 * used));
    }

    #[test]
    fn goods_change_but_do_not_appear() {
        let mut firm = firm(FirmKind::WholesaleLogistics);
        firm.stocks.prepare(firm.trade());
        let done = firm.work(&GOOD);
        assert_eq!((done.units, done.missed, done.fees), (0.0, 2.0, 0.0));
        assert!(done.limits.contains(&(Limit::Goods, 1.0)));
        firm.stocks.put(Commodity::ManufacturedGoods, 1.5);
        let done = firm.work(&GOOD);
        assert_eq!((done.units, done.missed, done.fees), (1.5, 0.5, 0.0));
        assert!(done.limits.contains(&(Limit::Goods, 0.25)));
        assert_eq!(firm.stocks.get(Commodity::ManufacturedGoods).on_hand, 0.0);
        assert_eq!(firm.stocks.get(Commodity::ConsumerGoods).on_hand, 1.5);
    }

    #[test]
    fn a_full_store_stops_work() {
        let mut firm = firm(FirmKind::LightManufacturing);
        firm.stocks.prepare(firm.trade());
        firm.stocks.put(Commodity::IndustrialInputs, 10.0);
        firm.stocks.put(Commodity::ManufacturedGoods, 89.0);
        assert_eq!(firm.work(&GOOD).units, 1.0);
        assert_eq!(firm.stocks.get(Commodity::IndustrialInputs).on_hand, 9.0);
    }

    #[test]
    fn work_does_not_change_what_goods_cost() {
        let mut firm = firm(FirmKind::WholesaleLogistics);
        firm.stocks.prepare(firm.trade());
        firm.stocks.put(Commodity::ManufacturedGoods, 10.0);
        assert_eq!(firm.stocks.cost(firm.trade()), 160.0);
        assert_eq!(firm.work(&GOOD).units, 2.0);
        assert_eq!(firm.stocks.cost(firm.trade()), 160.0);
        assert!(firm.stocks.value(firm.trade()) > 160.0);
        firm.stocks.take(Commodity::ConsumerGoods, 2.0);
        assert_eq!(firm.stocks.cost(firm.trade()), 128.0);
    }

    #[test]
    fn only_goods_on_shelves_go_bad() {
        let mut shop = firm(FirmKind::RetailLocal);
        shop.spoil();
        assert_eq!(shop.stocks, Stocks::default());
        shop.stocks.put(Commodity::ConsumerGoods, 10.0);
        shop.spoil();
        assert_eq!(shop.stocks.get(Commodity::ConsumerGoods).on_hand, 9.9);
    }
}
