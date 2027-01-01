//! Parking in the city.

use prism_domain::buildings::LotBuildingStatus;
use prism_domain::parking::{CurbRule, SavedParking};

use super::City;
use crate::parking::{CurbRefusal, Destination, Ended, InvalidMeterRate, Parking};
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
    pub(super) fn do_set_meter_rate(&mut self, rate: f64) -> Result<(), InvalidMeterRate> {
        self.parking.set_meter_rate(rate)?;
        self.survey_parking();
        Ok(())
    }

    /// Sets the rule for the kerb along the road on a cell, or goes back to that of the
    /// buildings.
    pub(super) fn do_set_curb_rule(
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
        let in_use: Vec<_> = in_use.map(|(&cell, it)| (cell, it.definition)).collect();
        let destinations = self.cores.each(&in_use, |&(cell, definition)| {
            let mut curbs = grid.sides(cell).filter(has_curb);
            Destination {
                cell,
                definition,
                curbs: std::array::from_fn(|_| curbs.next()),
            }
        });
        self.parking.survey(&self.cores, &destinations, width);
    }

    fn width(&self) -> usize {
        self.world.terrain().grid.width
    }
}
