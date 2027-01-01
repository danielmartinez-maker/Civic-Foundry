//! The elected council's binding bond motion.
use prism_city::city::City;
use prism_city::elections::{COUNCIL_SEATS, CouncilRefusal, CouncilTally};

pub fn why_not(why: CouncilRefusal) -> &'static str {
    match why {
        CouncilRefusal::NotNeeded => "No elected council is restricting new bonds.",
        CouncilRefusal::AlreadyVoted => "The council voted this term.",
        CouncilRefusal::PendingReferendum => "Residents already have a bond referendum pending.",
        CouncilRefusal::NoPoll => {
            "There are too few eligible residents or no bond-question ballots."
        }
    }
}

fn tally(tally: CouncilTally) -> String {
    format!(
        "{} mayor-aligned, {} opposition; {} yes, {} no",
        tally.mayor,
        COUNCIL_SEATS - tally.mayor,
        tally.yes,
        COUNCIL_SEATS - tally.yes
    )
}

pub fn status(city: &City, offer: Result<CouncilTally, CouncilRefusal>) -> String {
    if let Some((vote, result)) = city.elections().council_bond_result(city.tick) {
        return format!(
            "{} at tick {}: {}. Resident bond-question poll: {} yes, {} no of {} eligible. The council cannot vote again this term. {}",
            if result.passed() {
                "Passed"
            } else {
                "Rejected"
            },
            vote.tick,
            tally(result),
            vote.yes,
            vote.no,
            vote.eligible,
            if result.passed() {
                "Lenders and other financial rules still decide every bond."
            } else {
                "This vote grants no borrowing authority; the regular referendum remains available if needed."
            }
        );
    }
    match offer {
        Ok(result) => format!(
            "If held now: {}. Five yes votes are required.",
            tally(result)
        ),
        Err(why) => why_not(why).to_owned(),
    }
}
