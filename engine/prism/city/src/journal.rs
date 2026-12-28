//! What players did, so that a session can be played again.
//!
//! A city is the same after the same edits at the same ticks. A journal has the city from
//! before the first edit, as it would be saved, and all edits since. It is not a part of saves.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::city::edits::Edit;

/// After these, the journal starts anew.
const MOST_EDITS: usize = 10_000;

/// An edit, and the tick after which it was made.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Entry {
    pub tick: u64,
    pub edit: Edit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Journal {
    /// The save from before the first edit.
    start: Option<Arc<Vec<u8>>>,
    entries: Arc<Vec<Entry>>,
}

impl Journal {
    pub(crate) fn has_start(&self) -> bool {
        self.start.is_some()
    }

    pub(crate) fn is_full(&self) -> bool {
        self.entries.len() >= MOST_EDITS
    }

    pub(crate) fn start(&mut self, save: Vec<u8>) {
        self.start = Some(Arc::new(save));
    }

    pub(crate) fn note(&mut self, tick: u64, edit: Edit) {
        if self.has_start() {
            Arc::make_mut(&mut self.entries).push(Entry { tick, edit });
        }
    }

    /// The save with which it starts. `None` if there was no edit yet.
    pub fn first_save(&self) -> Option<&[u8]> {
        self.start.as_ref().map(|it| it.as_slice())
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}
