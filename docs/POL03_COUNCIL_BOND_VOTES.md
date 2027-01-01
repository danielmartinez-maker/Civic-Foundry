# Council bond votes

Open **City → Council bond motion** after an elected council restricts borrowing. The panel previews a binding motion to allow new bonds for the rest of the elected term. It does not issue a bond or touch the Treasury. All existing lender limits, rescue conditions, default restrictions and bond terms still apply through the ordinary Budget bond action. An approved motion never changes the tax ceiling.

Nine council seats are derived from the last actual mayoral election, not assigned when the city has never voted: the mayor's seats are nine times the recorded share of votes for the mayor, rounded down. The remaining delegates represent the opposition. The existing bond-question opinion model supplies eligible adults and predicted yes/no ballots; the mayor's delegates support the motion, and the opposition yes count is their seat count times the current affirmative share of those ballots, rounded to the nearest seat with exact halves rounded down. Five affirmative delegates are a majority. The offer is a preview until the player holds the vote; it records the actual poll used at that tick. No poll is invented if nobody can vote.

Both passed and rejected motions consume the one motion in that term. A pending bond referendum takes precedence rather than wasting its paid ballot; a rejected motion still leaves the regular referendum available. An approved motion obviates a new referendum on bonds. Tax referendums, campaigning, term limits, council-leader satisfaction and tax restrictions retain their previous rules. At the next election the motion expires, even if population falls below the number required to hold an election.

Elections owns the record and the borrowing restriction. The typed `voteOnBonds` city edit changes only Elections. The optional format-2 `councilBondVote` record contains tick and whole resident poll counts. Derived seats and the vote result are not saved. Invalid counts, missing election, future/stale term and malformed record refuse the load.

## Verification

Run `cargo test --locked -p prism-city council_bond_motion --lib` in `engine/prism`; tests cover exact seat and tie math, five-seat majority, unavailable voting, rejected/approved authorization, no cash/debt movement, no tax authorization, replay, malformed data, reload and expiry. With the built game, `python tests/smoke/rust_council_bond_vote_smoke.py` plays the elected motion and verifies actual saved poll, permission, and duplicate refusal at desktop and compact sizes.
