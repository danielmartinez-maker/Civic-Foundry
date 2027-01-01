//! Panels as HTML, from `src/ui/`.

pub mod advertising;
pub mod air;
pub mod appeals;
pub mod apprentice_wages;
pub mod apprentices;
pub mod attendance;
pub mod banks;
pub mod bonds;
pub mod brain_drain;
pub mod budget;
pub mod campaign;
pub mod car_tax;
pub mod carbon;
pub mod casualties;
pub mod chronicle;
pub mod city_radio;
pub mod climate;
pub mod clusters;
pub mod collateral;
pub mod commissioning;
pub mod community;
pub mod council;
pub mod counselors;
pub mod credit_history;
pub mod credits;
pub mod crowds;
pub mod culture;
pub mod deadlines;
pub mod debt_advice;
pub mod debt_rule;
pub mod demography;
pub mod difficulty;
pub mod drought;
pub mod earthquakes;
pub mod economy;
pub mod elections;
pub mod electric_cars;
pub mod emission_tax;
pub mod evictions;
pub mod family_allowance;
pub mod family_doctors;
pub mod fields;
pub mod finance;
pub mod fire_aid;
pub mod flood_insurance;
pub mod floods;
pub mod flu;
pub mod goals;
pub mod grants;
pub mod ground_cleaning;
pub mod groundwater;
pub mod hearings;
pub mod household_months;
pub mod housing;
pub mod hud;
pub mod image_campaign;
pub mod inspections;
pub mod internet;
pub mod justice;
pub mod lines;
pub mod loan_guarantees;
pub mod long_illness;
pub mod medicines;
pub mod minimum_wage;
pub mod mobility;
pub mod mods;
pub mod neighbors;
pub mod nightlife;
pub mod opinion;
pub mod oversight;
pub mod park_lights;
pub mod park_programs;
pub mod pensions;
pub mod people;
pub mod petitions;
pub mod policy;
pub mod press;
pub mod profit_tax;
pub mod promises;
pub mod protests;
pub mod reconstruction;
pub mod recruiting;
pub mod referendum;
pub mod renewal_budget;
pub mod rent_assistance;
pub mod rent_limit;
pub mod reputation;
pub mod rescue;
pub mod research_licences;
pub mod reserve_fund;
pub mod reversals;
pub mod road_appropriation;
pub mod room_tax;
pub mod rows;
pub mod seasons;
pub mod sectors;
pub mod service_tunnels;
pub mod sewage;
pub mod shortages;
pub mod slumps;
pub mod specialties;
pub mod step_free;
pub mod storms;
pub mod street_trees;
pub mod stress;
pub mod subsidies;
pub mod tariffs;
pub mod taxis;
pub mod transit;
pub mod unmatched;
pub mod utility_board;
pub mod wage_tax;
pub mod warnings;
pub mod water;
pub mod wealth;
pub mod weather;
pub mod woods;

/// Text that shows as it is within HTML.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_shows_as_text() {
        assert_eq!(
            escape(r#"<b title="a">Tom & Ann's</b>"#),
            "&lt;b title=&quot;a&quot;&gt;Tom &amp; Ann&#39;s&lt;/b&gt;"
        );
        assert_eq!(escape("Línea 4"), "Línea 4");
    }
}
