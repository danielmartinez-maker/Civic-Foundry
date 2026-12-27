//! Asks everyone in the city what they think. Nothing here changes it.

use std::collections::BTreeMap;

use super::City;
use super::air::in_air;
use crate::air::Air;
use crate::droughts::comfort;
use crate::homes::Home;
use crate::households::members;
use crate::opinion::{Ballot, Concern, PublicOpinion, Satisfaction, Tally, with_taxes, with_work};
use crate::opponents::Topics;
use crate::parks::ParkAccess;
use crate::petitions::Petitions;
use crate::press::Press;
use crate::protests::Protests;
use crate::referendums::Question;

impl City {
    /// What everyone thinks of the city as it is now.
    pub fn public_opinion(&self) -> PublicOpinion {
        self.opinion_with(self.topics(), &self.votes_swung())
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
        let places = &self.field_services.districts;
        let trust = self.rescue.swing(self.tick) + press.swing(self.tick)
            - self.oversight.distrust()
            - self.reversals.doubt(self.tick)
            - self.appeals.envy(self.tick)
            + self.promise_swing();
        let salience = press.salience(self.tick);
        let parks = self.park_access();
        let air = self.air();
        let annoyed = self.annoyed_districts();
        let mut homes: BTreeMap<usize, Tally> = BTreeMap::new();
        let mut people = 0.0;
        let mut last: Option<(Home, Satisfaction)> = None;
        for (home, kind, households) in self.households.groups() {
            let who = members(kind);
            let adults = households * (who.count() - who.children);
            people += households * who.count();
            // Groups in the same homes come one after another.
            let satisfaction = match last {
                Some((before, it)) if before == home => it,
                _ => self.satisfaction(home, &parks, &air),
            };
            last = Some((home, satisfaction));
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
        // Nobody knows how old they are, so they are like the others.
        let adult_share = if people > 0.0 {
            all.adults / people
        } else {
            1.0
        };
        let homeless_adults = self.residents.homeless() * adult_share;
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

    /// How satisfied those who live in some homes are.
    fn satisfaction(&self, home: Home, parks: &ParkAccess, air: &Air) -> Satisfaction {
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
        let harm = air.harm(cell);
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
        let taxes = with_taxes(self.taxes.rates().residential);
        set(
            Concern::Taxes,
            Some(taxes * self.water_charges.appeal() * self.sewage_charges.appeal()),
        );
        known
    }
}
