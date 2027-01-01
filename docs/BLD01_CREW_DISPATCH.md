# BLD-01: construction crew dispatch calendar

## In play

Open **Housing → Contractor dispatch calendar**. The report shows both the
citywide number of free crews and the largest block at any one contractor.
Each contractor shows which crews return and when. The eight standard booking
sizes display the first tick a single contractor could supply all required
crews. The report explicitly distinguishes crews split across contractors
from too few free crews overall.

The **Construction crew fit** disclosure in the parcel Inspector uses the
latest tentative winner, or the top-ranked bid if there was no winner.
Its crew count comes from that bid's actual proposed project. If the
winner was admitted, the report shows its existing reservation instead of
asking for a second crew booking. For a blocked bid, it separates the
auction's recorded admission outcome from the fit calculated using current
bookings. Recent bidding evidence disappears on reload, just as it does
in Developer competition. The live citywide calendar remains available.

## Timing and ownership

`ConstructionLoans` still owns contractor capacities, live reservations,
and lender schedules. Both admission and the Inspector use the same
clamped crew-count calculation from the candidate's hard construction
cost. The read model makes a single pass over the loan book, groups
reservations by contractor and release tick, and considers each
contractor separately in the existing selection order. Crew releases at a
given tick count as available in that tick. Ties use the same order as
finance. No whole-city scan or simulation-tick work is added. The game
does not build the panel's calendar while its disclosure is closed. While open,
the report follows individual ticks and paused edits, including
reservation cancellation, rather than waiting for the next round.

The calendar is a projection of known bookings, not a promise of a start.
Permit, auction, equity and lender checks still have their existing owners.
It deliberately does not read `Buildings` dates: a loan's crew release can
precede physical occupancy. Removing a site uses the existing loan
settlement path; when that path removes the reservation, the calendar
immediately reflects the recovered crews. No money or crews are booked
by opening either report, and save format 2 is unchanged.

## Reproducible fixture

In the stored **builders 1** city at tick 0, 5 crews are free across three
contractors, but the largest independently available crew block is 2.
A 4-crew project can first fit Corner builders at tick 11, a 6-crew
project can fit Metro construction at tick 13, and an 8-crew project can
fit Heavy works at tick 50. The last reservation is associated with a
building scheduled to open at tick 115. Cancelling that site brings 6
crews immediately back to Heavy works without cancelling the other
reservations.

From `engine/prism/`, run `cargo test --locked -p prism-game --test crew_dispatch`.
After building, run `python tests/smoke/rust_crew_dispatch_smoke.py` from
the repository root for keyboard access, exact release dates, and save
reload at 1600×1000 and 1024×650. The portable Housing suite also tests
the real auction Inspector as construction starts.

Material deliveries, machinery utilization and player-directed scheduling
remain roadmap scope. This report does not add or claim those systems.
