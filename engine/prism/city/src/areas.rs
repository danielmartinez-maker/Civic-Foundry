//! Areas that players draw, with rules of their own.

use std::collections::{BTreeMap, BTreeSet};

use prism_domain::areas::SavedArea;
pub use prism_domain::areas::{AreaRules, Limit};

use crate::building_types::Intensity;

/// More would be hard to tell apart on the map.
pub const MOST_AREAS: u32 = 8;
/// How much more or less taxes can be, in percent.
pub const TAX_STEPS: [i32; 5] = [-50, -25, 0, 25, 50];
/// How much more or less services can have to spend, in percent.
pub const FUNDING_STEPS: [i32; 5] = [-50, -25, 0, 25, 50];

/// Saved areas that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidAreas;

/// Why an area cannot be drawn or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaRefusal {
    /// No area has this number.
    Unknown,
    /// The city has as many as it can.
    TooMany,
    /// None of the cells is on the map.
    Nowhere,
    /// Taxes change only in steps.
    Taxes,
    /// Money for services changes only in steps.
    Funding,
}

/// Whether areas can have lower or higher taxes than the city now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaxBounds {
    pub can_be_lower: bool,
    pub can_be_higher: bool,
}

/// An area always has cells.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub rules: AreaRules,
    pub cells: BTreeSet<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Areas {
    /// By number, from 1.
    list: BTreeMap<u32, Area>,
    /// The number of the area of each cell that has one.
    by_cell: BTreeMap<usize, u32>,
}

impl Areas {
    pub(crate) fn load(saved: Vec<SavedArea>, cells: usize) -> Result<Self, InvalidAreas> {
        let mut areas = Self::default();
        for it in saved {
            let is_valid = (1..=MOST_AREAS).contains(&it.number)
                && check(it.rules).is_ok()
                && !it.cells.is_empty()
                && it.cells.is_sorted_by(|a, b| a < b)
                && it.cells.last().is_some_and(|&last| last < cells);
            let is_free = |cell: &usize| !areas.by_cell.contains_key(cell);
            if !is_valid || !it.cells.iter().all(is_free) || areas.list.contains_key(&it.number) {
                return Err(InvalidAreas);
            }
            areas
                .by_cell
                .extend(it.cells.iter().map(|&cell| (cell, it.number)));
            let area = Area {
                rules: it.rules,
                cells: it.cells.into_iter().collect(),
            };
            areas.list.insert(it.number, area);
        }
        Ok(areas)
    }

    pub(crate) fn saved(&self) -> Vec<SavedArea> {
        let list = self.list.iter();
        list.map(|(&number, area)| SavedArea {
            number,
            rules: area.rules,
            cells: area.cells.iter().copied().collect(),
        })
        .collect()
    }

    /// In the order of their numbers.
    pub fn list(&self) -> &BTreeMap<u32, Area> {
        &self.list
    }

    pub fn at(&self, cell: usize) -> Option<u32> {
        self.by_cell.get(&cell).copied()
    }

    pub fn rules_at(&self, cell: usize) -> AreaRules {
        let area = self.at(cell).and_then(|number| self.list.get(&number));
        area.map_or_default(|area| area.rules)
    }

    /// An open home or school is in group 0. Other group numbers are actual policy areas.
    pub(crate) fn school_district(&self, cell: usize) -> u32 {
        self.at(cell)
            .filter(|number| self.list[number].rules.local_schools)
            .unwrap_or(0)
    }

    pub(crate) fn has_school_districts(&self) -> bool {
        self.list.values().any(|area| area.rules.local_schools)
    }

    /// By how much the taxes of the city are multiplied at a cell.
    pub(crate) fn tax_factor(&self, cell: usize, bounds: TaxBounds) -> f64 {
        let taxes = self.rules_at(cell).taxes;
        let is_allowed = if taxes < 0 {
            bounds.can_be_lower
        } else {
            bounds.can_be_higher
        };
        if is_allowed {
            1.0 + f64::from(taxes) / 100.0
        } else {
            1.0
        }
    }

    /// By how much the money for services is multiplied, by cell. Only where it differs.
    pub(crate) fn funding(&self) -> BTreeMap<usize, f64> {
        let areas = self.list.values().filter(|it| it.rules.funding != 0);
        areas
            .flat_map(|it| {
                let factor = 1.0 + f64::from(it.rules.funding) / 100.0;
                it.cells.iter().map(move |&cell| (cell, factor))
            })
            .collect()
    }

    /// The largest building that the area of a cell allows.
    pub fn largest_at(&self, cell: usize) -> Intensity {
        match self.rules_at(cell).limit {
            Some(Limit::Small) => Intensity::Low,
            Some(Limit::Medium) => Intensity::Medium,
            None => Intensity::High,
        }
    }

    /// Adds cells to an area, or to a new one, and takes them from others. An area that has
    /// none left is gone. Returns the number of the area.
    pub(crate) fn draw(
        &mut self,
        number: Option<u32>,
        cells: &[usize],
    ) -> Result<u32, AreaRefusal> {
        if cells.is_empty() {
            return Err(AreaRefusal::Nowhere);
        }
        let number = match number {
            Some(number) if self.list.contains_key(&number) => number,
            Some(_) => return Err(AreaRefusal::Unknown),
            None => (1..=MOST_AREAS)
                .find(|it| !self.list.contains_key(it))
                .ok_or(AreaRefusal::TooMany)?,
        };
        for &cell in cells {
            if let Some(before) = self.by_cell.insert(cell, number)
                && let Some(area) = self.list.get_mut(&before)
            {
                area.cells.remove(&cell);
            }
            self.list.entry(number).or_default().cells.insert(cell);
        }
        self.list.retain(|_, area| !area.cells.is_empty());
        Ok(number)
    }

    pub(crate) fn set_rules(&mut self, number: u32, rules: AreaRules) -> Result<(), AreaRefusal> {
        check(rules)?;
        let area = self.list.get_mut(&number).ok_or(AreaRefusal::Unknown)?;
        area.rules = rules;
        Ok(())
    }

    pub(crate) fn remove(&mut self, number: u32) -> Result<(), AreaRefusal> {
        let area = self.list.remove(&number).ok_or(AreaRefusal::Unknown)?;
        for cell in area.cells {
            self.by_cell.remove(&cell);
        }
        Ok(())
    }
}

pub(crate) fn check(rules: AreaRules) -> Result<(), AreaRefusal> {
    if !TAX_STEPS.contains(&rules.taxes) {
        return Err(AreaRefusal::Taxes);
    }
    if !FUNDING_STEPS.contains(&rules.funding) {
        return Err(AreaRefusal::Funding);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_in_one_area_at_most() {
        let mut areas = Areas::default();
        assert_eq!(areas.draw(None, &[]), Err(AreaRefusal::Nowhere));
        assert_eq!(areas.draw(Some(1), &[3]), Err(AreaRefusal::Unknown));
        assert_eq!(areas.draw(None, &[3, 4, 5]), Ok(1));
        assert_eq!(areas.draw(None, &[5, 6]), Ok(2));
        assert_eq!(
            [4, 5, 7].map(|cell| areas.at(cell)),
            [Some(1), Some(2), None]
        );
        assert_eq!(areas.draw(Some(2), &[3, 4]), Ok(2));
        assert_eq!(areas.list().keys().copied().collect::<Vec<_>>(), [2]);
        // The first number is free again.
        assert_eq!(areas.draw(None, &[9]), Ok(1));
        assert_eq!(areas.remove(2), Ok(()));
        assert_eq!((areas.at(3), areas.at(9)), (None, Some(1)));
        for cell in 10..17 {
            areas.draw(None, &[cell]).unwrap();
        }
        assert_eq!(areas.draw(None, &[20]), Err(AreaRefusal::TooMany));
    }

    #[test]
    fn saves_only_have_areas_that_can_be() {
        let mut areas = Areas::default();
        areas.draw(None, &[8, 3]).unwrap();
        areas.draw(None, &[5]).unwrap();
        let rules = AreaRules {
            taxes: -25,
            funding: 50,
            is_calm: true,
            is_watched: true,
            local_schools: true,
            limit: Some(Limit::Small),
        };
        areas.set_rules(1, rules).unwrap();
        let odd = AreaRules { taxes: 7, ..rules };
        assert_eq!(areas.set_rules(1, odd), Err(AreaRefusal::Taxes));
        let odd = AreaRules {
            funding: 7,
            ..rules
        };
        assert_eq!(areas.set_rules(1, odd), Err(AreaRefusal::Funding));
        let saved = areas.saved();
        assert_eq!(Areas::load(saved.clone(), 9), Ok(areas));
        assert_eq!(Areas::load(saved.clone(), 8), Err(InvalidAreas));
        let changes: [fn(&mut Vec<SavedArea>); 8] = [
            |it| it[0].number = 0,
            |it| it[0].number = 9,
            |it| it[0].number = 2,
            |it| it[0].cells = vec![5],
            |it| it[0].cells = vec![],
            |it| it[0].cells = vec![4, 3],
            |it| it[0].rules.taxes = 60,
            |it| it[0].rules.funding = 60,
        ];
        for change in changes {
            let mut wrong = saved.clone();
            change(&mut wrong);
            assert_eq!(Areas::load(wrong, 9), Err(InvalidAreas));
        }
    }
}
