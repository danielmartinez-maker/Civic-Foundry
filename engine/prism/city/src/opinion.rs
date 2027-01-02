//! What residents care about, how satisfied they are, and whether they approve of how the
//! city is run. All of it follows from what the city measures; nothing here is saved.

pub use prism_domain::elections::Concern;
use prism_domain::households::{Band, HouseholdKind};
use prism_world::js_math::clamp01;

use crate::elections::{HOMELESS_TURNOUT, turnout};
use crate::opponents::{PULL, Topics};
use crate::referendums::{NEED, Question, burden};
use crate::taxes::HIGHEST_RATE;

pub const CONCERNS: [Concern; 10] = [
    Concern::Work,
    Concern::Homes,
    Concern::Safety,
    Concern::Health,
    Concern::Schools,
    Concern::Waste,
    Concern::Supply,
    Concern::Travel,
    Concern::Parks,
    Concern::Taxes,
];

/// Nobody approves of a city that satisfies them less than this.
const DISMAL: f64 = 0.3;
/// Everybody approves from here on.
const PLEASING: f64 = 0.8;
/// With so many of the workforce at work, people are as unhappy as they can be about it.
const JOBLESS: f64 = 0.5;
const FULLY_EMPLOYED: f64 = 0.95;
/// Nobody minds taxes on homes up to this rate.
pub const FAIR_TAX: f64 = 0.1;
/// Things that people lose less than this over are no issue.
const SMALLEST_ISSUE: f64 = 0.02;

/// How much more people care about what the mayor campaigns about, when they vote.
const CAMPAIGN: f64 = 2.0;

/// How much people of a kind care about each concern, in the order of `CONCERNS`.
fn weights(band: Band, kind: HouseholdKind) -> [f64; 10] {
    use HouseholdKind::{Family, SeniorCouple, SeniorSingle, SingleParent};
    let is_senior = matches!(kind, SeniorCouple | SeniorSingle);
    let has_children = matches!(kind, Family | SingleParent);
    let by_band = |lower, middle, upper| match band {
        Band::Lower => lower,
        Band::Middle => middle,
        Band::Upper => upper,
    };
    let of = |usual, seniors, parents| {
        if is_senior {
            seniors
        } else if has_children {
            parents
        } else {
            usual
        }
    };
    [
        of(2.0, 0.3, 2.0),
        by_band(2.0, 1.5, 0.8),
        of(1.2, 1.6, 1.4),
        of(0.8, 2.0, 1.2),
        of(0.2, 0.2, 2.0),
        0.7,
        1.5,
        1.0,
        of(0.4, 0.6, 0.8),
        by_band(0.5, 0.8, 1.3),
    ]
}

/// What the city could do something about with more money.
const SERVICES: [Concern; 7] = [
    Concern::Safety,
    Concern::Health,
    Concern::Schools,
    Concern::Waste,
    Concern::Supply,
    Concern::Travel,
    Concern::Parks,
];

/// How much of what people care about are services that they miss.
fn unmet_need(weights: &[f64; 10], known: &Satisfaction) -> f64 {
    let (mut all, mut missed) = (0.0, 0.0);
    for (concern, (weight, it)) in CONCERNS.iter().zip(weights.iter().zip(known)) {
        if let Some(it) = it {
            all += weight;
            if SERVICES.contains(concern) {
                missed += weight * (1.0 - clamp01(*it));
            }
        }
    }
    if all > 0.0 { missed / all } else { 0.0 }
}

/// The share of people with this satisfaction who approve.
pub fn approval(satisfaction: f64) -> f64 {
    clamp01((satisfaction - DISMAL) / (PLEASING - DISMAL))
}

/// How satisfied people are with work if this share of the workforce has some.
pub fn with_work(employment: f64) -> f64 {
    clamp01((employment - JOBLESS) / (FULLY_EMPLOYED - JOBLESS))
}

/// How satisfied people are with a tax rate on homes.
pub fn with_taxes(rate: f64) -> f64 {
    clamp01((HIGHEST_RATE - rate) / (HIGHEST_RATE - FAIR_TAX))
}

/// How satisfied people in one place are, in the order of `CONCERNS`. `None` for what is
/// not known yet, which then does not count.
pub type Satisfaction = [Option<f64>; 10];

/// One concern of a group of people.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Judgment {
    /// All concerns of a group add up to 1.
    pub importance: f64,
    /// From 0 to 1, among those who know.
    pub satisfaction: f64,
}

/// What a group of people thinks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opinion {
    /// Children do not count.
    pub adults: f64,
    /// The share of them who approve.
    pub approval: f64,
    /// How many would vote for the mayor today, or for what the mayor asks, and against.
    pub votes_for: f64,
    pub votes_against: f64,
    /// In the order of `CONCERNS`.
    pub judgments: [Judgment; 10],
}

impl Opinion {
    /// What costs the most satisfaction. `None` if nothing is much of a problem.
    pub fn main_issue(&self) -> Option<Concern> {
        let losses = CONCERNS.iter().zip(&self.judgments);
        let losses =
            losses.map(|(&it, judged)| (it, judged.importance * (1.0 - judged.satisfaction)));
        let worst = losses.fold((None, SMALLEST_ISSUE), |worst, (concern, loss)| {
            if loss > worst.1 {
                (Some(concern), loss)
            } else {
                worst
            }
        });
        worst.0
    }

    pub fn of(&self, concern: Concern) -> Judgment {
        self.judgments[concern as usize]
    }
}

/// What people vote on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ballot {
    /// The mayor, with what the campaigns are about.
    Mayor(Topics),
    Question(Question),
}

impl Default for Ballot {
    fn default() -> Self {
        Self::Mayor(Topics::default())
    }
}

/// Adds up what people think.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tally {
    ballot: Ballot,
    /// How much more people care about each concern, as they read about it.
    salience: [f64; 10],
    /// The share of voters whom petitions won, or lost if it is below 0.
    swing: f64,
    pub adults: f64,
    approving: f64,
    votes_for: f64,
    votes_against: f64,
    importance: [f64; 10],
    satisfied: [f64; 10],
}

impl Default for Tally {
    fn default() -> Self {
        Self {
            ballot: Ballot::default(),
            salience: [1.0; 10],
            swing: 0.0,
            adults: 0.0,
            approving: 0.0,
            votes_for: 0.0,
            votes_against: 0.0,
            importance: [0.0; 10],
            satisfied: [0.0; 10],
        }
    }
}

impl Tally {
    /// Of people who vote on something, remember petitions and read newspapers.
    pub fn during(ballot: Ballot, swing: f64, salience: [f64; 10]) -> Self {
        Self {
            ballot,
            salience,
            swing,
            ..Self::default()
        }
    }

    /// The share of people who vote for the mayor or say yes, if they would approve with this share.
    fn support(&self, weights: &[f64; 10], known: &Satisfaction, approves: f64) -> f64 {
        let topics = match self.ballot {
            Ballot::Mayor(topics) if topics == Topics::default() => {
                return clamp01(approves + self.swing);
            }
            Ballot::Mayor(topics) => topics,
            Ballot::Question(question) => {
                let gain = NEED * unmet_need(weights, known) - burden(question);
                return clamp01(approves + gain + self.swing);
            }
        };
        let (mut all, mut satisfied) = (0.0, 0.0);
        for (concern, (weight, it)) in CONCERNS.iter().zip(weights.iter().zip(known)) {
            if let Some(it) = it {
                let mut weight = *weight;
                if topics.mayor == Some(*concern) {
                    weight *= CAMPAIGN;
                }
                if topics.opponent == Some(*concern) {
                    weight *= PULL;
                }
                all += weight;
                satisfied += weight * clamp01(*it);
            }
        }
        clamp01(approval(satisfied / all) + self.swing)
    }

    /// Adds people of one kind in one place.
    pub fn add(&mut self, adults: f64, who: (Band, HouseholdKind), satisfaction: &Satisfaction) {
        let mut weights = weights(who.0, who.1);
        for (weight, more) in weights.iter_mut().zip(self.salience) {
            *weight *= more;
        }
        let known = || {
            let all = weights.iter().zip(satisfaction).enumerate();
            all.filter_map(|(at, (&weight, it))| Some((at, weight, clamp01((*it)?))))
        };
        let all = known().fold(0.0, |sum, (_, weight, _)| sum + weight);
        if all <= 0.0 {
            return;
        }
        let mut overall = 0.0;
        for (at, weight, satisfaction) in known() {
            let importance = weight / all;
            overall += importance * satisfaction;
            self.importance[at] += adults * importance;
            self.satisfied[at] += adults * importance * satisfaction;
        }
        self.adults += adults;
        let approval = approval(overall);
        self.approving += adults * approval;
        let support = self.support(&weights, satisfaction, approval);
        let votes = adults * turnout(who.0, who.1, support);
        self.votes_for += votes * support;
        self.votes_against += votes * (1.0 - support);
    }

    /// Adds people without a home. They think of nothing else and do not approve,
    /// but those who are `sheltered` do not vote against the mayor for it.
    pub fn add_homeless(&mut self, adults: f64, sheltered: f64) {
        self.adults += adults;
        self.votes_against += (adults - sheltered) * HOMELESS_TURNOUT;
        self.importance[Concern::Homes as usize] += adults;
    }

    pub fn include(&mut self, other: &Self) {
        self.adults += other.adults;
        self.approving += other.approving;
        self.votes_for += other.votes_for;
        self.votes_against += other.votes_against;
        for at in 0..CONCERNS.len() {
            self.importance[at] += other.importance[at];
            self.satisfied[at] += other.satisfied[at];
        }
    }

    /// `None` without adults.
    pub fn opinion(&self) -> Option<Opinion> {
        let all = self.importance.iter().sum::<f64>();
        if self.adults <= 0.0 || all <= 0.0 {
            return None;
        }
        let mut judgments = [Judgment::default(); 10];
        for (at, judgment) in judgments.iter_mut().enumerate() {
            let importance = self.importance[at];
            if importance > 0.0 {
                *judgment = Judgment {
                    importance: importance / all,
                    satisfaction: self.satisfied[at] / importance,
                };
            }
        }
        Some(Opinion {
            adults: self.adults,
            approval: self.approving / self.adults,
            votes_for: self.votes_for,
            votes_against: self.votes_against,
            judgments,
        })
    }
}

/// Player-drawn policy areas, including those without a resident opinion.
pub type AreaOpinions = Vec<(u32, Option<Opinion>)>;

/// What the city thinks, and each of its districts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublicOpinion {
    /// With those who have no home. `None` if nobody lives here.
    pub city: Option<Opinion>,
    pub homeless_adults: f64,
    /// Those where adults live, by their positions in `City::district_reports`.
    pub districts: Vec<(usize, Opinion)>,
    /// By the cell of the homes, in order.
    pub homes: Vec<(usize, Opinion)>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::parks::ParkKind;
    use prism_domain::compat::city_save::ByZone;

    fn living() -> City {
        let Ok(city) = City::living() else {
            panic!("no city");
        };
        city
    }

    fn tally(who: (Band, HouseholdKind), satisfaction: &Satisfaction) -> Opinion {
        let mut tally = Tally::default();
        tally.add(10.0, who, satisfaction);
        tally.opinion().unwrap()
    }

    const PARENT: (Band, HouseholdKind) = (Band::Lower, HouseholdKind::Family);
    const SENIOR: (Band, HouseholdKind) = (Band::Upper, HouseholdKind::SeniorSingle);

    #[test]
    fn approval_goes_from_nobody_to_everybody() {
        let shares = [0.0, DISMAL, 0.55, PLEASING, 1.0].map(approval);
        assert_eq!(
            (shares[0], shares[1], shares[3], shares[4]),
            (0.0, 0.0, 1.0, 1.0)
        );
        assert!((shares[2] - 0.5).abs() < 1e-12);
        assert_eq!(
            (with_work(0.4), with_work(0.95), with_work(1.0)),
            (0.0, 1.0, 1.0)
        );
        assert_eq!((with_taxes(0.0), with_taxes(FAIR_TAX)), (1.0, 1.0));
        assert_eq!(with_taxes(HIGHEST_RATE), 0.0);
    }

    #[test]
    fn people_care_about_different_things() {
        let content = [Some(1.0); 10];
        let (parent, senior) = (tally(PARENT, &content), tally(SENIOR, &content));
        for opinion in [&parent, &senior] {
            let all: f64 = opinion.judgments.iter().map(|it| it.importance).sum();
            assert!((all - 1.0).abs() < 1e-12);
            assert_eq!((opinion.adults, opinion.approval), (10.0, 1.0));
            assert_eq!(opinion.main_issue(), None);
        }
        let more = |a: &Opinion, b: &Opinion, it| a.of(it).importance > b.of(it).importance;
        assert!(more(&parent, &senior, Concern::Schools));
        assert!(more(&parent, &senior, Concern::Work));
        assert!(more(&senior, &parent, Concern::Health));
        assert!(more(&senior, &parent, Concern::Taxes));
    }

    #[test]
    fn what_nobody_knows_does_not_count() {
        let mut known = [Some(1.0); 10];
        known[Concern::Schools as usize] = None;
        let opinion = tally(PARENT, &known);
        assert_eq!(opinion.of(Concern::Schools).importance, 0.0);
        assert_eq!(opinion.approval, 1.0);
        let mut nothing = Tally::default();
        nothing.add(5.0, PARENT, &[None; 10]);
        assert_eq!(nothing.opinion(), None);
    }

    #[test]
    fn people_without_a_home_do_not_approve() {
        let mut all = Tally::default();
        all.add(10.0, PARENT, &[Some(1.0); 10]);
        all.add_homeless(10.0, 0.0);
        let opinion = all.opinion().unwrap();
        assert_eq!((opinion.adults, opinion.approval), (20.0, 0.5));
        assert_eq!(opinion.main_issue(), Some(Concern::Homes));
    }

    #[test]
    fn everyone_counts_once_in_the_city() {
        let city = living();
        let opinion = city.public_opinion();
        let all = opinion.city.unwrap();
        let sum = |adults: &mut dyn Iterator<Item = f64>| adults.sum::<f64>();
        let homes = sum(&mut opinion.homes.iter().map(|it| it.1.adults));
        let districts = sum(&mut opinion.districts.iter().map(|it| it.1.adults));
        assert!(homes > 0.0 && homes < city.population());
        assert!((homes + opinion.homeless_adults - all.adults).abs() < 1e-6);
        assert!(districts <= homes + 1e-6 && districts > 0.0);
        assert!((0.0..=1.0).contains(&all.approval));
        // Players see the same numbers as in the district report.
        let reports = city.district_reports();
        for (cell, _) in &opinion.homes {
            let own = city.field_services().district_at(*cell);
            let at = own.and_then(|own| reports.iter().position(|it| it.district_id == own));
            let is_known = at.is_none_or(|at| opinion.districts.iter().any(|it| it.0 == at));
            assert!(is_known, "{cell}");
        }
    }

    #[test]
    fn opinion_follows_what_players_do() {
        let mut city = living();
        let before = city.public_opinion().city.unwrap();
        let mut rates: ByZone = *city.taxes().rates();
        rates.residential = HIGHEST_RATE;
        city.set_taxes(rates).unwrap();
        let taxed = city.public_opinion().city.unwrap();
        assert_eq!(taxed.of(Concern::Taxes).satisfaction, 0.0);
        assert!(taxed.approval < before.approval);

        assert_eq!(before.of(Concern::Parks).satisfaction, 0.0);
        let width = city.world.terrain().grid.width;
        let home = city.public_opinion().homes[0].0;
        let near = (0..11 * 11).map(|at| (at % 11, at / 11));
        let served = near.into_iter().any(|(x, y)| {
            let at = |home: usize, step: usize| (home + step) as f64 - 5.0;
            let (x, y) = (at(home % width, x), at(home / width, y));
            let built = city.place_park(ParkKind::SportsCourt, x, y);
            built.is_ok() && city.park_access().served() > 0.0
        });
        assert!(served);
        let pleased = city.public_opinion().city.unwrap();
        assert!(pleased.of(Concern::Parks).satisfaction > 0.0);
        assert!(pleased.approval >= taxed.approval);
    }

    #[test]
    fn asking_changes_nothing_and_a_save_tells_the_same() {
        let city = living();
        let save = serde_json::to_string(&city.saved()).unwrap();
        let opinion = city.public_opinion();
        assert_eq!(serde_json::to_string(&city.saved()).unwrap(), save);
        let Ok(loaded) = City::load(save.as_bytes()) else {
            panic!("no city");
        };
        // Prices of homes are those of the last month until a load looks at them again.
        let (before, after) = (opinion.city.unwrap(), loaded.public_opinion().city.unwrap());
        assert_eq!(before.adults, after.adults);
        for concern in CONCERNS.into_iter().filter(|&it| it != Concern::Homes) {
            assert_eq!(before.of(concern), after.of(concern), "{concern:?}");
        }
    }

    #[test]
    fn nobody_has_an_opinion_in_an_empty_city() {
        let Ok(city) = City::starter() else {
            panic!("no city")
        };
        assert_eq!(city.public_opinion(), PublicOpinion::default());
    }

    #[test]
    fn player_drawn_opinion_areas_use_actual_home_tallies() {
        let mut city = living();
        let original = city.public_opinion();
        let (a, first) = &original.homes[0];
        let (b, second) = &original.homes[1];
        let one = city.draw_area(None, &[*a]).unwrap();
        let two = city.draw_area(None, &[*b]).unwrap();
        let (opinion, areas) = city.public_opinion_with_areas();
        assert_eq!(opinion, city.public_opinion());
        assert_eq!(
            areas,
            vec![(one, Some(first.clone())), (two, Some(second.clone()))]
        );
        city.draw_area(Some(one), &[*b]).unwrap();
        let before = serde_json::to_vec(&city.saved()).unwrap();
        let (opinion, areas) = city.public_opinion_with_areas();
        assert_eq!(opinion, city.public_opinion());
        assert_eq!(areas.len(), 1);
        assert_eq!(areas[0].0, one);
        let both = areas[0].1.as_ref().unwrap();
        assert!((both.adults - first.adults - second.adults).abs() < 1e-9);
        let expected =
            (first.approval * first.adults + second.approval * second.adults) / both.adults;
        assert!((both.approval - expected).abs() < 1e-9);
        assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), before);
        let mut loaded = City::load(&before).unwrap();
        let (restored, areas) = loaded.public_opinion_with_areas();
        assert_eq!(restored, loaded.public_opinion());
        assert_eq!(areas.len(), 1);
        assert_eq!(areas[0].0, one);
        assert!((areas[0].1.as_ref().unwrap().adults - both.adults).abs() < 1e-9);
        loaded.remove_area(one).unwrap();
        assert!(loaded.public_opinion_with_areas().1.is_empty());

        let mut empty = City::starter().ok().expect("starter city");
        let area = empty.draw_area(None, &[0]).unwrap();
        assert_eq!(empty.public_opinion_with_areas().1, vec![(area, None)]);
    }

    #[test]
    fn a_campaign_moves_votes_and_not_minds() {
        let mut mixed = [Some(0.5); 10];
        mixed[Concern::Parks as usize] = Some(1.0);
        mixed[Concern::Taxes as usize] = Some(0.0);
        mixed[Concern::Waste as usize] = None;
        let share = |topic| {
            let mut tally = Tally::during(
                Ballot::Mayor(Topics {
                    mayor: topic,
                    opponent: None,
                }),
                0.0,
                [1.0; 10],
            );
            tally.add(10.0, PARENT, &mixed);
            let it = tally.opinion().unwrap();
            assert_eq!(it.approval, super::tests::tally(PARENT, &mixed).approval);
            it.votes_for / (it.votes_for + it.votes_against)
        };
        let usual = share(None);
        assert!(share(Some(Concern::Parks)) > usual);
        assert!(share(Some(Concern::Taxes)) < usual);
        assert!((share(Some(Concern::Waste)) - usual).abs() < 1e-12);
    }

    #[test]
    fn those_who_miss_services_say_yes_more_than_others_who_are_as_unhappy() {
        let who = (Band::Middle, HouseholdKind::Couple);
        let yes = |concern: Concern, satisfaction| {
            let mut known = [Some(0.6); 10];
            known[concern as usize] = Some(satisfaction);
            let vote = Ballot::Question(Question::Taxes { points: 5 });
            let mut tally = Tally::during(vote, 0.0, [1.0; 10]);
            tally.add(100.0, who, &known);
            let it = tally.opinion().unwrap();
            (
                it.approval,
                it.votes_for / (it.votes_for + it.votes_against),
            )
        };
        // They care as much about safety, by 1.2, as about homes, by 1.5.
        let (unsafe_approval, unsafe_yes) = yes(Concern::Safety, 0.0);
        let (dear_approval, dear_yes) = yes(Concern::Homes, 0.6 - 0.6 * 1.2 / 1.5);
        assert!((unsafe_approval - dear_approval).abs() < 1e-9);
        assert!(unsafe_yes > dear_yes + 0.05, "{unsafe_yes} {dear_yes}");
        // It is still better to serve people well.
        assert!(yes(Concern::Safety, 1.0).1 > unsafe_yes);
    }
}
