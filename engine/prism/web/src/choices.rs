//! What players choose in the panels and in the Inspector, as steps that they can undo.

use prism_game::undo::{Before, Choice};
use web_sys::Element;

use crate::app::App;

/// Fields that hold a value, by what finds them, and what they are called.
const FIELDS: &[(&str, &str)] = &[
    (r#"[data-tax="residential"]"#, "Tax on homes"),
    (r#"[data-tax="commercial"]"#, "Tax on shops and offices"),
    (r#"[data-tax="industrial"]"#, "Tax on industry"),
    (r#"[data-service-budget="police"]"#, "Police budget"),
    (r#"[data-service-budget="fire"]"#, "Fire budget"),
    (r#"[data-service-budget="healthcare"]"#, "Healthcare budget"),
    (r#"[data-service-budget="education"]"#, "Education budget"),
    (r#"[data-service-budget="garbage"]"#, "Garbage budget"),
    ("[data-parking-rate]", "Parking price"),
    ("[data-toll-rate]", "Toll"),
    ("[data-water-price]", "Water price"),
    ("[data-utility-board]", "Who sets water prices"),
    ("[data-water-share]", "Water price for firms"),
    ("[data-water-reuse]", "Treated wastewater"),
    ("[data-sewage-price]", "Sewage price"),
    ("[data-sewage-share]", "Sewage price for firms"),
    ("[data-profit-tax]", "Tax on profits"),
    ("[data-promoted]", "The trade to promote"),
    ("[data-recruiting]", "Help for skilled newcomers"),
    ("[data-apprentices]", "Apprentices"),
    ("[data-room-tax]", "The room tax"),
    ("[data-pensions]", "Pensions of city staff"),
    ("[data-pension-fund]", "The pension fund"),
    ("[data-subsidy-share]", "Subsidies for firms"),
    ("[data-subsidy-trade]", "Firms with subsidies"),
    ("[data-profit-relief]", "Relief for new firms"),
    ("[data-cooling-centers]", "Cooling centers"),
    ("[data-clean-power]", "Share of clean power"),
    ("[data-water-saving]", "Rules for saving water"),
    ("[data-storm-crews]", "Storm crews"),
    ("[data-flood-barriers]", "Flood barriers"),
    ("[data-flood-insurance]", "Flood insurance"),
    ("[data-rebuilding], [data-rebuilt]", "Plan for rebuilding"),
    ("[data-factory-filters]", "Rule for factory filters"),
    ("[data-emission-tax]", "Tax on emissions"),
    ("[data-safer-buildings]", "Safer buildings"),
    ("[data-inspections], [data-strictness]", "Inspections"),
    ("[data-rent-assistance]", "Help with rents"),
    ("[data-receiving-window]", "When firms accept deliveries"),
    ("[data-warehouse-admission]", "Warehouse receiving capacity"),
    ("[data-rent-limit]", "Limit on rents"),
    ("[data-minimum-wage]", "Minimum wage"),
    ("[data-families]", "Family allowance"),
    ("[data-evictions]", "Rule for evictions"),
    ("[data-vaccinations]", "Vaccinations"),
    ("[data-laboratory]", "Laboratory against the flu"),
    ("[data-flu-distance]", "Rules during the flu"),
    ("[data-checkups]", "Check-ups"),
    ("[data-counselors]", "Counselors"),
    ("[data-family-doctors]", "Family doctors"),
    ("[data-specialist-referrals]", "Specialist referrals"),
    ("[data-community]", "Groups of neighbors"),
    ("[data-culture]", "Money for culture"),
    ("[data-room-limit]", "Rooms of hotels"),
    ("[data-advertising]", "Advertising"),
    ("[data-hotel-pricing]", "Hotel room prices"),
    ("[data-winter-market]", "Winter market"),
    ("[data-hearings]", "Public hearings"),
    ("[data-opening-hours]", "Opening hours"),
    ("[data-medicines]", "Medicines"),
    ("[data-reserve-fund]", "Reserve fund"),
    ("[data-street-trees]", "Trees along streets"),
    ("[data-building-code]", "Building code"),
    ("[data-step-free]", "Ramps and lifts"),
    ("[data-wells]", "Deep wells"),
    ("[data-deadlines]", "Deadlines for permits"),
    ("[data-park-lights]", "Lights in parks"),
    ("[data-court-bench]", "Criminal court staffing"),
    ("[data-sentence]", "Sentence"),
    ("[data-meals]", "Free school meals"),
    ("[data-catch-up]", "Catch-up lessons"),
    ("[data-school-buses]", "School buses"),
    ("[data-auditors]", "Auditors"),
    ("[data-books]", "Open books"),
    (r#"[data-testid="stadium-set-price"]"#, "Ticket price"),
];

/// What adds something, or is about one place. Doing it twice is two steps.
const DEEDS: &[(&str, &str)] = &[
    (r#"[data-action="issue-bond"]"#, "New bond"),
    (r#"[data-action="repay-bond"]"#, "Bond payment"),
    (r#"[data-action="refinance-bond"]"#, "Bond rate"),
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
        r#"[data-testid="decommission-landfill"]"#,
        "Closing the landfill",
    ),
    (
        r#"[data-testid="rebuild-site-order"]"#,
        "Reconstruction change order",
    ),
    (r#"[data-testid="resurface-road"]"#, "New pavement"),
    (r#"[data-testid="utility-rush"]"#, "Extra repair crew"),
    (r#"[data-testid="utility-overhaul"]"#, "Overhaul"),
    (r#"[data-testid="festival-plan"]"#, "Festival"),
    ("[data-turn-id]", "Rule for left turns"),
    (r#"[data-testid="college-set-courses"]"#, "Courses"),
    (r#"[data-testid="tuition-set"]"#, "Tuition fee"),
    (r#"[data-testid="research-fund"]"#, "Research"),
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
    (r#"[data-testid="heritage-end"]"#, "End of protection"),
    (r#"[data-testid="public-homes-build"]"#, "Public homes"),
    (
        r#"[data-testid="alternate-feeder-toggle"]"#,
        "Feeder switch",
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
    let field = find(FIELDS).map(|label| Choice {
        label,
        has_value: true,
    });
    field.or_else(|| {
        find(DEEDS).map(|label| Choice {
            label,
            has_value: false,
        })
    })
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
