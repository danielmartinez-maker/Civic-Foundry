//! Asks everyone in the city what they think. Nothing here changes it.

use std::collections::BTreeMap;

use prism_domain::households::HouseholdKind;

use super::City;
use super::air::in_air;
use crate::droughts::comfort;
use crate::homes::Home;
use crate::opinion::{
    AreaOpinions, Ballot, Concern, PublicOpinion, Satisfaction, Tally, with_taxes, with_work,
};
use crate::opponents::Topics;
use crate::parks::ParkAccess;
use crate::petitions::Petitions;
use crate::press::Press;
use crate::protests::Protests;
use crate::referendums::Question;

/// How satisfied everyone is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Poll {
    /// Those of one kind in the same homes, how many of them are adults, and what they think.
    groups: Vec<(Home, HouseholdKind, f64, Satisfaction)>,
    people: f64,
}

impl City {
    /// What everyone thinks of the city as it is now.
    pub fn public_opinion(&self) -> PublicOpinion {
        self.opinion_with(self.topics(), &self.votes_swung())
    }

    /// The ordinary opinion plus separate reports for the player-drawn policy areas.
    /// Home tallies are reused; neither the district nor election boundaries change.
    pub fn public_opinion_with_areas(&self) -> (PublicOpinion, AreaOpinions) {
        if self.areas.list().is_empty() {
            return (self.public_opinion(), Vec::new());
        }
        let mut areas: BTreeMap<_, _> = self
            .areas
            .list()
            .keys()
            .map(|&number| (number, Tally::default()))
            .collect();
        let opinion = self.opinion_among_with_areas(
            Ballot::Mayor(self.topics()),
            &self.votes_swung(),
            &self.press,
            Some(&mut areas),
        );
        let reports = areas
            .into_iter()
            .map(|(number, tally)| (number, tally.opinion()))
            .collect();
        (opinion, reports)
    }

    /// What everyone would think, and vote, with a campaign about something.
    pub fn opinion_during(&self, campaign: Option<Concern>) -> PublicOpinion {
        let topics = Topics {
            mayor: campaign,
            ..self.topics()
        };
        self.opinion_with(topics, &self.votes_swung())
    }

    /// The same, if nobody stood against the mayor.
    pub fn opinion_without_opponent(&self) -> PublicOpinion {
        let topics = Topics {
            opponent: None,
            ..self.topics()
        };
        self.opinion_with(topics, &self.votes_swung())
    }

    /// What the campaigns before the next election are about now.
    pub(crate) fn topics(&self) -> Topics {
        let opponent = self.elections.opponent().filter(|it| !it.is_answered);
        Topics {
            mayor: self.elections.campaign().map(|it| it.topic),
            opponent: opponent.map(|it| it.topic),
        }
    }

    /// The same, but votes are for or against what the mayor asks.
    pub fn opinion_on(&self, question: Question) -> PublicOpinion {
        self.opinion_before(Ballot::Question(question), &self.votes_swung())
    }

    /// The same, if petitions and marches had won and lost these shares of the voters.
    pub(crate) fn opinion_with(&self, topics: Topics, swings: &[f64]) -> PublicOpinion {
        self.opinion_before(Ballot::Mayor(topics), swings)
    }

    /// The same, if these were the newspapers.
    pub(super) fn opinion_reading(&self, press: &Press) -> PublicOpinion {
        self.opinion_among(Ballot::Mayor(self.topics()), &self.votes_swung(), press)
    }

    /// The share of the voters whom petitions and marches won or lost, by district.
    pub(crate) fn swings(&self, petitions: &Petitions, protests: &Protests) -> Vec<f64> {
        let districts = 0..self.field_services.districts.names.len();
        let swing = |it| petitions.swing_in(it) + protests.swing_in(it);
        districts.map(swing).collect()
    }

    fn votes_swung(&self) -> Vec<f64> {
        self.swings(&self.petitions, &self.protests)
    }

    fn opinion_before(&self, ballot: Ballot, swings: &[f64]) -> PublicOpinion {
        self.opinion_among(ballot, swings, &self.press)
    }

    fn opinion_among(&self, ballot: Ballot, swings: &[f64], press: &Press) -> PublicOpinion {
        self.opinion_among_with_areas(ballot, swings, press, None)
    }

    fn opinion_among_with_areas(
        &self,
        ballot: Ballot,
        swings: &[f64],
        press: &Press,
        areas: Option<&mut BTreeMap<u32, Tally>>,
    ) -> PublicOpinion {
        let places = &self.field_services.districts;
        let trust = self.rescue.swing(self.tick) + press.swing(self.tick)
            - self.oversight.distrust()
            - self.reversals.doubt(self.tick)
            - self.appeals.envy(self.tick)
            + self.promise_swing();
        let salience = press.salience(self.tick);
        let annoyed = self.annoyed_districts();
        let mut homes: BTreeMap<usize, Tally> = BTreeMap::new();
        let asked;
        let poll = if let Some(known) = &self.poll {
            known
        } else {
            asked = self.ask_everyone();
            &asked
        };
        for &(home, kind, adults, satisfaction) in &poll.groups {
            let cell = home.address.cell;
            let tally = homes.entry(cell).or_insert_with(|| {
                let swing = places.by_cell[cell].map_or(0.0, |it| swings[it] - annoyed[it]);
                Tally::during(ballot, swing + trust, salience)
            });
            tally.add(adults, (home.band, kind), &satisfaction);
        }

        let mut all = Tally::default();
        let mut districts = vec![Tally::default(); places.names.len()];
        for (&cell, tally) in &homes {
            all.include(tally);
            if let Some(district) = places.by_cell[cell] {
                districts[district].include(tally);
            }
        }
        if let Some(areas) = areas {
            self.include_area_opinions(&homes, areas);
        }
        // Nobody knows how old they are, so they are like the others.
        let adult_share = if poll.people > 0.0 {
            all.adults / poll.people
        } else {
            1.0
        };
        let homeless_adults = self.households.homeless() * adult_share;
        if homeless_adults > 0.0 {
            let sheltered_adults = self.sheltered() * adult_share;
            all.add_homeless(homeless_adults, sheltered_adults);
        }
        let districts = districts.iter().enumerate();
        PublicOpinion {
            city: all.opinion(),
            homeless_adults,
            districts: districts
                .filter_map(|(at, tally)| Some((at, tally.opinion()?)))
                .collect(),
            homes: homes
                .iter()
                .filter_map(|(&cell, tally)| Some((cell, tally.opinion()?)))
                .collect(),
        }
    }

    fn include_area_opinions(
        &self,
        homes: &BTreeMap<usize, Tally>,
        areas: &mut BTreeMap<u32, Tally>,
    ) {
        for (&cell, tally) in homes {
            if let Some(number) = self.areas.at(cell)
                && let Some(area) = areas.get_mut(&number)
            {
                area.include(tally);
            }
        }
    }

    /// Asks how satisfied everyone is. Whom they would vote for depends on more.
    fn ask_everyone(&self) -> Poll {
        let parks = self.park_access();
        let mut poll = Poll::default();
        let homes: Vec<_> = self.households.housed().keys().copied().collect();
        let satisfied = self
            .cores
            .each(&homes, |&home| self.satisfaction(home, &parks));
        let mut homes = homes.iter().zip(satisfied).peekable();
        for group in self.households.groups() {
            let (home, who) = (group.home, group.people);
            poll.people += who.count();
            // Both are in the order of homes, and groups in the same one come one after another.
            while homes.next_if(|(it, _)| **it < home).is_some() {}
            let satisfaction = homes.peek().filter(|(it, _)| **it == home);
            let satisfaction = satisfaction.expect("people live there").1;
            let adults = who.count() - who.children;
            poll.groups.push((home, group.kind, adults, satisfaction));
        }
        poll
    }

    /// Many ask for opinions when a month ends. The answers count for all of them.
    pub(super) fn take_poll(&mut self) {
        self.poll = Some(self.ask_everyone());
    }

    pub(super) fn end_poll(&mut self) {
        self.poll = None;
    }

    /// How satisfied those who live in some homes are.
    fn satisfaction(&self, home: Home, parks: &ParkAccess) -> Satisfaction {
        let cell = home.address.cell;
        let mut known = [None; 10];
        let mut set = |concern: Concern, value| known[concern as usize] = value;
        let offer = self.market.offer(home.address, home.tenure);
        let quality = self.quality.get(&cell);
        let supplied = self.supply.buildings.get(&cell);

        set(Concern::Work, Some(with_work(self.employment_rate())));
        set(Concern::Homes, offer.map(|it| it.affordability(home.band)));
        let safety = quality.map(|it| (it.fire_safety + it.police_safety) / 2.0);
        set(Concern::Safety, safety);
        let harm = self.harm_at(cell);
        let health = quality.map(|it| in_air(it.healthcare_access, harm));
        set(Concern::Health, health);
        set(Concern::Schools, quality.map(|it| it.education_access));
        set(Concern::Waste, quality.map(|it| it.garbage_cleanliness));
        set(
            Concern::Supply,
            supplied.map(|it| f64::min(it.power, it.water * comfort(self.is_saving_water))),
        );
        set(Concern::Travel, Some(self.person_accessibility()));
        set(Concern::Parks, Some(parks.worth_at(self.streets(), cell)));
        let taxes = with_taxes(self.taxes.rates().residential * self.tax_factor(cell));
        let [water, sewage] = self.price_appeals();
        set(Concern::Taxes, Some(taxes * water * sewage));
        known
    }
}
