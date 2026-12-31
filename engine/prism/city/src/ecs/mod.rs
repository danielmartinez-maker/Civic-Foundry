//! The entity component system (KRN-10, ADR 0010).
//!
//! A kind of entity has a table: identities, as in `kernel`, and a column for each thing that is
//! known about them. Copies of a city share columns, block by block, until one of them changes.
//! Columns write down what changed, and lists that are kept up to date read only that.
//!
//! Everything is in the order of slots. What has to be in another order is a kept list.

pub mod changes;
pub mod column;
pub mod kept;
pub mod table;

pub use changes::{Changes, Mark};
pub use column::Column;
pub use kept::{Groups, Keep, Kept};
