//! The campaign for districts with a bad name.

use prism_city::city::City;
use prism_city::image_campaign::PRICE;

use super::rows::money;

pub fn status(city: &City) -> String {
    let count = city.badly_named().len();
    if count == 0 {
        return "No district has a bad name, so a campaign costs nothing.".to_owned();
    }
    let (districts, have) = if count == 1 {
        ("district", "has")
    } else {
        ("districts", "have")
    };
    let price = money(PRICE * count as f64);
    if city.image_campaign().is_run() {
        format!(
            "{count} {districts} {have} a bad name. The campaign costs {price} a month, and people think better of them sooner."
        )
    } else {
        format!(
            "{count} {districts} {have} a bad name. A campaign would cost {price} a month. People would think better of them three times as fast, but only if life there is good enough for that."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_whether_a_campaign_helps() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("No district"));
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        let name = city.field_services().districts.names[0].clone();
        saved["reputations"] = serde_json::json!({ name: -0.5 });
        city = City::load(saved.to_string().as_bytes()).ok().unwrap();
        assert!(status(&city).contains("1 district has a bad name. A campaign would cost $150"));
        city.run_image_campaign(true);
        assert!(status(&city).contains("The campaign costs $150 a month"));
    }
}
