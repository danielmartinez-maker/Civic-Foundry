//! Firms of one trade that are near each other.

use prism_city::city::City;
use prism_city::economy::clusters::{GAIN, can_cluster};
use prism_city::economy::firms::Firm;

use super::economy::sector_name;
use super::rows::{Row, percent, rows_html};

/// How many clusters players see.
const SHOWN: usize = 6;

/// The largest clusters, or what makes one.
pub fn html(city: &City) -> String {
    let clusters = city.economy().clusters();
    let rows = clusters.iter().take(SHOWN).map(|it| {
        Row::new(
            sector_name(it.sector),
            format!(
                "{} firms, {} more output",
                it.firms.len(),
                percent(it.strength * GAIN)
            ),
        )
    });
    let rows = rows_html(&rows.collect::<Vec<_>>());
    let text = if clusters.is_empty() {
        "No clusters yet. "
    } else {
        ""
    };
    format!(
        r#"<p class="legend">{text}Factories and warehouses of one trade that are near each other make up to {} more, and founders of that trade like to join them.</p>{rows}"#,
        percent(GAIN)
    )
}

/// What the Inspector says of a firm. `None` for shops and closed firms.
pub fn at(city: &City, firm: &Firm) -> Option<String> {
    if !firm.is_open() || !can_cluster(firm.sector()) {
        return None;
    }
    let strength = city.economy().cluster_strength(firm);
    Some(if strength > 0.0 {
        format!(
            "Cluster: {} more output, as others of its trade are near",
            percent(strength * GAIN)
        )
    } else {
        "Cluster: none, as no other firm of its trade is near".to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_which_firms_help_each_other() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&City::starter().ok().unwrap()).contains("No clusters yet."));
        for _ in 0..300 {
            city.step().ok().unwrap();
        }
        let clusters = city.economy().clusters();
        assert!(!clusters.is_empty());
        assert!(html(&city).contains(" firms, "));
        let firms: Vec<_> = city.economy().firms().collect();
        let member = firms.iter().find(|it| it.number == clusters[0].firms[0]);
        assert!(at(&city, member.unwrap()).unwrap().contains("more output"));
        let shop = firms.iter().find(|it| !can_cluster(it.sector()));
        assert_eq!(at(&city, shop.unwrap()), None);
    }
}
