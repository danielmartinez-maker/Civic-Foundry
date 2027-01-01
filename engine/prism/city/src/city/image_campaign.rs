//! A campaign for districts with a bad name, so that people think better of them sooner.

use prism_domain::image_campaign::SavedImageCampaign;

use super::City;
use super::features::InCity;
use crate::features::Feature;

/// What it costs in a month for each district with a bad name.
pub const PRICE: f64 = 150.0;
/// How much faster people forget what was bad.
pub const PACE: f64 = 3.0;
/// Names that are less bad than this need no campaign.
const BAD: f64 = -0.01;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageCampaign {
    is_run: bool,
}

impl Feature for ImageCampaign {
    type Saved = SavedImageCampaign;
    /// What it costs if the city runs one.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedImageCampaign { is_run } = saved;
        Self { is_run }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedImageCampaign {
            is_run: self.is_run,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        true
    }

    fn pass_month(&mut self, price: f64) -> f64 {
        if self.is_run { price } else { 0.0 }
    }
}

impl ImageCampaign {
    pub fn is_run(&self) -> bool {
        self.is_run
    }

    /// How fast a bad name gets better, compared to usual.
    pub(super) fn pace(&self) -> f64 {
        if self.is_run { PACE } else { 1.0 }
    }
}

impl InCity for ImageCampaign {
    fn read(&self, city: &City) -> f64 {
        PRICE * city.badly_named().len() as f64
    }
}

impl City {
    pub fn image_campaign(&self) -> &ImageCampaign {
        &self.features.image_campaign
    }

    pub(super) fn do_run_image_campaign(&mut self, is_run: bool) {
        self.features.image_campaign.is_run = is_run;
    }

    /// The districts with a bad name, in order.
    pub fn badly_named(&self) -> Vec<usize> {
        let districts = 0..self.field_services.districts.names.len();
        districts
            .filter(|&it| self.reputations.of(it) < BAD)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// A city with a district that has a bad name.
    fn town() -> City {
        let city = City::living().ok().unwrap();
        let name = city.field_services.districts.names[0].clone();
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        saved["reputations"] = serde_json::json!({ name: -0.5 });
        City::load(saved.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn the_city_pays_for_each_district_with_a_bad_name() {
        let mut city = town();
        assert_eq!(city.badly_named(), [0]);
        assert_eq!(city.image_campaign().read(&city), PRICE);
        assert_eq!(city.features.image_campaign.pass_month(PRICE), 0.0);
        city.run_image_campaign(true);
        assert_eq!(city.features.image_campaign.pass_month(PRICE), PRICE);
        let usual = City::living().ok().unwrap();
        assert_eq!(usual.image_campaign().read(&usual), 0.0);
    }

    #[test]
    fn a_bad_name_gets_better_sooner() {
        let mut usual = town();
        let mut city = town();
        city.run_image_campaign(true);
        for city in [&mut usual, &mut city] {
            city.hear_of_districts();
        }
        assert!(city.reputations.of(0) > usual.reputations.of(0));
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = town();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"imageCampaign\""));
        city.run_image_campaign(true);
        let mut loaded = City::load(&save(&city)).unwrap();
        for city in [&mut city, &mut loaded] {
            for _ in 0..200 {
                city.step().unwrap();
            }
        }
        assert_eq!(save(&loaded), save(&city));
    }
}
