//! Groups of neighbors, and what the city gives them.

use prism_city::city::City;
use prism_city::community::Support;

use super::rows::{money, percent};

/// The names of the choices in the page.
pub fn name(support: Support) -> &'static str {
    match support {
        Support::None => "none",
        Support::Rooms => "rooms",
        Support::Staff => "staff",
    }
}

pub fn status(city: &City) -> String {
    let community = city.community();
    let now = percent(community.members());
    let support = community.support();
    if support == Support::None && community.members() > 0.0 {
        return format!(
            "{now} of the residents are in a group, and fewer each month, as the city no longer helps."
        );
    }
    if support == Support::None {
        let [rooms, staff] = [Support::Rooms, Support::Staff].map(|it| {
            let (cost, members) = (city.groups_cost(it), city.future_members(it));
            format!("{} a month and in time {}", money(cost), percent(members))
        });
        return format!(
            "No groups yet. Free rooms would cost {rooms} of the residents would join. Rooms and staff would cost {staff} would."
        );
    }
    let later = percent(city.future_members(support));
    let cost = money(city.groups_cost(support));
    format!(
        "{now} of the residents are in a group, and in time {later} would be. People under stress have no time to join. It costs {cost} a month."
    )
}

/// What the player reads after a choice.
pub fn chosen(support: Support) -> &'static str {
    match support {
        Support::None => "The city no longer helps groups of neighbors.",
        Support::Rooms => "Groups of neighbors can use rooms of the city for free.",
        Support::Staff => "The city pays for rooms and staff for groups of neighbors.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::community::SUPPORTS;

    #[test]
    fn players_read_how_many_join_and_what_it_costs() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("No groups yet. Free rooms would cost $"));
        city.support_groups(Support::Staff);
        assert!(status(&city).starts_with("0% of the residents are in a group"));
        for _ in 0..300 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            !text.starts_with("0%") && text.contains(" a month."),
            "{text}"
        );
        city.support_groups(Support::None);
        assert!(status(&city).ends_with("as the city no longer helps."));
        let texts = SUPPORTS.map(|it| (name(it), chosen(it)));
        assert!(texts[0] != texts[1] && texts[1] != texts[2]);
    }
}
