//! Visitors who come to the city, stay in its hotels and leave.

use prism_domain::buildings::LotBuildingStatus;
use prism_world::js_math::clamp01;

use super::{City, PlaceRefusal};
use crate::advertising::Audience;
use crate::heritage::SIGHTS_EACH;
use crate::homes::Address;
use crate::hotels::{
    self, HotelKind, Hotels, Interest, NoSuchTax, SIGHTS_PER_PARK, TaxForecast, Turnover,
};
use crate::parks::within;
use crate::planner::{Mover, Planner, Start};
use crate::seasons::season_at;
use crate::traffic::{Purpose, Trip};
use crate::zones::ZoneKind;

/// How many road cells visitors like to walk from their hotel.
const STROLL: usize = 12;
/// Visitors who share a car on the map.
const PARTY: u32 = 10;

/// Between a street beside a hotel and one that leaves the city, by their junctions.
struct Drive {
    door: usize,
    gate: usize,
}

impl City {
    #[cfg(test)]
    pub(crate) fn without_hotels(mut self) -> Self {
        self.hotels = crate::hotels::Hotels::default();
        self
    }

    pub fn hotels(&self) -> &Hotels {
        &self.hotels
    }

    /// Builds a hotel at these coordinates and pays for it.
    pub(super) fn do_place_hotel(
        &mut self,
        kind: HotelKind,
        x: f64,
        y: f64,
    ) -> Result<(), PlaceRefusal> {
        let cell = self.free_cell(x, y)?;
        let definition = kind.definition();
        self.treasury
            .try_debit(
                definition.construction_cost,
                format!("Build {}", definition.label),
            )
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.hotels.add(kind, cell);
        Ok(())
    }

    /// Sets what each guest of a hotel pays each round, in dollars.
    pub(super) fn do_set_room_tax(&mut self, dollars: u32) -> Result<(), NoSuchTax> {
        self.hotels.set_room_tax(dollars)
    }

    /// What such a tax would bring if the city stays as it is.
    pub fn forecast_room_tax(&self, dollars: u32) -> TaxForecast {
        let interest = Interest {
            room_tax: dollars,
            ..self.interest()
        };
        hotels::forecast(interest.visitors(), self.hotels.capacity(), dollars)
    }

    /// What brings visitors to the city now.
    pub fn interest(&self) -> Interest {
        Interest {
            shops: self.open_shops().count(),
            parks: self.parks.list().count(),
            residents: self.population(),
            festival: self.festivals.sights(&self.parks, self.tick),
            matches: self.stadium.as_ref().map_or(0.0, |it| it.sights(self.tick)),
            heritage: self.heritage.sights(),
            culture: self.culture_sights(),
            trades: self.specialties.sights(),
            comfort: clamp01(
                self.supplied_to(|kind| kind.zone == ZoneKind::Commercial)
                    .least(),
            ) * clamp01(self.person_accessibility()),
            room_tax: self.hotels.room_tax(),
            woods: self.woods().appeal(),
            advertised: self.advertised(self.advertising.heard_by(Audience::Visitors)),
            season: self.visitor_season_factor(season_at(self.tick), self.winter_market),
        }
    }

    pub(super) fn open_shops(&self) -> impl Iterator<Item = usize> {
        let buildings = self.buildings.on_lots().iter();
        let shops = buildings.filter(|(_, it)| {
            it.status == LotBuildingStatus::Occupied && it.definition.zone == ZoneKind::Commercial
        });
        shops.map(|(&cell, _)| cell)
    }

    /// How many shops, parks and protected buildings people who stay in a cell can walk to, where a park counts
    /// as much as it does for all visitors.
    pub fn sights_near(&self, cell: usize) -> f64 {
        let streets = self.streets();
        let near = within(streets, cell, STROLL);
        let is_near = |cell: &usize| {
            let doors = streets.doors(*cell);
            doors.iter().any(|it| near.binary_search(it).is_ok())
        };
        let parks = self.parks.list().map(|(cell, _)| cell);
        let parks = parks.filter(is_near).count() as f64;
        let old = self.heritage.list().map(|(cell, _)| cell);
        let old = old.filter(is_near).count() as f64;
        self.open_shops().filter(is_near).count() as f64
            + SIGHTS_PER_PARK * parks
            + SIGHTS_EACH * old
    }

    /// Whether visitors can drive from outside the city to a cell beside a street.
    pub fn can_be_reached(&self, cell: usize) -> bool {
        self.gateway_near(cell, &self.car_costs()).is_some()
    }

    /// The drive between a cell and the nearest place where streets leave the city.
    fn gateway_near(&self, cell: usize, costs: &[f64]) -> Option<Drive> {
        let network = &self.network;
        let width = self.world.terrain().grid.width;
        let gates = self.economy.gateways();
        let gates: Vec<_> = gates
            .filter_map(|(place, _)| network.junction_at(place.cell(width)))
            .collect();
        let ends = network.ends(gates.iter().copied());
        let cost = |way: usize| costs[way];
        let mut best: Option<(f64, Drive)> = None;
        for door in self.streets().doors(cell) {
            let reach = network.reach(door, &ends, cost);
            let times = network.exact_costs(&reach, cost);
            for &gate in &gates {
                let Some(time) = times[gate].filter(|it| it.is_finite()) else {
                    continue;
                };
                if best.as_ref().is_none_or(|(least, _)| time < *least) {
                    best = Some((time, Drive { door, gate }));
                }
            }
        }
        best.map(|(_, drive)| drive)
    }

    /// Lets some of the guests of hotels leave and others come. Those who come want to stay
    /// where there is most to see within a walk.
    pub(super) fn host_visitors(&mut self, tick: u64) {
        let cells: Vec<_> = self.hotels.list().map(|(cell, _)| cell).collect();
        if cells.is_empty() {
            return;
        }
        let costs = self.car_costs();
        let mut wanting = self.interest().visitors();
        let hotels = cells.into_iter().map(|cell| (self.sights_near(cell), cell));
        let mut hotels: Vec<_> = hotels.collect();
        hotels.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut drives = Vec::new();
        for (_, cell) in hotels {
            let drive = self.gateway_near(cell, &costs);
            let coming = if drive.is_some() { wanting } else { 0 };
            let Turnover { came, left } = self.hotels.turn_over(cell, coming);
            wanting -= came;
            if let Some(Drive { door, gate }) = drive {
                drives.push((cell, [door, gate], left, false));
                drives.push((cell, [gate, door], came, true));
            }
        }
        self.drive_visitors(tick, &drives);
    }

    /// Sends cars with visitors between hotels and places where streets leave the city.
    fn drive_visitors(&mut self, tick: u64, drives: &[(usize, [usize; 2], u32, bool)]) {
        let width = self.world.terrain().grid.width;
        let effects = self.obstructions.effects(&self.network, tick);
        let others = self.other_loads();
        let deterrents = self.car_deterrents();
        let network = &self.network;
        let levels = self.levels();
        let planner = Planner::new(network, &self.junctions, &effects, others, tick, &levels);
        let mut planner = planner.with_tolls(&deterrents);
        self.traffic.forecast(&mut planner, network);
        for &(hotel, [from, to], people, is_coming) in drives {
            if from == to {
                continue;
            }
            let gate = network.junctions()[if is_coming { from } else { to }].cell;
            let [hotel_name, gate_name] =
                [hotel, gate].map(|cell| Address::new(cell, width).building_id());
            let way = if is_coming { "to" } else { "from" };
            for (car, first) in (0..people).step_by(PARTY as usize).enumerate() {
                let weight = f64::from(u32::min(PARTY, people - first));
                let start = Start::Junction(from);
                let mover = Mover::car(weight);
                let Some(route) = planner.best_way(start, to, mover) else {
                    break;
                };
                let plan = planner.follow(start, &route, mover);
                planner.add(&plan, weight);
                let (origin, destination) = if is_coming {
                    (gate_name.clone(), hotel_name.clone())
                } else {
                    (hotel_name.clone(), gate_name.clone())
                };
                let trip = Trip {
                    id: format!("visit:{tick}:{way}:{hotel}:{car}"),
                    purpose: Purpose::Shopping,
                    weight,
                    origin,
                    destination,
                };
                // Without names left for cars, the visitors come all the same.
                let _ = self.traffic.submit(network, trip, &route, tick);
            }
        }
    }
}
