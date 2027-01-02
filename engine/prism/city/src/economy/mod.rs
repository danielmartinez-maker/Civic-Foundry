//! Businesses, jobs, goods and freight.

pub mod accounts;
pub mod banks;
pub mod business_network;
#[cfg(test)]
mod business_network_tests;
pub mod clusters;
mod directory;
pub mod equipment;
pub mod firms;
pub mod input_stock;
pub mod labor;
pub mod markets;
pub mod moving;
pub mod names;
pub mod orders;
pub(crate) mod private_research;
pub mod sector_books;
pub mod sectors;
pub mod stocks;
pub mod trucks;
pub mod warehouse;

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use prism_domain::appeals::SavedFreight as Freight;
use prism_domain::compat::city_save::SavedBusinesses;
use prism_domain::economy::{
    CargoStatus, Commodity, DispatchOrdering, Employment, Financials, FirmKind, FirmStatus,
    FirmZone, LoadingOverflow, OrderStatus, SavedAccounts, SavedCargo, SavedCargoToken,
    SavedEconomy, SavedFinancials, SavedFirm, SavedFirms, SavedGateway, SavedInventories,
    SavedStock, SavedTrade, Sector, Stock, Trouble, WarehouseAdmission,
};
use prism_domain::js_math::{MAX_SAFE_INTEGER, is_safe_integer};
use prism_domain::sectors::SectorBook;
use prism_world::drainage::Grid;
use serde::{Deserialize, Serialize};

use crate::Invalid;
use crate::buildings::Buildings;
use crate::college::know_how;
use crate::definitions::Definitions;
use crate::economy::accounts::{Account, Ledger, Verdict, WAGE_PER_JOB, profit, stocked, wear};
use crate::economy::clusters::{Cluster, Field, Trades};
use crate::economy::directory::Directory;
use crate::economy::firms::{
    Climate, FailureReason, Firm, JobGaps, OPENING_SCORE, OpenJobs, Premises, Trade,
    is_manufacturer, kind_for, opening_score, sure_opportunity, trade_for, zone_of,
};
use crate::economy::labor::{
    BySkill, Clearing, Hiring, LaborReport, Openings, Worker, Workers, clear, fill,
};
use crate::economy::markets::{Markets, Search};
use crate::economy::names::{FirmNumber, Partner, Place, ShipmentNumber, TruckNumber};
use crate::economy::orders::{Offer, Order, Orders, Supplier, save_partner};
use crate::economy::sector_books::{SectorBooks, count_shift};
use crate::economy::sectors::{Profile, SKILLS};
use crate::economy::stocks::{COMMODITIES, Conditions, GOODS, Goods, Output};
use crate::economy::trucks::{Bay, Ending, Shipment, Truck, Trucks, shipment_id, truck_id};
use crate::economy::warehouse::{ShelfHolds, is_warehouse};
use crate::ecs::{Shared, Workers as Cores};
use crate::emission_tax::EmissionRules;
use crate::homes::{Address, Incomes};
use crate::junctions::Junctions;
use crate::neighbors::Neighbors;
use crate::network::Network;
use crate::people::Job;
use crate::planner::Planner;
use crate::profit_tax::{Assessment, Forecast, ProfitRate};
use crate::road_groups::RoadGroups;
use crate::routes::{Board, Ends, Reach, Route};
use crate::service_demand::Site;
use crate::shortages::Surcharges;
use crate::specialties::Specialties;
use crate::subsidies::{Outlook, Support};
use crate::zones::ZoneKind;
use prism_domain::buildings::LotBuildingStatus;

const TICKS_PER_SHIFT: u64 = 50;
const TICKS_PER_ORDERS: u64 = 100;
/// When little else happens, as to find ways for all orders takes long. Homes leave in all ticks
/// that are odd.
const ORDERS_AT: u64 = 12;
const TICKS_PER_SETTLEMENT: u64 = 250;
/// Shifts and settlements come shortly before a month ends, so that all is made, sold and paid
/// when it does, and in a tick in which little else happens.
const BEFORE_MONTH_ENDS: u64 = 8;
/// If more firms than this are founded at once, they open in groups of so many, one group after
/// so many ticks. Only huge cities that are new have that many.
const FOUNDERS_AT_ONCE: usize = 2_500;
const TICKS_PER_GROUP: u64 = 4;

/// What shops sell to those who pass by, however many there are.
const LEAST_DEMAND: f64 = 0.1;
const UTILITIES_PER_JOB: f64 = 0.08;
const PENALTY_PER_MISSED_UNIT: f64 = 2.0;
/// Share of the cost of a way that firms book.
const BOOKED_ROUTE_SHARE: f64 = 0.1;
const QUANTITY_PER_WEIGHT: f64 = 10.0;

const SMALLEST_ORDER: f64 = 0.01;
const SMALLEST_EXPORT: f64 = 5.0;
const LARGEST_EXPORT: f64 = 10.0;
/// For how many orders to look for a sender at once.
const AT_ONCE: usize = 16;
/// Costs this close are a tie.
const TOLERANCE: f64 = 1e-9;

/// The same for all gateways. Nothing changes it.
const GATEWAY_CAPACITY: f64 = 60.0;
/// More than the last digits of a time on streets can be wrong by.
const ROUNDING: f64 = 1e-6;

/// Outstanding requests that have not yet been assigned a truck.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DispatchBacklog {
    pub orders: usize,
    pub oldest_age: Option<u64>,
}

/// A read-only report from the existing truck and order owners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FreightPressure {
    pub fleet_capacity: u64,
    pub active_trucks: usize,
    pub supplies: DispatchBacklog,
    pub exports: DispatchBacklog,
}

/// What firms need to know from elsewhere in each tick.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomyInput {
    /// Shares of what is needed.
    pub utility_ratio: f64,
    pub service_ratio: f64,
    /// The share of workers who are not ill.
    pub attendance: f64,
    /// How well people get around, from 0 to 1.
    pub person_accessibility: f64,
    pub tax_rate: f64,
    /// What factories do about dirty air, and pay for it.
    #[serde(skip)]
    pub emissions: EmissionRules,
    /// What people earn, which firms pay.
    #[serde(skip)]
    pub incomes: Incomes,
}

/// What a firm finds where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Locality {
    /// Shares of what is needed.
    pub utility_ratio: f64,
    pub service_ratio: f64,
    /// How well people get there, from 0 to 1.
    pub accessibility: f64,
    /// Whether a firm can open there. Nobody opens one in an abandoned building.
    pub is_usable: bool,
}

/// The city around the firms.
pub struct Surroundings<'a> {
    /// By cell, when `Economy::asks_about_places`. Other places are like the whole city.
    pub localities: &'a HashMap<usize, Locality>,
    /// What the area of a cell makes of taxes.
    pub tax_factor: &'a (dyn Fn(usize) -> f64 + Sync),
    pub network: &'a Network,
    pub groups: &'a RoadGroups,
    pub road_revision: u64,
    /// How long each carriageway takes, in ticks.
    pub costs: &'a [f64],
    /// Buildings in use, in no order that means anything.
    pub sites: &'a (dyn Fn() -> Vec<Site> + Sync),
    pub buildings: &'a Buildings,
    pub population: f64,
    /// How much more shops can sell because of visitors, from 1.
    pub visitor_spending: f64,
    /// How much people buy, of what they usually do.
    pub sales: f64,
    /// How much more goods from the region cost.
    pub surcharges: Surcharges,
    /// Other towns where firms could open.
    pub neighbors: Neighbors,
    /// Everyone who has a home, by building in the order of names.
    pub workers: &'a (dyn Fn() -> Vec<Worker> + Sync),
    /// How many of the residents work or look for work.
    pub workforce: u64,
    /// Residents who work for the city.
    pub civic_staff: u64,
    /// Those of them who work in healthcare and at schools.
    pub care_staff: u64,
    /// Workers who learned a trade at a college, and those who have a degree.
    pub graduates: [f64; 2],
    /// What firms pay of their profits.
    pub profit_rate: ProfitRate,
    /// What firms get from the city.
    pub support: Support,
    /// What the city is known for.
    pub specialties: &'a Specialties,
    /// How much more factories make thanks to research, from 1.
    pub research: f64,
    /// How much firms trust the mayor, from -1 to 1.
    pub trust: f64,
    /// How much of what a gateway could let in road works allow, by its cell. `None` for
    /// no limit.
    pub import_limits: &'a (dyn Fn(usize, f64) -> Option<f64> + Sync),
    /// Who helps with long work.
    pub cores: &'a Cores,
}

/// What a founder does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Choice {
    Open(Sector),
    Wait,
    /// It depends on how many people exactly are without work.
    Unknown,
}

/// What founders know of other firms.
#[derive(Clone)]
struct Sight {
    open: OpenJobs,
    clusters: Field,
}

impl Sight {
    /// A founder opens.
    fn see(&mut self, firm: &Firm, place: clusters::Place) {
        self.open.count(firm);
        self.clusters.add(place);
    }
}

/// What founders know of the city.
struct Views<'a> {
    climate: Climate,
    input: &'a EconomyInput,
    around: &'a Surroundings<'a>,
}

/// Sums since the city began.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Totals {
    imports: f64,
    exports: f64,
    import_value: f64,
    export_value: f64,
    formations: u64,
    closures: u64,
    industrial_output: f64,
    wholesale_throughput: f64,
    retail_sales: f64,
    freight_delay: f64,
    deliveries: u64,
    logistics_cost: f64,
    shipments: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Economy {
    grid: Grid,
    /// Decides which firms move into which buildings.
    seed: f64,
    firms: Directory,
    next_firm: u64,
    /// Where roads leave the map.
    gateways: BTreeSet<Place>,
    gateway_import_quotas: BTreeMap<Place, u32>,
    /// The roads that the gateways belong to. -1 for none.
    road_revision: i64,
    orders: Orders,
    trucks: Trucks,
    next_shipment: u64,
    totals: Totals,
    employment: Employment,
    ledger: Ledger,
    markets: Markets,
    books: SectorBooks,
    /// Buildings in use when firms were last settled.
    premises: Shared<HashMap<usize, Premises>>,
    definitions: &'static Definitions,
    /// The city's staff when jobs were last filled.
    civic_staff: u64,
    /// `None` until jobs are filled after loading.
    clearing: Option<Arc<Clearing>>,
    /// Jobs that the people do not know of yet.
    hired: Option<Vec<Option<Job>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GatewayQuotaRefusal {
    NoGateway,
    InvalidQuota,
}

impl Economy {
    /// `civic_staff` is how many residents work for the city.
    pub fn load(
        saved: SavedBusinesses,
        grid: Grid,
        network: &Network,
        buildings: &Buildings,
        sites: &[Site],
        civic_staff: u64,
        definitions: &'static Definitions,
    ) -> Result<Self, Invalid> {
        let has_accounts = saved.accounts.is_some();
        let economy = saved.economy;
        let seed = economy.firms.seed;
        if !is_safe_integer(seed) {
            return Err(Invalid("economy"));
        }
        let mut firms =
            load_firms(&economy.firms, &grid, buildings, definitions).ok_or(Invalid("economy"))?;
        load_stocks(economy.inventories.records, &mut firms).ok_or(Invalid("economy"))?;
        load_financials(economy.financials, &mut firms).ok_or(Invalid("economy"))?;
        let gateways = load_gateways(&economy.trade.gateways, &grid).ok_or(Invalid("economy"))?;
        let mut gateway_import_quotas = BTreeMap::new();
        for saved in economy.gateway_import_quotas {
            let gate = Place::read_gateway(&saved.gateway_id, &grid).ok_or(Invalid("economy"))?;
            if !gateways.contains(&gate)
                || network.junction_at(gate.cell(grid.width)).is_none()
                || !matches!(saved.units, 0 | 15 | 30 | 60)
                || gateway_import_quotas.insert(gate, saved.units).is_some()
            {
                return Err(Invalid("economy"));
            }
        }
        let orders = Orders::load(economy.orders, &grid)?;
        let trucks = Trucks::load(economy.freight_vehicles, &grid, network)?;
        let ledger = match saved.accounts {
            Some(accounts) => {
                let mut open: HashMap<_, _> = firms.iter_mut().collect();
                Ledger::load(accounts, |number| open.remove(&number))?
            }
            None => Ledger::default(),
        };
        // Firms can only have and move goods that the city knows.
        let is_known = |it| definitions.goods().get(it).is_some();
        let has_known_goods = |firm: &Firm| {
            let mut held = Commodity::ALL.into_iter();
            held.all(|it| is_known(it) || firm.stocks.0[it as usize].is_none())
        };
        if !firms.values().all(has_known_goods)
            || !orders.all().all(|order| is_known(order.commodity))
            || !(trucks.list().iter()).all(|truck| is_known(truck.shipment.commodity))
        {
            return Err(Invalid("economy"));
        }
        for firm in firms.values_mut().filter(|firm| firm.is_open()) {
            if has_accounts && firm.account.is_none() {
                return Err(Invalid("economy"));
            }
            let sector = firm.sector();
            let jobs = firm.job_capacity;
            firm.account
                .get_or_insert_with(|| Account::open(sector, jobs));
        }
        let totals = Totals {
            imports: economy.trade.cumulative_imports,
            exports: economy.trade.cumulative_exports,
            import_value: economy.trade.cumulative_import_value,
            export_value: economy.trade.cumulative_export_value,
            formations: economy.business_formations,
            closures: economy.business_closures,
            industrial_output: economy.industrial_output,
            wholesale_throughput: economy.wholesale_throughput,
            retail_sales: economy.retail_sales,
            freight_delay: economy.freight_delay_total,
            deliveries: economy.freight_deliveries,
            logistics_cost: economy.logistics_cost_total,
            shipments: economy.logistics_shipments,
        };
        let books = SectorBooks::load(economy.sectors, firms.values())?;
        let loaded = Self {
            grid,
            seed,
            firms: firms.into_values().collect(),
            next_firm: economy.firms.next_id,
            gateways,
            gateway_import_quotas,
            road_revision: economy.last_graph_revision,
            orders,
            trucks,
            next_shipment: economy.next_shipment_id,
            totals,
            employment: economy.employment,
            ledger,
            markets: Markets::load(economy.markets)?,
            books,
            premises: premises(sites).into(),
            definitions,
            civic_staff,
            clearing: None,
            hired: None,
        };
        loaded
            .are_shipments_consistent(&economy.inventories.cargo)
            .then_some(loaded)
            .ok_or(Invalid("economy"))
    }

    /// Whether each truck has its goods, and everyone in an order is there.
    fn are_shipments_consistent(&self, cargo: &[SavedCargo]) -> bool {
        let is_known = |partner: Partner| match partner {
            Partner::Firm(number) => self.firms.is_known(number),
            Partner::Gateway(place) => self.gateways.contains(&place),
        };
        let are_orders_known = self.orders.all().all(|order| {
            let is_firm_known = |number: FirmNumber| self.firms.is_known(number);
            // Old orders can name a gateway that is gone.
            let is_history = !order.is_active() && order.destination.gateway().is_some();
            (is_history || is_known(order.destination)) && order.exporter.is_none_or(is_firm_known)
        });
        let trucks = self.trucks.list();
        let are_trucks_known = trucks.iter().all(|truck| {
            let shipment = &truck.shipment;
            let order = self.orders.get(shipment.order);
            shipment.number.get() < self.next_shipment
                && is_known(shipment.from)
                && is_known(shipment.to)
                && order.is_some_and(|order| {
                    order.status == OrderStatus::Dispatched
                        && order.shipment == Some(shipment.number)
                        && order.destination == shipment.to
                        && order.commodity == shipment.commodity
                        && order.quantity == shipment.quantity
                        && order
                            .exporter
                            .is_none_or(|from| shipment.from == Partner::Firm(from))
                })
        });
        let sent = trucks.iter().map(|truck| cargo_of(&truck.shipment));
        let mut sent: HashMap<_, _> = sent
            .map(|token| (token.shipment_id.clone(), token))
            .collect();
        let has_all_cargo = sent.len() == trucks.len()
            && cargo.len() == trucks.len()
            && cargo
                .iter()
                .all(|cargo| sent.remove(&cargo.token.shipment_id).as_ref() == Some(&cargo.token));
        // A dispatched order must have exactly one live shipment. Inactive orders
        // retain historical assignment IDs, so do not require trucks for them.
        let dispatched = self
            .orders
            .active()
            .filter(|order| order.status == OrderStatus::Dispatched)
            .count();
        (1..=MAX_SAFE_INTEGER as u64).contains(&self.next_shipment)
            && dispatched == trucks.len()
            && are_orders_known
            && are_trucks_known
            && has_all_cargo
    }

    pub fn saved(&self, network: &Network) -> SavedEconomy {
        let totals = &self.totals;
        SavedEconomy {
            firms: SavedFirms {
                firms: self.firms.iter().map(|firm| self.save_firm(firm)).collect(),
                next_id: self.next_firm,
                seed: self.seed,
            },
            inventories: SavedInventories {
                records: self.firms.iter().flat_map(save_stocks).collect(),
                cargo: self.saved_cargo(),
            },
            trade: SavedTrade {
                gateways: self
                    .gateways
                    .iter()
                    .map(|&at| self.save_gateway(at))
                    .collect(),
                cumulative_imports: totals.imports,
                cumulative_exports: totals.exports,
                cumulative_import_value: totals.import_value,
                cumulative_export_value: totals.export_value,
            },
            orders: self.orders.saved(),
            freight_vehicles: self.trucks.saved(network),
            next_shipment_id: self.next_shipment,
            last_graph_revision: self.road_revision,
            financials: self
                .firms
                .iter()
                .filter_map(|firm| {
                    Some(SavedFinancials {
                        firm_id: firm_id(firm.number),
                        values: firm.financials?,
                    })
                })
                .collect(),
            business_formations: totals.formations,
            business_closures: totals.closures,
            industrial_output: totals.industrial_output,
            wholesale_throughput: totals.wholesale_throughput,
            retail_sales: totals.retail_sales,
            freight_delay_total: totals.freight_delay,
            freight_deliveries: totals.deliveries,
            logistics_cost_total: totals.logistics_cost,
            logistics_shipments: totals.shipments,
            employment: self.employment,
            markets: self.markets.saved(),
            sectors: self.books.saved(),
            gateway_import_quotas: self
                .gateway_import_quotas
                .iter()
                .map(
                    |(gate, &units)| prism_domain::economy::SavedGatewayImportQuota {
                        gateway_id: gate.gateway_id(),
                        units,
                    },
                )
                .collect(),
        }
    }

    /// What goods and work cost now.
    pub fn markets(&self) -> &Markets {
        &self.markets
    }

    /// What each sector had, got and used between the last two settlements.
    pub fn sectors(&self) -> &BTreeMap<Sector, SectorBook> {
        self.books.last()
    }

    /// The same since the last settlement.
    pub fn open_books(&self) -> BTreeMap<Sector, SectorBook> {
        self.books.with(self.firms.iter())
    }

    pub fn saved_accounts(&self) -> SavedAccounts {
        self.ledger.saved(self.firms.iter())
    }

    fn save_firm(&self, firm: &Firm) -> SavedFirm {
        SavedFirm {
            id: firm_id(firm.number),
            building_id: Address::new(firm.cell, self.grid.width).building_id(),
            zone: zone_of(firm.kind),
            archetype: firm.kind,
            status: firm.status,
            job_capacity: firm.job_capacity,
            filled_jobs: firm.filled_jobs,
            vacancies: firm.vacancies,
            productivity: firm.productivity,
            cash_health: firm.health,
            consecutive_loss_cycles: firm.loss_cycles,
            consecutive_recovery_cycles: firm.recovery_cycles,
            formation_tick: firm.formation_tick,
            closure_tick: firm.closure_tick,
            last_operating_margin: firm.margin,
            distress_reason: firm.trouble,
            trade: firm.trade().is_extra.then(|| firm.trade().id.to_owned()),
            equipment_shifts: firm.equipment_shifts,
        }
    }

    /// From now on, new firms can be in the lines of business that these have.
    pub(crate) fn follow_definitions(&mut self, definitions: &'static Definitions) {
        self.definitions = definitions;
    }

    /// The first firm of the right kind that has workers starts a trade.
    #[cfg(test)]
    pub(crate) fn take_up(&mut self, trade: &str) {
        let trade = self.definitions.trade(trade).unwrap();
        let mut firms = self.firms.iter_mut();
        let firm = firms.find(|it| it.filled_jobs > 0 && it.kind == trade.kind);
        let firm = firm.unwrap();
        (firm.trade, firm.stocks) = (trade, Default::default());
    }

    /// All goods in stock and on trucks of firms, less what came from the region and plus what
    /// went there, in units. Only the work of firms and decay change it.
    pub(crate) fn goods_accounted(&self) -> f64 {
        let stocks = self.firms.iter().flat_map(|it| &it.stocks.0).flatten();
        let stocks = stocks.fold(0.0, |sum, it| sum + it.on_hand);
        let sent = self.trucks.list().iter().map(|it| &it.shipment);
        let sent = sent.filter(|it| it.from.firm().is_some());
        let sent = sent.fold(0.0, |sum, it| sum + it.quantity);
        stocks + sent - self.totals.imports + self.totals.exports
    }

    /// What all accounts add up to, in cents.
    pub(crate) fn money(&self) -> i64 {
        let accounts = self.firms.iter().filter_map(|it| it.account.as_ref());
        accounts::sum(&self.ledger.balances) + accounts.map(|it| it.cash).sum::<i64>()
    }

    pub(crate) fn are_shipments_right(&self) -> bool {
        self.are_shipments_consistent(&self.saved_cargo())
    }

    /// Goods that come from nowhere.
    #[cfg(test)]
    pub(crate) fn plant_goods(&mut self, units: f64) {
        let mut stocks = self.firms.iter_mut().flat_map(|it| &mut it.stocks.0);
        let stock = stocks.find_map(Option::as_mut).unwrap();
        stock.on_hand += units;
    }

    /// What firms deal in here.
    pub fn goods(&self) -> &Goods {
        self.definitions.goods()
    }

    /// Whether goods come and go at a cell of the border, and how much in a cycle.
    pub fn gateway_capacity(&self, cell: usize) -> Option<f64> {
        let place = Place::of(cell, self.grid.width);
        self.gateways.contains(&place).then_some(GATEWAY_CAPACITY)
    }

    /// None for a missing gateway, Some(None) for the legacy/default booking rule.
    pub fn gateway_import_quota(&self, cell: usize) -> Option<Option<u32>> {
        if cell >= self.grid.len() {
            return None;
        }
        let gate = Place::of(cell, self.grid.width);
        self.gateways
            .contains(&gate)
            .then(|| self.gateway_import_quotas.get(&gate).copied())
    }

    pub(crate) fn set_gateway_import_quota(
        &mut self,
        cell: usize,
        units: Option<u32>,
    ) -> Result<(), GatewayQuotaRefusal> {
        if self.gateway_import_quota(cell).is_none() {
            return Err(GatewayQuotaRefusal::NoGateway);
        }
        if units.is_some_and(|n| !matches!(n, 0 | 15 | 30 | 60)) {
            return Err(GatewayQuotaRefusal::InvalidQuota);
        }
        let gate = Place::of(cell, self.grid.width);
        if let Some(units) = units {
            self.gateway_import_quotas.insert(gate, units);
        } else {
            self.gateway_import_quotas.remove(&gate);
        }
        Ok(())
    }

    /// Where goods come and go, and how much each can take in a cycle.
    pub fn gateways(&self) -> impl Iterator<Item = (Place, f64)> {
        self.gateways.iter().map(|&place| (place, GATEWAY_CAPACITY))
    }

    pub(crate) fn freight_dispatch_capacity(&self) -> u64 {
        self.trucks.dispatch_capacity()
    }

    pub(crate) fn expand_dispatch_capacity(&mut self, capacity: u64) {
        self.trucks.expand_dispatch_capacity(capacity);
    }

    pub fn dispatch_ordering(&self) -> DispatchOrdering {
        self.trucks.dispatch_ordering
    }

    pub(crate) fn set_dispatch_ordering(&mut self, ordering: DispatchOrdering) {
        self.trucks.dispatch_ordering = ordering;
    }

    pub fn loading_overflow(&self) -> LoadingOverflow {
        self.trucks.loading_overflow
    }

    pub(crate) fn set_loading_overflow(&mut self, overflow: LoadingOverflow) {
        self.trucks.loading_overflow = overflow;
    }

    /// The live fleet and waiting requests. No future arrival, extra trucks or cargo are invented.
    pub fn freight_pressure(&self, tick: u64) -> FreightPressure {
        let mut report = FreightPressure {
            fleet_capacity: self.trucks.dispatch_capacity(),
            active_trucks: self.trucks.list().len(),
            ..FreightPressure::default()
        };
        for order in self.orders.waiting() {
            let group = if order.destination.gateway().is_some() {
                &mut report.exports
            } else {
                &mut report.supplies
            };
            group.orders += 1;
            let age = tick.saturating_sub(order.created_tick);
            group.oldest_age = Some(group.oldest_age.map_or(age, |old| old.max(age)));
        }
        report
    }

    /// How many ticks late all deliveries so far came, and how many there were.
    pub fn freight(&self) -> Freight {
        Freight {
            delay: self.totals.freight_delay,
            deliveries: self.totals.deliveries,
        }
    }

    pub fn warehouse_admission(&self) -> WarehouseAdmission {
        self.trucks.warehouse_admission
    }

    pub(crate) fn set_warehouse_admission(&mut self, admission: WarehouseAdmission) {
        self.trucks.warehouse_admission = admission;
    }

    /// Lock the domestic index for newly departing firm-to-firm loads.
    pub fn domestic_price_lock(&self) -> bool {
        self.markets.domestic_price_lock
    }

    pub(crate) fn set_domestic_price_lock(&mut self, enabled: bool) {
        self.markets.domestic_price_lock = enabled;
    }

    pub fn receiving_window(&self) -> prism_domain::economy::ReceivingWindow {
        self.trucks.receiving_window
    }

    pub(crate) fn set_receiving_window(&mut self, window: prism_domain::economy::ReceivingWindow) {
        self.trucks.receiving_window = window;
    }

    /// Those on their way, in the order of their names.
    pub fn trucks(&self) -> impl Iterator<Item = &Truck> {
        self.trucks.named()
    }

    fn save_gateway(&self, place: Place) -> SavedGateway {
        let cell = place.cell(self.grid.width);
        let (x, y) = (cell % self.grid.width, cell / self.grid.width);
        SavedGateway {
            id: place.gateway_id(),
            node_id: format!("n:{x},{y}"),
            x: x as f64,
            y: y as f64,
            import_capacity: GATEWAY_CAPACITY,
            export_capacity: GATEWAY_CAPACITY,
            inbound_queue: 0.0,
            outbound_queue: 0.0,
            external_price_index: COMMODITIES.map(|commodity| (commodity, 1.0)).into(),
            external_demand_index: 1.0,
        }
    }

    fn saved_cargo(&self) -> Vec<SavedCargo> {
        let trucks = self.trucks.list().iter();
        let mut shipments: Vec<_> = trucks.map(|truck| &truck.shipment).collect();
        shipments.sort_by_key(|shipment| shipment.number);
        let cargo = shipments.into_iter().map(|shipment| SavedCargo {
            token: cargo_of(shipment),
            status: CargoStatus::InTransit,
        });
        cargo.collect()
    }

    /// The firm in a building, unless it closed.
    pub fn firm_at(&self, cell: usize) -> Option<&Firm> {
        self.firms.at_cell(cell)
    }

    /// How many trucks are on their way to and from a firm.
    pub fn shipments_of(&self, firm: &Firm) -> (usize, usize) {
        let firm = Partner::Firm(firm.number);
        let trucks = self.trucks.list().iter();
        let count = |end: fn(&Shipment) -> Partner| {
            let trucks = trucks.clone();
            trucks.filter(|it| end(&it.shipment) == firm).count()
        };
        (count(|it| it.to), count(|it| it.from))
    }

    pub fn firms(&self) -> impl Iterator<Item = &Firm> {
        self.firms.iter()
    }

    pub(crate) fn firm(&self, number: FirmNumber) -> Option<&Firm> {
        self.firms.get(number)
    }

    fn place(&self, firm: &Firm) -> clusters::Place {
        self.place_in(firm, firm.sector())
    }

    /// The same if the firm was in this sector.
    fn place_in(&self, firm: &Firm, sector: Sector) -> clusters::Place {
        place_of(firm, sector, self.grid.width)
    }

    /// Open firms whose trade can form clusters.
    fn trades(&self) -> Trades {
        let open = self.firms.iter().filter(|it| it.is_open());
        Trades::of(open.map(|it| self.place(it)))
    }

    /// Firms of one trade that are near each other, the largest cluster first.
    pub fn clusters(&self) -> Vec<Cluster> {
        clusters::clusters(&self.trades())
    }

    /// How good the cluster around an open firm is, from 0 to 1.
    pub fn cluster_strength(&self, firm: &Firm) -> f64 {
        self.trades().strength(&self.place(firm))
    }

    /// Lets firms pay the city for water, at a price for each job that is filled in a
    /// cell. Returns the cents.
    pub(crate) fn pay_for_water(
        &mut self,
        price: impl Fn(usize) -> f64,
        fee: impl Fn(usize) -> f64,
    ) -> i64 {
        let mut total = 0;
        for firm in self.firms.iter_mut().filter(|firm| firm.is_open()) {
            let due = price(firm.cell) * f64::from(firm.filled_jobs) + fee(firm.cell);
            let owed = firm.account.map_or(0, |it| it.debt);
            let paid = self.ledger.pay_for_water(firm, due);
            count_bill(&mut self.books, firm, owed, paid);
            total += paid;
        }
        total
    }

    /// Lets firms pay the city for sewage, at a price for each job that is filled in a
    /// cell. Returns the cents.
    pub(crate) fn pay_for_sewage(&mut self, price: impl Fn(usize) -> f64) -> i64 {
        let mut total = 0;
        for firm in self.firms.iter_mut().filter(|firm| firm.is_open()) {
            let due = price(firm.cell) * f64::from(firm.filled_jobs);
            let owed = firm.account.map_or(0, |it| it.debt);
            let paid = self.ledger.pay_for_sewage(firm, due);
            count_bill(&mut self.books, firm, owed, paid);
            total += paid;
        }
        total
    }

    /// What firms paid and owe altogether.
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn employment(&self) -> &Employment {
        &self.employment
    }

    /// See `Trucks::loads`.
    pub fn loads(&self, network: &Network) -> Vec<f64> {
        self.trucks.loads(network)
    }

    pub(crate) fn divert_trucks(
        &mut self,
        planner: &Planner,
        network: &Network,
        junctions: &Junctions,
    ) {
        self.trucks.divert(planner, network, junctions);
    }

    /// Whether goods are made, sold and spoiled in this tick, and not only moved.
    pub(crate) fn changes_goods(tick: u64) -> bool {
        (tick + BEFORE_MONTH_ENDS).is_multiple_of(TICKS_PER_SHIFT)
    }

    /// Whether firms settle their books in this tick.
    pub(crate) fn settles_books(tick: u64) -> bool {
        (tick + BEFORE_MONTH_ENDS).is_multiple_of(TICKS_PER_SETTLEMENT)
    }

    /// In how many ticks they do that again.
    pub fn ticks_to_settlement(tick: u64) -> u64 {
        TICKS_PER_SETTLEMENT - (tick + BEFORE_MONTH_ENDS) % TICKS_PER_SETTLEMENT
    }

    /// Whether it matters in this tick what single firms find where they are.
    pub(crate) fn asks_about_places(&self, tick: u64, buildings: &Buildings) -> bool {
        // All who are founded in a new city wait if they are many.
        let will_wait = || {
            let on_lots = buildings.on_lots().values();
            let places = on_lots.filter(|it| {
                it.status == LotBuildingStatus::Occupied
                    && it.definition.zone != ZoneKind::Residential
            });
            self.firms.count() == 0 && places.take(FOUNDERS_AT_ONCE + 1).count() > FOUNDERS_AT_ONCE
        };
        (Self::changes_goods(tick) && !will_wait()) || self.group_due(tick).is_some()
    }

    /// Everything that happens in a tick. Trucks wait their turn at `junctions`.
    /// `unload` is given the cell of a firm and the name of a truck that wants a bay.
    /// Returns the cents that firms paid as tax on their profits.
    pub fn run(
        &mut self,
        tick: u64,
        input: &EconomyInput,
        around: &Surroundings,
        junctions: &mut Junctions,
        unload: impl FnMut(usize, &str) -> Bay,
    ) -> i64 {
        let paid = self.ledger.flows.profit_tax;
        let is_shift = Self::changes_goods(tick);
        let known = OnceCell::new();
        let workers = || known.get_or_init(|| workers_of(input, around));
        if is_shift {
            for firm in self.firms.iter_mut() {
                let lost = firm.spoil();
                if lost > 0.0 {
                    self.books.of(firm.sector()).lost[Commodity::ConsumerGoods as usize] += lost;
                }
            }
        }
        self.find_gateways(around.network, around.road_revision);
        self.move_trucks(tick, around, junctions, unload);
        // How good they are for all firms that are open now, if known.
        let mut clusters = None;
        if Self::settles_books(tick) {
            let list = (around.workers)();
            let find_sites = || {
                let sites = (around.sites)();
                (premises(&sites), sites)
            };
            let find_people = || workers_from(list, input, around);
            let ((premises, sites), people) = around.cores.both(find_sites, find_people);
            // Nobody asked for them before.
            let _ = known.set(people);
            self.premises = premises.into();
            self.follow_buildings(&sites, tick, around.cores);
            // Those that open now are settled next time.
            let due = self.firms.iter();
            let due = due.filter(|firm| firm.is_open() && firm.formation_tick < tick);
            let due = due.map(|firm| firm.number).collect();
            if !self.is_rush(tick) {
                clusters = self.open_firms(input, &workers, around, None);
            }
            if self.settle_firms(due, tick, input.tax_rate, around) {
                clusters = None;
            }
            self.books.close(self.firms.iter());
        }
        if let Some(group) = self.group_due(tick) {
            self.open_firms(input, &workers, around, Some(group));
        }
        if is_shift {
            self.fill_jobs(tick, workers(), around);
            self.work(input, around, clusters);
            self.move_prices();
        } else if self.civic_staff != around.civic_staff {
            self.fill_jobs(tick, workers(), around);
        }
        if tick % TICKS_PER_ORDERS == ORDERS_AT {
            self.order_supplies(tick);
            self.offer_exports(tick, around);
            self.send_trucks(tick, around);
        }
        self.ledger.flows.profit_tax - paid
    }

    /// What firms would pay at this rate if their next books are like the last.
    pub(crate) fn forecast_profit_tax(&self, rate: ProfitRate) -> Forecast {
        let accounts = self.firms.iter().filter_map(|firm| firm.account.as_ref());
        let settled = accounts.filter(|account| account.settlements > 0);
        let mut forecast = Forecast::default();
        for account in settled {
            let mut lines = account.last;
            lines.profit_tax = 0;
            let Assessment { due, losses } =
                rate.assess(&lines, account.settlements, account.losses);
            forecast.firms += 1;
            forecast.payers += usize::from(due > 0);
            forecast.amount += due as f64 / 100.0;
            forecast.losses += losses as f64 / 100.0;
        }
        forecast
    }

    /// What firms would get with this support if their next books are like the last.
    pub(crate) fn forecast_subsidies(&self, support: Support) -> Outlook {
        let mut outlook = Outlook::default();
        for firm in self.firms.iter() {
            let Some(account) = firm.account.filter(|it| it.settlements > 0) else {
                continue;
            };
            let mut lines = account.last;
            lines.subsidy = 0;
            let due = support.due(&lines, firm.kind);
            if due <= 0 {
                continue;
            }
            let without = profit(&lines);
            outlook.firms += 1;
            outlook.amount += due as f64 / 100.0;
            outlook.rescued += usize::from(without < 0 && without + due >= 0);
        }
        outlook
    }

    /// Repairs what the roads have changed for firms.
    pub fn follow_roads(&mut self, network: &Network, revision: u64) {
        self.find_gateways(network, revision);
        let lost = self.trucks.follow_roads(network);
        // None of them arrived.
        self.end_shipments(lost, Surcharges::default());
    }

    /// Closes the firm in a building that is gone.
    pub fn forget_building(&mut self, cell: usize, tick: u64) {
        self.premises.remove(&cell);
        if let Some(number) = self.firm_at(cell).map(|firm| firm.number) {
            self.evict(number, tick);
        }
    }

    fn evict(&mut self, number: FirmNumber, tick: u64) {
        let Some(firm) = self.firms.get_mut(number) else {
            return;
        };
        let was_open = firm.is_open();
        firm.close(tick, Trouble::Removed);
        self.wind_up(number, was_open);
        self.cancel_orders(&HashSet::from([number]));
    }

    fn find_gateways(&mut self, network: &Network, revision: u64) {
        if self.road_revision == revision as i64 {
            return;
        }
        self.road_revision = revision as i64;
        let junctions = network.junctions().iter();
        let places = junctions.map(|junction| Place::of(junction.cell, self.grid.width));
        self.gateways = places.filter(|it| it.is_on_border(&self.grid)).collect();
        self.gateway_import_quotas
            .retain(|gate, _| self.gateways.contains(gate));

        let gateways = self.gateways.clone();
        let is_gone = |partner: Partner| {
            let gateway = partner.gateway();
            gateway.is_some_and(|place| !gateways.contains(&place))
        };
        let lost = self
            .trucks
            .remove_if(|truck| is_gone(truck.shipment.from) || is_gone(truck.shipment.to));
        for shipment in lost {
            self.return_goods(&shipment);
            self.orders.retry(shipment.order);
        }
        self.orders.cancel_if(|order| is_gone(order.destination));
    }

    /// Goods go back to the firm that sent them.
    fn return_goods(&mut self, shipment: &Shipment) {
        let sender = shipment.from.firm();
        if let Some(firm) = sender.and_then(|number| self.firms.get_mut(number)) {
            firm.stocks.put(shipment.commodity, shipment.quantity);
            let flows = self.books.of(firm.sector());
            flows.came[shipment.commodity as usize] += shipment.quantity;
        }
    }

    fn move_trucks(
        &mut self,
        tick: u64,
        around: &Surroundings,
        junctions: &mut Junctions,
        mut unload: impl FnMut(usize, &str) -> Bay,
    ) {
        let firms = &self.firms;
        let arrive = |number, truck: TruckNumber| {
            let firm = firms.get(number).filter(|firm| !firm.is_closed());
            firm.map_or(Bay::None, |firm| unload(firm.cell, &truck_id(truck)))
        };
        let endings = (self.trucks).step(around.network, junctions, around.costs, tick, arrive);
        self.end_shipments(endings, around.surcharges);
    }

    fn end_shipments(&mut self, endings: Vec<Ending>, surcharges: Surcharges) {
        for Ending { shipment, lateness } in endings {
            let Some(lateness) = lateness else {
                self.return_goods(&shipment);
                self.orders.retry(shipment.order);
                continue;
            };
            let Shipment {
                commodity,
                quantity,
                ..
            } = shipment;
            let mut value = quantity * self.definitions.goods().price(commodity);
            let (from, to) = (shipment.from.gateway(), shipment.to.gateway());
            value *= if from.or(to).is_some() {
                self.markets.region[commodity as usize]
            } else {
                shipment
                    .locked_index
                    .unwrap_or(self.markets.goods[commodity as usize])
            };
            if from.is_some() {
                value *= 1.0 + surcharges[commodity as usize];
                self.markets.bought[commodity as usize] += quantity;
            }
            if to.is_some() {
                self.markets.bought[commodity as usize] -= quantity;
            }
            match shipment.from {
                Partner::Firm(number) => {
                    if let Some(firm) = self.firms.get_mut(number) {
                        firm.book().revenue += value;
                    }
                }
                Partner::Gateway(_) => {
                    self.totals.imports += quantity;
                    self.totals.import_value += value;
                }
            }
            match shipment.to {
                Partner::Firm(number) => {
                    if let Some(firm) = self.firms.get_mut(number) {
                        firm.stocks.put(commodity, quantity);
                        self.books.of(firm.sector()).came[commodity as usize] += quantity;
                        firm.book().input_cost += value;
                    }
                }
                Partner::Gateway(_) => {
                    self.totals.exports += quantity;
                    self.totals.export_value += value;
                }
            }
            self.orders.deliver(shipment.order);
            self.totals.freight_delay += lateness;
            self.totals.deliveries += 1;
        }
    }

    /// Whether a firm failed in a building so lately that nobody else moves in.
    fn holds_premises(&self, firm: &Firm, tick: u64) -> bool {
        let premises = self.premises.get(&firm.cell);
        premises.is_some_and(|premises| firm.was_in(premises))
            && (firm.failure(tick)).is_some_and(|failure| tick < failure.relet_tick)
    }

    /// Closes firms without a building, and lets founders look at empty ones.
    fn follow_buildings(&mut self, sites: &[Site], tick: u64, cores: &Cores) {
        let is_business = |site: &&Site| site.definition.zone != ZoneKind::Residential;
        let eligible: Vec<_> = sites.iter().filter(is_business).collect();
        let mut cells: Vec<_> = eligible.iter().map(|site| site.cell).collect();
        // Mostly they are in this order already.
        cells.sort_unstable();
        let mut taken = HashSet::new();
        let mut homeless = Vec::new();
        for firm in self.firms.iter() {
            if firm.is_closed() {
                if self.holds_premises(firm, tick) {
                    taken.insert(firm.cell);
                }
            } else if cells.binary_search(&firm.cell).is_ok() {
                taken.insert(firm.cell);
            } else {
                homeless.push(firm.number);
            }
        }
        let free = eligible.iter().filter(|site| !taken.contains(&site.cell));
        let mut free: Vec<_> = free.collect();
        let width = self.grid.width;
        free.sort_unstable_by_key(|site| Place::of(site.cell, width).rank());
        let free: Vec<_> = free.into_iter().zip(self.next_firm..).collect();
        self.next_firm += free.len() as u64;
        let seed = self.seed as i64 as u32;
        let trades = cores.each(&free, |(site, _)| {
            let name = Address::new(site.cell, self.grid.width).building_id();
            let kind = kind_for(&name, site.definition, seed);
            trade_for(&name, kind, self.definitions, seed)
        });
        let new = free.into_iter().zip(trades);
        let new = new.map(|((site, number), trade)| {
            Firm::forming_in(FirmNumber::new(number), site.cell, trade, tick)
        });
        self.firms.add(new);
        for number in homeless {
            self.evict(number, tick);
        }
    }

    /// Founders open where goods can come from outside, and chances are good.
    fn open_firms<'a>(
        &mut self,
        input: &EconomyInput,
        workers: &impl Fn() -> &'a Workers,
        around: &Surroundings,
        group: Option<usize>,
    ) -> Option<Field> {
        let gateways = self.gateways.iter();
        let connected: HashSet<_> = gateways
            .filter_map(|place| around.groups.at(place.cell(self.grid.width)))
            .collect();
        let climate = Climate {
            utility_ratio: input.utility_ratio,
            employment: match self.employment.workforce {
                0 => 1.0,
                _ => f64::max(0.0, 1.0 - self.employment.unemployment_rate),
            },
            accessibility: input.person_accessibility,
            local_demand: self.shoppers(around),
            tax_rate: around.neighbors.felt_by_firms(input.tax_rate),
            profit_tax: around.profit_rate.deterrence(),
            subsidy: 0.0,
            cluster: 0.0,
            trust: around.trust,
        };
        let is_connected = |cell: usize| {
            let groups = around.groups.beside(cell);
            groups.iter().any(|group| connected.contains(group))
        };
        let founders = self.firms.iter();
        let founders = founders.filter(|firm| {
            firm.status == FirmStatus::Forming
                && is_connected(firm.cell)
                && locality_of(firm.cell, input, around).is_usable
        });
        let founders = founders.map(|firm| firm.number);
        let founders: Vec<_> = match group {
            None => founders.collect(),
            Some(group) => group_of(founders.collect(), group),
        };
        if founders.is_empty() {
            return None;
        }
        let workers = workers();
        let mut sight = Sight {
            open: OpenJobs::of(self.firms.iter()),
            clusters: Field::of(self.trades(), self.grid.width, self.grid.height),
        };
        let see = Views {
            climate,
            input,
            around,
        };
        let place = |firm: &Firm| self.place_of(firm, around);
        let firms = self.firms.iter();
        let mut openings = Openings::new(firms, workers, civic(around), place, around.cores);
        for number in founders {
            let firm = &self.firms[number];
            let mut choice = self.choice(firm, &openings.idle_between(), &sight, &see);
            if choice == Choice::Unknown {
                let idle = openings.idle();
                choice = self.choice(firm, &[idle; 2], &sight, &see);
            }
            let Choice::Open(sector) = choice else {
                continue;
            };
            openings.add(firm, self.place_of(firm, around));
            sight.see(firm, self.place_in(firm, sector));
            self.open(number, sector);
        }
        Some(sight.clusters)
    }

    /// Which group opens in this tick, counted from the last settlement, if there was one.
    fn group_due(&self, tick: u64) -> Option<usize> {
        let since = TICKS_PER_SETTLEMENT - Self::ticks_to_settlement(tick);
        let is_due = since > 0 && since.is_multiple_of(TICKS_PER_GROUP) && since <= tick;
        let group = is_due.then(|| (since / TICKS_PER_GROUP - 1) as usize);
        group.filter(|_| self.is_rush(tick - since))
    }

    /// Whether so many firms were founded at this tick that they open in groups.
    fn is_rush(&self, founded: u64) -> bool {
        if self.firms.count() <= FOUNDERS_AT_ONCE {
            return false;
        }
        let new = self.firms.iter().filter(|it| it.formation_tick == founded);
        new.count() > FOUNDERS_AT_ONCE
    }

    fn open(&mut self, founder: FirmNumber, sector: Sector) {
        self.totals.formations += 1;
        if let Some(founder) = self.firms.get_mut(founder) {
            founder.open(sector);
            let flows = self.books.of(sector);
            flows.jobs_opened += u64::from(founder.job_capacity);
            flows.bought += founder.account.map_or(0, |it| it.equipment);
        }
    }

    /// What a founder does if so many people are without work, at least and at most.
    fn choice(&self, firm: &Firm, idle: &[[u64; SKILLS]; 2], sight: &Sight, see: &Views) -> Choice {
        let Views {
            climate,
            input,
            around,
        } = see;
        let locality = locality_of(firm.cell, input, around);
        let cluster = |sector| {
            let us = self.place_in(firm, sector);
            // A trade can be known without any firm nearby.
            f64::max(sight.clusters.strength(&us), around.specialties.of(sector))
        };
        let sure = sure_opportunity(firm, &sight.open, idle, around.population, cluster);
        let Some((sector, chances)) = sure else {
            return Choice::Unknown;
        };
        let climate = Climate {
            utility_ratio: locality.utility_ratio,
            accessibility: locality.accessibility,
            tax_rate: climate.tax_rate * (around.tax_factor)(firm.cell),
            cluster: cluster(sector),
            subsidy: around.support.attraction(firm.kind),
            ..*climate
        };
        match chances.map(|chance| opening_score(&climate, chance) >= OPENING_SCORE) {
            [true, true] => Choice::Open(sector),
            [false, false] => Choice::Wait,
            _ => Choice::Unknown,
        }
    }

    /// Tells whether any of them closed.
    fn settle_firms(
        &mut self,
        due: Vec<FirmNumber>,
        tick: u64,
        tax_rate: f64,
        around: &Surroundings,
    ) -> bool {
        let (profit_rate, support) = (&around.profit_rate, &around.support);
        let mut closed = HashSet::new();
        for number in due {
            let Some(firm) = self.firms.get_mut(number) else {
                continue;
            };
            let tax_rate = tax_rate * (around.tax_factor)(firm.cell);
            let mut values = firm.financials.unwrap_or_default();
            let bought = values;
            // Only goods that are gone are a cost.
            values.input_cost -= stocked(firm) as f64 / 100.0;
            values.tax_cost = values.revenue * f64::max(0.0, tax_rate);
            values.operating_margin = values.revenue
                - values.input_cost
                - values.wage_cost
                - values.utility_cost
                - values.water_cost
                - values.sewage_cost
                - values.emission_cost
                - values.tax_cost
                - values.logistics_cost
                - values.shortage_penalty;
            values.operating_margin += values.wage_cost * support.share_for(firm.kind);
            let settlements = firm.account.map_or(0, |account| account.settlements);
            if values.operating_margin > 0.0 {
                values.operating_margin *= 1.0 - profit_rate.share_after(settlements);
            }
            let before = firm.account;
            let interest = banks::interest_in(self.books.last(), firm.sector());
            let verdict =
                (self.ledger).settle(firm, &bought, tax_rate, profit_rate, support, interest);
            count_settlement(&mut self.books, firm, before);
            firm.judge(&values, tick);
            match verdict {
                Verdict::Insolvent => firm.close(tick, Trouble::Insolvent),
                Verdict::Solvent(jobs) if !firm.is_closed() && jobs != firm.job_capacity => {
                    let flows = self.books.of(firm.sector());
                    flows.jobs_opened += u64::from(jobs.saturating_sub(firm.job_capacity));
                    flows.jobs_closed += u64::from(firm.job_capacity.saturating_sub(jobs));
                    firm.job_capacity = jobs;
                    firm.filled_jobs = firm.filled_jobs.min(jobs);
                    firm.vacancies = jobs - firm.filled_jobs;
                }
                Verdict::Solvent(_) => {}
            }
            if firm.is_closed() {
                self.wind_up(number, true);
                closed.insert(number);
            } else {
                firm.financials = Some(Financials::default());
            }
        }
        // To look through all orders takes long, so that is done once for all firms.
        if !closed.is_empty() {
            self.cancel_orders(&closed);
        }
        !closed.is_empty()
    }

    /// Cancels what closed firms ordered or were to send.
    fn cancel_orders(&mut self, closed: &HashSet<FirmNumber>) {
        let is_closed = |number: Option<FirmNumber>| number.is_some_and(|it| closed.contains(&it));
        self.orders
            .cancel_if(|order| is_closed(order.destination.firm()) || is_closed(order.exporter));
    }

    /// Ends the business of a closed firm, but for its orders.
    fn wind_up(&mut self, number: FirmNumber, was_open: bool) {
        let us = Partner::Firm(number);
        let ours = self
            .trucks
            .remove_if(|truck| truck.shipment.from == us || truck.shipment.to == us);
        for shipment in ours {
            self.return_goods(&shipment);
            self.orders.cancel(shipment.order);
        }
        if let Some(firm) = self.firms.get_mut(number) {
            let flows = self.books.of(firm.sector());
            for (lost, stock) in flows.lost.iter_mut().zip(firm.stocks.0) {
                *lost += stock.map_or(0.0, |it| f64::max(0.0, it.on_hand));
            }
            firm.stocks = Default::default();
            firm.financials = None;
            if let Some(account) = firm.account.take() {
                let repaid = account.debt.min(account.cash);
                flows.repaid += repaid;
                flows.written_off += account.debt - repaid;
                flows.paid_out += account.cash - repaid;
                flows.scrapped += account.equipment;
                flows.jobs_closed += u64::from(firm.job_capacity);
                self.ledger.close(account);
            }
        }
        self.totals.closures += u64::from(was_open);
    }

    /// The column and row of a firm that still has its building.
    fn place_of(&self, firm: &Firm, around: &Surroundings) -> Option<(usize, usize)> {
        let width = self.grid.width;
        let is_there = around.buildings.on_lots().contains_key(&firm.cell);
        is_there.then_some((firm.cell % width, firm.cell / width))
    }

    /// Whether the firm with this number has workers.
    pub(crate) fn is_open(&self, number: u64) -> bool {
        let firm = self.firms.get(FirmNumber::new(number));
        firm.is_some_and(Firm::is_open)
    }

    /// Whether a firm with this number is or was there.
    pub(crate) fn knows_firm(&self, number: u64) -> bool {
        number < self.next_firm
    }

    /// What everyone does since jobs were last filled, in the order of the workers. Only once.
    pub(crate) fn take_hired(&mut self) -> Option<Vec<Option<Job>>> {
        self.hired.take()
    }

    /// Finds people for the jobs that are filled, in a save that does not know who has them.
    pub(crate) fn staff(
        &self,
        workers: Vec<Worker>,
        place: impl Fn(usize) -> (usize, usize) + Sync,
    ) -> Vec<Option<Job>> {
        let civic = self.civic_staff;
        fill(self.firms.iter(), workers, civic, |firm| {
            Some(place(firm.cell))
        })
    }

    fn fill_jobs(&mut self, tick: u64, workers: &Workers, around: &Surroundings) {
        let mut clearing = clear(
            self.firms.iter(),
            workers,
            civic(around),
            |firm| self.place_of(firm, around),
            tick,
            around.cores,
        );
        clearing.report.by_occupation.care_education = around.care_staff.min(civic(around));
        for (&number, hiring) in &clearing.firms {
            if let Some(firm) = self.firms.get_mut(number) {
                let filled = hiring.filled;
                firm.filled_jobs = (filled.low + filled.mid + filled.high) as u32;
                firm.vacancies = firm.job_capacity - firm.filled_jobs;
            }
        }
        self.civic_staff = around.civic_staff;
        self.employment = clearing.employment;
        let jobs = std::mem::take(&mut clearing.jobs);
        self.hired = workers.changes(&jobs).then_some(jobs);
        self.clearing = Some(clearing.into());
    }

    /// The shops that are open, counted in those of the usual size with all their staff.
    /// Nobody can buy much from the others.
    fn shops(&self) -> f64 {
        let shops = self.firms.iter();
        let shops = shops.filter(|it| it.is_open() && it.kind == FirmKind::RetailLocal);
        shops
            .map(|it| f64::from(it.filled_jobs) / f64::from(it.trade().jobs))
            .sum()
    }

    /// How many jobs firms offer, compared to what the city needs.
    pub fn job_gaps(&self, population: f64) -> JobGaps {
        firms::job_gaps(self.firms.iter(), population)
    }

    /// How much each shop can sell, compared to a small town. People buy less if it is dear.
    fn shoppers(&self, around: &Surroundings) -> f64 {
        local_demand(around.population, self.shops())
            * around.visitor_spending
            * around.sales
            * self.markets.appetite()
    }

    fn work(&mut self, input: &EconomyInput, around: &Surroundings, clusters: Option<Field>) {
        let conditions = Conditions {
            utility_ratio: input.utility_ratio,
            service_ratio: input.service_ratio,
            attendance: input.attendance,
            local_demand: self.shoppers(around),
            know_how: self.know_how(),
            cluster: 1.0,
        };
        let trades = match &clusters {
            Some(_) => Trades::default(),
            None => self.trades(),
        };
        let goods = self.markets.goods;
        let holds = self.warehouse_holds();
        let width = self.grid.width;
        let work = |firm: &mut Firm| {
            let place = place_of(firm, firm.sector(), width);
            let strength = match &clusters {
                Some(clusters) => clusters.strength_for(&place),
                None => trades.strength(&place),
            };
            let research = match firms::zone_of(firm.kind) {
                FirmZone::Industrial => around.research,
                FirmZone::Commercial => 1.0,
            };
            let cluster = clusters::boost(strength) * around.specialties.boost(firm.sector());
            let locality = locality_of(firm.cell, input, around);
            let had = Commodity::ALL.map(|it| firm.stocks.get(it).on_hand);
            let conditions = Conditions {
                utility_ratio: locality.utility_ratio,
                service_ratio: locality.service_ratio,
                cluster: cluster * research,
                ..conditions
            };
            let held = holds
                .as_ref()
                .zip(firm.trade().produces)
                .map_or(0.0, |(holds, made)| {
                    holds.at(firm.number, made.commodity).held()
                });
            let output = if held > 0.0 {
                firm.work_with_shelf_hold(&conditions, held)
            } else {
                firm.work(&conditions)
            };
            let jobs = f64::from(firm.filled_jobs);
            let sales = match firm.trade().produces {
                None => {
                    let commodity = firm.trade().consumes.commodity;
                    output.units
                        * firm.trade().goods.shop_price(commodity)
                        * goods[commodity as usize]
                }
                Some(_) => 0.0,
            };
            let produced = output.units;
            let made = Made {
                industrial: is_manufacturer(firm.kind).then_some(produced),
                wholesale: firm.trade().produces.map(|_| produced),
                retail: sales,
                had,
                output,
            };
            let sales = sales + output.fees;
            let (filters, emission_tax) = if is_manufacturer(firm.kind) {
                let rules = &input.emissions;
                let places = firm.job_capacity;
                (rules.filter_cost(places), rules.tax(places))
            } else {
                (0.0, 0.0)
            };
            let wages = input.incomes.wage_cost(Profile::of(firm.sector()));
            let book = firm.book();
            book.wage_cost += jobs * WAGE_PER_JOB * wages;
            book.utility_cost +=
                jobs * UTILITIES_PER_JOB * (2.0 - locality.utility_ratio.clamp(0.0, 1.0));
            book.utility_cost += jobs * filters;
            book.emission_cost += jobs * emission_tax;
            book.shortage_penalty += output.missed * PENALTY_PER_MISSED_UNIT;
            book.revenue += sales;
            made
        };
        let open = self.firms.iter_mut().filter(|firm| firm.is_open());
        let mut open: Vec<_> = open.collect();
        let made = around.cores.change(&mut open, |_, firm| Some(work(firm)));
        // The order matters for the sums.
        let totals = &mut self.totals;
        for (firm, made) in open.iter().zip(made) {
            count_shift(self.books.of(firm.sector()), firm, &made.had, &made.output);
            if let Some(units) = made.industrial {
                totals.industrial_output += units;
            } else if let Some(units) = made.wholesale {
                totals.wholesale_throughput += units;
            }
            totals.retail_sales += made.retail;
        }
    }

    /// What firms hold of each good, and what they would like to.
    pub fn stock_levels(&self) -> [[f64; 2]; GOODS] {
        let mut stocks = [[0.0; 2]; GOODS];
        for firm in self.firms.iter().filter(|firm| firm.is_open()) {
            for (commodity, sums) in Commodity::ALL.into_iter().zip(&mut stocks) {
                let stock = firm.stocks.get(commodity);
                sums[0] += f64::max(0.0, stock.on_hand);
                sums[1] += stock.target_stock;
            }
        }
        stocks
    }

    /// Lets prices and wages follow what firms had and looked for this month.
    fn move_prices(&mut self) {
        let stocks = self.stock_levels();
        let work = self.clearing.as_ref().map_or_else(Default::default, |it| {
            let report = &it.report;
            let list = |it: BySkill| [it.low, it.mid, it.high];
            let [supply, jobs, filled] = [report.supply, report.jobs, report.filled].map(list);
            std::array::from_fn(|skill| Search {
                open: jobs[skill].saturating_sub(filled[skill]),
                idle: it.idle[skill],
                jobs: jobs[skill],
                people: supply[skill],
            })
        });
        self.markets.pass_month(stocks, work);
    }

    fn order_supplies(&mut self, tick: u64) {
        let inbound = self.orders.inbound();
        let limits = self.warehouse_admission().is_limited();
        for firm in self.firms.iter_mut().filter(|firm| firm.is_open()) {
            let trade = firm.trade();
            firm.stocks.prepare(trade);
            let commodity = trade.consumes.commodity;
            let stock = firm.stocks.get(commodity);
            let coming = inbound.get(&(firm.number, commodity));
            let target = if limits && is_warehouse(firm) {
                stock.target_stock.min(stock.storage_capacity)
            } else {
                stock.target_stock
            };
            let missing = target - stock.on_hand - coming.copied().unwrap_or(0.0);
            if missing > SMALLEST_ORDER {
                let us = Partner::Firm(firm.number);
                self.orders.add(commodity, missing, us, None, tick);
            }
        }
    }

    /// Manufacturers sell what they have left through the nearest gateway.
    fn offer_exports(&mut self, tick: u64, around: &Surroundings) {
        let exporters: HashSet<_> = self
            .orders
            .active()
            .filter_map(|order| order.exporter)
            .collect();
        let ends = self.gateways.iter();
        let ends = ends.filter_map(|gate| around.network.junction_at(gate.cell(self.grid.width)));
        let ends = around.network.ends(ends);
        for firm in self.firms.iter() {
            let commodity = firm.trade().sells();
            let stock = firm.stocks.get(commodity);
            let surplus = stock.on_hand - f64::max(SMALLEST_EXPORT, stock.target_stock);
            let is_exporting = firm.status == FirmStatus::Operating
                && is_manufacturer(firm.kind)
                && !exporters.contains(&firm.number)
                && surplus >= SMALLEST_EXPORT;
            if !is_exporting {
                continue;
            }
            let drives: Vec<_> = self
                .doors(firm.cell, around.network)
                .into_iter()
                .map(|start| Drives::from(start, &ends, around.network, around.costs))
                .collect();
            let mut best: Option<(Place, f64)> = None;
            for &gateway in &self.gateways {
                let end = around.network.junction_at(gateway.cell(self.grid.width));
                let costs = drives.iter().filter_map(|drives| drives.times[end?]);
                for cost in costs {
                    let is_better = best.is_none_or(|(known, least)| {
                        cost < least - TOLERANCE
                            || ((cost - least).abs() <= TOLERANCE && gateway < known)
                    });
                    if is_better {
                        best = Some((gateway, cost));
                    }
                }
            }
            if let Some((gateway, _)) = best {
                let quantity = f64::min(LARGEST_EXPORT * around.sales, surplus);
                let to = Partner::Gateway(gateway);
                self.orders
                    .add(commodity, quantity, to, Some(firm.number), tick);
            }
        }
    }

    /// Junctions beside a building, in the order of their names.
    fn doors(&self, cell: usize, network: &Network) -> Vec<usize> {
        if !self.premises.contains_key(&cell) {
            return Vec::new();
        }
        let mut sides: Vec<_> = self
            .grid
            .sides(cell)
            .filter_map(|side| {
                let place = Place::of(side, self.grid.width);
                Some((place, network.junction_at(side)?))
            })
            .collect();
        sides.sort_unstable_by_key(|(place, _)| *place);
        sides.into_iter().map(|(_, junction)| junction).collect()
    }

    fn doors_of(&self, partner: Partner, network: &Network) -> Vec<usize> {
        match partner {
            Partner::Firm(number) => self.doors(self.firms[number].cell, network),
            Partner::Gateway(place) => {
                let junction = network.junction_at(place.cell(self.grid.width));
                junction.into_iter().collect()
            }
        }
    }

    /// Finds a sender for every order that waits, the most urgent first.
    fn send_trucks(&mut self, tick: u64, around: &Surroundings) {
        let mut waiting: Vec<_> = self.orders.waiting().copied().collect();
        if waiting.is_empty() || !self.trucks.can_send() {
            return;
        }
        let order = self.dispatch_ordering();
        waiting.sort_by(|a, b| {
            let priority = || b.priority.total_cmp(&a.priority);
            match order {
                DispatchOrdering::SupplyFirst => priority(),
                DispatchOrdering::OldestFirst => a
                    .created_tick
                    .cmp(&b.created_tick)
                    .then_with(priority)
                    .then_with(|| a.number.cmp(&b.number)),
                DispatchOrdering::LargestFirst => b
                    .quantity
                    .total_cmp(&a.quantity)
                    .then_with(priority)
                    .then_with(|| a.number.cmp(&b.number)),
            }
        });
        let mut suppliers = SupplierIndex::new(&self.firms, &waiting);
        self.send_waiting(tick, around, &waiting, &mut suppliers);
    }

    fn send_waiting(
        &mut self,
        tick: u64,
        around: &Surroundings,
        waiting: &[Order],
        suppliers: &mut SupplierIndex,
    ) {
        let network = around.network;
        let mut holds = self.warehouse_holds();
        // A partner's frontage cannot change during this dispatch round.
        let mut frontages = HashMap::new();
        let doors: Vec<_> = waiting
            .iter()
            .map(|order| {
                frontages
                    .entry(order.destination)
                    .or_insert_with(|| self.doors_of(order.destination, network))
                    .clone()
            })
            .collect();
        let ends = network.ends(doors.iter().flatten().copied());
        // Nobody takes less time for a cell.
        let fastest = around.costs.iter().copied().fold(f64::INFINITY, f64::min);
        // From each junction, once someone needs it.
        let mut drives: Vec<Option<Drives>> = Vec::new();
        drives.resize_with(network.junctions().len(), || None);
        let gateways = self.gateways.iter();
        let mut limits: HashMap<_, _> = gateways
            .filter_map(|gateway| {
                let cell = gateway.cell(self.grid.width);
                let quota = self
                    .gateway_import_quotas
                    .get(gateway)
                    .copied()
                    .map(f64::from);
                let limit =
                    (around.import_limits)(cell, quota.unwrap_or(GATEWAY_CAPACITY)).or(quota)?;
                Some((cell, limit))
            })
            .collect();
        let jobs: Vec<_> = waiting
            .iter()
            .zip(&doors)
            // Shelves only fill up, so nobody can send more to a full one later.
            .filter(|(order, doors)| !doors.is_empty() && self.has_shelf(order, holds.as_ref()))
            .collect();
        let goods = self.definitions.goods();
        // What the cheapest way could cost for each offer, the least first. To look how far
        // trucks drive takes long, and nobody has to for those that cannot be cheaper.
        let rank = |(order, doors): (&Order, &[usize]),
                    offers: Vec<Offer>,
                    times: &[Option<f64>],
                    drives: &[Option<Drives>],
                    frontages: &HashMap<Partner, Vec<usize>>| {
            let ranked = offers.into_iter().enumerate().filter_map(|(at, offer)| {
                let starts = frontages[&offer.from].iter();
                let cells = starts.clone().flat_map(|&start| {
                    let ends = doors.iter();
                    ends.map(move |&end| network.distance(start, end))
                });
                let cells = cells.fold(f64::INFINITY, f64::min);
                let known = starts.map(|&start| match &drives[start] {
                    Some(drives) => doors
                        .iter()
                        .filter_map(|&end| drives.times[end])
                        .fold(f64::INFINITY, f64::min),
                    None => times[start].unwrap_or(f64::INFINITY),
                });
                // Without a time, no truck can drive from there.
                let time = known.fold(f64::INFINITY, f64::min);
                time.is_finite().then(|| {
                    // Sums in another order have other last digits.
                    let time = time * (1.0 - ROUNDING) - ROUNDING;
                    let least = f64::max(cells * fastest, time);
                    (offer.delivered_cost(order, least, goods), at, offer)
                })
            });
            let mut ranked: Vec<_> = ranked.collect();
            ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
            ranked
        };
        let mut jobs = jobs.as_slice();
        while !jobs.is_empty() && self.trucks.can_send() {
            let (batch, later) = jobs.split_at(jobs.len().min(AT_ONCE).min(self.trucks.left()));
            jobs = later;
            // Goods only become fewer, so nobody else can send them later.
            let offers: Vec<_> = batch
                .iter()
                .map(|(order, _)| self.offers(order, &limits, around.surcharges, suppliers))
                .collect();
            for offer in offers.iter().flatten() {
                frontages
                    .entry(offer.from)
                    .or_insert_with(|| self.doors_of(offer.from, network));
            }
            // One look back from where the goods go tells how far it is from everywhere.
            let costs = around.costs;
            let times = around.cores.map(batch.len(), Board::default, |board, at| {
                let starts = offers[at].iter();
                let starts = starts.flat_map(|it| frontages[&it.from].iter().copied());
                let starts = network.ends(starts);
                network.costs_to(board, batch[at].1, &starts, f64::INFINITY, |way| costs[way])
            });
            // Most goods come from where it seems cheapest now.
            let mut likely: Vec<usize> = Vec::new();
            for (((order, doors), offers), times) in batch.iter().zip(offers).zip(&times) {
                let ranked = rank((order, doors), offers, times, &drives, &frontages);
                if let Some((_, _, offer)) = ranked.first() {
                    likely.extend(&frontages[&offer.from]);
                }
            }
            likely.retain(|&start| drives[start].is_none());
            likely.sort_unstable();
            likely.dedup();
            let found = around.cores.map(
                likely.len(),
                || (),
                |(), at| Drives::from(likely[at], &ends, network, costs),
            );
            for (start, found) in likely.into_iter().zip(found) {
                drives[start] = Some(found);
            }
            for ((order, doors), times) in batch.iter().zip(&times) {
                if !self.has_shelf(order, holds.as_ref()) {
                    continue;
                }
                let offers = self.offers(order, &limits, around.surcharges, suppliers);
                let offers = rank((order, doors), offers, times, &drives, &frontages);
                let mut best: Option<(Offer, Way, f64)> = None;
                let mut best_at = 0;
                for (least, at, offer) in offers {
                    if best.as_ref().is_some_and(|best| least > best.2 + TOLERANCE) {
                        break;
                    }
                    let starts = &frontages[&offer.from];
                    for &start in starts.iter() {
                        drives[start].get_or_insert_with(|| {
                            Drives::from(start, &ends, network, around.costs)
                        });
                    }
                    let Some(way) = self.best_way(starts, doors, &drives, network) else {
                        continue;
                    };
                    let cost = offer.delivered_cost(order, way.time, goods);
                    // Among equals, the first of them all.
                    let is_better = best.as_ref().is_none_or(|(_, _, least)| {
                        cost < *least || cost == *least && at < best_at
                    });
                    if is_better {
                        best = Some((offer, way, cost));
                        best_at = at;
                    }
                }
                if let Some((offer, way, _)) = best {
                    let [start, end] = way.junctions;
                    let reach = drives[start].as_ref().map(|drives| &drives.reach);
                    let Some(route) = reach.and_then(|reach| network.route_within(reach, end))
                    else {
                        continue;
                    };
                    self.send(order, &offer, &route, way.time, network, tick);
                    if let Some(holds) = &mut holds
                        && let Some(truck) = self.trucks.list().last()
                    {
                        holds.add(&truck.shipment, |number| {
                            self.firms.get(number).is_some_and(is_warehouse)
                        });
                    }
                    if let Some(seller) = offer.from.firm() {
                        suppliers.refresh(&self.firms[seller], order.commodity);
                    }
                    if let Partner::Gateway(place) = offer.from
                        && let Some(left) = limits.get_mut(&place.cell(self.grid.width))
                    {
                        *left -= order.quantity;
                    }
                }
            }
        }
    }

    /// Whether an order fits on its warehouse's shelf. Without holds, nobody asks.
    fn has_shelf(&self, order: &Order, holds: Option<&ShelfHolds>) -> bool {
        let Some(holds) = holds else {
            return true;
        };
        let firm = order.destination.firm();
        let firm = firm.and_then(|number| self.firms.get(number));
        firm.is_none_or(|firm| {
            !is_warehouse(firm) || holds.fits(firm, order.commodity, order.quantity)
        })
    }

    /// Those who have enough for an order, in the order of their names.
    fn offers(
        &self,
        order: &Order,
        limits: &HashMap<usize, f64>,
        surcharges: Surcharges,
        suppliers: &SupplierIndex,
    ) -> Vec<Offer> {
        let mut offers = Vec::new();
        if let Some(exporter) = order.exporter {
            offers.push(Offer::by_firm(&self.firms[exporter], order.commodity));
        } else {
            if order.commodity != Commodity::IndustrialInputs {
                offers = suppliers.offers(&self.firms, order);
            }
            offers.extend(self.gateways.iter().map(|&gateway| {
                let limit = limits.get(&gateway.cell(self.grid.width));
                Offer::by_gateway(
                    gateway,
                    limit.copied().unwrap_or(f64::INFINITY),
                    surcharges[order.commodity as usize],
                )
            }));
        }
        let good = order.commodity as usize;
        for offer in &mut offers {
            offer.price_multiplier *= if offer.from.gateway().is_some() {
                self.markets.region[good]
            } else {
                self.markets.goods[good]
            };
        }
        offers.retain(|offer| offer.has(order.quantity));
        offers
    }

    /// The cheapest way between any of these junctions.
    fn best_way(
        &self,
        starts: &[usize],
        ends: &[usize],
        drives: &[Option<Drives>],
        network: &Network,
    ) -> Option<Way> {
        let names = |junctions: [usize; 2]| {
            junctions.map(|junction| Place::of(network.junctions()[junction].cell, self.grid.width))
        };
        let mut best: Option<Way> = None;
        for &start in starts {
            let Some(drives) = &drives[start] else {
                continue;
            };
            for &end in ends {
                let Some((cost, time)) = drives.reach.cost_to(end).zip(drives.times[end]) else {
                    continue;
                };
                let junctions = [start, end];
                let is_better = best.as_ref().is_none_or(|best| {
                    cost < best.cost - TOLERANCE
                        || ((cost - best.cost).abs() <= TOLERANCE
                            && names(junctions) < names(best.junctions))
                });
                if is_better {
                    best = Some(Way {
                        junctions,
                        cost,
                        time,
                    });
                }
            }
        }
        best
    }

    fn send(
        &mut self,
        order: &Order,
        offer: &Offer,
        route: &Route,
        travel: f64,
        network: &Network,
        tick: u64,
    ) {
        let cells = route.junctions.iter();
        let mut cells: Vec<_> = cells.map(|&at| network.junctions()[at].cell).collect();
        let ends = [cells[0], cells[cells.len() - 1]];
        if cells.len() == 1 {
            cells.clear();
        }
        let shipment = Shipment {
            number: ShipmentNumber::new(self.next_shipment),
            order: order.number,
            commodity: order.commodity,
            quantity: order.quantity,
            weight: f64::max(1.0, order.quantity / QUANTITY_PER_WEIGHT),
            from: offer.from,
            to: order.destination,
            ends,
            created_tick: tick,
            cost: travel,
            locked_index: (self.markets.domestic_price_lock
                && offer.from.firm().is_some()
                && order.destination.firm().is_some())
            .then(|| self.markets.goods[order.commodity as usize]),
        };
        self.next_shipment += 1;
        let sender = offer.from.firm();
        if let Some(firm) = sender.and_then(|number| self.firms.get_mut(number)) {
            firm.stocks.take(order.commodity, order.quantity);
            self.books.of(firm.sector()).sent[order.commodity as usize] += order.quantity;
        }
        self.trucks.send(shipment, cells, route.cost, tick);
        self.orders.send(order.number, shipment.number);
        self.totals.logistics_cost += travel;
        self.totals.shipments += 1;
        let payer = order.destination.firm().or(order.exporter);
        if let Some(firm) = payer.and_then(|number| self.firms.get_mut(number)) {
            firm.book().logistics_cost += travel * BOOKED_ROUTE_SHARE;
            if order.exporter.is_none() {
                firm.supplier = Some(Supplier::of(
                    order,
                    offer,
                    travel,
                    self.definitions.goods(),
                    tick,
                ));
            }
        }
    }
}

/// Per-round shortlist of local sellers. Dispatch only depletes existing stock:
/// a firm below the smallest requested quantity cannot become eligible until
/// the next round. Copies of offers are transient, derived from the firms.
/// Dispatch only changes the sender's stock for this commodity, and books
/// logistics on the payer (which changes neither profile nor operating status).
/// Refresh the sender from authority after every successful dispatch, including
/// exports. Failed routes and imports change no local seller stock. Keep dense
/// or one-off searches sequential.
struct SupplierIndex {
    sparse: [Option<Vec<Offer>>; GOODS],
}

impl SupplierIndex {
    fn new(firms: &Directory, waiting: &[Order]) -> Self {
        let mut smallest = [f64::INFINITY; GOODS];
        let mut count = [0; GOODS];
        for order in waiting.iter().filter(|order| {
            order.exporter.is_none() && order.commodity != Commodity::IndustrialInputs
        }) {
            let at = order.commodity as usize;
            smallest[at] = smallest[at].min(order.quantity);
            count[at] += 1;
        }
        let sparse = Commodity::ALL.map(|commodity| {
            let at = commodity as usize;
            if count[at] < 2 {
                return None;
            }
            let limit = firms.count() / 4;
            let mut sellers = Vec::new();
            for firm in firms.iter() {
                if firm.is_open() && firm.stocks.get(commodity).on_hand >= smallest[at] {
                    if sellers.len() == limit {
                        return None;
                    }
                    sellers.push(firm.number);
                }
            }
            Some(
                sellers
                    .into_iter()
                    .map(|number| Offer::by_firm(&firms[number], commodity))
                    .collect(),
            )
        });
        Self { sparse }
    }

    fn refresh(&mut self, firm: &Firm, commodity: Commodity) {
        if let Some(sellers) = &mut self.sparse[commodity as usize]
            && let Ok(at) =
                sellers.binary_search_by_key(&Partner::Firm(firm.number), |offer| offer.from)
        {
            sellers[at] = Offer::by_firm(firm, commodity);
        }
    }

    fn offers(&self, firms: &Directory, order: &Order) -> Vec<Offer> {
        let eligible = |firm: &&Firm| {
            firm.is_open()
                && Partner::Firm(firm.number) != order.destination
                && firm.stocks.get(order.commodity).on_hand >= order.quantity
        };
        let offer = |firm: &Firm| Offer::by_firm(firm, order.commodity);
        match &self.sparse[order.commodity as usize] {
            Some(sellers) => sellers
                .iter()
                .copied()
                .filter(|offer| {
                    offer.from != order.destination && offer.available >= order.quantity
                })
                .collect(),
            None => firms.iter().filter(eligible).map(offer).collect(),
        }
    }
}

/// A way between two junctions.
struct Way {
    junctions: [usize; 2],
    /// As the search for ways adds it up. See `Network::exact_costs`.
    cost: f64,
    time: f64,
}

/// How far trucks drive from a junction.
struct Drives {
    reach: Reach,
    /// How long they take to each end. The exact time can decide between two suppliers.
    times: Vec<Option<f64>>,
}

impl Drives {
    fn from(start: usize, ends: &Ends, network: &Network, costs: &[f64]) -> Self {
        let cost = |way: usize| costs[way];
        let reach = network.reach(start, ends, cost);
        let times = network.exact_costs(&reach, cost);
        Self { reach, times }
    }
}

/// The founders who are asked together. Those who did not open are in the list again, so each
/// group begins somewhere else.
fn group_of(mut founders: Vec<FirmNumber>, group: usize) -> Vec<FirmNumber> {
    if founders.len() > FOUNDERS_AT_ONCE {
        let first = group * FOUNDERS_AT_ONCE % founders.len();
        founders.rotate_left(first);
        founders.truncate(FOUNDERS_AT_ONCE);
    }
    founders
}

/// Where a firm would be of use to others if it was in a sector.
fn place_of(firm: &Firm, sector: Sector, width: usize) -> clusters::Place {
    clusters::Place {
        number: firm.number,
        sector,
        column: firm.cell % width,
        row: firm.cell / width,
    }
}

/// What a firm made and sold in a shift.
struct Made {
    industrial: Option<f64>,
    wholesale: Option<f64>,
    retail: f64,
    /// What it had of each good before.
    had: [f64; GOODS],
    output: Output,
}

/// Counts a bill that a firm paid between two settlements, with what it owed before.
fn count_bill(books: &mut SectorBooks, firm: &Firm, owed: i64, paid: i64) {
    if let Some(account) = firm.account.filter(|_| paid > 0) {
        let flows = books.of(account.sector);
        flows.spent += paid;
        flows.borrowed += account.debt - owed;
    }
}

/// Counts what a firm got and paid when it settled, with its account from before.
fn count_settlement(books: &mut SectorBooks, firm: &Firm, before: Option<Account>) {
    let (Some(before), Some(after)) = (before, firm.account) else {
        return;
    };
    let lines = &after.last;
    let flows = books.of(after.sector);
    let earned = lines.revenue + lines.subsidy;
    let invested = lines.capex;
    // Water and sewage were paid and counted before.
    let paid_before = lines.water + lines.sewage;
    let spent = earned + lines.stocked - profit(lines) - paid_before;
    flows.earned += earned;
    flows.spent += spent + invested;
    flows.borrowed += i64::max(0, after.debt - before.debt);
    flows.repaid += i64::max(0, before.debt - after.debt);
    flows.bought += invested;
    flows.worn += wear(before.equipment);
}

fn locality_of(cell: usize, input: &EconomyInput, around: &Surroundings) -> Locality {
    let known = around.localities.get(&cell);
    known.copied().unwrap_or(Locality {
        utility_ratio: input.utility_ratio,
        service_ratio: input.service_ratio,
        accessibility: input.person_accessibility,
        is_usable: true,
    })
}

fn workers_of(input: &EconomyInput, around: &Surroundings) -> Workers {
    workers_from((around.workers)(), input, around)
}

fn workers_from(list: Vec<Worker>, input: &EconomyInput, around: &Surroundings) -> Workers {
    let availability = input.person_accessibility.clamp(0.0, 1.0);
    Workers::new(list, availability, around.graduates)
}

/// How many work for the city.
fn civic(around: &Surroundings) -> u64 {
    around.civic_staff.min(around.workforce)
}

/// How much each of these shops can sell, compared to the only one of a small town.
fn local_demand(population: f64, shops: f64) -> f64 {
    (population / 100.0 / f64::max(1.0, shops)).clamp(LEAST_DEMAND, 2.0)
}

fn premises(sites: &[Site]) -> HashMap<usize, Premises> {
    let premises = sites.iter().map(|site| {
        let premises = Premises {
            zone: site.definition.zone,
            completion_tick: site.completion_tick,
        };
        (site.cell, premises)
    });
    premises.collect()
}

fn firm_id(number: FirmNumber) -> String {
    number.to_string()
}

fn cargo_of(shipment: &Shipment) -> SavedCargoToken {
    SavedCargoToken {
        shipment_id: shipment_id(shipment.number),
        source_firm_id: shipment.from.firm().map(firm_id),
        commodity: shipment.commodity,
        quantity: shipment.quantity,
    }
}

/// Commodities are in the order of their names.
fn save_stocks(firm: &Firm) -> impl Iterator<Item = SavedStock> {
    let commodities = [
        Commodity::ConsumerGoods,
        Commodity::Extra1,
        Commodity::Extra2,
        Commodity::Extra3,
        Commodity::Extra4,
        Commodity::IndustrialInputs,
        Commodity::ManufacturedGoods,
    ];
    let (number, stocks) = (firm.number, firm.stocks);
    commodities.into_iter().filter_map(move |commodity| {
        Some(SavedStock {
            firm_id: firm_id(number),
            commodity,
            record: stocks.0[commodity as usize]?,
        })
    })
}

fn load_firms(
    saved: &SavedFirms,
    grid: &Grid,
    buildings: &Buildings,
    definitions: &Definitions,
) -> Option<BTreeMap<FirmNumber, Firm>> {
    if !(1..=MAX_SAFE_INTEGER as u64).contains(&saved.next_id) {
        return None;
    }
    let mut firms = BTreeMap::new();
    let mut taken = HashSet::new();
    for saved_firm in &saved.firms {
        let firm = load_firm(saved_firm, grid, definitions)?;
        let has_building = || {
            let building = buildings.on_lots().get(&firm.cell);
            building.is_some_and(|building| {
                let premises = Premises {
                    zone: building.definition.zone,
                    completion_tick: 0,
                };
                firm.was_in(&premises)
            })
        };
        let is_settled = firm.is_closed() || (has_building() && taken.insert(firm.cell));
        let number = firm.number;
        if !is_settled || number.get() >= saved.next_id || firms.insert(number, firm).is_some() {
            return None;
        }
    }
    Some(firms)
}

fn load_firm(saved: &SavedFirm, grid: &Grid, definitions: &Definitions) -> Option<Firm> {
    let cell = Address::parse(&saved.building_id, grid)?.cell;
    let firm = Firm {
        number: FirmNumber::read(&saved.id)?,
        cell,
        kind: saved.archetype,
        trade: match &saved.trade {
            Some(id) => definitions
                .trade(id)
                .filter(|it| it.kind == saved.archetype)?,
            None => Trade::of(saved.archetype),
        },
        status: saved.status,
        job_capacity: saved.job_capacity,
        filled_jobs: saved.filled_jobs,
        vacancies: saved.vacancies,
        productivity: saved.productivity,
        health: saved.cash_health,
        loss_cycles: saved.consecutive_loss_cycles,
        recovery_cycles: saved.consecutive_recovery_cycles,
        formation_tick: saved.formation_tick,
        closure_tick: saved.closure_tick,
        margin: saved.last_operating_margin,
        trouble: saved.distress_reason,
        stocks: Default::default(),
        equipment_shifts: saved.equipment_shifts,
        financials: None,
        account: None,
        supplier: None,
    };
    let (fewest, most) = firm.trade().job_range();
    let is_staffed = !firm.is_open()
        || ((fewest..=most).contains(&firm.job_capacity) && firm.filled_jobs <= firm.job_capacity);
    let is_valid = saved.zone == zone_of(saved.archetype)
        && is_staffed
        && (0.0..=1.0).contains(&firm.health)
        && firm.productivity.is_finite()
        && firm.productivity >= 0.0
        && firm.margin.is_finite()
        && firm.equipment_shifts.is_none_or(|shifts| {
            firm.can_run_equipment() && (1..=equipment::EQUIPMENT_SHIFTS).contains(&shifts)
        });
    is_valid.then_some(firm)
}

fn load_stocks(saved: Vec<SavedStock>, firms: &mut BTreeMap<FirmNumber, Firm>) -> Option<()> {
    for saved in saved {
        let firm = firms.get_mut(&FirmNumber::read(&saved.firm_id)?)?;
        let Stock {
            on_hand,
            target_stock,
            storage_capacity,
            reserved_inbound,
            reserved_outbound,
        } = saved.record;
        let amounts = [
            on_hand,
            target_stock,
            storage_capacity,
            reserved_inbound,
            reserved_outbound,
        ];
        let is_valid = amounts.iter().all(|it| it.is_finite() && *it >= 0.0);
        let stock = &mut firm.stocks.0[saved.commodity as usize];
        if !is_valid || stock.replace(saved.record).is_some() {
            return None;
        }
    }
    Some(())
}

fn load_financials(
    saved: Vec<SavedFinancials>,
    firms: &mut BTreeMap<FirmNumber, Firm>,
) -> Option<()> {
    for saved in saved {
        let firm = firms.get_mut(&FirmNumber::read(&saved.firm_id)?)?;
        if firm.financials.replace(saved.values).is_some() {
            return None;
        }
    }
    Some(())
}

fn load_gateways(saved: &[SavedGateway], grid: &Grid) -> Option<BTreeSet<Place>> {
    let mut gateways = BTreeSet::new();
    for gateway in saved {
        let place = Place::read_gateway(&gateway.id, grid)?;
        let are_usual = gateway.import_capacity == GATEWAY_CAPACITY
            && gateway.export_capacity == GATEWAY_CAPACITY
            && gateway.inbound_queue == 0.0
            && gateway.outbound_queue == 0.0
            && gateway.external_demand_index == 1.0
            && gateway.external_price_index.len() == COMMODITIES.len()
            && gateway
                .external_price_index
                .values()
                .all(|&index| index == 1.0);
        let cell = place.cell(grid.width);
        let name = format!("n:{},{}", cell % grid.width, cell / grid.width);
        let is_there = gateway.node_id == name && grid.cell_at(gateway.x, gateway.y) == Some(cell);
        if !are_usual || !is_there || !gateways.insert(place) {
            return None;
        }
    }
    Some(gateways)
}

/// How businesses in the city do.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomyReport {
    pub active_firms: usize,
    pub forming_firms: usize,
    pub distressed_firms: usize,
    pub closed_firms: usize,
    pub employment: Employment,
    pub industrial_output: f64,
    pub wholesale_throughput: f64,
    pub retail_sales: f64,
    pub shortage_rate: f64,
    pub freight_volume_in_transit: f64,
    pub average_freight_delay: f64,
    pub average_logistics_cost: f64,
    pub queued_orders: usize,
    pub queue_delay: f64,
    pub cumulative_imports: f64,
    pub cumulative_exports: f64,
    pub cumulative_import_value: f64,
    pub cumulative_export_value: f64,
    pub business_formations: u64,
    pub business_closures: u64,
    pub aggregate_firm_health: f64,
    pub business_turnover: Turnover,
    pub projected_stock_spoilage: Spoilage,
}

/// How long buildings stay empty after a business fails.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Turnover {
    pub held_premises: usize,
    pub next_application_tick: Option<u64>,
    pub latest_economic_exit: Option<Exit>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Exit {
    pub reason: FailureReason,
    pub tick: u64,
}

/// Goods that will go bad until the next shift.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spoilage {
    pub units: f64,
    pub interval_ticks: u64,
}

/// What is known about a firm besides what is saved.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirmReport {
    pub id: String,
    pub hiring: Option<Hiring>,
    pub supplier: Option<SupplierReport>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierReport {
    pub origin_kind: prism_domain::economy::PartnerKind,
    pub origin_id: String,
    pub unit_delivered_cost: f64,
    pub tick: u64,
    pub components: orders::Quote,
}

impl Economy {
    pub fn report(&self, tick: u64) -> EconomyReport {
        let firms = || self.firms.iter();
        let open = || firms().filter(|firm| firm.is_open());
        let count = |status| firms().filter(|firm| firm.status == status).count();
        let sum = |of: fn(&Firm) -> f64| open().map(of).fold(0.0, |sum, it| sum + it);
        let active = open().count();
        let share = |sum: f64, count: u64| if count == 0 { 0.0 } else { sum / count as f64 };
        let totals = &self.totals;
        let queued = self.orders.waiting().count();
        let ages = self.orders.waiting();
        let ages: u64 = ages
            .map(|order| tick.saturating_sub(order.created_tick))
            .sum();
        // Trucks in the order of their names, for the sum.
        let mut trucks: Vec<_> = self.trucks.list().iter().collect();
        trucks.sort_by_key(|truck| truck.number);
        let volumes = trucks.iter().map(|truck| truck.shipment.quantity);
        EconomyReport {
            active_firms: active,
            forming_firms: count(FirmStatus::Forming),
            distressed_firms: count(FirmStatus::Distressed),
            closed_firms: count(FirmStatus::Closed),
            employment: self.employment,
            industrial_output: totals.industrial_output,
            wholesale_throughput: totals.wholesale_throughput,
            retail_sales: totals.retail_sales,
            shortage_rate: share(sum(|firm| firm.stocks.shortage()), active as u64),
            freight_volume_in_transit: volumes.fold(0.0, |sum, it| sum + it),
            average_freight_delay: share(totals.freight_delay, totals.deliveries),
            average_logistics_cost: share(totals.logistics_cost, totals.shipments),
            queued_orders: queued,
            queue_delay: share(ages as f64, queued as u64),
            cumulative_imports: totals.imports,
            cumulative_exports: totals.exports,
            cumulative_import_value: totals.import_value,
            cumulative_export_value: totals.export_value,
            business_formations: totals.formations,
            business_closures: totals.closures,
            aggregate_firm_health: share(sum(|firm| firm.health), active as u64),
            business_turnover: self.turnover(tick),
            projected_stock_spoilage: Spoilage {
                units: sum(Firm::spoilage),
                interval_ticks: TICKS_PER_SHIFT,
            },
        }
    }

    fn turnover(&self, tick: u64) -> Turnover {
        let mut latest: Option<Exit> = None;
        let mut held: BTreeMap<usize, u64> = BTreeMap::new();
        for firm in self.firms.iter() {
            let Some(failure) = firm.failure(tick) else {
                continue;
            };
            if latest.is_none_or(|latest| failure.tick > latest.tick) {
                latest = Some(Exit {
                    reason: failure.reason,
                    tick: failure.tick,
                });
            }
            let premises = self.premises.get(&firm.cell);
            if failure.relet_tick > tick && premises.is_some_and(|it| firm.was_in(it)) {
                let until = held.entry(firm.cell).or_default();
                *until = failure.relet_tick.max(*until);
            }
        }
        // Older versions let others move in at once.
        for firm in self.firms.iter().filter(|firm| !firm.is_closed()) {
            held.remove(&firm.cell);
        }
        Turnover {
            held_premises: held.len(),
            next_application_tick: held.values().min().copied(),
            latest_economic_exit: latest,
        }
    }

    /// How much more workers get done because some of them learned at a college, from 1.
    pub fn know_how(&self) -> f64 {
        know_how(self.graduate_share())
    }

    /// The share of the workers who learned at a college, from 0 to 1.
    pub(crate) fn graduate_share(&self) -> f64 {
        let clearing = self.clearing.as_ref();
        clearing.map_or(0.0, |clearing| clearing.graduates)
    }

    /// `None` until jobs are filled after loading.
    pub fn labor_report(&self) -> Option<&LaborReport> {
        self.clearing.as_ref().map(|clearing| &clearing.report)
    }

    pub fn firm_report(&self, firm: &Firm) -> FirmReport {
        let clearing = self.clearing.as_ref();
        let supplier = firm.supplier.map(|supplier| {
            let (origin_kind, origin_id) = save_partner(supplier.from);
            SupplierReport {
                origin_kind,
                origin_id,
                unit_delivered_cost: supplier.unit_cost,
                tick: supplier.tick,
                components: supplier.quote,
            }
        });
        FirmReport {
            id: firm_id(firm.number),
            hiring: clearing.and_then(|clearing| clearing.firms.get(&firm.number).copied()),
            supplier,
        }
    }
}

#[cfg(test)]
mod rush_tests {
    use super::*;

    #[test]
    fn all_founders_get_their_turn() {
        let mut waiting: Vec<_> = (1..=9_000).map(FirmNumber::new).collect();
        assert_eq!(group_of(waiting[..2_500].to_vec(), 7), waiting[..2_500]);
        let (mut asked, mut groups) = (HashSet::new(), 0);
        while asked.len() < 9_000 {
            let group = group_of(waiting.clone(), groups);
            assert!(group.len() <= FOUNDERS_AT_ONCE);
            asked.extend(group.iter().copied());
            // One in ten does not want to open yet.
            waiting.retain(|it| it.get() % 10 == 0 || !group.contains(it));
            groups += 1;
        }
        assert!(groups <= 6, "{groups}");
    }
}

#[cfg(test)]
mod supplier_index_tests {
    use super::*;
    use prism_domain::economy::{FirmKind, OrderStatus};

    fn firms(count: u64) -> Directory {
        (1..=count)
            .map(|n| {
                let mut firm = Firm::forming(FirmNumber::new(n), 0, FirmKind::RetailLocal, 0);
                firm.status = if n % 7 == 0 {
                    FirmStatus::Closed
                } else {
                    FirmStatus::Operating
                };
                if n % 20 == 1 {
                    firm.stocks.put(Commodity::ConsumerGoods, 20.0);
                }
                if n % 31 == 2 {
                    firm.stocks.put(Commodity::ManufacturedGoods, 3.0);
                }
                firm
            })
            .collect()
    }

    fn order(commodity: Commodity, quantity: f64, destination: FirmNumber) -> Order {
        Order {
            number: names::OrderNumber::new(1),
            commodity,
            quantity,
            destination: Partner::Firm(destination),
            created_tick: 0,
            priority: 1.0,
            status: OrderStatus::Waiting,
            shipment: None,
            exporter: None,
        }
    }

    fn scan(firms: &Directory, order: &Order) -> Vec<Offer> {
        firms
            .iter()
            .filter(|f| {
                f.is_open()
                    && Partner::Firm(f.number) != order.destination
                    && f.stocks.get(order.commodity).on_hand >= order.quantity
            })
            .map(|f| Offer::by_firm(f, order.commodity))
            .collect()
    }

    fn values(offers: Vec<Offer>, order: &Order) -> Vec<(Partner, u64, u64)> {
        offers
            .into_iter()
            .map(|o| {
                (
                    o.from,
                    o.available.to_bits(),
                    o.delivered_cost(order, 8.25, Definitions::stock().goods())
                        .to_bits(),
                )
            })
            .collect()
    }

    #[test]
    fn shops_make_a_profit_in_a_city() {
        use crate::city::City;
        use crate::economy::accounts::profit;

        let mut city = City::living().ok().unwrap();
        let mut winners = 0;
        while city.tick < 2_500 {
            city.step().unwrap();
            if !Economy::settles_books(city.tick) {
                continue;
            }
            let shops = city.economy().firms();
            let shops = shops.filter(|firm| firm.kind == FirmKind::RetailLocal);
            let last = shops.filter_map(|firm| Some(firm.account?.last));
            winners += last.filter(|last| profit(last) > 0).count();
            let ledger = city.economy().ledger().balances;
            let cash = city.economy().firms().filter_map(|firm| firm.account);
            let cash: i64 = cash.map(|account| account.cash).sum();
            let others = ledger.households + ledger.landlords + ledger.utilities;
            let sum = others + ledger.lenders + ledger.municipal + ledger.region + cash;
            assert_eq!(sum, 0, "money only moves");
        }
        assert!(winners > 0);
        let saved = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&saved).unwrap();
        for _ in 0..300 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        let texts = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(texts[0] == texts[1], "saves keep what was in stock");
    }

    #[test]
    fn freight_shortlist_retains_exact_live_offers() {
        let mut firms = firms(700);
        let orders = [
            order(Commodity::ConsumerGoods, 2.0, FirmNumber::new(1)),
            order(Commodity::ConsumerGoods, 20.0, FirmNumber::new(41)),
            order(Commodity::ManufacturedGoods, 2.0, FirmNumber::new(2)),
            order(Commodity::ManufacturedGoods, 3.0, FirmNumber::new(33)),
        ];
        let mut index = SupplierIndex::new(&firms, &orders);
        for order in &orders {
            assert_eq!(
                values(index.offers(&firms, order), order),
                values(scan(&firms, order), order)
            );
            // A successful dispatch may remove stock during the same round.
            for firm in firms.iter_mut() {
                let available = firm.stocks.get(order.commodity).on_hand;
                firm.stocks.take(order.commodity, available.min(2.0));
                index.refresh(firm, order.commodity);
            }
        }
        let zero = order(Commodity::ConsumerGoods, 0.0, FirmNumber::new(11));
        let index = SupplierIndex::new(&firms, &[zero, zero]);
        assert_eq!(
            values(index.offers(&firms, &zero), &zero),
            values(scan(&firms, &zero), &zero)
        );
        let one = order(Commodity::ConsumerGoods, 2.0, FirmNumber::new(1));
        let index = SupplierIndex::new(&firms, &[one]);
        assert_eq!(
            values(index.offers(&firms, &one), &one),
            values(scan(&firms, &one), &one)
        );
    }

    #[test]
    fn only_very_many_at_once_are_a_rush() {
        with_freight_fixture(|mut economy, _| {
            economy.firms = firms(FOUNDERS_AT_ONCE as u64);
            assert!(!economy.is_rush(0));
            economy.firms = firms(FOUNDERS_AT_ONCE as u64 + 1);
            assert!(economy.is_rush(0));
            assert!(!economy.is_rush(250), "they were there before");
            // The first of them open some ticks after they were founded, if the place suits them.
            assert_eq!(economy.group_due(246), None);
            let (group, founded) = (TICKS_PER_GROUP, TICKS_PER_SETTLEMENT - BEFORE_MONTH_ENDS);
            economy.firms = (1..=FOUNDERS_AT_ONCE as u64 + 1)
                .map(|n| Firm::forming(FirmNumber::new(n), 0, FirmKind::RetailLocal, founded))
                .collect();
            for (after, due) in [(0, None), (1, None), (group, Some(0)), (3 * group, Some(2))] {
                assert_eq!(economy.group_due(founded + after), due);
            }
            assert!(economy.asks_about_places(founded + group, &Buildings::default()));
            assert!(!economy.asks_about_places(founded + 1, &Buildings::default()));
        });
    }

    fn with_freight_fixture(run: impl FnOnce(Economy, &Surroundings)) {
        use crate::roads::{RoadKind, Roads};
        use prism_domain::economy::{SavedOrders, SavedTrucks};

        let grid = Grid {
            width: 12,
            height: 5,
        };
        let mut cells = vec![None; grid.len()];
        cells[24..36].fill(Some(RoadKind::Local));
        let roads = Roads::from_cells(cells);
        let network = Network::build(&roads, grid.width);
        let groups = RoadGroups::build(&roads, grid);
        let buildings = Buildings::default();
        let costs = vec![1.0; network.carriageways().len()];
        let around = Surroundings {
            localities: &HashMap::new(),
            tax_factor: &|_| 1.0,
            specialties: &Specialties::default(),
            research: 1.0,
            trust: 0.0,
            profit_rate: ProfitRate::default(),
            support: Support::default(),
            network: &network,
            groups: &groups,
            road_revision: 0,
            costs: &costs,
            sites: &Vec::new,
            buildings: &buildings,
            population: 0.0,
            visitor_spending: 1.0,
            sales: 1.0,
            surcharges: Surcharges::default(),
            neighbors: Neighbors::at(0, 0),
            workers: &Vec::new,
            workforce: 0,
            graduates: [0.0; 2],
            civic_staff: 0,
            care_staff: 0,
            import_limits: &|_, _| None,
            cores: &Cores::default(),
        };
        let mut firms: BTreeMap<_, _> = (1..=40)
            .map(|n| {
                let mut firm = Firm::forming(FirmNumber::new(n), 0, FirmKind::RetailLocal, 0);
                firm.status = FirmStatus::Operating;
                (firm.number, firm)
            })
            .collect();
        let sector = firms[&FirmNumber::new(1)].sector();
        for (n, cell) in [(1, 14), (11, 38)] {
            let firm = firms.get_mut(&FirmNumber::new(n)).unwrap();
            firm.cell = cell;
            firm.account = Some(Account::open(sector, firm.job_capacity));
            firm.stocks.put(Commodity::ConsumerGoods, 5.0);
        }
        firms.get_mut(&FirmNumber::new(2)).unwrap().cell = 20;
        let mut orders = Orders::load(
            SavedOrders {
                orders: vec![],
                next_order_id: 1,
            },
            &grid,
        )
        .unwrap();
        for _ in 0..3 {
            orders.add(
                Commodity::ConsumerGoods,
                5.0,
                Partner::Firm(FirmNumber::new(2)),
                None,
                1,
            );
        }
        let indexed = Economy {
            grid,
            seed: 1.0,
            firms: firms.into_values().collect(),
            next_firm: 41,
            gateways: BTreeSet::new(),
            gateway_import_quotas: BTreeMap::new(),
            road_revision: 0,
            orders,
            trucks: Trucks::load(
                SavedTrucks {
                    next_vehicle_id: 1,
                    dispatch_capacity: 5,
                    receiving_window: Default::default(),
                    warehouse_admission: Default::default(),
                    dispatch_ordering: Default::default(),
                    loading_overflow: Default::default(),
                    vehicles: vec![],
                },
                &grid,
                &network,
            )
            .unwrap(),
            next_shipment: 1,
            totals: Totals::default(),
            definitions: Definitions::stock(),
            employment: Employment::default(),
            markets: Markets::default(),
            books: SectorBooks::default(),
            ledger: Ledger::default(),
            premises: [14, 20, 38]
                .into_iter()
                .map(|cell| {
                    (
                        cell,
                        Premises {
                            zone: ZoneKind::Commercial,
                            completion_tick: 0,
                        },
                    )
                })
                .collect(),
            civic_staff: 0,
            clearing: None,
            hired: None,
        };
        run(indexed, &around);
    }

    #[test]
    fn freight_index_dispatch_matches_full_scan_with_depletion_and_tie() {
        with_freight_fixture(|mut indexed, around| {
            let mut original = indexed.clone();
            let waiting: Vec<_> = original.orders.waiting().copied().collect();
            let mut scan = SupplierIndex {
                sparse: std::array::from_fn(|_| None),
            };
            original.send_waiting(10, around, &waiting, &mut scan);
            indexed.send_trucks(10, around);
            assert_eq!(indexed, original);
            assert_eq!(
                indexed.saved(around.network),
                original.saved(around.network)
            );
            let senders: Vec<_> = indexed
                .trucks
                .list()
                .iter()
                .map(|truck| truck.shipment.from)
                .collect();
            assert_eq!(
                senders,
                vec![
                    Partner::Firm(FirmNumber::new(1)),
                    Partner::Firm(FirmNumber::new(11))
                ]
            );
            assert_eq!(indexed.orders.waiting().count(), 1);
            assert_eq!(
                indexed.firms[FirmNumber::new(1)]
                    .stocks
                    .get(Commodity::ConsumerGoods)
                    .on_hand,
                0.0
            );
            assert_eq!(
                indexed.firms[FirmNumber::new(11)]
                    .stocks
                    .get(Commodity::ConsumerGoods)
                    .on_hand,
                0.0
            );
        });
    }

    #[test]
    fn business_network_tracks_real_local_dispatch_and_failed_return() {
        with_freight_fixture(|mut economy, around| {
            economy.send_trucks(10, around);
            let report = economy.business_network();
            assert_eq!(report.goods.len(), 1);
            let good = &report.goods[0];
            assert_eq!((good.local.trucks, good.local.units), (2, 10.0));
            assert_eq!(
                (good.waiting_supply.orders, good.waiting_supply.units),
                (1, 5.0)
            );
            assert_eq!(report.local_connections, 2);
            assert_eq!((good.local_buyers, good.single_source_buyers), (1, 0));
            assert_eq!(report.links.len(), 2);
            assert_eq!(report.links[0].cargo.units, 5.0);
            assert_eq!(report.links[1].cargo.units, 5.0);
            let removed = economy
                .trucks
                .remove_if(|t| t.shipment.from == Partner::Firm(FirmNumber::new(1)));
            economy.end_shipments(
                removed
                    .into_iter()
                    .map(|shipment| Ending {
                        shipment,
                        lateness: None,
                    })
                    .collect(),
                around.surcharges,
            );
            let report = economy.business_network();
            assert_eq!(report.local_connections, 1);
            assert_eq!(
                (report.goods[0].local.trucks, report.goods[0].local.units),
                (1, 5.0)
            );
            assert_eq!(
                (
                    report.goods[0].waiting_supply.orders,
                    report.goods[0].waiting_supply.units
                ),
                (2, 10.0)
            );
            assert_eq!(
                (
                    report.goods[0].local_buyers,
                    report.goods[0].single_source_buyers
                ),
                (1, 1)
            );
            assert!(economy.are_shipments_right());
        });
    }

    fn warehouse_fixture(economy: &mut Economy, network: &Network, limit: f64) -> FirmNumber {
        let number = FirmNumber::new(2);
        let cell = economy.firms[number].cell;
        let mut warehouse = Firm::forming(number, cell, FirmKind::WholesaleLogistics, 0);
        warehouse.status = FirmStatus::Operating;
        let trade = warehouse.trade();
        warehouse.stocks.prepare(trade);
        warehouse.stocks.put(Commodity::ConsumerGoods, 5.0);
        warehouse.stocks.0[Commodity::ConsumerGoods as usize]
            .as_mut()
            .unwrap()
            .storage_capacity = limit;
        *economy.firms.get_mut(number).unwrap() = warehouse;
        // Use the production format-2 reader; the old engine ignores this field.
        let mut saved = serde_json::to_value(economy.trucks.saved(network)).unwrap();
        saved["warehouseAdmission"] = serde_json::json!("shelfSpace");
        economy.trucks = Trucks::load(
            serde_json::from_value(saved).unwrap(),
            &economy.grid,
            network,
        )
        .unwrap();
        number
    }

    #[test]
    fn freight_dispatch_ordering_selects_actual_orders_for_the_last_slot() {
        with_freight_fixture(|mut original, around| {
            original.orders.cancel_if(|_| true);
            let good = Commodity::ConsumerGoods;
            let buyer = Partner::Firm(FirmNumber::new(2));
            // ID order, age order and load-size order deliberately differ.
            for (qty, tick) in [(2.0, 10), (3.0, 1), (5.0, 5)] {
                original.orders.add(good, qty, buyer, None, tick);
            }
            // This request has no street frontage and cannot hold the slot.
            original
                .orders
                .add(good, 99.0, Partner::Firm(FirmNumber::new(3)), None, 0);
            let total = original.goods_accounted();
            for (mode, quantity) in [
                ("supplyFirst", 2.0),
                ("oldestFirst", 3.0),
                ("largestFirst", 5.0),
            ] {
                let mut economy = original.clone();
                let mut saved = serde_json::to_value(economy.trucks.saved(around.network)).unwrap();
                saved["dispatchCapacity"] = serde_json::json!(1);
                saved["dispatchOrdering"] = serde_json::json!(mode);
                economy.trucks = Trucks::load(
                    serde_json::from_value(saved).unwrap(),
                    &economy.grid,
                    around.network,
                )
                .unwrap();
                economy.send_trucks(12, around);
                assert_eq!(economy.trucks.list().len(), 1);
                let load = economy.trucks.list()[0].shipment;
                assert_eq!(load.quantity, quantity, "{mode}");
                assert_eq!(economy.orders.waiting().count(), 3);
                let report = economy.freight_pressure(12);
                assert_eq!(report.fleet_capacity, 1);
                assert_eq!(report.active_trucks, 1);
                assert_eq!(report.supplies.orders, 3);
                assert_eq!(report.supplies.oldest_age, Some(12));
                assert_eq!(report.exports.orders, 0);
                assert_eq!(report.exports.oldest_age, None);
                let cargos = economy.trucks.remove_if(|_| true);
                economy.end_shipments(
                    cargos
                        .into_iter()
                        .map(|shipment| Ending {
                            shipment,
                            lateness: None,
                        })
                        .collect(),
                    around.surcharges,
                );
                assert_eq!(economy.goods_accounted(), total);
                assert_eq!(economy.freight_pressure(13).active_trucks, 0);
                assert_eq!(economy.freight_pressure(13).supplies.orders, 4);
                assert_eq!(economy.goods_accounted(), total);
                assert_eq!(economy.totals.deliveries, 0);
                assert!(economy.are_shipments_right());
            }
        });
    }

    #[test]
    fn freight_dispatch_ordering_survives_batch_boundaries_and_returns() {
        with_freight_fixture(|mut original, around| {
            original.orders.cancel_if(|_| true);
            let good = Commodity::ConsumerGoods;
            let buyer = Partner::Firm(FirmNumber::new(2));
            for seller in [1, 11] {
                original
                    .firms
                    .get_mut(FirmNumber::new(seller))
                    .unwrap()
                    .stocks
                    .put(good, 100.0);
            }
            let requests = AT_ONCE as u64 + 2;
            // One highest-priority theoretical load cannot be supplied; the remaining
            // orders span two route batches and compete for one fewer fleet slot.
            original.orders.add(good, 1000.0, buyer, None, 0);
            for tick in (1..=requests).rev() {
                original
                    .orders
                    .add(good, (tick % 3 + 1) as f64, buyer, None, tick);
            }
            original.books.close(original.firms.iter());
            let total = original.goods_accounted();
            let mut saved = original.trucks.saved(around.network);
            saved.dispatch_capacity = requests - 1;
            original.trucks = Trucks::load(saved, &original.grid, around.network).unwrap();
            for policy in [
                DispatchOrdering::OldestFirst,
                DispatchOrdering::LargestFirst,
            ] {
                let mut economy = original.clone();
                economy.set_dispatch_ordering(policy);
                let mut expected: Vec<_> = (1..=requests).collect();
                if policy == DispatchOrdering::LargestFirst {
                    // The simulation's named IDs are ordered as text, not integer
                    // insertion order. Use serialized names as an independent oracle.
                    let mut names: Vec<_> = original
                        .orders
                        .waiting()
                        .filter(|order| order.created_tick != 0)
                        .map(|order| (order.created_tick, order.number.to_string()))
                        .collect();
                    names.sort_by(|(a, name_a), (b, name_b)| {
                        (b % 3).cmp(&(a % 3)).then_with(|| name_a.cmp(name_b))
                    });
                    expected = names.into_iter().map(|(tick, _)| tick).collect();
                    // Equal largest loads order:12 and order:6 must be in
                    // lexical order, despite the latter being inserted earlier.
                    assert_eq!(&expected[..6], &[11, 8, 5, 2, 17, 14]);
                }
                expected.pop();
                let mut repeated = economy.clone();
                let tick = requests + 10;
                for version in [&mut economy, &mut repeated] {
                    version.send_trucks(tick, around);
                    let dispatched: Vec<_> = version
                        .trucks
                        .list()
                        .iter()
                        .map(|truck| {
                            version
                                .orders
                                .get(truck.shipment.order)
                                .unwrap()
                                .created_tick
                        })
                        .collect();
                    assert_eq!(dispatched, expected, "{policy:?}");
                    assert_eq!(version.trucks.left(), 0);
                    assert_eq!(version.orders.waiting().count(), 2);
                    assert_eq!(version.goods_accounted(), total);
                    assert!(version.are_shipments_right());
                    assert!(
                        version
                            .open_books()
                            .values()
                            .all(crate::economy::sector_books::adds_up)
                    );
                    let cargos = version.trucks.remove_if(|_| true);
                    version.end_shipments(
                        cargos
                            .into_iter()
                            .map(|shipment| Ending {
                                shipment,
                                lateness: None,
                            })
                            .collect(),
                        around.surcharges,
                    );
                    assert_eq!(version.trucks.left(), (requests - 1) as usize);
                    assert_eq!(version.orders.waiting().count(), (requests + 1) as usize);
                    assert_eq!(version.goods_accounted(), total);
                    assert!(version.are_shipments_right());
                    assert!(
                        version
                            .open_books()
                            .values()
                            .all(crate::economy::sector_books::adds_up)
                    );
                }
                assert_eq!(
                    economy.saved(around.network),
                    repeated.saved(around.network)
                );
            }
        });
    }

    #[test]
    fn freight_dispatch_ordering_older_exports_can_use_the_last_slot() {
        with_freight_fixture(|mut original, around| {
            original.orders.cancel_if(|_| true);
            let good = Commodity::ConsumerGoods;
            let gateway = Place::of(24, original.grid.width);
            original.gateways.insert(gateway);
            original.orders.add(
                good,
                2.0,
                Partner::Gateway(gateway),
                Some(FirmNumber::new(1)),
                1,
            );
            original
                .orders
                .add(good, 2.0, Partner::Firm(FirmNumber::new(2)), None, 10);
            let waiting = original.freight_pressure(12);
            assert_eq!(waiting.supplies.oldest_age, Some(2));
            assert_eq!(waiting.exports.oldest_age, Some(11));
            for (policy, is_export) in [
                (DispatchOrdering::SupplyFirst, false),
                (DispatchOrdering::OldestFirst, true),
            ] {
                let mut economy = original.clone();
                let mut saved = economy.trucks.saved(around.network);
                saved.dispatch_capacity = 1;
                economy.trucks = Trucks::load(saved, &economy.grid, around.network).unwrap();
                economy.set_dispatch_ordering(policy);
                economy.send_trucks(12, around);
                assert_eq!(economy.trucks.list().len(), 1);
                assert_eq!(
                    economy.trucks.list()[0].shipment.to.gateway().is_some(),
                    is_export
                );
                assert_eq!(economy.goods_accounted(), original.goods_accounted());
                assert!(economy.are_shipments_right());
            }
        });
    }

    #[test]
    fn gateway_import_quota_is_bounded_and_journaled() {
        use crate::city::City;
        let mut city = City::starter().ok().expect("starter city");
        let width = city.world.terrain().grid.width;
        let gate = city
            .economy()
            .gateways()
            .next()
            .expect("starter gateway")
            .0
            .cell(width);
        let before = city.save_file().expect("starting save");
        assert_eq!(city.economy().gateway_import_quota(gate), Some(None));
        assert!(city.set_gateway_import_quota(gate, Some(1)).is_err());
        assert!(city.set_gateway_import_quota(usize::MAX, Some(15)).is_err());
        assert_eq!(city.save_file().expect("unaffected save"), before);
        city.set_gateway_import_quota(gate, Some(0))
            .expect("valid closed quota");
        assert_eq!(city.economy().gateway_import_quota(gate), Some(Some(0)));
        let saved = city.save_file().expect("quota save");
        let mut loaded = City::load(&saved).expect("valid quota save");
        assert_eq!(loaded.economy().gateway_import_quota(gate), Some(Some(0)));
        let mut replay = City::load(&before).expect("starting replay");
        assert!(replay.redo(&city.journal().entries().last().unwrap().edit));
        assert_eq!(saved, replay.save_file().expect("replayed quota save"));
        assert_eq!(saved, loaded.save_file().expect("roundtrip quota save"));
        let mut invalid: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        let quota = invalid["economyDomain"]["gatewayImportQuotas"][0].clone();
        invalid["economyDomain"]["gatewayImportQuotas"] = serde_json::json!([quota.clone(), quota]);
        assert!(City::load(&serde_json::to_vec(&invalid).unwrap()).is_err());
        let mut invalid: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        invalid["economyDomain"]["gatewayImportQuotas"][0]["units"] = serde_json::json!(1);
        assert!(City::load(&serde_json::to_vec(&invalid).unwrap()).is_err());
        let mut invalid: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        invalid["economyDomain"]["gatewayImportQuotas"][0]["gatewayId"] =
            serde_json::json!("missing");
        assert!(City::load(&serde_json::to_vec(&invalid).unwrap()).is_err());
        loaded
            .set_gateway_import_quota(gate, Some(60))
            .expect("explicit quota");
        assert_eq!(loaded.economy().gateway_import_quota(gate), Some(Some(60)));

        loaded
            .set_gateway_import_quota(gate, None)
            .expect("default quota");
        assert_eq!(loaded.economy().gateway_import_quota(gate), Some(None));
        assert!(
            !String::from_utf8_lossy(&loaded.save_file().unwrap()).contains("gatewayImportQuotas")
        );
    }

    #[test]
    fn gateway_quota_limits_real_dispatch_and_preserves_existing_cargo() {
        with_freight_fixture(|mut economy, around| {
            economy.orders.cancel_if(|_| true);
            economy.find_gateways(around.network, 1);
            let left = 24;
            let right = 35;
            let good = Commodity::IndustrialInputs;
            let buyer = Partner::Firm(FirmNumber::new(2));
            for _ in 0..4 {
                economy.orders.add(good, 5.0, buyer, None, 1);
            }
            economy.set_gateway_import_quota(left, Some(0)).unwrap();
            economy.set_gateway_import_quota(right, Some(15)).unwrap();
            economy.send_trucks(10, around);
            assert_eq!(economy.trucks.list().len(), 3);
            assert_eq!(economy.orders.waiting().count(), 1);
            assert!(economy.trucks.list().iter().all(|truck| {
                truck.shipment.from.gateway() == Some(Place::of(right, economy.grid.width))
            }));
            let before = economy.trucks.saved(around.network);
            economy.set_gateway_import_quota(right, Some(0)).unwrap();
            economy.set_gateway_import_quota(left, Some(60)).unwrap();
            assert_eq!(economy.trucks.saved(around.network), before);
            economy.send_trucks(20, around);
            assert_eq!(economy.trucks.list().len(), 4);
            assert_eq!(economy.orders.waiting().count(), 0);
            let imported: f64 = economy
                .trucks
                .list()
                .iter()
                .map(|truck| truck.shipment.quantity)
                .sum();
            assert_eq!(imported, 20.0);
            assert_eq!(economy.totals.imports, 0.0);
            let mut junctions = Junctions::default();
            for tick in 21..250 {
                economy.move_trucks(tick, around, &mut junctions, |_, _| Bay::Free);
            }
            assert_eq!(economy.totals.imports, 20.0);
            assert_eq!(
                economy.firms[FirmNumber::new(2)].stocks.get(good).on_hand,
                20.0
            );
            assert!(economy.trucks.list().is_empty());
            economy.set_gateway_import_quota(left, None).unwrap();
            assert_eq!(economy.gateway_import_quota(left), Some(None));
        });
    }

    #[test]
    fn paid_freight_slots_expand_real_dispatch_and_preserve_cargo() {
        with_freight_fixture(|mut economy, around| {
            economy.orders.cancel_if(|_| true);
            let buyer = Partner::Firm(FirmNumber::new(2));
            for _ in 0..6 {
                economy
                    .orders
                    .add(Commodity::ConsumerGoods, 1.0, buyer, None, 1);
            }
            let mut saved = economy.trucks.saved(around.network);
            saved.dispatch_capacity = 1;
            economy.trucks = Trucks::load(saved, &economy.grid, around.network).unwrap();
            let total = economy.goods_accounted();
            economy.send_trucks(12, around);
            assert_eq!(economy.trucks.list().len(), 1);
            economy.expand_dispatch_capacity(6);
            economy.send_trucks(12, around);
            assert_eq!(economy.trucks.list().len(), 6);
            assert_eq!(economy.orders.waiting().count(), 0);
            assert_eq!(economy.goods_accounted(), total);
            assert!(economy.are_shipments_right());
            let mut junctions = Junctions::default();
            for tick in 13..250 {
                economy.move_trucks(tick, around, &mut junctions, |_, _| Bay::Free);
            }
            assert!(economy.trucks.list().is_empty());
            assert_eq!(economy.totals.deliveries, 6);
            assert_eq!(economy.goods_accounted(), total);
            assert!(economy.are_shipments_right());
        });
    }

    #[test]
    fn paid_freight_slots_quote_is_checked_and_journaled() {
        use crate::city::City;
        let mut city = City::living().ok().unwrap();
        let before = city.save_file().unwrap();
        let mut replay = City::load(&before).unwrap();
        let previous = city.economy().freight_pressure(city.tick).fleet_capacity;
        let quote = city.quote_freight_expansion().unwrap();
        assert_eq!(quote.before, previous);
        assert_eq!(quote.after, previous + 5);
        assert_eq!(quote.cost, 2_500.0);
        let initial: serde_json::Value = serde_json::from_slice(&before).unwrap();
        let saved = city.expand_freight_slots(previous).unwrap();
        assert_eq!(saved, quote);
        let after = city.save_file().unwrap();
        let expanded: serde_json::Value = serde_json::from_slice(&after).unwrap();
        assert_eq!(
            initial["treasury"]["balance"].as_f64().unwrap() - 2_500.0,
            expanded["treasury"]["balance"].as_f64().unwrap()
        );
        assert_eq!(
            city.economy().freight_pressure(city.tick).fleet_capacity,
            previous + 5
        );
        assert!(city.expand_freight_slots(previous).is_err());
        assert_eq!(city.save_file().unwrap(), after);
        assert_eq!(City::load(&after).unwrap().save_file().unwrap(), after);
        assert!(replay.redo(&city.journal().entries().last().unwrap().edit));
        assert_eq!(replay.save_file().unwrap(), after);
    }

    #[test]
    fn freight_dispatch_ordering_is_optional_validated_and_journaled() {
        use crate::city::City;
        let mut city = City::living().ok().unwrap();
        let before = city.save_file().unwrap();
        let mut replay = City::load(&before).unwrap();
        assert_eq!(
            city.economy().dispatch_ordering(),
            DispatchOrdering::SupplyFirst
        );
        assert!(!String::from_utf8_lossy(&before).contains("dispatchOrdering"));
        city.set_dispatch_ordering(DispatchOrdering::OldestFirst);
        let saved = city.save_file().unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(
            loaded.economy().dispatch_ordering(),
            DispatchOrdering::OldestFirst
        );
        assert!(replay.redo(&city.journal().entries().last().unwrap().edit));
        for _ in 0..30 {
            city.step().unwrap();
            loaded.step().unwrap();
            replay.step().unwrap();
        }
        assert_eq!(city.save_file(), loaded.save_file());
        assert_eq!(replay.save_file(), loaded.save_file());
        let mut invalid: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        invalid["economyDomain"]["freightVehicles"]["dispatchOrdering"] =
            serde_json::json!("unknown");
        assert!(City::load(&serde_json::to_vec(&invalid).unwrap()).is_err());
        loaded.set_dispatch_ordering(DispatchOrdering::SupplyFirst);
        assert!(
            !String::from_utf8_lossy(&loaded.save_file().unwrap()).contains("dispatchOrdering")
        );
    }

    #[test]
    fn loading_overflow_returns_real_cargo_then_retries_without_settlement() {
        with_freight_fixture(|mut economy, around| {
            economy.orders.cancel_if(|_| true);
            let good = Commodity::ConsumerGoods;
            let buyer = FirmNumber::new(2);
            economy.orders.add(good, 5.0, Partner::Firm(buyer), None, 1);
            economy.books.close(economy.firms.iter());
            let total = economy.goods_accounted();
            let before_accounts = economy.saved_accounts();
            let mut saved = serde_json::to_value(economy.trucks.saved(around.network)).unwrap();
            saved["loadingOverflow"] = serde_json::json!("returnAndRetry");
            saved["dispatchCapacity"] = serde_json::json!(1);
            economy.trucks = Trucks::load(
                serde_json::from_value(saved).unwrap(),
                &economy.grid,
                around.network,
            )
            .unwrap();
            economy.send_trucks(12, around);
            assert_eq!(economy.trucks.list().len(), 1);
            let original = economy.trucks.list()[0].shipment;
            assert_ne!(
                original.ends[0], original.ends[1],
                "fixture must have a real road leg"
            );
            let buyer_stock = economy.firms[buyer].stocks.get(good).on_hand;
            let mut replay = economy.clone();
            replay.trucks = Trucks::load(
                economy.trucks.saved(around.network),
                &economy.grid,
                around.network,
            )
            .unwrap();
            for version in [&mut economy, &mut replay] {
                let mut junctions = Junctions::default();
                for tick in 13..113 {
                    version.move_trucks(tick, around, &mut junctions, |_, _| Bay::Full);
                }
                assert_eq!(
                    version.totals.deliveries, 0,
                    "full bay must not settle a load"
                );
                assert_eq!(version.saved_accounts(), before_accounts);
                assert_eq!(version.goods_accounted(), total);
                assert_eq!(version.firms[buyer].stocks.get(good).on_hand, buyer_stock);
                assert_eq!(version.trucks.left(), 1);
                let retried = version.orders.get(original.order).unwrap();
                assert_eq!(retried.status, OrderStatus::Waiting);
                assert_eq!(retried.created_tick, 1);
                assert_eq!(retried.quantity, original.quantity);
                assert!(retried.shipment.is_none());
                assert!(version.are_shipments_right());
                assert!(
                    version
                        .open_books()
                        .values()
                        .all(crate::economy::sector_books::adds_up)
                );
                version.send_trucks(212, around);
                assert_eq!(version.trucks.list().len(), 1);
                let second = version.trucks.list()[0].shipment;
                assert_eq!(second.order, original.order);
                assert_ne!(second.number, original.number);
                for tick in 213..313 {
                    version.move_trucks(tick, around, &mut junctions, |_, _| Bay::Free);
                }
                assert_eq!(version.totals.deliveries, 1);
                assert_eq!(
                    version.orders.get(original.order).unwrap().status,
                    OrderStatus::Delivered
                );
                assert_eq!(version.goods_accounted(), total);
                assert_eq!(
                    version.firms[buyer].stocks.get(good).on_hand,
                    buyer_stock + 5.0
                );
                assert!(version.are_shipments_right());
                assert!(
                    version
                        .open_books()
                        .values()
                        .all(crate::economy::sector_books::adds_up)
                );
            }
            assert_eq!(economy.saved(around.network), replay.saved(around.network));
        });
    }

    #[test]
    fn loading_overflow_save_roundtrip_and_invalid_policy() {
        use crate::city::City;
        let city = City::living().ok().unwrap();
        let before = city.save_file().unwrap();
        assert!(!String::from_utf8_lossy(&before).contains("loadingOverflow"));
        let mut saved: serde_json::Value = serde_json::from_slice(&before).unwrap();
        saved["economyDomain"]["freightVehicles"]["loadingOverflow"] =
            serde_json::json!("returnAndRetry");
        let loaded = City::load(&serde_json::to_vec(&saved).unwrap()).unwrap();
        let exact: serde_json::Value =
            serde_json::from_slice(&loaded.save_file().unwrap()).unwrap();
        assert_eq!(
            exact["economyDomain"]["freightVehicles"]["loadingOverflow"],
            "returnAndRetry"
        );
        // Older versions must not silently acquire the new mode.
        let mut legacy = saved.clone();
        legacy["saveFormat"] = serde_json::json!(1);
        let imported = prism_domain::compat::city_save::import_city_save_json(
            &serde_json::to_vec(&legacy).unwrap(),
        );
        assert!(
            matches!(imported, Err(prism_domain::error::P2AError::Decode { message })
            if message == "economyDomain.freightVehicles.loadingOverflow requires save format 2")
        );
        saved["economyDomain"]["freightVehicles"]["loadingOverflow"] = serde_json::json!("invalid");
        assert!(City::load(&serde_json::to_vec(&saved).unwrap()).is_err());
    }

    #[test]
    fn loading_overflow_typed_edit_and_replay_preserve_independent_freight_policies() {
        use crate::city::City;
        let mut city = City::living().ok().unwrap();
        city.set_dispatch_ordering(DispatchOrdering::OldestFirst);
        city.set_warehouse_admission(WarehouseAdmission::ShelfSpace);
        let before = city.save_file().unwrap();
        let mut replay = City::load(&before).unwrap();
        assert_eq!(
            city.economy().loading_overflow(),
            LoadingOverflow::StreetFallback
        );
        city.set_loading_overflow(LoadingOverflow::ReturnAndRetry);
        let saved = city.save_file().unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(
            loaded.economy().loading_overflow(),
            LoadingOverflow::ReturnAndRetry
        );
        assert_eq!(
            loaded.economy().dispatch_ordering(),
            DispatchOrdering::OldestFirst
        );
        assert_eq!(
            loaded.economy().warehouse_admission(),
            WarehouseAdmission::ShelfSpace
        );
        assert!(replay.redo(&city.journal().entries().last().unwrap().edit));
        for _ in 0..30 {
            city.step().unwrap();
            loaded.step().unwrap();
            replay.step().unwrap();
        }
        assert_eq!(city.save_file(), loaded.save_file());
        assert_eq!(replay.save_file(), loaded.save_file());
        loaded.set_loading_overflow(LoadingOverflow::StreetFallback);
        assert!(!String::from_utf8_lossy(&loaded.save_file().unwrap()).contains("loadingOverflow"));
    }

    #[test]
    fn loading_overflow_uses_actual_designated_parking_bays_for_return_and_retry() {
        use crate::parking::Parking;
        use crate::roads::RoadKind;
        with_freight_fixture(|mut economy, around| {
            economy.orders.cancel_if(|_| true);
            let buyer = FirmNumber::new(2);
            let good = Commodity::ConsumerGoods;
            economy.orders.add(good, 5.0, Partner::Firm(buyer), None, 1);
            economy.set_loading_overflow(LoadingOverflow::ReturnAndRetry);
            economy.books.close(economy.firms.iter());
            let total = economy.goods_accounted();
            economy.send_trucks(12, around);
            let shipment = economy.trucks.list()[0].shipment;
            let sampled = |economy: &Economy| {
                let before = economy.saved(around.network);
                let report = economy.business_network();
                assert_eq!(economy.saved(around.network), before);
                report
            };
            let dispatched = sampled(&economy);
            assert_eq!(dispatched.local_connections, 1);
            assert_eq!(
                (
                    dispatched.goods[0].local.trucks,
                    dispatched.goods[0].local.units
                ),
                (1, 5.0)
            );
            assert_eq!(dispatched.goods[0].waiting_supply.orders, 0);
            let width = economy.grid.width;
            let cell = economy.firms[buyer].cell;
            let location = |cell| format!("{},{}", cell % width, cell / width);
            let building = format!("building:lot:{}", location(cell));
            let facility = format!("inv:curb:{building}");
            let mut roads = vec![None; economy.grid.len()];
            roads[24..36].fill(Some(RoadKind::Local));
            let saved = serde_json::from_value(serde_json::json!({
                "curbRegulationOverrides": [{"segmentId": location(shipment.ends[1]), "regulation": "loading"}],
                "facilities": [{
                    "id": facility, "destinationId": building, "capacity": 2, "occupied": 0,
                    "legal": true, "pricePerTrip": 0.0, "baseSearchTicks": 6.0, "curbRegulation": "loading"
                }],
                "reservations": []
            })).unwrap();
            let mut parking = Parking::load(saved, &economy.grid, &roads).unwrap();
            let mut junctions = Junctions::default();
            for tick in 13..113 {
                parking.advance(tick, std::iter::empty(), HashSet::new);
                // Model two other deliveries using actual parking reservations. Their
                // holds expire normally and the next arrivals fill the same two bays.
                for name in ["freight-vehicle:99", "freight-vehicle:100"] {
                    assert_eq!(parking.unload(cell, width, name, tick), Bay::Free);
                }
                economy.move_trucks(tick, around, &mut junctions, |at, truck| {
                    parking.unload(at, width, truck, tick)
                });
            }
            let busy = parking.saved(width);
            assert_eq!(busy.facilities[0].occupied, 2);
            assert_eq!(busy.reservations.len(), 2);
            assert!(
                !busy
                    .reservations
                    .iter()
                    .any(|hold| hold.vehicle_id == "freight-vehicle:1")
            );
            assert_eq!(economy.totals.deliveries, 0);
            assert_eq!(
                economy.orders.get(shipment.order).unwrap().status,
                OrderStatus::Waiting
            );
            assert_eq!(economy.goods_accounted(), total);

            // Actual full-bay return makes the original order unassigned; no phantom link.
            let returned = sampled(&economy);
            assert_eq!(returned.local_connections, 0);
            assert!(returned.links.is_empty());
            assert_eq!(
                (
                    returned.goods[0].local.trucks,
                    returned.goods[0].local.units
                ),
                (0, 0.0)
            );
            assert_eq!(
                (
                    returned.goods[0].waiting_supply.orders,
                    returned.goods[0].waiting_supply.units
                ),
                (1, 5.0)
            );

            parking.advance(212, std::iter::empty(), HashSet::new);
            assert!(parking.saved(width).reservations.is_empty());
            economy.send_trucks(212, around);
            let second = economy.trucks.list()[0].shipment;
            assert_eq!(second.order, shipment.order);
            let retried = sampled(&economy);
            assert_eq!(retried.local_connections, 1);
            assert_eq!(
                (retried.goods[0].local.trucks, retried.goods[0].local.units),
                (1, 5.0)
            );
            assert_eq!(retried.goods[0].waiting_supply.orders, 0);
            let mut settled_with_bay = false;
            for tick in 213..313 {
                parking.advance(tick, std::iter::empty(), HashSet::new);
                economy.move_trucks(tick, around, &mut junctions, |at, truck| {
                    parking.unload(at, width, truck, tick)
                });
                settled_with_bay |= parking
                    .saved(width)
                    .reservations
                    .iter()
                    .any(|hold| hold.vehicle_id == "freight-vehicle:2");
            }
            assert!(settled_with_bay);
            assert_eq!(economy.totals.deliveries, 1);
            assert_eq!(
                economy.orders.get(shipment.order).unwrap().status,
                OrderStatus::Delivered
            );
            assert_eq!(economy.goods_accounted(), total);
            assert!(economy.are_shipments_right());
            let delivered = sampled(&economy);
            assert!(delivered.goods.is_empty());
            assert!(delivered.links.is_empty());
            assert_eq!(delivered.local_connections, 0);
        });
    }

    #[test]
    fn warehouse_admission_does_not_double_book_the_last_five_units() {
        with_freight_fixture(|mut economy, around| {
            let buyer = warehouse_fixture(&mut economy, around.network, 10.0);
            let good = Commodity::ConsumerGoods;
            let original = economy.goods_accounted();
            economy.send_trucks(12, around);
            assert_eq!(
                economy.trucks.list().len(),
                1,
                "only one load fits on the remaining shelf"
            );
            assert_eq!(economy.orders.waiting().count(), 2);
            assert_eq!(economy.firms[buyer].stocks.get(good).on_hand, 5.0);
            assert_eq!(economy.goods_accounted(), original);
            assert_eq!(economy.totals.deliveries, 0);
            let mut junctions = Junctions::default();
            for tick in 13..113 {
                economy.move_trucks(tick, around, &mut junctions, |_, _| Bay::Free);
            }
            assert_eq!(economy.firms[buyer].stocks.get(good).on_hand, 10.0);
            assert_eq!(economy.goods_accounted(), original);
            assert_eq!(economy.totals.deliveries, 1);
            economy.send_trucks(112, around);
            assert!(economy.trucks.list().is_empty());
            assert_eq!(economy.orders.waiting().count(), 2);
        });
    }

    #[test]
    fn warehouse_admission_retains_return_space_until_the_outbound_order_settles() {
        with_freight_fixture(|mut economy, around| {
            let warehouse = warehouse_fixture(&mut economy, around.network, 5.0);
            let (seller, outlet) = (FirmNumber::new(1), FirmNumber::new(11));
            let good = Commodity::ConsumerGoods;
            economy.orders.cancel_if(|_| true);
            for empty in [seller, outlet] {
                economy.firms.get_mut(empty).unwrap().stocks.take(good, 5.0);
            }
            economy
                .orders
                .add(good, 5.0, Partner::Firm(outlet), None, 12);
            economy.send_trucks(12, around);
            let cargo = &economy.trucks.list()[0].shipment;
            assert_eq!(cargo.from, Partner::Firm(warehouse));

            economy.firms.get_mut(seller).unwrap().stocks.put(good, 5.0);
            economy
                .orders
                .add(good, 5.0, Partner::Firm(warehouse), None, 13);
            let all_goods = economy.goods_accounted();
            economy.send_trucks(13, around);
            assert_eq!(
                economy.trucks.list().len(),
                1,
                "the outbound load might still come back"
            );
            assert_eq!(economy.orders.waiting().count(), 1);
            assert_eq!(economy.firms[warehouse].stocks.get(good).on_hand, 0.0);

            let mut cancelled = economy.clone();
            cancelled.forget_building(38, 14);
            assert!(cancelled.trucks.list().is_empty());
            assert_eq!(cancelled.goods_accounted(), all_goods);
            assert_eq!(cancelled.firms[warehouse].stocks.get(good).on_hand, 5.0);
            assert_eq!(cancelled.totals.deliveries, 0);
            assert!(cancelled.are_shipments_right());

            let saved = economy.trucks.saved(around.network);
            let mut replay = economy.clone();
            replay.trucks = Trucks::load(saved, &economy.grid, around.network).unwrap();
            for city in [&mut economy, &mut replay] {
                let mut junctions = Junctions::default();
                for tick in 14..100 {
                    city.move_trucks(tick, around, &mut junctions, |_, _| Bay::Free);
                }
                assert_eq!(city.totals.deliveries, 1);
                city.send_trucks(112, around);
                assert_eq!(city.trucks.list().len(), 1);
                let new_load = &city.trucks.list()[0].shipment;
                assert_eq!(new_load.to, Partner::Firm(warehouse));
                assert_eq!(city.goods_accounted(), all_goods);
                assert!(city.are_shipments_right());
            }
            assert_eq!(economy.saved(around.network), replay.saved(around.network));
        });
    }

    #[test]
    fn warehouse_admission_protects_a_truck_return_during_processing() {
        with_freight_fixture(|mut economy, around| {
            let warehouse = warehouse_fixture(&mut economy, around.network, 5.0);
            let (seller, outlet) = (FirmNumber::new(1), FirmNumber::new(11));
            let input = Commodity::ManufacturedGoods;
            let good = Commodity::ConsumerGoods;
            economy.orders.cancel_if(|_| true);
            for empty in [seller, outlet] {
                economy.firms.get_mut(empty).unwrap().stocks.take(good, 5.0);
            }
            economy
                .orders
                .add(good, 5.0, Partner::Firm(outlet), None, 12);
            economy.send_trucks(12, around);
            let firm = economy.firms.get_mut(warehouse).unwrap();
            firm.filled_jobs = firm.job_capacity;
            firm.stocks.put(input, 10.0);
            let sector = firm.sector();
            // Begin the sector books after the fixture's manually seeded stocks.
            economy.books.close(economy.firms.iter());
            let conditions = EconomyInput {
                utility_ratio: 1.0,
                service_ratio: 1.0,
                attendance: 1.0,
                person_accessibility: 1.0,
                tax_rate: 0.0,
                emissions: Default::default(),
                incomes: Default::default(),
            };

            let mut baseline = economy.clone();
            baseline.set_warehouse_admission(WarehouseAdmission::Unrestricted);
            baseline.work(&conditions, around, None);
            let actual_output = baseline.firms[warehouse].stocks.get(good).on_hand;
            assert!(actual_output > 0.0);
            let ordinary_books = baseline.books.with(baseline.firms.iter());
            let ordinary = &ordinary_books[&sector];
            assert!(crate::economy::sector_books::adds_up(ordinary));
            assert_eq!(ordinary.flows.made[good as usize], actual_output);

            economy.work(&conditions, around, None);
            let firm = &economy.firms[warehouse];
            assert_eq!(firm.stocks.get(good).on_hand, 0.0);
            assert_eq!(firm.stocks.get(input).on_hand, 10.0);
            let shelves = economy.warehouse_shelves(firm).unwrap();
            let held = shelves
                .iter()
                .find(|shelf| shelf.commodity == good)
                .unwrap();
            assert_eq!(held.return_hold, 5.0);
            assert_eq!(held.free(), 0.0);
            assert_eq!(economy.totals.wholesale_throughput, 0.0);
            let limited_books = economy.books.with(economy.firms.iter());
            let limited = &limited_books[&sector];
            assert!(crate::economy::sector_books::adds_up(limited));
            assert_eq!(limited.flows.made[good as usize], 0.0);
            assert_eq!(limited.flows.used[input as usize], 0.0);
        });
    }

    #[test]
    fn warehouse_admission_is_journaled_optional_and_validated() {
        use crate::city::City;
        let mut original = City::living().ok().unwrap();
        let baseline = original.save_file().unwrap();
        let mut replay = City::load(&baseline).unwrap();
        assert_eq!(
            replay.economy().warehouse_admission(),
            WarehouseAdmission::Unrestricted
        );
        assert!(!String::from_utf8_lossy(&baseline).contains("warehouseAdmission"));
        original.set_warehouse_admission(WarehouseAdmission::ShelfSpace);
        let saved = original.save_file().unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(
            loaded.economy().warehouse_admission(),
            WarehouseAdmission::ShelfSpace
        );
        assert!(replay.redo(&original.journal().entries().last().unwrap().edit));
        for _ in 0..8 {
            original.step().unwrap();
            loaded.step().unwrap();
            replay.step().unwrap();
        }
        assert_eq!(original.save_file(), loaded.save_file());
        assert_eq!(replay.save_file(), loaded.save_file());
        let mut damaged: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        damaged["economyDomain"]["freightVehicles"]["warehouseAdmission"] =
            serde_json::json!("bounded");
        assert!(City::load(&serde_json::to_vec(&damaged).unwrap()).is_err());
        loaded.set_warehouse_admission(WarehouseAdmission::Unrestricted);
        assert!(
            !String::from_utf8_lossy(&loaded.save_file().unwrap()).contains("warehouseAdmission")
        );
    }

    #[test]
    fn domestic_price_lock_preserves_actual_dispatch_index_and_conservation() {
        with_freight_fixture(|mut economy, around| {
            let good = Commodity::ConsumerGoods;
            let buyer = FirmNumber::new(2);
            economy.markets.goods[good as usize] = 0.8;
            let mut live = economy.clone();
            economy.set_domestic_price_lock(true);
            economy.send_trucks(10, around);
            live.send_trucks(10, around);
            assert_eq!(economy.trucks.list().len(), 2);
            assert!(
                economy
                    .trucks
                    .list()
                    .iter()
                    .all(|t| t.shipment.locked_index == Some(0.8))
            );
            assert!(
                live.trucks
                    .list()
                    .iter()
                    .all(|t| t.shipment.locked_index.is_none())
            );
            let total = economy.goods_accounted();
            // A policy change only applies to new dispatches.
            economy.set_domestic_price_lock(false);
            economy.markets.goods[good as usize] = 1.3;
            live.markets.goods[good as usize] = 1.3;
            for model in [&mut economy, &mut live] {
                let mut junctions = Junctions::default();
                for tick in 11..250 {
                    model.move_trucks(tick, around, &mut junctions, |_, _| Bay::Free);
                }
                assert_eq!(model.totals.deliveries, 2);
                assert_eq!(model.goods_accounted(), total);
                let input = model.firms.get_mut(buyer).unwrap().book().input_cost;
                let revenue: f64 = [1, 11]
                    .iter()
                    .map(|&number| {
                        model
                            .firms
                            .get_mut(FirmNumber::new(number))
                            .unwrap()
                            .book()
                            .revenue
                    })
                    .sum();
                assert_eq!(input, revenue);
            }
            let base = economy.definitions.goods().price(good) * 10.0;
            assert!(
                (economy.firms.get_mut(buyer).unwrap().book().input_cost - base * 0.8).abs() < 1e-9
            );
            assert!(
                (live.firms.get_mut(buyer).unwrap().book().input_cost - base * 1.3).abs() < 1e-9
            );
        });
    }

    #[test]
    fn domestic_price_lock_requotes_returned_freight_and_validates_saved_index() {
        with_freight_fixture(|mut economy, around| {
            let good = Commodity::ConsumerGoods;
            economy.set_domestic_price_lock(true);
            economy.markets.goods[good as usize] = 0.8;
            economy.send_trucks(10, around);
            let saved = economy.trucks.saved(around.network);
            assert_eq!(saved.vehicles[0].shipment.locked_index, Some(0.8));
            assert_eq!(
                Trucks::load(saved.clone(), &economy.grid, around.network).unwrap(),
                economy.trucks
            );
            for bad in [0.69, 1.41, f64::NAN, f64::INFINITY] {
                let mut invalid = saved.clone();
                invalid.vehicles[0].shipment.locked_index = Some(bad);
                assert!(Trucks::load(invalid, &economy.grid, around.network).is_err());
            }
            let mut invalid = saved.clone();
            invalid.vehicles[0].shipment.origin_kind = prism_domain::economy::PartnerKind::Gateway;
            invalid.vehicles[0].shipment.origin_id = Place::of(0, economy.grid.width).gateway_id();
            assert!(Trucks::load(invalid, &economy.grid, around.network).is_err());
            let all = economy.goods_accounted();
            let returned = economy.trucks.remove_if(|_| true);
            economy.end_shipments(
                returned
                    .into_iter()
                    .map(|shipment| Ending {
                        shipment,
                        lateness: None,
                    })
                    .collect(),
                around.surcharges,
            );
            assert_eq!(economy.totals.deliveries, 0);
            assert_eq!(economy.goods_accounted(), all);
            economy.markets.goods[good as usize] = 1.3;
            economy.send_trucks(11, around);
            assert_eq!(economy.trucks.list().len(), 2);
            assert!(
                economy
                    .trucks
                    .list()
                    .iter()
                    .all(|t| t.shipment.locked_index == Some(1.3))
            );
            assert_eq!(economy.goods_accounted(), all);
        });
    }

    #[test]
    fn domestic_price_lock_typed_policy_save_and_legacy_rejection() {
        use crate::city::City;
        let mut city = City::living().ok().unwrap();
        let baseline = city.save_file().unwrap();
        let mut replay = City::load(&baseline).unwrap();
        assert!(!city.economy().domestic_price_lock());
        assert!(!String::from_utf8_lossy(&baseline).contains("domesticPriceLock"));
        city.set_domestic_price_lock(true);
        let saved = city.save_file().unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert!(loaded.economy().domestic_price_lock());
        assert!(replay.redo(&city.journal().entries().last().unwrap().edit));
        for _ in 0..8 {
            city.step().unwrap();
            loaded.step().unwrap();
            replay.step().unwrap();
        }
        assert_eq!(city.save_file(), loaded.save_file());
        assert_eq!(replay.save_file(), loaded.save_file());
        let mut legacy: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        legacy["saveFormat"] = serde_json::json!(1);
        let imported = prism_domain::compat::city_save::import_city_save_json(
            &serde_json::to_vec(&legacy).unwrap(),
        );
        assert!(
            matches!(imported, Err(prism_domain::error::P2AError::Decode { message })
            if message == "domestic freight price locks require save format 2")
        );
        let mut invalid: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        invalid["economyDomain"]["markets"]["domesticPriceLock"] = serde_json::json!("invalid");
        assert!(City::load(&serde_json::to_vec(&invalid).unwrap()).is_err());
        loaded.set_domestic_price_lock(false);
        assert!(
            !String::from_utf8_lossy(&loaded.save_file().unwrap()).contains("domesticPriceLock")
        );
    }

    #[test]
    fn receiving_window_defers_inventory_and_settles_each_order_once() {
        use prism_domain::economy::ReceivingWindow;
        with_freight_fixture(|mut economy, around| {
            economy.send_trucks(10, around);
            assert_eq!(economy.trucks.list().len(), 2);
            let mut baseline = economy.clone();
            let mut junctions = Junctions::default();
            let first = (11..250)
                .find(|tick| {
                    baseline.move_trucks(*tick, around, &mut junctions, |_, _| Bay::Free);
                    baseline.totals.deliveries > 0
                })
                .expect("baseline trucks reach the buyer");
            let window = if first % 50 < 25 {
                ReceivingWindow::Late
            } else {
                ReceivingWindow::Early
            };
            let opens = first + window.wait(first);
            assert!(opens > first);
            economy.set_receiving_window(window);
            let buyer = FirmNumber::new(2);
            let good = Commodity::ConsumerGoods;
            let mut junctions = Junctions::default();
            for tick in 11..opens {
                economy.move_trucks(tick, around, &mut junctions, |_, _| {
                    panic!("bay requested before receiving opened")
                });
                assert_eq!(
                    economy
                        .trucks
                        .list()
                        .iter()
                        .map(|it| it.shipment.quantity)
                        .sum::<f64>(),
                    10.0
                );
                assert_eq!(economy.totals.deliveries, 0);
                assert_eq!(economy.firms[buyer].stocks.get(good).on_hand, 0.0);
            }
            let mut failed = economy.clone();
            let cargos = failed.trucks.remove_if(|_| true);
            failed.end_shipments(
                cargos
                    .into_iter()
                    .map(|shipment| Ending {
                        shipment,
                        lateness: None,
                    })
                    .collect(),
                around.surcharges,
            );
            assert_eq!(failed.orders.waiting().count(), 3);
            assert_eq!(failed.totals.deliveries, 0);
            for n in [1, 11] {
                assert_eq!(
                    failed.firms[FirmNumber::new(n)].stocks.get(good).on_hand,
                    5.0
                );
            }
            for tick in opens..opens + 100 {
                economy.move_trucks(tick, around, &mut junctions, |_, _| Bay::Free);
            }
            assert!(economy.trucks.list().is_empty());
            assert_eq!(economy.firms[buyer].stocks.get(good).on_hand, 10.0);
            assert_eq!(economy.totals.deliveries, 2);
            assert_eq!(economy.orders.waiting().count(), 1);
            let input = economy.firms.get_mut(buyer).unwrap().book().input_cost;
            let revenue: f64 = [1, 11]
                .iter()
                .map(|&n| {
                    economy
                        .firms
                        .get_mut(FirmNumber::new(n))
                        .unwrap()
                        .book()
                        .revenue
                })
                .sum();
            assert!(input > 0.0);
            assert_eq!(input, revenue);
        });
    }

    #[test]
    #[ignore = "release-mode supplier lookup benchmark"]
    fn freight_supplier_index_benchmark() {
        use std::{hint::black_box, time::Instant};
        let firms = firms(5000);
        let orders: Vec<_> = (1..=500)
            .map(|n| order(Commodity::ConsumerGoods, 2.0, FirmNumber::new(n)))
            .collect();
        for order in &orders {
            assert_eq!(
                values(
                    SupplierIndex::new(&firms, &orders).offers(&firms, order),
                    order
                ),
                values(scan(&firms, order), order)
            );
        }
        let mut baseline = Vec::new();
        let mut indexed = Vec::new();
        for _ in 0..7 {
            let start = Instant::now();
            for order in &orders {
                black_box(scan(black_box(&firms), order));
            }
            baseline.push(start.elapsed().as_micros());
            let start = Instant::now();
            let index = SupplierIndex::new(black_box(&firms), &orders);
            for order in &orders {
                black_box(index.offers(&firms, order));
            }
            indexed.push(start.elapsed().as_micros());
        }
        baseline.sort_unstable();
        indexed.sort_unstable();
        println!(
            "ECO-06 5000 firms x 500 orders median seven rounds, scan={} us,index={} us",
            baseline[3], indexed[3]
        );
    }

    #[test]
    fn nobody_sends_goods_to_or_from_firms_that_closed_together() {
        use crate::city::City;

        let mut city = City::living().ok().unwrap();
        for _ in 0..1_000 {
            city.step().unwrap();
        }
        let mut economy = city.economy().clone();
        let orders = economy.orders.active();
        let firms: BTreeSet<_> = orders.filter_map(|it| it.destination.firm()).collect();
        let closed: HashSet<_> = firms.iter().copied().take(2).collect();
        assert_eq!(closed.len(), 2, "too few firms wait for goods");
        let is_of = |order: &Order| {
            let both = [order.destination.firm(), order.exporter];
            both.into_iter().flatten().any(|it| closed.contains(&it))
        };
        let others = economy.orders.active().filter(|it| !is_of(it)).count();
        economy.cancel_orders(&closed);
        let left: Vec<_> = economy.orders.active().collect();
        assert!(!left.iter().any(|it| is_of(it)));
        assert_eq!(left.len(), others);
    }
}
