//! What people say about the districts, and where it is going.

use prism_city::city::City;

use super::rows::{Row, rows_html};

/// A name changes by itself if it is this far from what the district deserves.
const CHANGING: f64 = 0.1;

fn name(reputation: f64) -> &'static str {
    match reputation {
        it if it >= 0.6 => "Excellent",
        it if it >= 0.2 => "Good",
        it if it > -0.2 => "Ordinary",
        it if it > -0.6 => "Poor",
        _ => "Bad",
    }
}

/// One row for each district where people live.
pub fn html(city: &City) -> String {
    let districts = city.named_districts();
    if districts.is_empty() {
        return "<p>People compare districts once they live in more than one.</p>".to_owned();
    }
    let rows = districts.iter().map(|it| {
        let change = match it.deserved - it.reputation {
            change if change > CHANGING => ", rising",
            change if change < -CHANGING => ", falling",
            _ => "",
        };
        Row::new(
            format!("District {}", it.district + 1),
            format!("{}{change}", name(it.reputation)),
        )
    });
    rows_html(&rows.collect::<Vec<_>>())
}

/// What the Inspector says of a home.
pub fn at(city: &City, cell: usize) -> String {
    let reputation = city.reputation_at(cell);
    let effect = match reputation {
        it if it >= 0.2 => ". Homes here cost more",
        it if it > -0.2 => "",
        _ => ". Homes here cost less",
    };
    format!(
        "Name of the district: {}{effect}",
        name(reputation).to_lowercase()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_people_say() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..310 {
            city.step().ok().unwrap();
        }
        let text = html(&city);
        assert!(
            text.contains("District ") && text.contains("Ordinary"),
            "{text}"
        );
        let (home, _) = city.households().housed().iter().next().unwrap();
        assert!(at(&city, home.address.cell).starts_with("Name of the district: "));
        for (value, expected) in [
            (0.7, "Excellent"),
            (0.3, "Good"),
            (-0.3, "Poor"),
            (-0.9, "Bad"),
        ] {
            assert_eq!(name(value), expected);
        }
        assert!(html(&City::starter().ok().unwrap()).starts_with("<p>People compare"));
    }
}
