//! Forms that change what is in a cell.

use prism_city::city::City;
use prism_city::city::earthworks::EarthworksRefusal;
use prism_city::junctions::ControlRefusal;
use prism_city::roads::RoadKind;
use prism_city::signals::{Control, SignalTiming};
use prism_domain::compat::city_save::SavedSignalTiming;
use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_domain::parking::CurbRule;
use prism_world::earthworks::{Earthworks, Operation, Quote, Refusal};

use crate::numbers::fixed;
use crate::panels::escape;

/// What a player typed into the form for earthworks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EarthworksDraft<'a> {
    pub operation: &'a str,
    pub meters: &'a str,
    pub radius: &'a str,
}

fn number(text: &str) -> Option<f64> {
    let number = text.trim().parse().ok();
    number.filter(|it: &f64| it.is_finite())
}

impl<'a> EarthworksDraft<'a> {
    /// The parts by line.
    pub fn read(text: &'a str) -> Self {
        let mut parts = text.split('\n');
        let mut part = || parts.next().unwrap_or_default();
        Self {
            operation: part(),
            meters: part(),
            radius: part(),
        }
    }

    /// `None` if something is missing or not a number.
    pub fn at(self, x: usize, y: usize) -> Option<Earthworks> {
        let radius = number(self.radius)?;
        let operation = match self.operation {
            "level" => Operation::Level,
            "raise" => Operation::Raise(number(self.meters)?),
            "lower" => Operation::Lower(number(self.meters)?),
            _ => return None,
        };
        Some(Earthworks {
            x: x as f64,
            y: y as f64,
            radius,
            operation,
        })
    }
}

pub fn earthworks_refusal(refusal: EarthworksRefusal) -> &'static str {
    match refusal {
        EarthworksRefusal::Ground(refusal) => match refusal {
            Refusal::Request => "invalid earthworks coordinates, brush or operation",
            Refusal::RevisionsUsedUp => "terrain edit revision exhausted",
            Refusal::Step => "step must be 0.001 to 10 meters in millimeters",
            Refusal::HeightLimits => {
                "earthworks are limited to 10 meters per cell and elevations -1000 to 8000 meters"
            }
            Refusal::Water => "permanent water occupies the work area",
            Refusal::Excavation => "excavation would cross soil, bedrock or groundwater limits",
            Refusal::Volume => "earthwork volume exceeds safe bounds",
            Refusal::Total => "earthwork cost or volume exceeds safe bounds",
            Refusal::NothingToDo => "terrain is already at the requested elevation",
            Refusal::Drainage => "the new ground has no valid drainage",
        },
        EarthworksRefusal::InTheWay => {
            "infrastructure or buildings occupy the work area or its grade neighbors"
        }
        EarthworksRefusal::PrivateLand => {
            "legal parcel or canonical building occupies the work area"
        }
        EarthworksRefusal::InsufficientFunds => "insufficient funds",
    }
}

/// The cost of the work, and whether the city can pay it.
pub fn earthworks_quote(
    city: &City,
    x: usize,
    y: usize,
    draft: EarthworksDraft,
) -> (String, Option<Quote>) {
    let quote = draft.at(x, y).map(|work| city.quote_earthworks(work));
    let done = quote.as_ref().and_then(|quote| quote.as_ref().ok());
    let done = done.filter(|quote| city.can_pay(quote.cost)).cloned();
    (quote_text(quote.as_ref(), done.is_some()), done)
}

fn quote_text(quote: Option<&Result<Quote, EarthworksRefusal>>, is_affordable: bool) -> String {
    match quote {
        None => "Enter a valid operation, radius and step.".to_owned(),
        Some(Err(refusal)) => earthworks_refusal(*refusal).to_owned(),
        Some(Ok(quote)) => format!(
            "{} m³ fill · {} m³ cut · ${}{}",
            fixed(quote.fill_m3, 3),
            fixed(quote.cut_m3, 3),
            fixed(quote.cost, 2),
            if is_affordable {
                ""
            } else {
                " · Insufficient funds"
            }
        ),
    }
}

pub fn earthworks(city: &City, cell: usize, draft: EarthworksDraft) -> String {
    let width = city.world.terrain().grid.width;
    let work = draft.at(cell % width, cell / width);
    let quote = work.map(|work| city.quote_earthworks(work));
    let done = quote.as_ref().and_then(|quote| quote.as_ref().ok());
    let is_affordable = done.is_some_and(|quote| city.can_pay(quote.cost));
    let operations = [
        ("raise", "Raise"),
        ("lower", "Lower"),
        ("level", "Level to selected height"),
    ];
    let operations = operations.map(|(value, label)| option(value, label, draft.operation));
    format!(
        concat!(
            r#"<form data-terrain-sculpt-form aria-labelledby="terrain-sculpt-heading"><h4 id="terrain-sculpt-heading" tabindex="-1">Earthworks</h4>"#,
            r#"<label class="field-row">Operation<select data-terrain-field="operation">{}</select></label>"#,
            r#"<label class="field-row">Step (m)<input data-terrain-field="amountMeters" type="number" min="0.001" max="10" step="0.001" value="{}"{}></label>"#,
            r#"<label class="field-row">Brush radius (tiles)<input data-terrain-field="radius" type="number" min="0" max="3" step="1" required value="{}"></label>"#,
            r#"<p data-terrain-quote aria-live="polite">{}</p><p>Material is hauled in or away. Drainage may change; run a new storm to assess flood exposure.</p>"#,
            r#"<button class="action-btn" type="submit" data-action="apply-terrain-sculpt"{}>Apply earthworks</button></form>"#,
        ),
        operations.concat(),
        escape(draft.meters),
        if draft.operation == "level" {
            " disabled"
        } else {
            " required"
        },
        escape(draft.radius),
        escape(&quote_text(quote.as_ref(), is_affordable)),
        if is_affordable { "" } else { " disabled" },
    )
}

fn option(value: &str, label: &str, chosen: &str) -> String {
    let selected = if value == chosen { " selected" } else { "" };
    format!(r#"<option value="{value}"{selected}>{label}</option>"#)
}

/// The fields for a traffic light, in the order of `signal_timing`.
pub const SIGNAL_FIELDS: [(&str, &str); 6] = [
    ("cycleTicks", "Cycle"),
    ("horizontalThroughTicks", "H through"),
    ("horizontalLeftTicks", "H left"),
    ("verticalThroughTicks", "V through"),
    ("verticalLeftTicks", "V left"),
    ("phaseOffsetTicks", "Offset"),
];

/// Reads what a player typed for a traffic light.
pub fn signal_timing(fields: &[String; 6]) -> Result<SignalTiming, String> {
    if fields.iter().any(|it| it.trim().is_empty()) {
        return Err("A number is required for every signal timing field.".to_owned());
    }
    let mut ticks = [0; 6];
    for ((text, (_, label)), ticks) in fields.iter().zip(SIGNAL_FIELDS).zip(&mut ticks) {
        let number = number(text).filter(|it| it.fract() == 0.0 && *it >= 0.0);
        let number = number.filter(|it| *it <= MAX_SAFE_INTEGER);
        *ticks = number.ok_or(format!("{label} must be a whole number of ticks."))? as u64;
    }
    let [cycle, greens @ .., offset] = ticks;
    if greens.contains(&0) {
        return Err("Every green light must last at least 1 tick.".to_owned());
    }
    if greens.iter().sum::<u64>() != cycle {
        return Err("The four green lights must add up to the cycle.".to_owned());
    }
    if offset >= cycle {
        return Err("The offset must be shorter than the cycle.".to_owned());
    }
    let timing = SavedSignalTiming {
        cycle_ticks: cycle,
        horizontal_through_ticks: greens[0],
        horizontal_left_ticks: greens[1],
        vertical_through_ticks: greens[2],
        vertical_left_ticks: greens[3],
        phase_offset_ticks: offset,
    };
    let invalid = |_| "Signal timing rejected.".to_owned();
    SignalTiming::try_from(timing).map_err(invalid)
}

pub fn signal_refusal(refusal: ControlRefusal) -> &'static str {
    match refusal {
        ControlRefusal::NoJunction => "not a road junction",
        ControlRefusal::TooFewStreets => "only intersections of three or more roads take signals",
        ControlRefusal::InsufficientFunds => "insufficient funds",
    }
}

/// Empty where there is no traffic light.
pub fn signals(city: &City, cell: usize) -> String {
    let junction = city.junction(cell);
    if junction.is_none_or(|it| it.control != Control::Signal) {
        return String::new();
    }
    let timing: SavedSignalTiming = city.junctions().timing(cell).into();
    let ticks = [
        timing.cycle_ticks,
        timing.horizontal_through_ticks,
        timing.horizontal_left_ticks,
        timing.vertical_through_ticks,
        timing.vertical_left_ticks,
        timing.phase_offset_ticks,
    ];
    let fields = SIGNAL_FIELDS.iter().zip(ticks);
    let fields = fields.map(|((field, label), ticks)| {
        format!(
            concat!(
                r#"<label class="field-row signal-timing-row"><span>{label}</span>"#,
                r#"<input type="number" step="1" inputmode="numeric" data-signal-timing-field="{field}" data-testid="signal-timing-{field}" value="{ticks}"></label>"#,
            ),
            label = label,
            field = field,
            ticks = ticks,
        )
    });
    format!(
        concat!(
            r#"<div class="signal-timing-editor" data-testid="signal-timing-editor"><h4>Signal timing (ticks)</h4>{}"#,
            r#"<button class="action-btn" type="button" data-action="apply-signal-timing" data-testid="signal-timing-apply">Apply timing</button>"#,
            r#"<button class="action-btn ghost" type="button" data-action="reset-signal-timing" data-testid="signal-timing-reset">Reset to default</button></div>"#,
        ),
        fields.collect::<String>()
    )
}

/// Empty where nobody can park.
pub fn curb(city: &City, cell: usize) -> String {
    let road = city.roads().cells()[cell];
    if road.is_none_or(|kind| kind == RoadKind::Arterial) {
        return String::new();
    }
    let chosen = city.curb_rule(cell);
    let options = [
        (None, "", "Default (per building)"),
        (Some(CurbRule::None), "none", "Free"),
        (Some(CurbRule::Metered), "metered", "Metered"),
        (Some(CurbRule::Permit), "permit", "Permit"),
        (Some(CurbRule::NoParking), "no-parking", "No parking"),
        (Some(CurbRule::TimeLimited), "time-limited", "Time-limited"),
        (Some(CurbRule::Loading), "loading", "Freight loading only"),
    ];
    let options = options.map(|(rule, value, label)| {
        let selected = if rule == chosen { " selected" } else { "" };
        format!(r#"<option value="{value}"{selected}>{label}</option>"#)
    });
    format!(
        concat!(
            r#"<div class="curb-regulation-editor" data-testid="curb-regulation-editor"><h4>Curb parking</h4>"#,
            r#"<label class="field-row curb-regulation-row"><span>Regulation</span>"#,
            r#"<select data-curb-regulation-field="regulation" data-testid="curb-regulation-select">{}</select></label>"#,
            r#"<button class="action-btn" type="button" data-action="apply-curb-regulation" data-testid="curb-regulation-apply">Apply curb regulation</button>"#,
            r#"<button class="action-btn ghost" type="button" data-action="reset-curb-regulation" data-testid="curb-regulation-reset">Reset to default</button></div>"#,
        ),
        options.concat()
    )
}
