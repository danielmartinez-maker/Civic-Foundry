//! Research that the city pays for at its college.

use super::City;
use crate::research::{Effort, NoCollege, Research};

impl City {
    pub fn research(&self) -> &Research {
        &self.research
    }

    /// Pays for so much research each month from now on.
    pub(super) fn do_fund_research(&mut self, effort: Effort) -> Result<(), NoCollege> {
        self.training.college().ok_or(NoCollege)?;
        self.research.fund(effort);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::research::{boost, price};

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn with_college() -> City {
        let mut city = City::living().ok().unwrap();
        city.place_college(50.0, 40.0).unwrap();
        city
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn research_needs_a_college_and_ends_with_it() {
        let mut without = City::living().ok().unwrap();
        assert_eq!(without.fund_research(Effort::Small), Err(NoCollege));
        let mut city = with_college();
        city.fund_research(Effort::Leading).unwrap();
        pass(&mut city, 60);
        let known = city.research().knowledge();
        assert!(known > 0.0);
        let cell = city.training().college().unwrap().cell;
        city.clear(cell).unwrap();
        assert_eq!(city.research().effort(), Effort::None);
        assert_eq!(
            city.research().knowledge(),
            known,
            "it is not forgotten at once"
        );
    }

    #[test]
    fn it_costs_money_each_month() {
        let mut city = with_college();
        pass(&mut city, 1);
        let mut other = city.clone();
        city.fund_research(Effort::Large).unwrap();
        pass(&mut city, 50);
        pass(&mut other, 50);
        let less = other.treasury.balance() - city.treasury.balance();
        assert!((less - price(Effort::Large)).abs() < 1.0, "{less}");
    }

    #[test]
    fn factories_make_more_and_shops_do_not() {
        let mut city = with_college();
        pass(&mut city, 200);
        let mut other = city.clone();
        city.research = Research::load(
            Some(prism_domain::research::SavedResearch {
                effort: Effort::Leading,
                knowledge: 1.0,
            }),
            true,
        )
        .unwrap();
        let total = |city: &City, what: &str| {
            let save = serde_json::to_value(city.saved()).unwrap();
            save["economyDomain"][what].as_f64().unwrap()
        };
        let made = total(&city, "industrialOutput");
        let gain = |city: &City| total(city, "industrialOutput") - made;
        while gain(&other) == 0.0 {
            pass(&mut city, 1);
            pass(&mut other, 1);
        }
        let more = gain(&city) / gain(&other);
        assert!(more > 1.0 && more <= boost(1.0) + 1e-9, "{more}");
        assert_eq!(total(&city, "retailSales"), total(&other, "retailSales"));
    }

    #[test]
    fn published_research_is_retained_after_the_college_closes() {
        let mut city = with_college();
        pass(&mut city, 1);
        let cell = city.training().college().unwrap().cell;
        city.clear(cell).unwrap();
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        saved["research"] = serde_json::json!({
            "knowledge": 0.25,
            "patents": [1, null, null],
        });
        let mut loaded = City::load(saved.to_string().as_bytes()).unwrap();
        assert_eq!(
            serde_json::to_value(loaded.saved()).unwrap()["research"]["patents"],
            serde_json::json!([1, null, null]),
            "a public disclosure survives the university closing"
        );
        for _ in 0..1_000 {
            assert_eq!(loaded.research.pass_month(), 0.0);
        }
        assert_eq!(loaded.research().knowledge(), 0.05);
        assert!((boost(loaded.research().knowledge()) - 1.004).abs() < 1e-12);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = with_college();
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("\"research\"")
        );
        city.fund_research(Effort::Small).unwrap();
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.research(), city.research());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["research"]["knowledge"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Research));
    }
}
