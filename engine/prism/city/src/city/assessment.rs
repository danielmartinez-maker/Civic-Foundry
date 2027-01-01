//! One-bill assessment appeals on occupied, privately taxable buildings.
use super::City;
use crate::building_types::Definition;
use crate::property::TICKS_PER_MONTH;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    NotTaxable,
    NoSurvey,
    NoGrounds,
    AlreadyGranted,
    CalendarEnded,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Correction {
    pub discount_percent: u8,
    pub assessed_before: f64,
    pub assessed_after: f64,
    /// Difference in the next bill at today's rate and district multiplier.
    pub tax_relief: f64,
    pub bill_tick: u64,
}

fn reduced(base: f64, percent: u8) -> f64 {
    base * (f64::from(100 - percent) / 100.0)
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
        self.assessment_terms(cell, lot.definition, percent)
    }

    fn assessment_terms(
        &self,
        cell: usize,
        definition: &Definition,
        percent: u8,
    ) -> Result<Correction, Refusal> {
        let interval = TICKS_PER_MONTH as u64;
        let bill_tick = (self.tick / interval + 1)
            .checked_mul(interval)
            .ok_or(Refusal::CalendarEnded)?;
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
        })
    }

    pub fn granted_assessment(&self, cell: usize) -> Option<Correction> {
        let cut = self.buildings.assessment_discount(cell)?;
        let lot = self.buildings.on_lots().get(&cell)?;
        self.assessment_terms(cell, lot.definition, cut).ok()
    }

    pub(super) fn do_review_assessment(&mut self, cell: usize) -> Result<Correction, Refusal> {
        let quote = self.assessment_quote(cell)?;
        self.buildings
            .grant_assessment(cell, quote.discount_percent);
        Ok(quote)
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
