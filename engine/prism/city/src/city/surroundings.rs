//! What noise, abandoned neighbors and sales nearby do to the worth of a place.

use std::collections::BTreeMap;

use prism_world::js_math::{clamp, clamp01};

use super::City;

/// People do not mind less noise than this, of 100.
const QUIET: f64 = 30.0;
/// Abandoned buildings this far away do not matter any more, in cells.
const SEEN: f64 = 4.0;
/// So many abandoned buildings next door are as bad as can be.
const WORST_BLIGHT: f64 = 3.0;
/// Sales this far away do not matter any more, in cells.
const COMPARED: f64 = 16.0;
/// With so many sales next door, half of the price depends on them.
const HALF_SURE: f64 = 2.0;
/// What sales can do to the value of land at most.
const LEAST: f64 = 0.8;
const MOST: f64 = 1.25;

/// What is around the places of a city now.
#[derive(Clone, Debug)]
pub struct Surroundings {
    /// The index of street noise, by cell.
    noise: BTreeMap<usize, f64>,
    /// Cells with abandoned buildings, in order.
    abandoned: Vec<usize>,
    /// Where homes were sold, and for how much of what they should cost. The oldest first.
    sales: Vec<(usize, f64)>,
    map_width: usize,
}

impl Surroundings {
    fn distance(&self, one: usize, other: usize) -> f64 {
        let (across, down) = (
            (one % self.map_width).abs_diff(other % self.map_width) as f64,
            (one / self.map_width).abs_diff(other / self.map_width) as f64,
        );
        prism_domain::math::hypot(across, down)
    }

    /// How much street noise disturbs people in a cell, from 0 to 1.
    pub fn noise(&self, cell: usize) -> f64 {
        let index = self.noise.get(&cell).copied().unwrap_or(0.0);
        clamp01((index - QUIET) / (100.0 - QUIET))
    }

    /// How run-down the neighborhood of a cell is, from 0 to 1.
    pub fn blight(&self, cell: usize) -> f64 {
        // Those in other rows are too far away.
        let reach = (SEEN as usize + 1) * self.map_width;
        let from = cell.saturating_sub(reach);
        let from = self.abandoned.partition_point(|&it| it < from);
        let rows = self.abandoned[from..].iter();
        let near = rows.take_while(|&&it| it <= cell + reach);
        let others = near.filter(|&&it| it != cell);
        let near = others.map(|&it| clamp01(1.0 - (self.distance(cell, it) - 1.0) / SEEN));
        clamp01(near.sum::<f64>() / WORST_BLIGHT)
    }

    /// How many times as much as usual people pay near a cell. One if nobody bought a home
    /// there lately.
    pub fn sales(&self, cell: usize) -> f64 {
        let (mut sum, mut weights) = (0.0, 0.0);
        let row = cell / self.map_width;
        for &(place, ratio) in &self.sales {
            if row.abs_diff(place / self.map_width) as f64 >= COMPARED {
                continue;
            }
            let weight = clamp01(1.0 - self.distance(cell, place) / COMPARED);
            sum += ratio * weight;
            weights += weight;
        }
        if weights <= 0.0 {
            return 1.0;
        }
        let sure = weights / (weights + HALF_SURE);
        clamp(1.0 + (sum / weights - 1.0) * sure, LEAST, MOST)
    }
}

impl City {
    pub fn surroundings(&self) -> Surroundings {
        Surroundings {
            noise: self.noise_everywhere(),
            abandoned: self.abandoned(),
            sales: self.property.home_market.paid().collect(),
            map_width: self.world.terrain().grid.width,
        }
    }
}

#[cfg(test)]
mod tests {
    use prism_domain::buildings::BuildingStatus;

    use super::*;
    use crate::utilities::UtilityKind;
    use crate::zones::ZoneKind;

    fn around(noise: &[(usize, f64)], abandoned: &[usize], sales: &[(usize, f64)]) -> Surroundings {
        Surroundings {
            noise: noise.iter().copied().collect(),
            abandoned: abandoned.to_vec(),
            sales: sales.to_vec(),
            map_width: 40,
        }
    }

    #[test]
    fn land_follows_what_people_paid_nearby() {
        let dear = [(85, 1.3); 6];
        let it = around(&[], &[], &dear);
        assert!(it.sales(85) > it.sales(90) && it.sales(90) > 1.0);
        assert!(it.sales(85) <= 1.25);
        // Nobody bought anything so far away.
        assert_eq!(it.sales(85 + 30 * 40), 1.0);
        // One sale says less than many.
        assert!(around(&[], &[], &dear[..1]).sales(85) < it.sales(85));
        assert!(around(&[], &[], &[(85, 0.7); 6]).sales(85) < 1.0);
    }

    #[test]
    fn noise_and_neglect_wear_off_with_distance() {
        let it = around(&[(5, 80.0), (6, 20.0)], &[85, 86], &[]);
        assert!(it.noise(5) > 0.5);
        assert_eq!((it.noise(6), it.noise(7)), (0.0, 0.0));
        assert!(it.blight(87) > it.blight(89) && it.blight(89) > 0.0);
        assert_eq!(it.blight(85 + 10 * 40), 0.0);
        // Its own state is no neighbor.
        assert!(it.blight(85) < it.blight(87) + 0.01);
    }

    #[test]
    fn far_places_are_left_out_without_a_difference() {
        let cells: Vec<_> = (0..1_600).filter(|it| it % 7 == 0).collect();
        let sales: Vec<_> = cells
            .iter()
            .map(|&it| (it, 1.0 + (it % 5) as f64))
            .collect();
        let it = around(&[], &cells, &sales);
        for cell in 0..1_600 {
            let others = cells.iter().filter(|&&other| other != cell);
            let near = others.map(|&other| clamp01(1.0 - (it.distance(cell, other) - 1.0) / SEEN));
            assert_eq!(it.blight(cell), clamp01(near.sum::<f64>() / WORST_BLIGHT));
            let weight = |place| clamp01(1.0 - it.distance(cell, place) / COMPARED);
            let weights = sales.iter().fold(0.0, |sum, sale| sum + weight(sale.0));
            let sum = sales
                .iter()
                .fold(0.0, |sum, sale| sum + sale.1 * weight(sale.0));
            let sure = weights / (weights + HALF_SURE);
            let sales = clamp(1.0 + (sum / weights - 1.0) * sure, LEAST, MOST);
            assert_eq!(it.sales(cell), sales);
        }
    }

    #[test]
    fn homes_by_loud_streets_and_abandoned_ones_are_worth_less() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..20 {
            city.step().unwrap();
        }
        let homes = city.buildings().on_lots().iter();
        let mut homes = homes.filter(|it| it.1.definition.zone == ZoneKind::Residential);
        let (home, neighbor) = (*homes.next().unwrap().0, *homes.next().unwrap().0);
        let lot = *city.plots.lot_at(home).unwrap();
        let prices = city.land_prices(0.5);
        let worth = |city: &City, change: &dyn Fn(&mut Surroundings)| {
            let mut leisure = city.leisure();
            leisure.surroundings.noise.clear();
            change(&mut leisure.surroundings);
            let conditions = city.lot_conditions(&lot, 0.5, &leisure);
            let prices = prices.at(ZoneKind::Residential, &conditions);
            (prices.land_value_multiplier, prices.market_rent_multiplier)
        };
        let quiet = worth(&city, &|_| {});
        let loud = worth(&city, &|it| {
            it.noise.insert(home, 90.0);
        });
        assert!(loud.0 < quiet.0 && loud.1 < quiet.1);
        // Sales say what land is worth, and not what tenants pay.
        let dear = worth(&city, &|it| it.sales = vec![(home, 1.3); 6]);
        assert!(dear.0 > quiet.0 && dear.1 == quiet.1);

        let position = city.buildings().by_cell()[&neighbor];
        city.buildings.standing_mut()[position].status = BuildingStatus::Abandoned;
        let is_near = city.surroundings().blight(home) > 0.0;
        assert_eq!(worth(&city, &|_| {}).0 < quiet.0, is_near);
        assert!(is_near, "they are neighbors");
    }

    #[test]
    fn sewage_that_overflows_makes_the_ground_dirty_and_people_ill() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..20 {
            city.step().unwrap();
        }
        assert_eq!(city.saved().city.soil, None);
        // The plants never get done with what waits.
        for _ in 0..100 {
            for plant in city.utilities.of_kind_mut(UtilityKind::Water) {
                plant.queued_sewage = 2 * crate::utilities::SEWAGE_QUEUE;
            }
            city.step().unwrap();
        }
        let (home, dirt) = city
            .soil()
            .list()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(dirt > 0.0);
        let air = city.air();
        assert!(city.harm_at(home, &air) > air.harm(home));
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let again = City::load(&save).ok().unwrap();
        assert_eq!(again.soil(), city.soil());
    }
}
