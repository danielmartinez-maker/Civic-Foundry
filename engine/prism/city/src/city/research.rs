//! Research that the city pays for at its college.

use super::City;
use crate::economy::private_research::FirmTerms;
use crate::research::{
    CLINICAL_STUDY_POSTING, ClinicalQuote, ClinicalRefusal, Effort, MAX_CLINICAL_CASES, NoCollege,
    PATENT_FILING, PatentRefusal, PatentStage, PrivateResearchQuote, PrivateResearchRefusal,
    Research,
};
use crate::services::ServiceKind;

impl City {
    pub fn research(&self) -> &Research {
        &self.research
    }

    /// Quotes a filing without advancing research or spending city cash.
    pub fn patent_quote(&self, stage: PatentStage) -> Result<f64, PatentRefusal> {
        self.training.college().ok_or(PatentRefusal::NoCollege)?;
        let fee = self.research.patent_quote(stage, self.tick)?;
        if fee > self.treasury.balance() {
            return Err(PatentRefusal::InsufficientFunds);
        }
        Ok(fee)
    }

    /// Records a public disclosure only after the exact fee was paid.
    pub(super) fn do_file_research_patent(
        &mut self,
        stage: PatentStage,
    ) -> Result<f64, PatentRefusal> {
        let fee = self.patent_quote(stage)?;
        self.treasury
            .try_debit(fee, PATENT_FILING.to_owned())
            .map_err(|_| PatentRefusal::InsufficientFunds)?;
        self.research.file_patent(stage, self.tick);
        Ok(fee)
    }

    /// Review only actual occupied, staffed hospital beds, without touching patient state.
    pub fn clinical_study_quote(&self, cell: usize) -> Result<ClinicalQuote, ClinicalRefusal> {
        let at = self
            .services
            .at(cell)
            .filter(|&at| self.services.list()[at].definition.kind == ServiceKind::Hospital)
            .ok_or(ClinicalRefusal::NoHospital)?;
        self.training.college().ok_or(ClinicalRefusal::NoCollege)?;
        let beds = self.services.beds(at);
        if beds == 0 {
            return Err(ClinicalRefusal::NoStaffedBeds);
        }
        let cases = self
            .services
            .patients()
            .at(at)
            .0
            .min(beds)
            .min(MAX_CLINICAL_CASES);
        if cases == 0 {
            return Err(ClinicalRefusal::NoInpatients);
        }
        let quote = self.research.clinical_quote(self.tick, cases)?;
        if quote.fee > self.treasury.balance() {
            return Err(ClinicalRefusal::InsufficientFunds);
        }
        Ok(quote)
    }

    /// Revalidate before any debit; the quoted fee cannot change silently.
    pub(super) fn do_commission_clinical_study(
        &mut self,
        cell: usize,
        cases: u64,
    ) -> Result<ClinicalQuote, ClinicalRefusal> {
        let quote = self.clinical_study_quote(cell)?;
        if quote.cases != cases {
            return Err(ClinicalRefusal::ChangedQuote);
        }
        self.treasury
            .try_debit(quote.fee, CLINICAL_STUDY_POSTING.to_owned())
            .map_err(|_| ClinicalRefusal::InsufficientFunds)?;
        self.research.complete_clinical_study(self.tick, quote);
        Ok(quote)
    }

    /// Quote one actually staffed private contribution, without spending.
    pub fn private_research_quote(
        &self,
        cell: usize,
    ) -> Result<PrivateResearchQuote, PrivateResearchRefusal> {
        self.training
            .college()
            .ok_or(PrivateResearchRefusal::NoCollege)?;
        let terms = self.economy.private_research_terms(cell)?;
        let gain = self.research.private_gain(self.tick, terms.staff)?;
        Ok(PrivateResearchQuote {
            firm_id: terms.firm_id,
            staff: terms.staff,
            fee_cents: terms.fee_cents,
            reserve_cents: terms.reserve_cents,
            gain,
        })
    }

    pub(super) fn do_commission_private_research(
        &mut self,
        cell: usize,
        firm_id: &str,
        staff: u32,
        fee_cents: i64,
    ) -> Result<PrivateResearchQuote, PrivateResearchRefusal> {
        let quote = self.private_research_quote(cell)?;
        if quote.firm_id != firm_id || quote.staff != staff || quote.fee_cents != fee_cents {
            return Err(PrivateResearchRefusal::ChangedQuote);
        }
        self.economy.pay_private_research(
            cell,
            &FirmTerms {
                firm_id: quote.firm_id.clone(),
                staff,
                fee_cents,
                reserve_cents: quote.reserve_cents,
            },
        )?;
        self.research.complete_private_contract(self.tick, &quote);
        Ok(quote)
    }

    /// Pays for so much research each month from now on.
    pub(super) fn do_fund_research(&mut self, effort: Effort) -> Result<(), NoCollege> {
        self.training.college().ok_or(NoCollege)?;
        self.research.fund(effort);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::research::{boost, price};

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn with_college() -> City {
        let mut city = City::living().ok().unwrap();
        city.place_college(50.0, 40.0).unwrap();
        city
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn private_research_contract_is_paid_by_the_actual_staffed_firm() {
        let mut city = with_college();
        city.fund_research(Effort::Leading).unwrap();
        let mut selected = None;
        // Find a real operating manufacturer with actual filled jobs and no
        // spendable cash above payroll. The quote will not invent either.
        for _ in 0..1000 {
            pass(&mut city, 1);
            selected = city.economy().firms().find_map(|firm| {
                (city.private_research_quote(firm.cell) == Err(PrivateResearchRefusal::CashReserve))
                    .then_some(firm.cell)
            });
            if selected.is_some() {
                break;
            }
        }
        let cell = selected.expect("a staffed operating manufacturer is cash constrained");
        let firm = city.economy().firm_at(cell).unwrap();
        assert_eq!(firm.status, prism_domain::economy::FirmStatus::Operating);
        assert!(firm.filled_jobs > 0);
        let firm_id = firm.number.to_string();
        let staff = firm
            .filled_jobs
            .min(crate::research::MAX_PRIVATE_RESEARCH_STAFF);
        let fee = crate::research::private_research_fee(staff);
        let actual = firm.account.unwrap();
        let filled = firm.filled_jobs;
        let before_capital = save(&city);
        assert_eq!(
            city.commission_private_research(cell, &firm_id, staff, fee),
            Err(PrivateResearchRefusal::CashReserve)
        );
        assert_eq!(save(&city), before_capital);

        // An explicit test-only private opening capital transfer, using the
        // existing regional counterparty and sector earned flow. Do not
        // fabricate workers, knowledge, or the contract's actual payment.
        let contribution = 50_000;
        let region = city.economy().ledger().balances.region;
        let earned = city.economy().open_books()[&actual.sector].flows.earned;
        let mut capital: serde_json::Value = serde_json::from_slice(&before_capital).unwrap();
        let accounts = capital["firmAccounts"]["accounts"].as_array_mut().unwrap();
        let account = accounts
            .iter_mut()
            .find(|it| it["firmId"] == firm_id)
            .unwrap();
        let sector = account["sector"].as_str().unwrap().to_owned();
        account["cash"] = (actual.cash + contribution).into();
        capital["firmAccounts"]["balances"]["region"] = (region - contribution).into();
        capital["economyDomain"]["sectors"]["open"][sector]["flows"]["earned"] =
            (earned + contribution).into();
        let funded = City::load(&serde_json::to_vec(&capital).unwrap()).unwrap();
        assert_eq!(
            funded
                .economy()
                .firm_at(cell)
                .unwrap()
                .account
                .unwrap()
                .cash,
            actual.cash + contribution
        );
        assert_eq!(
            funded.economy().ledger().balances.region,
            region - contribution
        );
        assert_eq!(
            funded.economy().open_books()[&actual.sector].flows.earned,
            earned + contribution
        );
        assert_eq!(funded.economy().firm_at(cell).unwrap().filled_jobs, filled);
        assert_eq!(funded.treasury.balance(), city.treasury.balance());
        assert_eq!(funded.research().knowledge(), city.research().knowledge());
        city = funded;
        let quote = city.private_research_quote(cell).unwrap();
        let firm = city.economy().firm_at(cell).unwrap();
        let account = firm.account.unwrap();
        assert!(firm.filled_jobs > 0);
        assert!(quote.staff <= firm.filled_jobs);
        let ledger = *city.economy().ledger();
        let spent = city.economy().open_books()[&account.sector].flows.spent;
        let treasury = city.treasury.balance();
        let knowledge = city.research().knowledge();
        let before = save(&city);
        assert_eq!(
            city.commission_private_research(
                cell,
                &quote.firm_id,
                quote.staff,
                quote.fee_cents + 1
            ),
            Err(PrivateResearchRefusal::ChangedQuote)
        );
        assert_eq!(
            city.commission_private_research(cell, "firm:0", quote.staff, quote.fee_cents),
            Err(PrivateResearchRefusal::ChangedQuote)
        );
        assert_eq!(save(&city), before);

        city.commission_private_research(cell, &quote.firm_id, quote.staff, quote.fee_cents)
            .unwrap();
        let after = city.economy().firm_at(cell).unwrap().account.unwrap();
        assert_eq!(after.cash, account.cash - quote.fee_cents);
        assert_eq!(after.debt, account.debt);
        assert_eq!(after.last, account.last);
        assert_eq!(city.treasury.balance(), treasury);
        assert_eq!(
            city.economy().ledger().balances.region,
            ledger.balances.region + quote.fee_cents
        );
        assert_eq!(
            city.economy().ledger().flows.research,
            ledger.flows.research + quote.fee_cents
        );
        assert_eq!(
            city.economy().open_books()[&account.sector].flows.spent,
            spent + quote.fee_cents
        );
        assert!((city.research().knowledge() - knowledge - quote.gain).abs() < 1e-12);
        assert!(quote.gain > 0.0 && city.research().knowledge() <= 1.0);

        let completed = save(&city);
        assert_ne!(completed, before);
        assert!(
            city.commission_private_research(cell, &quote.firm_id, quote.staff, quote.fee_cents)
                .is_err()
        );
        assert_eq!(save(&city), completed);
        let mut invalid: serde_json::Value = serde_json::from_slice(&completed).unwrap();
        invalid["research"]["privateContract"]["feeCents"] = 1.into();
        assert_eq!(
            City::load(&serde_json::to_vec(&invalid).unwrap()).err(),
            Some(CityError::Damaged("research"))
        );
        let mut invalid: serde_json::Value = serde_json::from_slice(&completed).unwrap();
        invalid["firmAccounts"]["flows"]
            .as_object_mut()
            .unwrap()
            .remove("research");
        assert_eq!(
            City::load(&serde_json::to_vec(&invalid).unwrap()).err(),
            Some(CityError::Damaged("private research accounting"))
        );
        let mut restored = City::load(&completed).unwrap();
        pass(&mut city, 50);
        pass(&mut restored, 50);
        assert_eq!(save(&city), save(&restored));
    }

    #[test]
    fn research_needs_a_college_and_ends_with_it() {
        let mut without = City::living().ok().unwrap();
        assert_eq!(without.fund_research(Effort::Small), Err(NoCollege));
        let mut city = with_college();
        city.fund_research(Effort::Leading).unwrap();
        pass(&mut city, 60);
        let known = city.research().knowledge();
        assert!(known > 0.0);
        let cell = city.training().college().unwrap().cell;
        city.clear(cell).unwrap();
        assert_eq!(city.research().effort(), Effort::None);
        assert_eq!(
            city.research().knowledge(),
            known,
            "it is not forgotten at once"
        );
    }

    #[test]
    fn it_costs_money_each_month() {
        let mut city = with_college();
        pass(&mut city, 1);
        let mut other = city.clone();
        city.fund_research(Effort::Large).unwrap();
        pass(&mut city, 50);
        pass(&mut other, 50);
        let less = other.treasury.balance() - city.treasury.balance();
        assert!((less - price(Effort::Large)).abs() < 1.0, "{less}");
    }

    #[test]
    fn factories_make_more_and_shops_do_not() {
        let mut city = with_college();
        pass(&mut city, 200);
        let mut other = city.clone();
        city.research = Research::load(
            Some(prism_domain::research::SavedResearch {
                effort: Effort::Leading,
                knowledge: 1.0,
                ..Default::default()
            }),
            true,
            city.tick,
        )
        .unwrap();
        let total = |city: &City, what: &str| {
            let save = serde_json::to_value(city.saved()).unwrap();
            save["economyDomain"][what].as_f64().unwrap()
        };
        let made = total(&city, "industrialOutput");
        let gain = |city: &City| total(city, "industrialOutput") - made;
        while gain(&other) == 0.0 {
            pass(&mut city, 1);
            pass(&mut other, 1);
        }
        let more = gain(&city) / gain(&other);
        assert!(more > 1.0 && more <= boost(1.0) + 1e-9, "{more}");
        assert_eq!(total(&city, "retailSales"), total(&other, "retailSales"));
    }

    #[test]
    fn published_research_is_retained_after_the_college_closes() {
        let mut city = with_college();
        pass(&mut city, 1);
        let cell = city.training().college().unwrap().cell;
        city.clear(cell).unwrap();
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        saved["research"] = serde_json::json!({
            "knowledge": 0.25,
            "patents": [1, null, null],
        });
        let mut loaded = City::load(saved.to_string().as_bytes()).unwrap();
        assert_eq!(
            serde_json::to_value(loaded.saved()).unwrap()["research"]["patents"],
            serde_json::json!([1, null, null]),
            "a public disclosure survives the university closing"
        );
        for _ in 0..1_000 {
            assert_eq!(loaded.research.pass_month(), 0.0);
        }
        assert_eq!(loaded.research().knowledge(), 0.05);
        assert!((boost(loaded.research().knowledge()) - 1.004).abs() < 1e-12);
    }

    #[test]
    fn completed_clinical_review_survives_facility_closure() {
        let city = with_college();
        let mut draft = serde_json::to_value(city.saved()).unwrap();
        let record = serde_json::json!({"tick": 1, "cases": 12});
        draft["research"] = serde_json::json!({
            "knowledge": 0.2,
            "clinicalStudy": record,
        });
        let mut restored = City::load(draft.to_string().as_bytes()).unwrap();
        let college = restored.training().college().unwrap().cell;
        restored.clear(college).unwrap();
        assert_eq!(
            serde_json::to_value(restored.saved()).unwrap()["research"]["clinicalStudy"],
            record,
            "a completed review is city history, not a live hospital or college reference"
        );
        for _ in 0..1_000 {
            restored.research.pass_month();
        }
        assert_eq!(restored.research().knowledge(), 0.0);
        assert_eq!(
            serde_json::to_value(restored.saved()).unwrap()["research"]["clinicalStudy"],
            record,
            "review history does not introduce a new permanent knowledge floor"
        );
        assert_eq!(
            save(&City::load(&save(&restored)).unwrap()),
            save(&restored)
        );
    }

    #[test]
    fn malformed_clinical_reviews_refuse_the_whole_city() {
        let city = with_college();
        let base = serde_json::to_value(city.saved()).unwrap();
        for record in [
            serde_json::json!({"tick": 0, "cases": 12}),
            serde_json::json!({"tick": city.tick + 1, "cases": 12}),
            serde_json::json!({"tick": 1, "cases": 0}),
            serde_json::json!({"tick": 1, "cases": 21}),
            serde_json::json!({"tick": 1, "cases": 2.5}),
            serde_json::json!({"tick": 1, "cases": 12, "hospital": 0}),
            serde_json::json!(null),
        ] {
            let mut draft = base.clone();
            draft["research"] = serde_json::json!({"knowledge": 0.2, "clinicalStudy": record});
            assert!(City::load(draft.to_string().as_bytes()).is_err(), "{draft}");
        }
    }

    fn hospital_city(cases: u64, effort: Effort, knowledge: f64) -> (City, usize) {
        let mut city = with_college();
        city.treasury
            .credit(1_000_000.0, "Test services".to_owned());
        city.place_service(ServiceKind::Hospital, 58.0, 42.0)
            .unwrap();
        let hospital = city
            .services
            .list()
            .iter()
            .find(|service| service.definition.kind == ServiceKind::Hospital)
            .unwrap();
        let cell = hospital.cell;
        let id = hospital.id.clone();
        let mut draft = serde_json::to_value(city.saved()).unwrap();
        draft["research"] = serde_json::to_value(prism_domain::research::SavedResearch {
            effort,
            knowledge,
            ..Default::default()
        })
        .unwrap();
        let cohorts = if cases == 0 {
            vec![]
        } else {
            vec![
                serde_json::json!({"facilityId": id, "patients": cases, "releaseTick": city.tick + 100}),
            ]
        };
        draft["civicInstitutions"]["healthcare"] = serde_json::json!({
            "stays": cohorts, "waiting": [], "admitted": cases,
            "turnedAway": 0, "recentWaitTicks": 0
        });
        (City::load(draft.to_string().as_bytes()).unwrap(), cell)
    }

    #[test]
    fn clinical_review_pays_for_actual_cases_once_and_replays() {
        use crate::city::edits::Edit;
        let (mut city, cell) = hospital_city(12, Effort::Leading, 0.2);
        let at = city.services.at(cell).unwrap();
        assert!(city.services.beds(at) >= 12);
        let quote = city.clinical_study_quote(cell).unwrap();
        assert_eq!(quote.cases, 12);
        assert_eq!(quote.fee, 1100.0);
        assert!((quote.gain - 0.0048).abs() < 1e-12);
        let cash = city.treasury.balance();
        let services = city.services.clone();
        let before = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 13),
            Err(ClinicalRefusal::ChangedQuote)
        );
        assert_eq!(save(&city), before);
        assert_eq!(city.commission_clinical_study(cell, 12), Ok(quote));
        assert_eq!(city.treasury.balance(), cash - 1100.0);
        let posting = city.treasury.postings().last().unwrap();
        assert_eq!(
            (posting.amount, posting.reason.as_str()),
            (-1100.0, CLINICAL_STUDY_POSTING)
        );
        assert_eq!(city.services, services);
        assert!((city.research().knowledge() - 0.2048).abs() < 1e-12);
        let after = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 12),
            Err(ClinicalRefusal::AlreadyThisMonth)
        );
        assert_eq!(save(&city), after);
        let mut redo = City::load(&before).unwrap();
        assert!(redo.redo(&Edit::CommissionClinicalStudy { cell, cases: 12 }));
        assert_eq!(save(&redo), after);
        let mut reload = City::load(&after).unwrap();
        assert_eq!(save(&reload), after);
        pass(&mut city, 50);
        pass(&mut reload, 50);
        assert_eq!(save(&reload), save(&city));
        // The calendar boundary, not elapsed time since the previous review.
        assert!(city.research.clinical_quote(city.tick, 12).is_ok());
    }

    #[test]
    fn clinical_review_refusals_and_capacity_preserve_state() {
        let (mut city, cell) = hospital_city(32, Effort::Leading, 0.2);
        let at = city.services.at(cell).unwrap();
        let beds = city.services.beds(at);
        assert_eq!(city.clinical_study_quote(cell).unwrap().cases, beds.min(20));
        city.services.list[at].upkeep.staff = 0;
        let unchanged = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 20),
            Err(ClinicalRefusal::NoStaffedBeds)
        );
        assert_eq!(save(&city), unchanged);

        let (mut city, cell) = hospital_city(0, Effort::Leading, 0.2);
        let unchanged = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 1),
            Err(ClinicalRefusal::NoInpatients)
        );
        assert_eq!(save(&city), unchanged);
        let (mut city, cell) = hospital_city(12, Effort::None, 0.2);
        let unchanged = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 12),
            Err(ClinicalRefusal::NotFunded)
        );
        assert_eq!(save(&city), unchanged);
        let (mut city, cell) = hospital_city(12, Effort::Small, 0.3);
        let unchanged = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 12),
            Err(ClinicalRefusal::NoGap)
        );
        assert_eq!(
            city.commission_clinical_study(0, 12),
            Err(ClinicalRefusal::NoHospital)
        );
        assert_eq!(save(&city), unchanged);
        let college = city.training().college().unwrap().cell;
        city.clear(college).unwrap();
        let unchanged = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 12),
            Err(ClinicalRefusal::NoCollege)
        );
        assert_eq!(save(&city), unchanged);
        let (mut city, cell) = hospital_city(12, Effort::Leading, 0.2);
        let cash = city.treasury.balance();
        city.treasury
            .try_debit(cash, "Test cash exhaustion".into())
            .unwrap();
        let unchanged = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 12),
            Err(ClinicalRefusal::InsufficientFunds)
        );
        assert_eq!(save(&city), unchanged);
    }

    #[test]
    fn clinical_review_respects_the_minimum_representable_knowledge() {
        let (mut city, cell) = hospital_city(6, Effort::Small, 0.0);
        let unchanged = save(&city);
        assert_eq!(
            city.commission_clinical_study(cell, 6),
            Err(ClinicalRefusal::TooSmall)
        );
        assert_eq!(save(&city), unchanged);
        let (mut city, cell) = hospital_city(7, Effort::Small, 0.0);
        let quote = city.clinical_study_quote(cell).unwrap();
        assert!((quote.gain - 0.00105).abs() < 1e-12);
        city.commission_clinical_study(cell, 7).unwrap();
        assert_eq!(save(&City::load(&save(&city)).unwrap()), save(&city));
    }

    fn known_city(knowledge: f64) -> City {
        let mut city = with_college();
        pass(&mut city, 1);
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        saved["research"] = serde_json::json!({"knowledge": knowledge});
        City::load(saved.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn patent_filing_earns_knowledge_and_posts_the_exact_fee_once() {
        use crate::city::edits::Edit;
        let first = PatentStage::WorkshopMethods;
        let mut city = known_city(0.24);
        let unchanged = save(&city);
        assert_eq!(
            city.file_research_patent(first),
            Err(PatentRefusal::Knowledge)
        );
        assert_eq!(save(&city), unchanged);
        city.fund_research(Effort::Leading).unwrap();
        pass(&mut city, 50);
        assert!((0.25..0.5).contains(&city.research().knowledge()));
        let mut replay = city.clone();
        let balance = city.treasury.balance();
        let known = city.research().knowledge();
        assert_eq!(city.patent_quote(first), Ok(1500.0));
        assert_eq!(city.file_research_patent(first), Ok(1500.0));
        assert_eq!(city.treasury.balance(), balance - 1500.0);
        let posted = city.treasury.postings().last().unwrap();
        assert_eq!(posted.amount, -1500.0);
        assert_eq!(posted.reason, PATENT_FILING);
        assert_eq!(city.research().knowledge(), known);
        assert_eq!(city.research().published_floor(), 0.05);
        assert!(replay.redo(&Edit::FileResearchPatent { stage: first }));
        assert_eq!(save(&replay), save(&city));
        let unchanged = save(&city);
        assert_eq!(
            city.file_research_patent(first),
            Err(PatentRefusal::AlreadyFiled)
        );
        assert_eq!(save(&city), unchanged);
        let mut reloaded = City::load(&unchanged).unwrap();
        pass(&mut reloaded, 50);
        pass(&mut city, 50);
        assert_eq!(save(&reloaded), save(&city));
    }

    #[test]
    fn patent_refusals_preserve_cash_and_sequence() {
        let first = PatentStage::WorkshopMethods;
        let second = PatentStage::PrecisionTooling;
        let mut city = known_city(0.8);
        let unchanged = save(&city);
        assert_eq!(
            city.file_research_patent(second),
            Err(PatentRefusal::OutOfOrder)
        );
        assert_eq!(save(&city), unchanged);
        let cash = city.treasury.balance();
        city.treasury
            .try_debit(cash, "Test cash exhaustion".into())
            .unwrap();
        let unchanged = save(&city);
        assert_eq!(
            city.file_research_patent(first),
            Err(PatentRefusal::InsufficientFunds)
        );
        assert_eq!(save(&city), unchanged);
        let mut city = known_city(0.8);
        let cell = city.training().college().unwrap().cell;
        city.clear(cell).unwrap();
        let unchanged = save(&city);
        assert_eq!(
            city.file_research_patent(first),
            Err(PatentRefusal::NoCollege)
        );
        assert_eq!(save(&city), unchanged);
    }

    #[test]
    fn all_three_disclosures_are_bounded_and_expiry_does_not_erase_knowledge() {
        use crate::research::{PATENT_STAGES, PATENT_TERM, patent_remaining};
        let mut city = known_city(0.8);
        for (index, stage) in PATENT_STAGES.into_iter().enumerate() {
            let tick = city.tick;
            let cash = city.treasury.balance();
            let fee = [1500., 4000., 9000.][index];
            assert_eq!(city.file_research_patent(stage), Ok(fee));
            assert_eq!(city.treasury.balance(), cash - fee);
            assert_eq!(city.research().published_floor(), [0.05, 0.10, 0.15][index]);
            assert_eq!(city.research().patent_filed_at(stage), Some(tick));
            assert_eq!(patent_remaining(tick, tick + PATENT_TERM - 1), 1);
            assert_eq!(patent_remaining(tick, tick + PATENT_TERM), 0);
            if let Some(&next) = PATENT_STAGES.get(index + 1) {
                let unchanged = save(&city);
                assert_eq!(
                    city.file_research_patent(next),
                    Err(PatentRefusal::SameTick)
                );
                assert_eq!(save(&city), unchanged);
                pass(&mut city, 1);
            }
        }
        assert_eq!(city.research().next_patent(), None);
        let saved = save(&city);
        let reloaded = City::load(&saved).unwrap();
        assert_eq!(save(&reloaded), saved);
        let mut expired =
            Research::load(reloaded.research.saved(), false, city.tick + PATENT_TERM).unwrap();
        for _ in 0..1_000 {
            assert_eq!(expired.pass_month(), 0.0);
        }
        assert_eq!(expired.knowledge(), 0.15);
        assert!((boost(expired.knowledge()) - 1.012).abs() < 1e-12);
    }

    #[test]
    fn impossible_patent_registers_refuse_the_whole_city() {
        let city = known_city(0.8);
        let base = serde_json::to_value(city.saved()).unwrap();
        for (knowledge, records) in [
            (0.80, serde_json::json!([null, 1, null])),
            (0.80, serde_json::json!([1, 1, null])),
            (0.80, serde_json::json!([2, 1, null])),
            (0.80, serde_json::json!([city.tick + 1, null, null])),
            (0.80, serde_json::json!([0, null, null])),
            (0.80, serde_json::json!([1, null, 2])),
            (0.80, serde_json::json!([1])),
            (0.80, serde_json::json!([1, null, null, null])),
            (0.80, serde_json::json!([-1, null, null])),
            (0.80, serde_json::json!(null)),
            (0.04, serde_json::json!([1, null, null])),
        ] {
            let mut draft = base.clone();
            draft["research"] = serde_json::json!({"knowledge": knowledge, "patents": records});
            assert!(City::load(draft.to_string().as_bytes()).is_err(), "{draft}");
        }
        let mut semantic_damage = base.clone();
        semantic_damage["research"] = serde_json::json!({
            "knowledge": 0.04,
            "patents": [1, null, null],
        });
        assert_eq!(
            City::load(semantic_damage.to_string().as_bytes()).err(),
            Some(CityError::Damaged("research")),
        );
        let restored = City::load(base.to_string().as_bytes()).unwrap();
        assert_eq!(save(&restored), save(&city));
        assert!(base["research"].get("patents").is_none());
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = with_college();
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("\"research\"")
        );
        city.fund_research(Effort::Small).unwrap();
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.research(), city.research());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["research"]["knowledge"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("research")));
    }
}
