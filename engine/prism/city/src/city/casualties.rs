//! Whom disasters hurt in a city, and who gets help.

use std::collections::BTreeMap;

use prism_domain::compat::city_save::SavedCallStatus;

use super::City;
use crate::casualties::{
    Casualties, Disaster, fire_chance, flood_chance, quake_chance, storm_chance, strikes,
};
use crate::earthquakes::{Earthquake, losses};
use crate::emergencies::EmergencyKind;
use crate::floods::DEEP;

/// What became of the emergencies of a disaster.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Help {
    pub helped: usize,
    pub waiting: usize,
    /// Nobody came in time.
    pub missed: usize,
}

impl Help {
    pub fn all(&self) -> usize {
        self.helped + self.waiting + self.missed
    }
}

impl City {
    /// The last disaster that hurt people or started fires.
    pub fn casualties(&self) -> Option<&Casualties> {
        self.casualties.as_ref()
    }

    /// What became of emergencies. Those in buildings that are gone do not count.
    pub fn help_for(&self, names: &[String]) -> Help {
        let services = &self.field_services;
        let mut help = Help::default();
        for emergency in names.iter().filter_map(|it| services.emergencies().get(it)) {
            let call = services.calls().get(&emergency.call);
            if !emergency.is_over {
                help.waiting += 1;
            } else if call.is_some_and(|it| it.status == SavedCallStatus::Failed) {
                help.missed += 1;
            } else {
                help.helped += 1;
            }
        }
        help
    }

    /// Who lives or works in each building.
    fn people_by_cell(&self) -> BTreeMap<usize, f64> {
        let mut people: BTreeMap<_, _> = self.residents_by_cell().into_iter().collect();
        for firm in self.economy.firms().filter(|it| it.is_open()) {
            *people.entry(firm.cell).or_default() += f64::from(firm.filled_jobs);
        }
        people
    }

    /// Lets disasters hurt people and start fires in a round, before they damage
    /// buildings.
    pub(super) fn hurt_people(&mut self, tick: u64) {
        let quake = Earthquake::at(self.fate(), tick);
        let storm = self.storm();
        let flooded = self.flooded();
        if quake.is_none() && storm.is_none() && flooded.is_empty() {
            return;
        }
        self.settle_buildings();
        let people = self.people_by_cell();
        let seed = self.fate().seed;
        let risk = self.warnings().risk();
        let quake_risk = self.warnings().quake_risk();
        let mut struck = Vec::new();
        if let Some(quake) = quake {
            let standing = self.buildings.standing().iter();
            let lost: BTreeMap<_, _> = standing
                .filter_map(|it| {
                    let cell = self.cell_of(it)?;
                    let shaking = self.shaking_at(&quake, cell);
                    let [structure, ..] = losses(shaking, it.lifecycle.condition);
                    Some((cell, structure * self.flood_weakness(it)))
                })
                .collect();
            for site in self.sites() {
                let Some(&lost) = lost.get(&site.cell) else {
                    continue;
                };
                let people = people.get(&site.cell).copied().unwrap_or(0.0);
                let severity = 0.4 + lost / 50.0;
                let kinds = [
                    (
                        EmergencyKind::Medical,
                        "hurt",
                        quake_chance(lost, people) * quake_risk,
                    ),
                    (EmergencyKind::Fire, "fire", fire_chance(lost)),
                ];
                for (kind, what, chance) in kinds {
                    if strikes(seed, tick, what, site.cell, chance) {
                        struck.push((Disaster::Earthquake, kind, site.cell, severity));
                    }
                }
            }
        }
        for site in self.sites() {
            let people = people.get(&site.cell).copied().unwrap_or(0.0);
            let is_deep = flooded.get(&site.cell).is_some_and(|&it| it > DEEP);
            if is_deep && strikes(seed, tick, "water", site.cell, flood_chance(people) * risk) {
                struck.push((Disaster::Flood, EmergencyKind::Medical, site.cell, 0.7));
            }
            let chance = storm.map_or(0.0, |it| storm_chance(it.strength, people) * risk);
            if strikes(seed, tick, "wind", site.cell, chance) {
                struck.push((Disaster::Storm, EmergencyKind::Medical, site.cell, 0.5));
            }
        }
        for (cause, kind, cell, severity) in struck {
            self.strike(cause, kind, cell, severity, tick);
        }
    }

    /// Calls for help in a building, unless help is on the way for the same already.
    fn strike(
        &mut self,
        cause: Disaster,
        kind: EmergencyKind,
        cell: usize,
        severity: f64,
        tick: u64,
    ) {
        let Some(name) = self.field_services.report(kind, cell, severity, tick) else {
            return;
        };
        let known = self.casualties.take();
        let casualties = known.filter(|it| it.is_same(cause, tick));
        let casualties = self.casualties.insert(casualties.unwrap_or(Casualties {
            cause,
            since: tick,
            hurt: Vec::new(),
            fires: Vec::new(),
        }));
        if kind == EmergencyKind::Fire {
            casualties.fires.push(name);
        } else {
            casualties.hurt.push(name);
        }
    }

    /// Whether a disaster hurt many in the month that ends at a tick.
    pub(super) fn has_many_hurt(&self, tick: u64) -> bool {
        const MANY: usize = 3;
        const TICKS_PER_MONTH: u64 = 50;
        self.casualties
            .as_ref()
            .is_some_and(|it| it.since + TICKS_PER_MONTH > tick && it.hurt.len() >= MANY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::city::earthquakes::tests::before_quake as town;

    /// The living town in the tick of a strong earthquake, which did nothing yet.
    fn before_quake() -> City {
        let mut city = town();
        city.tick += 1;
        assert!(Earthquake::at(city.fate(), city.tick).is_some());
        city
    }

    fn json(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    #[test]
    fn an_earthquake_hurts_people_who_then_wait_for_help() {
        let mut city = before_quake();
        assert_eq!(city.casualties(), None);
        let tick = city.tick;
        city.hurt_people(tick);
        let casualties = city.casualties().unwrap().clone();
        assert_eq!(
            (casualties.cause, casualties.since),
            (Disaster::Earthquake, tick)
        );
        assert!(!casualties.hurt.is_empty());
        let help = city.help_for(&casualties.hurt);
        assert_eq!(
            (help.waiting, help.all()),
            (casualties.hurt.len(), casualties.hurt.len())
        );
        for name in &casualties.hurt {
            let emergency = city.field_services.emergencies().get(name).unwrap();
            assert_eq!(emergency.kind, EmergencyKind::Medical);
            let call = city.field_services.calls().get(&emergency.call);
            assert!(call.is_some());
        }
        // Nobody is counted twice.
        city.hurt_people(tick);
        assert_eq!(city.casualties().unwrap(), &casualties);
    }

    #[test]
    fn safer_buildings_protect_the_people_in_them() {
        let shaken = before_quake();
        let mut safer = before_quake();
        let standing = safer.buildings.standing().iter();
        for id in standing.map(|it| it.id.clone()).collect::<Vec<_>>() {
            safer.reconstruction.strengthen(&id, 0.0);
        }
        let count = |mut city: City| {
            let tick = city.tick;
            city.hurt_people(tick);
            city.casualties()
                .map_or(0, |it| it.hurt.len() + it.fires.len())
        };
        let (shaken, safer) = (count(shaken), count(safer));
        assert!(safer < shaken, "{safer} {shaken}");
    }

    #[test]
    fn quiet_times_hurt_nobody() {
        let mut city = City::living().ok().unwrap();
        let before = json(&city);
        assert!(!before.contains("casualties"));
        let tick = city.tick;
        city.hurt_people(tick);
        assert_eq!(json(&city), before);
    }

    #[test]
    fn a_loaded_city_knows_who_was_hurt() {
        let mut city = before_quake();
        let tick = city.tick;
        city.hurt_people(tick);
        let save = serde_json::to_value(city.saved()).unwrap();
        let load = |save: &serde_json::Value| City::load(save.to_string().as_bytes());
        let mut other = load(&save).ok().unwrap();
        assert_eq!(other.casualties(), city.casualties());
        for _ in 0..200 {
            city.step().unwrap();
            other.step().unwrap();
        }
        assert_eq!(json(&city), json(&other));

        let refused = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut save = save.clone();
            change(&mut save["casualties"]);
            load(&save).err()
        };
        assert_eq!(refused(&|_| ()), None);
        let wrong = Some(CityError::Damaged("casualties"));
        assert_eq!(refused(&|it| it["since"] = (tick + 1).into()), wrong);
        assert_eq!(
            refused(&|it| it["hurt"][0] = "incident:999999".into()),
            wrong
        );
        assert_eq!(refused(&|it| it["fires"] = it["hurt"].clone()), wrong);
        let twice = |it: &mut serde_json::Value| {
            let first = it["hurt"][0].clone();
            it["hurt"].as_array_mut().unwrap().push(first);
        };
        assert_eq!(refused(&twice), wrong);
    }

    #[test]
    fn those_in_buildings_that_are_gone_are_forgotten() {
        let mut city = before_quake();
        let tick = city.tick;
        city.hurt_people(tick);
        let first = city.casualties().unwrap().hurt[0].clone();
        let cell = city
            .field_services
            .emergencies()
            .get(&first)
            .unwrap()
            .building;
        let before = city
            .help_for(&city.casualties().unwrap().hurt.clone())
            .all();
        city.tear_down(cell).unwrap();
        assert!(
            city.help_for(&city.casualties().unwrap().hurt.clone())
                .all()
                < before
        );
        assert!(City::load(json(&city).as_bytes()).is_ok());
    }
}
