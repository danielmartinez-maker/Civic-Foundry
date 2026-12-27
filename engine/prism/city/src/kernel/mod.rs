//! Typed generational identity and arena stores (KRN-05, ADR 0008).
//!
//! Every entity kind has one typed ID and one owning store. A cell is a
//! location, never an identity: demolishing and rebuilding on the same lot
//! mints a new ID, and a stale ID resolves to `None`, never to the new
//! building.

pub mod id;
pub mod store;

pub use id::{BuildingId, Id, ParcelId};
pub use store::Store;
