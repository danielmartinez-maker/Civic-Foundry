//! Who looks for work, a home, a seat at school or help and finds none, and why.

use prism_city::city::City;
use prism_city::services::Department;

use super::rows::{Row, integer, percent, rows_html};

/// Lists the reasons that count, the most frequent first.
fn reasons(mut parts: Vec<(f64, &str)>, show: impl Fn(f64) -> String) -> String {
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    let parts = parts.into_iter().map(|(part, why)| (show(part), why));
    let parts = parts.filter(|(part, _)| !matches!(part.as_str(), "0" | "0%"));
    let parts: Vec<_> = parts.map(|(part, why)| format!("{part} {why}")).collect();
    parts.join(" · ")
}

fn name(department: Department) -> &'static str {
    match department {
        Department::Fire => "Fire",
        Department::Police => "Police",
        Department::Healthcare => "Healthcare",
        Department::Education => "Education",
        Department::Garbage => "Garbage",
    }
}

fn work(city: &City) -> String {
    let Some(labor) = city.economy().labor_report() else {
        return "Not counted yet".to_owned();
    };
    let without = &labor.without_work;
    let parts = vec![
        (without.no_jobs as f64, "without an open job"),
        (without.unskilled as f64, "lack skills"),
        (without.too_far as f64, "live too far"),
    ];
    let text = reasons(parts, integer);
    if text.is_empty() {
        "All have a job".to_owned()
    } else {
        text
    }
}

fn homes(city: &City) -> String {
    let report = city.residents().report();
    let homeless = report.unplaced_residents;
    if homeless <= 0.0 {
        return "All have a home".to_owned();
    }
    let failed = report.failed_search_residents_this_cycle;
    let refused = report.refused_residents_this_cycle;
    let parts = vec![
        (failed - refused, "find no room"),
        (refused, "refused by owners"),
    ];
    let text = reasons(parts, integer);
    if text.is_empty() {
        format!("{} still look for one", integer(homeless))
    } else {
        text
    }
}

fn seats(city: &City) -> String {
    let schools = city.schooling();
    if schools.pupils <= 0.0 {
        return "No pupils".to_owned();
    }
    let parts = vec![
        (schools.pupils - schools.reachable, "too far"),
        (
            f64::max(0.0, schools.reachable - schools.enrolled),
            "without a free seat",
        ),
    ];
    let text = reasons(parts, integer);
    if text.is_empty() {
        "All have a seat".to_owned()
    } else {
        text
    }
}

pub fn html(city: &City) -> String {
    let mut rows = vec![
        Row::new("Work", work(city)),
        Row::new("Homes", homes(city)),
        Row::new("Elementary schools", seats(city)),
    ];
    rows.extend(city.unserved().iter().map(|(department, it)| {
        let of_all = |part: f64| {
            if it.needed > 0.0 {
                part / it.needed
            } else {
                0.0
            }
        };
        let parts = vec![
            (of_all(it.too_far), "too far"),
            (of_all(it.too_busy), "too busy"),
        ];
        let text = reasons(parts, percent);
        let text = if text.is_empty() {
            "All helped".to_owned()
        } else {
            text
        };
        Row::new(name(*department), text)
    }));
    format!(
        r#"<p class="legend">Those who are nearest to each other come together first: people and jobs, pupils and seats, fires and engines. For homes, those who lost theirs choose first, then those who have waited longest. Only those who can get to work are counted for jobs.</p>{}"#,
        rows_html(&rows)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_come_in_order_and_only_if_they_count() {
        let parts = vec![(0.2, "a"), (12.0, "b"), (30.0, "c"), (0.0, "d")];
        assert_eq!(reasons(parts, integer), "30 c · 12 b");
        assert_eq!(reasons(vec![(0.0, "a")], percent), "");
    }

    #[test]
    fn each_way_to_look_for_something_has_a_line() {
        let mut city = City::living().ok().unwrap();
        city.step().unwrap();
        let text = html(&city);
        for label in ["Work", "Homes", "Elementary schools", "Fire", "Garbage"] {
            assert!(text.contains(label), "{label} in {text}");
        }
    }
}
