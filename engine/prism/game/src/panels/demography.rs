//! How many children, workers and seniors a city would have in later years.

use prism_city::city::City;
use prism_city::demography::People;

use super::rows::{Row, integer, rows_html};

/// In years from now.
const LATER: [u32; 3] = [5, 10, 20];

fn row(name: String, people: &People) -> Row {
    let dependents = people.dependents().map_or(String::new(), |it| {
        format!(" · {} of them for each 100 of working age", integer(it))
    });
    Row::new(
        name,
        format!(
            "{} people: {} of working age, {} children and {} seniors{dependents}",
            integer(people.all()),
            integer(people.of_working_age),
            integer(people.children),
            integer(people.seniors),
        ),
    )
}

/// Empty without people.
pub fn html(city: &City) -> String {
    let demography = city.demography();
    let now = demography.after(0);
    if now.all() == 0.0 {
        return String::new();
    }
    let mut rows = vec![row("Now".to_owned(), &now)];
    let later = LATER.map(|years| row(format!("In {years} years"), &demography.after(years)));
    rows.extend(later);
    format!(
        r#"<div data-testid="population-outlook"><h3 class="dashboard-heading">If nobody moved in or out</h3>{}</div>"#,
        rows_html(&rows)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_the_city_would_age() {
        assert_eq!(html(&City::starter().ok().unwrap()), "");
        let city = City::living().ok().unwrap();
        let text = html(&city);
        let people = format!("{} people: ", city.population());
        assert!(text.contains(&people), "{text}");
        for name in ["Now", "In 5 years", "In 10 years", "In 20 years"] {
            assert!(text.contains(name), "{text}");
        }
        assert!(text.contains("for each 100 of working age"), "{text}");
    }
}
