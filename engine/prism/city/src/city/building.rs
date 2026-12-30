//! How developers build in a city.

use std::mem;

use prism_domain::buildings::LotBuildingStatus;
use prism_domain::cadastre::id_order::id_key;
use prism_domain::error::P2AError;
use prism_domain::property::Terms;
use serde::Serialize;

use super::City;
use super::libraries::Leisure;
use crate::budget::interest_rate;
use crate::building_types::Definition;
use crate::buildings::LotBuilding;
use crate::developers::{Award, Bid, Developers, MAX_LEVERAGE, Opportunity};
use crate::homes::{Address, Band};
use crate::land_prices::LandPrices;
use crate::lots::{Lot, lot_id};
use crate::massing::Drafts;
use crate::projects::{Plot, Project};
use crate::property::construction::{Refusal, Request};
use crate::property::displacement::{Block, Eviction};
use crate::property::permits::{Procedure, Stage};
use crate::redevelopment::{self, Home, HousingStock, Redevelopment};
use crate::residents::{Affordability, Moves};
use crate::zones::Zoning;

/// Nobody builds in a zone that is less wanted than this.
const LEAST_DEMAND: f64 = 0.05;

/// How the last auction went.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Auction {
    /// `None` until there was one since the city was loaded.
    #[serde(skip)]
    pub tick: Option<u64>,
    /// Also those that nobody would build.
    pub opportunities: Vec<Opportunity>,
    /// The best first.
    pub bids: Vec<Bid>,
    pub awards: Vec<Award>,
    /// What became of each award.
    pub decisions: Vec<Decision>,
}

/// How far an award came.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "stage", content = "reason", rename_all = "kebab-case")]
pub enum Decision {
    /// People live there who cannot leave.
    Displacement(Block),
    /// The permit is not decided yet.
    Permit(Stage),
    Financing(Refusal),
    /// It is being built.
    Cleared,
}

impl City {
    pub fn developers(&self) -> &Developers {
        &self.developers
    }

    pub fn auction(&self) -> &Auction {
        &self.auction
    }

    /// Lets developers compete for places to build, and starts the projects of those who
    /// have a permit and a loan.
    pub fn build(&mut self, tick: u64, person_accessibility: f64) -> Result<(), P2AError> {
        self.tick = tick;
        self.price_homes(person_accessibility);
        self.settle_residents(Moves::IfNeeded);
        let mut drafts = mem::take(&mut self.drafts);
        let opportunities = self.vacant_places(person_accessibility, &mut drafts);
        self.drafts = drafts;
        let mut opportunities = opportunities?;
        self.review_homes(person_accessibility);
        let replaced = mem::take(&mut self.outlook.redevelopment.projects).into_iter();
        opportunities.extend(replaced.map(|(cell, place, project)| Opportunity {
            cell,
            place,
            candidate_id: None,
            project,
        }));
        let rate = interest_rate(&self.conditions.settlement);
        let (bids, awards) = self.developers.compete(tick, &opportunities, rate);

        self.property.permits.expire(tick as i64);
        let mut decisions = Vec::with_capacity(awards.len());
        let mut admitted = Vec::new();
        for award in &awards {
            let project = &opportunities[award.bid.opportunity].project;
            decisions.push(match self.admit(award, project, rate) {
                Ok(terms) => {
                    admitted.push((award, terms));
                    Decision::Cleared
                }
                Err(refusal) => {
                    self.developers.give_up(award);
                    let live = self.developers.awards();
                    self.property.permits.keep_awards(&live);
                    refusal
                }
            });
        }
        for (award, terms) in &admitted {
            self.start_project(award, terms, person_accessibility);
        }
        if !admitted.is_empty() {
            self.price_homes(person_accessibility);
            self.residents.recount(&self.households, &self.market);
            self.review_homes(person_accessibility);
        }
        self.auction = Auction {
            tick: Some(tick),
            opportunities,
            bids,
            awards,
            decisions,
        };
        Ok(())
    }

    /// Finds a permit and a loan for an award, and pays those who have to leave for it.
    fn admit(&mut self, award: &Award, project: &Project, rate: f64) -> Result<Terms, Decision> {
        let tick = self.tick as i64;
        let leaving = self.leaving(award);
        let property = &mut self.property;
        if let Some(situation) = &leaving
            && let Some(block) = property.displacements.block(situation)
        {
            return Err(Decision::Displacement(block));
        }
        let (place, kind) = (&award.place, award.definition);
        let procedure = Procedure {
            has_hearing: self.hearings.are_held(),
            has_deadline: self.deadlines.are_set(),
            is_dense: self.plots.lot_at(award.cell).is_some_and(|it| it.is_dense),
        };
        let known = property.permits.filed();
        let permits = &mut property.permits;
        let stage = permits.stage(place, kind, tick, &self.policy, procedure);
        if property.permits.filed() > known {
            if procedure.has_hearing {
                self.hearings.charge();
            }
            if procedure.has_deadline {
                self.deadlines.charge();
            }
        }
        if stage != Stage::Financing {
            return Err(Decision::Permit(stage));
        }
        let developer = self.developers.winner(award);
        let loan = property.construction.finance(&Request {
            tick,
            award,
            project,
            interest_rate: rate,
            leverage: f64::min(developer.max_leverage, MAX_LEVERAGE),
            capital: developer.available_capital,
        });
        let terms = loan.map_err(|refusal| {
            property.permits.note_failed_loan();
            Decision::Financing(refusal)
        })?;
        property.permits.start(place, kind, &award.award_id, tick);
        if let Some(situation) = leaving {
            let address = Address::new(award.cell, self.world.terrain().grid.width);
            let (rent, worth) = self.market.prices_at(address).unwrap_or_default();
            let asking = property.home_market.asking_price(address, worth);
            let eviction = Eviction {
                address,
                award_id: &award.award_id,
                developer_id: &award.developer_id,
                renters: situation.renters,
                owners: situation.owners,
                rent,
                price: asking.unwrap_or(worth),
            };
            property.displacements.settle(
                &eviction,
                tick,
                &mut property.ledger,
                &mut property.mortgages,
            );
        }
        Ok(terms)
    }

    fn start_project(&mut self, award: &Award, terms: &Terms, person_accessibility: f64) {
        let cell = award.cell;
        let usual_end = self.tick + u64::from(award.definition.construction_ticks);
        let delay = terms.delay_ticks as u64;
        let completion_tick = usual_end + delay;
        if delay > 0 {
            // The loan is for a building of another size, which can take longer.
            let end = u64::max(self.tick + terms.schedule_ticks as u64, completion_tick);
            self.developers
                .delay(cell, end + terms.lease_up_ticks as u64);
        }
        self.residents.displace(&mut self.households, cell);
        let before = self.buildings.put(
            cell,
            LotBuilding {
                definition: award.definition,
                status: LotBuildingStatus::Construction,
                construction_started_tick: self.tick,
                completion_tick,
                terms: award.terms(),
            },
        );
        if before.is_some() {
            self.field_services
                .forget_building(cell, &mut self.junctions);
            self.economy.forget_building(cell, self.tick);
            self.rehome(person_accessibility);
        }
    }

    /// Finds homes for those whose building is gone.
    pub fn rehome(&mut self, person_accessibility: f64) {
        self.price_homes(person_accessibility);
        self.settle_residents(Moves::Forced);
    }

    /// Opens finished buildings, and lets developers have their money back.
    pub fn advance_projects(&mut self, tick: u64) {
        self.tick = tick;
        self.buildings.open(tick);
        let mut ended = self.developers.collect(tick);
        ended.sort_by_cached_key(|award| id_key(award));
        self.property
            .end_projects(&ended, false, &self.developers, tick as i64);
    }

    /// Makes what stands on parcels match the buildings on lots. Has to come at the end of
    /// each tick.
    pub fn settle_buildings(&mut self) {
        if self.buildings.is_unsettled() {
            let width = self.world.terrain().grid.width;
            self.buildings
                .settle(&self.parcels, &self.plots, width)
                .expect("the parcels are the same as before");
        }
    }

    /// Everything that could be built on the parcels without a building.
    fn vacant_places(
        &self,
        person_accessibility: f64,
        drafts: &mut Drafts,
    ) -> Result<Vec<Opportunity>, P2AError> {
        let prices = self.land_prices(person_accessibility);
        let leisure = self.leisure();
        let mut places = Vec::new();
        for &position in self.plots.in_order() {
            let parcel = &self.parcels.list_parcels()[position];
            let Some(zoning) = Zoning::of_parcels(&parcel.zoning_district_id) else {
                continue;
            };
            let zone = zoning.kind();
            let lots = self.plots.lots_of(position);
            let Some(lot) = lots.first().filter(|lot| lot.zone == zone) else {
                continue;
            };
            let demand = &self.conditions.demand;
            let is_wanted = zone.pick(demand) > LEAST_DEMAND
                || lot.has_homes() && demand.residential > LEAST_DEMAND;
            if !is_wanted || lots.iter().any(|lot| self.is_taken(lot.cell)) {
                continue;
            }
            let plot = self.plot(lot, &prices, person_accessibility, &leisure);
            let kinds = self
                .definitions
                .buildings()
                .iter()
                .filter(|kind| lot.takes(kind));
            let projects: Vec<_> = kinds.map(|kind| plot.on_lot(kind)).collect();
            let projects: Vec<_> = projects.iter().filter(|project| project.legal).collect();
            let typologies: Vec<_> = projects
                .iter()
                .map(|project| project.definition.typology)
                .collect();
            for candidate in drafts.of(position, &self.parcels, zoning, &typologies)? {
                let like = typologies
                    .iter()
                    .position(|typology| typology.id == candidate.typology_id)
                    .map(|position| projects[position]);
                places.extend(like.map(|like| Opportunity {
                    cell: lot.cell,
                    place: parcel.id.clone(),
                    project: plot.on_parcel(candidate, parcel.area_m2, like),
                    candidate_id: Some(candidate.id.clone()),
                }));
            }
        }
        Ok(places)
    }

    /// Whether something stands on a lot. Zones of old saves can lie under facilities.
    pub(super) fn is_taken(&self, cell: usize) -> bool {
        self.buildings.on_lots().contains_key(&cell)
            || self.utilities.is_at(cell)
            || self.services.at(cell).is_some()
            || self.transit.is_at(cell)
            || self.parks.at(cell).is_some()
            || self.hotels.at(cell).is_some()
            || self.has_stadium_at(cell)
            || self.has_college_at(cell)
            || self.libraries.at(cell).is_some()
            || self.shelters.at(cell).is_some()
            || self.funerals.at(cell).is_some()
    }

    pub(super) fn plot(
        &self,
        lot: &Lot,
        prices: &LandPrices,
        person_accessibility: f64,
        leisure: &Leisure,
    ) -> Plot<'_> {
        let conditions = self.lot_conditions(lot, person_accessibility, leisure);
        Plot {
            zone: lot.zone,
            conditions,
            prices: prices.at(lot.zone, &conditions),
            tax_rate: lot.zone.pick(self.taxes.rates()) * self.tax_factor(lot.cell),
            interest_rate: interest_rate(&self.conditions.settlement),
            policy: &self.policy,
            ground: self.world.preparation_multiplier_at(lot.cell),
            rent_outlook: self.rent_limit.outlook(),
            rejections: self.world.suitability(lot.cell).rejections,
        }
    }

    /// Which homes could make way for larger ones, at the prices of `price_homes`.
    pub fn redevelopment(&self, person_accessibility: f64) -> Redevelopment {
        let affordability = self.residents.affordability(&self.households, &self.market);
        let prices = self.land_prices(person_accessibility);
        self.redevelopment_at(&prices, &affordability, person_accessibility)
    }

    pub(super) fn redevelopment_at(
        &self,
        prices: &LandPrices,
        affordability: &Affordability,
        person_accessibility: f64,
    ) -> Redevelopment {
        let width = self.world.terrain().grid.width;
        let leisure = self.leisure();
        let in_use = affordability.by_building.iter();
        let homes = in_use.filter_map(|state| {
            let building = self.buildings.on_lots().get(&state.cell)?;
            let lot = self.plots.lot_at(state.cell)?;
            let plot = self.plot(lot, prices, person_accessibility, &leisure);
            let now = building.definition;
            let is_larger = |kind: &&Definition| lot.takes(kind) && kind.intensity > now.intensity;
            let options: Vec<Project> = self
                .definitions
                .buildings()
                .iter()
                .copied()
                .filter(is_larger)
                .map(|kind| plot.on_lot(kind))
                .collect();
            Some(Home {
                cell: state.cell,
                lot_id: lot_id(state.cell, width),
                definition: now,
                residents: state.assigned_residents,
                lower_income_residents: self
                    .households
                    .in_band(Address::new(state.cell, width), Band::Lower),
                affordability: state.affordability_score,
                has_stake: self.developers.has_stake(state.cell)
                    || self.public_homes.is_at(state.cell),
                is_protected: self.heritage.at(state.cell).is_some(),
                now: plot.on_lot(now),
                options,
            })
        });
        let homes: Vec<_> = homes.collect();

        let pairs = self.market.buildings();
        let offers = pairs.flat_map(|(rental, owned, _)| [owned, rental]);
        let spare: Vec<_> = offers
            .filter(|offer| offer.affordability(Band::Lower) > 0.0)
            .map(|offer| {
                let taken = self.households.residents_of(offer.address, offer.tenure);
                (offer.address.cell, f64::max(0.0, offer.capacity - taken))
            })
            .collect();
        redevelopment::plan(
            &homes,
            &HousingStock {
                population: self.population(),
                capacity: affordability.physical_capacity,
                affordable_capacity: affordability.effective_affordable_capacity,
                homeless: affordability.unplaced_residents,
            },
            self.policy.state(),
            |cell| {
                let elsewhere = spare.iter().filter(|(place, _)| *place != cell);
                elsewhere.fold(0.0, |sum, (_, room)| sum + room)
            },
        )
    }
}
