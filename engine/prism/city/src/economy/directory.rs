//! All firms, and where they are. Rules go through them in the order of their names, where 12
//! comes before 2, and they are stored in the order in which they were founded.

use std::ops::Index;
use std::sync::Arc;

use crate::economy::firms::Firm;
use crate::economy::names::FirmNumber;
use crate::ecs::{Changes, Groups, Keep, Numbered, Shown};

/// Firms that closed stay in it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Directory {
    firms: Numbered<Firm, u64>,
    /// Where they are in `firms`, in the order of their names.
    by_name: Arc<Vec<u32>>,
    premises: Shown<Premises>,
}

/// The firms that did not close, by the cells of their buildings.
#[derive(Clone, Debug, Default)]
struct Premises(Groups<usize>);

impl Keep<Numbered<Firm, u64>> for Premises {
    fn changes(firms: &Numbered<Firm, u64>) -> Vec<&Changes> {
        vec![firms.changes()]
    }

    fn entries(firms: &Numbered<Firm, u64>) -> usize {
        firms.entries()
    }

    fn renew(&mut self, firms: &Numbered<Firm, u64>, entry: usize) {
        let firm = firms.get(entry).filter(|it| !it.is_closed());
        self.0.put(entry, firm.map(|it| it.cell));
    }
}

impl Directory {
    pub fn get(&self, number: FirmNumber) -> Option<&Firm> {
        self.firms.get(self.firms.entry_of(number.get())?)
    }

    /// Their number must not change.
    pub fn get_mut(&mut self, number: FirmNumber) -> Option<&mut Firm> {
        self.premises.outdate();
        let entry = self.firms.entry_of(number.get())?;
        self.firms.edit(entry)
    }

    /// How many there ever were.
    pub fn count(&self) -> usize {
        self.firms.count()
    }

    pub fn is_known(&self, number: FirmNumber) -> bool {
        self.firms.entry_of(number.get()).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Firm> + Clone {
        let entries = self.by_name.iter();
        entries.filter_map(|&entry| self.firms.get(entry as usize))
    }

    /// For changes of most of them.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Firm> {
        self.premises.outdate();
        // Nobody leaves the list, so it has no holes.
        let mut firms: Vec<_> = self.firms.edit_all().map(|(_, it)| Some(it)).collect();
        let entries = self.by_name.iter();
        entries.filter_map(move |&entry| firms[entry as usize].take())
    }

    /// Adds a firm with a number that is higher than all others.
    pub fn add(&mut self, firm: Firm) {
        self.premises.outdate();
        let number = firm.number;
        let firms = &self.firms;
        let is_before = |&entry: &u32| {
            let other = firms.get(entry as usize);
            other.is_some_and(|it| it.number < number)
        };
        let at = self.by_name.partition_point(is_before);
        let entry = self.firms.push(number.get(), firm);
        Arc::make_mut(&mut self.by_name).insert(at, entry as u32);
    }

    /// The first firm in a building that did not close.
    pub fn at_cell(&self, cell: usize) -> Option<&Firm> {
        let here = self.premises.of(&self.firms).0.members(&cell);
        let here = here.iter().filter_map(|&it| self.firms.get(it as usize));
        here.min_by_key(|it| it.number)
    }
}

impl PartialEq for Directory {
    fn eq(&self, other: &Self) -> bool {
        self.firms == other.firms
    }
}

/// # Panics
///
/// If there is no such firm.
impl Index<FirmNumber> for Directory {
    type Output = Firm;

    fn index(&self, number: FirmNumber) -> &Firm {
        self.get(number).expect("the firm is known")
    }
}

impl FromIterator<Firm> for Directory {
    fn from_iter<I: IntoIterator<Item = Firm>>(firms: I) -> Self {
        let mut directory = Self::default();
        let mut firms: Vec<_> = firms.into_iter().collect();
        firms.sort_by_key(|it| it.number.get());
        firms.into_iter().for_each(|it| directory.add(it));
        directory
    }
}

#[cfg(test)]
mod tests {
    use prism_domain::economy::{FirmKind, FirmStatus};

    use super::*;

    #[test]
    fn the_first_firm_that_is_not_closed_is_found_in_a_building() {
        let number = FirmNumber::new;
        let firm = |n: u64| Firm::forming(number(n), n as usize % 100, FirmKind::RetailLocal, 0);
        let mut firms: Directory = (1..=900).map(firm).collect();
        for step in 0..900_u64 {
            let some = number(1 + step * 37 % 900);
            let is_found = |firms: &Directory| {
                (0..101).all(|cell| {
                    let mut all = firms.iter();
                    let first = all.find(|it| it.cell == cell && !it.is_closed());
                    firms.at_cell(cell).map(|it| it.number) == first.map(|it| it.number)
                })
            };
            if step % 90 == 0 {
                assert!(is_found(&firms), "step {step}");
            }
            let firm = firms.get_mut(some).unwrap();
            if step % 5 == 0 {
                firm.cell = (firm.cell + 1) % 100;
            } else {
                firm.status = FirmStatus::Closed;
            }
            if step % 300 == 7 {
                let copy = firms.clone();
                firms.iter_mut().for_each(|it| it.cell = 99 - it.cell);
                assert!(is_found(&copy) && is_found(&firms));
            }
        }
        assert_eq!(firms.at_cell(100).map(|it| it.number), None);
        let sorted = |mut all: Vec<FirmNumber>| all.is_sorted() && all.pop().is_some();
        assert!(sorted(firms.iter().map(|it| it.number).collect()));
        assert!(sorted(firms.iter_mut().map(|it| it.number).collect()));
        assert_eq!(firms.iter().count(), 900);
        assert!(firms.is_known(number(900)) && !firms.is_known(number(901)));
    }
}
