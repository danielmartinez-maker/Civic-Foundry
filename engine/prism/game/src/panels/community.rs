//! Groups of neighbors, and what the city gives them.

use prism_city::city::City;
use prism_city::community::Support;

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let community = city.community();
    if let Some(area) = community.area() {
        let residents = city.community_residents();
        let now = percent(community.members());
        let cost = money(city.groups_cost(community.support()));
        let expected = percent(city.future_members(community.support()));
        return format!(
            "Policy area {area}: {} current residents; {now} modeled membership; in time {expected}; {cost} a month. Only homes in this area receive group relief. Support must be off and membership at zero before changing scope.",
            super::rows::integer(residents)
        );
    }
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

pub fn area_controls(city: &City) -> String {
    let selected = city.community().area();
    let mut options = String::from(r#"<option value="">Citywide</option>"#);
    for number in city.areas().list().keys() {
        let chosen = if selected == Some(*number) {
            " selected"
        } else {
            ""
        };
        options.push_str(&format!(
            r#"<option value="{number}"{chosen}>Policy area {number}</option>"#
        ));
    }
    format!(
        r#"<label class="field-row"><span>Neighborhood association scope</span><select data-testid="community-area">{options}</select></label><button type="button" class="action-btn" data-action="apply-community-area" data-testid="apply-community-area">Apply scope</button><p class="legend">Draw a Policy area on the map to offer support there only. Existing groups wind down gradually; turn off help and wait for zero membership before switching scope.</p>"#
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
