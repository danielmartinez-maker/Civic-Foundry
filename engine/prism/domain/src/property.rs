//! Owners, homes for sale and rent, loans and permits in a save. Money is in cents.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::compat::city_save::SavedZoneKind;
use crate::households::Band;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OwnerKind {
    Household,
    Landlord,
    Developer,
    Firm,
    Institutional,
    Government,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedOwner {
    pub owner_id: String,
    pub kind: OwnerKind,
    pub cash: i64,
    pub debt: i64,
    /// Older saves have none.
    #[serde(default)]
    pub construction_debt_cents: i64,
    pub purchases: i64,
    pub sales: i64,
}

/// Those who pay owners or get paid by them. With the cash of owners, it sums to zero.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Balances {
    pub lenders: i64,
    pub municipal: i64,
    pub region: i64,
    /// Older saves have none.
    #[serde(default)]
    pub households: i64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPropertyLedger {
    pub owners: Vec<SavedOwner>,
    pub balances: Balances,
    /// The number of the last deal in the ledger.
    pub last_posted_transaction: i64,
    pub transfers: i64,
    pub transfer_volume: i64,
    pub transfer_taxes: i64,
}

/// What the homes in a building ask. Premiums are in ten-thousandths of the usual price.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedListing {
    pub building_id: String,
    pub rent_premium: i64,
    pub price_premium: i64,
    pub rented: i64,
    pub owned: i64,
    pub leases: i64,
    pub sales: i64,
}

/// Homes that were sold, to compare others with.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedComparable {
    pub tick: i64,
    pub building_id: String,
    pub units: i64,
    pub price_per_unit: i64,
    pub appraisal_per_unit: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHomeMarket {
    pub listings: Vec<SavedListing>,
    /// The oldest first.
    pub comparables: Vec<SavedComparable>,
    /// In ten-thousandths.
    pub price_index: i64,
    pub leases_signed: i64,
    pub homes_sold: i64,
    pub rent_collected: i64,
    pub sale_volume: i64,
}

/// A loan for a home. The rate is for a year, in millionths.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMortgage {
    pub loan_id: String,
    pub building_id: String,
    pub band: Band,
    pub principal: i64,
    pub balance: i64,
    pub rate: i64,
    pub payment: i64,
    pub originated_tick: i64,
    pub months_paid: i64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct BandCounts {
    pub lower: i64,
    pub middle: i64,
    pub upper: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMortgages {
    /// The oldest first.
    pub loans: Vec<SavedMortgage>,
    pub next_loan: i64,
    pub originated: i64,
    pub originated_volume: i64,
    pub cash_purchases: i64,
    pub rejected_applications: BandCounts,
    pub interest_paid: i64,
    pub principal_repaid: i64,
    pub prepaid: i64,
}

/// What a building costs and earns, and how it is paid for, in whole currency.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Terms {
    pub land_acquisition: f64,
    pub demolition: f64,
    pub hard_cost: f64,
    pub site_preparation: f64,
    pub soft_cost: f64,
    pub fees: f64,
    pub interest_carry: f64,
    pub total_cost: f64,
    pub schedule_ticks: f64,
    pub delay_ticks: f64,
    pub lease_up_ticks: f64,
    pub net_operating_income: f64,
    pub cap_rate: f64,
    pub value: f64,
    pub loan: f64,
    pub equity: f64,
    pub rate: f64,
    pub debt_service_coverage: f64,
    pub irr: f64,
    pub equity_multiple: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFinancing {
    pub award_id: String,
    pub building_id: String,
    pub developer_id: String,
    pub lender_id: String,
    pub contractor_id: String,
    pub crews: i64,
    pub start_tick: i64,
    pub completion_tick: i64,
    pub escalation: f64,
    #[serde(rename = "proForma")]
    pub terms: Terms,
    /// Older saves have none.
    #[serde(default)]
    pub posted_draw_cents: i64,
    /// Older saves have none.
    #[serde(default)]
    pub posted_interest_cents: i64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedConstructionFinance {
    pub projects: Vec<SavedFinancing>,
    pub admitted: i64,
    pub completed: i64,
    pub cancelled: i64,
    pub deferred_for_contractors: i64,
    pub refused_financing: i64,
    pub refused_equity: i64,
}

/// A request to build something on a lot or parcel, and when it is decided.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPermit {
    pub key: String,
    pub lot_id: String,
    pub definition_id: String,
    pub zone: SavedZoneKind,
    pub variance: bool,
    pub filed_tick: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site_hearing_tick: Option<i64>,
    pub zoning_tick: i64,
    pub review_tick: i64,
    pub permit_tick: i64,
    pub expires_tick: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedApproval {
    pub award_id: String,
    pub key: String,
    pub variance: bool,
    pub filed_tick: i64,
    pub permit_tick: i64,
    pub start_tick: i64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPlanning {
    pub entitlements: Vec<SavedPermit>,
    pub approvals: Vec<SavedApproval>,
    pub filed: i64,
    pub variances: i64,
    pub expired: i64,
    pub started: i64,
    pub financing_failed: i64,
}

/// People who had to leave for a new building, and what they were paid.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDisplacement {
    pub tick: i64,
    pub building_id: String,
    pub award_id: String,
    pub displaced_renters: i64,
    pub displaced_owners: i64,
    pub assistance: i64,
    pub buyouts: i64,
    pub loans_repaid: i64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDisplacements {
    /// The oldest first.
    pub cases: Vec<SavedDisplacement>,
    pub approved: i64,
    /// By reason.
    pub blocked: BTreeMap<String, i64>,
    pub displaced_renters: i64,
    pub displaced_owners: i64,
    pub assistance_paid: i64,
    pub buyouts_paid: i64,
}

/// Who owns a parcel, and what they would sell it for, in whole currency.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHolding {
    pub parcel_id: String,
    pub owner_id: String,
    pub reservation_value: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DealPurpose {
    Sale,
    Redevelopment,
    Assembly,
    Renovation,
}

/// Land that was sold. Prices are in whole currency.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDeal {
    pub id: String,
    pub tick: i64,
    pub parcel_ids: Vec<String>,
    pub buyer_id: String,
    pub seller_id: String,
    pub purpose: DealPurpose,
    pub price: f64,
    pub land_value: f64,
    pub improvement_value: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLandMarket {
    pub holdings: Vec<SavedHolding>,
    /// The oldest first.
    pub transactions: Vec<SavedDeal>,
    pub next_transaction_id: i64,
}

/// All of the above. Older saves lack some of it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedProperty {
    #[serde(rename = "propertyMarket")]
    pub land: SavedLandMarket,
    #[serde(rename = "realEstate")]
    pub ledger: Option<SavedPropertyLedger>,
    #[serde(rename = "propertyMarkets")]
    pub home_market: Option<SavedHomeMarket>,
    pub mortgages: Option<SavedMortgages>,
    #[serde(rename = "developmentFinance")]
    pub construction: Option<SavedConstructionFinance>,
    #[serde(rename = "planning")]
    pub permits: Option<SavedPlanning>,
    #[serde(rename = "redevelopmentSafeguards")]
    pub displacements: Option<SavedDisplacements>,
    /// Whether the loans of developers are in the ledger.
    #[serde(skip)]
    pub has_construction_debts: bool,
}
