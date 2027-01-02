//! What hearings do and cost.

use prism_city::city::City;
use prism_city::city::hearings::HEARD;
use prism_city::hearings::{PRICE, TRUST_TICKS};
use prism_city::property::permits::{SiteHearingRefusal, Stage};
use prism_city::protests::USUAL;

use super::budget::plural;
use super::elections::months;
use super::rows::{money, percent};

/// How many projects do not have their permit yet.
fn waiting(city: &City) -> String {
    let stages = city.property().permits.by_stage(city.tick as i64);
    let count: i64 = stages[..Stage::Financing as usize].iter().sum();
    plural(count as usize, "project waits", "projects wait")
}

pub fn status(city: &City) -> String {
    let waiting = waiting(city);
    let calm = format!(
        "people march only after {} angry months, not {}, and if fewer than {} approve of the city, not {}",
        HEARD.patience,
        USUAL.patience,
        percent(HEARD.angry),
        percent(USUAL.angry)
    );
    let longer = if city.deadlines().are_set() {
        "half a month"
    } else {
        "1 month"
    };
    let hearings = city.hearings();
    let Some(from) = hearings.trusted_from() else {
        return format!(
            "{waiting} for a permit now. With hearings, new projects would wait {longer} longer, and each hearing would cost the city {}. After {}, {calm}.",
            money(PRICE),
            months(TRUST_TICKS)
        );
    };
    let effect = if hearings.are_trusted(city.tick) {
        format!("People feel heard: {calm}.")
    } else {
        format!("In {}, {calm}.", months(from - city.tick))
    };
    format!(
        "{waiting} for a permit now. New ones wait {longer} longer than without hearings. {effect} Not paid yet: {}.",
        money(hearings.owed())
    )
}

pub fn site_refusal(reason: SiteHearingRefusal) -> &'static str {
    match reason {
        SiteHearingRefusal::Stale => "That permit is no longer the same request.",
        SiteHearingRefusal::AlreadyHeard => "This permit already has a site-specific hearing.",
        SiteHearingRefusal::TooLate => "The zoning decision is already due.",
        SiteHearingRefusal::NotOrdinary => "This permit has another hearing or variance.",
        SiteHearingRefusal::NoNeighbor => "No occupied neighboring home or valid lot remains.",
        SiteHearingRefusal::Overflow => "The permit dates cannot be extended.",
    }
}

pub fn site_options(city: &City) -> String {
    let sites = city.site_hearings();
    if sites.is_empty() {
        return r#"<p class="legend">No eligible pending permits beside an occupied home. Sample again after new filings.</p>"#.to_owned();
    }
    let width = city.world.terrain().grid.width;
    let position = |cell: usize| format!("({}, {})", cell % width, cell / width);
    let mut options = String::from(r#"<option value="">Choose a permit</option>"#);
    for site in sites {
        let value = super::escape(&format!("{}|{}", site.key, site.filed_tick));
        let label = super::escape(&format!(
            "{}: lot {}, neighbor {}, +{} ticks",
            site.key,
            position(site.cell),
            position(site.neighbor),
            site.delay
        ));
        options += &format!(r#"<option value="{value}">{label}</option>"#);
    }
    format!(
        r#"<p class="legend">Pending permits at tick {} (up to 16). One hearing costs {} at the next service settlement; it does not start the blanket policy. Sample again after time or construction changes.</p><label class="field-row"><span>Pending permit</span><select data-testid="site-hearing-permit">{options}</select></label><button class="panel-btn" type="button" data-action="apply-site-hearing" data-testid="apply-site-hearing">Hold site hearing</button>"#,
        city.tick,
        money(PRICE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_hearings_change() {
        let mut city = City::living().ok().unwrap();
        let offer = status(&city);
        assert!(offer.contains(" for a permit now. With hearings, new projects"));
        assert!(offer.contains("cost the city $300. After 3 months, people march only after 5 angry months, not 3, and if fewer than 30% approve of the city, not 35%."), "{offer}");
        assert!(offer.contains("wait 1 month longer"));
        city.set_deadlines(true);
        assert!(status(&city).contains("wait half a month longer"));
        city.hold_hearings(true);
        assert!(status(&city).contains("New ones wait half a month longer"));
        city.set_deadlines(false);
        assert!(status(&city).contains("In 3 months, people march only"));
        for _ in 0..TRUST_TICKS {
            city.step().ok().unwrap();
        }
        assert!(status(&city).contains("People feel heard: people march only"));
    }

    /// A town where many want to build.
    fn town() -> City {
        let line = include_str!("../../tests/saves/towns.jsonl").lines().next();
        let line: serde_json::Value = serde_json::from_str(line.unwrap()).unwrap();
        City::load(line["save"].to_string().as_bytes())
            .ok()
            .unwrap()
    }

    #[test]
    fn the_city_pays_a_hearing_for_each_new_project() {
        let mut city = town();
        city.hold_hearings(true);
        let (mut paid, mut owed) = (0.0, 0.0);
        let before = city.property().permits.filed();
        for _ in 0..300 {
            city.step().ok().unwrap();
            let now = city.hearings().owed();
            if now < owed {
                paid += owed;
            }
            owed = now;
        }
        let filed = city.property().permits.filed() - before;
        assert!(filed > 0);
        assert_eq!(paid + owed, filed as f64 * PRICE);
    }
}
