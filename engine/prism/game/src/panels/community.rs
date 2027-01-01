//! Groups of neighbors, and what the city gives them.

use prism_city::city::City;
use prism_city::community::Support;

use super::rows::{money, percent};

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

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
