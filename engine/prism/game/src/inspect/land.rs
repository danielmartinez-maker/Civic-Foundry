//! Why the land of a parcel is worth what it is, in the terms that the market uses.

use prism_city::city::City;
use prism_city::city::renewal::LandWorth;
use prism_city::land_prices::{Influence, LandPart};
use prism_city::zones::ZoneKind;

use crate::numbers::{dollars, fixed};
use crate::panels::escape;

/// Less than this is not worth a word.
const SMALLEST_INFLUENCE: f64 = 0.005;

fn change(share: f64) -> String {
    let percent = fixed(share * 100.0, 1);
    if percent.starts_with('-') {
        percent.replacen('-', "−", 1) + "%"
    } else {
        format!("+{percent}%")
    }
}

fn part_name(part: LandPart) -> &'static str {
    match part {
        LandPart::Access => "Getting there",
        LandPart::Services => "Services",
        LandPart::Neighborhood => "Neighborhood",
        LandPart::Utilities => "Power and water",
        LandPart::Street => "Street",
    }
}

fn influence_name(influence: Influence) -> &'static str {
    match influence {
        Influence::Parks => "parks",
        Influence::Library => "a library",
        Influence::Heritage => "protected buildings",
        Influence::Air => "dirty air",
        Influence::Name => "what people say about the district",
        Influence::Noise => "noise",
        Influence::Blight => "abandoned buildings",
    }
}

/// What helps the neighborhood and what harms it, the strongest first.
fn neighborhood(worth: &LandWorth) -> Option<String> {
    let changes = worth.influences.iter();
    let changes = changes.map(|&(influence, amount)| (influence, influence.change(amount)));
    let mut changes: Vec<_> = changes
        .filter(|(_, change)| change.abs() >= SMALLEST_INFLUENCE)
        .collect();
    changes.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let list = |is_good: bool| {
        let some = changes.iter().filter(|it| (it.1 > 0.0) == is_good);
        let names: Vec<_> = some.map(|it| influence_name(it.0)).collect();
        (!names.is_empty()).then(|| names.join(", "))
    };
    let sides = [
        list(true).map(|it| format!("better for {it}")),
        list(false).map(|it| format!("worse for {it}")),
    ];
    let sides: Vec<_> = sides.into_iter().flatten().collect();
    (!sides.is_empty()).then(|| format!("The neighborhood is {}.", sides.join(", and ")))
}

/// The steps from what such land usually costs to what this land is worth.
pub fn lines(worth: &LandWorth) -> Vec<String> {
    let wanted = match worth.zone {
        ZoneKind::Residential => "homes",
        ZoneKind::Commercial => "shops",
        ZoneKind::Industrial => "industry",
    };
    let mut lines = vec![
        format!(
            "So much land for {wanted} usually costs {}.",
            dollars(worth.usual, 0)
        ),
        format!(
            "Demand for {wanted} in the city: {}",
            change(worth.market - 1.0)
        ),
    ];
    let parts = worth.parts.iter();
    lines.extend(parts.map(|&(part, share)| format!("{}: {}", part_name(part), change(share))));
    lines.extend(neighborhood(worth));
    if worth.sales != 1.0 {
        lines.push(format!(
            "What people paid for homes nearby: {}",
            change(worth.sales - 1.0)
        ));
    }
    lines.push(format!("Worth now: {}", dollars(worth.value, 0)));
    lines
}

/// The same as HTML, for the parcel at a cell. Empty where nobody can build.
pub fn html(city: &City, cell: usize) -> String {
    let parcel = city.parcel_at(cell);
    let Some(worth) = parcel.and_then(|it| city.explain_land(&it.id)) else {
        return String::new();
    };
    let lines = lines(&worth);
    let lines = lines.iter().map(|it| format!("<li>{}</li>", escape(it)));
    let lines: String = lines.collect();
    format!(
        r#"<details data-testid="land-worth"><summary>Why the land is worth {}</summary><ul>{lines}</ul></details>"#,
        dollars(worth.value, 0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The steps, multiplied as they are shown.
    fn product(worth: &LandWorth) -> f64 {
        let parts: f64 = worth.parts.iter().map(|it| it.1).sum();
        let land = (1.0 + parts).clamp(0.6, 1.45);
        worth.usual * (worth.market * land * worth.sales).clamp(0.4, 2.0)
    }

    #[test]
    fn field_inspector_explains_land_value_at_a_parcel() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..600 {
            city.step().unwrap();
        }
        let mut explained = 0;
        for parcel in city.parcels().list_parcels() {
            let Some(worth) = city.explain_land(&parcel.id) else {
                continue;
            };
            assert!((product(&worth) - worth.value).abs() < 1e-6 * worth.value);
            explained += 1;
        }
        assert!(explained > 10, "{explained}");

        let home = city.homes()[0].address.cell;
        let html = html(&city, home);
        for text in [
            "Why the land is worth $",
            "So much land for homes usually costs $",
            "Getting there: ",
            "Services: ",
            "Neighborhood: ",
            "Power and water: ",
            "Street: +",
            "Worth now: $",
        ] {
            assert!(html.contains(text), "{text} in {html}");
        }
    }

    #[test]
    fn a_park_raises_the_neighborhood_and_the_inspector_says_so() {
        let mut worth = LandWorth {
            zone: ZoneKind::Residential,
            usual: 1_000.0,
            market: 1.1,
            parts: [
                (LandPart::Access, 0.05),
                (LandPart::Services, -0.02),
                (LandPart::Neighborhood, 0.01),
                (LandPart::Utilities, 0.0),
                (LandPart::Street, 0.023),
            ],
            influences: [
                (Influence::Parks, 0.5),
                (Influence::Library, 0.0),
                (Influence::Heritage, 0.0),
                (Influence::Air, 0.1),
                (Influence::Name, 0.0),
                (Influence::Noise, 0.8),
                (Influence::Blight, 0.0),
            ],
            sales: 1.0,
            value: 1_169.3,
        };
        let text = lines(&worth).join("\n");
        assert!(text.contains("Services: −2.0%"), "{text}");
        assert!(
            text.contains("The neighborhood is better for parks, and worse for noise, dirty air."),
            "{text}"
        );
        assert!(!text.contains("paid"), "{text}");
        worth.sales = 0.9;
        let text = lines(&worth).join("\n");
        assert!(text.contains("homes nearby: −10.0%"), "{text}");
    }
}
