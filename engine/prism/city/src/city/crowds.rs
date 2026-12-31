//! Crowds of visitors, and the residents who mind them.

use super::City;
use crate::crowds::{annoyance, crowding};
use crate::hotels::NoSuchLimit;

impl City {
    /// Lets hotels rent out this many percent of their rooms at most.
    pub(super) fn do_limit_rooms(&mut self, percent: u32) -> Result<(), NoSuchLimit> {
        self.hotels.limit_rooms(percent)
    }

    /// Guests for each resident.
    pub fn crowding(&self) -> f64 {
        crowding(self.hotels.guests(), self.population())
    }

    /// The share of residents near hotels who no longer vote for the mayor because of all
    /// the visitors.
    pub fn crowd_annoyance(&self) -> f64 {
        annoyance(self.crowding())
    }

    /// By district, how many of those who live there mind the visitors, as a share.
    pub(super) fn annoyed_districts(&self) -> Vec<f64> {
        let districts = &self.field_services.districts;
        let mut annoyed = vec![0.0; districts.names.len()];
        let share = self.crowd_annoyance();
        if share > 0.0 {
            for (cell, _) in self.hotels.list() {
                if let Some(district) = districts.by_cell[cell] {
                    annoyed[district] = share;
                }
            }
        }
        annoyed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotels::HotelKind;
    use crate::parks::ParkKind;

    /// A small town with a hotel for more guests than it has room for in its streets.
    fn resort() -> City {
        let mut city = City::living().ok().unwrap();
        city.place_hotel(HotelKind::GrandHotel, 50.0, 40.0).unwrap();
        let places = (0..60).flat_map(|y| (0..60).map(move |x| (f64::from(x), f64::from(y))));
        let parks = places.filter(|&(x, y)| city.place_park(ParkKind::PocketPark, x, y).is_ok());
        assert_eq!(parks.take(10).count(), 10);
        for _ in 0..300 {
            city.step().unwrap();
        }
        assert!(city.crowding() > 0.1, "{}", city.crowding());
        city
    }

    fn save(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    #[test]
    fn residents_near_hotels_mind_the_crowds() {
        let city = resort();
        let hotel = city.hotels().list().next().unwrap().0;
        let district = city.field_services.districts.by_cell[hotel].unwrap();
        let mut empty = city.clone();
        empty.hotels.remove(hotel);
        assert_eq!(empty.crowd_annoyance(), 0.0);
        let support = |city: &City| {
            let opinion = city.public_opinion();
            let mut all = opinion.districts.iter();
            all.find(|it| it.0 == district).map(|it| {
                let votes = it.1.votes_for + it.1.votes_against;
                it.1.votes_for / votes
            })
        };
        let (crowded, calm) = (support(&city).unwrap(), support(&empty).unwrap());
        assert!(crowded < calm, "{crowded} {calm}");
        assert!(city.annoyed_districts()[district] > 0.0);
    }

    #[test]
    fn a_limit_calms_them_and_costs_room_tax() {
        let mut open = resort();
        let mut limited = open.clone();
        assert_eq!(limited.limit_rooms(60), Err(NoSuchLimit));
        limited.limit_rooms(50).unwrap();
        assert!(
            !save(&open).contains("\"roomLimit\"") && save(&limited).contains("\"roomLimit\":50")
        );
        let mut loaded = City::load(save(&limited).as_bytes()).unwrap();
        for city in [&mut open, &mut limited, &mut loaded] {
            for _ in 0..50 {
                city.step().unwrap();
            }
        }
        assert_eq!(save(&limited), save(&loaded));
        assert!(limited.hotels().guests() <= 60);
        assert!(limited.crowd_annoyance() <= open.crowd_annoyance());
        let full = open.forecast_room_tax(2).revenue;
        assert!(limited.forecast_room_tax(2).revenue <= full);
    }
}
