//! The entity component system (KRN-10, ADR 0010).
//!
//! A kind of entity has a table: identities, as in `kernel`, and a column for each thing that is
//! known about them. Copies of a city share columns, block by block, until one of them changes.
//! Columns write down what changed, and lists that are kept up to date read only that.
//!
//! Everything is in the order of slots. What has to be in another order is a kept list. Kinds whose
//! numbers are saved and never used again are `Numbered`, in the order of these numbers. What is
//! found by a name or a cell, and of which a few change in a tick, is in a `Lookup`.
//!
//! `Workers` do the parts of a job on several cores, with the same result for any number of them.

pub mod changes;
pub mod column;
pub mod kept;
pub mod lookup;
pub mod numbered;
pub mod shared;
pub mod table;
pub mod workers;

pub use changes::{Changes, Mark};
pub use column::Column;
pub use kept::{Groups, Keep, Kept, Shown};
pub use lookup::Lookup;
pub use numbered::Numbered;
pub use shared::Shared;
pub use workers::{Crew, Workers};
