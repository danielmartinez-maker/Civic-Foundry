//! Homes, shops and factories.

use prism_city::city::City;
use prism_city::service_demand::{FireCause, FireRisk, Risk};
use prism_city::zones::ZoneKind;
use prism_domain::buildings::LotBuildingStatus;
use prism_domain::compat::city_save::Issue;

use super::ground::position;
use super::{Inspection, business, ground, heating, heritage, homes, project, public_homes};
use crate::numbers::{dollars, fixed, whole};
use crate::panels::rows::{capitalized, money};
use crate::panels::weather;
use crate::panels::{attendance, flu, long_illness};

fn percent(share: f64) -> String {
    whole(share * 100.0) + "%"
}

pub fn building(city: &City, cell: usize) -> Inspection {
    let building = &city.buildings().on_lots()[&cell];
    let definition = building.definition;
    let zone = definition.zone;
    let is_used = building.status == LotBuildingStatus::Occupied;
    let status = if !is_used {
        "construction"
    } else if city.abandoned().contains(&cell) {
        "abandoned: nobody wanted it for years, and its owner gave it up"
    } else {
        "occupied"
    };

    let mut lines = vec![format!("Status: {status}")];
    lines.extend(public_homes::owner(city, cell));
    lines.extend(heritage::status(city, cell));
    lines.extend(project::lines(city, cell));
    lines.extend(to_tear_down(city, cell));
    lines.extend(business::lines(city, cell));
    if is_used && definition.has_homes() {
        lines.extend(homes::lines(city, cell, definition));
    }
    let (power, water) = city.supplied(cell);
    lines.extend([
        format!("Residents capacity: {}", definition.resident_capacity),
        format!("Jobs capacity: {}", definition.job_capacity),
        format!("Power service: {}", percent(power)),
    ]);
    if city.power_lines().cut.binary_search(&cell).is_ok() {
        lines.push("A power line on the way here is full. Widen the streets, connect them another way or build a power station nearby.".to_owned());
    }
    lines.extend(ground::heat(&city.heat(cell)));
    if is_used {
        let risk = city.heat_risk_at(cell);
        let when = if city.heat_wave().is_some() {
            "Heat risk now"
        } else {
            "Heat risk in a heat wave"
        };
        lines.extend(risk.map(|it| format!("{when}: {}", weather::risk(&it))));
        lines.extend(flu::at_home(city.flu().at(cell)));
        lines.extend(long_illness::at(city, cell));
        lines.extend(attendance::at(city, cell));
        lines.extend(noise(city, cell));
        if zone != ZoneKind::Industrial {
            lines.push(format!(
                "Cooling load: +{} power units at current temperature (power balance updates every 10 ticks)",
                fixed(city.cooling_at(cell), 2)
            ));
        }
    }
    if is_used {
        lines.extend(heating::at(city, cell));
    }
    lines.push(format!("Water service: {}", percent(water)));
    if is_used {
        lines.extend(water_meter(city, cell));
    }
    lines.extend(services(city, cell));
    Inspection {
        kind: "building",
        title: format!("{} building", capitalized(zone.name())),
        lines,
    }
}

/// What the city would pay the owner and those inside to be rid of the building.
fn to_tear_down(city: &City, cell: usize) -> Option<String> {
    let price = city.compensation(cell)?.total();
    let is_possible = city.heritage().at(cell).is_none();
    (is_possible && price > 0.0).then(|| format!("Tearing it down costs the city {}", money(price)))
}

fn noise(city: &City, cell: usize) -> Vec<String> {
    let Some(noise) = city.noise_at(cell) else {
        return vec!["Relative road noise: no road segments within three tiles".to_owned()];
    };
    let mut lines = vec![format!(
        "Relative road noise: {} / 100 (simulation estimate, not dB)",
        fixed(noise.index, 1)
    )];
    if noise.in_the_open - noise.index >= 1.0 {
        lines.push(format!(
            "Without the walls and trees around, it would be {}",
            fixed(noise.in_the_open, 1)
        ));
    }
    if let Some([from, to]) = noise.loudest {
        lines.push(format!(
            "Strongest nearby road segment: {} to {}",
            position(city, from),
            position(city, to)
        ));
    }
    lines
}

fn water_meter(city: &City, cell: usize) -> Vec<String> {
    let Some((tick, water)) = city.water_meter(cell) else {
        return vec!["Water meter: pending next supply pass".to_owned()];
    };
    let (demand, delivered) = (water.demand_units, water.delivered_units);
    let backup = water.alternate_delivered_units;
    vec![
        format!(
            "Water meter (tick {tick}): {delivered} of {demand} units delivered · {} unmet",
            demand - delivered
        ),
        format!(
            "Meter sources: {} primary · {backup} backup",
            delivered - backup
        ),
    ]
    .into_iter()
    .chain(water.is_cut.then(|| {
        "A water pipe on the way here is full. Widen the streets, connect them another way or build a water plant nearby.".to_owned()
    }))
    .chain(ground::dirt(city, cell))
    .chain(water_bill(city, cell))
    .chain(sewage_bill(city, cell))
    .collect()
}

/// Nothing if water is free.
fn water_bill(city: &City, cell: usize) -> Option<String> {
    let bill = city.water_bill(cell)?;
    let charges = city.water_charges();
    (!charges.is_free()).then(|| {
        if charges.price() == 0.0 {
            return format!(
                "Water bill: {} each month as base fees{}",
                dollars(bill.monthly, 2),
                spared(bill.spared)
            );
        }
        format!(
            "Water bill: {} each month · {} of the water is paid for{}",
            dollars(bill.monthly, 2),
            percent(bill.paid_share),
            spared(bill.spared)
        )
    })
}

/// Nothing if everyone pays the same.
fn spared(amount: f64) -> String {
    if amount == 0.0 {
        return String::new();
    }
    let amount = dollars(amount, 2);
    format!(" · {amount} less, as low incomes pay less")
}

/// Nothing if sewage is free.
fn sewage_bill(city: &City, cell: usize) -> Option<String> {
    let bill = city.sewage_bill(cell)?;
    (city.sewage_charges().price() > 0.0).then(|| {
        format!(
            "Sewage bill: {} each month · {} of the sewage is paid for{}",
            dollars(bill.monthly, 2),
            percent(bill.paid_share),
            spared(bill.spared)
        )
    })
}

fn issue_name(issue: Issue) -> &'static str {
    match issue {
        Issue::None => "none",
        Issue::Fire => "fire",
        Issue::Police => "police",
        Issue::Healthcare => "healthcare",
        Issue::Education => "education",
        Issue::Garbage => "garbage",
    }
}

fn services(city: &City, cell: usize) -> Vec<String> {
    let quality = city.quality_at(cell);
    let issue = quality.map_or(Issue::None, |it| it.primary_issue);
    let access = city.access_at(cell).copied();
    let access = access.map_or([0.0; 5], |it| {
        [it.fire, it.police, it.healthcare, it.education, it.garbage]
    });
    let [fire, police, healthcare, education, waste] = access.map(percent);
    let mut lines = vec![
        format!("Waste backlog: {}", fixed(city.old_waste().at(cell), 1)),
        format!(
            "Service quality: {}",
            percent(quality.map_or(0.0, |it| it.combined))
        ),
        format!("Primary service issue: {}", issue_name(issue)),
        format!("Fire access: {fire}"),
    ];
    if let Some(risk) = city.fire_risk_at(cell) {
        if city.has_fire_help(cell) {
            lines.push("Fire response: cross-district mutual aid".to_owned());
        }
        lines.extend(fire_risk(&risk));
    }
    let waiting = city.field_services().collection().at(cell);
    lines.extend([
        format!("Police access: {police}"),
        format!("Healthcare access: {healthcare}"),
        format!("Education access: {education}"),
        format!("Waste access: {waste}"),
        format!("Collectible waste: {}", fixed(waiting, 1)),
    ]);
    lines
}

fn fire_risk(risk: &FireRisk) -> Vec<String> {
    let band = match risk.band {
        Risk::Low => "Low",
        Risk::Moderate => "Moderate",
        Risk::High => "High",
    };
    let mut lines = vec![format!(
        "Fire risk: {band} ({}/100) · building age {} years",
        whole(risk.score * 100.0),
        fixed(risk.age_years, 1)
    )];
    let causes = risk.factors.iter().filter(|it| it.contribution > 0.0);
    let causes = causes.take(2).map(|it| match it.name {
        FireCause::BuildingAge => "Building age",
        FireCause::FireAccessGap => "Fire access gap",
        FireCause::Occupancy => "Occupancy",
        FireCause::UnresolvedFireHistory => "Unresolved fire history",
        FireCause::ZoneUse => "Zone and use",
    });
    let causes: Vec<_> = causes.collect();
    if !causes.is_empty() {
        lines.push(format!("Top fire-risk factors: {}", causes.join(" · ")));
    }
    lines
}

#[cfg(test)]
mod tests {
    use prism_city::tariffs::SocialTariff;

    use super::*;

    #[test]
    fn players_read_the_water_bill_of_a_building() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..50 {
            city.step().unwrap();
        }
        let homes = city.sites();
        let home = homes
            .iter()
            .find(|it| city.households().people_at(it.cell) > 0.0);
        let home = home.unwrap().cell;
        let bill = |city: &City| {
            let lines = building(city, home).lines;
            lines.into_iter().find(|it| it.starts_with("Water bill:"))
        };
        assert_eq!(bill(&city), None);
        city.set_water_price(1.0).unwrap();
        let line = bill(&city).unwrap();
        let monthly = city.water_bill(home).unwrap().monthly;
        assert!(monthly > 0.0);
        assert!(line.contains(&dollars(monthly, 2)), "{line}");
        assert!(!line.contains("low incomes"), "{line}");
        city.set_water_price(0.0).unwrap();
        city.set_water_fee(5.0).unwrap();
        let line = bill(&city).unwrap();
        assert!(line.ends_with(" each month as base fees"), "{line}");
        city.set_water_price(1.0).unwrap();
        city.set_social_tariff(SocialTariff::Half);
        let mut lines = homes.iter().flat_map(|it| building(&city, it.cell).lines);
        let line = lines.find(|it| it.contains(" less, as low incomes pay less"));
        assert!(line.unwrap().starts_with("Water bill: $"));
    }

    #[test]
    fn players_read_the_sewage_bill_of_a_building() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..50 {
            city.step().unwrap();
        }
        let homes = city.sites();
        let home = homes
            .iter()
            .find(|it| city.households().people_at(it.cell) > 0.0);
        let home = home.unwrap().cell;
        let bill = |city: &mut City| {
            let lines = building(city, home).lines;
            lines.into_iter().find(|it| it.starts_with("Sewage bill:"))
        };
        assert_eq!(bill(&mut city), None);
        city.set_sewage_price(1.0).unwrap();
        let line = bill(&mut city).unwrap();
        let monthly = city.sewage_bill(home).unwrap().monthly;
        assert!(monthly > 0.0);
        assert!(line.contains(&dollars(monthly, 2)), "{line}");
    }
}
