//! What floods and earthquakes left to repair, and what the city does about it.

use prism_city::city::City;
use prism_city::reconstruction::{First, REGION_SHARE, STRONGER_LOSS, SiteOrder, repair_cost};

use super::budget::plural;
use super::rows::money;
use crate::numbers::{grouped, whole};

/// No menu noise on sites without an actionable reconstruction decision.
pub fn site_order_form(offer: SiteOrder) -> String {
    let (verb, term) = if offer.approved {
        ("Withdraw this change order", "Approved extra scope")
    } else {
        (
            "Approve strengthening for this building",
            "Extra scope available",
        )
    };
    let amount = grouped(offer.price, 2, 2);
    format!(
        r#"<section aria-label="Reconstruction change order"><p id="rebuild-site-quote">{term}: up to ${amount} for this building alone. The city pays the extra cost at repair completion. The region pays none of it.</p><button type="button" class="action-btn" data-testid="rebuild-site-order" aria-describedby="rebuild-site-quote">{verb}</button></section>"#
    )
}

/// How many homes and other buildings are damaged.
fn damaged(homes: usize, others: usize) -> String {
    let homes = (homes > 0).then(|| plural(homes, "building with homes", "buildings with homes"));
    let others = (others > 0).then(|| plural(others, "other building", "other buildings"));
    let parts: Vec<_> = homes.into_iter().chain(others).collect();
    parts.join(" and ")
}

pub fn status(city: &City) -> String {
    let plan = city.reconstruction();
    let losses = city.flood_losses();
    let mut text = Vec::new();
    if losses.buildings() == 0 {
        text.push(if plan.first().is_some() {
            "Crews of the city repair what the next disaster damages and no insurer covers."
                .to_owned()
        } else {
            "The city can repair what floods and earthquakes damage and no insurer covers."
                .to_owned()
        });
    } else {
        let what = damaged(losses.homes, losses.others);
        text.push(format!(
            "A disaster damaged {what}, without insurance. Repairs cost the city {}.",
            money(losses.repairs)
        ));
        if plan.is_aided() {
            let theirs = losses.repairs / (1.0 - REGION_SHARE) * REGION_SHARE;
            text.push(format!("The region pays another {}.", money(theirs)));
        }
        if losses.approved_extra > 0.0 {
            text.push(format!("Site change orders authorize up to ${} in extra work, payable only when performed.", grouped(losses.approved_extra,2,2)));
        }
        if losses.stronger > 0.0 {
            text.push(format!(
                "To make them stronger costs {} more, and the next disaster takes {}% less from them.",
                money(losses.stronger),
                whole((1.0 - STRONGER_LOSS) * 100.0)
            ));
        }
        text.push(
            if plan.first().is_none() {
                "Nobody repairs them now."
            } else if city.flood().is_some() {
                "Crews begin once the flood is over."
            } else if !city.can_rebuild() {
                "Crews wait, as the city did not pay all its bills of last month."
            } else if plan.first() == Some(First::Homes) {
                "Crews are at work, homes first."
            } else {
                "Crews are at work, firms first."
            }
            .to_owned(),
        );
    }
    match plan.strengthened() {
        0 => {}
        count => text.push(format!(
            "{} made stronger already.",
            plural(count, "building was", "buildings were")
        )),
    }
    text.join(" ")
}

/// What players should know of after a disaster. `None` if they decided already.
pub fn alert(city: &City) -> Option<String> {
    let losses = city.flood_losses();
    let is_open = city.reconstruction().first().is_none() && city.flood().is_none();
    (is_open && losses.buildings() > 0).then(|| {
        format!(
            "There is damage to {}, without insurance. Choose Rebuilding to repair them for {}.",
            damaged(losses.homes, losses.others),
            money(losses.repairs)
        )
    })
}

/// What the Inspector says of a building that a disaster damaged, or that is stronger now.
pub fn at(city: &City, cell: usize) -> Vec<String> {
    let Some(building) = city.standing_at(cell) else {
        return Vec::new();
    };
    let plan = city.reconstruction();
    let mut lines = Vec::new();
    if let Some(damage) = plan.damage().get(&building.id) {
        let cost = repair_cost(building.gross_floor_area_m2, damage) * plan.city_share();
        let who = if plan.first().is_some() {
            "Crews of the city repair it."
        } else {
            "Nobody repairs it now. See Rebuilding in the City panel."
        };
        lines.push(format!(
            "Damaged by a disaster, without insurance: repairs cost the city {}. {who}",
            money(cost)
        ));
    }
    if plan.has_strengthened(&building.id) {
        lines.push(format!(
            "Made safer: floods and earthquakes do {}% less damage.",
            whole((1.0 - STRONGER_LOSS) * 100.0)
        ));
    }
    lines
}

/// What players read after they chose.
pub fn chosen(city: &City) -> String {
    let plan = city.reconstruction();
    let who = match plan.first() {
        None => return "The city does not repair what floods and earthquakes damage.".to_owned(),
        Some(First::Homes) => "homes first",
        Some(First::Firms) => "firms first",
    };
    let stronger = if plan.is_stronger() {
        ", and makes it stronger"
    } else {
        ""
    };
    format!("The city repairs what floods and earthquakes damage, {who}{stronger}.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use prism_city::zones::ZoneKind;

    /// The same town with damage as after a flood.
    fn damaged_town() -> (City, usize) {
        let city = City::living().ok().unwrap();
        let homes = city.buildings().on_lots().iter();
        let mut homes = homes.filter(|it| it.1.definition.zone == ZoneKind::Residential);
        let cell = *homes.next().unwrap().0;
        let id = city.standing_at(cell).unwrap().id.clone();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["reconstruction"] = serde_json::json!({
            "aided": true, "damage": { id: [2.0, 2.0, 2.0] }, "owed": 0.0
        });
        let city = City::load(save.to_string().as_bytes()).ok().unwrap();
        (city, cell)
    }

    fn inspector(city: &City, cell: usize) -> String {
        let city = city.clone();
        crate::inspect::cell(&city, cell).lines.join("\n")
    }

    #[test]
    fn players_read_what_is_damaged_and_who_pays() {
        let (mut city, cell) = damaged_town();
        let text = status(&city);
        let losses = city.flood_losses();
        for part in [
            "A disaster damaged 1 building with homes, without insurance. Repairs cost the city $",
            &money(losses.repairs),
            &format!("The region pays another {}.", money(losses.repairs)),
            &format!("stronger costs {} more", money(losses.stronger)),
            "takes 50% less from them",
            "Nobody repairs them now.",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(inspector(&city, cell).contains("Nobody repairs it now."));
        let alert = |city: &City| {
            let alerts = alerts(city);
            alerts.into_iter().find(|it| it.name == "flood-damage")
        };
        let told = alert(&city).expect("players learn of it");
        assert!(told.text.contains("Rebuilding"), "{}", told.text);
        assert_eq!(crate::news::kind("flood-damage"), "flood-damage");
        city.plan_reconstruction(Some(First::Firms), true);
        assert!(status(&city).ends_with("Crews are at work, firms first."));
        assert!(alert(&city).is_none(), "the player chose");
        assert!(inspector(&city, cell).contains("Crews of the city repair it."));
        for _ in 0..100 {
            city.step().unwrap();
        }
        assert!(status(&city).ends_with("1 building was made stronger already."));
        let text = inspector(&city, cell);
        assert!(!text.contains("Damaged by a disaster"), "{text}");
        assert!(text.contains("Made safer: floods and earthquakes do 50% less damage."));
    }

    #[test]
    fn players_read_what_the_city_could_do_before_a_flood() {
        let mut city = City::mountain_valley().ok().unwrap();
        assert!(status(&city).starts_with("The city can repair"));
        city.plan_reconstruction(Some(First::Homes), false);
        assert!(status(&city).starts_with("Crews of the city repair what the next disaster"));
    }
}
