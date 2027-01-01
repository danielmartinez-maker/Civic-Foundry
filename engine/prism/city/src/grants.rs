//! Grants from the region. Now and then it offers money for something that the city lacks.
//! Half of it comes when the mayor accepts, the rest when the city has done it in time.
//! If it has not, it pays the first half back.

pub use prism_domain::grants::{Ask, Project};
use prism_domain::grants::{SavedGrant, SavedGrantResult, SavedGrants};

use crate::treasury::Treasury;

pub const PROJECTS: [Project; 4] = [
    Project::Work,
    Project::Services,
    Project::Health,
    Project::Parks,
];

/// The reason for the first half.
pub const FIRST_PART: &str = "Regional grant, first half";
/// The reason for the second half.
pub const SECOND_PART: &str = "Regional grant, second half";
/// The reason for paying the first half back.
pub const PAID_BACK: &str = "Regional grant paid back";

/// Nobody offers money to smaller places.
pub const LEAST_RESIDENTS: f64 = 100.0;
/// Between two offers: half a year.
pub const TICKS_PER_OFFER: u64 = 300;
/// How long an offer stands.
const OFFER_TICKS: u64 = 100;
/// How long the city has: a year, up to the end of the month.
pub const PROJECT_TICKS: u64 = 600;
const TICKS_PER_MONTH: u64 = 50;
const BASE_AMOUNT: f64 = 10_000.0;
const PER_RESIDENT: f64 = 40.0;
const MOST: f64 = 250_000.0;
/// How much more the region pays if the mayor asks for more, and how much more of the way
/// the city then has to go.
const MORE_MONEY: f64 = 1.3;
const FURTHER: f64 = 1.5;
/// The region never asks for all.
const HIGHEST_TARGET: f64 = 0.99;
/// What is left of the money if the mayor asks for time, and how long the city then has.
const FOR_TIME: f64 = 0.8;
const MORE_TICKS: u64 = 900;
/// A city that lacks less than this lacks nothing.
const LEAST_GAP: f64 = 0.05;

/// Saved grants that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidGrants;

/// The mayor cannot accept what nobody offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoOffer;

/// Why the region does not change its offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BargainRefusal {
    NoOffer,
    /// It changes each offer once.
    Again,
    /// It gives no more money to a city that failed the last time.
    Failed,
}

/// Why the region will not issue terms for the chosen project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationRefusal {
    ExistingBusiness,
    TooSmall,
    RecentlySettled,
    NoShortfall,
    NoFutureDeadline,
}

/// How well a city does what the region pays for, in the order of `PROJECTS`.
pub type Standing = [f64; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grant {
    pub project: Project,
    /// The share from 0 to 1 that the city has to reach.
    pub target: f64,
    pub amount: f64,
    /// The tick when an offer ends, or by when the city has to be done.
    pub until: u64,
    /// What the mayor asked for, if the offer was changed.
    pub asked: Option<Ask>,
}

impl Grant {
    /// What the region pays at once. It pays as much again at the end.
    pub fn half(&self) -> f64 {
        self.amount / 2.0
    }

    /// How long the city has from the day when the mayor accepts.
    pub fn ticks(&self) -> u64 {
        if self.asked == Some(Ask::Time) {
            MORE_TICKS
        } else {
            PROJECT_TICKS
        }
    }

    /// What the region offers instead, if the city is at `now`.
    pub fn changed(&self, ask: Ask, now: f64) -> Self {
        let whole = |amount: f64| (amount / 1_000.0).round() * 1_000.0;
        match ask {
            Ask::Money => {
                let target = now + (self.target - now) * FURTHER;
                // Whole percents, and at least one more.
                let target = f64::max((target * 100.0 - 1e-6).ceil() / 100.0, self.target + 0.01);
                Self {
                    target: f64::min(target, HIGHEST_TARGET),
                    amount: whole(self.amount * MORE_MONEY),
                    asked: Some(ask),
                    ..*self
                }
            }
            Ask::Time => Self {
                amount: whole(self.amount * FOR_TIME),
                asked: Some(ask),
                ..*self
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    None,
    Offered(Grant),
    Accepted(Grant),
    /// The city still has to pay back so many dollars.
    Owing(f64),
}

/// How the last grant that the mayor accepted ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub project: Project,
    pub tick: u64,
    pub is_done: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grants {
    stage: Stage,
    last: Option<Outcome>,
}

/// The share that is enough, after which the region offers nothing for it.
pub fn enough(project: Project) -> f64 {
    match project {
        Project::Work => 0.92,
        Project::Services | Project::Health => 0.7,
        Project::Parks => 0.6,
    }
}

/// The end of the month that a tick is in.
fn end_of_month(tick: u64) -> u64 {
    tick.next_multiple_of(TICKS_PER_MONTH)
}

/// A saved grant that stands at a tick, until this one at most.
fn load_grant(saved: SavedGrant, tick: u64, latest: u64) -> Result<Grant, InvalidGrants> {
    let SavedGrant {
        project,
        target,
        amount,
        until,
        asked,
    } = saved;
    let (highest, most) = if asked == Some(Ask::Money) {
        (HIGHEST_TARGET, MOST * MORE_MONEY)
    } else {
        (enough(project), MOST)
    };
    let is_possible = target > 0.0
        && target <= highest
        && amount > 0.0
        && amount <= most
        && until > tick
        && until <= latest
        && until.is_multiple_of(TICKS_PER_MONTH);
    is_possible
        .then_some(Grant {
            project,
            target,
            amount,
            until,
            asked,
        })
        .ok_or(InvalidGrants)
}

fn save_grant(grant: Grant) -> SavedGrant {
    let Grant {
        project,
        target,
        amount,
        until,
        asked,
    } = grant;
    SavedGrant {
        project,
        target,
        amount,
        until,
        asked,
    }
}

/// What the region would pay for now. A city that did or failed one thing gets an offer for
/// another, if it lacks that too.
fn offer(tick: u64, residents: f64, standing: Standing, last: Option<Project>) -> Option<Grant> {
    let lacking = PROJECTS.into_iter().zip(standing);
    let lacking = lacking.filter(|(project, now)| enough(*project) - now >= LEAST_GAP);
    let gap = |(project, now): (Project, f64)| 1.0 - now / enough(project);
    let most = lacking.reduce(|best, it| {
        let is_better = if (Some(best.0) == last) == (Some(it.0) == last) {
            gap(it) > gap(best)
        } else {
            Some(best.0) == last
        };
        if is_better { it } else { best }
    });
    let (project, now) = most?;
    Some(terms(project, now, residents, tick + OFFER_TICKS))
}

/// Both the scheduled offer and a mayor's application use the same award schedule.
fn terms(project: Project, now: f64, residents: f64, until: u64) -> Grant {
    let step = if project == Project::Work { 0.1 } else { 0.2 };
    // Whole percents, as players see them. The small part is for sums such as 0.1 + 0.2.
    let target = ((now + step) * 100.0 - 1e-6).ceil() / 100.0;
    let amount = BASE_AMOUNT + PER_RESIDENT * residents;
    Grant {
        project,
        target: f64::min(target, enough(project)),
        amount: f64::min((amount / 1_000.0).round() * 1_000.0, MOST),
        until,
        asked: None,
    }
}

impl Grants {
    pub(crate) fn load(saved: Option<SavedGrants>, tick: u64) -> Result<Self, InvalidGrants> {
        let SavedGrants {
            offer,
            accepted,
            owed,
            last,
        } = saved.unwrap_or_default();
        let stage = match (offer, accepted, owed) {
            (None, None, None) => Stage::None,
            (Some(it), None, None) => Stage::Offered(load_grant(it, tick, tick + OFFER_TICKS)?),
            (None, Some(it), None) => {
                let ticks = if it.asked == Some(Ask::Time) {
                    MORE_TICKS
                } else {
                    PROJECT_TICKS
                };
                Stage::Accepted(load_grant(it, tick, end_of_month(tick + ticks))?)
            }
            (None, None, Some(owed)) if owed > 0.0 && owed <= MOST * MORE_MONEY / 2.0 => {
                Stage::Owing(owed)
            }
            _ => return Err(InvalidGrants),
        };
        if last.is_some_and(|it| it.tick > tick) {
            return Err(InvalidGrants);
        }
        let last = last.map(|it| Outcome {
            project: it.project,
            tick: it.tick,
            is_done: it.is_done,
        });
        Ok(Self { stage, last })
    }

    /// `None` if there is nothing to save.
    pub(crate) fn saved(&self) -> Option<SavedGrants> {
        let mut saved = SavedGrants {
            last: self.last.map(|it| SavedGrantResult {
                project: it.project,
                tick: it.tick,
                is_done: it.is_done,
            }),
            ..SavedGrants::default()
        };
        match self.stage {
            Stage::None => {}
            Stage::Offered(grant) => saved.offer = Some(save_grant(grant)),
            Stage::Accepted(grant) => saved.accepted = Some(save_grant(grant)),
            Stage::Owing(owed) => saved.owed = Some(owed),
        }
        (saved != SavedGrants::default()).then_some(saved)
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn last(&self) -> Option<Outcome> {
        self.last
    }

    /// Applying only creates terms. No money moves until the mayor accepts them.
    pub(crate) fn apply(
        &mut self,
        tick: u64,
        residents: f64,
        project: Project,
        now: f64,
    ) -> Result<Grant, ApplicationRefusal> {
        if self.stage != Stage::None {
            return Err(ApplicationRefusal::ExistingBusiness);
        }
        if residents < LEAST_RESIDENTS {
            return Err(ApplicationRefusal::TooSmall);
        }
        if self
            .last
            .is_some_and(|it| tick.saturating_sub(it.tick) < TICKS_PER_OFFER)
        {
            return Err(ApplicationRefusal::RecentlySettled);
        }
        if enough(project) - now < LEAST_GAP {
            return Err(ApplicationRefusal::NoShortfall);
        }
        // As with any offer, the deadline is a month end within the next 100 ticks.
        let until = (tick - tick % TICKS_PER_MONTH)
            .checked_add(OFFER_TICKS)
            .ok_or(ApplicationRefusal::NoFutureDeadline)?;
        let grant = terms(project, now, residents, until);
        self.stage = Stage::Offered(grant);
        Ok(grant)
    }

    /// Whether the region would change its offer.
    pub fn can_ask(&self, ask: Ask) -> Result<Grant, BargainRefusal> {
        let Stage::Offered(offer) = self.stage else {
            return Err(BargainRefusal::NoOffer);
        };
        if offer.asked.is_some() {
            return Err(BargainRefusal::Again);
        }
        if ask == Ask::Money && self.last.is_some_and(|it| !it.is_done) {
            return Err(BargainRefusal::Failed);
        }
        Ok(offer)
    }

    /// Changes the offer. The city is at `now`.
    pub(crate) fn bargain(&mut self, ask: Ask, now: f64) -> Result<Grant, BargainRefusal> {
        let offer = self.can_ask(ask)?.changed(ask, now);
        self.stage = Stage::Offered(offer);
        Ok(offer)
    }

    /// Takes the offer, and the first half of the money.
    pub(crate) fn accept(&mut self, tick: u64, treasury: &mut Treasury) -> Result<Grant, NoOffer> {
        let Stage::Offered(offer) = self.stage else {
            return Err(NoOffer);
        };
        let grant = Grant {
            until: end_of_month(tick + offer.ticks()),
            ..offer
        };
        treasury.credit(grant.half(), FIRST_PART.to_owned());
        self.stage = Stage::Accepted(grant);
        Ok(grant)
    }

    /// Whether a review at the end of this month asks how the city does.
    pub(crate) fn wants_standing(&self, tick: u64) -> bool {
        match self.stage {
            Stage::Accepted(_) => true,
            Stage::None => tick.is_multiple_of(TICKS_PER_OFFER),
            Stage::Offered(_) | Stage::Owing(_) => false,
        }
    }

    /// Each month. The standing is needed only if `wants_standing`.
    pub(crate) fn review(
        &mut self,
        tick: u64,
        residents: f64,
        standing: Standing,
        treasury: &mut Treasury,
    ) {
        match self.stage {
            Stage::None => {
                if tick.is_multiple_of(TICKS_PER_OFFER) && residents >= LEAST_RESIDENTS {
                    let last = self.last.map(|it| it.project);
                    let offer = offer(tick, residents, standing, last);
                    self.stage = offer.map_or(Stage::None, Stage::Offered);
                }
            }
            Stage::Offered(offer) => {
                if tick >= offer.until {
                    self.stage = Stage::None;
                }
            }
            Stage::Accepted(grant) => {
                let mut all = PROJECTS.into_iter().zip(standing);
                let is_done = all.any(|(it, now)| it == grant.project && now >= grant.target);
                if !is_done && tick < grant.until {
                    return;
                }
                self.last = Some(Outcome {
                    project: grant.project,
                    tick,
                    is_done,
                });
                if is_done {
                    treasury.credit(grant.half(), SECOND_PART.to_owned());
                    self.stage = Stage::None;
                } else {
                    self.pay_back(grant.half(), treasury);
                }
            }
            Stage::Owing(owed) => self.pay_back(owed, treasury),
        }
    }

    /// Pays as much of a debt to the region as the city can.
    fn pay_back(&mut self, owed: f64, treasury: &mut Treasury) {
        let paid = f64::min(owed, treasury.balance());
        let is_paid = paid > 0.0 && treasury.try_debit(paid, PAID_BACK.to_owned()).is_ok();
        let left = if is_paid { owed - paid } else { owed };
        self.stage = if left > 0.0 {
            Stage::Owing(left)
        } else {
            Stage::None
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError};
    use prism_domain::compat::city_save::SavedTreasury;

    /// Lacks parks most, and healthcare too.
    const POOR: Standing = [0.95, 0.7, 0.5, 0.1];

    fn treasury(dollars: f64) -> Treasury {
        Treasury::from(SavedTreasury {
            balance: dollars,
            transactions: Vec::new(),
            road_appropriation: None,
        })
    }

    /// A city that got an offer at tick 300.
    fn offered(money: &mut Treasury) -> Grants {
        let mut grants = Grants::default();
        grants.review(300, 200.0, POOR, money);
        grants
    }

    #[test]
    fn the_region_offers_money_for_what_the_city_lacks_most() {
        let mut money = treasury(1_000.0);
        let mut grants = Grants::default();
        grants.review(250, 200.0, POOR, &mut money);
        assert_eq!(*grants.stage(), Stage::None, "not each month");
        let grants = offered(&mut money);
        let offer = Grant {
            project: Project::Parks,
            target: 0.3,
            amount: 18_000.0,
            until: 400,
            asked: None,
        };
        assert_eq!(*grants.stage(), Stage::Offered(offer));
        assert_eq!(money.balance(), 1_000.0);
    }

    #[test]
    fn small_places_and_good_cities_get_no_offer() {
        let mut money = treasury(0.0);
        for (residents, standing) in [(99.0, POOR), (200.0, [0.9, 0.68, 0.7, 0.58])] {
            let mut grants = Grants::default();
            grants.review(300, residents, standing, &mut money);
            assert_eq!(*grants.stage(), Stage::None);
        }
    }

    #[test]
    fn the_target_is_never_more_than_enough_and_the_amount_has_a_limit() {
        let mut grants = Grants::default();
        grants.review(300, 50_000.0, [0.9, 0.7, 0.7, 0.5], &mut treasury(0.0));
        let Stage::Offered(offer) = *grants.stage() else {
            panic!("no offer");
        };
        assert_eq!((offer.target, offer.amount), (0.6, 250_000.0));
    }

    #[test]
    fn an_offer_passes_if_nobody_takes_it() {
        let mut money = treasury(0.0);
        let mut grants = offered(&mut money);
        grants.review(350, 200.0, POOR, &mut money);
        assert!(matches!(grants.stage(), Stage::Offered(_)));
        grants.review(400, 200.0, POOR, &mut money);
        assert_eq!(*grants.stage(), Stage::None);
        assert_eq!(grants.accept(401, &mut money), Err(NoOffer));
        assert_eq!((money.balance(), grants.last()), (0.0, None));
    }

    #[test]
    fn half_comes_at_once_and_half_when_it_is_done() {
        let mut money = treasury(0.0);
        let mut grants = offered(&mut money);
        let grant = grants.accept(310, &mut money).unwrap();
        // A year, up to the end of the month.
        assert_eq!(grant.until, 950);
        assert_eq!(money.balance(), 9_000.0);
        assert_eq!(grants.accept(311, &mut money), Err(NoOffer), "twice");
        grants.review(350, 200.0, [0.0, 0.0, 0.0, 0.29], &mut money);
        assert_eq!(*grants.stage(), Stage::Accepted(grant));
        grants.review(400, 200.0, [0.0, 0.0, 0.0, 0.3], &mut money);
        assert_eq!(money.balance(), 18_000.0);
        assert_eq!(*grants.stage(), Stage::None);
        let last = Outcome {
            project: Project::Parks,
            tick: 400,
            is_done: true,
        };
        assert_eq!(grants.last(), Some(last));
        // The next one is for something else if the city lacks that too.
        grants.review(600, 200.0, POOR, &mut money);
        let Stage::Offered(next) = *grants.stage() else {
            panic!("no offer");
        };
        assert_eq!(next.project, Project::Health);
    }

    #[test]
    fn a_city_that_fails_pays_back_as_soon_as_it_can() {
        let mut money = treasury(0.0);
        let mut grants = offered(&mut money);
        grants.accept(300, &mut money).unwrap();
        money.try_debit(8_000.0, "Test".to_owned()).unwrap();
        grants.review(850, 200.0, POOR, &mut money);
        assert!(matches!(grants.stage(), Stage::Accepted(_)));
        grants.review(900, 200.0, POOR, &mut money);
        assert_eq!(*grants.stage(), Stage::Owing(8_000.0));
        assert_eq!(money.balance(), 0.0);
        assert!(grants.last().is_some_and(|it| !it.is_done));
        money.credit(5_000.0, "Test".to_owned());
        // No new offer before the debt is paid.
        grants.review(1_200, 200.0, POOR, &mut money);
        assert_eq!(*grants.stage(), Stage::Owing(3_000.0));
        money.credit(5_000.0, "Test".to_owned());
        grants.review(1_250, 200.0, POOR, &mut money);
        assert_eq!(*grants.stage(), Stage::None);
        assert_eq!(money.balance(), 2_000.0);
    }

    #[test]
    fn a_city_can_do_it_in_the_last_month() {
        let mut money = treasury(0.0);
        let mut grants = offered(&mut money);
        grants.accept(300, &mut money).unwrap();
        grants.review(900, 200.0, [0.0, 0.0, 0.0, 0.5], &mut money);
        assert!(grants.last().is_some_and(|it| it.is_done));
        assert_eq!(money.balance(), 18_000.0);
    }

    #[test]
    fn a_city_gets_an_offer_and_goes_on_the_same_way_after_loading() {
        let mut city = City::living().ok().unwrap();
        while !matches!(city.grants().stage(), Stage::Offered(_)) {
            city.step().unwrap();
            assert!(city.tick <= 300, "no offer");
        }
        let cash = city.treasury.balance();
        let grant = city.accept_grant().unwrap();
        assert_eq!(city.treasury.balance(), cash + grant.half());
        let json = |city: &City| serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&json(&city)).unwrap();
        for _ in 0..700 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert!(city.grants().last().is_some(), "it never ended");
        assert_eq!(json(&city), json(&loaded));
    }

    #[test]
    fn cities_with_impossible_grants_are_refused() {
        let save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        let tick = 110;
        let load = |grants: serde_json::Value| {
            let mut save = save.clone();
            save["grants"] = grants;
            City::load(save.to_string().as_bytes()).map(|_| ())
        };
        let grant = |target: f64, amount: f64, until: u64| {
            serde_json::json!({
                "project": "parks", "target": target, "amount": amount, "until": until,
            })
        };
        let good = grant(0.3, 18_000.0, 150);
        let refused = Err(CityError::Damaged("grants"));
        assert_eq!(load(serde_json::json!({ "offer": good })), Ok(()));
        assert_eq!(load(serde_json::json!({ "accepted": good })), Ok(()));
        assert_eq!(load(serde_json::json!({ "owed": 3_000.0 })), Ok(()));
        for wrong in [
            grant(0.0, 18_000.0, 150),
            grant(0.61, 18_000.0, 150),
            grant(0.3, 0.0, 150),
            grant(0.3, 250_001.0, 150),
            grant(0.3, 18_000.0, 100),
            grant(0.3, 18_000.0, 151),
            grant(0.3, 18_000.0, 5_000),
        ] {
            for stage in ["offer", "accepted"] {
                let grants = serde_json::json!({ stage: wrong });
                assert_eq!(load(grants), refused, "{stage} {wrong}");
            }
        }
        let late = serde_json::json!({ "offer": grant(0.3, 18_000.0, 250) });
        assert_eq!(load(late), refused, "an offer that stands too long");
        for owed in [0.0, -1.0, 162_501.0] {
            assert_eq!(load(serde_json::json!({ "owed": owed })), refused);
        }
        let two = serde_json::json!({ "offer": good, "accepted": good });
        assert_eq!(load(two), refused, "both");
        let last = |tick: u64| serde_json::json!({ "last": { "project": "work", "tick": tick, "isDone": true } });
        assert_eq!(load(last(tick)), Ok(()));
        assert_eq!(load(last(tick + 1)), refused, "in the future");
    }

    #[test]
    fn applications_fund_the_chosen_shortfall_only_after_acceptance() {
        let mut grants = Grants::default();
        let mut cash = treasury(25_000.0);
        let offered = grants.apply(117, 200.0, Project::Health, 0.42).unwrap();
        assert_eq!(offered.project, Project::Health);
        assert_eq!(
            (offered.target, offered.amount, offered.until),
            (0.62, 18_000.0, 200)
        );
        let saved = grants.saved();
        assert_eq!(Grants::load(saved, 117).unwrap(), grants);
        let before = grants.clone();
        assert!(grants.apply(118, 200.0, Project::Parks, 0.0).is_err());
        assert_eq!(grants, before);
        assert_eq!(cash.balance(), 25_000.0);
        grants.accept(120, &mut cash).unwrap();
        assert_eq!(cash.balance(), 34_000.0);
        assert!(grants.accept(121, &mut cash).is_err());
        grants.review(150, 200.0, [0.0, 0.0, 0.62, 0.0], &mut cash);
        assert_eq!(cash.balance(), 43_000.0);
        assert!(grants.apply(449, 200.0, Project::Health, 0.12).is_err());
        assert!(grants.apply(450, 200.0, Project::Health, 0.12).is_ok());
    }

    #[test]
    fn applications_replay_named_terms_and_resume_an_accepted_living_city() {
        use crate::recording::Recording;
        let mut city = City::living().ok().unwrap();
        let before = city.treasury.balance();
        let grant = PROJECTS
            .into_iter()
            .find_map(|project| city.apply_for_grant(project).ok())
            .expect("a real shortfall in the living city");
        let edits = city.journal().entries().len();
        assert_eq!(
            city.apply_for_grant(grant.project),
            Err(ApplicationRefusal::ExistingBusiness)
        );
        assert_eq!(city.journal().entries().len(), edits);
        assert_eq!(city.treasury.balance(), before);
        let reopened = City::load(&city.save_file().unwrap()).unwrap();
        assert_eq!(reopened.grants().stage(), &Stage::Offered(grant));
        let accepted = city.accept_grant().unwrap();
        assert_eq!(accepted.project, grant.project);
        assert_eq!(city.treasury.balance(), before + grant.half());
        let mut resumed = City::load(&city.save_file().unwrap()).unwrap();
        for _ in 0..51 {
            city.step().unwrap();
            resumed.step().unwrap();
        }
        let expected = city.save_file().unwrap();
        assert!(
            resumed.save_file().unwrap() == expected,
            "save continuation"
        );
        let recording = Recording::of(&city).unwrap().file().unwrap();
        let replayed = Recording::open(&recording).unwrap().play(|_| {}).unwrap();
        assert!(
            replayed.save_file().unwrap() == expected,
            "named application and acceptance replay"
        );
    }

    #[test]
    fn applications_refuse_ineligible_cities_without_mutation() {
        for (mut grants, residents, standing) in [
            (Grants::default(), 99.0, 0.1),
            (Grants::default(), 100.0, 0.69),
            (with(Stage::Owing(500.0)), 100.0, 0.1),
            (with(Stage::Accepted(first_offer())), 100.0, 0.1),
        ] {
            let before = grants.clone();
            assert!(
                grants
                    .apply(110, residents, Project::Health, standing)
                    .is_err()
            );
            assert_eq!(grants, before);
        }
    }

    fn first_offer() -> Grant {
        Grant {
            project: Project::Parks,
            target: 0.4,
            amount: 20_000.0,
            until: 400,
            asked: None,
        }
    }

    fn with(stage: Stage) -> Grants {
        Grants { stage, last: None }
    }

    #[test]
    fn the_mayor_can_ask_once_for_money_or_time() {
        let mut more = with(Stage::Offered(first_offer()));
        let offer = more.bargain(Ask::Money, 0.2).unwrap();
        assert_eq!(
            (offer.target, offer.amount, offer.until),
            (0.5, 26_000.0, 400)
        );
        assert_eq!(more.bargain(Ask::Time, 0.2), Err(BargainRefusal::Again));
        let mut longer = with(Stage::Offered(first_offer()));
        let offer = longer.bargain(Ask::Time, 0.2).unwrap();
        assert_eq!((offer.target, offer.amount), (0.4, 16_000.0));
        assert_eq!((first_offer().ticks(), offer.ticks()), (600, 900));
        // Where the city has nearly done it, the region still wants more for more.
        assert!(first_offer().changed(Ask::Money, 0.4).target > 0.4);
        assert_eq!(
            with(Stage::None).bargain(Ask::Time, 0.2),
            Err(BargainRefusal::NoOffer)
        );
    }

    #[test]
    fn a_city_that_failed_gets_time_but_no_more_money() {
        let mut grants = with(Stage::Offered(first_offer()));
        grants.last = Some(Outcome {
            project: Project::Work,
            tick: 100,
            is_done: false,
        });
        let before = grants.clone();
        assert_eq!(grants.bargain(Ask::Money, 0.2), Err(BargainRefusal::Failed));
        assert_eq!(grants, before);
        assert!(grants.bargain(Ask::Time, 0.2).is_ok());
    }

    #[test]
    fn saves_keep_what_the_mayor_asked_for() {
        for ask in [Ask::Money, Ask::Time] {
            let grants = with(Stage::Offered(first_offer().changed(ask, 0.38)));
            assert_eq!(Grants::load(grants.saved(), 350), Ok(grants));
        }
        // Only those who asked for it have more than a year.
        let late = |asked| {
            let grant = Grant {
                until: 1_200,
                asked,
                ..first_offer()
            };
            Grants::load(with(Stage::Accepted(grant)).saved(), 350)
        };
        assert!(late(Some(Ask::Time)).is_ok());
        assert_eq!(late(None), Err(InvalidGrants));
        assert_eq!(late(Some(Ask::Money)), Err(InvalidGrants));
        let high = |asked| {
            let grant = Grant {
                target: 0.7,
                asked,
                ..first_offer()
            };
            Grants::load(with(Stage::Offered(grant)).saved(), 350)
        };
        assert!(high(Some(Ask::Money)).is_ok());
        assert_eq!(high(None), Err(InvalidGrants));
    }
}
