//! What players choose in the panels and in the Inspector, as steps that they can undo.

use prism_game::undo::{Before, Choice};
use web_sys::Element;

use crate::app::App;
use crate::budget::setting;

/// Other fields than [`SETTINGS`] that hold a value, by what finds them, and what they are called.
const FIELDS: [(&str, &str); 9] = [
    (r#"[data-tax="residential"]"#, "Tax on homes"),
    (r#"[data-tax="commercial"]"#, "Tax on shops and offices"),
    (r#"[data-tax="industrial"]"#, "Tax on industry"),
    (r#"[data-service-budget="police"]"#, "Police budget"),
    (r#"[data-service-budget="fire"]"#, "Fire budget"),
    (r#"[data-service-budget="healthcare"]"#, "Healthcare budget"),
    (r#"[data-service-budget="education"]"#, "Education budget"),
    (r#"[data-service-budget="garbage"]"#, "Garbage budget"),
    (r#"[data-testid="stadium-set-price"]"#, "Ticket price"),
];

/// What adds something, or is about one place. Doing it twice is two steps.
const DEEDS: &[(&str, &str)] = &[
    (
        r#"[data-action="apply-gateway-import-quota"]"#,
        "Regional import quota",
    ),
    (
        r#"[data-action="apply-community-area"]"#,
        "Neighborhood association scope",
    ),
    (
        r#"[data-action="apply-counseling-desk"]"#,
        "Counseling desk",
    ),
    (
        r#"[data-action="apply-toll-point-cap"], [data-action="clear-toll-point-cap"]"#,
        "Toll point maximum",
    ),
    (
        r#"[data-action="toggle-integrated-fares"]"#,
        "Transfer fare policy",
    ),
    (
        r#"[data-action="write-note"], [data-remove-note]"#,
        "Note in the chronicle",
    ),
    (r#"[data-action="issue-bond"]"#, "New bond"),
    (r#"[data-action="repay-bond"]"#, "Bond payment"),
    (r#"[data-action="refinance-bond"]"#, "Bond rate"),
    (r#"[data-action="extend-bond"]"#, "Bond term"),
    (r#"[data-action="accept-rescue"]"#, "Rescue loan"),
    (r#"[data-action="repay-rescue"]"#, "Rescue payment"),
    (r#"[data-action="default-on-bonds"]"#, "Default on bonds"),
    (r#"[data-action="apply-tax-scenario"]"#, "New tax rates"),
    (
        r#"[data-action="apply-road-appropriation"]"#,
        "Road construction limit",
    ),
    (r#"[data-action="adopt-term-limits"]"#, "Mayoral charter"),
    (r#"[data-action="start-campaign"]"#, "Campaign"),
    (r#"[data-action="give-promise"]"#, "Promise"),
    (r#"[data-action="call-referendum"]"#, "Referendum"),
    (r#"[data-action="vote-on-bonds"]"#, "Council bond motion"),
    (r#"[data-action="apply-for-grant"]"#, "Grant application"),
    (r#"[data-action="accept-grant"]"#, "Grant"),
    (r#"[data-action="reward-money"]"#, "Reward"),
    (r#"[data-action="reward-tools"]"#, "Reward"),
    (r#"[data-action="grow-in-steps"]"#, "Tools step by step"),
    (r#"[data-action="grow-freely"]"#, "All tools"),
    (r#"[data-action="ask-money"]"#, "Bargain for money"),
    (r#"[data-action="ask-time"]"#, "Bargain for time"),
    (r#"[data-action="join-agreement"]"#, "Joining the agreement"),
    (
        r#"[data-action="leave-agreement"]"#,
        "Leaving the agreement",
    ),
    (
        r#"[data-action="admit-fraud"], [data-action="deny-fraud"]"#,
        "Answer to the scandal",
    ),
    (
        r#"[data-action="promise-petition"], [data-action="decline-petition"]"#,
        "Answer to the petition",
    ),
    (
        r#"[data-action="promise-appeal"], [data-action="decline-appeal"]"#,
        "Answer to firms",
    ),
    (r#"[data-action="continue-appeal"]"#, "Appeal continuance"),
    (
        r#"[data-action="apply-site-hearing"]"#,
        "Site-specific hearing",
    ),
    (
        r#"[data-action="expand-freight-slots"]"#,
        "Freight capacity contract",
    ),
    (
        r#"[data-action="talk-with-protesters"], [data-action="clear-protest"]"#,
        "Answer to the protest",
    ),
    (
        r#"[data-action="apply-development-policy"]"#,
        "Rules for building",
    ),
    (r#"[data-action="create-transit-line"]"#, "New line"),
    (r#"[data-action="set-transit-route"]"#, "Route of a line"),
    (r#"[data-action="append-transit-stop"]"#, "Added stop"),
    (r#"[data-action="remove-transit-stop"]"#, "Removed stop"),
    (r#"[data-action="dig-metro-tunnels"]"#, "Metro tunnels"),
    (
        r#"[data-testid="station-interior-action"]"#,
        "Station interior access",
    ),
    (r#"[data-action="delete-transit-line"]"#, "Deleted line"),
    (
        r#"[data-action="apply-transit-connection-hold"]"#,
        "Timed metro connection",
    ),
    (r#"[data-action="apply-transit-config"]"#, "Line settings"),
    (
        r#"[data-action="apply-signal-timing"], [data-action="reset-signal-timing"]"#,
        "Signal timing",
    ),
    (
        r#"[data-action="apply-curb-regulation"], [data-action="reset-curb-regulation"]"#,
        "Curb rule",
    ),
    ("[data-terrain-sculpt-form]", "Earthworks"),
    (r#"[data-testid^="service-renewal-"]"#, "Renewal"),
    (
        r#"[data-testid="firm-equipment-purchase"]"#,
        "Factory equipment purchase",
    ),
    (
        r#"[data-testid="private-research-contract"]"#,
        "Private research contract",
    ),
    (
        r#"[data-testid="decommission-landfill"]"#,
        "Closing the landfill",
    ),
    (
        r#"[data-testid="rebuild-site-order"]"#,
        "Reconstruction change order",
    ),
    (r#"[data-testid="resurface-road"]"#, "New pavement"),
    (
        r#"[data-testid="resurface-bridge-span"]"#,
        "Bridge span resurfacing",
    ),
    (r#"[data-testid="utility-rush"]"#, "Extra repair crew"),
    (r#"[data-testid="utility-overhaul"]"#, "Overhaul"),
    (r#"[data-testid="park-renew"]"#, "Renewal"),
    (r#"[data-testid="festival-plan"]"#, "Festival"),
    ("[data-turn-id]", "Rule for left turns"),
    ("[data-through-turn-id]", "Rule for through movements"),
    (r#"[data-testid="college-set-courses"]"#, "Courses"),
    (r#"[data-testid="tuition-set"]"#, "Tuition fee"),
    (r#"[data-testid="research-fund"]"#, "Research"),
    (
        r#"[data-testid="research-file-patent"]"#,
        "Research patent filing",
    ),
    (
        r#"[data-testid="area-set-rules"], [data-testid="area-policy"]"#,
        "Rules of an area",
    ),
    ("#mod-file", "Mod"),
    (r#"[data-testid="area-remove"]"#, "Remove area"),
    (r#"[data-testid="library-set-hours"]"#, "Library hours"),
    (r#"[data-testid="fleet-set-size"]"#, "Vehicles"),
    (r#"[data-testid="shelter-set-beds"]"#, "Shelter beds"),
    (r#"[data-testid="power-source-build"]"#, "Power source"),
    (r#"[data-testid="battery-build"]"#, "Battery"),
    (r#"[data-testid="heritage-protect"]"#, "Protection"),
    (
        r#"[data-testid="apply-rental-covenant"]"#,
        "Municipal rental covenant",
    ),
    (r#"[data-testid="heritage-end"]"#, "End of protection"),
    (r#"[data-testid="public-homes-build"]"#, "Public homes"),
    (
        r#"[data-testid="reserve-utility-corridor"]"#,
        "Reserve utility corridor",
    ),
    (
        r#"[data-testid="release-utility-corridor"]"#,
        "Release utility corridor",
    ),
    (
        r#"[data-testid="site-commissioning-toggle"]"#,
        "Construction commissioning",
    ),
    (r#"[data-testid="treat-soil"]"#, "Municipal soil treatment"),
    (
        r#"[data-testid="relocate-utility-corridor"]"#,
        "Relocate utility corridor",
    ),
    (
        r#"[data-testid="alternate-feeder-toggle"]"#,
        "Feeder switch",
    ),
    (
        r#"[data-testid="primary-feeder-toggle"]"#,
        "Primary feeder switch",
    ),
    (r#"[data-testid="road-work-zones"] button"#, "Road works"),
    (
        r#"[data-testid="service-districts"] button"#,
        "Purchase for a service",
    ),
    (
        r#"[data-testid="mortgage-refinance"] button"#,
        "New mortgage",
    ),
    ("button, form, input, select", "The last choice"),
];

fn choice(control: &Element) -> Option<Choice> {
    let find = |names: &[(&str, &'static str)]| {
        let found = names.iter().find(|it| control.matches(it.0) == Ok(true));
        found.map(|it| it.1)
    };
    let value = setting(control)
        .map(|it| it.label)
        .or_else(|| find(&FIELDS));
    let has_value = value.is_some();
    let label = value.or_else(|| find(DEEDS))?;
    Some(Choice { label, has_value })
}

impl App {
    /// Does what a control in a panel is for, and remembers the city from before if that
    /// changed it.
    pub fn choose(&mut self, control: &Element, act: impl FnOnce(&mut Self)) {
        // What is drawn again takes the control with it.
        let choice = choice(control);
        let before = Before::of(&self.city);
        let (edits, imports) = (self.edits, self.imports);
        act(self);
        // Another city starts without steps.
        let is_same_city = self.imports == imports;
        if let Some(choice) = choice.filter(|_| is_same_city && self.edits != edits) {
            self.undo.chose(&self.city, choice, before);
            self.show_undo();
        }
    }
}
