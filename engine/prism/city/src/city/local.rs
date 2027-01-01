//! How good services and supplies are at a place, and not in the whole city.

use std::collections::HashMap;

use prism_domain::compat::city_save::{ByZone, Quality, Supplied};

use super::City;
use crate::building_types::Definition;
use crate::economy::Locality;
use crate::nearness::BLOCK;
use crate::utilities::UtilityKind;
use crate::zones::ZoneKind;

/// What the buildings of a block of the map get on average.
#[derive(Clone, Copy, Debug, Default)]
struct Block {
    /// How good services are, for homes and factories, and for shops.
    services: [f64; 2],
    measured: f64,
    supplies: f64,
    supplied: f64,
}

/// What buildings got when that was last measured. Where none stands yet, a place is like its
/// block, and a block without buildings like the city.
#[derive(Clone, Debug)]
pub struct Around {
    /// By column and row of the block.
    blocks: HashMap<[usize; 2], Block>,
}

/// How good services are for the buildings of a zone.
fn quality_for(zone: ZoneKind, quality: &Quality) -> f64 {
    match zone {
        ZoneKind::Commercial => (quality.police_safety + quality.garbage_cleanliness) / 2.0,
        ZoneKind::Residential | ZoneKind::Industrial => quality.combined,
    }
}

impl City {
    fn block_of(&self, cell: usize) -> [usize; 2] {
        let width = self.world.terrain().grid.width;
        [cell % width / BLOCK, cell / width / BLOCK]
    }

    /// What all buildings get now.
    pub fn around(&self) -> Around {
        // Not in the order of what was measured, as that has none.
        let cells: Vec<_> = self.buildings.on_lots().keys().copied().collect();
        let row = |cell: usize| self.block_of(cell)[1];
        let rows: Vec<_> = cells.chunk_by(|&a, &b| row(a) == row(b)).collect();
        let blocks = |(): &mut (), at: usize| {
            let mut blocks: HashMap<_, Block> = HashMap::new();
            for &cell in rows[at] {
                let block = blocks.entry(self.block_of(cell)).or_default();
                if let Some(quality) = self.quality.get(&cell) {
                    block.services[0] += quality_for(ZoneKind::Residential, quality);
                    block.services[1] += quality_for(ZoneKind::Commercial, quality);
                    block.measured += 1.0;
                }
                if let Some(supplied) = self.supply.buildings.get(&cell) {
                    block.supplies += supplied.least();
                    block.supplied += 1.0;
                }
            }
            blocks
        };
        let blocks = self.cores.map(rows.len(), || (), blocks);
        let blocks = blocks.into_iter().flatten().collect();
        Around { blocks }
    }

    /// How good services are at a cell for the buildings of a zone, from 0 to 1.
    pub fn services_at(&self, cell: usize, zone: ZoneKind, around: &Around) -> f64 {
        if self.services.list().is_empty() {
            return self.service_quality(zone);
        }
        let is_built = self.buildings.on_lots().contains_key(&cell);
        if let Some(quality) = self.quality.get(&cell).filter(|_| is_built) {
            return quality_for(zone, quality);
        }
        let block = around.blocks.get(&self.block_of(cell));
        match block.filter(|it| it.measured > 0.0) {
            Some(block) => {
                block.services[usize::from(zone == ZoneKind::Commercial)] / block.measured
            }
            None => self.service_quality(zone),
        }
    }

    /// The share of the power and water that buildings at a cell need and get. Zero without a
    /// power station or a water plant.
    pub fn supplies_at(&self, cell: usize, around: &Around) -> f64 {
        let has = |kind| self.utilities.list().iter().any(|it| it.kind == kind);
        if !has(UtilityKind::Power) || !has(UtilityKind::Water) {
            return 0.0;
        }
        let is_built = self.buildings.on_lots().contains_key(&cell);
        if let Some(supplied) = self.supply.buildings.get(&cell).filter(|_| is_built) {
            return supplied.least();
        }
        let block = around.blocks.get(&self.block_of(cell));
        match block.filter(|it| it.supplied > 0.0) {
            Some(block) => block.supplies / block.supplied,
            None => self.supplied_to(|_| true).least(),
        }
    }

    /// The shares of power and water that buildings of some kinds get on average. As
    /// everywhere if there are none.
    pub(super) fn supplied_to(&self, counts: impl Fn(&Definition) -> bool) -> Supplied {
        let on_lots = self.buildings.on_lots().iter();
        let counted = on_lots.filter(|it| counts(it.1.definition));
        let known = counted.filter_map(|(cell, _)| self.supply.buildings.get(cell));
        let (mut power, mut water, mut count) = (0.0, 0.0, 0.0);
        for supplied in known {
            power += supplied.power;
            water += supplied.water;
            count += 1.0;
        }
        if count == 0.0 {
            return Supplied {
                power: self.supply.power.service_ratio,
                water: self.supply.water.service_ratio,
            };
        }
        Supplied {
            power: power / count,
            water: water / count,
        }
    }

    /// The same with the collection of waste, for the buildings of each zone.
    pub(super) fn supplies_by_zone(&self) -> ByZone {
        let waste = self.conditions.waste.service_ratio;
        let supplies = |zone| {
            let it = self.supplied_to(|kind| kind.zone == zone);
            (it.power + it.water + waste) / 3.0
        };
        ByZone {
            residential: supplies(ZoneKind::Residential),
            commercial: supplies(ZoneKind::Commercial),
            industrial: supplies(ZoneKind::Industrial),
        }
    }

    /// What firms find at each place where they could be. `everywhere` is how well people
    /// get around in the whole city.
    pub(super) fn localities(&self, everywhere: f64) -> HashMap<usize, Locality> {
        let (around, usual) = (self.around(), self.usual_nearness());
        let abandoned = self.abandoned();
        let on_lots = self.buildings.on_lots().iter();
        let places = on_lots.filter(|it| it.1.definition.zone != ZoneKind::Residential);
        let places: Vec<_> = places.map(|(&cell, _)| cell).collect();
        let found = self.cores.each(&places, |&cell| {
            let lot = self.plots.lot_at(cell)?;
            let locality = Locality {
                utility_ratio: self.supplies_at(cell, &around),
                // All services matter to those who work there, as they do to those who live nearby.
                service_ratio: self.services_at(cell, ZoneKind::Industrial, &around),
                accessibility: self.way_there(lot, everywhere, &usual),
                is_usable: abandoned.binary_search(&cell).is_err(),
            };
            Some((cell, locality))
        });
        found.into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::Economy;

    fn living() -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..20 {
            city.step().unwrap();
        }
        city
    }

    /// Two cells with homes.
    fn homes(city: &City) -> [usize; 2] {
        let on_lots = city.buildings().on_lots().iter();
        let homes = on_lots.filter(|it| it.1.definition.zone == ZoneKind::Residential);
        let cells: Vec<_> = homes.map(|it| *it.0).collect();
        [cells[0], cells[1]]
    }

    #[test]
    fn homes_with_worse_services_and_supplies_are_worth_less() {
        let mut city = living();
        let [good, bad] = homes(&city);
        let quality = |all| Quality {
            fire_safety: all,
            police_safety: all,
            healthcare_access: all,
            education_access: all,
            garbage_cleanliness: all,
            combined: all,
            primary_issue: prism_domain::compat::city_save::Issue::None,
        };
        for (cell, all) in [(good, 1.0), (bad, 0.0)] {
            city.quality.insert(cell, quality(all));
            let supplied = Supplied {
                power: 1.0,
                water: all,
            };
            city.supply.buildings.insert(cell, supplied);
        }
        let leisure = city.leisure();
        let lot = *city.plots.lot_at(good).unwrap();
        let [here, there] = [good, bad].map(|cell| {
            let lot = crate::lots::Lot { cell, ..lot };
            city.lot_conditions(&lot, 0.5, &leisure)
        });
        assert_eq!((here.service_quality, there.service_quality), (1.0, 0.0));
        assert_eq!((here.utility_ratio, there.utility_ratio), (1.0, 0.0));
        let prices = city.land_prices(0.5);
        let [here, there] = [here, there].map(|it| prices.at(ZoneKind::Residential, &it));
        assert!(here.land_value_multiplier > there.land_value_multiplier);
        assert!(here.market_rent_multiplier > there.market_rent_multiplier);
    }

    #[test]
    fn a_blackout_lowers_prices_only_where_it_is() {
        let mut city = living();
        let [_, dark] = homes(&city);
        let before = city.land_prices(0.5);
        let none = Supplied {
            power: 0.0,
            water: 0.0,
        };
        city.supply.buildings.insert(dark, none);
        assert_eq!(city.land_prices(0.5), before);
    }

    #[test]
    fn empty_places_are_like_their_block_and_others_like_the_city() {
        let city = living();
        let around = city.around();
        let on_lots = city.buildings().on_lots();
        let [home, _] = homes(&city);
        let block = city.block_of(home);
        let cells = 0..city.world.terrain().grid.len();
        let is_free = |cell: &usize| !on_lots.contains_key(cell);
        let empty = cells.clone().filter(is_free);
        let beside = empty
            .clone()
            .find(|&it| city.block_of(it) == block)
            .unwrap();
        let neighbors = on_lots.keys().filter(|&&it| city.block_of(it) == block);
        let quality: Vec<_> = neighbors
            .filter_map(|it| Some(city.quality.get(it)?.combined))
            .collect();
        let average = quality.iter().sum::<f64>() / quality.len() as f64;
        let zone = ZoneKind::Residential;
        assert!((city.services_at(beside, zone, &around) - average).abs() < 1e-9);
        let is_far = |it: &usize| !around.blocks.contains_key(&city.block_of(*it));
        let far = empty.clone().find(is_far).unwrap();
        assert_eq!(
            city.services_at(far, zone, &around),
            city.service_quality(zone)
        );
        assert_eq!(
            city.supplies_at(far, &around),
            city.supplied_to(|_| true).least()
        );
    }

    #[test]
    fn firms_without_power_make_less_than_others() {
        let play = |is_dark: bool| {
            let mut city = City::living().ok().unwrap();
            // Firms open in the first months, and work when a shift ends.
            while !Economy::changes_goods(city.tick + 1)
                || city.economy().firms().all(|it| !it.is_open())
            {
                city.step().unwrap();
            }
            let is_busy = |it: &&crate::economy::firms::Firm| it.is_open() && it.filled_jobs > 0;
            let shop = city.economy().firms().find(is_busy).unwrap().cell;
            if is_dark {
                let supplied = city.supply.buildings.get_mut(&shop).unwrap();
                supplied.power = 0.0;
            }
            let tick = city.tick + 1;
            let input = city.economy_input();
            city.run_economy(tick, &input);
            let of = |city: &City, is_it: bool| {
                let firms = city.economy().firms();
                let firms = firms.filter(|it| it.is_open() && (it.cell == shop) == is_it);
                firms
                    .map(|it| it.financials.unwrap().utility_cost)
                    .sum::<f64>()
            };
            (of(&city, true), of(&city, false))
        };
        let [(light, others), (dark, same)] = [false, true].map(play);
        assert!(dark > light, "{light} {dark}");
        assert_eq!(others, same);
    }
}
