//! Petitions: what residents of a district ask of the mayor, and what they remember of the
//! answer when they vote.

pub use prism_domain::petitions::Ending;
use prism_domain::petitions::{SavedMemory, SavedPetition, SavedPetitions};
use prism_world::js_math::round;

use crate::elections::TICKS_PER_TERM;
use crate::opinion::{Concern, Opinion};

/// Between two looks at what bothers residents most: four months.
pub const TICKS_PER_PETITION: u64 = 200;
/// How long the mayor has to answer.
pub const ANSWER_TICKS: u64 = 100;
/// How long the mayor has to do what was promised, up to the end of the month.
pub const PROMISE_TICKS: u64 = 400;
const TICKS_PER_MONTH: u64 = 50;
/// Residents only complain about what satisfies them less than this.
const POOR: f64 = 0.4;
/// They ask for as much more, and for at least `LEAST_TARGET`.
const STEP: f64 = 0.2;
const LEAST_TARGET: f64 = 0.5;
/// The share of the dissatisfied who sign.
const SIGNING: f64 = 0.5;
/// Fewer do not make a petition.
const FEWEST_SIGNED: u64 = 5;
/// More cannot be in any city.
const MOST_SIGNED: u64 = 1_000_000_000;
/// All petitions of a term together change no more than this share of the votes.
pub const MOST_SWING: f64 = 0.15;
/// There is no time for more in a term.
const MOST_REMEMBERED: usize = 8;

/// What the city itself can change. Jobs and what homes cost are up to others.
pub const ASKED_FOR: [Concern; 8] = [
    Concern::Safety,
    Concern::Health,
    Concern::Schools,
    Concern::Waste,
    Concern::Supply,
    Concern::Travel,
    Concern::Parks,
    Concern::Taxes,
];

/// Saved petitions that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidPetitions;

/// The mayor cannot answer what nobody asks, or twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NothingToAnswer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Petition {
    /// The position of the district.
    pub district: usize,
    pub about: Concern,
    pub signed: u64,
    /// How satisfied residents there have to be, from 0 to 1.
    pub target: f64,
    /// The tick by when the mayor has to answer, or has to be done.
    pub until: u64,
    pub is_promised: bool,
}

/// What residents of a district remember until the next election.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub district: usize,
    pub about: Concern,
    pub tick: u64,
    pub ending: Ending,
}

/// The share of the voters of a district whom the end of a petition wins, or loses if it is
/// below 0.
pub fn swing(ending: Ending) -> f64 {
    match ending {
        Ending::Kept => 0.06,
        Ending::Declined => -0.01,
        Ending::Ignored => -0.03,
        Ending::Broken => -0.08,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Petitions {
    open: Option<Petition>,
    /// Oldest first.
    remembered: Vec<Memory>,
}

/// What residents there have to think at least, in steps of 5%.
fn target(satisfaction: f64) -> f64 {
    // The small part is for sums such as 0.1 + 0.2.
    let stepped = ((satisfaction + STEP) * 20.0 - 1e-6).ceil() / 20.0;
    f64::max(stepped, LEAST_TARGET)
}

/// What residents of a district would ask for, and how much it bothers all of them.
fn wish(opinion: &Opinion, is_settled: impl Fn(Concern) -> bool) -> Option<(Concern, f64)> {
    let wishes = ASKED_FOR.into_iter().filter(|&it| !is_settled(it));
    let wishes = wishes.filter_map(|about| {
        let judged = opinion.of(about);
        let is_poor = judged.importance > 0.0 && judged.satisfaction < POOR;
        let loss = opinion.adults * judged.importance * (1.0 - judged.satisfaction);
        (is_poor && signed(opinion, about) >= FEWEST_SIGNED).then_some((about, loss))
    });
    wishes.reduce(|most, it| if it.1 > most.1 { it } else { most })
}

fn signed(opinion: &Opinion, about: Concern) -> u64 {
    let dissatisfied = opinion.adults * (1.0 - opinion.of(about).satisfaction);
    round(dissatisfied * SIGNING) as u64
}

impl Petitions {
    /// `districts` is how many the city has.
    pub(crate) fn load(
        saved: Option<SavedPetitions>,
        tick: u64,
        districts: usize,
    ) -> Result<Self, InvalidPetitions> {
        let SavedPetitions { open, remembered } = saved.unwrap_or_default();
        let position = |number: u32| {
            let position = (number as usize).checked_sub(1);
            position
                .filter(|&it| it < districts)
                .ok_or(InvalidPetitions)
        };
        let open = open.map(|it| {
            let district = position(it.district)?;
            let latest = if it.is_promised {
                (tick + PROMISE_TICKS).next_multiple_of(TICKS_PER_MONTH)
            } else {
                tick + ANSWER_TICKS
            };
            let is_possible = ASKED_FOR.contains(&it.about)
                && (FEWEST_SIGNED..=MOST_SIGNED).contains(&it.signed)
                && (LEAST_TARGET..=1.0).contains(&it.target)
                && it.until > tick
                && it.until <= latest
                && it.until.is_multiple_of(TICKS_PER_MONTH);
            is_possible
                .then_some(Petition {
                    district,
                    about: it.about,
                    signed: it.signed,
                    target: it.target,
                    until: it.until,
                    is_promised: it.is_promised,
                })
                .ok_or(InvalidPetitions)
        });
        if remembered.len() > MOST_REMEMBERED {
            return Err(InvalidPetitions);
        }
        // Everything from before the last election is forgotten.
        let mut last = tick / TICKS_PER_TERM * TICKS_PER_TERM;
        let remembered = remembered.into_iter().map(|it| {
            let district = position(it.district)?;
            if it.tick < last || it.tick > tick || !ASKED_FOR.contains(&it.about) {
                return Err(InvalidPetitions);
            }
            last = it.tick;
            Ok(Memory {
                district,
                about: it.about,
                tick: it.tick,
                ending: it.ending,
            })
        });
        Ok(Self {
            remembered: remembered.collect::<Result<_, _>>()?,
            open: open.transpose()?,
        })
    }

    /// `None` if there is nothing to save.
    pub(crate) fn saved(&self) -> Option<SavedPetitions> {
        let number = |district: usize| district as u32 + 1;
        let remembered = self.remembered.iter().map(|it| SavedMemory {
            district: number(it.district),
            about: it.about,
            tick: it.tick,
            ending: it.ending,
        });
        let saved = SavedPetitions {
            open: self.open.map(|it| SavedPetition {
                district: number(it.district),
                about: it.about,
                signed: it.signed,
                target: it.target,
                until: it.until,
                is_promised: it.is_promised,
            }),
            remembered: remembered.collect(),
        };
        (*self != Self::default()).then_some(saved)
    }

    /// The one that waits for an answer or for what was promised.
    pub fn open(&self) -> Option<Petition> {
        self.open
    }

    /// How petitions since the last election ended, oldest first.
    pub fn remembered(&self) -> &[Memory] {
        &self.remembered
    }

    /// The share of the voters of a district whom petitions won or lost.
    pub(crate) fn swing_in(&self, district: usize) -> f64 {
        let here = self.remembered.iter().filter(|it| it.district == district);
        let sum = here.fold(0.0, |sum, it| sum + swing(it.ending));
        sum.clamp(-MOST_SWING, MOST_SWING)
    }

    /// The same city if the open petition ended like this.
    pub(crate) fn after(&self, ending: Ending, tick: u64) -> Self {
        let mut after = self.clone();
        after.end(ending, tick);
        after
    }

    fn end(&mut self, ending: Ending, tick: u64) {
        if let Some(petition) = self.open.take() {
            self.remembered.push(Memory {
                district: petition.district,
                about: petition.about,
                tick,
                ending,
            });
        }
    }

    /// The open petition, if the mayor did not answer it yet.
    fn unanswered(&self) -> Result<Petition, NothingToAnswer> {
        let open = self.open.filter(|it| !it.is_promised);
        open.ok_or(NothingToAnswer)
    }

    pub(crate) fn promise(&mut self, tick: u64) -> Result<Petition, NothingToAnswer> {
        let promised = Petition {
            until: (tick + PROMISE_TICKS).next_multiple_of(TICKS_PER_MONTH),
            is_promised: true,
            ..self.unanswered()?
        };
        self.open = Some(promised);
        Ok(promised)
    }

    pub(crate) fn decline(&mut self, tick: u64) -> Result<Petition, NothingToAnswer> {
        let declined = self.unanswered()?;
        self.end(Ending::Declined, tick);
        Ok(declined)
    }

    /// After an election.
    pub(crate) fn forget(&mut self) {
        self.remembered.clear();
    }

    /// Whether a review at the end of this month asks what residents think.
    pub(crate) fn wants_opinion(&self, tick: u64) -> bool {
        self.open.is_some() || tick.is_multiple_of(TICKS_PER_PETITION)
    }

    /// Each month, with what the districts where adults live think.
    pub(crate) fn review(&mut self, tick: u64, districts: &[(usize, Opinion)]) {
        let Some(open) = self.open else {
            if tick.is_multiple_of(TICKS_PER_PETITION) {
                self.open = self.next(tick, districts);
            }
            return;
        };
        let here = districts.iter().find(|it| it.0 == open.district);
        let Some((_, opinion)) = here else {
            // Nobody is left who asked, or who would remember.
            self.open = None;
            return;
        };
        if open.is_promised && opinion.of(open.about).satisfaction >= open.target {
            self.end(Ending::Kept, tick);
        } else if tick >= open.until {
            let ending = if open.is_promised {
                Ending::Broken
            } else {
                Ending::Ignored
            };
            self.end(ending, tick);
        }
    }

    /// The petition for what bothers residents of one district most.
    fn next(&self, tick: u64, districts: &[(usize, Opinion)]) -> Option<Petition> {
        let wishes = districts.iter().filter_map(|(district, opinion)| {
            let before = self.remembered.iter().filter(|it| it.district == *district);
            let is_settled = |about| before.clone().any(|it| it.about == about);
            let (about, loss) = wish(opinion, is_settled)?;
            let petition = Petition {
                district: *district,
                about,
                signed: signed(opinion, about),
                target: target(opinion.of(about).satisfaction),
                until: tick + ANSWER_TICKS,
                is_promised: false,
            };
            Some((petition, loss))
        });
        let most = wishes.reduce(|most, it| if it.1 > most.1 { it } else { most });
        most.map(|it| it.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError};
    use crate::opinion::Judgment;
    use crate::parks::ParkKind;

    fn opinion(adults: f64, known: &[(Concern, f64, f64)]) -> Opinion {
        let mut judgments = [Judgment::default(); 10];
        for &(concern, importance, satisfaction) in known {
            judgments[concern as usize] = Judgment {
                importance,
                satisfaction,
            };
        }
        Opinion {
            adults,
            approval: 0.5,
            votes_for: 0.0,
            votes_against: 0.0,
            judgments,
        }
    }

    /// Two districts: one lacks parks and jobs, and a larger one lacks a little safety.
    fn districts() -> [(usize, Opinion); 2] {
        let small = [
            (Concern::Work, 0.5, 0.0),
            (Concern::Parks, 0.3, 0.1),
            (Concern::Waste, 0.1, 0.0),
            (Concern::Safety, 0.1, 0.9),
        ];
        let large = [(Concern::Safety, 0.2, 0.32), (Concern::Parks, 0.3, 0.41)];
        [(0, opinion(100.0, &small)), (3, opinion(110.0, &large))]
    }

    fn asked() -> Petitions {
        let mut petitions = Petitions::default();
        petitions.review(200, &districts());
        petitions
    }

    #[test]
    fn residents_ask_for_what_bothers_them_most_and_the_city_can_change() {
        let mut petitions = Petitions::default();
        assert!(!petitions.wants_opinion(150) && petitions.wants_opinion(200));
        petitions.review(150, &districts());
        assert_eq!(petitions.open(), None, "not every month");
        let petition = asked().open().unwrap();
        let expected = Petition {
            district: 0,
            about: Concern::Parks,
            signed: 45,
            target: 0.5,
            until: 300,
            is_promised: false,
        };
        assert_eq!(petition, expected);
        let content = [(1, opinion(1e4, &[(Concern::Parks, 1.0, 0.4)]))];
        petitions.review(200, &content);
        assert_eq!(petitions.open(), None);
        let few = [(1, opinion(8.0, &[(Concern::Parks, 1.0, 0.0)]))];
        petitions.review(200, &few);
        assert_eq!(petitions.open(), None);
    }

    #[test]
    fn they_ask_for_clearly_more_than_they_have() {
        assert_eq!([0.0, 0.3, 0.31, 0.39].map(target), [0.5, 0.5, 0.55, 0.6]);
    }

    #[test]
    fn a_promise_is_kept_once_residents_are_satisfied_enough() {
        let mut petitions = asked();
        let promised = petitions.promise(260).unwrap();
        assert!(promised.is_promised);
        assert_eq!(promised.until, 700, "the end of a month");
        assert_eq!(petitions.promise(261), Err(NothingToAnswer));
        assert_eq!(petitions.decline(261), Err(NothingToAnswer));
        petitions.review(300, &districts());
        assert_eq!(petitions.open(), Some(promised), "there is time left");
        let with = |satisfaction| [(0, opinion(100.0, &[(Concern::Parks, 0.3, satisfaction)]))];
        petitions.review(350, &with(0.49));
        assert_eq!(petitions.open(), Some(promised));
        petitions.review(400, &with(0.5));
        assert_eq!(petitions.open(), None);
        let memory = petitions.remembered()[0];
        assert_eq!((memory.tick, memory.ending), (400, Ending::Kept));
        assert_eq!(petitions.swing_in(0), swing(Ending::Kept));
        assert_eq!(petitions.swing_in(3), 0.0, "only those who asked");
    }

    #[test]
    fn a_broken_promise_costs_more_than_saying_no() {
        let mut petitions = asked();
        petitions.promise(200).unwrap();
        petitions.review(550, &districts());
        assert!(petitions.open().is_some());
        petitions.review(600, &districts());
        assert_eq!(petitions.remembered()[0].ending, Ending::Broken);

        let mut declined = asked();
        declined.decline(210).unwrap();
        assert_eq!(declined.open(), None);
        assert_eq!(declined.remembered()[0].ending, Ending::Declined);
        let mut ignored = asked();
        ignored.review(250, &districts());
        assert!(ignored.open().is_some());
        ignored.review(300, &districts());
        assert_eq!(ignored.remembered()[0].ending, Ending::Ignored);
        let [broken, ignored, declined] = [petitions, ignored, declined].map(|it| it.swing_in(0));
        assert!(broken < ignored && ignored < declined && declined < 0.0);
    }

    #[test]
    fn petitions_do_not_decide_an_election_alone() {
        let memory = Memory {
            district: 0,
            about: Concern::Parks,
            tick: 0,
            ending: Ending::Broken,
        };
        let petitions = Petitions {
            open: None,
            remembered: vec![memory; 3],
        };
        assert_eq!(petitions.swing_in(0), -MOST_SWING);
    }

    #[test]
    fn nobody_asks_for_the_same_twice_before_an_election() {
        let mut petitions = asked();
        petitions.decline(200).unwrap();
        petitions.review(400, &districts());
        let second = petitions.open().unwrap();
        assert_eq!((second.district, second.about), (3, Concern::Safety));
        petitions.decline(400).unwrap();
        petitions.review(600, &districts());
        let third = petitions.open().unwrap();
        assert_eq!((third.district, third.about), (0, Concern::Waste));
        petitions.decline(600).unwrap();
        petitions.review(800, &districts());
        assert_eq!(petitions.open(), None);
        petitions.forget();
        assert_eq!(petitions.swing_in(0), 0.0);
        petitions.review(1400, &districts());
        assert_eq!(petitions.open().unwrap().about, Concern::Parks);
    }

    #[test]
    fn a_petition_ends_if_nobody_who_asked_is_left() {
        let mut petitions = asked();
        petitions.promise(200).unwrap();
        petitions.review(250, &districts()[1..]);
        assert_eq!(petitions, Petitions::default());
    }

    fn living_until(tick: u64) -> City {
        let mut city = City::living().ok().unwrap();
        run(&mut city, tick);
        city
    }

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn votes(city: &City) -> [f64; 2] {
        let opinion = city.public_opinion().city.unwrap();
        [opinion.votes_for, opinion.votes_against]
    }

    #[test]
    fn a_city_gets_petitions_and_votes_by_how_they_ended() {
        let mut city = living_until(200);
        let petition = city.petitions().open().unwrap();
        let before = city.public_opinion().city.unwrap();
        let kept = city.votes_after(Ending::Kept).unwrap();
        let declined = city.votes_after(Ending::Declined).unwrap();
        let broken = city.votes_after(Ending::Broken).unwrap();
        assert!(kept.votes_for > before.votes_for);
        assert!(declined.votes_for < before.votes_for);
        assert!(broken.votes_for < declined.votes_for);
        assert_eq!(kept.approval, before.approval, "votes, not minds");

        assert_eq!(city.decline_petition().unwrap(), petition);
        assert_eq!(votes(&city), [declined.votes_for, declined.votes_against]);
        assert_eq!(city.votes_after(Ending::Kept), None);
        assert_eq!(city.decline_petition(), Err(NothingToAnswer));
        run(&mut city, TICKS_PER_TERM);
        let result = city.elections().results()[0];
        let remembered = city.petitions().remembered();
        assert!(remembered.iter().all(|it| it.tick == TICKS_PER_TERM));
        let forgotten = city.public_opinion().city.unwrap();
        assert!(result.votes_for < round(forgotten.votes_for) as u64);
    }

    #[test]
    fn a_mayor_can_keep_a_promise() {
        let mut city = living_until(200);
        let petition = city.promise_petition().unwrap();
        assert_eq!((petition.district, petition.about), (0, Concern::Parks));
        let homes = city.public_opinion().homes;
        let width = city.world.terrain().grid.width;
        let near = |cell: &usize| {
            let far = |home: usize| {
                (home % width).abs_diff(cell % width) + (home / width).abs_diff(cell / width)
            };
            homes.iter().map(|it| far(it.0)).sum::<usize>()
        };
        let mut cells: Vec<_> = (0..city.world.terrain().grid.len()).collect();
        cells.sort_by_key(near);
        let mut built = 0;
        for cell in cells {
            let at = ((cell % width) as f64, (cell / width) as f64);
            let result = city.place_park(ParkKind::Playground, at.0, at.1);
            built += usize::from(result.is_ok());
            if built == 6 {
                break;
            }
        }
        run(&mut city, 250);
        let ending = city.petitions().remembered()[0].ending;
        assert_eq!(ending, Ending::Kept);
    }

    fn saved(city: &City) -> serde_json::Value {
        serde_json::to_value(city.saved()).unwrap()
    }

    fn load(saved: &serde_json::Value) -> Result<City, CityError> {
        City::load(saved.to_string().as_bytes())
    }

    #[test]
    fn petitions_go_on_after_loading() {
        assert!(saved(&living_until(150)).get("petitions").is_none());
        let mut city = living_until(200);
        city.decline_petition().unwrap();
        run(&mut city, 400);
        city.promise_petition().unwrap();
        let mut again = load(&saved(&city)).ok().unwrap();
        assert_eq!(again.petitions(), city.petitions());
        assert_eq!(again.petitions().remembered().len(), 1);
        run(&mut city, 1300);
        run(&mut again, 1300);
        assert_eq!(saved(&again), saved(&city));
    }

    #[test]
    fn a_save_with_impossible_petitions_is_refused() {
        let mut city = living_until(200);
        city.decline_petition().unwrap();
        run(&mut city, 400);
        let good = saved(&city);
        assert!(load(&good).is_ok());
        let changes = [
            ("/petitions/open/district", 0.into()),
            ("/petitions/open/district", 999.into()),
            ("/petitions/open/about", "work".into()),
            ("/petitions/open/signed", 0.into()),
            ("/petitions/open/target", 0.4.into()),
            ("/petitions/open/target", 1.1.into()),
            ("/petitions/open/until", 400.into()),
            ("/petitions/open/until", 449.into()),
            ("/petitions/open/until", 550.into()),
            ("/petitions/remembered/0/district", 999.into()),
            ("/petitions/remembered/0/about", "homes".into()),
            ("/petitions/remembered/0/tick", 401.into()),
        ];
        for (path, value) in changes {
            let mut bad = good.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert_eq!(
                load(&bad).err(),
                Some(CityError::Damaged("petitions")),
                "{path}"
            );
        }
        let mut bad = good.clone();
        let memories = bad.pointer_mut("/petitions/remembered").unwrap();
        let memory = memories[0].clone();
        *memories = vec![memory; 9].into();
        assert_eq!(
            load(&bad).err(),
            Some(CityError::Damaged("petitions")),
            "too many"
        );
        run(&mut city, 1250);
        let mut old = saved(&city);
        old["petitions"] = good["petitions"].clone();
        assert_eq!(
            load(&old).err(),
            Some(CityError::Damaged("petitions")),
            "forgotten"
        );
    }
}
