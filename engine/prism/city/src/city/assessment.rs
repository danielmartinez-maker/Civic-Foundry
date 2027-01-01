//! Term-limited assessment appeals on occupied, privately taxable buildings.
use super::City;
use crate::building_types::Definition;
use crate::property::TICKS_PER_MONTH;
use prism_domain::js_math::MAX_SAFE_INTEGER;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    NotTaxable,
    NoSurvey,
    NoGrounds,
    AlreadyGranted,
    CalendarEnded,
    NotSevere,
    InvalidTerm,
    TermsChanged,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Correction {
    pub discount_percent: u8,
    pub assessed_before: f64,
    pub assessed_after: f64,
    /// Difference in the next bill at today's rate and district multiplier.
    pub tax_relief: f64,
    pub bill_tick: u64,
    pub bills_remaining: u8,
    pub last_bill_tick: u64,
}

/// Terms shown for a severe building before the player commits to a duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultiBillQuote {
    pub identity: u64,
    pub discount_percent: u8,
    pub bill_tick: u64,
}

fn reduced(base: f64, percent: u8) -> f64 {
    base * (f64::from(100 - percent) / 100.0)
}

fn next_bill(tick: u64) -> Option<u64> {
    let interval = TICKS_PER_MONTH as u64;
    (tick / interval + 1).checked_mul(interval)
}

pub(super) fn last_bill(tick: u64, remaining: u8) -> Option<u64> {
    let interval = TICKS_PER_MONTH as u64;
    next_bill(tick)?.checked_add(u64::from(remaining.checked_sub(1)?) * interval)
}

impl City {
    pub(super) fn assessed_base(&self, cell: usize, definition: &Definition) -> f64 {
        let base = definition.tax_base;
        self.buildings
            .assessment_discount(cell)
            .map_or(base, |cut| reduced(base, cut))
    }

    /// Quote the decision again at the time of filing. No charge or benefit is
    /// applied on filing day; collection still owns all changes to treasury.
    pub fn assessment_quote(&self, cell: usize) -> Result<Correction, Refusal> {
        let lot = self
            .buildings
            .on_lots()
            .get(&cell)
            .ok_or(Refusal::NotTaxable)?;
        if !self.buildings.in_use(cell) || self.public_homes.is_at(cell) {
            return Err(Refusal::NotTaxable);
        }
        if self.buildings.assessment_discount(cell).is_some() {
            return Err(Refusal::AlreadyGranted);
        }
        let condition = self
            .buildings
            .surveyed(cell)
            .ok_or(Refusal::NoSurvey)?
            .lifecycle
            .condition;
        if !condition.is_finite() || !(0.0..=80.0).contains(&condition) {
            return Err(Refusal::NoGrounds);
        }
        // Whole percent points: compensate half the surveyed loss of condition,
        // never more than half the ordinary assessment. No subjective randomness.
        let percent = ((100.0 - condition) / 2.0).floor() as u8;
        self.assessment_terms(cell, lot.definition, percent, 1)
    }

    fn assessment_terms(
        &self,
        cell: usize,
        definition: &Definition,
        percent: u8,
        bills_remaining: u8,
    ) -> Result<Correction, Refusal> {
        let bill_tick = next_bill(self.tick).ok_or(Refusal::CalendarEnded)?;
        let last_bill_tick = last_bill(self.tick, bills_remaining).ok_or(Refusal::CalendarEnded)?;
        if bills_remaining > 1 && last_bill_tick > MAX_SAFE_INTEGER as u64 {
            return Err(Refusal::CalendarEnded);
        }
        let before = definition.tax_base;
        let after = reduced(before, percent);
        let rate = definition.zone.pick(self.taxes.rates());
        let area = self.tax_factor(cell);
        Ok(Correction {
            discount_percent: percent,
            assessed_before: before,
            assessed_after: after,
            tax_relief: before * rate * area - after * rate * area,
            bill_tick,
            bills_remaining,
            last_bill_tick,
        })
    }

    pub fn granted_assessment(&self, cell: usize) -> Option<Correction> {
        let cut = self.buildings.assessment_discount(cell)?;
        let lot = self.buildings.on_lots().get(&cell)?;
        let remaining = self.buildings.assessment_bills(cell)?;
        self.assessment_terms(cell, lot.definition, cut, remaining)
            .ok()
    }

    pub(super) fn do_review_assessment(&mut self, cell: usize) -> Result<Correction, Refusal> {
        let quote = self.assessment_quote(cell)?;
        self.buildings
            .grant_assessment(cell, quote.discount_percent, 1);
        Ok(quote)
    }

    /// A severe surveyed loss (at least 50 condition points) qualifies for
    /// the existing percentage on up to three consecutive bills.
    pub fn multi_bill_assessment_quote(&self, cell: usize) -> Result<MultiBillQuote, Refusal> {
        let quote = self.assessment_quote(cell)?;
        if quote.discount_percent < 25 {
            return Err(Refusal::NotSevere);
        }
        let identity = self.buildings.id_at(cell).ok_or(Refusal::NotTaxable)?;
        Ok(MultiBillQuote {
            identity: identity.packed(),
            discount_percent: quote.discount_percent,
            bill_tick: quote.bill_tick,
        })
    }

    pub(super) fn do_review_assessment_multiple(
        &mut self,
        cell: usize,
        identity: u64,
        discount_percent: u8,
        bill_tick: u64,
        bills: u8,
    ) -> Result<Correction, Refusal> {
        if !matches!(bills, 2 | 3) {
            return Err(Refusal::InvalidTerm);
        }
        let quote = self.multi_bill_assessment_quote(cell)?;
        if (identity, discount_percent, bill_tick)
            != (quote.identity, quote.discount_percent, quote.bill_tick)
        {
            return Err(Refusal::TermsChanged);
        }
        let lot = self
            .buildings
            .on_lots()
            .get(&cell)
            .ok_or(Refusal::NotTaxable)?;
        let terms = self.assessment_terms(cell, lot.definition, quote.discount_percent, bills)?;
        self.buildings
            .grant_assessment(cell, terms.discount_percent, bills);
        Ok(terms)
    }
}

#[cfg(test)]
mod tests {
    use crate::city::City;

    fn worn() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let index = city.buildings.by_cell();
        let (&cell, &at) = index
            .iter()
            .find(|(cell, _)| city.buildings.in_use(**cell) && !city.public_homes.is_at(**cell))
            .unwrap();
        city.buildings.edit(at).lifecycle.condition = 40.0;
        (city, cell)
    }

    #[test]
    fn assessment_appeal_corrects_one_property_bill_and_survives_reload() {
        let (mut city, cell) = worn();
        let rates = *city.taxes().rates();
        let before = city.compare_taxes(rates).unwrap().now.total;
        let mut control = city.clone();
        let quote = city.review_assessment(cell).unwrap();
        assert_eq!(quote.discount_percent, 30);
        let after = city.compare_taxes(rates).unwrap().now.total;
        assert!((before - after - quote.tax_relief).abs() < 1e-8);
        assert!(quote.tax_relief > 0.0);
        let bytes = city.save_file().unwrap();
        assert!(city.review_assessment(cell).is_err());
        assert_eq!(bytes, city.save_file().unwrap());
        let mut opened = City::load(&bytes).unwrap();
        assert_eq!(opened.compare_taxes(rates), city.compare_taxes(rates));
        while city.tick < quote.bill_tick {
            city.step().unwrap();
            opened.step().unwrap();
            control.step().unwrap();
        }
        assert!(
            (control.last_settlement().tax_revenue
                - city.last_settlement().tax_revenue
                - quote.tax_relief)
                .abs()
                < 1e-8
        );
        assert_eq!(
            city.last_settlement().tax_revenue,
            opened.last_settlement().tax_revenue
        );
        assert_eq!(city.save_file(), opened.save_file());
        assert!(city.granted_assessment(cell).is_none());
    }

    #[test]
    fn assessment_multi_bill_save_survives_first_actual_collection() {
        let (mut city, cell) = worn();
        let quote = city.review_assessment(cell).unwrap();
        let width = city.world.terrain().grid.width;
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        let lot = saved["buildings"]["items"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|lot| {
                lot["x"].as_f64().unwrap() as usize + width * lot["y"].as_f64().unwrap() as usize
                    == cell
            })
            .unwrap();
        lot["assessmentBillsRemaining"] = serde_json::json!(3);
        let mut restored = City::load(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(restored.granted_assessment(cell).is_some());
        for _ in restored.tick..quote.bill_tick {
            restored.step().unwrap();
        }
        assert!(
            restored.granted_assessment(cell).is_some(),
            "the actual first tax collection must leave two approved bills"
        );
    }

    #[test]
    fn assessment_multiple_real_bills_reconcile_and_continue_after_reload() {
        let (city, cell) = worn();
        let mut city = City::load(&city.save_file().unwrap()).unwrap();
        let quote = city.multi_bill_assessment_quote(cell).unwrap();
        let before = city.save_file().unwrap();
        let treasury = serde_json::to_value(city.saved().city.treasury).unwrap();
        for (identity, discount, bill, term) in [
            (
                quote.identity + 1,
                quote.discount_percent,
                quote.bill_tick,
                3,
            ),
            (
                quote.identity,
                quote.discount_percent + 1,
                quote.bill_tick,
                3,
            ),
            (
                quote.identity,
                quote.discount_percent,
                quote.bill_tick + 50,
                3,
            ),
            (quote.identity, quote.discount_percent, quote.bill_tick, 4),
        ] {
            assert!(
                city.review_assessment_multiple(cell, identity, discount, bill, term)
                    .is_err()
            );
            assert!(city.save_file().unwrap() == before, "refusal changed save");
        }
        let grant = city
            .review_assessment_multiple(
                cell,
                quote.identity,
                quote.discount_percent,
                quote.bill_tick,
                3,
            )
            .unwrap();
        assert_eq!(grant.bills_remaining, 3);
        assert_eq!(grant.last_bill_tick, quote.bill_tick + 100);
        assert_eq!(
            serde_json::to_value(city.saved().city.treasury).unwrap(),
            treasury
        );
        let signed = city.save_file().unwrap();
        assert!(city.review_assessment(cell).is_err());
        assert!(
            city.review_assessment_multiple(
                cell,
                quote.identity,
                quote.discount_percent,
                quote.bill_tick,
                2
            )
            .is_err()
        );
        assert!(city.save_file().unwrap() == signed, "stacking changed save");
        let entry = city.journal().entries().last().unwrap();
        let mut replayed = City::load(&before).unwrap();
        assert!(replayed.redo(&entry.edit));
        assert!(
            replayed.save_file().unwrap() == signed,
            "exact journal replay"
        );
        let mut opened = City::load(&signed).unwrap();
        assert!(opened.save_file().unwrap() == signed, "exact reload");
        for remaining in (1..=3).rev() {
            let next = city.granted_assessment(cell).unwrap();
            assert_eq!(next.bills_remaining, remaining);
            assert_eq!(next.last_bill_tick, grant.last_bill_tick);
            while city.tick < next.bill_tick - 1 {
                city.step().unwrap();
                opened.step().unwrap();
            }
            // Compare the actual next settlement with the same immediately
            // preceding city but no pending relief; no unrelated drift.
            let relief = city.granted_assessment(cell).unwrap().tax_relief;
            let mut control = city.clone();
            for _ in 0..remaining {
                control.buildings.close_assessments();
            }
            city.step().unwrap();
            opened.step().unwrap();
            control.step().unwrap();
            assert!(
                (control.last_settlement().tax_revenue
                    - city.last_settlement().tax_revenue
                    - relief)
                    .abs()
                    < 1e-8
            );
            assert!(
                city.save_file() == opened.save_file(),
                "exact post-bill continuation"
            );
        }
        assert!(city.granted_assessment(cell).is_none());
    }

    #[test]
    fn assessment_multiple_severe_boundary_saved_term_and_replacement() {
        let (mut city, cell) = worn();
        let at = city.buildings.by_cell()[&cell];
        city.buildings.edit(at).lifecycle.condition = 50.1;
        let unchanged = city.save_file().unwrap();
        assert_eq!(
            city.multi_bill_assessment_quote(cell),
            Err(super::Refusal::NotSevere)
        );
        assert!(
            city.save_file().unwrap() == unchanged,
            "refusal changed save"
        );
        assert!(city.assessment_quote(cell).is_ok());
        city.buildings.edit(at).lifecycle.condition = 50.0;
        let quote = city.multi_bill_assessment_quote(cell).unwrap();
        assert_eq!(quote.discount_percent, 25);
        let terms = city
            .review_assessment_multiple(
                cell,
                quote.identity,
                quote.discount_percent,
                quote.bill_tick,
                2,
            )
            .unwrap();
        assert_eq!(terms.bills_remaining, 2);
        for problem in 0..6 {
            let mut saved = city.saved();
            let width = city.world.terrain().grid.width;
            let lot = saved
                .city
                .buildings
                .items
                .iter_mut()
                .find(|lot| lot.x as usize + width * lot.y as usize == cell)
                .unwrap();
            match problem {
                0 => lot.assessment_bills_remaining = Some(0),
                1 => lot.assessment_bills_remaining = Some(1),
                2 => lot.assessment_bills_remaining = Some(4),
                3 => lot.assessment_discount = None,
                4 => lot.assessment_discount = Some(24),
                _ => lot.status = prism_domain::buildings::LotBuildingStatus::Construction,
            }
            assert!(
                City::load(&serde_json::to_vec(&saved).unwrap()).is_err(),
                "invalid term case {problem}"
            );
        }
        let same_appearance = city.buildings.on_lots()[&cell].clone();
        city.buildings.put(cell, same_appearance);
        assert!(city.granted_assessment(cell).is_none());
        assert!(
            city.review_assessment_multiple(
                cell,
                quote.identity,
                quote.discount_percent,
                quote.bill_tick,
                2
            )
            .is_err()
        );
    }

    #[test]
    fn healthy_property_and_empty_land_cannot_receive_an_abatement() {
        let (mut city, cell) = worn();
        let at = city.buildings.by_cell()[&cell];
        city.buildings.edit(at).lifecycle.condition = 95.0;
        let before = city.save_file().unwrap();
        assert!(city.review_assessment(cell).is_err());
        assert!(city.review_assessment(usize::MAX).is_err());
        assert_eq!(before, city.save_file().unwrap());
    }

    #[test]
    fn same_bill_cannot_be_inherited_by_a_replacement_and_invalid_saves_are_rejected() {
        let (mut city, cell) = worn();
        let quote = city.review_assessment(cell).unwrap();
        let mut save = city.saved();
        let width = city.world.terrain().grid.width;
        let saved = save
            .city
            .buildings
            .items
            .iter_mut()
            .find(|lot| lot.x as usize + width * lot.y as usize == cell)
            .unwrap();
        assert_eq!(saved.assessment_discount, Some(quote.discount_percent));
        saved.assessment_discount = Some(51);
        assert!(City::load(&serde_json::to_vec(&save).unwrap()).is_err());
        let same_appearance = city.buildings.on_lots()[&cell].clone();
        city.buildings.put(cell, same_appearance);
        assert_eq!(city.granted_assessment(cell), None);
    }
}
