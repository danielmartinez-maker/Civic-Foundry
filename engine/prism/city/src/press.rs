//! Two newspapers that write about the city each month. What they write about matters more
//! to voters for a while, and reporters look for trouble that the city did not tell of.

use prism_domain::press::{Event, SavedIssue, SavedLead, SavedPress, SavedReport, Trouble};
use prism_world::js_math::clamp01;

use crate::opinion::{CONCERNS, Concern, Opinion};

pub type Issue = SavedIssue;
pub type Lead = SavedLead;
pub type Report = SavedReport;

const TICKS_PER_MONTH: u64 = 50;
/// Older issues are forgotten: two years.
pub const MOST_ISSUES: usize = 24;
/// Voters remember the last issues for so many months.
const REMEMBERED: usize = 3;
/// How much more voters care about something for each paper that wrote mostly about it.
pub const SALIENCE: f64 = 0.15;
/// Residents are glad about what satisfies them more than this.
const GOOD: f64 = 0.6;
/// How much papers like good news, compared to trouble.
const GOOD_NEWS: f64 = 0.5;
/// How much papers like to write about the same as in the last month.
const AGAIN: f64 = 0.5;
/// The chance that a reporter finds some trouble in a month.
pub(crate) const LUCK: f64 = 0.25;
/// Reporters write about the same trouble only after two years.
const OLD_NEWS: u64 = 1_200;
/// Voters remember a report for half a year.
pub const SCANDAL: u64 = 300;
/// The share of voters who turn against a mayor who kept trouble secret.
pub const SECRET: f64 = 0.04;
/// The same, if anyone could read of it in the books.
pub const PUBLIC: f64 = 0.01;
/// Reports cannot cost more voters than this.
const WORST: f64 = 0.1;
/// Books count as public only after two months.
const READ: u64 = 100;
/// What it costs each month to publish them.
const EDITORS: f64 = 100.0;
const PER_RESIDENT: f64 = 0.25;
/// What lasts for months is news again only after so many issues.
const PAUSE: usize = 6;
/// A city that grew or shrank by this share since the last issue is news.
const CHANGED: f64 = 0.05;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Paper {
    /// Wants the city to care for people.
    Courier,
    /// Wants the city to work, and to cost little.
    Ledger,
}

pub const PAPERS: [Paper; 2] = [Paper::Courier, Paper::Ledger];

impl Paper {
    /// What it writes about.
    fn beat(self) -> &'static [Concern] {
        match self {
            Self::Courier => &[
                Concern::Homes,
                Concern::Safety,
                Concern::Health,
                Concern::Schools,
                Concern::Parks,
            ],
            Self::Ledger => &[
                Concern::Work,
                Concern::Waste,
                Concern::Supply,
                Concern::Travel,
                Concern::Taxes,
            ],
        }
    }

    pub fn lead(self, issue: &Issue) -> Option<Lead> {
        match self {
            Self::Courier => issue.courier,
            Self::Ledger => issue.ledger,
        }
    }
}

pub fn is_good_news(lead: &Lead) -> bool {
    lead.satisfaction >= GOOD
}

/// Issues that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidPress;

/// What reporters can learn in a month.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Facts {
    pub residents: f64,
    /// The first is the most important.
    pub events: Vec<Event>,
    pub troubles: Vec<Trouble>,
    /// Whether a reporter is lucky.
    pub is_lucky: bool,
}

/// What it costs each month to publish the books of a city.
pub fn price(residents: f64) -> f64 {
    EDITORS + PER_RESIDENT * residents
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Press {
    /// Oldest first.
    issues: Vec<Issue>,
    public_since: Option<u64>,
}

impl Press {
    pub(crate) fn load(saved: Option<SavedPress>, now: u64) -> Result<Self, InvalidPress> {
        let SavedPress {
            issues,
            public_since,
        } = saved.unwrap_or_default();
        let has_lead = |issue: &Issue, paper: Paper| {
            paper.lead(issue).is_none_or(|it| {
                paper.beat().contains(&it.about) && (0.0..=1.0).contains(&it.satisfaction)
            })
        };
        let is_issue = |it: &Issue| {
            it.tick > 0
                && it.tick <= now
                && it.tick.is_multiple_of(TICKS_PER_MONTH)
                && it.residents.is_finite()
                && it.residents >= 0.0
                && PAPERS.iter().all(|&paper| has_lead(it, paper))
        };
        let is_valid = issues.len() <= MOST_ISSUES
            && issues.iter().all(is_issue)
            && issues.is_sorted_by(|a, b| a.tick < b.tick)
            && public_since.is_none_or(|it| it <= now);
        is_valid
            .then_some(Self {
                issues,
                public_since,
            })
            .ok_or(InvalidPress)
    }

    pub(crate) fn saved(&self) -> Option<SavedPress> {
        (*self != Self::default()).then(|| SavedPress {
            issues: self.issues.clone(),
            public_since: self.public_since,
        })
    }

    /// Oldest first.
    pub fn issues(&self) -> &[Issue] {
        &self.issues
    }

    pub fn is_public(&self) -> bool {
        self.public_since.is_some()
    }

    pub(crate) fn publish_books(&mut self, is_public: bool, now: u64) {
        self.public_since = is_public.then(|| self.public_since.unwrap_or(now));
    }

    /// Whether the books were public long enough that nobody can call something a secret.
    pub fn is_known_to_be_public(&self, now: u64) -> bool {
        self.public_since.is_some_and(|since| since + READ <= now)
    }

    /// How much more voters care about each concern, in the order of `CONCERNS`.
    pub fn salience(&self, now: u64) -> [f64; 10] {
        let mut salience = [1.0; 10];
        let oldest = now.saturating_sub(REMEMBERED as u64 * TICKS_PER_MONTH);
        let recent = self.issues.iter().rev().take(REMEMBERED);
        // On the day of an election, people vote with what they read before it.
        for issue in recent.filter(|it| it.tick >= oldest) {
            for lead in PAPERS.iter().filter_map(|it| it.lead(issue)) {
                salience[lead.about as usize] += SALIENCE;
            }
        }
        salience
    }

    /// The reports that voters still remember, oldest first, and when they forget them.
    pub fn scandals(&self, now: u64) -> impl Iterator<Item = (Report, u64)> {
        let reports = self
            .issues
            .iter()
            .filter_map(|it| Some((it.report?, it.tick + SCANDAL)));
        reports.filter(move |&(_, until)| until >= now)
    }

    /// The share of voters whom reports won, which is never above 0.
    pub(crate) fn swing(&self, now: u64) -> f64 {
        let lost = self.scandals(now).fold(0.0, |sum, (report, _)| {
            sum + if report.was_public { PUBLIC } else { SECRET }
        });
        -f64::min(lost, WORST)
    }

    /// What a paper writes about most: what bothers people, or pleases them a lot.
    fn choose(&self, paper: Paper, opinion: &Opinion) -> Option<Lead> {
        let before = self.issues.last().and_then(|it| paper.lead(it));
        let beat = CONCERNS.iter().filter(|it| paper.beat().contains(it));
        let stories = beat.filter_map(|&about| {
            let judged = opinion.of(about);
            let lead = Lead {
                about,
                satisfaction: clamp01(judged.satisfaction),
            };
            let interest = if is_good_news(&lead) {
                GOOD_NEWS * (lead.satisfaction - GOOD)
            } else {
                1.0 - lead.satisfaction
            };
            let is_same = before.is_some_and(|it| it.about == about);
            let interest = interest * if is_same { AGAIN } else { 1.0 };
            let interest = judged.importance * interest;
            (interest > 0.0).then_some((lead, interest))
        });
        let best = stories.reduce(|best, it| if it.1 > best.1 { it } else { best });
        best.map(|it| it.0)
    }

    /// The first trouble that nobody wrote about lately.
    fn find(&self, troubles: &[Trouble], now: u64) -> Option<Trouble> {
        let recent = self.issues.iter().filter(|it| it.tick + OLD_NEWS > now);
        let known: Vec<_> = recent.filter_map(|it| Some(it.report?.trouble)).collect();
        troubles.iter().copied().find(|it| !known.contains(it))
    }

    /// Whether the number of residents is news.
    fn change(&self, residents: f64) -> Option<Event> {
        let before = self.issues.last()?.residents;
        if residents > before * (1.0 + CHANGED) {
            Some(Event::Growth)
        } else if residents < before * (1.0 - CHANGED) {
            Some(Event::Decline)
        } else {
            None
        }
    }

    /// Both papers write about the month that ends now.
    pub(crate) fn print(&mut self, now: u64, opinion: &Opinion, facts: Facts) {
        let recent = self.issues.iter().rev().take(PAUSE);
        let recent: Vec<_> = recent.filter_map(|it| it.event).collect();
        let events = facts.events.iter().copied();
        let events = events.chain(self.change(facts.residents));
        let event = events.into_iter().find(|it| !recent.contains(it));
        let trouble = facts.is_lucky.then(|| self.find(&facts.troubles, now));
        let report = trouble.flatten().map(|trouble| Report {
            trouble,
            was_public: self.is_known_to_be_public(now),
        });
        self.issues.push(Issue {
            tick: now,
            residents: facts.residents,
            courier: self.choose(Paper::Courier, opinion),
            ledger: self.choose(Paper::Ledger, opinion),
            event,
            report,
        });
        let old = self.issues.len().saturating_sub(MOST_ISSUES);
        self.issues.drain(..old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opinion::Judgment;

    /// Everyone is content, but for this.
    fn opinion(about: Concern, satisfaction: f64) -> Opinion {
        let judgment = Judgment {
            importance: 0.1,
            satisfaction: 0.6,
        };
        let mut judgments = [judgment; 10];
        judgments[about as usize].satisfaction = satisfaction;
        Opinion {
            adults: 200.0,
            approval: 0.5,
            votes_for: 50.0,
            votes_against: 50.0,
            judgments,
        }
    }

    fn facts() -> Facts {
        Facts {
            residents: 400.0,
            ..Facts::default()
        }
    }

    fn found(trouble: Trouble) -> Facts {
        Facts {
            troubles: vec![trouble],
            is_lucky: true,
            ..facts()
        }
    }

    #[test]
    fn each_paper_writes_about_its_own_matters() {
        let mut press = Press::default();
        press.print(50, &opinion(Concern::Parks, 0.2), facts());
        let issue = press.issues()[0];
        assert_eq!(issue.courier.map(|it| it.about), Some(Concern::Parks));
        assert_eq!(issue.ledger, None);
        press.print(100, &opinion(Concern::Travel, 0.9), facts());
        let lead = press.issues()[1].ledger.unwrap();
        assert!(lead.about == Concern::Travel && is_good_news(&lead));
    }

    #[test]
    fn papers_like_trouble_more_than_good_news_and_change() {
        let mut opinion = opinion(Concern::Parks, 0.4);
        opinion.judgments[Concern::Schools as usize].satisfaction = 1.0;
        opinion.judgments[Concern::Safety as usize].satisfaction = 0.5;
        let mut press = Press::default();
        for month in 1..=4 {
            press.print(month * 50, &opinion, facts());
        }
        let leads = press.issues().iter().map(|it| it.courier.unwrap().about);
        let leads: Vec<_> = leads.collect();
        let (parks, safety) = (Concern::Parks, Concern::Safety);
        assert_eq!(leads, [parks, safety, parks, safety]);
    }

    #[test]
    fn voters_care_more_about_what_papers_wrote_for_three_months() {
        let mut press = Press::default();
        let at = Concern::Parks as usize;
        for tick in [50, 100, 150] {
            press.print(tick, &opinion(Concern::Parks, 0.2), facts());
        }
        let salience = press.salience(150);
        assert!((salience[at] - 1.45).abs() < 1e-9);
        assert_eq!(salience[Concern::Work as usize], 1.0);
        assert!((press.salience(201)[at] - 1.3).abs() < 1e-9);
        assert!(press.salience(300)[at] > 1.0);
        assert_eq!(press.salience(301), [1.0; 10]);
    }

    #[test]
    fn a_secret_costs_more_votes_than_what_was_public() {
        let quiet = opinion(Concern::Parks, 0.6);
        let mut secret = Press::default();
        secret.print(150, &quiet, found(Trouble::Bills));
        assert_eq!(secret.swing(150), -SECRET);
        assert_eq!(secret.swing(151 + SCANDAL), 0.0);
        let mut public = Press::default();
        public.publish_books(true, 50);
        public.print(150, &quiet, found(Trouble::Bills));
        assert_eq!(public.swing(150), -PUBLIC);
        // Too late.
        let mut late = Press::default();
        late.publish_books(true, 100);
        late.print(150, &quiet, found(Trouble::Bills));
        assert_eq!(late.swing(150), -SECRET);
    }

    #[test]
    fn reporters_need_luck_and_something_new() {
        let quiet = opinion(Concern::Parks, 0.6);
        let mut press = Press::default();
        let unlucky = Facts {
            is_lucky: false,
            ..found(Trouble::Waste)
        };
        press.print(50, &quiet, unlucky);
        assert_eq!(press.issues()[0].report, None);
        for month in 2..=25 {
            press.print(month * 50, &quiet, found(Trouble::Waste));
        }
        let reports = press.issues().iter().filter(|it| it.report.is_some());
        assert_eq!(reports.map(|it| it.tick).collect::<Vec<_>>(), [100]);
        press.print(1_300, &quiet, found(Trouble::Waste));
        assert!(press.issues().last().unwrap().report.is_some());
        assert_eq!(press.issues().len(), MOST_ISSUES);
    }

    #[test]
    fn what_lasts_is_news_once_and_growth_is_news() {
        let quiet = opinion(Concern::Parks, 0.6);
        let mut press = Press::default();
        let dry = || Facts {
            events: vec![Event::Drought],
            ..facts()
        };
        press.print(50, &quiet, dry());
        press.print(100, &quiet, dry());
        let grown = Facts {
            residents: 500.0,
            ..facts()
        };
        press.print(150, &quiet, grown);
        press.print(200, &quiet, facts());
        let events: Vec<_> = press.issues().iter().map(|it| it.event).collect();
        let [first, .., growth, decline] = events[..] else {
            panic!("{events:?}");
        };
        assert_eq!((first, events[1]), (Some(Event::Drought), None));
        assert_eq!(growth, Some(Event::Growth));
        assert_eq!(decline, Some(Event::Decline));
    }

    #[test]
    fn publishing_costs_more_in_larger_cities() {
        assert_eq!(price(0.0), 100.0);
        assert_eq!(price(1_000.0), 350.0);
    }
}
