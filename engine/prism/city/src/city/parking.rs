//! Parking in the city, from `SimulationCoreBase.ts`.

use prism_domain::buildings::LotBuildingStatus;
use prism_domain::parking::{CurbRule, SavedParking};

use super::City;
use crate::parking::{CurbRefusal, Destination, Ended, InvalidMeterRate, Parking, Supply};
use crate::roads::RoadKind;

impl City {
    /// Moves the clock to a tick, then lets cars park and leave. Goes before anyone
    /// travels.
    pub fn advance_parking(&mut self, tick: u64) {
        self.tick = tick;
        let ended = self.traffic.outcomes().map(|outcome| Ended {
            trip: &outcome.trip,
            dwell_ticks: outcome.success.then(|| outcome.purpose.parking_ticks()),
        });
        let on_road = || self.traffic.trips().map(|trip| trip.id.as_str()).collect();
        self.parking.advance(tick, ended, on_road);
        if Parking::is_survey_due(tick) {
            self.survey_parking();
        }
    }

    pub fn meter_rate(&self) -> f64 {
        self.parking.meter_rate()
    }

    /// Multiplies what all parking costs, from 0 to 4.
    pub fn set_meter_rate(&mut self, rate: f64) -> Result<(), InvalidMeterRate> {
        self.parking.set_meter_rate(rate)?;
        self.survey_parking();
        Ok(())
    }

    /// Sets the rule for the kerb along the road on a cell, or goes back to that of the
    /// buildings.
    pub fn set_curb_rule(
        &mut self,
        cell: usize,
        rule: Option<CurbRule>,
    ) -> Result<(), CurbRefusal> {
        let width = self.width();
        let roads = self.roads.cells();
        self.parking.set_curb_rule(roads, cell, width, rule)?;
        self.survey_parking();
        Ok(())
    }

    /// See `Parking::supply`.
    pub fn parking(&self) -> &Parking {
        &self.parking
    }

    pub fn parking_supply(&self, cell: usize) -> Option<Supply> {
        self.parking.supply(cell, self.width())
    }

    /// See `Parking::reserve`.
    pub fn reserve_parking(&mut self, cell: usize, trip: &str) -> bool {
        let width = self.width();
        self.parking.reserve(cell, width, trip)
    }

    /// As a save has it.
    pub fn saved_parking(&self) -> SavedParking {
        self.parking.saved(self.width())
    }

    fn survey_parking(&mut self) {
        let width = self.width();
        let grid = &self.world.terrain().grid;
        let has_curb = |&cell: &usize| {
            let road = self.roads.cells()[cell];
            road.is_some_and(|kind| kind != RoadKind::Arterial)
        };
        let in_use = self.buildings.on_lots().iter();
        let in_use = in_use.filter(|(_, building)| building.status == LotBuildingStatus::Occupied);
        let destinations: Vec<_> = in_use
            .map(|(&cell, building)| Destination {
                cell,
                definition: building.definition,
                curbs: grid.sides(cell).filter(has_curb).collect(),
            })
            .collect();
        self.parking.survey(&destinations, width);
    }

    fn width(&self) -> usize {
        self.world.terrain().grid.width
    }
}
