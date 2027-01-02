//! Businesses, their workers, goods and money, and the trucks between them, as the
//! game saves them.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::sectors::SavedSectors;

/// In the order the game goes through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Commodity {
    IndustrialInputs,
    ManufacturedGoods,
    ConsumerGoods,
    /// Goods of mods, in the order in which the city got them.
    Extra1,
    Extra2,
    Extra3,
    Extra4,
}

impl Commodity {
    pub const ALL: [Self; 7] = [
        Self::IndustrialInputs,
        Self::ManufacturedGoods,
        Self::ConsumerGoods,
        Self::Extra1,
        Self::Extra2,
        Self::Extra3,
        Self::Extra4,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirmKind {
    RetailLocal,
    WholesaleLogistics,
    LightManufacturing,
    AssemblyManufacturing,
    /// Works for firms and people everywhere, and sells no goods.
    Office,
}

/// The lines of business that firms can be in. The game knows more, but no firm can
/// enter those.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sector {
    FoodProcessing,
    ConstructionMaterials,
    SteelMetals,
    Machinery,
    Automotive,
    LogisticsWarehousing,
    Wholesale,
    Retail,
    Hospitality,
    ProfessionalServices,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FirmStatus {
    /// Waits for a chance to open.
    Forming,
    Operating,
    Distressed,
    Closed,
}

/// What troubles a firm, or why it closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trouble {
    #[serde(rename = "building removed")]
    Removed,
    #[serde(rename = "sustained negative operating health")]
    Losses,
    #[serde(rename = "insolvent: debt above credit limit")]
    Insolvent,
    #[serde(rename = "input cost")]
    InputCost,
    #[serde(rename = "wage cost")]
    WageCost,
    #[serde(rename = "utility cost")]
    UtilityCost,
    #[serde(rename = "tax burden")]
    TaxBurden,
    #[serde(rename = "logistics cost")]
    LogisticsCost,
    #[serde(rename = "shortage penalty")]
    ShortagePenalty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FirmZone {
    Commercial,
    Industrial,
}

/// Everything about businesses except their accounts, which came later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedEconomy {
    pub firms: SavedFirms,
    pub inventories: SavedInventories,
    pub trade: SavedTrade,
    pub orders: SavedOrders,
    pub freight_vehicles: SavedTrucks,
    pub next_shipment_id: u64,
    /// For which version of the roads the gateways were last worked out. -1 for none.
    pub last_graph_revision: i64,
    pub financials: Vec<SavedFinancials>,
    pub business_formations: u64,
    pub business_closures: u64,
    pub industrial_output: f64,
    pub wholesale_throughput: f64,
    pub retail_sales: f64,
    pub freight_delay_total: f64,
    pub freight_deliveries: u64,
    pub logistics_cost_total: f64,
    pub logistics_shipments: u64,
    pub employment: Employment,
    /// Absent if everything costs what it usually does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub markets: Option<SavedMarkets>,
    /// Absent if there are no firms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sectors: Option<SavedSectors>,
    /// Explicit import bookings per gateway. Omitted for legacy dispatch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gateway_import_quotas: Vec<SavedGatewayImportQuota>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGatewayImportQuota {
    pub gateway_id: String,
    pub units: u32,
}

/// What things cost, compared to usual. The numbers are not checked here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedMarkets {
    /// Goods, in the order of `Commodity`. Those of mods are absent if they are as usual.
    pub goods: Vec<f64>,
    pub region: Vec<f64>,
    /// By skill, the simplest first.
    pub wages: [f64; 3],
    /// What came from the region this month, less what went there.
    pub bought: Vec<f64>,
    /// Opt-in index lock for newly dispatched local firm-to-firm freight.
    #[serde(
        default,
        rename = "domesticPriceLock",
        skip_serializing_if = "is_false"
    )]
    pub domestic_price_lock: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFirms {
    pub firms: Vec<SavedFirm>,
    pub next_id: u64,
    pub seed: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFirm {
    pub id: String,
    pub building_id: String,
    pub zone: FirmZone,
    pub archetype: FirmKind,
    pub status: FirmStatus,
    pub job_capacity: u32,
    pub filled_jobs: u32,
    pub vacancies: u32,
    pub productivity: f64,
    /// From 0 to 1.
    pub cash_health: f64,
    pub consecutive_loss_cycles: u64,
    pub consecutive_recovery_cycles: u64,
    pub formation_tick: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure_tick: Option<u64>,
    pub last_operating_margin: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distress_reason: Option<Trouble>,
    /// Its line of business, if that is one of a mod.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade: Option<String>,
    /// Remaining productive shifts of purchased equipment; absent at usual capacity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment_shifts: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedInventories {
    pub records: Vec<SavedStock>,
    pub cargo: Vec<SavedCargo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedStock {
    pub firm_id: String,
    pub commodity: Commodity,
    pub record: Stock,
}

/// How much of a commodity a firm has.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stock {
    pub on_hand: f64,
    /// It orders more when it has less than this.
    pub target_stock: f64,
    pub storage_capacity: f64,
    /// The game has never reserved anything.
    pub reserved_inbound: f64,
    pub reserved_outbound: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCargo {
    pub token: SavedCargoToken,
    pub status: CargoStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CargoStatus {
    InTransit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCargoToken {
    pub shipment_id: String,
    /// Not for imports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_firm_id: Option<String>,
    pub commodity: Commodity,
    pub quantity: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTrade {
    pub gateways: Vec<SavedGateway>,
    pub cumulative_imports: f64,
    pub cumulative_exports: f64,
    pub cumulative_import_value: f64,
    pub cumulative_export_value: f64,
}

/// Where a road leaves the map. Only the place differs between gateways.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGateway {
    pub id: String,
    pub node_id: String,
    pub x: f64,
    pub y: f64,
    pub import_capacity: f64,
    pub export_capacity: f64,
    pub inbound_queue: f64,
    pub outbound_queue: f64,
    pub external_price_index: BTreeMap<Commodity, f64>,
    pub external_demand_index: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedOrders {
    pub orders: Vec<SavedOrder>,
    pub next_order_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartnerKind {
    Firm,
    Gateway,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrderStatus {
    Waiting,
    Dispatched,
    Delivered,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedOrder {
    pub id: String,
    pub commodity: Commodity,
    pub quantity: f64,
    pub destination_kind: PartnerKind,
    pub destination_id: String,
    pub created_tick: u64,
    pub priority: f64,
    pub status: OrderStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_shipment_id: Option<String>,
    /// The firm that exports the goods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_firm_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTrucks {
    #[serde(default, skip_serializing_if = "ReceivingWindow::is_unrestricted")]
    pub receiving_window: ReceivingWindow,
    #[serde(default, skip_serializing_if = "WarehouseAdmission::is_unrestricted")]
    pub warehouse_admission: WarehouseAdmission,
    #[serde(default, skip_serializing_if = "DispatchOrdering::is_standard")]
    pub dispatch_ordering: DispatchOrdering,
    #[serde(default, skip_serializing_if = "LoadingOverflow::is_standard")]
    pub loading_overflow: LoadingOverflow,
    pub next_vehicle_id: u64,
    pub dispatch_capacity: u64,
    pub vehicles: Vec<SavedTruck>,
}

/// How competing orders are offered the existing freight fleet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DispatchOrdering {
    #[default]
    SupplyFirst,
    OldestFirst,
    LargestFirst,
}

impl DispatchOrdering {
    fn is_standard(&self) -> bool {
        *self == Self::SupplyFirst
    }
}

/// What a truck does at the existing patience limit if every designated loading bay is full.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LoadingOverflow {
    #[default]
    StreetFallback,
    ReturnAndRetry,
}

impl LoadingOverflow {
    fn is_standard(&self) -> bool {
        *self == Self::StreetFallback
    }
}

/// Whether new freight can dispatch without available shelf space at the receiving warehouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WarehouseAdmission {
    #[default]
    Unrestricted,
    ShelfSpace,
}

impl WarehouseAdmission {
    fn is_unrestricted(&self) -> bool {
        !self.is_limited()
    }

    pub fn is_limited(self) -> bool {
        self == Self::ShelfSpace
    }
}

/// The part of each 50-tick economic month when firms take delivery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReceivingWindow {
    #[default]
    Anytime,
    Early,
    Late,
}

impl ReceivingWindow {
    fn is_unrestricted(&self) -> bool {
        *self == Self::Anytime
    }

    /// Zero when the receiving door is open, otherwise ticks until it opens.
    pub fn wait(self, tick: u64) -> u64 {
        let phase = tick % 50;
        match self {
            Self::Early if phase >= 25 => 50 - phase,
            Self::Late if phase < 25 => 25 - phase,
            Self::Anytime | Self::Early | Self::Late => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TruckStatus {
    Moving,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTruck {
    pub id: String,
    pub shipment: SavedShipment,
    pub route_edge_ids: Vec<String>,
    pub current_edge_index: usize,
    pub edge_progress_ticks: u64,
    pub departure_tick: u64,
    pub expected_arrival_tick: f64,
    /// Older versions could save "not a number" as nothing.
    #[serde(deserialize_with = "number_or_zero")]
    pub delay_ticks: f64,
    pub status: TruckStatus,
}

fn number_or_zero<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    Option::deserialize(deserializer).map(Option::unwrap_or_default)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedShipment {
    pub id: String,
    pub order_id: String,
    pub commodity: Commodity,
    pub quantity: f64,
    pub vehicle_weight: f64,
    pub origin_kind: PartnerKind,
    pub origin_id: String,
    pub destination_kind: PartnerKind,
    pub destination_id: String,
    pub origin_node_id: String,
    pub destination_node_id: String,
    pub created_tick: u64,
    pub generalized_cost: f64,
    /// Absent on old, unlocked and gateway shipments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_index: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFinancials {
    pub firm_id: String,
    pub values: Financials,
}

/// What a firm earned and spent since it was last settled. The game keeps the tax
/// and the margin here at zero until then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Financials {
    pub revenue: f64,
    pub input_cost: f64,
    pub wage_cost: f64,
    pub utility_cost: f64,
    /// What the firm paid the city for water already. Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub water_cost: f64,
    /// What the firm paid the city for sewage already. Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub sewage_cost: f64,
    /// The tax on dirty air. Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub emission_cost: f64,
    pub tax_cost: f64,
    pub logistics_cost: f64,
    pub shortage_penalty: f64,
    pub operating_margin: f64,
}

/// People and jobs in the whole city.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Employment {
    pub workforce: u64,
    pub total_jobs: u64,
    pub employed: u64,
    pub unemployed: u64,
    pub vacancies: u64,
    pub unemployment_rate: f64,
}

/// The accounts of firms and of those they pay, in cents. In saves since V13.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAccounts {
    pub accounts: Vec<SavedAccount>,
    pub balances: Balances,
    pub flows: Statement,
    pub written_off: i64,
    pub insolvencies: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAccount {
    pub firm_id: String,
    pub sector: Sector,
    pub cash: i64,
    pub debt: i64,
    pub last: Statement,
    pub cumulative_revenue: i64,
    pub cumulative_profit: i64,
    pub cycles: u64,
    /// What the goods in stock cost at the last settlement. Absent if nobody counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<i64>,
    /// What its equipment is worth. Absent if nothing is worn out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment: Option<i64>,
    /// Losses that can still lower the tax on its profits. Absent if there are none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub losses: Option<i64>,
}

/// What everyone but the firms has. Below zero, they have paid more than they got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Balances {
    pub households: i64,
    pub landlords: i64,
    pub utilities: i64,
    pub lenders: i64,
    pub municipal: i64,
    pub region: i64,
}

/// What came in and went out, in cents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statement {
    pub revenue: i64,
    pub inputs: i64,
    /// How much more the goods in stock cost than before. Below zero if there are fewer.
    /// Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_no_money")]
    pub stocked: i64,
    pub payroll: i64,
    pub rent: i64,
    pub utilities: i64,
    /// Paid to the city when meters are read. Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_no_money")]
    pub water: i64,
    /// Paid to the city when sewage is collected. Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_no_money")]
    pub sewage: i64,
    pub logistics: i64,
    pub taxes: i64,
    /// Absent if it is nothing.
    #[serde(default, rename = "profitTax", skip_serializing_if = "is_no_money")]
    pub profit_tax: i64,
    /// What the city paid. Absent if it is nothing.
    #[serde(default, skip_serializing_if = "is_no_money")]
    pub subsidy: i64,
    /// For dirty air. Absent if it is nothing.
    #[serde(default, rename = "emissionTax", skip_serializing_if = "is_no_money")]
    pub emission_tax: i64,
    pub interest: i64,
    pub capex: i64,
    /// Voluntary private research contracts paid outside ordinary settlements.
    #[serde(default, skip_serializing_if = "is_no_money")]
    pub research: i64,
}

/// How long people have been without work. In saves since V33.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedUnemployment {
    pub last_tick: Option<u64>,
    /// Ticks without work, and for how many people. The longest is first.
    pub cohorts: Vec<(u64, u64)>,
}

fn is_nothing(value: &f64) -> bool {
    *value == 0.0
}

fn is_no_money(cents: &i64) -> bool {
    *cents == 0
}
