//! Ramps and lifts, and who gets to work because of them.

use prism_city::city::City;
use prism_city::services::Department;
use prism_city::step_free::ReachCounts;

use super::rows::{integer, money, percent};
use crate::numbers::fixed;

fn share(value: f64) -> String {
    format!("{}%", fixed(value * 100.0, 1))
}

pub fn status(city: &City) -> String {
    let ways = city.step_free();
    let [without, with] = city.ways_to_work().map(share);
    let price = money(city.step_free_cost());
    let now = share(city.way_to_work());
    let left = fixed(ways.months_left(), 0);
    let done = percent(ways.done());
    if ways.is_built() && ways.done() >= 1.0 {
        format!(
            "All of the city has ramps and lifts. {now} of the workers can get to work, not {without}. Repairs cost {price} a month."
        )
    } else if ways.is_built() {
        format!(
            "{done} of the city has ramps and lifts, and all of it in {left} months. {now} of the workers can get to work, and {with} in the end. It costs {price} a month now."
        )
    } else if ways.done() > 0.0 {
        format!(
            "{done} of the city has ramps and lifts, but nobody repairs them. {now} of the workers can get to work. Building on would cost {price} a month."
        )
    } else {
        format!(
            "{without} of the workers can get to work. With ramps and lifts everywhere it would be {with}. That takes {left} months and costs {price} a month at first."
        )
    }
}

/// One on-demand snapshot, not a simulation updater.
pub fn service_reach(city: &City, department: Department) -> String {
    let audit = city.service_reach(department);
    let number = |value: u64| integer(value as f64);
    let line = |label: &str, counts: ReachCounts| {
        format!(
            "<li><strong>{label}</strong> ({} people): {} none, {} partial, {} full, {} unknown.</li>",
            number(counts.people()),
            number(counts.none),
            number(counts.partial),
            number(counts.full),
            number(counts.unknown)
        )
    };
    let mut groups = line("All residents", audit.total);
    for (label, counts) in ["Children", "Youths", "Adults", "Seniors"]
        .into_iter()
        .zip(audit.by_age)
    {
        groups.push_str(&line(label, counts));
    }
    let width = city.world.terrain().grid.width;
    let mut sites = String::new();
    for site in &audit.worst {
        let (x, y) = (site.cell % width, site.cell / width);
        let location = city.buildings().id_at(site.cell).map_or_else(
            || format!("Site ({x}, {y}) unavailable"),
            |id| {
                let packed = id.packed();
                format!(
                    r#"<button type="button" data-x="{x}" data-y="{y}" data-reach-building="{packed}">Inspect ({x}, {y})</button>"#
                )
            },
        );
        sites.push_str(&format!(
            "<li>{location}: {} residents, {} coverage.</li>",
            number(site.residents),
            percent(site.access),
        ));
    }
    let sites = if sites.is_empty() {
        "<p>No measured deficient occupied sites.</p>".to_owned()
    } else {
        format!("<ul>{sites}</ul>")
    };
    format!(
        "<p><strong>Service reach: {} at tick {}.</strong> Snapshot; sample again after the city changes.</p><p>Residents are counted by age and measured coverage of their home building. None is zero, full is 100%, and partial is between those. Unknown includes {} people without a home, plus occupied sites without a measurement. These are not disability counts or step-free journeys.</p><ul>{groups}</ul><p>Showing {} of {} measured deficient occupied sites, ranked by residents × coverage shortfall. Inspect the current map site.</p>{sites}",
        department.name(),
        city.tick,
        number(audit.unhoused),
        audit.worst.len(),
        audit.deficient_sites
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_who_gets_to_work_and_what_it_costs() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(text.contains("That takes 40 months and costs $"), "{text}");
        city.build_step_free(true);
        for _ in 0..60 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.contains(" has ramps and lifts, and all of it in "),
            "{text}"
        );
        city.build_step_free(false);
        let text = status(&city);
        assert!(text.contains("nobody repairs them"), "{text}");
    }
}
